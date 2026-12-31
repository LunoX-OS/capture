//! Einen Clip bearbeiten: kuerzen, Hochformat, Stellen verdecken, neu speichern. Das Original bleibt immer liegen.

use super::clips::einpassen;
use super::*;
use crate::film::ausgabe::Ausgabe;
use crate::film::{Decke, Form, Plan, DECKEN_MAX};

/// „1:07,4“. Erst runden, dann teilen, sonst steht da „0:60,0“
fn genau(t: f64) -> String {
    let z = (t * 10.0).round() as u64;
    format!("{}:{:02},{}", z / 600, z / 10 % 60, z % 10)
}
/// Kuerzer darf ein Clip nicht werden
const KURZ: f64 = 0.5;
/// Neuer Anfang bei `t`. Ist der ganze Clip kuerzer als `KURZ`, bleibt er bei null
fn neuer_anfang(t: f64, bis: f64) -> f64 {
    t.min(bis - KURZ).max(0.0)
}
fn neues_ende(t: f64, von: f64, dauer: f64) -> f64 {
    t.max(von + KURZ).min(dauer)
}

#[derive(Clone, Copy)]
enum Zug {
    /// Den Ausschnitt verschieben; die Mitte beim Anfassen
    Mitte([f32; 2]),
    /// Eine verdeckte Stelle: welche, an welcher Kante (0: ganz), wie sie vorher lag
    Decke(usize, (i8, i8), [f32; 4]),
    Neu(usize, [f32; 2]),
}
#[derive(Clone, Copy, PartialEq)]
enum Griff {
    Von,
    Bis,
    Stelle,
    /// Anfang und Ende der gewaehlten Verdeckung
    DeckeVon,
    DeckeBis,
}
pub(super) struct Schnitt {
    pub pfad: PathBuf,
    name: String,
    /// None, bis die Laenge des Clips bekannt ist
    pub plan: Option<Plan>,
    /// So kam er zuletzt beim Spieler an
    gesendet: Option<Plan>,
    px: (u32, u32),
    quelle: (u32, u32),
    dauer: f64,
    wahl: Option<usize>,
    /// Der naechste Zug im Bild wird eine neue verdeckte Stelle
    neue_stelle: bool,
    zug: Option<Zug>,
    griff: Option<Griff>,
    davor: Vec<Plan>,
    regung: f64,
    ausgabe: Option<Ausgabe>,
    fertig: Option<PathBuf>,
    /// Es gibt etwas, das noch nicht gespeichert ist; einmal auf Zurueck geklickt
    offen: bool,
    weg: f64,
}
impl Schnitt {
    /// Einen Schritt zurueck. Was gespeichert ist, sieht danach anders aus, also gilt es nicht mehr als gespeichert
    fn rueckgaengig(&mut self) {
        if let Some(p) = self.davor.pop() {
            (self.plan, self.wahl, self.regung) = (Some(p), None, -9.0);
            (self.offen, self.fertig) = (true, None);
        }
    }
    fn ungespeichert(&self) -> bool {
        self.offen && self.fertig.is_none() || self.ausgabe.is_some()
    }
}

impl App {
    pub fn ersten_bearbeiten(&mut self) {
        if let Some(d) = self.clips.first().cloned() {
            self.bearbeiten(&d.pfad);
        }
    }
    pub(super) fn bearbeiten(&mut self, p: &Path) {
        let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.schnitt = Some(Schnitt { pfad: p.into(), name, plan: None, gesendet: None, px: (0, 0), quelle: (0, 0), dauer: 0.0, wahl: None, neue_stelle: false, zug: None, griff: None, davor: Vec::new(), regung: -9.0, ausgabe: None, fertig: None, offen: false, weg: -9.0 });
        self.filter_seit = self.zeit;
        self.spieler_halten();
    }
    /// Fragt einmal nach, bevor etwas Ungespeichertes verloren geht: „Zurück“ heisst dann „Verwerfen?“
    pub(super) fn schnitt_darf_weg(&mut self) -> bool {
        let zeit = self.zeit;
        let Some(s) = self.schnitt.as_mut().filter(|s| s.ungespeichert() && !teile::bestaetigt(zeit, s.weg)) else { return true };
        s.weg = zeit + teile::RUECKFRAGE;
        false
    }
    /// Zurueck zur Sammlung. Eine laufende Ausgabe wird abgebrochen
    pub(super) fn schnitt_verlassen(&mut self) {
        let Some(s) = self.schnitt.take() else { return };
        self.schnitt_abbrechen(s);
        // „Noch nicht gespeichert“ stimmt jetzt nicht mehr
        self.hinweis = None;
        self.regal.streifen = None;
        self.filter_seit = self.zeit;
        self.spieler_weg();
    }
    fn schnitt_abbrechen(&mut self, s: Schnitt) {
        if let Some(a) = s.ausgabe {
            a.f.abbruch.store(true, std::sync::atomic::Ordering::Relaxed);
            // Wartet, damit keine halbe Datei liegen bleibt
            let _ = a.ergebnis();
        }
    }
    pub(super) fn schnitt_schluss(&mut self) {
        if let Some(s) = self.schnitt.take() {
            self.schnitt_abbrechen(s);
        }
    }
    /// Ein Zug ist ein Schritt fuer Rueckgaengig, nicht hundert
    fn merken(&mut self, vorher: Plan) {
        let zeit = self.zeit;
        if let Some(s) = &mut self.schnitt {
            if zeit - s.regung > 0.8 {
                s.davor.push(vorher);
                if s.davor.len() > 60 {
                    s.davor.remove(0);
                }
            }
            (s.regung, s.offen, s.fertig) = (zeit, true, None);
        }
    }

    // ---------- Mitte ----------
    pub(super) fn schneiden(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let lage = self.regal.lage.clone();
        let px = self.vorschau_px();
        let Some(s) = &mut self.schnitt else { return };
        if s.plan.is_none() && lage.dauer > 0.0 && lage.groesse.0 > 0 {
            (s.plan, s.quelle, s.dauer) = (Some(Plan::neu(lage.dauer)), lage.groesse, lage.dauer);
        }
        if let (Some(sp), Some(p)) = (&self.regal.spieler, &s.plan) {
            if s.gesendet.as_ref() != Some(p) {
                sp.plan(p);
                s.gesendet = Some(p.clone());
            }
            if s.px != px {
                sp.groesse(px);
                s.px = px;
            }
        }
        let (name, offen, weg) = (s.name.clone(), s.ungespeichert(), s.weg);
        // Was jetzt gespeichert wird, steht fest. Aenderungen waeren nicht in der Datei
        let gibt_aus = s.ausgabe.is_some();
        let k = self.auftritt(t0, 0);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        let fragt = offen && self.zeit < weg;
        let q = Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 14.0), vec2(if fragt { 150.0 } else { 104.0 }, 36.0));
        let mut zurueck = self.warnpille(ui, Id::unique("schnitt-zurueck"), q, Some("zurueck"), if fragt { "Verwerfen?" } else { "Zurück" }, fragt, 13.5);
        // Gehaltenes Esc wiederholt sich, das ist keine Antwort auf die Rueckfrage
        zurueck |= !self.schrieb && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, .. })));
        self.z.text_in(pos2(q.right() + 18.0, r.top() + 32.0), Align2::LEFT_CENTER, &name, stil(16.0, 620.0, kopf()), r.right() - 150.0 - q.right(), 1);
        let alt_tot = self.tot;
        self.tot |= gibt_aus;
        let kann = !gibt_aus && self.schnitt.as_ref().is_some_and(|s| !s.davor.is_empty());
        let m2 = self.z.mit(if kann { 1.0 } else { 0.4 }, Vec2::ZERO);
        let mut rueck = self.rund(ui, Id::unique("schnitt-rueck"), pos2(r.right() - 34.0, r.top() + 32.0), 36.0, "rueck", false);
        // Nicht mitten im Ziehen: Danach haette die Maus eine andere Stelle am Haken
        rueck |= !self.schrieb && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z) && !i.pointer.any_down());
        self.z.zurueck(m2);
        if let Some(s) = self.schnitt.as_mut().filter(|_| rueck && kann) {
            s.rueckgaengig();
        }
        self.z.linie(pos2(r.left() + 14.0, r.top() + 62.0), pos2(r.right() - 14.0, r.top() + 62.0), 1.0, fein(0.08));
        let unten = r.bottom() - 166.0;
        self.bildflaeche(ui, Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 76.0), pos2(r.right() - 16.0, unten - 8.0)));
        self.zeitleiste(ui, Rect::from_min_max(pos2(r.left() + 16.0, unten), pos2(r.right() - 16.0, r.bottom() - 14.0)));
        self.z.zurueck(m);
        self.schnitt_tasten(ui);
        self.tot = alt_tot;
        if zurueck && self.schnitt_darf_weg() {
            self.schnitt_verlassen();
        }
    }
    fn schnitt_tasten(&mut self, ui: &egui::Ui) {
        if self.schrieb || self.sperre() {
            return;
        }
        use egui::Key as K;
        let t = |k| ui.input(|i| i.key_pressed(k));
        if t(K::Space) {
            self.spielen_umschalten();
        }
        let zeit = self.regal.lage.zeit;
        let schritt = if ui.input(|i| i.modifiers.shift) { 1.0 } else { 1.0 / 60.0 };
        let d = t(K::ArrowRight) as i32 - t(K::ArrowLeft) as i32;
        if let Some(sp) = self.regal.spieler.as_ref().filter(|_| d != 0) {
            sp.spielen(false);
            sp.zu((zeit + d as f64 * schritt).max(0.0));
        }
        let Some(s) = &mut self.schnitt else { return };
        let Some(vorher) = s.plan.clone() else { return };
        let mut p = vorher.clone();
        if t(K::A) {
            p.von = neuer_anfang(zeit, p.bis);
        }
        if t(K::E) {
            p.bis = neues_ende(zeit, p.von, s.dauer);
        }
        if t(K::Delete) && !ui.input(|i| i.pointer.any_down()) {
            if let Some(i) = s.wahl.take().filter(|i| *i < p.decken.len()) {
                p.decken.remove(i);
            }
        }
        if p != vorher {
            s.plan = Some(p);
            self.merken(vorher);
        }
    }
    fn bildflaeche(&mut self, ui: &egui::Ui, r: Rect) {
        let Some(s) = &self.schnitt else { return };
        let Some(plan) = s.plan.clone() else {
            let t = self.regal.lage.fehler.clone().unwrap_or("Einen Moment …".into());
            self.z.mittig(r.center().x, r.center().y, &t, stil(14.0, 480.0, t3()));
            return;
        };
        let (quelle, wahl, neue, laeuft, zeit) = (s.quelle, s.wahl, s.neue_stelle, self.regal.lage.laeuft, self.regal.lage.zeit);
        let ziel = plan.ziel(quelle);
        let q = einpassen(r, ziel.0 as f32 / ziel.1 as f32);
        self.z.leuchte(q.expand(1.0), 3.0, fein(0.12), 1.0, 18.0, 0.0);
        self.z.kaestchen(q, 2.0, rgba(0x0c0a0b, 1.0));
        if let Some((_, t)) = &self.regal.film {
            let t = t.id();
            self.z.bild(t, q, 2.0, 1.0);
        }
        let b = plan.blick(quelle);
        let hin = |x: f32, y: f32| pos2(q.left() + (x - b[0]) / b[2] * q.width(), q.top() + (y - b[1]) / b[3] * q.height());
        let her = |p: Pos2| [b[0] + (p.x - q.left()) / q.width() * b[2], b[1] + (p.y - q.top()) / q.height() * b[3]];
        let kasten = |d: &[f32; 4]| Rect::from_min_max(hin(d[0], d[1]), hin(d[0] + d[2], d[1] + d[3]));
        let gilt = |d: &Decke| zeit >= d.von - 0.05 && zeit <= d.bis + 0.05;

        let mut p = plan.clone();
        let (mut wahl_neu, mut klick) = (wahl, false);
        if !self.sperre() {
            let a = ui.interact(q.translate(self.z.versatz), Id::unique("bildflaeche"), Sense::click_and_drag());
            let v = self.z.versatz;
            let maus = a.hover_pos().or(a.interact_pointer_pos()).map(|m| m - v);
            // Wo wuerde man jetzt anfassen? Die gewaehlte Stelle zuerst, dann die oberste darunter
            let unter = |m: Pos2| -> Option<(usize, (i8, i8))> {
                let kante = |r: Rect| -> Option<(i8, i8)> {
                    if !r.expand(9.0).contains(m) {
                        return None;
                    }
                    let f = |w: f32, a: f32, b: f32| if (w - a).abs() < 9.0 { -1 } else if (w - b).abs() < 9.0 { 1 } else { 0 };
                    Some((f(m.x, r.left(), r.right()), f(m.y, r.top(), r.bottom())))
                };
                if let Some((i, k)) = wahl.and_then(|i| Some((i, kante(kasten(&plan.decken.get(i)?.r))?))) {
                    return Some((i, k));
                }
                plan.decken.iter().enumerate().rev().find(|(_, d)| gilt(d) && kasten(&d.r).contains(m)).map(|(i, _)| (i, (0, 0)))
            };
            let verschiebbar = plan.form != Form::Original;
            if let Some(m) = maus {
                use egui::CursorIcon as C;
                let c = match unter(m) {
                    _ if neue => C::Crosshair,
                    Some((_, (0, 0))) => C::Move,
                    Some((_, (0, _))) => C::ResizeVertical,
                    Some((_, (_, 0))) => C::ResizeHorizontal,
                    Some((_, (x, y))) if x == y => C::ResizeNwSe,
                    Some(_) => C::ResizeNeSw,
                    None if verschiebbar => C::Grab,
                    None => C::PointingHand,
                };
                ui.ctx().set_cursor_icon(c);
            }
            let druck = ui.input(|i| i.pointer.press_origin()).map(|m| m - v);
            // Stellen lassen sich schon nach 6 Punkten ziehen, fuer egui ist es da vielleicht noch ein Klick
            let (haelt, zog) = (a.is_pointer_button_down_on(), self.schnitt.as_ref().is_some_and(|s| s.zug.is_some()));
            if haelt && !zog {
                if let Some(o) = druck.filter(|o| maus.is_some_and(|m| m.distance(*o) > 6.0)) {
                    let zug = if neue && p.decken.len() < DECKEN_MAX {
                        let u = her(o);
                        p.decken.push(Decke { r: [u[0].clamp(0.0, 1.0), u[1].clamp(0.0, 1.0), 0.0, 0.0], von: 0.0, bis: f64::MAX });
                        wahl_neu = Some(p.decken.len() - 1);
                        Some(Zug::Neu(p.decken.len() - 1, u))
                    } else if let Some((i, k)) = unter(o) {
                        wahl_neu = Some(i);
                        Some(Zug::Decke(i, k, plan.decken[i].r))
                    } else if verschiebbar && a.dragged() {
                        Some(Zug::Mitte([b[0] + b[2] * 0.5, b[1] + b[3] * 0.5]))
                    } else {
                        None
                    };
                    if let Some(s) = &mut self.schnitt {
                        s.zug = zug;
                    }
                }
            }
            let zug = self.schnitt.as_ref().and_then(|s| s.zug);
            if let (Some(zug), Some(o), Some(m)) = (zug, druck, a.interact_pointer_pos().map(|m| m - v)) {
                let (dx, dy) = ((m.x - o.x) / q.width() * b[2], (m.y - o.y) / q.height() * b[3]);
                match zug {
                    Zug::Mitte(c) => p.mitte = [(c[0] - dx).clamp(0.0, 1.0), (c[1] - dy).clamp(0.0, 1.0)],
                    Zug::Neu(i, u) => {
                        let e = her(m);
                        if let Some(d) = p.decken.get_mut(i) {
                            d.r = aus_ecken([u[0], u[1]], e);
                        }
                    }
                    Zug::Decke(i, k, alt) => {
                        if let Some(d) = p.decken.get_mut(i) {
                            d.r = gezogen(alt, k, dx, dy);
                        }
                    }
                }
            }
            if zog && !haelt {
                if let Some(s) = &mut self.schnitt {
                    if let Some(Zug::Neu(i, _)) = s.zug.take() {
                        // Nur ein Zucken: Das wird keine Stelle, der naechste Zug zaehlt
                        if p.decken.get(i).is_some_and(|d| d.r[2] < 0.01 || d.r[3] < 0.01) {
                            p.decken.remove(i);
                            wahl_neu = None;
                        } else {
                            s.neue_stelle = false;
                        }
                    }
                }
            }
            if a.clicked() && !zog {
                let u = maus.and_then(unter);
                klick = u.is_none() && wahl.is_none() && !neue;
                wahl_neu = u.map(|u| u.0);
            }
        }
        if let Some(s) = &mut self.schnitt {
            s.wahl = wahl_neu;
        }
        if p != plan {
            if let Some(s) = &mut self.schnitt {
                s.plan = Some(p.clone());
            }
            self.merken(plan);
        }
        if klick {
            self.spielen_umschalten();
        }
        // Rahmen um die verdeckten Stellen
        let m = self.z.auf_lage(1);
        self.z.geschnitten(q.expand(6.0));
        for (i, d) in p.decken.iter().enumerate() {
            let gewaehlt = wahl_neu == Some(i);
            if !gewaehlt && (!gilt(d) || laeuft) {
                continue;
            }
            let k = kasten(&d.r);
            self.z.rahmen(k, 1.0, if gewaehlt { 2.0 } else { 1.0 }, if gewaehlt { glut2() } else { rgba(0xffffff, 0.45) });
            if gewaehlt {
                for e in [k.left_top(), k.right_top(), k.left_bottom(), k.right_bottom()] {
                    self.z.kaestchen(Rect::from_center_size(e, Vec2::splat(10.0)), 5.0, rgb(0xffffff));
                    self.z.kaestchen(Rect::from_center_size(e, Vec2::splat(6.0)), 3.0, glut2());
                }
            }
        }
        self.z.zurueck(m);
        if neue {
            let text = "Zieh im Bild über die Stelle, die niemand sehen soll";
            let s = stil(13.5, 580.0, rgb(0xffffff));
            let g = Rect::from_center_size(pos2(q.center().x, q.top() + 28.0), vec2(self.z.messen(text, s).x + 28.0, 32.0));
            self.z.kaestchen(g, 16.0, rgba(0x0c0a0b, 0.82));
            self.z.mittig(g.center().x, g.center().y, text, s);
        }
    }
    fn zeitleiste(&mut self, ui: &egui::Ui, r: Rect) {
        let Some(s) = &self.schnitt else { return };
        let (dauer, pfad, wahl, griff) = (s.dauer, s.pfad.clone(), s.wahl, s.griff);
        let Some(plan) = s.plan.clone().filter(|_| dauer > 0.0) else { return };
        let (zeit, laeuft) = (self.regal.lage.zeit, self.regal.lage.laeuft);
        let y = r.top() + 24.0;
        if self.rund(ui, Id::unique("schnitt-spielen"), pos2(r.left() + 22.0, y), 42.0, if laeuft { "pause9" } else { "medien" }, true) {
            self.spielen_umschalten();
        }
        let x = self.z.links(r.left() + 58.0, y, &genau(zeit), stil(16.0, 640.0, t1())).right();
        let rest = plan.bis - plan.von;
        self.z.links(x + 14.0, y, &format!("Länge {}", genau(rest)), stil(13.0, 480.0, t3()));
        self.lautstaerke(ui, r.right() - 120.0, y, 118.0);
        let mut p = plan.clone();
        let mitte = r.center().x + 20.0;
        for (i, (text, vor)) in [("Anfang hier", true), ("Ende hier", false)].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(mitte - 112.0 + i as f32 * 116.0, y - 16.0), vec2(108.0, 32.0));
            if self.pille(ui, Id::unique(("hier", i)), q, None, text, false, 12.5) {
                if vor { p.von = neuer_anfang(zeit, p.bis) } else { p.bis = neues_ende(zeit, p.von, dauer) }
            }
        }

        // Der Clip als Bilderreihe
        let bahn = Rect::from_min_max(pos2(r.left() + 10.0, y + 34.0), pos2(r.right() - 10.0, y + 86.0));
        self.streifen_holen(&pfad, bahn.width() / bahn.height());
        let zu_x = |t: f64| bahn.left() + (t / dauer).clamp(0.0, 1.0) as f32 * bahn.width();
        self.z.mulde(bahn.expand(3.0), 12.0, 3.0, tief(0.85));
        if let Some((t, form)) = self.regal.streifen.as_ref().and_then(|s| s.1.as_ref()).map(|(t, f)| (t.id(), *f)) {
            self.z.bild_fuellend(t, form, bahn, 9.0, 1.0, 1.0);
        }
        let mut ziel_zeit = None;
        let mut neuer_griff = griff;
        // Verdeckung der gewaehlten Stelle auf einer schmalen Bahn darunter
        let spur = Rect::from_min_max(pos2(bahn.left(), bahn.bottom() + 13.0), pos2(bahn.right(), bahn.bottom() + 33.0));
        let gewaehlt = wahl.and_then(|i| plan.decken.get(i).map(|d| (i, *d)));
        if !self.sperre() {
            let v = self.z.versatz;
            let a = ui.interact(bahn.expand2(vec2(12.0, 6.0)).translate(v), Id::unique("bahn"), Sense::click_and_drag());
            let nah = |m: Pos2| {
                let (dv, db) = ((m.x - zu_x(plan.von)).abs(), (m.x - zu_x(plan.bis)).abs());
                if dv.min(db) > 12.0 { Griff::Stelle } else if dv < db { Griff::Von } else { Griff::Bis }
            };
            if let Some(m) = a.hover_pos() {
                ui.ctx().set_cursor_icon(if griff.unwrap_or(nah(m - v)) == Griff::Stelle { egui::CursorIcon::PointingHand } else { egui::CursorIcon::ResizeHorizontal });
            }
            let mut b = None;
            if let Some((_, d)) = gewaehlt {
                let c = ui.interact(spur.expand2(vec2(12.0, 5.0)).translate(v), Id::unique("spur"), Sense::click_and_drag());
                if c.hovered() || c.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
                if c.is_pointer_button_down_on() {
                    b = c.interact_pointer_pos().map(|m| (m - v, if (m.x - v.x - zu_x(d.von)).abs() < (m.x - v.x - zu_x(d.bis)).abs() { Griff::DeckeVon } else { Griff::DeckeBis }));
                }
            }
            let zieht = if a.is_pointer_button_down_on() { a.interact_pointer_pos().map(|m| (m - v, nah(m - v))) } else { b };
            neuer_griff = zieht.map(|(_, n)| griff.unwrap_or(n));
            if let (Some((m, _)), Some(g)) = (zieht, neuer_griff) {
                let t = ((m.x - bahn.left()) / bahn.width()).clamp(0.0, 1.0) as f64 * dauer;
                let t = match (g, gewaehlt) {
                    (Griff::Von, _) => { p.von = neuer_anfang(t, p.bis); p.von }
                    (Griff::Bis, _) => { p.bis = neues_ende(t, p.von, dauer); p.bis }
                    (Griff::DeckeVon, Some((i, d))) => { p.decken[i].von = if t < 0.05 { 0.0 } else { t.min(d.bis.min(dauer) - 0.1) }; p.decken[i].von }
                    (Griff::DeckeBis, Some((i, d))) => { p.decken[i].bis = if t > dauer - 0.05 { f64::MAX } else { t.max(d.von + 0.1) }; p.decken[i].bis.min(dauer) }
                    _ => t,
                };
                ziel_zeit = Some(t);
            }
        }
        // Was wegfaellt, liegt im Dunkeln
        let lage = self.z.auf_lage(1);
        let (xv, xb) = (zu_x(p.von), zu_x(p.bis));
        let dunkel = rgba(0x080607, 0.72);
        self.z.kaestchen(bahn.with_max_x(xv), 9.0, dunkel);
        self.z.kaestchen(bahn.with_min_x(xb), 9.0, dunkel);
        let innen = Rect::from_min_max(pos2(xv, bahn.top()), pos2(xb, bahn.bottom()));
        self.z.rahmen(innen.expand(1.5), 9.0, 2.5, glut2());
        for (x, g) in [(xv, Griff::Von), (xb, Griff::Bis)] {
            let an = self.bew.weich(Id::unique(("griff", x == xv)), neuer_griff == Some(g), 0.12);
            let k = Rect::from_center_size(pos2(x, bahn.center().y), vec2(12.0 + 2.0 * an, bahn.height() + 10.0));
            self.z.kaestchen(k, 5.0, glut2());
            self.z.kaestchen(Rect::from_center_size(k.center(), vec2(2.0, 16.0)), 1.0, auf_glut());
        }
        let xz = zu_x(ziel_zeit.unwrap_or(zeit));
        self.z.kaestchen(Rect::from_center_size(pos2(xz, bahn.center().y), vec2(5.0, bahn.height() + 16.0)), 2.5, rgba(0x000000, 0.5));
        self.z.kaestchen(Rect::from_center_size(pos2(xz, bahn.center().y), vec2(3.0, bahn.height() + 14.0)), 1.5, rgb(0xffffff));
        if let Some((i, d)) = gewaehlt.and_then(|(i, _)| p.decken.get(i).map(|d| (i, *d))) {
            self.z.mulde(spur, 7.0, 2.0, tief(0.7));
            let k = Rect::from_min_max(pos2(zu_x(d.von), spur.top() + 2.0), pos2(zu_x(d.bis.min(dauer)), spur.bottom() - 2.0));
            self.z.kaestchen(k, 5.0, mit(glut2(), 0.75));
            for x in [k.left(), k.right()] {
                self.z.kappe(Rect::from_center_size(pos2(x, spur.center().y), vec2(10.0, 24.0)), 5.0, 0.0, 0.0);
            }
            self.z.text_in(pos2(k.center().x, spur.center().y), Align2::CENTER_CENTER, &format!("Stelle {} verdeckt", i + 1), stil(11.5, 620.0, auf_glut()), k.width() - 20.0, 1);
        } else {
            self.z.links(bahn.left(), spur.center().y, "Leertaste spielt ab  ·  Pfeile gehen Bild für Bild, mit Umschalt eine Sekunde  ·  A setzt den Anfang, E das Ende", stil(12.0, 440.0, t3()));
        }
        self.z.zurueck(lage);
        if let Some(s) = &mut self.schnitt {
            s.griff = neuer_griff;
            if p != plan {
                s.plan = Some(p.clone());
            }
        }
        if p != plan {
            self.merken(plan);
        }
        if let (Some(t), Some(sp)) = (ziel_zeit, &self.regal.spieler) {
            if laeuft && griff.is_none() {
                sp.spielen(false);
            }
            if (t - zeit).abs() > 0.004 {
                sp.zu(t);
            }
        }
    }

    // ---------- Rechts ----------
    pub(super) fn schnitt_rechts(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let Some(s) = &self.schnitt else { return };
        let Some(plan) = s.plan.clone() else { return };
        let (quelle, wahl, neue, dauer, zeit) = (s.quelle, s.wahl, s.neue_stelle, s.dauer, self.regal.lage.zeit);
        let gibt_aus = s.ausgabe.is_some();
        let mut p = plan.clone();
        let (mut wahl_neu, mut neue_neu) = (wahl, neue);
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        let alt_tot = self.tot;
        self.tot |= gibt_aus;
        let m2 = self.z.mit(if gibt_aus { 0.45 } else { 1.0 }, Vec2::ZERO);
        let (l, re) = (r.left() + 20.0, r.right() - 20.0);
        let titel = |a: &mut Self, y: f32, t: &str| _ = a.z.links(l, y, t, stil(15.0, 640.0, kopf()));

        // Format: drei Karten mit der Form darauf
        titel(self, r.top() + 28.0, "Format");
        let b = (re - l - 20.0) / 3.0;
        for (i, (f, name, satz)) in [(Form::Original, "Original", "wie aufgenommen"), (Form::Ausschnitt, "Hochformat", "füllt das Handy"), (Form::Ganz, "Ganz drin", "Rand unscharf")].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(l + i as f32 * (b + 10.0), r.top() + 48.0), vec2(b, 112.0));
            let id = Id::unique(("form", i));
            let t = self.taste(ui, id, q);
            let k = self.bew.weich(id.with("wahl"), p.form == f, 0.2);
            self.kasten(q, t.an, k);
            let c = pos2(q.center().x, q.top() + 38.0);
            let farbe = misch(misch(t3(), t1(), t.an), funke(), k);
            let g = if f == Form::Original { vec2(58.0, 33.0) } else { vec2(27.0, 48.0) };
            let e = Rect::from_center_size(c, g);
            self.z.rahmen(e, 4.0, 1.8, farbe);
            if f == Form::Ganz {
                self.z.kaestchen(Rect::from_center_size(c, vec2(g.x - 4.0, 13.0)), 1.0, mit(farbe, 0.55));
            } else {
                self.z.kaestchen(e.shrink(4.0), 2.0, mit(farbe, 0.32));
            }
            self.z.mittig(c.x, q.bottom() - 33.0, name, stil(13.0, 600.0, misch(t2(), t1(), k.max(t.an))));
            self.z.mittig(c.x, q.bottom() - 16.0, satz, stil(11.0, 440.0, t3()));
            if t.klick {
                (p.form, p.nah, p.mitte) = (f, 1.0, [0.5; 2]);
            }
        }
        let mut y = r.top() + 172.0;
        if p.form != Form::Original {
            let q = Rect::from_min_max(pos2(l - 6.0, y), pos2(re, y + 54.0));
            self.z.links(l, q.center().y - 9.0, "Näher ran", stil(14.0, 520.0, t1()));
            self.z.links(l, q.center().y + 10.0, "Im Bild ziehen verschiebt den Ausschnitt", stil(12.0, 440.0, t3()));
            let n = self.regler(ui, Id::unique("nah"), q, 100.0, 300.0, p.nah * 100.0, 100.0);
            p.nah = (n / 100.0).clamp(1.0, 3.0);
            y += 58.0;
        }
        y += 8.0;
        self.z.linie(pos2(l, y), pos2(re, y), 1.0, fein(0.08));

        titel(self, y + 28.0, "Verdecken");
        let voll = p.decken.len() >= DECKEN_MAX;
        let q = Rect::from_min_max(pos2(re - 140.0, y + 12.0), pos2(re, y + 44.0));
        if !voll && self.pille(ui, Id::unique("neue-stelle"), q, Some(if neue { "x" } else { "plus" }), if neue { "Abbrechen" } else { "Neue Stelle" }, neue, 12.5) {
            (neue_neu, wahl_neu) = (!neue, None);
        }
        y += 58.0;
        if p.decken.is_empty() {
            self.z.text_in(pos2(l, y), Align2::LEFT_TOP, "Für Namen, Chats und alles, was niemand sehen soll. In der neuen Datei ist dort nur noch eine dunkle Fläche.", stil(12.5, 440.0, t3()), re - l, 3);
            y += 46.0;
        }
        let mut weg = None;
        for (i, d) in p.decken.iter().enumerate() {
            let q = Rect::from_min_size(pos2(l - 8.0, y), vec2(re - l + 16.0, 30.0));
            let id = Id::unique(("stelle", i));
            let t = self.taste(ui, id, q.with_max_x(q.right() - 36.0));
            let k = self.bew.weich(id.with("wahl"), wahl == Some(i), 0.16);
            self.z.flaeche(q, 9.0, mit(misch(fein(1.0), glut2(), k), 0.05 * t.an + 0.16 * k), mit(misch(fein(1.0), glut2(), k), 0.03 * t.an + 0.12 * k));
            self.z.links(l, q.center().y, &format!("Stelle {}", i + 1), stil(13.5, 560.0, t1()));
            let ganz = d.von <= 0.0 && d.bis >= dauer;
            let wann = if ganz { "ganzer Clip".into() } else { format!("{:.1} bis {:.1} s", d.von, d.bis.min(dauer)).replace('.', ",") };
            self.z.rechts(q.right() - 42.0, q.center().y, &wann, stil(12.5, 440.0, t3()));
            if self.zeichen(ui, id.with("weg"), pos2(q.right() - 18.0, q.center().y), "x", 13.0) {
                weg = Some(i);
            } else if t.klick {
                wahl_neu = if wahl == Some(i) { None } else { Some(i) };
            }
            y += 32.0;
        }
        if let Some(i) = wahl.filter(|i| *i < p.decken.len()) {
            let b = (re - l - 16.0) / 3.0;
            for (n, t) in ["Ab hier", "Bis hier", "Ganzer Clip"].into_iter().enumerate() {
                let q = Rect::from_min_size(pos2(l + n as f32 * (b + 8.0), y + 6.0), vec2(b, 30.0));
                if self.pille(ui, Id::unique(("decke-zeit", n)), q, None, t, false, 12.0) {
                    let d = &mut p.decken[i];
                    match n {
                        0 => d.von = zeit.min(d.bis.min(dauer) - 0.1).max(0.0),
                        1 => d.bis = zeit.max(d.von + 0.1),
                        _ => (d.von, d.bis) = (0.0, f64::MAX),
                    }
                }
            }
            y += 44.0;
        }
        if let Some(i) = weg {
            p.decken.remove(i);
            wahl_neu = None;
        }
        y += 8.0;
        self.z.linie(pos2(l, y), pos2(re, y), 1.0, fein(0.08));

        let q = Rect::from_min_max(pos2(l - 6.0, y + 2.0), pos2(re, y + 54.0));
        self.z.links(l, q.center().y - 9.0, "Ton", stil(14.0, 520.0, t1()));
        self.z.links(l, q.center().y + 10.0, if p.laut <= 0.0 { "Die neue Datei ist stumm" } else { "100 ist wie aufgenommen" }, stil(12.0, 440.0, t3()));
        p.laut = self.regler(ui, Id::unique("clip-laut"), q, 0.0, 200.0, p.laut * 100.0, 100.0).round() / 100.0;
        let q = q.translate(vec2(0.0, 54.0));
        self.z.links(l, q.center().y - 9.0, "Klein für Discord", stil(14.0, 520.0, t1()));
        self.z.links(l, q.center().y + 10.0, "Bleibt unter 10 MB, das geht ohne Nitro", stil(12.0, 440.0, t3()));
        p.klein ^= self.schalter(ui, Id::unique("clip-klein"), pos2(re - 22.0, q.center().y), p.klein);
        self.z.zurueck(m2);
        self.tot = alt_tot;

        if let Some(s) = &mut self.schnitt {
            (s.wahl, s.neue_stelle) = (wahl_neu, neue_neu);
            if p != plan {
                s.plan = Some(p.clone());
            }
        }
        if p != plan {
            self.merken(plan);
        }
        self.ausgeben(ui, r, &p, quelle);
        self.z.zurueck(m);
    }
    fn ausgeben(&mut self, ui: &egui::Ui, r: Rect, p: &Plan, quelle: (u32, u32)) {
        use std::sync::atomic::Ordering::Relaxed;
        let (l, b, u) = (r.left() + 16.0, r.width() - 32.0, r.bottom() - 16.0);
        let Some(s) = &mut self.schnitt else { return };
        if s.ausgabe.as_ref().is_some_and(|a| a.vorbei()) {
            if let Some(a) = s.ausgabe.take() {
                match a.ergebnis() {
                    Ok(c) => {
                        (s.fertig, s.offen) = (Some(c.pfad.clone()), false);
                        self.hinweis = None;
                        self.neuer_clip(&c.pfad);
                        self.klang(crate::klang::Ton::Klack);
                    }
                    Err(e) => self.hinweisen(&e),
                }
            }
        }
        let Some(s) = &self.schnitt else { return };
        let gross = Rect::from_min_size(pos2(l, u - 46.0), vec2(b, 46.0));
        if let Some(a) = &s.ausgabe {
            let k = a.f.steht.load(Relaxed) as f32 / 1000.0;
            let f = a.f.clone();
            let k = self.bew.feder(Id::unique("ausgabe"), k, 3.0, 1.0);
            self.z.links(l + 4.0, u - 74.0, "Wird gespeichert …", stil(14.0, 580.0, t1()));
            self.z.rechts(l + b - 4.0, u - 74.0, &format!("{:.0} %", k * 100.0), stil(14.0, 640.0, glut()));
            let q = Rect::from_min_size(pos2(l, u - 58.0), vec2(b, 8.0));
            self.z.rinne(q, k, 0.0);
            if self.pille(ui, Id::unique("abbrechen"), Rect::from_min_size(pos2(l, u - 38.0), vec2(b, 38.0)), None, "Abbrechen", false, 13.5) {
                f.abbruch.store(true, Relaxed);
            }
            self.bew.unruhig = true;
            return;
        }
        if let Some(f) = s.fertig.clone() {
            self.z.symbol("haken", pos2(l + 12.0, u - 118.0), 18.0, gut());
            self.z.links(l + 28.0, u - 118.0, "Gespeichert", stil(14.5, 620.0, t1()));
            self.z.text_in(pos2(l + 4.0, u - 96.0), Align2::LEFT_CENTER, &f.file_name().unwrap_or_default().to_string_lossy(), stil(12.5, 440.0, t3()), b - 8.0, 1);
            if self.pille(ui, Id::unique("fertig-kopieren"), Rect::from_min_size(pos2(l, u - 82.0), vec2(b, 40.0)), Some("kopieren"), "Kopieren, zum Einfügen in Discord", true, 13.5) && !self.stumm {
                match griff::kopieren(&f) {
                    Ok(()) => self.hinweisen("Kopiert. In Discord oder im Explorer mit Strg+V einfügen."),
                    Err(e) => self.hinweisen(&e),
                }
            }
            let h = (b - 10.0) * 0.5;
            if self.pille(ui, Id::unique("fertig-zeigen"), Rect::from_min_size(pos2(l, u - 34.0), vec2(h, 34.0)), Some("ordner"), "Im Ordner", false, 13.0) && !self.stumm {
                griff::zeigen(&f);
            }
            if self.pille(ui, Id::unique("fertig-zurueck"), Rect::from_min_size(pos2(l + h + 10.0, u - 34.0), vec2(h, 34.0)), None, "Zur Sammlung", false, 13.0) {
                self.schnitt_verlassen();
            }
            return;
        }
        let g = p.ziel(quelle);
        self.z.mittig(gross.center().x, u - 62.0, &format!("{} × {}, {}. Das Original bleibt.", g.0, g.1, sammlung::dauer(p.bis - p.von)), stil(12.5, 440.0, t3()));
        if self.pille(ui, Id::unique("ausgeben"), gross, Some("sichern"), "Als neuen Clip speichern", true, 15.0) && !self.stumm {
            let zusatz = match (p.form, p.klein) {
                (Form::Original, false) => "bearbeitet",
                (Form::Original, true) => "klein",
                (_, false) => "Hochformat",
                (_, true) => "Hochformat klein",
            };
            self.spieler_halten();
            let w = self.wecken.clone();
            if let Some(s) = &mut self.schnitt {
                let ziel = griff::daneben(&s.pfad, zusatz);
                s.ausgabe = Some(Ausgabe::starten(s.pfad.clone(), p.clone(), ziel, move || w()));
            }
            self.bew.setzen(Id::unique("ausgabe"), 0.0);
        }
    }
}
fn aus_ecken(a: [f32; 2], b: [f32; 2]) -> [f32; 4] {
    let k = |w: f32| w.clamp(0.0, 1.0);
    let (x0, x1, y0, y1) = (k(a[0].min(b[0])), k(a[0].max(b[0])), k(a[1].min(b[1])), k(a[1].max(b[1])));
    [x0, y0, x1 - x0, y1 - y0]
}
/// `k`: welche Kante, (0, 0) verschiebt das Ganze
fn gezogen(alt: [f32; 4], k: (i8, i8), dx: f32, dy: f32) -> [f32; 4] {
    // Kein `clamp`: Durch Rundung kann die Obergrenze ein Haar unter der Untergrenze liegen, dann stuerzt es ab
    if k == (0, 0) {
        return [(alt[0] + dx).min(1.0 - alt[2]).max(0.0), (alt[1] + dy).min(1.0 - alt[3]).max(0.0), alt[2], alt[3]];
    }
    const MIN: f32 = 0.01;
    let achse = |ab: f32, lang: f32, seite: i8, d: f32| match seite {
        -1 => { let n = (ab + d).min(ab + lang - MIN).max(0.0); (n, ab + lang - n) }
        1 => (ab, (lang + d).min(1.0 - ab).max(MIN)),
        _ => (ab, lang),
    };
    let ((x, b), (y, h)) = (achse(alt[0], alt[2], k.0, dx), achse(alt[1], alt[3], k.1, dy));
    [x, y, b, h]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stellen_bleiben_im_bild() {
        let nah = |a: [f32; 4], b: [f32; 4]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5), "{a:?} {b:?}");
        nah(aus_ecken([0.8, 0.2], [1.4, -0.3]), [0.8, 0.0, 0.2, 0.2]);
        nah(gezogen([0.1, 0.1, 0.2, 0.2], (0, 0), -0.5, 2.0), [0.0, 0.8, 0.2, 0.2]);
        nah(gezogen([0.1, 0.1, 0.2, 0.2], (-1, 1), 0.5, 0.1), [0.29, 0.1, 0.01, 0.3]);
        nah(gezogen([0.1, 0.1, 0.2, 0.2], (1, 0), 2.0, 2.0), [0.1, 0.1, 0.9, 0.2]);
        // Ganz am Rand und so klein wie moeglich
        nah(gezogen([0.99, 0.0, 0.01, 0.0099], (1, -1), 0.5, -0.5), [0.99, 0.0, 0.01, 0.0099]);
        nah(gezogen([0.0, 0.0, 1.0000001, 1.0], (0, 0), 0.5, 0.5), [0.0, 0.0, 1.0, 1.0]);
    }
    #[test]
    fn nichts_geht_ungefragt_verloren() {
        let o = std::env::temp_dir().join(format!("lunox-capture-schnitt-{}", std::process::id()));
        let mut a = App::neu(egui::Context::default(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), Arc::new(|| {}), true);
        a.bearbeiten(Path::new("a.mp4"));
        // Nichts geaendert: gleich weg. Gespeichert und dann zurueckgenommen: Das ist wieder offen
        assert!(a.schnitt_darf_weg());
        let s = a.schnitt.as_mut().unwrap();
        (s.plan, s.fertig) = (Some(Plan::neu(9.0)), Some("b.mp4".into()));
        s.davor.push(Plan::neu(5.0));
        s.rueckgaengig();
        assert!(s.plan == Some(Plan::neu(5.0)) && s.fertig.is_none() && s.ungespeichert());
        a.zeit = 10.0;
        assert!(!a.schnitt_darf_weg());
        a.zeit = 10.3;
        assert!(!a.schnitt_darf_weg());
        a.zeit = 11.5;
        assert!(a.schnitt_darf_weg());
        // Das Fenster fragt genauso
        assert!(!a.darf_zu(50.0) && a.darf_zu(52.0));
    }
    #[test]
    fn zeiten_laufen_nicht_ueber() {
        assert_eq!((genau(59.97), genau(7.04), genau(67.4)), ("1:00,0".into(), "0:07,0".into(), "1:07,4".into()));
    }
    #[test]
    fn schneiden_auch_bei_ganz_kurzen_clips() {
        assert_eq!((neuer_anfang(0.2, 0.3), neues_ende(0.1, 0.0, 0.3)), (0.0, 0.3));
        assert_eq!((neuer_anfang(4.8, 5.0), neues_ende(1.2, 1.0, 9.0)), (4.5, 1.5));
        assert_eq!((neuer_anfang(2.0, 5.0), neues_ende(4.0, 1.0, 9.0)), (2.0, 4.0));
    }
}
