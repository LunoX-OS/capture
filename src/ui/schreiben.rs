//! Textfelder: Schrift und Zeiger kommen von egui, gezeichnet wird auf unserer Lage.

use super::*;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};

#[derive(Default)]
pub(super) struct Feld {
    pub an: bool,
    pub neu: bool,
    pub enter: bool,
    /// Gerade verlassen
    pub fertig: bool,
    pub hoehe: f32,
}
pub(super) type Satz<'a> = &'a dyn Fn(&str, f32) -> LayoutJob;

pub(super) fn format(s: Stil) -> TextFormat {
    TextFormat {
        font_id: egui::FontId::proportional(s.g),
        color: c32(s.farbe),
        coords: egui::epaint::text::VariationCoords::new([(b"wght", s.w)]),
        line_height: Some(s.g * 1.45),
        valign: egui::Align::Center,
        ..Default::default()
    }
}
pub(super) fn schlicht(t: &str, s: Stil, breite: f32) -> LayoutJob {
    let mut j = LayoutJob::single_section(t.to_string(), format(s));
    j.wrap.max_width = breite;
    j
}

impl App {
    /// Eine Zeile in einer Mulde
    pub(super) fn schreibzeile(&mut self, ui: &egui::Ui, id: Id, r: Rect, text: &mut String, leer: &str) -> Feld {
        self.z.mulde(r, (r.height() * 0.5).min(16.0), 3.0, tief(0.72));
        let f = self.zeile_nackt(ui, id, r.shrink2(vec2(13.0, 0.0)), text, leer, stil(14.0, 480.0, t1()));
        let k = self.bew.weich(id.with("an"), f.an, 0.16);
        if k > 0.01 {
            self.z.rahmen(r, (r.height() * 0.5).min(16.0), 1.2, mit(glut2(), 0.75 * k));
        }
        f
    }
    /// Eine Zeile ohne alles drumherum
    pub(super) fn zeile_nackt(&mut self, ui: &egui::Ui, id: Id, r: Rect, text: &mut String, leer: &str, s: Stil) -> Feld {
        self.feld(ui, id, r, text, leer, s, &|t, b| schlicht(t, s, b), false, true)
    }
    /// `gross`: bricht um und waechst nach unten. `umbruch`: Enter macht eine neue Zeile.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn feld(&mut self, ui: &egui::Ui, id: Id, r: Rect, text: &mut String, leer: &str, s: Stil, satz: Satz, gross: bool, umbruch: bool) -> Feld {
        let breite = if gross { r.width() } else { f32::INFINITY };
        let g = self.z.ctx.fonts_mut(|f| f.layout_job(satz(text, breite)));
        let hoehe = g.size().y.max(s.g * 1.45);
        let y = if gross { r.top() } else { r.center().y - hoehe * 0.5 };
        let ganz = Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), hoehe));
        if text.is_empty() {
            self.z.text_in(pos2(r.left() + 1.0, y + hoehe * 0.5), Align2::LEFT_CENTER, leer, stil(s.g, s.w.min(480.0), t3()), r.width(), 1);
        }
        let sicht = if gross { ganz } else { r }.translate(self.z.versatz).intersect(self.z.clip);
        if self.sperre() || self.z.deckung < 0.98 || !sicht.is_positive() {
            let m = self.z.geschnitten(if gross { ganz } else { r });
            self.z.galley(pos2(r.left(), y), g);
            self.z.zurueck(m);
            return Feld { hoehe, ..Default::default() };
        }
        let ctx = self.z.ctx.clone();
        // Das Enter, das hierher fuehrt, wuerde das Feld sonst gleich wieder verlassen
        if self.gleich.is_some_and(|g| g.0 == id) && !ui.input(|i| i.key_pressed(egui::Key::Enter)) && self.gleich.take().is_some_and(|g| self.zeit < g.1) {
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let ort = ganz.translate(self.z.versatz);
        let mut u = egui::Ui::new(ctx.clone(), id.with("ui"), egui::UiBuilder::new().max_rect(ort).layer_id(ui.layer_id()));
        u.set_clip_rect(sicht.expand2(vec2(2.0, 3.0)));
        let v = u.visuals_mut();
        v.selection.bg_fill = c32(mit(glut2(), 0.38));
        // Diese Farbe bekommt auch die gewaehlte Schrift
        v.selection.stroke = egui::Stroke::new(1.0, c32(t1()));
        v.text_cursor.stroke = egui::Stroke::new(2.0, c32(glut2()));
        let mut setzer = |u: &egui::Ui, t: &dyn egui::TextBuffer, _: f32| u.ctx().fonts_mut(|f| f.layout_job(satz(t.as_str(), breite)));
        let ab = ctx.graphics_mut(|g| g.entry(ui.layer_id()).next_idx().0);
        let mut e = if gross { egui::TextEdit::multiline(text).desired_rows(1) } else { egui::TextEdit::singleline(text) }.id(id).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(r.width()).layouter(&mut setzer);
        if gross && !umbruch {
            e = e.return_key(None);
        }
        let aus = e.show(&mut u);
        // Was egui gezeichnet hat, kommt auf unsere Lage, damit es auch auf einem Zettel oben liegt
        let formen = ctx.graphics_mut(|g| {
            let l = g.entry(ui.layer_id());
            let v: Vec<_> = l.all_entries().skip(ab).cloned().collect();
            for i in ab..l.next_idx().0 {
                l.reset_shape(egui::layers::ShapeIdx(i));
            }
            v
        });
        self.z.uebernehmen(formen);
        let a = &aus.response.response;
        let (an, neu, fertig) = (ctx.memory(|m| m.has_focus(id)), a.changed(), a.lost_focus());
        let enter = !gross && fertig && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if a.hovered() {
            ctx.set_cursor_icon(egui::CursorIcon::Text);
        }
        if an {
            self.schreibt = true;
            self.schreibzeiger = aus.cursor_range.map(|c| (c.primary.index.0, c.secondary.index.0));
            self.bew.unruhig |= ui.input(|i| i.focused);
        }
        Feld { an, neu, enter, fertig, hoehe }
    }
    /// Gleich in dieses Feld schreiben. Ist es noch im Anflug, sobald es da ist.
    pub(super) fn fokus(&mut self, id: Id) {
        self.gleich = Some((id, self.zeit + 1.5));
    }
    pub(super) fn fokus_weg(&mut self) {
        self.z.ctx.memory_mut(|m| {
            if let Some(f) = m.focused() {
                m.surrender_focus(f);
            }
        });
    }
    /// Schreibzeiger an eine Stelle setzen (Zeichen, nicht Bytes)
    pub(super) fn zeiger_setzen(&mut self, id: Id, n: usize) {
        let mut st = egui::text_edit::TextEditState::load(&self.z.ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(n))));
        st.store(&self.z.ctx, id);
    }
}
