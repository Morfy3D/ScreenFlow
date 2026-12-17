//! O socket UDP de mídia. Com IPv6 disponível é IPv6 em modo dual (IPv4 e IPv6 no mesmo socket; o IPv4 aparece como
//! `::ffff:a.b.c.d`); sem IPv6, IPv4 como sempre. Buffers grandes (8 MiB de envio, 16 MiB de recepção) e, no Windows,
//! sem o "porta inacessível" (ICMP) derrubar o socket inteiro.

use screenflow_protocol::endpoints;
use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};
use std::sync::OnceLock;

static IPV6: OnceLock<bool> = OnceLock::new();

/// Os sockets de mídia deste processo são IPv6 em modo dual. Falso: IPv4.
pub fn use_ipv6() -> bool {
    *IPV6.get_or_init(probe)
}

fn probe() -> bool {
    if endpoints::ipv4_forced() {
        return false;
    }
    let dual = |address: IpAddr| -> io::Result<()> {
        let socket = Socket::new(Domain::IPV6, Type::DGRAM, Some(Protocol::UDP))?;
        socket.set_only_v6(false)?;
        socket.bind(&SocketAddr::new(address, 0).into())
    };
    // O host faz bind num IPv4 específico (a interface da Radmin, por exemplo): confere que o mapeado funciona.
    dual(IpAddr::V6(Ipv6Addr::UNSPECIFIED)).is_ok() && dual(IpAddr::V6(Ipv4Addr::LOCALHOST.to_ipv6_mapped())).is_ok()
}

/// Cria o socket de mídia em `bind:port`.
pub fn create_udp(bind: IpAddr, port: u16) -> io::Result<UdpSocket> {
    create_udp_with(bind, port, use_ipv6())
}

pub fn create_udp_with(bind: IpAddr, port: u16, ipv6: bool) -> io::Result<UdpSocket> {
    let socket = Socket::new(if ipv6 { Domain::IPV6 } else { Domain::IPV4 }, Type::DGRAM, Some(Protocol::UDP))?;
    // O sistema pode limitar o tamanho: o que importa é pedir (o C# também ignora o limite).
    let _ = socket.set_send_buffer_size(8 * 1024 * 1024);
    let _ = socket.set_recv_buffer_size(16 * 1024 * 1024);
    if ipv6 {
        socket.set_only_v6(false)?; // antes do bind
    }
    #[cfg(windows)]
    disable_connection_reset(&socket);
    socket.bind(&SocketAddr::new(endpoints::for_bind(bind, ipv6), port).into())?;
    Ok(socket.into())
}

/// SIO_UDP_CONNRESET desligado: um ICMP "porta inacessível" não faz o próximo `recv_from` falhar.
#[cfg(windows)]
pub fn disable_connection_reset(socket: &Socket) {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{WSAIoctl, SIO_UDP_CONNRESET};
    let off: u32 = 0;
    let mut returned = 0u32;
    // SAFETY: o socket é válido e os buffers vivem durante a chamada síncrona.
    unsafe {
        WSAIoctl(
            socket.as_raw_socket() as usize, SIO_UDP_CONNRESET, &off as *const u32 as *const _, 4, std::ptr::null_mut(), 0, &mut returned,
            std::ptr::null_mut(), None,
        );
    }
}
