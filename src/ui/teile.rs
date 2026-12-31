//! Bedienteile, wie in Lunox Deck: Tasten, Pillen, Auswahl, Blaettern.

use super::*;

/// Zwischenueberschrift: in „Polarlicht“ in der Zweitfarbe
pub(super) fn zwischen() -> Farbe {
    if crate::palette::polar() { kopf() } else { t2() }
}

/// So lange steht eine Rueckfrage da
pub(super) const RUECKFRAGE: f64 = 4.0;
/// Wo der Zeiger gerade zugreift. Fallen Druecken und Loslassen in dasselbe Bild, ist nichts mehr gehalten, es zaehlt trotzdem
pub(super) fn zugriff(ui: &egui::Ui, a: &egui::Response) -> Option<Pos2> {
    a.interact_pointer_pos().filter(|_| a.is_pointer_button_down_on() || a.clicked() && ui.input(|i| i.pointer.any_pressed()))
}
/// Die Rueckfrage liegt auf dem Knopf, der sie ausloest: Erst nach 0,6 s zaehlt sie, sonst bestaetigt ein Doppelklick gleich mit
pub(super) fn bestaetigt(zeit: f64, bis: f64) -> bool {
    zeit < bis && bis - zeit < RUECKFRAGE - 0.6
}

/// Stand eines Reglers in Prozent. Wer nur ganze Zahlen behaelt, verloere bei langsamem Ziehen jeden kleinen Schritt:
/// Solange der gemerkte Stand zur Zahl passt, geht es von dort weiter
fn genauer(rest: Option<(Id, f32)>, id: Id, wert: f32, von: f32, bis: f32) -> f32 {
    rest.filter(|r| r.0 == id && (von + r.1 / 100.0 * (bis - von) - wert).abs() < 0.51).map_or((wert - von) / (bis - von) * 100.0, |r| r.1)
}

/// Zustand eines Bedienteils: Zeiger darueber, gedrueckt, geklickt
#[derive(Clone, Copy, Default)]
pub struct Taste {
    pub an: f32,
    pub druck: f32,
    pub klick: bool,
}

impl App {
    pub(super) fn klang(&mut self, ton: crate::klang::Ton) {
        // Hoechstens alle 25 ms ein Ton, sonst rattert ein schneller Dreh
        if !self.stumm && self.eigene.klang >= 1.0 && self.zeit - self.letzter_ton > 0.025 {
            self.letzter_ton = self.zeit;
            crate::klang::spielen(ton, self.eigene.klang / 100.0);
        }
    }
    pub(super) fn taste(&mut self, ui: &egui::Ui, id: Id, r: Rect) -> Taste {
        self.taste_mit(ui, id, r, false)
    }
    /// Eine Flaeche, in der weitere Knoepfe liegen: Sie bleibt hell, solange der Zeiger irgendwo auf ihr ist.
    /// Mit `taste` ginge ihr Licht auf jedem Knopf aus und an jeder Luecke dazwischen wieder an, die Karte flackert.
    pub(super) fn halter(&mut self, ui: &egui::Ui, id: Id, r: Rect) -> Taste {
        self.taste_mit(ui, id, r, true)
    }
    fn taste_mit(&mut self, ui: &egui::Ui, id: Id, r: Rect, haelt: bool) -> Taste {
        // Was aus der Liste herausgeblaettert ist, laesst sich auch nicht anklicken
        let q = r.translate(self.z.versatz).intersect(self.z.clip);
        if self.tot {
            return Taste::default();
        }
        if !q.is_positive() {
            return Taste { an: self.bew.weich(id.with("an"), false, 0.16), ..Default::default() };
        }
        let a = ui.interact(q, id, Sense::click());
        let drauf = a.hovered();
        if drauf {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Mit gedrueckter Maus zaehlt, wo sie gedrueckt wurde
        let hell = drauf || haelt && ui.input(|i| i.pointer.press_origin()).map_or(a.contains_pointer(), |p| q.contains(p));
        if a.clicked() {
            self.klang(crate::klang::Ton::Klack);
        }
        // Tasten im Relief sinken schnell ein und kommen langsamer wieder hoch
        let unten = a.is_pointer_button_down_on();
        let dauer = if unten { 0.07 } else { 0.07 + 0.13 * self.z.kraft.relief };
        Taste { an: self.bew.weich(id.with("an"), hell, 0.16), druck: self.bew.weich(id.with("druck"), unten, dauer), klick: a.clicked() }
    }
    /// Pille mit Symbol und Text
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pille(&mut self, ui: &egui::Ui, id: Id, r: Rect, symbol: Option<&str>, text: &str, glut: bool, g: f32) -> bool {
        self.pille_in(ui, id, r, symbol, text, glut, None, g)
    }
    /// Pille, die warnt, solange `an`: Sie leuchtet in der Hauptfarbe, oder ist die nicht rot, bekommt sie rote Schrift und einen roten Rand
    #[allow(clippy::too_many_arguments)]
    pub(super) fn warnpille(&mut self, ui: &egui::Ui, id: Id, r: Rect, symbol: Option<&str>, text: &str, an: bool, g: f32) -> bool {
        let voll = an && crate::palette::haupt_warnt();
        let rot = (an && !voll).then(warnung);
        let klick = self.pille_in(ui, id, r, symbol, text, voll, rot, g);
        if let Some(f) = rot {
            self.z.rahmen(r, r.height() * 0.5, 1.5, mit(f, 0.8));
        }
        klick
    }
    #[allow(clippy::too_many_arguments)]
    fn pille_in(&mut self, ui: &egui::Ui, id: Id, r: Rect, symbol: Option<&str>, text: &str, glut: bool, eigene: Option<Farbe>, g: f32) -> bool {
        let t = self.taste(ui, id, r);
        // Glas wird beim Druecken kleiner, eine Taste im Relief sinkt nur ein
        let s = 1.0 - 0.025 * t.druck * (1.0 - self.z.kraft.relief);
        let q = Rect::from_center_size(r.center(), r.size() * s);
        self.z.pille(q, q.height() * 0.5, if glut { 1.0 } else { 0.0 }, t.an, t.druck);
        let farbe = eigene.unwrap_or(if glut { auf_glut() } else { misch(t2(), t1(), 0.55 + 0.45 * t.an) });
        let st = stil(g, if glut { 620.0 } else { 560.0 }, farbe);
        let sg = g * 1.22;
        let tb = self.z.messen(text, st).x;
        let luft = if text.is_empty() { sg } else if symbol.is_some() { sg + g * 0.62 } else { 0.0 };
        let x = q.center().x - (tb + luft) * 0.5;
        if let Some(n) = symbol {
            let f = if glut || eigene.is_some() || text.is_empty() || !crate::palette::polar() { farbe } else { kopf() };
            self.z.symbol(n, pos2(x + sg * 0.5, q.center().y), sg, f);
        }
        self.z.links(x + luft, q.center().y, text, st);
        t.klick
    }
    /// Mehrere Moeglichkeiten nebeneinander, `rechts` ist der rechte Rand. Gibt die neue Wahl und den linken Rand zurueck.
    pub(super) fn auswahl(&mut self, ui: &egui::Ui, id: &str, rechts: f32, y: f32, texte: &[&str], wahl: usize) -> (Option<usize>, f32) {
        let breiten: Vec<f32> = texte.iter().map(|r| self.z.messen(r, stil(13.5, 600.0, t1())).x + 30.0).collect();
        let nut = Rect::from_min_max(pos2(rechts - breiten.iter().sum::<f32>() - 8.0, y - 18.0), pos2(rechts, y + 18.0));
        self.z.mulde(nut, 18.0, 4.0, tief(0.70));
        let x = nut.left() + 4.0;
        let ab: f32 = breiten.iter().take(wahl).sum();
        let gx = self.bew.feder(Id::unique((id, "x")), ab, 3.0, 0.82) + x;
        let gb = self.bew.feder(Id::unique((id, "b")), breiten.get(wahl).copied().unwrap_or(40.0), 3.0, 0.9);
        let griff = Rect::from_min_size(pos2(gx, y - 14.0), vec2(gb, 28.0));
        // Ein eigener Wert liegt auf keiner der Moeglichkeiten
        if wahl < texte.len() {
            self.z.kappe(griff, 14.0, 0.0, 0.0);
        }
        let (mut neu, mut qx) = (None, x);
        for (i, r) in texte.iter().enumerate() {
            let q = Rect::from_min_size(pos2(qx, y - 18.0), vec2(breiten[i], 36.0));
            let t = self.taste(ui, Id::unique((id, i)), q);
            let f = self.auf_griff(q, griff, t.an);
            self.z.mittig(q.center().x, y, r, stil(13.5, 600.0, f));
            if t.klick && i != wahl {
                neu = Some(i);
            }
            qx += breiten[i];
        }
        (neu, nut.left())
    }
    /// Schriftfarbe ueber einem gleitenden Griff. Sie wechselt in dem Mass, in dem er unter ihr liegt:
    /// Auf einen Schlag stuende sie im Relief kurz dunkel auf dunkel.
    pub(super) fn auf_griff(&self, q: Rect, griff: Rect, an: f32) -> Farbe {
        let bedeckt = ((griff.right().min(q.right()) - griff.left().max(q.left())) / q.width().max(1.0)).clamp(0.0, 1.0);
        misch(misch(t3(), t1(), an), misch(t1(), auf_kappe(), if crate::palette::polar() { 1.0 } else { self.z.kraft.relief }), sanft(bedeckt))
    }
    /// Kasten in einer Tafel. Unter dem Zeiger heller, gewaehlt mit leuchtendem Rand
    pub(super) fn kasten(&mut self, r: Rect, an: f32, wahl: f32) {
        if wahl > 0.01 {
            self.z.leuchte(r.expand(1.5), 15.5, mit(glut2(), wahl), 1.0 + 0.4 * wahl, 12.0, 0.45 * wahl);
        }
        // Der Rand leuchtet nur aussen: Darunter liegt wieder der Stoff der Tafel
        let grund = if crate::palette::polar() { crate::palette::getoent(misch(rgba(0x0b2a33, 0.90), rgba(0xe9f3f6, 0.92), hell())) } else { misch(rgba(0x141216, 0.90), rgba(0xf3eeeb, 0.92), hell()) };
        if wahl > 0.01 {
            self.z.flaeche(r, 14.0, mit(grund, wahl), mit(grund, wahl));
        }
        self.z.flaeche(r, 14.0, tief(0.26), tief(0.36));
        self.z.flaeche(r, 14.0, fein(0.055 * an), fein(0.02 * an));
        self.z.rahmen(r, 14.0, 1.0, fein(0.06 + 0.10 * an * (1.0 - wahl)));
    }
    /// Blaettert in `r`, wenn der Inhalt hoeher ist. Mausrad, Balken ziehen, Bild auf/ab. Gibt den Versatz nach oben zurueck.
    pub(super) fn blaettern(&mut self, ui: &egui::Ui, id: Id, r: Rect, hoch: f32) -> f32 {
        let max = if hoch > r.height() + 1.0 { hoch - r.height() } else { 0.0 };
        let mut ziel = self.roll.get(&id).copied().unwrap_or(0.0).min(max);
        let q = r.translate(self.z.versatz);
        let mut nah = false;
        if max > 0.0 && !self.tot {
            nah = ui.input(|i| i.pointer.latest_pos()).is_some_and(|p| q.contains(p));
            if nah {
                ziel += ui.input(|i| {
                    let seite = r.height() * 0.85;
                    let tasten = [(egui::Key::PageDown, seite), (egui::Key::PageUp, -seite), (egui::Key::End, max), (egui::Key::Home, -max)];
                    let rad: f32 = i.events.iter().map(|e| if let egui::Event::MouseWheel { unit, delta, .. } = e { -delta.y * if *unit == egui::MouseWheelUnit::Point { 1.0 } else { 84.0 } } else { 0.0 }).sum();
                    rad + tasten.iter().filter(|(k, _)| i.key_pressed(*k)).map(|x| x.1).sum::<f32>()
                });
            }
            let griff = Rect::from_min_max(pos2(q.right() - 4.0, q.top()), pos2(q.right() + 14.0, q.bottom()));
            let a = ui.interact(griff, id.with("griff"), Sense::drag());
            nah |= a.hovered() || a.dragged();
            if a.dragged() {
                ziel += a.drag_delta().y * hoch / r.height();
            }
            ziel = ziel.clamp(0.0, max);
        }
        self.roll.insert(id, ziel);
        let x = self.bew.feder(id.with("lage"), ziel, 5.0, 1.0).clamp(0.0, max);
        if max > 0.0 {
            let an = self.bew.weich(id.with("nah"), nah, 0.2);
            let h = (r.height() * r.height() / hoch).max(30.0);
            let y = r.top() + (r.height() - h) * x / max;
            let b = 3.0 + 2.0 * an;
            self.z.flaeche(Rect::from_min_size(pos2(r.right() + 6.0 - b * 0.5, y), vec2(b, h)), b * 0.5, fein(0.16 + 0.22 * an), fein(0.16 + 0.22 * an));
        }
        x
    }
    /// Kurzer Satz oben in der Kopfzeile
    pub(super) fn hinweisen(&mut self, text: &str) {
        self.hinweis = Some((text.into(), self.zeit + if text.len() > 60 { 20.0 } else { 10.0 }));
    }
}

impl App {
    /// Titel einer Seite. `rechts`: so viel Platz bleibt fuer einen Knopf
    pub(super) fn seitenkopf(&mut self, r: Rect, t0: f64, titel: &str, satz: &str, rechts: f32) {
        let k = sanft(anteil(t0, 0.25, 0.3)) * sanft(anteil((self.zeit - self.filter_seit) * self.bew.tempo as f64, 0.0, 0.2));
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        let y = r.top() + 32.0;
        let x = self.z.links(r.left() + 20.0, y, titel, stil(21.0, 660.0, kopf())).right() + 18.0;
        self.z.text_in(pos2(x, y + 1.0), Align2::LEFT_CENTER, satz, stil(13.0, 440.0, t3()), r.right() - rechts - 20.0 - x, 1);
        self.z.linie(pos2(r.left() + 14.0, r.top() + 62.0), pos2(r.right() - 14.0, r.top() + 62.0), 1.0, fein(0.08));
        self.z.zurueck(m);
    }
    /// Kippschalter
    pub(super) fn schalter(&mut self, ui: &egui::Ui, id: Id, m: Pos2, an: bool) -> bool {
        let r = Rect::from_center_size(m, vec2(40.0, 22.0));
        let t = self.taste(ui, id, r.expand(5.0));
        let k = self.bew.feder(id.with("lage"), if an { 1.0 } else { 0.0 }, 3.4, 0.78);
        self.z.mulde(r, 11.0, 3.0, misch(tief(0.85), mit(glut2(), 0.9), k.clamp(0.0, 1.0)));
        if k > 0.02 {
            self.z.licht(m, vec2(38.0, 26.0), mit(glut2(), 0.20 * k.min(1.0)));
        }
        self.z.kappe(Rect::from_center_size(pos2(r.left() + 11.0 + 18.0 * k, m.y), Vec2::splat(18.0 - 2.0 * t.druck * (1.0 - self.z.kraft.relief))), 9.0, t.an.max(k * 0.6), t.druck);
        t.klick
    }
    /// Drehknopf am rechten Rand einer Zeile, mit Zahl davor. Ziehen, mit Umschalt fein, Doppelklick setzt zurueck.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn regler(&mut self, ui: &egui::Ui, id: Id, q: Rect, von: f32, bis: f32, wert: f32, vor: f32) -> f32 {
        let m = pos2(q.right() - 26.0, q.center().y);
        self.z.rechts(m.x - 34.0, m.y, &format!("{:.0}", wert), stil(14.0, 600.0, t1()));
        let prozent = |w: f32| (w - von) / (bis - von) * 100.0;
        let alt = genauer(self.drehrest, id, wert, von, bis);
        let neu = self.dreh(ui, id, m, 42.0, alt, prozent(vor));
        if neu == alt {
            return wert;
        }
        self.drehrest = Some((id, neu));
        von + neu / 100.0 * (bis - von)
    }
    /// Drehknopf von 0 bis 100
    pub(super) fn dreh(&mut self, ui: &egui::Ui, k: Id, m: Pos2, dm: f32, alt: f32, vor: f32) -> f32 {
        let (mut wert, mut nah) = (alt, false);
        let flaeche = Rect::from_center_size(m, Vec2::splat(dm * 1.12)).translate(self.z.versatz).intersect(self.z.clip);
        if !self.tot && flaeche.is_positive() {
            let a = ui.interact(flaeche, k, Sense::click_and_drag());
            // `dragged` gilt erst nach 12 Punkten. Ein Klick allein macht hier nichts, also zaehlt jede Bewegung
            let haelt = a.is_pointer_button_down_on();
            nah = a.hovered() || haelt;
            if nah {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if a.double_clicked() {
                wert = vor;
            } else if haelt && !ui.input(|i| i.pointer.any_pressed()) {
                let d = ui.input(|i| i.pointer.delta());
                let fein = if ui.input(|i| i.modifiers.shift) { 0.12 } else { 0.5 };
                wert = (wert + (d.x - d.y) * fein).clamp(0.0, 100.0);
            }
            // Eine Raste je Leuchtpunkt am Rand
            if (wert * 0.24).floor() != (alt * 0.24).floor() {
                self.klang(crate::klang::Ton::Raste);
            }
        }
        let an = self.bew.weich(k.with("nah"), nah, 0.14);
        let zeigt = self.bew.feder_von(k.with("lage"), 0.0, wert, 3.2, 0.80);
        self.z.stellknopf(m, dm, zeigt, an, if wert < 0.5 { 0.8 } else { 0.0 });
        wert
    }
    /// Eins nach dem anderen, wenn eine Seite aufgeht
    pub(super) fn auftritt(&mut self, t0: f64, nr: usize) -> f32 {
        let start = anteil(t0, 0.28 + 0.045 * nr as f64, 0.40);
        let wechsel = anteil((self.zeit - self.filter_seit) * self.bew.tempo as f64, 0.03 * nr as f64, 0.28);
        if wechsel < 1.0 {
            self.bew.unruhig = true;
        }
        sanft(start) * sanft(wechsel)
    }
    /// Runder Knopf nur mit Symbol
    pub(super) fn rund(&mut self, ui: &egui::Ui, id: Id, m: Pos2, d: f32, symbol: &str, glut_an: bool) -> bool {
        let t = self.taste(ui, id, Rect::from_center_size(m, Vec2::splat(d)));
        let q = Rect::from_center_size(m, Vec2::splat(d * (1.0 - 0.04 * t.druck * (1.0 - self.z.kraft.relief))));
        self.z.pille(q, q.height() * 0.5, if glut_an { 1.0 } else { 0.0 }, t.an, t.druck);
        self.z.symbol(symbol, m, d * 0.46, if glut_an { auf_glut() } else { misch(t2(), t1(), 0.5 + 0.5 * t.an) });
        t.klick
    }
    /// Symbol ohne Knopf darunter, hell unter dem Zeiger
    pub(super) fn zeichen(&mut self, ui: &egui::Ui, id: Id, m: Pos2, symbol: &str, g: f32) -> bool {
        let t = self.taste(ui, id, Rect::from_center_size(m, Vec2::splat(g + 14.0)));
        self.z.flaeche(Rect::from_center_size(m, Vec2::splat(g + 12.0)), 9.0, fein(0.10 * t.an), fein(0.06 * t.an));
        self.z.symbol(symbol, m, g, misch(t3(), t1(), t.an));
        t.klick
    }
    /// Zeile einer Einstellung mit Linie darueber
    pub(super) fn posten(&mut self, q: Rect, name: &str, satz: &str) {
        self.z.linie(pos2(q.left(), q.top()), pos2(q.right(), q.top()), 1.0, fein(0.07));
        let dy = if satz.is_empty() { 0.0 } else { 9.0 };
        self.z.text_in(pos2(q.left() + 8.0, q.center().y - dy), Align2::LEFT_CENTER, name, stil(14.0, 520.0, t1()), q.width() * 0.62, 1);
        if !satz.is_empty() {
            self.z.text_in(pos2(q.left() + 8.0, q.center().y + 10.0), Align2::LEFT_CENTER, satz, stil(12.5, 440.0, t3()), q.width() * 0.60, 1);
        }
    }
    /// „Strg+F9“ als gezeichnete Tasten ab `x`. Gibt den rechten Rand zurueck
    pub(super) fn tastenbild(&mut self, x: f32, y: f32, kuerzel: &str) -> f32 {
        let mut x = x;
        for t in kuerzel.split('+').filter(|t| !t.is_empty()) {
            let s = stil(13.5, 620.0, misch(t1(), auf_kappe(), if crate::palette::polar() { 1.0 } else { self.z.kraft.relief }));
            let b = (self.z.messen(t, s).x + 22.0).max(34.0);
            let q = Rect::from_min_size(pos2(x, y - 16.0), vec2(b, 32.0));
            self.z.kappe(q, 9.0, 0.0, 0.0);
            self.z.mittig(q.center().x, y, t, s);
            x = q.right() + 6.0;
        }
        x - 6.0
    }
    pub(super) fn tastenbreite(&self, kuerzel: &str) -> f32 {
        kuerzel.split('+').filter(|t| !t.is_empty()).map(|t| (self.z.messen(t, stil(13.5, 620.0, t1())).x + 22.0).max(34.0) + 6.0).sum::<f32>() - 6.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn klick_mit_rutschender_maus() {
        let o = std::env::temp_dir().join(format!("lunox-capture-rutscht-{}", std::process::id()));
        let ctx = egui::Context::default();
        let mut a = App::neu(ctx.clone(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), std::sync::Arc::new(|| {}), true);
        let (mut zeit, mut wert) = (0.0, 50.0);
        // Druecken, in kleinen Schritten ziehen, loslassen. Klicks auf die Taste und Stand des Reglers danach
        let mut zug = |von: Pos2, um: Vec2| {
            let knopf = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            let mut folge = vec![vec![], vec![egui::Event::PointerMoved(von)], vec![knopf(von, true)]];
            folge.extend((1..=10).map(|i| vec![egui::Event::PointerMoved(von + um * (i as f32 / 10.0))]));
            folge.extend([vec![knopf(von + um, false)], vec![]]);
            let mut klicks = 0;
            for events in folge {
                zeit += 0.05;
                let roh = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), time: Some(zeit), focused: true, events, ..Default::default() };
                let _ = ctx.run_ui(roh, |ui| {
                    a.z.leeren(1.0);
                    klicks += a.taste(ui, Id::unique("probe-taste"), Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 40.0))).klick as u32;
                    wert = a.dreh(ui, Id::unique("probe-regler"), pos2(250.0, 100.0), 42.0, wert, 30.0);
                });
            }
            zeit += 1.0;
            (klicks, wert.round())
        };
        assert_eq!(zug(pos2(50.0, 30.0), Vec2::ZERO), (1, 50.0));
        assert_eq!(zug(pos2(50.0, 30.0), vec2(8.0, 0.0)), (1, 50.0));
        // Weit weggezogen heisst: doch nicht
        assert_eq!(zug(pos2(50.0, 30.0), vec2(0.0, 90.0)), (0, 50.0));
        // Der Regler folgt vom ersten Punkt an
        assert_eq!(zug(pos2(250.0, 100.0), vec2(0.0, -4.0)), (0, 52.0));
        assert_eq!(zug(pos2(250.0, 100.0), vec2(0.0, 40.0)), (0, 32.0));
    }
    #[test]
    fn langsam_ziehen_geht_auch_abwaerts() {
        let (id, mut rest, mut wert) = (Id::unique("probe"), None, 50.0f32);
        for _ in 0..20 {
            let p = genauer(rest, id, wert, 0.0, 100.0) - 0.12;
            (rest, wert) = (Some((id, p)), p.round());
        }
        assert_eq!(wert, 48.0);
        // Von woanders umgestellt: Der Rest gilt nicht mehr
        assert_eq!(genauer(rest, id, 80.0, 0.0, 100.0), 80.0);
    }
    #[test]
    fn ein_doppelklick_bestaetigt_nichts() {
        let bis = 10.0 + RUECKFRAGE;
        assert!(!bestaetigt(10.0, bis) && !bestaetigt(10.5, bis));
        assert!(bestaetigt(10.7, bis) && bestaetigt(13.9, bis));
        assert!(!bestaetigt(14.0, bis) && !bestaetigt(10.0, -9.0));
    }
}
