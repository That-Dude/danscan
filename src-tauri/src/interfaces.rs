use std::net::{IpAddr, Ipv4Addr};

use netdev::Interface;
use serde::Serialize;

use crate::scan::IpRange;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceInfo {
    /// What the system calls it. On Windows this is an opaque id.
    pub name: String,
    /// What to call it in the UI.
    pub label: String,
    pub friendly_name: Option<String>,
    pub mac: Option<String>,
    pub ip: Ipv4Addr,
    pub mask: Ipv4Addr,
    pub gateway: Option<Ipv4Addr>,
    pub is_default: bool,
    /// Suggested scan range.
    pub from: Ipv4Addr,
    pub to: Ipv4Addr,
}

/// Interfaces that can be scanned (up, with an IPv4 address), default route first.
pub fn list() -> Vec<InterfaceInfo> {
    let mut found: Vec<_> = usable().iter().filter_map(describe).collect();
    found.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.cmp(&b.name))
    });
    found
}

pub fn find(name: &str) -> Option<Interface> {
    usable().into_iter().find(|i| i.name == name)
}

fn usable() -> Vec<Interface> {
    netdev::get_interfaces()
        .into_iter()
        .filter(|i| i.is_up() && !i.is_loopback() && !i.ipv4.is_empty())
        .collect()
}

fn describe(interface: &Interface) -> Option<InterfaceInfo> {
    let net = interface.ipv4.first()?;
    let (from, to) = guess_range(net.addr(), net.prefix_len());
    Some(InterfaceInfo {
        name: interface.name.clone(),
        label: match &interface.friendly_name {
            Some(friendly) if cfg!(windows) => friendly.clone(),
            _ => interface.name.clone(),
        },
        friendly_name: interface.friendly_name.clone(),
        mac: interface.mac_addr.map(|m| m.to_string()),
        ip: net.addr(),
        mask: net.netmask(),
        gateway: interface
            .gateway
            .as_ref()
            .and_then(|g| g.ipv4.first().copied()),
        is_default: interface.default,
        from,
        to,
    })
}

/// The usable hosts of the interface's subnet. Subnets larger than /20 (4094
/// hosts) are narrowed to the /24 around our own address; the user can widen
/// that in the config dialog.
fn guess_range(ip: Ipv4Addr, prefix: u8) -> (Ipv4Addr, Ipv4Addr) {
    if prefix >= 31 {
        return (ip, ip);
    }
    let prefix = if prefix < 20 { 24 } else { prefix };
    let mask = u32::MAX << (32 - prefix);
    let network = u32::from(ip) & mask;
    let broadcast = network | !mask;
    ((network + 1).into(), (broadcast - 1).into())
}

/// Our own IPv4 addresses on `interface` that are inside `range`.
pub fn own_addresses(interface: &Interface, range: IpRange) -> Vec<Ipv4Addr> {
    interface
        .ipv4
        .iter()
        .map(|n| n.addr())
        .filter(|ip| range.contains(*ip))
        .collect()
}

pub fn dns_servers(interface: &Interface) -> Vec<IpAddr> {
    interface.dns_servers.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guess(ip: &str, prefix: u8) -> (String, String) {
        let (a, b) = guess_range(ip.parse().unwrap(), prefix);
        (a.to_string(), b.to_string())
    }

    #[test]
    fn guesses_subnet_hosts() {
        assert_eq!(guess("192.168.0.42", 24), ("192.168.0.1".into(), "192.168.0.254".into()));
        assert_eq!(guess("10.0.5.9", 22), ("10.0.4.1".into(), "10.0.7.254".into()));
    }

    #[test]
    fn narrows_huge_subnets_and_handles_point_to_point() {
        assert_eq!(guess("10.1.2.3", 8), ("10.1.2.1".into(), "10.1.2.254".into()));
        assert_eq!(guess("100.64.0.7", 32), ("100.64.0.7".into(), "100.64.0.7".into()));
    }
}
