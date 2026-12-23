//! TCP connect scan of a single host.

use std::{collections::BTreeSet, io, net::Ipv4Addr, time::Duration};

use futures::{stream, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::time::timeout;

use crate::net;

/// macOS gives GUI apps a soft limit of 256 open files, so stay well below it.
const CONCURRENCY: usize = 100;
const TIMEOUT: Duration = Duration::from_millis(600);

/// Commonly open ports, used by the quick scan and to label results.
const SERVICES: &[(u16, &str)] = &[
    (21, "ftp"), (22, "ssh"), (23, "telnet"), (25, "smtp"), (53, "dns"), (80, "http"),
    (81, "http"), (88, "kerberos"), (110, "pop3"), (111, "rpcbind"), (135, "msrpc"),
    (139, "netbios"), (143, "imap"), (389, "ldap"), (443, "https"), (445, "smb"),
    (465, "smtps"), (515, "lpd"), (548, "afp"), (554, "rtsp"), (587, "submission"),
    (631, "ipp"), (636, "ldaps"), (873, "rsync"), (993, "imaps"), (995, "pop3s"),
    (1080, "socks"), (1400, "sonos"), (1433, "mssql"), (1521, "oracle"), (1723, "pptp"),
    (1880, "node-red"), (1883, "mqtt"), (2049, "nfs"), (2375, "docker"), (3000, "http"),
    (3128, "proxy"), (3306, "mysql"), (3389, "rdp"), (3689, "daap"), (5000, "http"),
    (5001, "http"), (5353, "mdns"), (5432, "postgres"), (5555, "adb"), (5672, "amqp"),
    (5900, "vnc"), (5984, "couchdb"), (6053, "esphome"), (6379, "redis"), (7000, "airplay"),
    (7443, "https"), (8000, "http"), (8006, "proxmox"), (8008, "http"), (8009, "cast"),
    (8080, "http"), (8081, "http"), (8086, "influxdb"), (8123, "home-assistant"),
    (8443, "https"), (8883, "mqtts"), (8888, "http"), (9000, "http"), (9090, "http"),
    (9100, "printer"), (9200, "elasticsearch"), (10000, "webmin"), (11434, "ollama"),
    (27017, "mongodb"), (32400, "plex"), (51827, "homekit"), (62078, "ios-sync"),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PortSelection {
    Common,
    All,
    /// Inclusive ranges; a single port is a range of one.
    Custom { ranges: Vec<(u16, u16)> },
}

impl PortSelection {
    fn ports(self) -> Vec<u16> {
        match self {
            Self::Common => SERVICES.iter().map(|(p, _)| *p).collect(),
            Self::All => (1..=u16::MAX).collect(),
            Self::Custom { ranges } => {
                let ports: BTreeSet<u16> = ranges.into_iter().flat_map(|(a, b)| a.max(1)..=b).collect();
                ports.into_iter().collect()
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PortEvent {
    Open { port: u16, service: Option<&'static str> },
    Progress { done: usize, total: usize },
}

enum Probe {
    Open,
    /// The host answered that nothing listens there.
    Closed,
    NoAnswer,
    /// The connection could not even be attempted.
    Failed(io::Error),
}

async fn probe(ip: Ipv4Addr, port: u16) -> Probe {
    match timeout(TIMEOUT, net::connect(ip, port)).await {
        Ok(Ok(_)) => Probe::Open,
        Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionRefused => Probe::Closed,
        Ok(Err(e)) if e.kind() == io::ErrorKind::ConnectionReset => Probe::Closed,
        Ok(Err(e)) => Probe::Failed(e),
        Err(_) => Probe::NoAnswer,
    }
}

/// Fails if the host answered on no port at all, since "nothing is open" would
/// then be a guess.
pub async fn scan(
    ip: Ipv4Addr,
    selection: PortSelection,
    emit: impl Fn(PortEvent) + Send + Sync,
) -> Result<(), String> {
    let ports = selection.ports();
    let total = ports.len();
    let mut results = stream::iter(ports)
        .map(|port| async move { (port, probe(ip, port).await) })
        .buffer_unordered(CONCURRENCY);

    let (mut done, mut answered, mut failure) = (0, false, None);
    while let Some((port, result)) = results.next().await {
        done += 1;
        match result {
            Probe::Open => {
                answered = true;
                let service = SERVICES.iter().find(|(p, _)| *p == port).map(|(_, s)| *s);
                emit(PortEvent::Open { port, service });
            }
            Probe::Closed => answered = true,
            Probe::NoAnswer => {}
            Probe::Failed(e) => failure = Some(e),
        }
        if done % 50 == 0 || done == total {
            emit(PortEvent::Progress { done, total });
        }
    }
    match failure {
        _ if answered => Ok(()),
        Some(e) => Err(format!("Could not connect to {ip}: {e}. {}", blocked_hint())),
        None => Err(format!(
            "{ip} did not answer on any of the {total} ports. It may drop unwanted connections, or a firewall may be blocking DanScan."
        )),
    }
}

fn blocked_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "Check that DanScan is allowed in System Settings › Privacy & Security › Local Network, and in any firewall app."
    } else {
        "Check the network connection and any firewall."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_frontends_selections() {
        let ports = |json| serde_json::from_str::<PortSelection>(json).unwrap().ports();
        assert!(ports(r#"{"type":"common"}"#).contains(&443));
        assert_eq!(ports(r#"{"type":"all"}"#).len(), 65535);
        let custom = r#"{"type":"custom","ranges":[[80,82],[22,22],[81,83]]}"#;
        assert_eq!(ports(custom), [22, 80, 81, 82, 83]);
    }

    #[tokio::test]
    async fn tells_closed_ports_from_no_connection() {
        let port = |p| PortSelection::Custom { ranges: vec![(p, p)] };
        // Nothing listens on port 1 here, but this machine says so.
        assert!(scan(Ipv4Addr::LOCALHOST, port(1), |_| {}).await.is_ok());
        // Connecting to the broadcast address is refused by the OS itself.
        assert!(scan(Ipv4Addr::BROADCAST, port(1), |_| {}).await.is_err());
    }
}
