//! NetBIOS node status queries (RFC 1002), which reveal SMB names.

use std::{
    collections::HashMap,
    io,
    net::{IpAddr, Ipv4Addr},
    sync::Mutex,
    time::Duration,
};

use tokio::{net::UdpSocket, sync::oneshot, time::timeout};

use crate::net;

const PORT: u16 = 137;
const NBSTAT: [u8; 2] = [0x00, 0x21];

#[derive(Debug, PartialEq)]
pub struct Names {
    pub name: String,
    pub domain: Option<String>,
}

pub struct Resolver {
    socket: UdpSocket,
    waiting: Mutex<HashMap<Ipv4Addr, oneshot::Sender<Names>>>,
}

impl Resolver {
    pub fn new(interface_index: u32, address: Ipv4Addr) -> io::Result<Self> {
        Ok(Self {
            socket: net::udp_on_interface(interface_index, address)?,
            waiting: Mutex::default(),
        })
    }

    /// Needs [`Self::receive`] to be polled at the same time.
    pub async fn query(&self, ip: Ipv4Addr) -> Option<Names> {
        let (reply, mut answer) = oneshot::channel();
        self.waiting.lock().unwrap().insert(ip, reply);
        for _ in 0..2 {
            let _ = net::send(&self.socket, &request(), (ip, PORT)).await;
            if let Ok(names) = timeout(Duration::from_millis(700), &mut answer).await {
                return names.ok();
            }
        }
        self.waiting.lock().unwrap().remove(&ip);
        None
    }

    /// Dispatches replies. Never returns.
    pub async fn receive(&self) {
        let mut buffer = [0; 2048];
        loop {
            match self.socket.recv_from(&mut buffer).await {
                Ok((len, from)) => {
                    let (IpAddr::V4(ip), Some(names)) = (from.ip(), parse(&buffer[..len])) else {
                        continue;
                    };
                    if let Some(reply) = self.waiting.lock().unwrap().remove(&ip) {
                        let _ = reply.send(names);
                    }
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
    }
}

fn request() -> Vec<u8> {
    let mut packet = vec![0x4c, 0x53, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    // The wildcard name "*", padded with zeros to 16 bytes and written as
    // one letter per nibble.
    packet.push(32);
    packet.extend(b"CK");
    packet.extend([b'A'; 30]);
    packet.push(0);
    packet.extend(NBSTAT);
    packet.extend([0, 1]);
    packet
}

fn parse(packet: &[u8]) -> Option<Names> {
    const HEADER: usize = 12;
    const ENTRY: usize = 18;
    const GROUP: u8 = 0x80;

    // One answer: its name (34 bytes, or a 2 byte pointer), type, class, TTL
    // and length, then the count and the list of names.
    let answer = packet.get(HEADER..)?;
    let name_len = if *answer.first()? & 0xc0 == 0xc0 { 2 } else { 34 };
    let answer = answer.get(name_len..)?;
    if answer.get(..2)? != NBSTAT {
        return None;
    }
    let count = *answer.get(10)? as usize;
    let (mut name, mut domain) = (None, None);
    for entry in answer.get(11..)?.chunks_exact(ENTRY).take(count) {
        // Suffix 0x00 marks the workstation name and its workgroup.
        if entry[15] != 0 {
            continue;
        }
        let text = String::from_utf8_lossy(&entry[..15]).trim().to_owned();
        let slot = if entry[16] & GROUP != 0 { &mut domain } else { &mut name };
        slot.get_or_insert(text);
    }
    Some(Names { name: name?, domain })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_node_status() {
        let mut packet = vec![0; 12];
        packet.push(32);
        packet.extend([b'A'; 32]);
        packet.push(0);
        packet.extend(NBSTAT);
        packet.extend([0, 1, 0, 0, 0, 0, 0, 55]);
        packet.push(3);
        for (name, suffix, flags) in [("HA", 0, 4), ("HA", 0x20, 4), ("WORKGROUP", 0, 0x84)] {
            packet.extend(format!("{name:<15}").bytes());
            packet.extend([suffix, flags, 0]);
        }
        let expected = Names { name: "HA".into(), domain: Some("WORKGROUP".into()) };
        assert_eq!(parse(&packet), Some(expected));
        for cut in 0..packet.len() {
            parse(&packet[..cut]);
        }
    }
}
