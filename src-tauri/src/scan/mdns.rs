//! Multicast DNS: reverse name lookups and service browsing.

use std::{
    collections::{HashMap, HashSet},
    io,
    net::{IpAddr, Ipv4Addr},
    sync::Mutex,
    time::Duration,
};

use futures::{stream::SelectAll, StreamExt};
use hickory_proto::{
    op::{Message, Query},
    rr::{Name, RData, RecordType},
};
use mdns_sd::{IfKind, ResolvedService, ServiceDaemon, ServiceEvent};
use tokio::{net::UdpSocket, sync::oneshot, time::timeout};

use super::{identify, Device};
use crate::net;

const GROUP: (Ipv4Addr, u16) = (Ipv4Addr::new(224, 0, 0, 251), 5353);
const BROWSE_TIME: Duration = Duration::from_secs(6);

/// Something mDNS revealed about a host.
#[derive(Debug)]
pub enum Fact {
    HostName(String),
    /// A name chosen by a person, such as "Living Room".
    FriendlyName(String),
    Model(identify::Model),
    Ipv6(String),
}

impl Fact {
    pub fn apply(self, device: &mut Device) {
        match self {
            Fact::HostName(name) => {
                if !device.mdns_names.contains(&name) {
                    device.mdns_names.push(name);
                }
            }
            // Friendly names go before host names, since the UI shows the first.
            Fact::FriendlyName(name) => {
                if !device.mdns_names.contains(&name) {
                    let hosts = |n: &String| n.ends_with(".local");
                    let at = device.mdns_names.iter().position(hosts);
                    device.mdns_names.insert(at.unwrap_or(device.mdns_names.len()), name);
                }
            }
            Fact::Model(model) => {
                if device.model.is_none() || model.is_specific {
                    device.model = Some(model.name);
                }
            }
            Fact::Ipv6(ip) => {
                if !device.ipv6.contains(&ip) {
                    device.ipv6.push(ip);
                }
            }
        }
    }
}

/// Asks hosts for their own `.local` name. Queries from an ephemeral port get
/// unicast replies (RFC 6762, section 6.7), so this can share the machine with
/// the system's mDNS service.
pub struct NameResolver {
    socket: UdpSocket,
    waiting: Mutex<HashMap<Name, oneshot::Sender<String>>>,
}

impl NameResolver {
    pub fn new(interface_index: u32, address: Ipv4Addr) -> io::Result<Self> {
        Ok(Self {
            socket: net::udp_on_interface(interface_index, address)?,
            waiting: Mutex::default(),
        })
    }

    /// Needs [`Self::receive`] to be polled at the same time.
    pub async fn reverse(&self, ip: Ipv4Addr) -> Option<String> {
        let name = Name::from(IpAddr::V4(ip)).to_lowercase();
        let mut message = Message::query();
        message.add_query(Query::query(name.clone(), RecordType::PTR));
        let packet = message.to_vec().ok()?;

        let (reply, mut answer) = oneshot::channel();
        self.waiting.lock().unwrap().insert(name.clone(), reply);
        for _ in 0..2 {
            let _ = net::send(&self.socket, &packet, GROUP).await;
            // Some devices only answer when asked directly.
            let _ = net::send(&self.socket, &packet, (ip, GROUP.1)).await;
            if let Ok(name) = timeout(Duration::from_millis(900), &mut answer).await {
                return name.ok();
            }
        }
        self.waiting.lock().unwrap().remove(&name);
        None
    }

    /// Dispatches replies. Never returns.
    pub async fn receive(&self) {
        let mut buffer = [0; 9000];
        loop {
            let Ok((len, _)) = self.socket.recv_from(&mut buffer).await else {
                tokio::time::sleep(Duration::from_millis(20)).await;
                continue;
            };
            let Ok(message) = Message::from_vec(&buffer[..len]) else {
                continue;
            };
            for record in &message.answers {
                let RData::PTR(target) = &record.data else {
                    continue;
                };
                if let Some(reply) = self.waiting.lock().unwrap().remove(&record.name.to_lowercase()) {
                    let _ = reply.send(target.0.to_utf8().trim_end_matches('.').to_owned());
                }
            }
        }
    }
}

/// Stops the daemon's thread even when the scan is cancelled.
struct Daemon(ServiceDaemon);

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

/// Browses every advertised service type for a few seconds. Best effort: names
/// from other sources still work if mDNS is unavailable.
pub async fn browse(interface_index: u32, found: impl Fn(IpAddr, Fact) + Send + Sync) {
    const ALL_TYPES: &str = "_services._dns-sd._udp.local.";

    let Ok(daemon) = ServiceDaemon::new() else {
        return;
    };
    let daemon = Daemon(daemon);
    let _ = daemon.0.disable_interface(IfKind::All);
    let _ = daemon.0.enable_interface(IfKind::IndexV4(interface_index));
    let _ = daemon.0.enable_interface(IfKind::IndexV6(interface_index));

    let Ok(types) = daemon.0.browse(ALL_TYPES) else {
        return;
    };
    let mut events = SelectAll::new();
    events.push(types.into_stream());
    let mut browsing = HashSet::new();

    let _ = timeout(BROWSE_TIME, async {
        while let Some(event) = events.next().await {
            match event {
                // Here the "instance" is itself a service type to browse.
                ServiceEvent::ServiceFound(kind, service) if kind == ALL_TYPES => {
                    if browsing.insert(service.clone()) {
                        if let Ok(instances) = daemon.0.browse(&service) {
                            events.push(instances.into_stream());
                        }
                    }
                }
                ServiceEvent::ServiceResolved(service) => report(&service, &found),
                _ => {}
            }
        }
    })
    .await;
}

fn report(service: &ResolvedService, found: &(impl Fn(IpAddr, Fact) + Send + Sync)) {
    let instance = mdns_sd::instance_name_unescaped(&service.fullname);
    let kind = service.ty_domain.split('.').next().unwrap_or_default();
    let property = |key: &str| service.get_property_val_str(key);
    let ipv6: Vec<_> = service
        .get_addresses()
        .iter()
        .map(|a| a.to_ip_addr())
        .filter(IpAddr::is_ipv6)
        .collect();

    for ip in service.get_addresses_v4() {
        let ip = IpAddr::V4(ip);
        if let Some(name) = identify::friendly_name(kind, &instance, property) {
            found(ip, Fact::FriendlyName(name));
        }
        found(ip, Fact::HostName(service.host.trim_end_matches('.').to_owned()));
        if let Some(model) = identify::model(kind, property) {
            found(ip, Fact::Model(model));
        }
        for address in &ipv6 {
            found(ip, Fact::Ipv6(address.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_names_come_first() {
        let mut device = Device::new(Ipv4Addr::LOCALHOST);
        for fact in [
            Fact::HostName("tv.local".into()),
            Fact::FriendlyName("Lounge".into()),
            Fact::FriendlyName("Lounge TV".into()),
            Fact::HostName("tv.local".into()),
        ] {
            fact.apply(&mut device);
        }
        assert_eq!(device.mdns_names, ["Lounge", "Lounge TV", "tv.local"]);
    }
}
