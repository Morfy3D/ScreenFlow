//! Regras de mídia do ScreenFlow, sem captura, codificação nem áudio do sistema: o que decide qualidade, ritmo, ordem e
//! posição. Porta de `ScreenFlow.Core/Media`. Os números e textos são os mesmos da versão em C# (conferidos com vetores
//! gerados pela 1.8.5).

pub mod adaptive;
pub mod app_audio;
pub mod audio;
pub mod capture;
pub mod fmt;
pub mod layout;
pub mod link;
pub mod media_apps;
pub mod quality;
