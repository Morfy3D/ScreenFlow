//! O ScreenFlow em Rust: o tema e as telas da 1.8.5 em egui. A lógica de cada tela fica nos outros crates; aqui ficam o
//! desenho e a ligação entre eles. O que só existe no Windows (a janela, o vídeo, o WebView2) fica atrás de `cfg(windows)`.

pub mod captures;
pub mod channels;
pub mod demo;
pub mod demo_stickers;
#[cfg(windows)]
pub mod desktop;
#[cfg(windows)]
pub mod startup_win;
pub mod model;
pub mod pages;
pub mod shell;
pub mod snapshot;
pub mod sticker_art;
pub mod theme;
pub mod ui;
