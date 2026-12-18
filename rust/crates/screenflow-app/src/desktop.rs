//! A janela do app no Windows (eframe com wgpu): sem a moldura do sistema, com a barra de título desenhada pelo app, como
//! a `WindowChrome` da 1.8.5. As bordas da janela redimensionam (6 px).

use crate::channels::ChannelAction;
use crate::pages::chat::ChatAction;
use crate::shell::{Action, Shell};
use crate::theme::{Mode, Theme, tokens};
use crate::demo;
use crate::model::{Message, Model};
use crate::pages::settings::{self, Nav, SettingsAction};
use screenflow_settings::settings::SettingsStore;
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
}

impl Desktop {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let store = SettingsStore::open_default();
        let mode = if store.current.theme == 1 { Mode::Light } else { Mode::Dark };
        let theme = Theme::new(mode, store.current.color_theme.as_deref());
        let shell = Shell::new(&cc.egui_ctx, theme, crate::ui::fonts::system_icons());
        let mut model = demo::model();
        model.me.name = store.current.device_name.clone();
        Desktop { shell, model, store, images: settings::Images::default(), machine: screenflow_settings::dotnet::machine_name() }
    }

    fn settings_action(&mut self, ctx: &egui::Context, action: SettingsAction) {
        match action {
            SettingsAction::Close => self.model.settings.open = false,
            SettingsAction::Save(settings) => {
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
            // Ainda não passados para a versão em Rust: não fazem nada em vez de fingir.
            SettingsAction::AutoConfigure
            | SettingsAction::ChoosePhoto
            | SettingsAction::RemovePhoto
            | SettingsAction::OpenPresence
            | SettingsAction::OpenTransmit => {}
        }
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
                Action::HomeSection(section) => self.model.home_section = section,
                Action::OpenConversation(id) => {
                    for row in &mut self.model.direct {
                        row.selected = row.id == id;
                    }
                }
                Action::OpenServer(id) => {
                    self.model.showing_direct = false;
                    for server in &mut self.model.servers {
                        server.selected = server.id == id;
                    }
                }
                Action::OpenSettings => {
                    let machine = self.machine.clone();
                    self.model.settings.open_with(&self.store.current, Nav::Stream, &machine);
                }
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

impl eframe::App for Desktop {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        resize_borders(&ctx);
        self.shell.show(ui, &mut self.model, |ui, theme, gradients, model| {
            if model.showing_direct {
                crate::pages::home::show(ui, theme, gradients, &mut model.home);
            } else {
                // Por enquanto com os dados de demonstração: a mensagem escrita entra só na lista desta janela.
                for action in crate::pages::chat::show(ui, theme, gradients, &mut model.chat) {
                    if let ChatAction::Send(text) = action {
                        let me = model.me.clone();
                        let follows = model.chat.messages.last().is_some_and(|m| m.mine);
                        model.chat.messages.push(Message {
                            id: format!("local{}", model.chat.messages.len()),
                            author: me.name,
                            palette: me.palette,
                            mine: true,
                            time_text: "agora".into(),
                            show_header: !follows,
                            body: text,
                            ..Default::default()
                        });
                    }
                }
            }
        });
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
