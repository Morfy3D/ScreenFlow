//! Sala da rede, chat, servidores, presença e amigos do ScreenFlow em Rust. Porta de `src/ScreenFlow.Core/Room` (e das
//! partes de `Files` e `Presence` que os pacotes usam), com os mesmos bytes da versão em C#.

pub mod admin;
pub mod archive;
pub mod attachments;
pub mod blob;
pub mod call;
pub mod call_controller;
pub mod call_media;
pub mod channels;
pub mod control;
pub mod culture;
pub mod dict;
pub mod direct;
pub mod direct_chat;
pub mod direct_store;
pub mod files;
pub mod friends;
pub mod governance;
pub mod json;
pub mod links;
pub mod mentions;
pub mod net_time;
pub mod packet;
pub mod polls;
pub mod private_room;
pub mod public_servers;
pub mod reactions;
pub mod room_state;
pub mod rules;
pub mod server;
pub mod spaces;
pub mod stage;
pub mod status;
pub(crate) mod stj;
pub mod text;
pub mod typing;
