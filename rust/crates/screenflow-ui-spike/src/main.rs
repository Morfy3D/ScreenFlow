//! Protótipo descartável (fase 6): o que a interface da 1.8.5 precisa do Windows, num app egui. Com `--screenshot
//! arquivo.png`, fotografa a tela depois de 4 s e fecha (o CI guarda a foto).

#[cfg(windows)]
mod app;

#[cfg(windows)]
fn main() {
    app::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Só no Windows.");
}
