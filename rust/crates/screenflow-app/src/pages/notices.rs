//! A central de notificações do sininho (`NotificationsPopup` de `MainWindow.xaml`): "Notificações", marcar todas como
//! lidas e limpar tudo, a lista (as não lidas com o fundo do destaque) e, sem nenhuma, "Tudo em dia".

use crate::theme::Theme;
use crate::ui::fonts::{Weight, font, icon};
use crate::ui::widgets::{self, solid};
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use screenflow_room::notifications::{NotificationKind, NotificationRecord, relative_with};

pub const WIDTH: f32 = 392.0;

/// O que foi pedido na central.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    MarkAllRead,
    /// Apaga todas (os pedidos que esperam resposta ficam).
    Clear,
    /// Clicou no aviso: abre o destino e marca como lido.
    Open(String),
    Remove(String),
}

/// O ícone de cada tipo de aviso (`Notifications.GlyphOf`).
pub fn glyph(kind: NotificationKind) -> &'static str {
    match kind {
        NotificationKind::DIRECT_MESSAGE => "\u{E8BD}",
        NotificationKind::CHANNEL_MESSAGE => "\u{E8F2}",
        NotificationKind::MENTION => "\u{E910}",
        NotificationKind::FRIEND_REQUEST => "\u{E8FA}",
        NotificationKind::FRIEND_ACCEPTED => "\u{E73E}",
        NotificationKind::REMOTE_CONTROL_REQUEST => "\u{E7C9}",
        NotificationKind::INCOMING_CALL => "\u{E717}",
        NotificationKind::MISSED_CALL => "\u{E7F9}",
        NotificationKind::PERSON_LIVE => "\u{E714}",
        NotificationKind::FILE_RECEIVED => "\u{E896}",
        NotificationKind::UPDATE => "\u{E895}",
        _ => "\u{E946}",
    }
}

/// O contador de um aviso que juntou várias mensagens ("99+" passando de 99).
pub fn count_text(count: i32) -> String {
    if count > 99 { "99+".into() } else { count.to_string() }
}

/// O estado da central.
#[derive(Clone, Debug, Default)]
pub struct NoticesPanel {
    pub open: bool,
    /// O canto de cima à direita do cartão (embaixo do sininho).
    pub anchor: Pos2,
    opened_pass: u64,
}

impl NoticesPanel {
    /// Abre ou fecha embaixo do sininho.
    pub fn toggle(&mut self, ctx: &egui::Context, bell: Rect) {
        self.open = !self.open;
        self.anchor = pos2(bell.max.x + 4.0, bell.max.y + 2.0 + 4.0);
        self.opened_pass = ctx.cumulative_pass_nr();
    }
}

/// A hora para os avisos: agora em ticks UTC e a conversão de ticks UTC para a hora do computador.
pub struct Clock<'a> {
    pub now: i64,
    pub to_local: &'a dyn Fn(i64) -> i64,
}

/// Desenha a central (se aberta). `records` do mais novo para o mais antigo.
pub fn show(ui: &mut Ui, theme: &Theme, panel: &mut NoticesPanel, records: &[NotificationRecord], clock: &Clock) -> Vec<NoticeAction> {
    let mut actions = Vec::new();
    if !panel.open {
        return actions;
    }
    let at = pos2(panel.anchor.x - WIDTH, panel.anchor.y);
    let area = egui::Area::new(egui::Id::unique("notificacoes")).order(egui::Order::Foreground).fade_in(false).fixed_pos(at).show(ui.ctx(), |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        body(ui, theme, records, clock, &mut actions);
    });
    let pass = ui.ctx().cumulative_pass_nr();
    let clicked_outside = ui.input(|i| i.pointer.any_click()) && !area.response.contains_pointer() && pass != panel.opened_pass;
    if clicked_outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) || actions.iter().any(|a| matches!(a, NoticeAction::Open(_))) {
        panel.open = false;
    }
    actions
}

fn body(ui: &mut Ui, theme: &Theme, records: &[NotificationRecord], clock: &Clock, actions: &mut Vec<NoticeAction>) {
    let empty = records.is_empty();
    // Mede a lista para o cartão ter a altura certa (no máximo 440 de lista, rolando).
    let rows: Vec<(f32, &NotificationRecord)> = records.iter().map(|r| (row_height(ui, r), r)).collect();
    let list_h = if empty { 0.0 } else { (8.0 + rows.iter().map(|(h, _)| h + 4.0).sum::<f32>()).min(440.0) };
    let header_h = 14.0 + 21.0 + 8.0 + if empty { 0.0 } else { 18.0 + 8.0 };
    let empty_h = if empty { 22.0 + 40.0 + 12.0 + 20.0 + 2.0 + 34.0 + 18.0 } else { 0.0 };
    let height = header_h + 1.0 + list_h + empty_h + 8.0;
    let (card, _) = ui.allocate_exact_size(vec2(WIDTH, height), Sense::click());
    let painter = ui.painter().clone();
    painter.add(egui::Shape::Rect(egui::epaint::RectShape::filled(card.translate(vec2(0.0, 8.0)), 18.0, Color32::from_black_alpha(115)).with_blur_width(32.0)));
    painter.rect(card, 18.0, solid(theme, "SurfaceRaised"), Stroke::new(1.0, solid(theme, "BorderStrong")), egui::StrokeKind::Inside);
    widgets::text(ui, pos2(card.min.x + 18.0, card.min.y + 14.0), Align2::LEFT_TOP, "Notificações", font(15.5, Weight::SemiBold), solid(theme, "Text"));
    let mut y = card.min.y + 14.0 + 21.0 + 8.0;
    if !empty {
        let unread = records.iter().any(|r| !r.read);
        let mark = link(ui, theme, pos2(card.min.x + 14.0, y), Align2::LEFT_TOP, "Marcar todas como lidas", unread);
        if mark.clicked() {
            actions.push(NoticeAction::MarkAllRead);
        }
        if link(ui, theme, pos2(card.max.x - 14.0, y), Align2::RIGHT_TOP, "Limpar tudo", true).on_hover_text("Apaga todas as notificações (os pedidos que esperam resposta ficam)").clicked() {
            actions.push(NoticeAction::Clear);
        }
        y += 18.0 + 8.0;
    }
    widgets::divider(ui, theme, Rect::from_min_size(pos2(card.min.x, y), vec2(card.width(), 1.0)));
    y += 1.0;
    if empty {
        let cx = card.center().x;
        let tile = Rect::from_center_size(pos2(cx, y + 22.0 + 20.0), vec2(40.0, 40.0));
        painter.rect_filled(tile, 12.0, solid(theme, "AccentSoft"));
        painter.text(tile.center(), Align2::CENTER_CENTER, widgets::glyph::CHECK, icon(16.0), solid(theme, "AccentText"));
        let title_y = tile.max.y + 12.0;
        painter.text(pos2(cx, title_y), Align2::CENTER_TOP, "Tudo em dia", font(14.0, Weight::SemiBold), solid(theme, "Text"));
        let mut job = egui::text::LayoutJob::single_section(
            "Mensagens, menções, amigos e avisos do ScreenFlow aparecem aqui.".into(),
            egui::TextFormat::simple(font(12.0, Weight::Regular), solid(theme, "TextSubtle")),
        );
        job.wrap.max_width = 300.0;
        job.halign = egui::Align::Center;
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(pos2(cx, title_y + 20.0 + 2.0), galley, Color32::PLACEHOLDER);
        return;
    }
    let list = Rect::from_min_max(pos2(card.min.x + 8.0, y), pos2(card.max.x - 8.0, y + list_h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.set_clip_rect(list);
        egui::ScrollArea::vertical().id_salt("avisos").auto_shrink([false, false]).max_height(list_h).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(8.0);
            for (h, record) in &rows {
                notice_row(ui, theme, list, *h, record, clock, actions);
                ui.add_space(4.0);
            }
        });
    });
}

/// Um botão de link (`LinkButton`): texto do destaque, sublinhado com o mouse em cima.
fn link(ui: &mut Ui, theme: &Theme, pos: Pos2, align: Align2, label: &str, enabled: bool) -> egui::Response {
    let f = font(12.5, Weight::SemiBold);
    let w = widgets::text_width(ui, label, f.clone());
    let rect = align.anchor_size(pos, vec2(w, 18.0));
    let response = if enabled { widgets::hit(ui, rect) } else { ui.interact(rect, ui.scope_id().with(label), Sense::hover()) };
    let ink = if !enabled {
        solid(theme, "TextSubtle")
    } else if response.hovered() {
        solid(theme, "Accent")
    } else {
        solid(theme, "AccentText")
    };
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, f, ink);
    if enabled && response.hovered() {
        ui.painter().hline(rect.x_range(), rect.max.y - 1.0, Stroke::new(1.0, ink));
    }
    response
}

const TEXT_WIDTH: f32 = WIDTH - 16.0 - 12.0 - 36.0 - 12.0 - 38.0;

fn row_height(ui: &Ui, record: &NotificationRecord) -> f32 {
    let title = ui.fonts_mut(|f| f.layout(record.title.clone(), font(14.0, Weight::SemiBold), Color32::WHITE, TEXT_WIDTH - 60.0)).size().y;
    let message = if record.body.is_empty() { 0.0 } else { 3.0 + ui.fonts_mut(|f| f.layout(record.body.clone(), font(13.0, Weight::Regular), Color32::WHITE, TEXT_WIDTH)).size().y };
    let tags = record.count > 1 || record.is_pending_critical();
    (10.0 + title + message + if tags { 6.0 + 18.0 } else { 0.0 } + 10.0).max(10.0 + 36.0 + 10.0)
}

fn notice_row(ui: &mut Ui, theme: &Theme, list: Rect, height: f32, record: &NotificationRecord, clock: &Clock, actions: &mut Vec<NoticeAction>) {
    let (slot, _) = ui.allocate_exact_size(vec2(list.width(), height), Sense::hover());
    let row = Rect::from_min_size(slot.min, vec2(list.width(), height));
    let response = widgets::hit(ui, row);
    let painter = ui.painter();
    if !record.read {
        painter.rect_filled(row, 12.0, solid(theme, "AccentSoft"));
    }
    if response.hovered() {
        painter.rect_filled(row, 12.0, solid(theme, "SurfaceHover"));
    }
    let tile = Rect::from_min_size(row.min + vec2(12.0, 10.0), vec2(36.0, 36.0));
    painter.rect_filled(tile, 10.0, solid(theme, "AccentSoft"));
    painter.text(tile.center(), Align2::CENTER_CENTER, glyph(record.kind), icon(15.0), solid(theme, "AccentText"));
    let x = tile.max.x + 12.0;
    let time = relative_with(record.time, clock.now, clock.to_local);
    let time_rect = widgets::text(ui, pos2(x + TEXT_WIDTH, row.min.y + 10.0 + 1.0), Align2::RIGHT_TOP, &time, font(12.0, Weight::Regular), solid(theme, "TextSubtle"));
    let title = ui.fonts_mut(|f| f.layout(record.title.clone(), font(14.0, Weight::SemiBold), solid(theme, "Text"), time_rect.min.x - 8.0 - x));
    let mut y = row.min.y + 10.0;
    let title_h = title.size().y;
    ui.painter().galley(pos2(x, y), title, Color32::PLACEHOLDER);
    y += title_h;
    if !record.body.is_empty() {
        let message = ui.fonts_mut(|f| f.layout(record.body.clone(), font(13.0, Weight::Regular), solid(theme, "TextMuted"), TEXT_WIDTH));
        y += 3.0;
        let h = message.size().y;
        ui.painter().galley(pos2(x, y), message, Color32::PLACEHOLDER);
        y += h;
    }
    let mut tag_x = x;
    if record.count > 1 {
        let text = count_text(record.count);
        let w = widgets::text_width(ui, &text, font(12.0, Weight::SemiBold)) + 16.0;
        let pill = Rect::from_min_size(pos2(tag_x, y + 6.0), vec2(w, 18.0));
        let r = widgets::hit(ui, pill).on_hover_text("Mensagens juntas neste aviso");
        ui.painter().rect_filled(r.rect, 9.0, solid(theme, "SurfaceSunken"));
        ui.painter().text(pill.center(), Align2::CENTER_CENTER, &text, font(12.0, Weight::SemiBold), solid(theme, "Text"));
        tag_x = pill.max.x + 8.0;
    }
    if record.is_pending_critical() {
        widgets::text(ui, pos2(tag_x, y + 6.0 + 9.0), Align2::LEFT_CENTER, "Aguardando resposta", font(12.0, Weight::SemiBold), solid(theme, "Warning"));
    }
    let remove = Rect::from_min_size(pos2(row.max.x - 8.0 - 26.0, row.min.y + 8.0), vec2(26.0, 26.0));
    let removed = widgets::icon_button(ui, theme, remove, "\u{E711}", 10.0, "Remover esta notificação").clicked();
    if removed {
        actions.push(NoticeAction::Remove(record.id.clone()));
    } else if response.clicked() {
        actions.push(NoticeAction::Open(record.id.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_and_counts_follow_the_csharp_version() {
        assert_eq!(glyph(NotificationKind::DIRECT_MESSAGE), "\u{E8BD}");
        assert_eq!(glyph(NotificationKind::SYSTEM), "\u{E946}");
        assert_eq!(count_text(7), "7");
        assert_eq!(count_text(140), "99+");
    }
}
