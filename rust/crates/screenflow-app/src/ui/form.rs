//! Os controles dos formulários (as Configurações), desenhados como os estilos de `Controls.xaml`: o cartão com o ícone e
//! o título, o rótulo, a lista de escolher (`ComboBox`), a chave (`Switch`), o campo de texto e a legenda. Cada um ocupa
//! a largura toda da coluna e desce o cursor do `Ui`, com as mesmas margens do XAML.

use super::fonts::{Weight, font, icon};
use super::paint::Gradients;
use super::widgets::{self, solid};
use crate::theme::{Theme, tokens};
use egui::epaint::RectShape;
use egui::{Align2, Color32, Id, Rect, Sense, Shape, Stroke, Ui, UiBuilder, pos2, vec2};

/// O espaço depois de um controle (`FieldGap`).
pub const FIELD_GAP: f32 = 14.0;
/// O espaço entre os cartões (`StackGap`).
pub const STACK_GAP: f32 = 20.0;

/// A cor de um ícone de cartão (`IconTile`, `IconTileCyan`, …).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Accent,
    Cyan,
    Violet,
    Pink,
    Amber,
    Blue,
}

impl Tile {
    fn keys(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Tile::Accent => ("AccentSoft", "AccentBorder", "AccentText"),
            Tile::Cyan => ("CyanSoft", "CyanSoft", "Cyan"),
            Tile::Violet => ("VioletSoft", "VioletSoft", "Violet"),
            Tile::Pink => ("PinkSoft", "PinkSoft", "Pink"),
            Tile::Amber => ("AmberSoft", "AmberSoft", "Amber"),
            Tile::Blue => ("BlueSoft", "BlueSoft", "Blue"),
        }
    }
}

/// O quadrado do ícone de um cartão.
pub fn tile(ui: &Ui, theme: &Theme, rect: Rect, kind: Tile, g: &str, size: f32, radius: f32) {
    let (fill, border, ink) = kind.keys();
    ui.painter().rect(rect, radius, solid(theme, fill), Stroke::new(1.0, solid(theme, border)), egui::StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, g, icon(size), solid(theme, ink));
}

/// Um cartão (`Card`): o vidro com a borda em degradê em volta do que `body` desenhar, com 24 de margem por dentro e o
/// espaço de baixo (`StackGap`). O fundo é desenhado depois de medir o conteúdo, por baixo dele.
pub fn card(ui: &mut Ui, theme: &Theme, bottom_gap: f32, body: impl FnOnce(&mut Ui)) {
    let background = ui.painter().add(Shape::Noop);
    let width = ui.available_width();
    let top = ui.cursor().min;
    let inner = Rect::from_min_size(top + vec2(24.0, 24.0), vec2(width - 48.0, f32::INFINITY));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.spacing_mut().item_spacing = egui::Vec2::ZERO;
    child.set_width(inner.width());
    body(&mut child);
    let used = child.min_rect().height();
    let rect = Rect::from_min_size(top, vec2(width, used + 48.0));
    ui.painter().set(background, Shape::Rect(RectShape::filled(rect, tokens::RADIUS_XL, solid(theme, "CardGlass"))));
    widgets::gradient_border(ui, theme, rect, tokens::RADIUS_XL, "CardEdge", 1.0);
    ui.allocate_exact_size(vec2(width, rect.height() + bottom_gap), Sense::hover());
}

/// O topo de um cartão: o ícone de 38, o título (`Heading`) e a legenda, com 20 embaixo.
pub fn card_header(ui: &mut Ui, theme: &Theme, kind: Tile, g: &str, title: &str, caption: &str) {
    let width = ui.available_width();
    let caption_g = ui.fonts_mut(|f| f.layout(caption.to_string(), font(tokens::FONT_SIZE_CAPTION, Weight::Regular), solid(theme, "TextSubtle"), width - 52.0));
    let height = (22.0 + caption_g.size().y).max(38.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let icon_rect = Rect::from_min_size(pos2(rect.min.x, rect.center().y - 19.0), vec2(38.0, 38.0));
    tile(ui, theme, icon_rect, kind, g, 16.0, 11.0);
    let x = icon_rect.max.x + 14.0;
    let text_top = rect.center().y - (22.0 + caption_g.size().y) / 2.0;
    widgets::text(ui, pos2(x, text_top), Align2::LEFT_TOP, title, font(tokens::FONT_SIZE_HEADING, Weight::SemiBold), solid(theme, "Text"));
    ui.painter().galley(pos2(x, text_top + 22.0), caption_g, solid(theme, "TextSubtle"));
    ui.add_space(20.0);
}

/// O rótulo em cima de um controle (`Label`: 13 seminegrito e 7 embaixo).
pub fn label(ui: &mut Ui, theme: &Theme, value: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    widgets::text(ui, rect.min, Align2::LEFT_TOP, value, font(13.0, Weight::SemiBold), solid(theme, "Text"));
    ui.add_space(7.0);
}

/// Uma legenda (`Caption`: 12, `TextSubtle`, linha de 17), com quebra de linha.
pub fn caption(ui: &mut Ui, theme: &Theme, value: &str, bottom: f32) {
    paragraph(ui, value, font(tokens::FONT_SIZE_CAPTION, Weight::Regular), solid(theme, "TextSubtle"), 17.0);
    ui.add_space(bottom);
}

/// Um texto com quebra de linha na largura toda, com a altura da linha dada.
pub fn paragraph(ui: &mut Ui, value: &str, f: egui::FontId, fill: Color32, line_height: f32) {
    let width = ui.available_width();
    let galley = ui.fonts_mut(|fonts| {
        let mut job = egui::text::LayoutJob::simple(value.to_string(), f, fill, width);
        for section in &mut job.sections {
            section.format.line_height = Some(line_height);
        }
        fonts.layout_job(job)
    });
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    ui.painter().galley(rect.min, galley, fill);
}

/// A lista de escolher (`ComboBox`): 42 de altura, fundo `SurfaceSunken`, a seta à direita e as opções numa caixa por
/// cima de tudo. Devolve a opção escolhida neste quadro.
pub fn combo(ui: &mut Ui, theme: &Theme, id: &str, selected: usize, options: &[String]) -> Option<usize> {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, tokens::CONTROL_HEIGHT), Sense::hover());
    combo_at(ui, theme, rect, id, selected, options)
}

/// A lista de escolher numa caixa já calculada.
pub fn combo_at(ui: &mut Ui, theme: &Theme, rect: Rect, id: &str, selected: usize, options: &[String]) -> Option<usize> {
    let popup_id = Id::unique(("lista", id));
    let open = ui.memory(|m| m.data.get_temp::<bool>(popup_id).unwrap_or(false));
    let response = widgets::hit(ui, rect);
    let border = if open {
        solid(theme, "Accent")
    } else if response.hovered() {
        solid(theme, "TextSubtle")
    } else {
        solid(theme, "BorderStrong")
    };
    ui.painter().rect(rect, 10.0, solid(theme, "SurfaceSunken"), Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let text = options.get(selected).map_or("", String::as_str);
    widgets::text_trimmed(ui, pos2(rect.min.x + 14.0, rect.center().y - 9.0), text, font(14.0, Weight::Medium), solid(theme, "Text"), rect.width() - 14.0 - 38.0);
    chevron(ui, pos2(rect.max.x - 20.0, rect.center().y), solid(theme, "TextMuted"));
    if response.clicked() {
        ui.memory_mut(|m| m.data.insert_temp(popup_id, !open));
    }
    if !open {
        return None;
    }
    let mut picked = None;
    let area = egui::Area::new(popup_id.with("caixa"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(rect.min.x, rect.max.y + 4.0))
        .show(ui.ctx(), |area| {
            area.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let item_h = 9.0 + 18.0 + 9.0;
            let height = item_h * options.len() as f32 + 8.0;
            let (frame, _) = area.allocate_exact_size(vec2(rect.width(), height), Sense::hover());
            area.painter().add(Shape::Rect(RectShape::filled(frame.translate(vec2(0.0, 6.0)), 12.0, Color32::from_black_alpha(90)).with_blur_width(18.0)));
            area.painter().rect(frame, 12.0, solid(theme, "SurfaceRaised"), Stroke::new(1.0, solid(theme, "BorderStrong")), egui::StrokeKind::Inside);
            for (i, option) in options.iter().enumerate() {
                let item = Rect::from_min_size(pos2(frame.min.x + 4.0, frame.min.y + 4.0 + item_h * i as f32), vec2(frame.width() - 8.0, item_h));
                let r = widgets::hit(area, item);
                if r.hovered() {
                    area.painter().rect_filled(item, 8.0, solid(theme, "SurfaceHover"));
                }
                let ink = if i == selected { solid(theme, "AccentText") } else { solid(theme, "Text") };
                widgets::text_trimmed(area, pos2(item.min.x + 12.0, item.center().y - 9.0), option, font(14.0, Weight::Medium), ink, item.width() - 44.0);
                if i == selected {
                    area.painter().text(pos2(item.max.x - 16.0, item.center().y), Align2::CENTER_CENTER, widgets::glyph::CHECK, icon(12.0), ink);
                }
                if r.clicked() {
                    picked = Some(i);
                }
            }
        });
    let clicked_outside = ui.input(|i| i.pointer.any_click()) && !area.response.contains_pointer() && !response.contains_pointer();
    if picked.is_some() || clicked_outside {
        ui.memory_mut(|m| m.data.insert_temp(popup_id, false));
    }
    picked.filter(|&i| i != selected)
}

/// A seta para baixo das listas (o `Path` da `ComboBox`), desenhada.
fn chevron(ui: &Ui, center: egui::Pos2, color: Color32) {
    let points = vec![center + vec2(-4.5, -2.0), center + vec2(0.0, 2.5), center + vec2(4.5, -2.0)];
    ui.painter().add(Shape::line(points, Stroke::new(1.4, color)));
}

/// Duas listas lado a lado com rótulo (as colunas `*`/`12`/`*` do XAML). `ratio`: a parte da esquerda (1,5* = 0,6).
pub struct Pair<'a> {
    pub ratio: f32,
    pub left: (&'a str, &'a str, usize, &'a [String]),
    pub right: (&'a str, &'a str, usize, &'a [String]),
}

/// Desenha duas listas lado a lado; devolve a escolha da esquerda e a da direita.
pub fn combo_pair(ui: &mut Ui, theme: &Theme, pair: Pair) -> (Option<usize>, Option<usize>) {
    let width = ui.available_width();
    let left_w = (width - 12.0) * pair.ratio;
    let (rect, _) = ui.allocate_exact_size(vec2(width, 16.0 + 7.0 + tokens::CONTROL_HEIGHT), Sense::hover());
    let mut column = |x: f32, w: f32, (title, id, selected, options): (&str, &str, usize, &[String])| {
        widgets::text(ui, pos2(x, rect.min.y), Align2::LEFT_TOP, title, font(13.0, Weight::SemiBold), solid(theme, "Text"));
        combo_at(ui, theme, Rect::from_min_size(pos2(x, rect.min.y + 23.0), vec2(w, tokens::CONTROL_HEIGHT)), id, selected, options)
    };
    let a = column(rect.min.x, left_w, pair.left);
    let b = column(rect.min.x + left_w + 12.0, width - left_w - 12.0, pair.right);
    ui.add_space(FIELD_GAP);
    (a, b)
}

/// A chave liga/desliga com o texto à esquerda (`Switch`): trilho de 44 × 24, ligado com o degradê do destaque.
pub fn switch(ui: &mut Ui, theme: &Theme, gradients: &mut Gradients, value: &mut bool, text: &str, bottom: f32) -> bool {
    let width = ui.available_width();
    let text_w = width - 44.0 - 16.0;
    let galley = ui.fonts_mut(|f| {
        let mut job = egui::text::LayoutJob::simple(text.to_string(), font(tokens::FONT_SIZE_BODY, Weight::Regular), solid(theme, "Text"), text_w);
        for section in &mut job.sections {
            section.format.line_height = Some(20.0);
        }
        f.layout_job(job)
    });
    let height = galley.size().y.max(24.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    ui.painter().galley(pos2(rect.min.x, rect.center().y - galley.size().y / 2.0), galley, solid(theme, "Text"));
    let track = Rect::from_min_size(pos2(rect.max.x - 44.0, rect.center().y - 12.0), vec2(44.0, 24.0));
    if *value {
        gradients.fill(ui.painter(), theme, "AccentGradient", track, 12.0);
        ui.painter().circle_filled(pos2(track.max.x - 3.0 - 8.0, track.center().y), 8.0, Color32::WHITE);
    } else {
        ui.painter().rect(track, 12.0, solid(theme, "SurfaceHover"), Stroke::new(1.0, solid(theme, "BorderStrong")), egui::StrokeKind::Inside);
        ui.painter().circle_filled(pos2(track.min.x + 3.0 + 8.0, track.center().y), 8.0, solid(theme, "TextMuted"));
    }
    ui.add_space(bottom);
    if response.clicked() {
        *value = !*value;
        return true;
    }
    false
}

/// Um campo de texto de 42 (`TextBox`) na largura toda.
pub fn text_field(ui: &mut Ui, theme: &Theme, value: &mut String, placeholder: &str, bottom: f32) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), tokens::CONTROL_HEIGHT), Sense::hover());
    let response = widgets::text_box(ui, theme, rect, value, placeholder, 14.0, vec2(14.0, 0.0));
    ui.add_space(bottom);
    response
}

/// Um campo de texto com rótulo numa coluna dada (para pares de campo e lista).
pub fn labeled_field_at(ui: &mut Ui, theme: &Theme, rect: Rect, title: &str, value: &mut String, placeholder: &str) -> egui::Response {
    widgets::text(ui, rect.min, Align2::LEFT_TOP, title, font(13.0, Weight::SemiBold), solid(theme, "Text"));
    let field = Rect::from_min_size(pos2(rect.min.x, rect.min.y + 23.0), vec2(rect.width(), tokens::CONTROL_HEIGHT));
    widgets::text_box(ui, theme, field, value, placeholder, 14.0, vec2(14.0, 0.0))
}

/// Um rótulo de lista numa coluna dada.
pub fn labeled_combo_at(ui: &mut Ui, theme: &Theme, rect: Rect, title: &str, id: &str, selected: usize, options: &[String]) -> Option<usize> {
    widgets::text(ui, rect.min, Align2::LEFT_TOP, title, font(13.0, Weight::SemiBold), solid(theme, "Text"));
    combo_at(ui, theme, Rect::from_min_size(pos2(rect.min.x, rect.min.y + 23.0), vec2(rect.width(), tokens::CONTROL_HEIGHT)), id, selected, options)
}
