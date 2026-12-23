//! Reverse lookups against the network's DNS servers.

use std::{
    net::{IpAddr, Ipv4Addr},
    time::Duration,
};

use hickory_resolver::{
    config::{NameServerConfig, ResolverConfig},
    net::runtime::TokioRuntimeProvider,
    proto::rr::RData,
    TokioResolver,
};

pub struct Resolver(Option<TokioResolver>);

impl Resolver {
    /// Prefers the servers handed out on the scanned network, since a VPN's
    /// resolver knows nothing about local names. Falls back to the system's.
    pub fn new(servers: &[IpAddr]) -> Self {
        let builder = if servers.is_empty() {
            TokioResolver::builder_tokio().ok()
        } else {
            let servers = servers.iter().map(|ip| NameServerConfig::udp_and_tcp(*ip)).collect();
            Some(TokioResolver::builder_with_config(
                ResolverConfig::from_parts(None, vec![], servers),
                TokioRuntimeProvider::default(),
            ))
        };
        Self(builder.and_then(|mut builder| {
            let options = builder.options_mut();
            options.timeout = Duration::from_millis(1500);
            options.attempts = 1;
            builder.build().ok()
        }))
    }

    pub async fn reverse(&self, ip: Ipv4Addr) -> Option<String> {
        let lookup = self.0.as_ref()?.reverse_lookup(IpAddr::V4(ip)).await.ok()?;
        lookup.answers().iter().find_map(|record| match &record.data {
            RData::PTR(name) => Some(name.0.to_utf8().trim_end_matches('.').to_owned()),
            _ => None,
        })
    }
}
