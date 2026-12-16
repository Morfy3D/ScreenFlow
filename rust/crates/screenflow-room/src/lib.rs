//! Sala da rede, chat, servidores, presença e amigos do ScreenFlow em Rust. Porta de `src/ScreenFlow.Core/Room` (e das
//! partes de `Files` e `Presence` que os pacotes usam), com os mesmos bytes da versão em C#.

pub mod attachments;
pub mod blob;
pub mod call;
pub mod channels;
pub mod direct;
pub mod files;
pub mod packet;
pub mod private_room;
pub mod status;
pub mod text;
