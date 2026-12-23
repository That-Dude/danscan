//! Socket helpers shared by the probes.

use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4},
    num::NonZeroU32,
    time::Duration,
};

use socket2::{Domain, Protocol, SockRef, Socket, Type};
#[cfg(windows)]
use tokio::net::TcpSocket;
use tokio::{
    net::{TcpStream, UdpSocket},
    time::sleep,
};

/// A UDP socket whose traffic stays on one interface. Without this, a VPN that
/// advertises the same subnet could capture the probes.
pub fn udp_on_interface(index: u32, address: Ipv4Addr) -> io::Result<UdpSocket> {
    let socket = datagram_socket(Protocol::UDP, index)?;
    socket.set_multicast_if_v4(&address)?;
    socket.bind(&SocketAddrV4::new(address, 0).into())?;
    UdpSocket::from_std(socket.into())
}

/// An ICMP echo socket on one interface. Needs no root on macOS, nor on Linux
/// distributions that set `net.ipv4.ping_group_range` (most do). It behaves
/// like a UDP socket, so Tokio's type for those can drive it.
#[cfg(unix)]
pub fn icmp_on_interface(index: u32) -> io::Result<UdpSocket> {
    UdpSocket::from_std(datagram_socket(Protocol::ICMPV4, index)?.into())
}

fn datagram_socket(protocol: Protocol, interface_index: u32) -> io::Result<Socket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(protocol))?;
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    socket.bind_device_by_index_v4(NonZeroU32::new(interface_index))?;
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = NonZeroU32::new(interface_index);
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// Pings every IPv6 host on the link. The replies are not read: answering makes
/// the hosts show up in the system's neighbour table, which is what we want.
#[cfg(unix)]
pub fn ping_ipv6_neighbours(index: u32) -> io::Result<()> {
    use std::net::{Ipv6Addr, SocketAddrV6};

    const ALL_NODES: Ipv6Addr = Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1);
    // Type, code, checksum (filled in by the OS), identifier, sequence.
    const ECHO_REQUEST: [u8; 8] = [128, 0, 0, 0, b'D', b'S', 0, 0];

    let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::ICMPV6))?;
    socket.set_nonblocking(true)?;
    socket.set_multicast_if_v6(index)?;
    socket.send_to(&ECHO_REQUEST, &SocketAddrV6::new(ALL_NODES, 0, 0, index).into())?;
    Ok(())
}

/// Sends a datagram, retrying briefly while the OS has no buffer space.
///
/// This bounds the wait, unlike Tokio's own `send_to`: when a firewall that
/// filters traffic (such as LuLu on macOS) holds a new program's packets, that
/// was seen to hang for up to 40 seconds.
pub async fn send(socket: &UdpSocket, packet: &[u8], to: (Ipv4Addr, u16)) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    const NO_BUFFERS: i32 = 55;
    #[cfg(windows)]
    const NO_BUFFERS: i32 = 10055;
    #[cfg(not(any(target_os = "macos", windows)))]
    const NO_BUFFERS: i32 = 105;

    let to = SocketAddrV4::new(to.0, to.1).into();
    // Up to 4 seconds, as Linux needs 3 to drop packets for absent hosts.
    let mut retries = 800;
    loop {
        let result = SockRef::from(socket).send_to(packet, &to);
        match result {
            Ok(_) => return Ok(()),
            Err(e)
                if retries > 0
                    && (e.kind() == io::ErrorKind::WouldBlock
                        || e.raw_os_error() == Some(NO_BUFFERS)) =>
            {
                retries -= 1;
                sleep(Duration::from_millis(5)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

/// Opens a TCP connection for the port scanner.
pub async fn connect(ip: Ipv4Addr, port: u16) -> io::Result<TcpStream> {
    let to = SocketAddrV4::new(ip, port);
    #[cfg(not(windows))]
    return TcpStream::connect(to).await;
    #[cfg(windows)]
    {
        let socket = TcpSocket::new_v4()?;
        // Best effort: without it, closed ports look like silent ones.
        let _ = disable_syn_retries(&socket);
        socket.connect(to.into()).await
    }
}

/// Windows retries for 2 seconds when a connection is refused. This makes it
/// report the refusal at once, like other systems do.
#[cfg(windows)]
fn disable_syn_retries(socket: &TcpSocket) -> io::Result<()> {
    use std::{mem::size_of, os::windows::io::AsRawSocket, ptr::null_mut};

    use windows_sys::Win32::Networking::WinSock::{
        WSAIoctl, SIO_TCP_INITIAL_RTO, TCP_INITIAL_RTO_PARAMETERS,
    };

    const UNSPECIFIED_RTT: u16 = u16::MAX;
    const NO_SYN_RETRANSMISSIONS: u8 = 0xfe;

    let parameters = TCP_INITIAL_RTO_PARAMETERS {
        Rtt: UNSPECIFIED_RTT,
        MaxSynRetransmissions: NO_SYN_RETRANSMISSIONS,
    };
    let mut returned = 0;
    // SAFETY: the socket is open, the input points to a structure of the given
    // size, and no output buffer or overlapped operation is used.
    let result = unsafe {
        WSAIoctl(
            socket.as_raw_socket() as _,
            SIO_TCP_INITIAL_RTO,
            (&raw const parameters).cast(),
            size_of::<TCP_INITIAL_RTO_PARAMETERS>() as u32,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
            None,
        )
    };
    match result {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
