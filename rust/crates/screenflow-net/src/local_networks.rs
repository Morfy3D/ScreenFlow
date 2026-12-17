//! As redes deste PC (1.4.1), no Windows e no Linux: o Tailscale (100.64.0.0/10), o Radmin VPN (26.0.0.0/8), a rede
//! local (10/8, 172.16/12, 192.168/16) e o resto. Porta de `Network/LocalNetworks.cs`, `TailscaleAddress` e
//! `RadminAddress`.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetworkKind {
    Tailscale,
    Radmin,
    Local,
    Other,
}

/// Um IPv4 deste PC e de que rede ele é.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalNetworkAddress {
    pub adapter: String,
    pub address: Ipv4Addr,
    pub kind: NetworkKind,
    pub is_up: bool,
}

impl LocalNetworkAddress {
    pub fn label(&self) -> &'static str {
        label(self.kind)
    }
}

pub fn is_tailscale(address: IpAddr) -> bool {
    matches!(address, IpAddr::V4(v4) if v4.octets()[0] == 100 && (v4.octets()[1] & 0xC0) == 64)
}

pub fn is_tailscale_adapter_name(text: Option<&str>) -> bool {
    text.is_some_and(|t| t.to_lowercase().contains("tailscale"))
}

pub fn is_radmin(address: IpAddr) -> bool {
    matches!(address, IpAddr::V4(v4) if v4.octets()[0] == 26)
}

pub fn is_radmin_adapter_name(text: Option<&str>) -> bool {
    text.is_some_and(|t| t.to_lowercase().contains("radmin vpn"))
}

pub fn classify(adapter_name: Option<&str>, adapter_description: Option<&str>, address: IpAddr) -> NetworkKind {
    if is_tailscale(address) || is_tailscale_adapter_name(adapter_name) || is_tailscale_adapter_name(adapter_description) {
        return NetworkKind::Tailscale;
    }
    if is_radmin(address) || is_radmin_adapter_name(adapter_name) || is_radmin_adapter_name(adapter_description) {
        return NetworkKind::Radmin;
    }
    if is_private(address) { NetworkKind::Local } else { NetworkKind::Other }
}

pub fn is_private(address: IpAddr) -> bool {
    let IpAddr::V4(v4) = address else { return false };
    let b = v4.octets();
    b[0] == 10 || (b[0] == 172 && (b[1] & 0xF0) == 16) || (b[0] == 192 && b[1] == 168)
}

pub fn label(kind: NetworkKind) -> &'static str {
    match kind {
        NetworkKind::Tailscale => "Tailscale",
        NetworkKind::Radmin => "Radmin VPN",
        NetworkKind::Local => "rede local",
        NetworkKind::Other => "outra rede",
    }
}

/// Os IPv4 deste PC (sem loopback nem 169.254.x), o Tailscale e o Radmin primeiro. O sistema só lista as placas
/// ligadas, então `is_up` é sempre verdadeiro aqui (o C# também mostrava as desligadas, marcadas).
pub fn list() -> Vec<LocalNetworkAddress> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else { return Vec::new() };
    let mut result: Vec<LocalNetworkAddress> = interfaces
        .into_iter()
        .filter(|nic| !nic.is_loopback())
        .filter_map(|nic| match nic.ip() {
            IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() => Some(LocalNetworkAddress {
                kind: classify(Some(&nic.name), None, IpAddr::V4(v4)),
                adapter: nic.name,
                address: v4,
                is_up: true,
            }),
            _ => None,
        })
        .collect();
    result.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.adapter.to_uppercase().cmp(&b.adapter.to_uppercase())));
    result
}

/// O endereço deste PC que o sistema usa para chegar em `remote` (`None` se não tem rota).
pub fn route_to(remote: IpAddr) -> Option<IpAddr> {
    let bind: SocketAddr = if remote.is_ipv4() { "0.0.0.0:0".parse().unwrap() } else { "[::]:0".parse().unwrap() };
    let probe = UdpSocket::bind(bind).ok()?;
    probe.connect(SocketAddr::new(remote, 9)).ok()?;
    probe.local_addr().ok().map(|a| a.ip())
}

/// "100.101.102.103", "servidor:47810" ou "meu-pc.tailnet.ts.net" → endereço e porta (a porta padrão se não veio).
pub fn try_split_host_port(input: Option<&str>, default_port: i32) -> Option<(String, i32)> {
    let text = input?.trim();
    if text.is_empty() || text.contains("://") {
        return None;
    }
    let mut host = text;
    let mut port = default_port;
    if let Some(colon) = text.rfind(':')
        && colon > 0
        && text.find(':') == Some(colon)
    {
        port = text[colon + 1..].trim().parse::<i32>().ok().filter(|p| (1..=65535).contains(p))?;
        host = &text[..colon];
    }
    if host.is_empty() || host.len() > 253 || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return None;
    }
    Some((host.to_string(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn classifies_the_networks() {
        assert_eq!(classify(None, None, ip("100.64.0.1")), NetworkKind::Tailscale);
        assert_eq!(classify(None, None, ip("100.128.0.1")), NetworkKind::Other);
        assert_eq!(classify(Some("Tailscale"), None, ip("192.168.0.1")), NetworkKind::Tailscale);
        assert_eq!(classify(None, None, ip("26.1.2.3")), NetworkKind::Radmin);
        assert_eq!(classify(None, Some("Famatech Radmin VPN Ethernet Adapter"), ip("8.8.8.8")), NetworkKind::Radmin);
        assert_eq!(classify(None, None, ip("172.31.0.1")), NetworkKind::Local);
        assert_eq!(classify(None, None, ip("172.32.0.1")), NetworkKind::Other);
        assert_eq!(classify(None, None, ip("::1")), NetworkKind::Other);
    }

    #[test]
    fn splits_host_and_port() {
        assert_eq!(try_split_host_port(Some(" servidor:47810 "), 1), Some(("servidor".into(), 47810)));
        assert_eq!(try_split_host_port(Some("meu-pc.tailnet.ts.net"), 47810), Some(("meu-pc.tailnet.ts.net".into(), 47810)));
        assert_eq!(try_split_host_port(Some("x:0"), 1), None);
        assert_eq!(try_split_host_port(Some("http://x"), 1), None);
        assert_eq!(try_split_host_port(Some("::1"), 1), None);
        assert_eq!(try_split_host_port(Some("a b"), 1), None);
        assert_eq!(try_split_host_port(None, 1), None);
    }
}
