//! A janela do app no Windows (eframe com wgpu): sem a moldura do sistema, com a barra de título desenhada pelo app, como
//! a `WindowChrome` da 1.8.5. As bordas da janela redimensionam (6 px).

use crate::channels::ChannelAction;
use crate::pages::chat::ChatAction;
use crate::shell::{Action, Shell};
use crate::theme::{Mode, Theme, tokens};
use crate::demo;
use crate::model::{Message, Model};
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
}

impl Desktop {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let shell = Shell::new(&cc.egui_ctx, Theme::new(Mode::Dark, None), crate::ui::fonts::system_icons());
        Desktop { shell, model: demo::model() }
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
        self.handle(&ctx);
    }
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
