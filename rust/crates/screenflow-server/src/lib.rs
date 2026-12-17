//! O servidor ScreenFlow (1.4.1): um PC (Linux ou Windows) onde todo mundo se conecta, em vez de cada um se ligar com
//! cada outro. A tela de quem transmite vai uma vez para o servidor e ele manda para cada pessoa que assiste; o chat, a
//! voz e os canais passam por ele e ficam guardados nele. Porta de `ScreenFlow.Core/Server` e `ScreenFlow.Server`.

pub mod options;
pub mod channel_store;
pub mod track_cache;
