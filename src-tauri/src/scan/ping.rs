use std::{
    collections::HashMap,
    io,
    net::{IpAddr, Ipv4Addr},
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use tokio::{net::UdpSocket, sync::oneshot, time::timeout};

use crate::net;

/// Linux holds pings to absent hosts in the socket's send buffer until ARP gives
/// up, about 3 seconds later. One buffer is too small for a burst of them.
const SOCKETS: usize = 8;

const ECHO_REPLY: u8 = 0;
const ECHO_REQUEST: u8 = 8;
/// The first attempt usually pays for ARP resolution, so allow a second one.
const ATTEMPTS: [Duration; 2] = [Duration::from_millis(500), Duration::from_millis(900)];

struct Waiting {
    sent: [Option<Instant>; ATTEMPTS.len()],
    reply: oneshot::Sender<Duration>,
}

pub struct Pinger {
    sockets: Vec<UdpSocket>,
    /// Sent as the payload. macOS shows us replies meant for other programs.
    token: [u8; 8],
    waiting: Mutex<HashMap<Ipv4Addr, Waiting>>,
}

impl Pinger {
    pub fn new(interface_index: u32, _own_ip: Ipv4Addr) -> io::Result<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        Ok(Self {
            sockets: (0..SOCKETS)
                .map(|_| net::icmp_on_interface(interface_index))
                .collect::<Result<_, _>>()?,
            token: (now.as_nanos() as u64).to_be_bytes(),
            waiting: Mutex::default(),
        })
    }

    /// Needs [`Self::receive`] to be polled at the same time.
    pub async fn ping(&self, ip: Ipv4Addr) -> Option<Duration> {
        let socket = &self.sockets[usize::from(ip.octets()[3]) % SOCKETS];
        let (reply, mut answer) = oneshot::channel();
        let sent = [None; ATTEMPTS.len()];
        self.waiting.lock().unwrap().insert(ip, Waiting { sent, reply });
        for (attempt, wait) in ATTEMPTS.into_iter().enumerate() {
            self.mark_sent(ip, attempt);
            // Errors such as "host is down" are normal; the reply, or its
            // absence, decides.
            let _ = net::send(socket, &request(attempt as u16, &self.token), (ip, 0)).await;
            if let Ok(rtt) = timeout(wait, &mut answer).await {
                return rtt.ok();
            }
        }
        self.waiting.lock().unwrap().remove(&ip);
        None
    }

    fn mark_sent(&self, ip: Ipv4Addr, attempt: usize) {
        if let Some(waiting) = self.waiting.lock().unwrap().get_mut(&ip) {
            waiting.sent[attempt] = Some(Instant::now());
        }
    }

    /// Dispatches replies. Never returns.
    pub async fn receive(&self) {
        futures::future::join_all(self.sockets.iter().map(|socket| self.receive_on(socket))).await;
    }

    async fn receive_on(&self, socket: &UdpSocket) {
        let mut buffer = [0; 1500];
        loop {
            let Ok((len, from)) = socket.recv_from(&mut buffer).await else {
                tokio::time::sleep(Duration::from_millis(5)).await;
                continue;
            };
            let (IpAddr::V4(ip), Some(attempt)) = (from.ip(), parse(&buffer[..len], &self.token))
            else {
                continue;
            };
            if let Some(waiting) = self.waiting.lock().unwrap().remove(&ip) {
                let sent = waiting.sent.get(attempt as usize).copied().flatten();
                let _ = waiting.reply.send(sent.map_or(Duration::ZERO, |s| s.elapsed()));
            }
        }
    }
}

fn request(sequence: u16, token: &[u8; 8]) -> Vec<u8> {
    // Type, code, checksum (2), identifier (2, replaced by Linux), sequence (2).
    let mut packet = vec![ECHO_REQUEST, 0, 0, 0, b'L', b'S'];
    packet.extend(sequence.to_be_bytes());
    packet.extend(token);
    let sum = checksum(&packet).to_be_bytes();
    packet[2..4].copy_from_slice(&sum);
    packet
}

/// The sequence number, if this is a reply to one of our requests.
fn parse(packet: &[u8], token: &[u8; 8]) -> Option<u16> {
    // macOS includes the IPv4 header, Linux does not. An echo reply starts with
    // a zero byte, so the two cannot be confused.
    let first = *packet.first()?;
    let header = if first >> 4 == 4 { usize::from(first & 0x0f) * 4 } else { 0 };
    let icmp = packet.get(header..)?;
    if *icmp.first()? != ECHO_REPLY || icmp.get(8..16)? != token {
        return None;
    }
    Some(u16::from_be_bytes([icmp[6], icmp[7]]))
}

/// RFC 1071, for packets of even length.
fn checksum(packet: &[u8]) -> u16 {
    let mut sum: u32 = packet
        .chunks_exact(2)
        .map(|pair| u32::from(u16::from_be_bytes([pair[0], pair[1]])))
        .sum();
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pings_this_machine() {
        // Some Linux systems do not allow unprivileged pings.
        let Ok(pinger) = Pinger::new(0, Ipv4Addr::LOCALHOST) else {
            return;
        };
        let reply = tokio::select! {
            reply = pinger.ping(Ipv4Addr::LOCALHOST) => reply,
            _ = pinger.receive() => None,
        };
        assert!(reply.is_some());
    }

    #[test]
    fn builds_and_parses_packets() {
        let token = *b"12345678";
        let mut packet = request(1, &token);
        // A packet with a correct checksum sums to zero.
        assert_eq!(checksum(&packet), 0);
        assert_eq!(parse(&packet, &token), None, "a request is not a reply");

        packet[0] = ECHO_REPLY;
        assert_eq!(parse(&packet, &token), Some(1));
        assert_eq!(parse(&packet, b"someoneX"), None);

        let mut with_header = vec![0x45; 20];
        with_header.extend(&packet);
        assert_eq!(parse(&with_header, &token), Some(1));
        for cut in 0..with_header.len() {
            assert_eq!(parse(&with_header[..cut], &token), None);
        }
    }
}
