//! O desenho das telas em egui: cores, degradês, fontes e o estilo base dos controles.

pub mod avatar;
pub mod fonts;
pub mod form;
pub mod mixer;
pub mod logo;
mod logo_paths;
pub mod paint;
pub mod soft;
pub mod vector;
pub mod widgets;

use crate::theme::{Theme, tokens};
use egui::{Context, CornerRadius, Stroke, Visuals};
use paint::color;

/// Aplica o tema ao estilo do egui: fundo, texto, seleção, bordas e raios, como os estilos de `Controls.xaml`.
pub fn apply_style(ctx: &Context, theme: &Theme) {
    let mut visuals = if theme.dark() { Visuals::dark() } else { Visuals::light() };
    let solid = |key: &str| color(theme.solid(key));
    visuals.override_text_color = Some(solid("Text"));
    visuals.panel_fill = solid("Background");
    visuals.window_fill = solid("SurfaceRaised");
    visuals.window_stroke = Stroke::new(1.0, solid("BorderStrong"));
    visuals.window_corner_radius = CornerRadius::same(tokens::RADIUS_LG as u8);
    visuals.menu_corner_radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    visuals.extreme_bg_color = solid("SurfaceSunken");
    visuals.faint_bg_color = solid("Surface");
    visuals.hyperlink_color = solid("AccentText");
    visuals.warn_fg_color = solid("Warning");
    visuals.error_fg_color = solid("Danger");
    visuals.selection.bg_fill = solid("AccentSoft");
    visuals.selection.stroke = Stroke::new(1.0, solid("AccentText"));
    let radius = CornerRadius::same(tokens::RADIUS_MD as u8);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = solid("Surface");
    widgets.noninteractive.weak_bg_fill = solid("Surface");
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, solid("Border"));
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, solid("Text"));
    widgets.noninteractive.corner_radius = radius;
    widgets.inactive.bg_fill = solid("SurfaceRaised");
    widgets.inactive.weak_bg_fill = solid("SurfaceRaised");
    widgets.inactive.bg_stroke = Stroke::new(1.0, solid("Border"));
    widgets.inactive.fg_stroke = Stroke::new(1.0, solid("Text"));
    widgets.inactive.corner_radius = radius;
    widgets.hovered.bg_fill = solid("SurfaceHover");
    widgets.hovered.weak_bg_fill = solid("SurfaceHover");
    widgets.hovered.bg_stroke = Stroke::new(1.0, solid("BorderStrong"));
    widgets.hovered.fg_stroke = Stroke::new(1.0, solid("Text"));
    widgets.hovered.corner_radius = radius;
    widgets.hovered.expansion = 0.0;
    widgets.active.bg_fill = solid("SurfaceHover");
    widgets.active.weak_bg_fill = solid("SurfaceHover");
    widgets.active.bg_stroke = Stroke::new(1.0, solid("AccentBorder"));
    widgets.active.fg_stroke = Stroke::new(1.0, solid("Text"));
    widgets.active.corner_radius = radius;
    widgets.active.expansion = 0.0;
    widgets.open = widgets.active;
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(tokens::CONTROL_PADDING.0, 6.0);
        style.spacing.interact_size.y = 24.0;
        style.animation_time = tokens::MEDIUM_SECONDS;
        style.override_font_id = Some(fonts::font(tokens::FONT_SIZE_BODY, fonts::Weight::Regular));
    });
}
