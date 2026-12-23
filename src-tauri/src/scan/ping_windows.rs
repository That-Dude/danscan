//! Pings through the Windows ICMP service, which needs no administrator rights.

use std::{
    ffi::c_void,
    io,
    net::Ipv4Addr,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use tokio::{
    sync::Mutex,
    task::spawn_blocking,
    time::{interval, Interval},
};
use windows_sys::Win32::{
    Foundation::{HANDLE, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{
        Icmp6CreateFile, Icmp6SendEcho2, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho2Ex,
        ICMP_ECHO_REPLY,
    },
    Networking::WinSock::{AF_INET6, SOCKADDR_IN6},
};

/// The first attempt usually pays for ARP resolution, so allow a second one.
const ATTEMPTS: [u32; 2] = [500, 900];
/// Pause between addresses. Windows broadcasts an ARP request for each one it
/// does not know yet, and some network switches ignore those that come in a
/// burst, so they were missing from a first scan. At 15 ms some still were.
const SPACING: Duration = Duration::from_millis(20);
const PAYLOAD: [u8; 8] = *b"danscan!";

/// Room for a few replies, aligned for the structures Windows writes there.
type ReplyBuffer = [u64; 64];

struct Icmp(HANDLE);

impl Icmp {
    fn new(handle: HANDLE) -> io::Result<Self> {
        match handle {
            INVALID_HANDLE_VALUE => Err(io::Error::last_os_error()),
            handle => Ok(Self(handle)),
        }
    }
}

impl Drop for Icmp {
    fn drop(&mut self) {
        // SAFETY: the handle is open and owned by this value.
        unsafe { IcmpCloseHandle(self.0) };
    }
}

pub struct Pinger {
    own_ip: Ipv4Addr,
    pace: Mutex<Interval>,
}

impl Pinger {
    pub fn new(_interface_index: u32, own_ip: Ipv4Addr) -> io::Result<Self> {
        // Report a missing ICMP service now, not once per address.
        // SAFETY: takes no arguments.
        Icmp::new(unsafe { IcmpCreateFile() })?;
        Ok(Self { own_ip, pace: Mutex::new(interval(SPACING)) })
    }

    pub async fn ping(&self, ip: Ipv4Addr) -> Option<Duration> {
        self.pace.lock().await.tick().await;
        let own_ip = self.own_ip;
        // The call blocks, so each ping runs on a thread of Tokio's pool.
        let attempts = move || ATTEMPTS.into_iter().find_map(|wait| ping_once(own_ip, ip, wait));
        spawn_blocking(attempts).await.ok().flatten()
    }

    /// Windows hands replies straight to the caller. Never returns, like the
    /// version for other systems.
    pub async fn receive(&self) {
        std::future::pending().await
    }
}

fn ping_once(from: Ipv4Addr, to: Ipv4Addr, wait_ms: u32) -> Option<Duration> {
    // SAFETY: takes no arguments.
    let icmp = Icmp::new(unsafe { IcmpCreateFile() }).ok()?;
    let mut buffer: ReplyBuffer = [0; 64];
    let target = u32::from_ne_bytes(to.octets());
    let started = Instant::now();
    // SAFETY: the pointers are valid for the sizes given with them, and the call
    // is synchronous because it has neither an event nor a callback.
    let replies = unsafe {
        IcmpSendEcho2Ex(
            icmp.0,
            null_mut(),
            None,
            null(),
            u32::from_ne_bytes(from.octets()),
            target,
            PAYLOAD.as_ptr().cast(),
            PAYLOAD.len() as u16,
            null(),
            buffer.as_mut_ptr().cast::<c_void>(),
            size_of::<ReplyBuffer>() as u32,
            wait_ms,
        )
    };
    let elapsed = started.elapsed();
    if replies == 0 {
        return None;
    }
    // SAFETY: at least one reply was written to the aligned buffer.
    let reply = unsafe { &*buffer.as_ptr().cast::<ICMP_ECHO_REPLY>() };
    // Routers, and Windows itself, can answer "unreachable" for another host.
    const SUCCESS: u32 = 0;
    (reply.Status == SUCCESS && reply.Address == target).then_some(elapsed)
}

/// Pings every IPv6 host on the link, which adds them to the neighbour table.
/// Runs in the background; many networks have no IPv6, so failures are ignored.
pub fn ping_ipv6_neighbours(interface_index: u32) {
    spawn_blocking(move || {
        // SAFETY: takes no arguments.
        let Ok(icmp) = Icmp::new(unsafe { Icmp6CreateFile() }) else {
            return;
        };
        let mut from = SOCKADDR_IN6 { sin6_family: AF_INET6, ..Default::default() };
        from.Anonymous.sin6_scope_id = interface_index;
        let mut all_nodes = from;
        all_nodes.sin6_addr.u.Byte = [0xff, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
        let mut buffer: ReplyBuffer = [0; 64];
        // SAFETY: as in `ping_once`.
        unsafe {
            Icmp6SendEcho2(
                icmp.0,
                null_mut(),
                None,
                null(),
                &from,
                &all_nodes,
                PAYLOAD.as_ptr().cast(),
                PAYLOAD.len() as u16,
                null(),
                buffer.as_mut_ptr().cast::<c_void>(),
                size_of::<ReplyBuffer>() as u32,
                500,
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn spaces_out_pings() {
        let pinger = Pinger::new(0, Ipv4Addr::LOCALHOST).unwrap();
        let started = Instant::now();
        for _ in 0..11 {
            pinger.ping(Ipv4Addr::LOCALHOST).await;
        }
        assert!(started.elapsed() >= SPACING * 9);
    }

    #[tokio::test]
    async fn pings_this_machine() {
        let pinger = Pinger::new(0, Ipv4Addr::LOCALHOST).unwrap();
        assert!(pinger.ping(Ipv4Addr::LOCALHOST).await.is_some());
    }
}
