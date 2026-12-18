//! O ScreenFlow em Rust: o tema e as telas da 1.8.5 em egui. A lógica de cada tela fica nos outros crates; aqui ficam o
//! desenho e a ligação entre eles. O que só existe no Windows (a janela, o vídeo, o WebView2) fica atrás de `cfg(windows)`.

pub mod theme;
pub mod ui;
