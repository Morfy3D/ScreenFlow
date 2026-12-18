//! A sala da rede em funcionamento (porta de `Infrastructure/Room/NetworkRoom.cs` da 1.8.5): todo mundo com o ScreenFlow
//! aberto na mesma rede (Radmin, Tailscale, rede local) se vê, conversa no chat e troca a foto e as imagens. Tudo passa
//! pela porta UDP da sala (47802): presença por broadcast a cada 2 s (e direto para quem já é conhecido), chat direto
//! para cada PC com confirmação e reenvio, histórico para quem acabou de abrir, sala privada lacrada com a chave dela e
//! os arquivos em pedaços. Os formatos e as regras são os de `screenflow-room`, conferidos com a 1.8.5.
//!
//! Ainda não portados (o C# continua sendo a versão publicada): a voz (`VoiceEngine`), o servidor ScreenFlow
//! (`NetworkRoom.Server`), os servidores por rede (`Space`, `Governance`, `Stage`) e, dos comandos do chat, as enquetes e
//! o palco (que dependem dos cargos). Os pacotes deles são ignorados por enquanto. Digitando, reações, excluir as próprias
//! mensagens e o ping da voz já estão aqui (`room/chat_control.rs`). O chat privado só passa pela
//! sala (`RoomEvent::DirectReceived`, `NetworkRoom::send_direct`): cifrar, abrir e guardar é do `screenflow_room::direct_chat`.

pub mod room;

pub use room::{MicrophoneOpener, NetworkRoom, PrivateRoomPolicy, RoomDirectPacket, RoomEvent, RoomLocalState, RoomOptions, SpeakerAllowed};
