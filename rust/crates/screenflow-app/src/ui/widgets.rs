//! Os pedaços que se repetem nas telas, desenhados como os estilos de `Controls.xaml` e `ChatPage.xaml`: botões de ícone,
//! contadores, linhas, campos de texto e cartões com borda em degradê.

use super::fonts::{self, Weight, font, icon};
use super::paint::{Gradients, color};
use crate::theme::Theme;
use egui::epaint::{ColorMode, PathShape, PathStroke, RectShape};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

/// Ícones da fonte Segoe (os mesmos códigos do XAML).
pub mod glyph {
    pub const HOME: &str = "\u{E716}";
    pub const ADD: &str = "\u{E710}";
    pub const SEARCH: &str = "\u{E721}";
    pub const WATCH: &str = "\u{E768}";
    pub const STICKER: &str = "\u{E76E}";
    pub const BELL: &str = "\u{EA8F}";
    pub const THEME: &str = "\u{E708}";
    pub const MINIMIZE: &str = "\u{E921}";
    pub const MAXIMIZE: &str = "\u{E922}";
    pub const RESTORE: &str = "\u{E923}";
    pub const CLOSE: &str = "\u{E8BB}";
    pub const MIC: &str = "\u{E720}";
    pub const HEADPHONES: &str = "\u{E7F6}";
    pub const MIXER: &str = "\u{E9E9}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const NETWORK: &str = "\u{E8F2}";
    pub const CHEVRON_DOWN: &str = "\u{E70D}";
    pub const PEOPLE: &str = "\u{E716}";
    pub const CHECK: &str = "\u{E73E}";
    pub const VOLUME: &str = "\u{E767}";
}

/// A cor de uma chave do tema.
pub fn solid(theme: &Theme, key: &str) -> Color32 {
    color(theme.solid(key))
}

/// Texto numa posição, alinhado. Devolve a caixa ocupada.
pub fn text(ui: &Ui, pos: Pos2, align: Align2, value: &str, font: FontId, fill: Color32) -> Rect {
    ui.painter().text(pos, align, value, font, fill)
}

/// Texto que corta com reticências se passar da largura (`TextTrimming="CharacterEllipsis"`).
pub fn text_trimmed(ui: &Ui, pos: Pos2, value: &str, font: FontId, fill: Color32, max_width: f32) -> Rect {
    let galley = ui.fonts_mut(|f| {
        let mut job = egui::text::LayoutJob::simple_singleline(value.to_string(), font, fill);
        job.wrap.max_width = max_width.max(1.0);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        f.layout_job(job)
    });
    let rect = Rect::from_min_size(pos, galley.size());
    ui.painter().galley(pos, galley, fill);
    rect
}

/// Largura de um texto numa letra.
pub fn text_width(ui: &Ui, value: &str, font: FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(value.to_string(), font, Color32::WHITE).size().x)
}

/// A linha fina (`DividerLine`).
pub fn divider(ui: &Ui, theme: &Theme, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, solid(theme, "Divider"));
}

/// O contador vermelho de não lidas (`CountBadge`): degradê ao vivo, letra branca 10,5 negrito. `ring`: a borda em volta
/// (cor e espessura), como no selo dos servidores.
pub fn count_badge(ui: &Ui, theme: &Theme, gradients: &mut Gradients, anchor: Rect, text_value: &str, height: f32, ring: Option<(&str, f32)>) {
    let f = font(10.5, Weight::Bold);
    let width = (text_width(ui, text_value, f.clone()) + 10.0).max(height);
    let rect = Rect::from_min_size(anchor.min, vec2(width, height));
    let painter = ui.painter();
    if let Some((key, thickness)) = ring {
        painter.rect_filled(rect.expand(0.0), height / 2.0, solid(theme, key));
        gradients.fill(painter, theme, "LiveGradient", rect.shrink(thickness), (height / 2.0 - thickness).max(0.0));
    } else {
        gradients.fill(painter, theme, "LiveGradient", rect, height / 2.0);
    }
    painter.text(rect.center() + vec2(0.0, 0.5), Align2::CENTER_CENTER, text_value, f, Color32::WHITE);
}

/// Um botão só de ícone (`IconButton`/`GhostButton`): sem fundo, com fundo `SurfaceHover` ao passar o mouse.
pub fn icon_button(ui: &mut Ui, theme: &Theme, rect: Rect, glyph: &str, size: f32, tooltip: &str) -> Response {
    let response = ui.allocate_rect(rect, Sense::click()).on_hover_text(tooltip);
    let hovered = response.hovered();
    if hovered {
        ui.painter().rect_filled(rect, 10.0, solid(theme, "SurfaceHover"));
    }
    let fill = if hovered { solid(theme, "Text") } else { solid(theme, "TextMuted") };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon(size), fill);
    response
}

/// Um botão da janela (minimizar, maximizar, fechar: `WindowButton`/`CloseButton`).
pub fn window_button(ui: &mut Ui, theme: &Theme, rect: Rect, glyph: &str, close: bool, tooltip: &str) -> Response {
    let response = ui.allocate_rect(rect, Sense::click()).on_hover_text(tooltip);
    let hovered = response.hovered();
    if hovered {
        let fill = if close { Color32::from_rgb(0xE5, 0x35, 0x4F) } else { solid(theme, "SurfaceHover") };
        ui.painter().rect_filled(rect, 8.0, fill);
    }
    let fill = match (hovered, close) {
        (true, true) => Color32::WHITE,
        (true, false) => solid(theme, "Text"),
        _ => solid(theme, "TextMuted"),
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, icon(10.0), fill);
    response
}

/// O contorno de um retângulo arredondado como caminho (para bordas em degradê).
pub fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0).max(0.0);
    let mut points = Vec::new();
    let corners = [
        (pos2(rect.max.x - r, rect.min.y + r), -90.0f32),
        (pos2(rect.max.x - r, rect.max.y - r), 0.0),
        (pos2(rect.min.x + r, rect.max.y - r), 90.0),
        (pos2(rect.min.x + r, rect.min.y + r), 180.0),
    ];
    for (center, start) in corners {
        let steps = if r < 1.0 { 1 } else { 8 };
        for i in 0..=steps {
            let a = (start + 90.0 * i as f32 / steps as f32).to_radians();
            points.push(center + vec2(a.cos(), a.sin()) * r);
        }
    }
    points
}

/// Borda de 1 px com um degradê do tema (`CardEdge`, `NeonBorder`).
pub fn gradient_border(ui: &Ui, theme: &Theme, rect: Rect, radius: f32, key: &str, width: f32) {
    let Some(brush) = theme.brush(key).cloned() else { return };
    let inner = rect.shrink(width / 2.0);
    let stroke = PathStroke {
        width,
        color: ColorMode::UV(Arc::new(move |bounds: Rect, p: Pos2| {
            let u = ((p.x - bounds.min.x) / bounds.width().max(1.0)) as f64;
            let v = ((p.y - bounds.min.y) / bounds.height().max(1.0)) as f64;
            color(brush.at(brush.position(u, v)))
        })),
        kind: egui::StrokeKind::Middle,
    };
    ui.painter().add(Shape::Path(PathShape { points: rounded_outline(inner, radius), closed: true, fill: Color32::TRANSPARENT, stroke }));
}

/// Um cartão (`Card`): vidro translúcido com borda em degradê.
pub fn card(ui: &Ui, theme: &Theme, rect: Rect, radius: f32, fill_key: &str) {
    ui.painter().add(Shape::Rect(RectShape::filled(rect, radius, solid(theme, fill_key))));
    gradient_border(ui, theme, rect, radius, "CardEdge", 1.0);
}

/// Um campo de texto com o visual do tema (`TextBox`): fundo `SurfaceSunken`, borda `BorderStrong` (destaque com o foco,
/// `TextSubtle` com o mouse em cima) e o texto de exemplo em `TextSubtle`.
pub fn text_box(ui: &mut Ui, theme: &Theme, rect: Rect, value: &mut String, placeholder: &str, font_size: f32, padding: Vec2) -> Response {
    let id = ui.scope_id().with(("caixa", rect.min.x as i32, rect.min.y as i32));
    let focused = ui.memory(|m| m.has_focus(id));
    let hovered = ui.rect_contains_pointer(rect);
    let border = if focused {
        solid(theme, "Accent")
    } else if hovered {
        solid(theme, "TextSubtle")
    } else {
        solid(theme, "BorderStrong")
    };
    ui.painter().rect(rect, CornerRadius::same(10), solid(theme, "SurfaceSunken"), Stroke::new(1.0, border), egui::StrokeKind::Inside);
    let inner = rect.shrink2(padding);
    let edit = egui::TextEdit::singleline(value)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font(font_size, Weight::Regular))
        .text_color(solid(theme, "Text"))
        .align(Align2::LEFT_CENTER)
        .hint_text(egui::RichText::new(placeholder).color(solid(theme, "TextSubtle")).font(font(font_size, Weight::Regular)))
        .desired_width(inner.width());
    ui.put(inner, edit)
}

/// A categoria de uma lista ("MENSAGENS DIRETAS", "▾ CANAIS DE TEXTO").
pub fn category(ui: &Ui, theme: &Theme, pos: Pos2, value: &str) -> Rect {
    text(ui, pos, Align2::LEFT_CENTER, value, font(11.5, Weight::Bold), solid(theme, "TextSubtle"))
}

/// A família de ícones existe? (sem a fonte do Windows, os ícones não aparecem nas fotos de teste.)
pub fn has_icons(ui: &Ui) -> bool {
    ui.fonts(|f| f.definitions().font_data.contains_key(fonts::ICONS))
}
