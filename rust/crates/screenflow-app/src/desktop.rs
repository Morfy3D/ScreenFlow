//! A janela do app no Windows (eframe com wgpu): sem a moldura do sistema, com a barra de título desenhada pelo app, como
//! a `WindowChrome` da 1.8.5. As bordas da janela redimensionam (6 px).

use crate::channels::ChannelAction;
use crate::pages::chat::ChatAction;
use crate::shell::{Action, Shell};
use crate::theme::{Mode, Theme, tokens};
use crate::demo;
use crate::model::{ChatView, Message, Model};
use crate::pages::settings::{self, Nav, SettingsAction};
use crate::pages::notices::NoticeAction;
use crate::pages::quick_mixer::QuickMixerAction;
use crate::pages::stickers::{self, StickerAction};
use screenflow_media::sticker_library::StickerLibrary;
use screenflow_room::notifications::{NotificationCenter, NotificationPersistence, NotificationStore};
use screenflow_settings::settings::SettingsStore;
use std::sync::Arc;
use egui::{CursorIcon, Pos2, Rect, ResizeDirection, ViewportCommand};

pub fn run() -> Result<(), String> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ScreenFlow")
            .with_inner_size([tokens::WINDOW_SIZE.0, tokens::WINDOW_SIZE.1])
            .with_min_inner_size([tokens::WINDOW_MIN_SIZE.0, tokens::WINDOW_MIN_SIZE.1])
            .with_decorations(false)
            .with_transparent(false),
        renderer: eframe::Renderer::Wgpu,
        centered: true,
        ..Default::default()
    };
    eframe::run_native("ScreenFlow", options, Box::new(|cc| Ok(Box::new(Desktop::new(cc))))).map_err(|e| e.to_string())
}

struct Desktop {
    shell: Shell,
    model: Model,
    /// O `settings.json` de sempre (o mesmo da versão em C#).
    store: SettingsStore,
    images: settings::Images,
    machine: String,
    /// As figurinhas deste PC (a mesma pasta da versão em C#) e as já abertas para a tela.
    stickers: StickerLibrary,
    art: crate::sticker_art::ArtCache,
    /// A central de notificações e o histórico dela (cifrado, o mesmo arquivo da versão em C#).
    center: Arc<NotificationCenter>,
    persistence: Option<NotificationPersistence>,
}

impl Desktop {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let store = SettingsStore::open_default();
        let mode = if store.current.theme == 1 { Mode::Light } else { Mode::Dark };
        let theme = Theme::new(mode, store.current.color_theme.as_deref());
        let shell = Shell::new(&cc.egui_ctx, theme, crate::ui::fonts::system_icons());
        let mut model = demo::model();
        model.me.name = store.current.device_name.clone();
        let mut store = store;
        let center = Arc::new(NotificationCenter::default());
        let persistence = open_history(&mut store, &center);
        let stickers = StickerLibrary::new(screenflow_settings::settings::data_directory().join("figurinhas"));
        Desktop {
            shell,
            model,
            store,
            images: settings::Images::default(),
            machine: screenflow_settings::dotnet::machine_name(),
            stickers,
            art: Default::default(),
            center,
            persistence,
        }
    }

    fn settings_action(&mut self, ctx: &egui::Context, action: SettingsAction) {
        match action {
            SettingsAction::Close => self.model.settings.open = false,
            SettingsAction::Save(settings) => {
                let start = self.model.settings.start_with_windows;
                if start != crate::startup_win::is_enabled()
                    && let Some(problem) = crate::startup_win::set(start)
                {
                    self.model.settings.start_with_windows = !start;
                    self.model.settings.saved_text = problem;
                }
                self.store.current = *settings;
                match self.store.save() {
                    Ok(()) => {
                        self.model.settings.saved_text = format!("Salvo às {}", now_hh_mm());
                        self.model.me.name = self.store.current.device_name.clone();
                    }
                    Err(error) => {
                        screenflow_room::log::warn(&format!("Não deu para salvar as configurações: {error}"));
                        self.model.settings.saved_text = "Não deu para salvar".into();
                    }
                }
            }
            SettingsAction::Warning(text) => self.model.settings.saved_text = text,
            SettingsAction::Appearance { light, color } => {
                let mode = if light { Mode::Light } else { Mode::Dark };
                self.shell.set_theme(ctx, Theme::new(mode, color.as_deref()));
                // Como na 1.8.5: o tema e a cor gravam na hora, sem esperar o "Salvar alterações".
                self.store.current.theme = i32::from(light);
                self.store.current.color_theme = color;
                if let Err(error) = self.store.save() {
                    screenflow_room::log::warn(&format!("Não deu para salvar o tema: {error}"));
                }
            }
            SettingsAction::Mixer(mixer) => {
                // O mixer vale e grava na hora (o `MixerPanel`), sem esperar "Salvar alterações".
                self.store.current.mixer = mixer;
                if let Err(error) = self.store.save() {
                    screenflow_room::log::warn(&format!("Não deu para guardar o mixer: {error}"));
                }
            }
            SettingsAction::RefreshMicrophones => self.model.settings.microphones = microphones(),
            SettingsAction::RefreshSpeakers => self.model.settings.speakers = speakers(),
            SettingsAction::RefreshServer => self.model.settings.set_networks(&up_networks()),
            SettingsAction::OpenLogs => {
                let dir = screenflow_settings::settings::data_directory().join("logs");
                let _ = std::fs::create_dir_all(&dir);
                if let Err(error) = std::process::Command::new("explorer").arg(&dir).spawn() {
                    screenflow_room::log::warn(&format!("Não foi possível abrir a pasta de logs: {error}"));
                }
            }
            // Ainda não passados para a versão em Rust: não fazem nada em vez de fingir.
            SettingsAction::AutoConfigure
            | SettingsAction::ChoosePhoto
            | SettingsAction::RemovePhoto
            | SettingsAction::OpenPresence
            | SettingsAction::OpenTransmit
            | SettingsAction::MicTest
            | SettingsAction::MicMonitor
            | SettingsAction::Archive(_)
            | SettingsAction::ArchiveChoose
            | SettingsAction::ArchiveDrive
            | SettingsAction::ArchiveOpen
            | SettingsAction::PrivateCreate { .. }
            | SettingsAction::PrivateJoin(_)
            | SettingsAction::RefreshDiagnostics => {}
        }
    }

    /// O que foi pedido no painel das figurinhas. Por enquanto a figurinha escolhida só entra nas recentes: preparar na
    /// caixa de escrever e mandar entram com o serviço da sala; criar e importar, com o criador de figurinhas.
    fn sticker_action(&mut self, action: StickerAction) {
        match action {
            StickerAction::Pick(id) => self.stickers.mark_used(&id),
            StickerAction::Favorite(id, favorite) => {
                self.stickers.set_favorite(&id, favorite);
            }
            StickerAction::Create | StickerAction::Import => {
                screenflow_room::log::info("Criar ou importar figurinhas ainda não foi passado para esta versão.");
            }
        }
    }

    /// Abre as Configurações no item dado, com o que é lido do PC (abrir com o Windows, dispositivos de som, redes).
    fn open_settings(&mut self, nav: Nav) {
        let machine = self.machine.clone();
        let view = &mut self.model.settings;
        view.open_with(&self.store.current, nav, &machine);
        view.start_with_windows = crate::startup_win::is_enabled();
        view.microphones = microphones();
        view.speakers = speakers();
        view.set_networks(&up_networks());
    }

    fn handle(&mut self, ctx: &egui::Context) {
        for action in std::mem::take(&mut self.shell.actions) {
            match action {
                Action::ToggleTheme => {
                    let mode = if self.shell.mode() == Mode::Dark { Mode::Light } else { Mode::Dark };
                    let color = self.shell.theme.color.id;
                    self.shell.set_theme(ctx, Theme::new(mode, Some(color)));
                }
                Action::OpenDirect => self.model.showing_direct = true,
                Action::HomeSection(crate::model::HomeSection::Stickers) => {
                    if let Some(item) = self.shell.sticker_item {
                        self.model.stickers.open_at(ctx, item.right_top() + egui::vec2(8.0 + 14.0, -40.0 + 14.0));
                    }
                }
                Action::HomeSection(section) => {
                    let model = &mut self.model;
                    for row in &mut model.direct {
                        row.selected = false;
                    }
                    crate::pages::home::select_section(&mut model.home, &mut model.home_section, section);
                }
                Action::OpenConversation(id) => {
                    for row in &mut self.model.direct {
                        row.selected = row.id == id;
                    }
                    // Por enquanto com a conversa de demonstração: as mensagens diretas cifradas entram com o serviço da sala.
                    if let Some(row) = self.model.direct.iter_mut().find(|row| row.id == id) {
                        row.unread = 0;
                        let row = row.clone();
                        let show_people = self.model.direct_chat.show_people;
                        self.model.direct_chat = crate::demo::direct_chat(&row, &self.model.me);
                        self.model.direct_chat.show_people = show_people;
                    }
                }
                Action::OpenServer(id) => {
                    self.model.showing_direct = false;
                    for server in &mut self.model.servers {
                        server.selected = server.id == id;
                    }
                }
                Action::OpenMixer => {
                    if let Some(button) = self.shell.mixer_button {
                        self.model.quick_mixer.toggle(ctx, button, &self.store.current.mixer);
                    }
                }
                Action::Notifications => {
                    if let Some(bell) = self.shell.bell {
                        self.model.notices.toggle(ctx, bell);
                    }
                }
                Action::OpenSettings => self.open_settings(Nav::Stream),
                Action::ToggleMute => self.model.me.muted = !self.model.me.muted,
                Action::ToggleDeafen => self.model.me.deafened = !self.model.me.deafened,
                Action::Channel(ChannelAction::OpenText(id)) => {
                    for channel in &mut self.model.server.text {
                        channel.selected = channel.id == id;
                        if channel.selected {
                            channel.unread = 0;
                            self.model.chat.title = channel.name.clone();
                            self.model.chat.topic = channel.topic.clone();
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Por enquanto com os dados de demonstração: a mensagem escrita entra só na lista desta janela (numa mensagem direta,
/// esperando a pessoa, porque ainda nada sai deste PC).
fn push_local(chat: &mut ChatView, me: &crate::model::Me, text: String) {
    let follows = chat.messages.last().is_some_and(|m| m.mine);
    let direct = chat.direct.is_some();
    if direct {
        for message in &mut chat.messages {
            message.delivery = None;
        }
    }
    chat.messages.push(Message {
        id: format!("local{}", chat.messages.len()),
        author: me.name.clone(),
        palette: me.palette,
        mine: true,
        time_text: "agora".into(),
        show_header: !follows,
        body: text,
        delivery: direct.then_some(crate::model::Delivery::Pending),
        ..Default::default()
    });
}

impl eframe::App for Desktop {
    /// Grava o que faltou do histórico das notificações ao fechar.
    fn on_exit(&mut self) {
        if let Some(persistence) = &mut self.persistence {
            persistence.close();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        resize_borders(&ctx);
        self.shell.show(ui, &mut self.model, |ui, theme, gradients, model| {
            let direct_open = model.direct.iter().any(|row| row.selected);
            if model.showing_direct && !direct_open {
                for action in crate::pages::home::show(ui, theme, gradients, &mut model.home) {
                    if let crate::pages::home::HomeAction::Tab(tab) = action {
                        crate::pages::home::select_tab(&mut model.home, &mut model.home_section, tab);
                    }
                }
            } else {
                let me = model.me.clone();
                let chat = if model.showing_direct { &mut model.direct_chat } else { &mut model.chat };
                for action in crate::pages::chat::show(ui, theme, gradients, chat) {
                    match action {
                        ChatAction::Send(text) => push_local(chat, &me, text),
                        // Em cima da caixa de escrever, com a borda direita junto da dela.
                        ChatAction::Stickers => {
                            if let Some(row) = chat.composer_row {
                                let at = egui::pos2(row.max.x - stickers::WIDTH, row.min.y - 8.0 - stickers::HEIGHT);
                                model.stickers.open_at(ui.ctx(), at);
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
        self.model.notifications_unread = self.center.unread_count().max(0) as u32;
        if self.model.notices.open {
            let records = self.center.snapshot();
            let panel = &mut self.model.notices;
            let clock = crate::pages::notices::Clock { now: screenflow_room::net_time::NetTime::now().utc_ticks, to_local: &screenflow_room::notifications::utc_to_local };
            let actions = self.shell.overlay(ui, |ui, theme, _| crate::pages::notices::show(ui, theme, panel, &records, &clock));
            for action in actions {
                match action {
                    NoticeAction::MarkAllRead => {
                        self.center.mark_all_read();
                    }
                    NoticeAction::Clear => {
                        self.center.clear(true);
                    }
                    NoticeAction::Remove(id) => {
                        self.center.remove(&id);
                    }
                    // Abrir o destino (a conversa, o canal, o pedido) entra junto com o serviço da sala.
                    NoticeAction::Open(id) => {
                        self.center.mark_read(&id);
                    }
                }
            }
        }
        if self.model.quick_mixer.open {
            let panel = &mut self.model.quick_mixer;
            let actions = self.shell.overlay(ui, |ui, theme, gradients| crate::pages::quick_mixer::show(ui, theme, gradients, panel));
            for action in actions {
                match action {
                    QuickMixerAction::Changed(mixer) => self.settings_action(&ctx, SettingsAction::Mixer(mixer)),
                    QuickMixerAction::More => self.open_settings(Nav::Voice),
                }
            }
        }
        if self.model.stickers.open {
            let (panel, library, art) = (&mut self.model.stickers, &self.stickers, &mut self.art);
            let actions = self.shell.overlay(ui, |ui, theme, gradients| stickers::show(ui, theme, gradients, panel, library, art));
            for action in actions {
                self.sticker_action(action);
            }
        }
        if self.model.settings.open {
            let view = &mut self.model.settings;
            let images = &mut self.images;
            let actions = self.shell.overlay(ui, |ui, theme, gradients| settings::show(ui, theme, gradients, images, view));
            for action in actions {
                self.settings_action(&ctx, action);
            }
        }
        self.handle(&ctx);
    }
}

/// Abre o histórico das notificações (gera a chave na primeira vez, como a versão em C#). Sem ele, a central funciona só
/// nesta sessão.
fn open_history(store: &mut SettingsStore, center: &Arc<NotificationCenter>) -> Option<NotificationPersistence> {
    if store.current.notification_history_key.as_ref().is_none_or(|k| k.len() != 32) {
        let mut key = vec![0u8; 32];
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut key);
        store.current.notification_history_key = Some(key);
        if let Err(error) = store.save() {
            screenflow_room::log::warn(&format!("A chave do histórico de notificações não foi guardada: {error}"));
        }
    }
    let key = store.current.notification_history_key.clone()?;
    let path = screenflow_settings::settings::data_directory().join(NotificationStore::FILE_NAME);
    match NotificationStore::new(path, &key) {
        Ok(history) => Some(NotificationPersistence::new(Arc::clone(center), history)),
        Err(problem) => {
            screenflow_room::log::warn(&format!("O histórico de notificações não abriu: {problem}"));
            None
        }
    }
}

fn up_networks() -> Vec<screenflow_net::local_networks::LocalNetworkAddress> {
    screenflow_net::local_networks::list().into_iter().filter(|a| a.is_up).collect()
}

fn microphones() -> Vec<settings::Device> {
    screenflow_winaudio::devices::microphones().into_iter().map(|d| settings::Device { id: d.id, name: d.name }).collect()
}

fn speakers() -> Vec<settings::Device> {
    screenflow_winaudio::devices::speakers().into_iter().map(|d| settings::Device { id: d.id, name: d.name }).collect()
}

/// A hora local "HH:mm" (o "Salvo às" da 1.8.5).
fn now_hh_mm() -> String {
    chrono::Local::now().format("%H:%M").to_string()
}

/// As bordas que redimensionam a janela sem moldura (`ResizeBorderThickness="6"`).
fn resize_borders(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let Some(pointer) = ctx.input(|i| i.pointer.hover_pos()) else { return };
    let screen = ctx.content_rect();
    let Some(direction) = edge(screen, pointer, tokens::RESIZE_BORDER) else { return };
    ctx.set_cursor_icon(match direction {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
        ResizeDirection::East | ResizeDirection::West => CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
    });
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

fn edge(screen: Rect, p: Pos2, border: f32) -> Option<ResizeDirection> {
    let (left, right) = (p.x - screen.min.x < border, screen.max.x - p.x < border);
    let (top, bottom) = (p.y - screen.min.y < border, screen.max.y - p.y < border);
    Some(match (left, right, top, bottom) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (_, true, true, _) => ResizeDirection::NorthEast,
        (true, _, _, true) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::West,
        (_, true, ..) => ResizeDirection::East,
        (_, _, true, _) => ResizeDirection::North,
        (_, _, _, true) => ResizeDirection::South,
        _ => return None,
    })
}
