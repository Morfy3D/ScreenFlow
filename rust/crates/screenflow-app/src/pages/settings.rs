//! As Configurações numa janela por cima de tudo (`SettingsOverlay` de `MainWindow.xaml` + `SettingsPage.xaml`): a lista
//! da esquerda escolhe o assunto e a direita mostra os cartões dele. As escolhas ficam num rascunho até "Salvar
//! alterações"; o tema e a cor valem na hora, como na 1.8.5.

use crate::theme::{Theme, tokens};
use crate::ui::avatar::{self, Avatar};
use crate::ui::fonts::{Weight, font, icon};
use crate::ui::form::{self, Pair, Tile};
use crate::ui::paint::{Gradients, color};
use crate::ui::widgets::{self, solid};
use egui::epaint::RectShape;
use egui::{Align2, Color32, Rect, Sense, Shape, Stroke, TextureHandle, Ui, UiBuilder, pos2, vec2};
use screenflow_media::audio::MUSIC_BITRATES;
use screenflow_media::quality::{FRAME_RATES, Resolution};
use screenflow_settings::color_themes;
use screenflow_settings::settings::AppSettings;

/// Os itens da lista da esquerda (as `Tag` do XAML).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Nav {
    #[default]
    Profile,
    Voice,
    Stream,
    Network,
    PrivateNetwork,
    Themes,
    Updates,
    Shortcuts,
    Notifications,
    Privacy,
    Player,
    Server,
    Transmit,
    Monitor,
    Overview,
}

const NAV_MAIN: [(Nav, &str); 10] = [
    (Nav::Profile, "Perfil"),
    (Nav::Voice, "Voz e áudio"),
    (Nav::Stream, "Vídeo e transmissão"),
    (Nav::Network, "Rede (Tailscale / Radmin)"),
    (Nav::PrivateNetwork, "Rede privada"),
    (Nav::Themes, "Temas"),
    (Nav::Updates, "Atualizações"),
    (Nav::Shortcuts, "Atalhos"),
    (Nav::Notifications, "Notificações"),
    (Nav::Privacy, "Privacidade e status"),
];
const NAV_MORE: [(Nav, &str); 5] = [
    (Nav::Player, "Assistir e player"),
    (Nav::Server, "Servidor ScreenFlow"),
    (Nav::Transmit, "Transmitir"),
    (Nav::Monitor, "Monitoramento"),
    (Nav::Overview, "Visão geral"),
];

/// As abas da página de Configurações (`SettingsTab`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    General,
    Stream,
    Player,
    Voice,
    Server,
    Network,
}

impl Nav {
    /// A aba que o item abre (`SettingsNav_Click`); `None` para as telas que não são a página de Configurações.
    pub fn tab(self) -> Option<Tab> {
        Some(match self {
            Nav::Profile | Nav::Themes => Tab::General,
            Nav::Voice => Tab::Voice,
            Nav::Stream => Tab::Stream,
            Nav::Network => Tab::Network,
            Nav::Player | Nav::Shortcuts => Tab::Player,
            Nav::Server => Tab::Server,
            _ => return None,
        })
    }
}

/// O que foi pedido nas Configurações.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    Close,
    /// Gravar o rascunho (já conferido) no `settings.json`.
    Save(Box<AppSettings>),
    /// O aviso de um problema ao salvar (o PIN curto).
    Warning(String),
    AutoConfigure,
    ChoosePhoto,
    RemovePhoto,
    /// O tema (escuro/claro) ou a cor mudou: vale na hora.
    Appearance { light: bool, color: Option<String> },
    /// Telas que abrem fora da página de Configurações (presença, transmitir).
    OpenPresence,
    OpenTransmit,
}

/// Um encoder da lista (o nome no FFmpeg e o texto).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncoderChoice {
    pub ffmpeg_name: Option<String>,
    pub label: String,
}

/// O estado da janela de Configurações: o que está aberto e o rascunho.
#[derive(Clone, Debug, Default)]
pub struct SettingsView {
    pub open: bool,
    pub nav: Nav,
    pub draft: AppSettings,
    pub name: String,
    pub pin: String,
    pub bitrate: String,
    pub saved_text: String,
    pub encoders: Vec<EncoderChoice>,
    /// "Feita em …" da configuração automática.
    pub auto_result: String,
    /// O nome do PC, usado quando o nome fica vazio.
    pub machine_name: String,
}

impl SettingsView {
    /// Abre com uma cópia das configurações atuais (`LoadAsync`).
    pub fn open_with(&mut self, current: &AppSettings, nav: Nav, machine_name: &str) {
        self.open = true;
        self.nav = nav;
        self.draft = current.clone();
        self.name = current.device_name.clone();
        self.pin = current.pin.clone().unwrap_or_default();
        self.bitrate = bitrate_text(current.bitrate_kbps);
        self.saved_text.clear();
        self.machine_name = machine_name.to_string();
        if self.encoders.is_empty() {
            self.encoders.push(EncoderChoice { ffmpeg_name: None, label: "Automático (o melhor disponível)".into() });
        }
        self.auto_result = "Detecta a GPU, os codecs, o monitor e a rede e escolhe a melhor qualidade para este PC.".into();
    }

    /// Confere e monta as configurações a gravar (`SaveAsync`): o PIN precisa de 4 caracteres ou ficar vazio, a bitrate
    /// aceita vírgula ou ponto e vazio é automático, e o nome vazio volta a ser o nome do PC.
    pub fn build(&self) -> Result<AppSettings, String> {
        let pin = self.pin.trim();
        if (1..4).contains(&pin.chars().count()) {
            return Err("O PIN precisa ter pelo menos 4 caracteres (ou fique vazio).".into());
        }
        let mut s = self.draft.clone();
        s.bitrate_kbps = parse_number(&self.bitrate).map_or(0, |mbps| (mbps * 1000.0) as i32);
        let name = self.name.trim();
        s.device_name = if name.is_empty() { self.machine_name.clone() } else { name.to_string() };
        s.pin = (!pin.is_empty()).then(|| pin.to_string());
        Ok(s)
    }
}

/// A bitrate em Mbps como aparece no campo ("0.#" na cultura do PC: vírgula em pt-BR); vazio no automático.
pub fn bitrate_text(kbps: i32) -> String {
    if kbps <= 0 {
        return String::new();
    }
    let mbps = kbps as f64 / 1000.0;
    let rounded = (mbps * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 { format!("{}", rounded as i64) } else { format!("{rounded:.1}").replace('.', ",") }
}

/// O número digitado (vírgula ou ponto), só se for maior que zero (`TryNumber`).
pub fn parse_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0)
}

/// O texto da qualidade da festa de música (`OverviewPage.MusicLabel`).
pub fn music_label(kbps: i32) -> String {
    match kbps {
        k if k >= 320 => "320 kbps · máxima".into(),
        k if k >= 256 => "256 kbps · excelente".into(),
        k if k >= 192 => "192 kbps · muito boa".into(),
        k => format!("{k} kbps · boa"),
    }
}

/// As qualidades da câmera (`OverviewPage.CameraQualities`).
pub const CAMERA_QUALITIES: [(&str, i32, &str); 5] =
    [("720p", 30, "720p · 30 FPS"), ("1080p", 30, "1080p · 30 FPS"), ("1080p", 60, "1080p · 60 FPS"), ("1440p", 30, "1440p · 30 FPS"), ("2160p", 30, "4K · 30 FPS")];

const FEC_GROUPS: [i32; 6] = [0, 4, 6, 8, 10, 16];
const AUDIO_BITRATES: [i32; 5] = [96, 128, 160, 192, 256];

/// As imagens da página (a aurora do cartão da configuração automática).
#[derive(Default)]
pub struct Images {
    aurora: Option<TextureHandle>,
}

impl Images {
    fn aurora(&mut self, ctx: &egui::Context) -> &TextureHandle {
        self.aurora.get_or_insert_with(|| {
            let decoded = image::load_from_memory(include_bytes!("../../assets/aurora.jpg")).map(|i| i.to_rgba8());
            let image = match decoded {
                Ok(rgba) => egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()),
                Err(_) => egui::ColorImage::filled([1, 1], Color32::from_rgb(0x09, 0x11, 0x27)),
            };
            ctx.load_texture("aurora", image, egui::TextureOptions::LINEAR)
        })
    }
}

/// Desenha a janela por cima de tudo, na caixa da janela inteira.
pub fn show(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, images: &mut Images, view: &mut SettingsView) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let screen = ui.max_rect();
    let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::unique("configuracoes"));
    let mut overlay = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(screen));
    overlay.set_clip_rect(screen);
    let ui = &mut overlay;
    // O fundo escurecido: clicar nele fecha.
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(0xA6));
    let backdrop = ui.interact(screen, ui.scope_id().with("fundo"), Sense::click());

    // O cartão: 48/56/48/40 de margem, no máximo 1120 × 820, centralizado.
    let area = Rect::from_min_max(screen.min + vec2(48.0, 56.0), screen.max - vec2(48.0, 40.0));
    let size = vec2(area.width().min(1120.0), area.height().min(820.0));
    let card = Rect::from_center_size(area.center(), size);
    ui.painter().add(Shape::Rect(RectShape::filled(card.translate(vec2(0.0, 10.0)), 12.0, Color32::from_black_alpha(128)).with_blur_width(40.0)));
    ui.painter().rect_filled(card, 12.0, solid(theme, "Background"));
    let blocker = ui.interact(card, ui.scope_id().with("cartao"), Sense::click());
    if backdrop.clicked() && !blocker.contains_pointer() {
        actions.push(SettingsAction::Close);
    }
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        actions.push(SettingsAction::Close);
    }

    let nav = Rect::from_min_size(card.min, vec2(210.0, card.height()));
    ui.painter().rect_filled(nav, egui::CornerRadius { nw: 12, sw: 12, ne: 0, se: 0 }, solid(theme, "PanelGlass"));
    ui.painter().rect_filled(Rect::from_min_max(pos2(nav.max.x - 1.0, nav.min.y), nav.max), 0.0, solid(theme, "Divider"));
    nav_list(ui, theme, nav, view, &mut actions);

    let content = Rect::from_min_max(pos2(nav.max.x, card.min.y), card.max).shrink2(vec2(0.0, 1.0));
    ui.scope_builder(UiBuilder::new().max_rect(content), |ui| {
        ui.set_clip_rect(content);
        egui::ScrollArea::vertical().id_salt(("pagina", view.nav as u8)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let width = (content.width() - 80.0).min(tokens::CONTENT_MAX_WIDTH);
            let left = content.min.x + (content.width() - width) / 2.0;
            ui.add_space(8.0);
            let (row, _) = ui.allocate_exact_size(vec2(content.width(), 0.0), Sense::hover());
            let mut page = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(left, row.min.y), vec2(width, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
            page.spacing_mut().item_spacing = egui::Vec2::ZERO;
            page.set_width(width);
            match view.nav.tab() {
                Some(tab) => settings_page(&mut page, theme, gradients, images, view, tab, &mut actions),
                None => not_ported(&mut page, theme, view.nav, &mut actions),
            }
            page.add_space(40.0);
            let used = page.min_rect().height();
            ui.allocate_exact_size(vec2(content.width(), used), Sense::hover());
        });
    });
    // A borda por cima do conteúdo.
    ui.painter().rect_stroke(card, 12.0, Stroke::new(1.0, solid(theme, "BorderStrong")), egui::StrokeKind::Inside);
    actions
}

fn nav_list(ui: &mut Ui, theme: &Theme, rect: Rect, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    let left = rect.min.x + 10.0;
    let width = rect.width() - 20.0 - 1.0;
    let mut y = rect.min.y + 14.0;
    let mut item = |ui: &mut Ui, y: &mut f32, nav: Nav, label: &str| {
        let r = Rect::from_min_size(pos2(left, *y + 1.0), vec2(width, 30.0));
        let response = widgets::hit(ui, r);
        let checked = view.nav == nav;
        if checked {
            ui.painter().rect_filled(r, 6.0, solid(theme, "SurfaceRaised"));
        } else if response.hovered() {
            ui.painter().rect_filled(r, 6.0, solid(theme, "SurfaceHover"));
        }
        let ink = if checked || response.hovered() { "Text" } else { "TextMuted" };
        widgets::text(ui, pos2(r.min.x + 10.0, r.center().y), Align2::LEFT_CENTER, label, font(13.5, Weight::Regular), solid(theme, ink));
        if response.clicked() {
            match nav {
                Nav::Notifications | Nav::Privacy => actions.push(SettingsAction::OpenPresence),
                Nav::Transmit => actions.push(SettingsAction::OpenTransmit),
                _ => view.nav = nav,
            }
        }
        *y += 32.0;
    };
    for (nav, label) in NAV_MAIN {
        item(ui, &mut y, nav, label);
    }
    y += 14.0;
    widgets::text(ui, pos2(left + 10.0, y), Align2::LEFT_TOP, "MAIS", font(11.0, Weight::SemiBold), solid(theme, "TextSubtle"));
    y += 14.0 + 4.0;
    for (nav, label) in NAV_MORE {
        item(ui, &mut y, nav, label);
    }
    y += 16.0;
    let close = Rect::from_min_size(pos2(left, y), vec2(width, 34.0));
    if widgets::button(ui, theme, close, "Fechar", 14.0).on_hover_text("Fechar (Esc)").clicked() {
        actions.push(SettingsAction::Close);
    }
}

/// As telas da lista que ainda não foram passadas para a versão em Rust (Atualizações, Rede privada, Monitoramento e
/// Visão geral): dizem isso em vez de fingir que funcionam.
fn not_ported(ui: &mut Ui, theme: &Theme, nav: Nav, _actions: &mut [SettingsAction]) {
    let title = match nav {
        Nav::Updates => "Atualizações",
        Nav::PrivateNetwork => "Rede privada",
        Nav::Monitor => "Monitoramento",
        Nav::Overview => "Visão geral",
        _ => "Configurações",
    };
    ui.add_space(22.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    widgets::text(ui, pos2(r.min.x, r.center().y), Align2::LEFT_CENTER, title, font(tokens::FONT_SIZE_PAGE, Weight::Display), solid(theme, "Text"));
    ui.add_space(18.0);
    form::paragraph(ui, "Esta tela ainda está sendo passada para a versão nova do ScreenFlow.", font(tokens::FONT_SIZE_SUBTITLE, Weight::Regular), solid(theme, "TextMuted"), 22.0);
}

fn settings_page(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, images: &mut Images, view: &mut SettingsView, tab: Tab, actions: &mut Vec<SettingsAction>) {
    // O título e o botão de salvar (`Margin="0,22,0,6"`).
    ui.add_space(22.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
    widgets::text(ui, pos2(row.min.x, row.center().y), Align2::LEFT_CENTER, "Configurações", font(tokens::FONT_SIZE_PAGE, Weight::Display), solid(theme, "Text"));
    let label = "Salvar alterações";
    let w = widgets::text_width(ui, label, font(14.0, Weight::SemiBold)) + 14.0 + 10.0 + 22.0 * 2.0;
    let save = Rect::from_min_size(pos2(row.max.x - w, row.min.y), vec2(w, 44.0));
    if widgets::primary_button(ui, theme, gradients, save, "", 14.0).clicked() {
        match view.build() {
            Ok(settings) => {
                view.saved_text = String::new();
                actions.push(SettingsAction::Save(Box::new(settings)));
            }
            Err(problem) => actions.push(SettingsAction::Warning(problem)),
        }
    }
    let ink = solid(theme, "OnAccent");
    ui.painter().text(pos2(save.min.x + 22.0, save.center().y), Align2::LEFT_CENTER, "\u{E74E}", icon(14.0), ink);
    ui.painter().text(pos2(save.min.x + 22.0 + 14.0 + 10.0, save.center().y), Align2::LEFT_CENTER, label, font(14.0, Weight::SemiBold), ink);
    if !view.saved_text.is_empty() {
        widgets::text(ui, pos2(save.min.x - 14.0, save.center().y), Align2::RIGHT_CENTER, &view.saved_text, font(tokens::FONT_SIZE_CAPTION, Weight::Regular), solid(theme, "TextSubtle"));
    }
    ui.add_space(6.0);

    let stacked = ui.available_width() + 80.0 < 1000.0;
    match tab {
        Tab::General => {
            columns(ui, stacked, |ui, column| {
                if column == 0 {
                    profile_card(ui, theme, gradients, view, actions)
                } else {
                    appearance_card(ui, theme, gradients, view, actions)
                }
            });
        }
        Tab::Stream => {
            auto_card(ui, theme, gradients, images, view, actions);
            columns(ui, stacked, |ui, column| {
                if column == 0 {
                    video_card(ui, theme, gradients, view);
                } else {
                    camera_card(ui, theme, gradients, view);
                    access_card(ui, theme, gradients, view);
                }
            });
        }
        _ => {
            form::paragraph(ui, "Esta aba ainda está sendo passada para a versão nova do ScreenFlow.", font(tokens::FONT_SIZE_SUBTITLE, Weight::Regular), solid(theme, "TextMuted"), 22.0);
        }
    }
}

/// Duas colunas com 22 entre elas, ou uma embaixo da outra quando a página é estreita (`ResponsiveGrid`, abaixo de 1000).
/// `body` recebe o número da coluna (0 ou 1).
fn columns(ui: &mut Ui, stacked: bool, mut body: impl FnMut(&mut Ui, usize)) {
    let width = ui.available_width();
    if stacked {
        body(ui, 0);
        body(ui, 1);
        return;
    }
    let column = (width - 22.0) / 2.0;
    let top = ui.cursor().min;
    let mut heights = [0.0_f32; 2];
    for (i, height) in heights.iter_mut().enumerate() {
        let x = top.x + i as f32 * (column + 22.0);
        let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, top.y), vec2(column, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
        child.spacing_mut().item_spacing = egui::Vec2::ZERO;
        child.set_width(column);
        body(&mut child, i);
        *height = child.min_rect().height();
    }
    ui.allocate_exact_size(vec2(width, heights[0].max(heights[1])), Sense::hover());
}

// ───────────────────────── Geral ─────────────────────────

fn profile_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    form::card(ui, theme, form::STACK_GAP, |ui| {
        form::card_header(ui, theme, Tile::Cyan, "\u{E77B}", "Seu perfil", "Como você aparece na sala, na voz e para quem assiste.");
        let top = ui.cursor().min;
        let width = ui.available_width();
        let face = Rect::from_min_size(top + vec2(0.0, 2.0), vec2(84.0, 84.0));
        avatar::paint(ui.painter(), gradients, face, &Avatar { name: &view.name, palette: 0, photo: None, font_size: 32.0 });
        let x = face.max.x + 18.0;
        let mut column = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, top.y), vec2(width - 102.0, f32::INFINITY))).layout(egui::Layout::top_down(egui::Align::Min)));
        column.spacing_mut().item_spacing = egui::Vec2::ZERO;
        form::label(&mut column, theme, "Seu nome");
        let mut name = view.name.chars().take(40).collect::<String>();
        form::text_field(&mut column, theme, &mut name, "Como quer ser chamado", 6.0);
        view.name = name;
        form::caption(&mut column, theme, "Aparece para todo mundo da rede no lugar do nome do PC. Vale quando você salvar.", 12.0);
        let (row, _) = column.allocate_exact_size(vec2(column.available_width(), 34.0), Sense::hover());
        let choose_w = widgets::text_width(&column, "Escolher foto", font(14.0, Weight::SemiBold)) + 14.0 + 8.0 + 28.0;
        let choose = Rect::from_min_size(row.min, vec2(choose_w, 34.0));
        if widgets::button(&mut column, theme, choose, "", 14.0).clicked() {
            actions.push(SettingsAction::ChoosePhoto);
        }
        let ink = solid(theme, "Text");
        column.painter().text(pos2(choose.min.x + 14.0, choose.center().y), Align2::LEFT_CENTER, "\u{EB9F}", icon(14.0), ink);
        column.painter().text(pos2(choose.min.x + 14.0 + 14.0 + 8.0, choose.center().y), Align2::LEFT_CENTER, "Escolher foto", font(14.0, Weight::SemiBold), ink);
        let remove_w = widgets::button_width(&column, "Tirar a foto", 14.0, 12.0);
        let remove = Rect::from_min_size(pos2(choose.max.x + 8.0, row.min.y), vec2(remove_w, 34.0));
        if widgets::ghost_button(&mut column, theme, remove, "Tirar a foto", 14.0).clicked() {
            actions.push(SettingsAction::RemovePhoto);
        }
        let used = column.min_rect().height().max(86.0);
        ui.allocate_exact_size(vec2(width, used), Sense::hover());
    });
}

fn appearance_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, view: &mut SettingsView, actions: &mut Vec<SettingsAction>) {
    form::card(ui, theme, form::STACK_GAP, |ui| {
        form::card_header(ui, theme, Tile::Violet, "\u{E790}", "Aparência e janela", "O tema, a cor e o que acontece ao fechar a janela.");
        form::label(ui, theme, "Tema");
        let modes = ["Escuro".to_string(), "Claro".to_string()];
        let current = if view.draft.theme == 1 { 1 } else { 0 };
        if let Some(picked) = form::combo(ui, theme, "tema", current, &modes) {
            view.draft.theme = picked as i32;
            actions.push(SettingsAction::Appearance { light: picked == 1, color: view.draft.color_theme.clone() });
        }
        ui.add_space(form::FIELD_GAP);
        // "Cor" e o nome da cor escolhida à direita.
        let chosen = color_themes::resolve(view.draft.color_theme.as_deref());
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
        widgets::text(ui, row.min, Align2::LEFT_TOP, "Cor", font(13.0, Weight::SemiBold), solid(theme, "Text"));
        let color_name = if chosen.id == color_themes::DEFAULT.id { format!("{} (a de sempre)", chosen.name) } else { chosen.name.to_string() };
        widgets::text(ui, pos2(row.max.x, row.max.y), Align2::RIGHT_BOTTOM, &color_name, font(tokens::FONT_SIZE_CAPTION, Weight::Regular), solid(theme, "TextSubtle"));
        ui.add_space(7.0);
        // Duas fileiras de 5 bolinhas de 40 (6 entre elas), com o ✓ na escolhida.
        let (grid, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * 46.0 + 4.0), Sense::hover());
        for (i, option) in color_themes::ALL.iter().enumerate() {
            let cell = Rect::from_min_size(pos2(grid.min.x - 5.0 + (i % 5) as f32 * 46.0, grid.min.y + (i / 5) as f32 * 46.0), vec2(40.0, 40.0));
            let tip = if option.id == color_themes::DEFAULT.id { format!("{} (a de sempre)", option.name) } else { option.name.to_string() };
            let response = widgets::hit(ui, cell).on_hover_text(tip);
            let checked = option.id == chosen.id;
            let ring = if checked {
                1.0
            } else if response.hovered() {
                0.35
            } else {
                0.0
            };
            if ring > 0.0 {
                ui.painter().circle_stroke(cell.center(), 19.0, Stroke::new(2.0, solid(theme, "Text").gamma_multiply(ring)));
            }
            ui.painter().circle_filled(cell.center(), 15.0, color(option.accent));
            if checked {
                let dark = color_themes::contrast(option.accent, 0xFF0B1224) >= color_themes::contrast(option.accent, 0xFFFFFFFF);
                let ink = if dark { Color32::from_rgb(0x0B, 0x12, 0x24) } else { Color32::WHITE };
                ui.painter().text(cell.center(), Align2::CENTER_CENTER, widgets::glyph::CHECK, icon(13.0), ink);
            }
            if response.clicked() && !checked {
                view.draft.color_theme = (option.id != color_themes::DEFAULT.id).then(|| option.id.to_string());
                actions.push(SettingsAction::Appearance { light: view.draft.theme == 1, color: view.draft.color_theme.clone() });
            }
        }
        form::caption(ui, theme, "O tema e a cor valem na hora e só neste PC: cada pessoa escolhe os seus.", 16.0);
        let d = &mut view.draft;
        form::switch(ui, theme, gradients, &mut d.minimize_to_tray, "Fechar (X) leva o ScreenFlow para a bandeja, perto do relógio (a transmissão, a voz e o chat continuam). Minimizar deixa na barra de tarefas", 14.0);
        form::switch(ui, theme, gradients, &mut d.show_window_when_session_ends, "Abrir o ScreenFlow de novo quando a transmissão acabar ou o player fechar (se ele estiver na bandeja)", 14.0);
        form::switch(ui, theme, gradients, &mut d.player_in_own_window, "Abrir as transmissões numa janela separada. Desligado, elas aparecem dentro da chamada, no quadro de quem transmite (o botão do player também abre numa janela)", 14.0);
        form::switch(ui, theme, gradients, &mut d.live_overlay, "Mostrar \"AO VIVO\" e as fotos de quem assiste, quase transparentes, por cima da tela que eu transmito (não aparece na transmissão)", 0.0);
    });
}

// ───────────────────────── Transmissão ─────────────────────────

fn auto_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, images: &mut Images, view: &SettingsView, actions: &mut Vec<SettingsAction>) {
    let width = ui.available_width();
    let label = "Detectar e configurar de novo";
    let button_w = widgets::text_width(ui, label, font(14.0, Weight::SemiBold)) + 14.0 + 10.0 + 44.0;
    let text_w = width - 56.0 - 44.0 - 18.0 - 20.0 - button_w;
    let result = ui.fonts_mut(|f| {
        let mut job = egui::text::LayoutJob::simple(view.auto_result.clone(), font(13.5, Weight::Regular), Color32::from_rgb(0xC8, 0xD3, 0xEC), text_w.max(40.0));
        for s in &mut job.sections {
            s.format.line_height = Some(20.0);
        }
        f.layout_job(job)
    });
    let text_h = 25.0 + 4.0 + result.size().y;
    let height = text_h.max(46.0) + 44.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    // A aurora (UniformToFill, presa à direita) com o véu escuro por cima.
    let texture = images.aurora(ui.ctx());
    let [iw, ih] = texture.resolution();
    let scale = (rect.width() / iw as f32).max(rect.height() / ih as f32);
    let (vw, vh) = (rect.width() / scale / iw as f32, rect.height() / scale / ih as f32);
    let uv = Rect::from_min_max(pos2(1.0 - vw, 0.5 - vh / 2.0), pos2(1.0, 0.5 + vh / 2.0));
    ui.painter().add(Shape::Rect(RectShape::filled(rect, tokens::RADIUS_XL, Color32::WHITE).with_texture(texture.id(), uv)));
    gradients.fill(ui.painter(), theme, "HeroScrim", rect, tokens::RADIUS_XL);
    ui.painter().rect_stroke(rect, tokens::RADIUS_XL, Stroke::new(1.0, Color32::from_white_alpha(0x26)), egui::StrokeKind::Inside);
    let inner = rect.shrink2(vec2(28.0, 22.0));
    let tile = Rect::from_min_size(pos2(inner.min.x, inner.center().y - 22.0), vec2(44.0, 44.0));
    ui.painter().rect(tile, 12.0, Color32::from_rgba_unmultiplied(0x2E, 0xE6, 0xA6, 0x26), Stroke::new(1.0, Color32::from_rgba_unmultiplied(0x2E, 0xE6, 0xA6, 0x55)), egui::StrokeKind::Inside);
    ui.painter().text(tile.center(), Align2::CENTER_CENTER, "\u{E9F5}", icon(19.0), Color32::from_rgb(0x5D, 0xF5, 0xC2));
    let x = tile.max.x + 18.0;
    let top = inner.center().y - text_h / 2.0;
    widgets::text(ui, pos2(x, top), Align2::LEFT_TOP, "Configuração automática", font(20.0, Weight::DisplayBold), Color32::WHITE);
    ui.painter().galley(pos2(x, top + 25.0 + 4.0), result, Color32::WHITE);
    let button = Rect::from_min_size(pos2(inner.max.x - button_w, inner.center().y - 23.0), vec2(button_w, 46.0));
    if widgets::primary_button(ui, theme, gradients, button, "", 14.0).clicked() {
        actions.push(SettingsAction::AutoConfigure);
    }
    let ink = solid(theme, "OnAccent");
    ui.painter().text(pos2(button.min.x + 22.0, button.center().y), Align2::LEFT_CENTER, "\u{E945}", icon(14.0), ink);
    ui.painter().text(pos2(button.min.x + 22.0 + 14.0 + 10.0, button.center().y), Align2::LEFT_CENTER, label, font(14.0, Weight::SemiBold), ink);
    ui.add_space(form::STACK_GAP);
}

fn video_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, view: &mut SettingsView) {
    form::card(ui, theme, form::STACK_GAP, |ui| {
        form::card_header(ui, theme, Tile::Accent, "\u{E7F4}", "Transmissão de tela", "Valores iniciais; dá para mudar na hora de transmitir.");
        let d = &mut view.draft;
        let resolutions = Resolution::all();
        let resolution_text: Vec<String> = resolutions.iter().map(|r| format!("{} · {} × {}", r.label, r.width, r.height)).collect();
        let current = Resolution::from_label(Some(&d.resolution));
        let resolution_index = resolutions.iter().position(|r| r.label == current.label).unwrap_or(1);
        let fps_text: Vec<String> = FRAME_RATES.iter().map(|f| format!("{f} FPS")).collect();
        let fps_index = FRAME_RATES.iter().position(|&f| f == d.fps).unwrap_or(1);
        let (a, b) = form::combo_pair(ui, theme, Pair { ratio: 0.6, left: ("Resolução", "resolucao", resolution_index, &resolution_text), right: ("FPS", "fps", fps_index, &fps_text) });
        if let Some(i) = a {
            d.resolution = resolutions[i].label.clone();
        }
        if let Some(i) = b {
            d.fps = FRAME_RATES[i];
        }
        form::label(ui, theme, "Encoder");
        let encoder_text: Vec<String> = view.encoders.iter().map(|e| e.label.clone()).collect();
        let encoder_index = view.encoders.iter().position(|e| e.ffmpeg_name == d.preferred_encoder).unwrap_or(0);
        if let Some(i) = form::combo(ui, theme, "encoder", encoder_index, &encoder_text) {
            d.preferred_encoder = view.encoders[i].ffmpeg_name.clone();
        }
        ui.add_space(form::FIELD_GAP);
        // Bitrate (campo) e FEC (lista), lado a lado.
        let width = ui.available_width();
        let half = (width - 12.0) / 2.0;
        let (row, _) = ui.allocate_exact_size(vec2(width, 23.0 + tokens::CONTROL_HEIGHT), Sense::hover());
        form::labeled_field_at(ui, theme, Rect::from_min_size(row.min, vec2(half, row.height())), "Bitrate por pessoa (Mbps)", &mut view.bitrate, "Automático");
        let fec_text: Vec<String> = FEC_GROUPS.iter().map(|&n| if n == 0 { "Desligada".to_string() } else { format!("1 extra a cada {n}") }).collect();
        let fec_index = FEC_GROUPS.iter().position(|&n| n == d.fec_group_size).unwrap_or(4);
        if let Some(i) = form::labeled_combo_at(ui, theme, Rect::from_min_size(pos2(row.min.x + half + 12.0, row.min.y), vec2(half, row.height())), "Correção de perdas (FEC)", "fec", fec_index, &fec_text) {
            d.fec_group_size = FEC_GROUPS[i];
        }
        ui.add_space(form::FIELD_GAP);
        form::switch(ui, theme, gradients, &mut d.adaptive_quality, "Qualidade adaptativa: baixa a bitrate, depois o FPS e por último a resolução quando a rede não aguenta", form::FIELD_GAP);
    });
}

fn camera_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, view: &mut SettingsView) {
    form::card(ui, theme, form::STACK_GAP, |ui| {
        form::card_header(ui, theme, Tile::Pink, "\u{E8D6}", "Câmera, som e festa de música", "Qualidade da webcam e do áudio.");
        let d = &mut view.draft;
        form::label(ui, theme, "Qualidade da câmera");
        let camera_text: Vec<String> = CAMERA_QUALITIES.iter().map(|c| c.2.to_string()).collect();
        let camera_label = Resolution::from_label(Some(&d.camera_resolution)).label;
        let camera_index = CAMERA_QUALITIES.iter().position(|c| c.0 == camera_label && c.1 == d.camera_fps).unwrap_or(1);
        if let Some(i) = form::combo(ui, theme, "camera", camera_index, &camera_text) {
            d.camera_resolution = CAMERA_QUALITIES[i].0.to_string();
            d.camera_fps = CAMERA_QUALITIES[i].1;
        }
        ui.add_space(form::FIELD_GAP);
        let audio_text: Vec<String> = AUDIO_BITRATES.iter().map(|k| format!("{k} kbps")).collect();
        let audio_index = AUDIO_BITRATES.iter().position(|&k| k == d.audio_bitrate_kbps).unwrap_or(1);
        let music_text: Vec<String> = MUSIC_BITRATES.iter().map(|&k| music_label(k)).collect();
        let music_index = MUSIC_BITRATES.iter().position(|&k| k == d.music_bitrate_kbps).unwrap_or(1);
        let (a, b) = form::combo_pair(ui, theme, Pair { ratio: 0.5, left: ("Som na tela e na câmera", "som", audio_index, &audio_text), right: ("Som na festa de música", "musica", music_index, &music_text) });
        if let Some(i) = a {
            d.audio_bitrate_kbps = AUDIO_BITRATES[i];
        }
        if let Some(i) = b {
            d.music_bitrate_kbps = MUSIC_BITRATES[i];
        }
        form::switch(ui, theme, gradients, &mut d.keep_stream_volume, "O volume do seu PC não muda o som da transmissão: cada pessoa controla o próprio volume", 6.0);
        form::caption(ui, theme, "Abaixar ou tirar o som do Windows aqui só muda o que você ouve. Desligue se quiser que quem assiste ouça no mesmo volume que você.", 16.0);
        form::switch(ui, theme, gradients, &mut d.separate_app_audio, "Separar o som por app: a voz da rede e os apps escolhidos ficam fora da transmissão", 6.0);
        form::caption(ui, theme, "Os apps são escolhidos no cartão Som do PC, na tela Transmissão. O som é Opus estéreo 48 kHz e, na festa de música, cada pacote vai duas vezes (cópia de segurança).", 0.0);
    });
}

fn access_card(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, view: &mut SettingsView) {
    form::card(ui, theme, form::STACK_GAP, |ui| {
        form::card_header(ui, theme, Tile::Amber, "\u{E72E}", "Quem pode entrar", "Já vem liberado para quem está na sua rede do Radmin entrar direto.");
        form::label(ui, theme, "PIN padrão (opcional)");
        let mut pin = view.pin.chars().take(32).collect::<String>();
        form::text_field(ui, theme, &mut pin, "Sem PIN", form::FIELD_GAP);
        view.pin = pin;
        form::switch(ui, theme, gradients, &mut view.draft.approve_each_viewer, "Aprovar cada pessoa antes de mostrar a tela", 6.0);
        form::caption(ui, theme, "Desligado, quem está na sua rede entra sem precisar de permissão. Ligue se quiser aceitar uma pessoa de cada vez.", 0.0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitrate_text_and_parse_follow_the_csharp_rules() {
        assert_eq!(bitrate_text(0), "");
        assert_eq!(bitrate_text(8000), "8");
        assert_eq!(bitrate_text(12500), "12,5");
        assert_eq!(parse_number(" 12,5 "), Some(12.5));
        assert_eq!(parse_number("8.25"), Some(8.25));
        assert_eq!(parse_number("0"), None);
        assert_eq!(parse_number("-3"), None);
        assert_eq!(parse_number("abc"), None);
    }

    #[test]
    fn build_checks_the_pin_and_fills_the_name() {
        let mut view = SettingsView::default();
        view.open_with(&AppSettings::with_machine_name("PC-SALA"), Nav::Stream, "PC-SALA");
        view.pin = "123".into();
        assert!(view.build().is_err());
        view.pin = "  ".into();
        view.name = "   ".into();
        view.bitrate = "10,5".into();
        let built = view.build().expect("válido");
        assert_eq!(built.pin, None);
        assert_eq!(built.device_name, "PC-SALA");
        assert_eq!(built.bitrate_kbps, 10500);
        view.pin = "1234".into();
        view.bitrate = String::new();
        let built = view.build().expect("válido");
        assert_eq!(built.pin.as_deref(), Some("1234"));
        assert_eq!(built.bitrate_kbps, 0);
    }

    #[test]
    fn music_labels_match_the_overview_page() {
        let labels: Vec<String> = MUSIC_BITRATES.iter().map(|&k| music_label(k)).collect();
        assert_eq!(labels, ["128 kbps · boa", "192 kbps · muito boa", "256 kbps · excelente", "320 kbps · máxima"]);
    }
}
