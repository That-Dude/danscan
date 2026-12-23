//! Reads the operating system's neighbour tables: ARP for IPv4, NDP for IPv6.

use std::net::{Ipv4Addr, Ipv6Addr};

pub type Entry = (Ipv4Addr, [u8; 6]);
pub type Entry6 = (Ipv6Addr, [u8; 6]);

/// Resolved entries learned on one interface. Empty if the table is unreadable.
#[cfg(target_os = "macos")]
pub fn table(interface_index: u32) -> Vec<Entry> {
    parse_routes(&dump_routes(libc::AF_INET).unwrap_or_default(), interface_index)
        .into_iter()
        .filter_map(|(host, mac)| Some((<[u8; 4]>::try_from(host.get(4..8)?).ok()?.into(), mac)))
        .collect()
}

/// The IPv6 counterpart of [`table`].
#[cfg(target_os = "macos")]
pub fn table6(interface_index: u32) -> Vec<Entry6> {
    parse_routes(&dump_routes(libc::AF_INET6).unwrap_or_default(), interface_index)
        .into_iter()
        .filter_map(|(host, mac)| {
            let mut ip: [u8; 16] = host.get(8..24)?.try_into().ok()?;
            // BSD hides the interface index inside link-local addresses.
            if ip[0] == 0xfe && ip[1] & 0xc0 == 0x80 {
                ip[2..4].fill(0);
            }
            Some((ip.into(), mac))
        })
        .collect()
}

/// Fetches the link-layer routes, which is how BSD exposes its neighbour tables.
#[cfg(target_os = "macos")]
fn dump_routes(family: libc::c_int) -> std::io::Result<Vec<u8>> {
    use std::{io::Error, ptr::null_mut};

    let mut mib = [
        libc::CTL_NET,
        libc::PF_ROUTE,
        0,
        family,
        libc::NET_RT_FLAGS,
        libc::RTF_LLINFO,
    ];
    let mut sysctl = |buffer: *mut libc::c_void, len: &mut usize| {
        // SAFETY: `mib` is valid for its length, and `buffer` is either null
        // (size query) or writable for `len` bytes.
        match unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as _, buffer, len, null_mut(), 0) } {
            0 => Ok(()),
            _ => Err(Error::last_os_error()),
        }
    };
    let mut len = 0;
    sysctl(null_mut(), &mut len)?;
    // The table can grow between the two calls.
    len += 16 * 1024;
    let mut buffer = vec![0u8; len];
    sysctl(buffer.as_mut_ptr().cast(), &mut len)?;
    buffer.truncate(len);
    Ok(buffer)
}

/// Each message is an `rt_msghdr`, a `sockaddr_in` or `sockaddr_in6` (the host)
/// and a `sockaddr_dl` (its MAC address, empty while unresolved). Returns the raw
/// host address structure with its MAC address.
#[cfg(target_os = "macos")]
fn parse_routes(mut data: &[u8], interface_index: u32) -> Vec<(&[u8], [u8; 6])> {
    const HEADER: usize = std::mem::size_of::<libc::rt_msghdr>();

    let mut entries = vec![];
    while data.len() >= 2 {
        let len = u16::from_ne_bytes([data[0], data[1]]) as usize;
        if len == 0 || len > data.len() {
            break;
        }
        let (message, rest) = data.split_at(len);
        data = rest;
        entries.extend(parse_route(message, HEADER, interface_index));
    }
    entries
}

#[cfg(target_os = "macos")]
fn parse_route(message: &[u8], header: usize, interface_index: u32) -> Option<(&[u8], [u8; 6])> {
    let index = u16::from_ne_bytes([*message.get(4)?, *message.get(5)?]);
    if u32::from(index) != interface_index {
        return None;
    }
    let host = message.get(header..)?;
    // Socket addresses are padded to a multiple of 4 bytes.
    let link = host.get((*host.first()? as usize).next_multiple_of(4)..)?;
    // sockaddr_dl: len, family, index(2), type, name len, address len, selector len, data
    let (name_len, address_len) = (*link.get(5)? as usize, *link.get(6)?);
    if link[1] as i32 != libc::AF_LINK || address_len != 6 {
        return None;
    }
    let mac = link.get(8 + name_len..14 + name_len)?.try_into().ok()?;
    Some((host, mac))
}

#[cfg(target_os = "linux")]
pub fn table(interface_index: u32) -> Vec<Entry> {
    netlink::neighbours(libc::AF_INET, interface_index)
        .into_iter()
        .filter_map(|(ip, mac)| Some((<[u8; 4]>::try_from(ip).ok()?.into(), mac)))
        .collect()
}

/// The IPv6 counterpart of [`table`].
#[cfg(target_os = "linux")]
pub fn table6(interface_index: u32) -> Vec<Entry6> {
    netlink::neighbours(libc::AF_INET6, interface_index)
        .into_iter()
        .filter_map(|(ip, mac)| Some((<[u8; 16]>::try_from(ip).ok()?.into(), mac)))
        .collect()
}

/// Linux's neighbour tables, read over a routing netlink socket.
#[cfg(any(target_os = "linux", test))]
mod netlink {
    const HEADER: usize = 16;
    const NEW_NEIGHBOUR: u16 = 28;
    const DONE: u16 = 3;
    const ERROR: u16 = 2;

    /// Raw address bytes with the MAC address.
    pub type Neighbour = (Vec<u8>, [u8; 6]);

    /// Resolved neighbours on one interface. Empty if they cannot be read.
    #[cfg(target_os = "linux")]
    pub fn neighbours(family: libc::c_int, interface_index: u32) -> Vec<Neighbour> {
        dump(family, interface_index).unwrap_or_default()
    }

    #[cfg(target_os = "linux")]
    fn dump(family: libc::c_int, interface_index: u32) -> std::io::Result<Vec<Neighbour>> {
        use std::io::Read;

        use socket2::{Domain, Protocol, Socket, Type};

        const GET_NEIGHBOURS: u16 = 30;
        const REQUEST_DUMP: u16 = 0x301;

        let mut socket = Socket::new(
            Domain::from(libc::AF_NETLINK),
            Type::RAW,
            Some(Protocol::from(libc::NETLINK_ROUTE)),
        )?;
        // The kernel answers at once; this only guards against a hang.
        socket.set_read_timeout(Some(std::time::Duration::from_millis(500)))?;

        // nlmsghdr: length, type, flags, sequence, port. Then an ndmsg: family
        // and 11 zero bytes.
        let mut request = vec![];
        request.extend((HEADER as u32 + 12).to_ne_bytes());
        request.extend(GET_NEIGHBOURS.to_ne_bytes());
        request.extend(REQUEST_DUMP.to_ne_bytes());
        request.extend([0; 8]);
        request.push(family as u8);
        request.extend([0; 11]);
        socket.send(&request)?;

        let mut found = vec![];
        let mut buffer = vec![0; 64 * 1024];
        loop {
            let len = socket.read(&mut buffer)?;
            if len == 0 || parse(&buffer[..len], interface_index, &mut found) {
                return Ok(found);
            }
        }
    }

    /// Reads one datagram of messages. Returns whether the dump is complete.
    pub fn parse(mut data: &[u8], interface_index: u32, found: &mut Vec<Neighbour>) -> bool {
        while data.len() >= HEADER {
            let len = u32::from_ne_bytes(data[..4].try_into().unwrap()) as usize;
            let kind = u16::from_ne_bytes([data[4], data[5]]);
            if len < HEADER || len > data.len() || kind == DONE || kind == ERROR {
                return true;
            }
            if kind == NEW_NEIGHBOUR {
                found.extend(parse_neighbour(&data[HEADER..len], interface_index));
            }
            data = &data[len.next_multiple_of(4).min(data.len())..];
        }
        false
    }

    /// An ndmsg (family, 3 bytes padding, interface, state, flags, type)
    /// followed by attributes (length, type, value).
    fn parse_neighbour(message: &[u8], interface_index: u32) -> Option<Neighbour> {
        const ADDRESS: u16 = 1;
        const LINK_ADDRESS: u16 = 2;
        // Reachable, stale, delay, probe or permanent: the MAC address is known.
        const RESOLVED: u16 = 0x02 | 0x04 | 0x08 | 0x10 | 0x80;

        let index = u32::from_ne_bytes(message.get(4..8)?.try_into().ok()?);
        let state = u16::from_ne_bytes(message.get(8..10)?.try_into().ok()?);
        if index != interface_index || state & RESOLVED == 0 {
            return None;
        }
        let (mut ip, mut mac) = (None, None);
        let mut attributes = message.get(12..)?;
        while attributes.len() >= 4 {
            let len = u16::from_ne_bytes([attributes[0], attributes[1]]) as usize;
            let value = attributes.get(4..len)?;
            match u16::from_ne_bytes([attributes[2], attributes[3]]) {
                ADDRESS => ip = Some(value.to_vec()),
                LINK_ADDRESS => mac = value.try_into().ok(),
                _ => {}
            }
            attributes = &attributes[len.next_multiple_of(4).min(attributes.len())..];
        }
        Some((ip?, mac?))
    }
}

#[cfg(windows)]
pub fn table(interface_index: u32) -> Vec<Entry> {
    windows::neighbours(interface_index).0
}

/// The IPv6 counterpart of [`table`].
#[cfg(windows)]
pub fn table6(interface_index: u32) -> Vec<Entry6> {
    windows::neighbours(interface_index).1
}

#[cfg(windows)]
mod windows {
    use std::ptr::null_mut;

    use windows_sys::Win32::{
        NetworkManagement::IpHelper::{FreeMibTable, GetIpNetTable2},
        Networking::WinSock::{
            NlnsDelay, NlnsPermanent, NlnsProbe, NlnsReachable, NlnsStale, AF_INET, AF_INET6, AF_UNSPEC,
        },
    };

    use super::{Entry, Entry6};

    /// Resolved neighbours on one interface. Empty if they cannot be read.
    pub fn neighbours(interface_index: u32) -> (Vec<Entry>, Vec<Entry6>) {
        let (mut v4, mut v6) = (vec![], vec![]);
        let mut table = null_mut();
        // SAFETY: on success `table` points to `NumEntries` rows, which stay
        // valid until FreeMibTable. The family says which address is set.
        unsafe {
            if GetIpNetTable2(AF_UNSPEC, &mut table) != 0 {
                return (v4, v6);
            }
            let first = (&raw const (*table).Table).cast();
            let rows: &[windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPNET_ROW2] =
                std::slice::from_raw_parts(first, (*table).NumEntries as usize);
            for row in rows {
                let resolved = [NlnsProbe, NlnsDelay, NlnsStale, NlnsReachable, NlnsPermanent];
                if row.InterfaceIndex != interface_index
                    || row.PhysicalAddressLength != 6
                    || !resolved.contains(&row.State)
                {
                    continue;
                }
                let mut mac = [0; 6];
                mac.copy_from_slice(&row.PhysicalAddress[..6]);
                match row.Address.si_family {
                    AF_INET => {
                        let ip = row.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes();
                        v4.push((ip.into(), mac));
                    }
                    AF_INET6 => v6.push((row.Address.Ipv6.sin6_addr.u.Byte.into(), mac)),
                    _ => {}
                }
            }
            FreeMibTable(table.cast());
        }
        // Multicast groups are listed as permanent neighbours.
        v6.retain(|(ip, _)| !ip.is_multicast());
        (v4, v6)
    }

    #[test]
    fn reads_every_interface() {
        for index in 0..50 {
            neighbours(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One RTM_NEWNEIGH message.
    fn neighbour(index: u32, state: u16, ip: &[u8], mac: &[u8]) -> Vec<u8> {
        let mut body = vec![2, 0, 0, 0];
        body.extend(index.to_ne_bytes());
        body.extend(state.to_ne_bytes());
        body.extend([0, 1]);
        for (kind, value) in [(1u16, ip), (2, mac)] {
            body.extend((value.len() as u16 + 4).to_ne_bytes());
            body.extend(kind.to_ne_bytes());
            body.extend(value);
            body.resize(body.len().next_multiple_of(4), 0);
        }
        let mut message = (body.len() as u32 + 16).to_ne_bytes().to_vec();
        message.extend(28u16.to_ne_bytes());
        message.extend([0; 10]);
        message.extend(body);
        message
    }

    #[test]
    fn parses_linux_neighbours() {
        let mac = [0, 0x11, 0x22, 0xaa, 0xbb, 0xcc];
        let data = [
            neighbour(2, 0x04, &[192, 168, 0, 1], &mac),
            neighbour(2, 0x20, &[192, 168, 0, 2], &mac), // failed
            neighbour(3, 0x02, &[192, 168, 0, 3], &mac), // other interface
            neighbour(2, 0x02, &[0xfe; 16], &mac),
        ]
        .concat();
        let mut found = vec![];
        assert!(!netlink::parse(&data, 2, &mut found));
        assert_eq!(found, [(vec![192, 168, 0, 1], mac), (vec![0xfe; 16], mac)]);
        for cut in 0..data.len() {
            netlink::parse(&data[..cut], 2, &mut vec![]);
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_and_tolerates_truncated_macos_table() {
        let data = [dump_routes(libc::AF_INET).unwrap(), dump_routes(libc::AF_INET6).unwrap()].concat();
        for cut in 0..data.len().min(2000) {
            parse_routes(&data[..cut], 1);
        }
    }
}
