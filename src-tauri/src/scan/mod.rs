//! LAN discovery without elevated privileges.
//!
//! 1. Ping every address over an unprivileged ICMP socket. Sending also makes
//!    the OS resolve each address, which fills its ARP table.
//! 2. Poll the ARP table for MAC addresses. Hosts that ignore pings show up here.
//! 3. For each host found, ask for its names: reverse DNS, mDNS and NetBIOS.
//! 4. Ping the IPv6 multicast group and match the neighbour table by MAC address.
//! 5. Meanwhile browse mDNS services for friendly names and device models.

mod arp;
mod dns;
mod identify;
mod mdns;
mod netbios;
#[cfg_attr(windows, path = "ping_windows.rs")]
mod ping;

use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr},
    sync::Mutex,
    time::Duration,
};

use futures::{stream, StreamExt};
use serde::Serialize;
use tokio::{sync::mpsc, time::sleep};

#[cfg(unix)]
use crate::net;
use crate::{interfaces, vendor};

const PING_CONCURRENCY: usize = 128;
const LOOKUP_CONCURRENCY: usize = 48;
const ARP_POLL: Duration = Duration::from_millis(400);
const IPV6_POLL: Duration = Duration::from_millis(900);
pub const MAX_ADDRESSES: u32 = 65_536;

#[derive(Debug, Clone, Copy)]
pub struct IpRange {
    from: u32,
    to: u32,
}

impl IpRange {
    pub fn new(from: Ipv4Addr, to: Ipv4Addr) -> Result<Self, String> {
        let (from, to) = (u32::from(from), u32::from(to));
        if from > to {
            return Err("The start of the range is after its end".into());
        }
        if to - from >= MAX_ADDRESSES {
            return Err(format!("The range is larger than {MAX_ADDRESSES} addresses"));
        }
        Ok(Self { from, to })
    }

    pub fn contains(&self, ip: Ipv4Addr) -> bool {
        (self.from..=self.to).contains(&u32::from(ip))
    }

    fn len(&self) -> usize {
        (self.to - self.from) as usize + 1
    }

    fn iter(&self) -> impl Iterator<Item = Ipv4Addr> {
        (self.from..=self.to).map(Ipv4Addr::from)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub ip: Ipv4Addr,
    pub ipv6: Vec<String>,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    /// Round trip in milliseconds; `None` if only seen in the ARP table.
    pub ping_ms: Option<f64>,
    pub model: Option<String>,
    pub dns_name: Option<String>,
    pub mdns_names: Vec<String>,
    pub smb_name: Option<String>,
    pub smb_domain: Option<String>,
}

impl Device {
    fn new(ip: Ipv4Addr) -> Self {
        Self {
            ip,
            ipv6: vec![],
            mac: None,
            vendor: None,
            ping_ms: None,
            model: None,
            dns_name: None,
            mdns_names: vec![],
            smb_name: None,
            smb_domain: None,
        }
    }

    fn set_mac(&mut self, mac: [u8; 6]) {
        self.mac = Some(format_mac(mac));
        self.vendor = vendor::lookup(mac).map(Into::into);
    }
}

fn format_mac(mac: [u8; 6]) -> String {
    mac.map(|b| format!("{b:02x}")).join(":")
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ScanEvent {
    /// The current state of a device, sent each time something new is learned.
    Device { device: Device },
    Progress { done: usize, total: usize },
    /// All addresses were probed; names are still being looked up.
    Resolving,
}

/// Everything learned so far. The locks are only held for
/// short, synchronous updates, never across an await.
struct Results<F> {
    range: IpRange,
    emit: F,
    devices: Mutex<BTreeMap<Ipv4Addr, Device>>,
    /// mDNS facts for hosts that have not been confirmed by ping or ARP yet.
    pending: Mutex<BTreeMap<Ipv4Addr, Vec<mdns::Fact>>>,
    discovered: mpsc::UnboundedSender<Ipv4Addr>,
}

impl<F: Fn(ScanEvent)> Results<F> {
    /// Records a live host, applying `change` to it.
    fn confirm(&self, ip: Ipv4Addr, change: impl FnOnce(&mut Device)) {
        let mut devices = self.devices.lock().unwrap();
        let is_new = !devices.contains_key(&ip);
        let device = devices.entry(ip).or_insert_with(|| Device::new(ip));
        change(device);
        if is_new {
            for fact in self.pending.lock().unwrap().remove(&ip).unwrap_or_default() {
                fact.apply(device);
            }
            let _ = self.discovered.send(ip);
        }
        (self.emit)(ScanEvent::Device { device: device.clone() });
    }

    fn mdns_fact(&self, ip: Ipv4Addr, fact: mdns::Fact) {
        if !self.range.contains(ip) {
            return;
        }
        if self.devices.lock().unwrap().contains_key(&ip) {
            self.confirm(ip, |d| fact.apply(d));
        } else {
            self.pending.lock().unwrap().entry(ip).or_default().push(fact);
        }
    }

    fn read_arp(&self, interface_index: u32) {
        for (ip, mac) in arp::table(interface_index) {
            // Broadcast and multicast entries are not devices.
            if !self.range.contains(ip) || mac[0] & 1 != 0 || mac == [0; 6] {
                continue;
            }
            let known = self.devices.lock().unwrap().get(&ip).is_some_and(|d| d.mac.is_some());
            if !known {
                self.confirm(ip, |d| d.set_mac(mac));
            }
        }
    }

    /// Adds IPv6 addresses to known devices with the same MAC address.
    fn read_ipv6(&self, interface_index: u32) {
        for (address, mac) in arp::table6(interface_index) {
            let (address, mac) = (address.to_string(), format_mac(mac));
            let owners: Vec<_> = self
                .devices
                .lock()
                .unwrap()
                .values()
                .filter(|d| d.mac.as_ref() == Some(&mac) && !d.ipv6.contains(&address))
                .map(|d| d.ip)
                .collect();
            for ip in owners {
                self.confirm(ip, |d| d.ipv6.push(address.clone()));
            }
        }
    }
}

pub async fn run(
    interface_name: &str,
    range: IpRange,
    emit: impl Fn(ScanEvent) + Send + Sync,
) -> Result<(), String> {
    let name = interface_name.to_owned();
    let interface = tokio::task::spawn_blocking(move || interfaces::find(&name))
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Interface {interface_name} is not available"))?;
    let own_ip = interface.ipv4[0].addr();
    let index = interface.index;
    let describe = |what: &str, e: std::io::Error| format!("Could not open {what} socket: {e}");

    let pinger = ping::Pinger::new(index, own_ip).map_err(|e| describe("the ICMP", e))?;
    let mdns_names = mdns::NameResolver::new(index, own_ip).map_err(|e| describe("an mDNS", e))?;
    let netbios = netbios::Resolver::new(index, own_ip).map_err(|e| describe("a NetBIOS", e))?;
    let dns = dns::Resolver::new(&interfaces::dns_servers(&interface));

    let (discovered, mut queue) = mpsc::unbounded_channel();
    let results = Results {
        range,
        emit,
        devices: Mutex::default(),
        pending: Mutex::default(),
        discovered,
    };

    for ip in interfaces::own_addresses(&interface, range) {
        results.confirm(ip, |d| {
            if let Some(mac) = interface.mac_addr {
                d.set_mac(mac.octets());
            }
            d.ipv6 = interface.ipv6.iter().map(|n| n.addr().to_string()).collect();
        });
    }

    let total = range.len();
    let sweep = async {
        let mut done = 0;
        let mut pings = stream::iter(range.iter())
            .map(|ip| {
                let pinger = &pinger;
                async move { (ip, pinger.ping(ip).await) }
            })
            .buffer_unordered(PING_CONCURRENCY);
        while let Some((ip, reply)) = pings.next().await {
            if let Some(rtt) = reply {
                results.confirm(ip, |d| d.ping_ms = Some(rtt.as_secs_f64() * 1000.0));
            }
            done += 1;
            if done % 8 == 0 || done == total {
                (results.emit)(ScanEvent::Progress { done, total });
            }
        }
    };
    let watch_arp = async {
        loop {
            sleep(ARP_POLL).await;
            results.read_arp(index);
        }
    };
    let discover = async {
        tokio::select! {
            _ = sweep => {}
            _ = watch_arp => {}
        }
        results.read_arp(index);
        (results.emit)(ScanEvent::Resolving);
    };
    tokio::pin!(discover);

    let look_up = |ip: Ipv4Addr| {
        let (results, dns, mdns_names, netbios) = (&results, &dns, &mdns_names, &netbios);
        async move {
            // Each result is reported as soon as it is known.
            tokio::join!(
                async {
                    if let Some(name) = dns.reverse(ip).await {
                        results.confirm(ip, |d| d.dns_name = Some(name));
                    }
                },
                async {
                    if let Some(name) = mdns_names.reverse(ip).await {
                        results.mdns_fact(ip, mdns::Fact::HostName(name));
                    }
                },
                async {
                    if let Some(names) = netbios.query(ip).await {
                        results.confirm(ip, |d| {
                            d.smb_name = Some(names.name);
                            d.smb_domain = names.domain;
                        });
                    }
                },
            );
        }
    };

    // Drives discovery and the lookups it triggers, until both have run dry.
    let discover_and_look_up = async {
        let mut lookups = stream::FuturesUnordered::new();
        let mut discovering = true;
        loop {
            tokio::select! {
                _ = &mut discover, if discovering => discovering = false,
                Some(ip) = queue.recv(), if lookups.len() < LOOKUP_CONCURRENCY => {
                    lookups.push(look_up(ip));
                }
                Some(()) = lookups.next() => {}
            }
            if !discovering && lookups.is_empty() && queue.is_empty() {
                break;
            }
        }
    };

    let browse = mdns::browse(index, |ip, fact| match ip {
        IpAddr::V4(ip) => results.mdns_fact(ip, fact),
        IpAddr::V6(_) => {}
    });
    // Best effort: many networks have no IPv6.
    let watch_ipv6 = async {
        for round in 0.. {
            if round < 3 {
                #[cfg(unix)]
                let _ = net::ping_ipv6_neighbours(index);
                #[cfg(windows)]
                ping::ping_ipv6_neighbours(index);
            }
            sleep(IPV6_POLL).await;
            results.read_ipv6(index);
        }
    };
    let receive = async {
        tokio::join!(pinger.receive(), mdns_names.receive(), netbios.receive(), watch_ipv6);
    };

    tokio::select! {
        _ = async { tokio::join!(discover_and_look_up, browse) } => {}
        _ = receive => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ranges() {
        let ip = |s: &str| s.parse().unwrap();
        assert_eq!(IpRange::new(ip("10.0.0.1"), ip("10.0.0.254")).unwrap().len(), 254);
        assert!(IpRange::new(ip("10.0.0.2"), ip("10.0.0.1")).is_err());
        assert!(IpRange::new(ip("10.0.0.0"), ip("10.0.255.255")).is_ok());
        assert!(IpRange::new(ip("10.0.0.0"), ip("10.1.0.0")).is_err());
        assert_eq!(IpRange::new(ip("255.255.255.255"), ip("255.255.255.255")).unwrap().iter().count(), 1);
    }
}
