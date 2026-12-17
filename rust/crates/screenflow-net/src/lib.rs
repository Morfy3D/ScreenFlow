//! Rede do ScreenFlow em Rust: os sockets de mídia (UDP) e o envio cifrado dos pacotes. Porta de `MediaSender.cs` e da
//! sondagem de IPv6 de `MediaEndpoints.cs`.

pub mod gate;
pub mod local_networks;
pub mod media_socket;
pub mod sender;
