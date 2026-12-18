//! O modo `--capturas pasta` (como o da 1.8.5): fotografa as telas com os dados de demonstração, sem janela e sem placa de
//! vídeo, para comparar com as fotos da versão em C# no CI.

use crate::shell::Shell;
use crate::theme::{Mode, Theme};
use crate::pages::settings::Nav;
use crate::sticker_art::ArtCache;
use crate::{demo, demo_stickers, snapshot};
use screenflow_media::sticker_library::StickerLibrary;
use screenflow_settings::settings::AppSettings;
use std::path::Path;

/// Salva uma imagem do egui em PNG.
pub fn save_png(image: &egui::ColorImage, path: &Path) -> Result<(), String> {
    let [w, h] = image.resolution();
    let bytes: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    let buffer = image::RgbaImage::from_raw(w as u32, h as u32, bytes).ok_or("imagem com tamanho errado")?;
    buffer.save(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// O centro da janela numa cena.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Center {
    /// O Início (Amigos).
    Home,
    /// A sala da rede (canais e chat), com a voz conectada.
    Server,
    /// A mensagem direta com a primeira pessoa da coluna, com a voz conectada.
    Direct,
    /// A mesma mensagem direta com o cartão da pessoa aberto à direita.
    DirectProfile,
    /// O Início com o painel das figurinhas aberto (pelo item "Pacotes de figurinhas").
    Stickers,
    /// O Início com a central de notificações do sininho aberta.
    Notices,
    /// A sala da rede com o mixer rápido aberto.
    Mixer,
}

/// Uma cena: o nome do arquivo, o modo, a cor do tema e o que muda nos dados de demonstração.
struct Scene {
    name: &'static str,
    mode: Mode,
    color: Option<&'static str>,
    /// O que fica no centro da janela.
    center: Center,
    /// Abre as Configurações por cima, no item dado.
    settings: Option<Nav>,
}

const SCENES: [Scene; 16] = [
    Scene { name: "01-inicio-escuro", mode: Mode::Dark, color: None, center: Center::Home, settings: None },
    Scene { name: "02-inicio-claro", mode: Mode::Light, color: None, center: Center::Home, settings: None },
    Scene { name: "03-inicio-violeta", mode: Mode::Dark, color: Some("violeta"), center: Center::Home, settings: None },
    Scene { name: "04-chat-da-rede", mode: Mode::Dark, color: None, center: Center::Server, settings: None },
    Scene { name: "05-chat-tema-claro", mode: Mode::Light, color: None, center: Center::Server, settings: None },
    Scene { name: "06-configuracoes", mode: Mode::Dark, color: None, center: Center::Home, settings: Some(Nav::Stream) },
    Scene { name: "07-configuracoes-perfil", mode: Mode::Light, color: None, center: Center::Home, settings: Some(Nav::Profile) },
    Scene { name: "08-configuracoes-voz", mode: Mode::Dark, color: None, center: Center::Home, settings: Some(Nav::Voice) },
    Scene { name: "09-configuracoes-player", mode: Mode::Dark, color: Some("azul"), center: Center::Home, settings: Some(Nav::Player) },
    Scene { name: "10-configuracoes-servidor", mode: Mode::Dark, color: None, center: Center::Home, settings: Some(Nav::Server) },
    Scene { name: "11-configuracoes-rede", mode: Mode::Light, color: None, center: Center::Home, settings: Some(Nav::Network) },
    Scene { name: "12-mensagens-diretas", mode: Mode::Dark, color: None, center: Center::Direct, settings: None },
    Scene { name: "13-mensagem-direta-pessoa", mode: Mode::Light, color: None, center: Center::DirectProfile, settings: None },
    Scene { name: "14-painel-de-figurinhas", mode: Mode::Dark, color: None, center: Center::Stickers, settings: None },
    Scene { name: "15-notificacoes", mode: Mode::Dark, color: None, center: Center::Notices, settings: None },
    Scene { name: "16-mixer-rapido", mode: Mode::Light, color: None, center: Center::Mixer, settings: None },
];

/// Fotografa todas as cenas em `dir` (escala 2, como as fotos da 1.8.5). `icons`: a fonte de ícones do sistema.
pub fn run(dir: &Path, icons: Option<Vec<u8>>) -> Result<usize, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // As figurinhas de exemplo numa pasta temporária (como o modo de exemplo da versão em C#).
    let folder = std::env::temp_dir().join(format!("ScreenFlow-capturas-figurinhas-{}", std::process::id()));
    let library = StickerLibrary::new(&folder);
    let reactions = demo_stickers::fill(&library);
    let now = screenflow_room::net_time::NetTime::now().utc_ticks;
    let notices = demo::notices(now);
    for scene in &SCENES {
        let ctx = egui::Context::default();
        let mut shell = Shell::new(&ctx, Theme::new(scene.mode, scene.color), icons.clone());
        let mut model = demo::model();
        match scene.center {
            Center::Home | Center::Stickers | Center::Notices => {}
            Center::Server | Center::Mixer => {
                model.showing_direct = false;
                model.voice = Some(demo::voice_dock());
                if let Some(room) = model.servers.first_mut() {
                    room.selected = true;
                }
            }
            Center::Direct | Center::DirectProfile => {
                model.voice = Some(demo::voice_dock());
                if let Some(row) = model.direct.first_mut() {
                    row.selected = true;
                    row.unread = 0;
                    let row = row.clone();
                    model.direct_chat = demo::direct_chat(&row, &model.me);
                    model.direct_chat.show_people = scene.center == Center::DirectProfile;
                }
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
        let mut art = ArtCache::default();
        let mut sticker_item = None;
        let image = snapshot::capture(&ctx, (1320.0, 860.0), 2.0, 4, |ui| {
            shell.show(ui, &mut model, |ui, theme, gradients, model| {
                if !model.showing_direct {
                    crate::pages::chat::show(ui, theme, gradients, &mut model.chat);
                } else if model.direct.iter().any(|row| row.selected) {
                    crate::pages::chat::show(ui, theme, gradients, &mut model.direct_chat);
                } else {
                    crate::pages::home::show(ui, theme, gradients, &mut model.home);
                }
            });
            sticker_item = sticker_item.or(shell.sticker_item);
            if scene.center == Center::Stickers
                && let Some(item) = sticker_item
            {
                if !model.stickers.open {
                    model.stickers.open_at(ui.ctx(), item.right_top() + egui::vec2(22.0, -26.0));
                    model.stickers.tab = reactions.map(|id| id.simple().to_string());
                    let heart = library.favorites().into_iter().find(|s| s.name == "coração batendo");
                    model.stickers.preview = heart.map(|s| (s.id, 0.0));
                }
                shell.overlay(ui, |ui, theme, gradients| crate::pages::stickers::show(ui, theme, gradients, &mut model.stickers, &library, &mut art));
            }
            if scene.center == Center::Notices
                && let Some(bell) = shell.bell
            {
                if !model.notices.open {
                    model.notices.toggle(ui.ctx(), bell);
                }
                // A hora fixa no UTC (a foto sai igual em qualquer fuso).
                let clock = crate::pages::notices::Clock { now, to_local: &|t| t };
                shell.overlay(ui, |ui, theme, _| crate::pages::notices::show(ui, theme, &mut model.notices, &notices, &clock));
            }
            if scene.center == Center::Mixer
                && let Some(button) = shell.mixer_button
            {
                if !model.quick_mixer.open {
                    let mixer = screenflow_settings::settings::AudioMixerSettings { streams_percent: 80, app_sounds_muted: true, ..Default::default() };
                    model.quick_mixer.toggle(ui.ctx(), button, &mixer);
                }
                shell.overlay(ui, |ui, theme, gradients| crate::pages::quick_mixer::show(ui, theme, gradients, &mut model.quick_mixer));
            }
            if model.settings.open {
                shell.overlay(ui, |ui, theme, gradients| crate::pages::settings::show(ui, theme, gradients, &mut images, &mut model.settings));
            }
        });
        save_png(&image, &dir.join(format!("{}.png", scene.name)))?;
    }
    let _ = std::fs::remove_dir_all(&folder);
    Ok(SCENES.len())
}
