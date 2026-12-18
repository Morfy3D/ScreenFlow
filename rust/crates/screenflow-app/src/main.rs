//! O executável do ScreenFlow.

#[cfg(windows)]
fn main() {
    eprintln!("ScreenFlow em Rust: em construção.");
}

#[cfg(not(windows))]
fn main() {
    eprintln!("O ScreenFlow só roda no Windows.");
}
