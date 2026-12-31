//! A list of things looked at, one row each: a mark for how it stands, a title and its text. The
//! Rolling Pool Upgrade dialog's checks use it.

use crate::app::FrameLine;
use crate::icons::paint_glyph;
use crate::model::*;
use crate::theme::Pal;
use eframe::egui::{self, pos2, vec2, FontFamily, FontId, Rect, CornerRadius, Sense, Ui};

/// One thing looked at: how it stands, in a few words, and more.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub standing: Standing,
    pub title: String,
    pub text: String,
}

/// How wide a list's titles are: as its widest, give or take.
pub fn titles_w(ui: &Ui, titles: &[&str]) -> f32 {
    let font = FontId::new(13.0, FontFamily::Name("bold".into()));
    let widest = titles.iter().map(|t| ui.painter().layout_no_wrap(t.to_string(), font.clone(), egui::Color32::WHITE).size().x).fold(0.0, f32::max);
    (widest + 18.0).clamp(96.0, 200.0)
}

pub fn list_frame(ui: &mut Ui, pal: &Pal, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(pal.surface).corner_radius(CornerRadius::from(8.0)).inner_margin(egui::Margin::from(egui::vec2(10.0, 4.0))).line(egui::Stroke::new(1.0_f32, pal.border)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// A row: its mark (green tick, orange or red sign, grey dot; a ring while under way), its title,
/// then its text (wrapped), and a hairline under it unless it's the last.
pub fn check_row(ui: &mut Ui, pal: &Pal, c: &Check, title_w: f32, spinning: bool, last: bool) {
    let w = ui.available_width();
    let font = FontId::proportional(13.0);
    let text_w = w - 26.0 - title_w;
    let galley = ui.painter().layout(c.text.clone(), font.clone(), pal.ink_soft, text_w);
    let tg = ui.painter().layout(c.title.clone(), FontId::new(13.0, FontFamily::Name("bold".into())), pal.ink, title_w - 10.0);
    let h = (galley.size().y.max(tg.size().y) + 12.0).max(30.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter();
    let mark = Rect::from_center_size(pos2(r.min.x + 9.0, r.min.y + 15.0), vec2(15.0, 15.0));
    if spinning {
        let ui2 = &mut ui.new_child(egui::UiBuilder::new().max_rect(mark));
        ui2.add(crate::shown::Spinner::new().size(13.0));
    } else {
        match c.standing {
            Standing::Good => paint_glyph(p, mark, "check", pal.green),
            Standing::Watch | Standing::Pending => paint_glyph(p, mark, "warning", pal.orange),
            Standing::Bad => paint_glyph(p, mark, "error", pal.red),
            Standing::Unknown => {
                p.circle_filled(mark.center(), 3.5, pal.grey);
            }
        }
    }
    let p = ui.painter();
    p.galley(pos2(r.min.x + 24.0, r.min.y + 15.0 - tg.rows.first().map_or(8.0, |row| row.height() / 2.0)), tg, pal.ink);
    p.galley(pos2(r.min.x + 24.0 + title_w, r.min.y + 15.0 - galley.rows.first().map_or(8.0, |row| row.height() / 2.0)), galley, pal.ink_soft);
    if !last {
        p.line_segment([pos2(r.min.x, r.max.y), pos2(r.max.x, r.max.y)], egui::Stroke::new(1.0_f32, pal.border));
    }
}
