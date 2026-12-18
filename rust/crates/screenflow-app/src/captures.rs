//! O modo `--capturas pasta` (como o da 1.8.5): fotografa as telas com os dados de demonstração, sem janela e sem placa de
//! vídeo, para comparar com as fotos da versão em C# no CI.

use crate::shell::Shell;
use crate::theme::{Mode, Theme};
use crate::pages::settings::Nav;
use crate::{demo, snapshot};
use screenflow_settings::settings::AppSettings;
use std::path::Path;

/// Salva uma imagem do egui em PNG.
pub fn save_png(image: &egui::ColorImage, path: &Path) -> Result<(), String> {
    let [w, h] = image.resolution();
    let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let buffer = image::RgbaImage::from_raw(w as u32, h as u32, bytes).ok_or("imagem com tamanho errado")?;
    buffer.save(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Uma cena: o nome do arquivo, o modo, a cor do tema e o que muda nos dados de demonstração.
struct Scene {
    name: &'static str,
    mode: Mode,
    color: Option<&'static str>,
    /// Abre a sala da rede (canais e chat) em vez do Início, com a voz conectada.
    server: bool,
    /// Abre as Configurações por cima, no item dado.
    settings: Option<Nav>,
}

const SCENES: [Scene; 11] = [
    Scene { name: "01-inicio-escuro", mode: Mode::Dark, color: None, server: false, settings: None },
    Scene { name: "02-inicio-claro", mode: Mode::Light, color: None, server: false, settings: None },
    Scene { name: "03-inicio-violeta", mode: Mode::Dark, color: Some("violeta"), server: false, settings: None },
    Scene { name: "04-chat-da-rede", mode: Mode::Dark, color: None, server: true, settings: None },
    Scene { name: "05-chat-tema-claro", mode: Mode::Light, color: None, server: true, settings: None },
    Scene { name: "06-configuracoes", mode: Mode::Dark, color: None, server: false, settings: Some(Nav::Stream) },
    Scene { name: "07-configuracoes-perfil", mode: Mode::Light, color: None, server: false, settings: Some(Nav::Profile) },
    Scene { name: "08-configuracoes-voz", mode: Mode::Dark, color: None, server: false, settings: Some(Nav::Voice) },
    Scene { name: "09-configuracoes-player", mode: Mode::Dark, color: Some("azul"), server: false, settings: Some(Nav::Player) },
    Scene { name: "10-configuracoes-servidor", mode: Mode::Dark, color: None, server: false, settings: Some(Nav::Server) },
    Scene { name: "11-configuracoes-rede", mode: Mode::Light, color: None, server: false, settings: Some(Nav::Network) },
];

/// Fotografa todas as cenas em `dir` (escala 2, como as fotos da 1.8.5). `icons`: a fonte de ícones do sistema.
pub fn run(dir: &Path, icons: Option<Vec<u8>>) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for scene in &SCENES {
        let ctx = egui::Context::default();
        let mut shell = Shell::new(&ctx, Theme::new(scene.mode, scene.color), icons.clone());
        let mut model = demo::model();
        if scene.server {
            model.showing_direct = false;
            model.voice = Some(demo::voice_dock());
            if let Some(room) = model.servers.first_mut() {
                room.selected = true;
            }
        }
        let mut images = crate::pages::settings::Images::default();
        if let Some(nav) = scene.settings {
            let mut current = AppSettings::with_machine_name("PC-SALA");
            current.theme = i32::from(scene.mode == Mode::Light);
            current.color_theme = scene.color.map(String::from);
            model.settings.open_with(&current, nav, "PC-SALA");
            model.settings.set_networks(&demo::networks());
        }
        let image = snapshot::capture(&ctx, (1320.0, 860.0), 2.0, 3, |ui| {
            shell.show(ui, &mut model, |ui, theme, gradients, model| {
                if model.showing_direct {
                    crate::pages::home::show(ui, theme, gradients, &mut model.home);
                } else {
                    crate::pages::chat::show(ui, theme, gradients, &mut model.chat);
                }
            });
            if model.settings.open {
                shell.overlay(ui, |ui, theme, gradients| crate::pages::settings::show(ui, theme, gradients, &mut images, &mut model.settings));
            }
        });
        save_png(&image, &dir.join(format!("{}.png", scene.name)))?;
    }
    Ok(SCENES.len())
}
