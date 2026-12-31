//! Die Sammlung: Clips und Screenshots nach Tagen, rechts das Gewaehlte mit allem, was man damit tun kann.

use super::*;
use crate::film::spieler::{Lage, Spieler};
use crate::film::vorschau::{Fund, Vorschauen};
use std::collections::HashMap;

/// Ein kleines Bild, solange die Datei dieselbe ist
struct Klein {
    marke: (SystemTime, u64),
    /// None: noch unterwegs, oder es gibt keins
    bild: Option<egui::TextureHandle>,
    fertig: bool,
    groesse: (u32, u32),
    dauer: f64,
    gesehen: f64,
}
pub(super) struct Regal {
    vorschauen: Vorschauen,
    klein: HashMap<PathBuf, Klein>,
    /// Bilder fuer die Zeitleiste des Clips, der gerade bearbeitet wird
    pub streifen: Option<(PathBuf, Option<(egui::TextureHandle, f32)>)>,
    /// Gewaehlt, je einmal fuer Clips und Screenshots
    wahl: [Option<PathBuf>; 2],
    wahl_seit: f64,
    /// Letzter Klick auf eine Karte, fuer den Doppelklick
    klick: Option<(PathBuf, f64)>,
    pub spieler: Option<Spieler>,
    pub lage: Lage,
    pub film: Option<(u64, egui::TextureHandle)>,
    /// Ein Screenshot in voller Groesse in der Mitte
    pub gross: bool,
    voll: Option<(PathBuf, egui::TextureHandle)>,
    voll_kommt: Option<(PathBuf, Receiver<Option<egui::ColorImage>>)>,
    /// Neuer Name, solange man ihn schreibt
    name: Option<(PathBuf, String)>,
    /// Einmal auf Loeschen geklickt: Bis dahin gilt der zweite Klick
    weg: Option<(PathBuf, f64)>,
    /// Wird gerade geloescht. Das laeuft nebenher, weil Windows dabei etwas fragen kann
    geht: Option<(PathBuf, Receiver<Result<bool, String>>)>,
    vorher_laut: f32,
    /// So stand es beim letzten Mal, was neu ist, wird gleich gewaehlt
    oben: [Option<PathBuf>; 2],
}
impl Regal {
    pub fn neu(wecken: Wecker) -> Self {
        Self {
            vorschauen: Vorschauen::neu(move || wecken()),
            klein: HashMap::new(),
            streifen: None,
            wahl: [None, None],
            wahl_seit: -9.0,
            klick: None,
            spieler: None,
            lage: Lage::default(),
            film: None,
            gross: false,
            voll: None,
            voll_kommt: None,
            name: None,
            weg: None,
            geht: None,
            vorher_laut: 80.0,
            oben: [None, None],
        }
    }
}
fn textur(ctx: &egui::Context, name: &str, b: ((u32, u32), Vec<u8>)) -> egui::TextureHandle {
    ctx.load_texture(name, egui::ColorImage::from_rgba_premultiplied([b.0 .0 as usize, b.0 .1 as usize], &b.1), egui::TextureOptions::LINEAR)
}

impl App {
    fn nr(&self) -> usize {
        (self.blatt == Blatt::Screenshots) as usize
    }
    fn liste(&self, nr: usize) -> Arc<Vec<Datei>> {
        if nr == 0 { self.clips.clone() } else { self.screenshots.clone() }
    }
    pub(super) fn gewaehlt(&self) -> Option<Datei> {
        let w = self.regal.wahl[self.nr()].as_ref()?;
        self.liste(self.nr()).iter().find(|d| d.pfad == *w).cloned()
    }
    /// Die Listen haben sich geaendert: Verschwundenes loslassen, Neues waehlen
    pub(super) fn regal_pflegen(&mut self) {
        for nr in 0..2 {
            let l = self.liste(nr);
            let erster = l.first().map(|d| d.pfad.clone());
            let da = self.regal.wahl[nr].as_ref().is_some_and(|w| l.iter().any(|d| d.pfad == *w));
            // Ein neuer Clip kommt gleich nach vorn, ausser man hat sich schon einen anderen ausgesucht oder tippt gerade einen Namen
            let folgt = self.regal.wahl[nr] == self.regal.oben[nr] && self.regal.name.is_none();
            if !da || folgt && erster != self.regal.oben[nr] {
                self.regal.wahl[nr] = erster.clone();
                self.regal.wahl_seit = self.zeit;
            }
            self.regal.oben[nr] = erster;
        }
        let (a, b) = (self.clips.clone(), self.screenshots.clone());
        self.regal.klein.retain(|p, k| a.iter().chain(b.iter()).any(|d| d.pfad == *p && (d.zeit, d.bytes) == k.marke));
    }
    fn waehlen(&mut self, p: &Path) {
        let nr = self.nr();
        if self.regal.wahl[nr].as_deref() != Some(p) {
            self.name_fertig();
            self.regal.wahl[nr] = Some(p.into());
            self.regal.wahl_seit = self.zeit;
            self.regal.weg = None;
        }
    }
    /// Fertige kleine Bilder uebernehmen
    pub(super) fn kleine_holen(&mut self) {
        loop {
            let warten = self.stumm && (self.regal.klein.values().any(|k| !k.fertig) || self.regal.streifen.as_ref().is_some_and(|s| s.1.is_none()));
            let f = if warten { self.regal.vorschauen.her.recv_timeout(std::time::Duration::from_secs(5)).ok() } else { self.regal.vorschauen.her.try_recv().ok() };
            match f {
                Some(Fund::Klein(k)) => {
                    let ctx = self.z.ctx.clone();
                    if let Some(x) = self.regal.klein.get_mut(&k.pfad) {
                        x.bild = k.bild.map(|b| textur(&ctx, "klein", b));
                        (x.fertig, x.groesse, x.dauer) = (true, k.groesse, k.dauer);
                    }
                }
                Some(Fund::Streifen(p, b)) => {
                    let ctx = self.z.ctx.clone();
                    if let Some(s) = self.regal.streifen.as_mut().filter(|s| s.0 == p) {
                        s.1 = b.map(|b| { let form = b.0 .0 as f32 / b.0 .1 as f32; (textur(&ctx, "streifen", b), form) });
                        if s.1.is_none() && self.stumm {
                            break;
                        }
                    }
                }
                None => break,
            }
            self.bew.unruhig = true;
        }
        // Lange nicht gesehene Bilder geben ihren Platz auf der Grafikkarte frei
        if self.regal.klein.len() > 160 {
            let t = self.zeit;
            self.regal.klein.retain(|_, k| !k.fertig || t - k.gesehen < 20.0);
        }
    }
    pub(super) fn streifen_holen(&mut self, p: &Path, form: f32) {
        if self.regal.streifen.as_ref().is_none_or(|s| s.0 != p) {
            self.regal.streifen = Some((p.into(), None));
            self.regal.vorschauen.streifen(p, form);
        }
    }
    /// Kleines Bild, Bildgroesse und Laenge
    fn klein(&mut self, d: &Datei) -> (Option<(egui::TextureId, f32)>, (u32, u32), f64) {
        let (zeit, marke) = (self.zeit, (d.zeit, d.bytes));
        let k = self.regal.klein.entry(d.pfad.clone()).or_insert_with(|| {
            self.regal.vorschauen.holen(&d.pfad);
            Klein { marke, bild: None, fertig: false, groesse: (0, 0), dauer: 0.0, gesehen: zeit }
        });
        k.gesehen = zeit;
        (k.bild.as_ref().map(|b| (b.id(), b.size()[0] as f32 / b.size()[1].max(1) as f32)), k.groesse, k.dauer)
    }

    // ---------- Abspielen ----------
    /// Haelt den Spieler bei dem Clip, den man gerade ansieht
    pub(super) fn spieler_pflegen(&mut self) {
        let soll = match &self.schnitt {
            Some(s) => Some(s.pfad.clone()),
            None if self.blatt == Blatt::Clips => self.gewaehlt().map(|d| d.pfad),
            None => None,
        };
        // Was gerade geloescht wird, darf hier nicht wieder aufgehen
        let soll = soll.filter(|p| self.regal.geht.as_ref().is_none_or(|g| g.0 != *p));
        if self.regal.spieler.as_ref().map(|s| &s.pfad) != soll.as_ref() {
            self.spieler_weg();
            // Beim Durchblaettern nicht jeden Clip gleich laden
            if let Some(p) = soll.filter(|_| self.schnitt.is_some() || self.stumm || self.zeit - self.regal.wahl_seit > 0.18) {
                let w = self.wecken.clone();
                let plan = self.schnitt.as_ref().and_then(|s| s.plan.clone());
                self.regal.spieler = Some(Spieler::neu(&p, self.vorschau_px(), plan, self.eigene.laut / 100.0, false, move || w()));
            } else {
                self.bew.unruhig = true;
            }
        }
        let Some(s) = &self.regal.spieler else { return };
        let mut l = s.lage();
        if self.stumm {
            for _ in 0..500 {
                if l.bild.nr > 0 || l.fehler.is_some() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
                l = s.lage();
            }
        }
        if l.bild.nr > 0 && self.regal.film.as_ref().is_none_or(|f| f.0 != l.bild.nr) {
            match &mut self.regal.film {
                Some((n, t)) => {
                    t.set(l.bild.px.clone(), egui::TextureOptions::LINEAR);
                    *n = l.bild.nr;
                }
                None => self.regal.film = Some((l.bild.nr, self.z.ctx.load_texture("film", l.bild.px.clone(), egui::TextureOptions::LINEAR))),
            }
        }
        self.regal.lage = l;
    }
    /// Wie viele Bildpunkte die Vorschau hoechstens braucht
    pub(super) fn vorschau_px(&self) -> (u32, u32) {
        let g = self.z.ctx.viewport_rect().size() - if self.schnitt.is_some() { vec2(LEISTE_B + SCHNITT_B + 60.0, 320.0) } else { self.z.ctx.viewport_rect().size() - vec2(EINZELN_B - 32.0, 340.0) };
        ((g.x.max(120.0) * self.z.ppp) as u32, (g.y.max(120.0) * self.z.ppp) as u32)
    }
    pub(super) fn spieler_weg(&mut self) {
        (self.regal.spieler, self.regal.film, self.regal.lage) = (None, None, Lage::default());
    }
    /// Datei freigeben und darauf warten
    fn spieler_los(&mut self, p: &Path) {
        if self.regal.spieler.as_ref().is_some_and(|s| s.pfad == p) {
            if let Some(s) = self.regal.spieler.take() {
                s.beenden();
            }
            self.spieler_weg();
        }
    }
    pub(super) fn spieler_halten(&mut self) {
        if let Some(s) = self.regal.spieler.as_ref().filter(|_| self.regal.lage.laeuft) {
            s.spielen(false);
        }
    }
    pub(super) fn spielen_umschalten(&mut self) {
        if let Some(s) = &self.regal.spieler {
            s.spielen(!self.regal.lage.laeuft);
        }
    }
    /// Lautsprecher und Regler dahinter. Gilt nur fuers Ansehen
    pub(super) fn lautstaerke(&mut self, ui: &egui::Ui, x: f32, y: f32, b: f32) {
        let alt = self.eigene.laut;
        if self.zeichen(ui, Id::unique("stumm"), pos2(x + 10.0, y), if alt < 1.0 { "stumm" } else { "ton" }, 17.0) {
            if alt >= 1.0 {
                self.regal.vorher_laut = alt;
                self.eigene.laut = 0.0;
            } else {
                self.eigene.laut = self.regal.vorher_laut.max(20.0);
            }
        }
        let q = Rect::from_min_max(pos2(x + 28.0, y - 3.0), pos2(x + b, y + 3.0));
        if let Some(k) = self.ziehleiste(ui, Id::unique("laut"), q, self.eigene.laut / 100.0) {
            self.eigene.laut = (k * 100.0).round();
        }
        if self.eigene.laut != alt {
            if let Some(s) = &self.regal.spieler {
                s.laut(self.eigene.laut / 100.0);
            }
        }
    }
    /// Schmale Leiste zum Ziehen. Some: dorthin wurde gezogen
    pub(super) fn ziehleiste(&mut self, ui: &egui::Ui, id: Id, q: Rect, wert: f32) -> Option<f32> {
        let (mut neu, mut nah) = (None, false);
        let f = q.expand2(vec2(6.0, 9.0)).translate(self.z.versatz).intersect(self.z.clip);
        if !self.sperre() && f.is_positive() {
            let a = ui.interact(f, id, Sense::click_and_drag());
            nah = a.hovered() || a.dragged();
            if nah {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if let Some(p) = teile::zugriff(ui, &a) {
                neu = Some(((p.x - self.z.versatz.x - q.left()) / q.width().max(1.0)).clamp(0.0, 1.0)).filter(|k| (k - wert).abs() > 1e-4);
            }
        }
        let an = self.bew.weich(id.with("nah"), nah, 0.14);
        let w = neu.unwrap_or(wert).clamp(0.0, 1.0);
        // Derselbe Balken wie in Lunox Deck
        self.z.rinne(q.expand2(vec2(0.0, 1.0)), w, 0.0);
        self.z.kappe(Rect::from_center_size(pos2(q.left() + q.width() * w, q.center().y), Vec2::splat(11.0 + 3.0 * an)), 7.0, an, 0.0);
        neu
    }

    // ---------- Mitte ----------
    pub(super) fn regal(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let nr = self.nr();
        if nr == 1 && self.regal.gross {
            return self.grossansicht(ui, r);
        }
        let liste = self.liste(nr);
        let satz = match (nr, liste.len()) {
            (_, 0) => String::new(),
            (0, _) => "Doppelklick zum Bearbeiten".into(),
            _ => "Doppelklick zeigt ihn groß".into(),
        };
        self.seitenkopf(r, t0, ["Clips", "Screenshots"][nr], &satz, 0.0);
        let feld = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 63.0), pos2(r.right() - 16.0, r.bottom() - 1.0));
        if liste.is_empty() {
            if self.gesehen {
                self.noch_leer(ui, feld, t0, nr);
            }
            return;
        }
        const L: f32 = 14.0;
        let spalten = ((feld.width() + L) / (232.0 + L)).floor().max(1.0) as usize;
        let b = (feld.width() - L * (spalten - 1) as f32) / spalten as f32;
        let h = b * 9.0 / 16.0 + 50.0;
        // Erst rechnen, wo alles liegt, dann nur malen, was man sieht
        let (mut y, mut tag, mut spalte) = (0.0, String::new(), 0);
        let mut orte: Vec<(Rect, Result<usize, String>)> = Vec::with_capacity(liste.len() + 8);
        for (i, d) in liste.iter().enumerate() {
            let t = sammlung::tagname(d.zeit);
            if t != tag {
                if spalte > 0 {
                    y += h + 10.0;
                }
                orte.push((Rect::from_min_size(pos2(0.0, y), vec2(feld.width(), 40.0)), Err(t.clone())));
                (tag, spalte) = (t, 0);
                y += 42.0;
            } else if spalte == spalten {
                spalte = 0;
                y += h + 10.0;
            }
            orte.push((Rect::from_min_size(pos2(spalte as f32 * (b + L), y), vec2(b, h)), Ok(i)));
            spalte += 1;
        }
        let hoch = y + h + 16.0;
        self.pfeile(ui, &orte, feld, nr);
        let ab = self.blaettern(ui, Id::unique(("regal", nr)), feld, hoch);
        let schnitt = self.z.geschnitten(feld.expand2(vec2(10.0, 0.0)));
        let mut auftritt = 0;
        for (q, was) in orte {
            let q = q.translate(vec2(feld.left(), feld.top() - ab));
            if q.bottom() < feld.top() - 40.0 || q.top() > feld.bottom() + 40.0 {
                continue;
            }
            let k = self.auftritt(t0, auftritt.min(14));
            auftritt += 1;
            let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
            match was {
                Err(t) => _ = self.z.links(q.left() + 4.0, q.top() + 25.0, &t, stil(14.0, 600.0, teile::zwischen())),
                Ok(i) => self.karte(ui, &liste[i], q, nr),
            }
            self.z.zurueck(m);
        }
        self.z.zurueck(schnitt);
    }
    /// Mit den Pfeiltasten durch die Sammlung
    fn pfeile(&mut self, ui: &egui::Ui, orte: &[(Rect, Result<usize, String>)], feld: Rect, nr: usize) {
        if self.schrieb || self.sperre() {
            return;
        }
        use egui::Key as K;
        let t = |k| ui.input(|i| i.key_pressed(k));
        let (dx, dy) = (t(K::ArrowRight) as i32 - t(K::ArrowLeft) as i32, t(K::ArrowDown) as i32 - t(K::ArrowUp) as i32);
        if t(K::Space) && nr == 0 {
            self.spielen_umschalten();
        }
        if t(K::Enter) {
            self.gewaehltes_oeffnen();
        }
        if (dx, dy) == (0, 0) {
            return;
        }
        let liste = self.liste(nr);
        let karten: Vec<(Rect, usize)> = orte.iter().filter_map(|(q, w)| w.as_ref().ok().map(|i| (*q, *i))).collect();
        let jetzt = self.regal.wahl[nr].as_ref().and_then(|w| karten.iter().position(|(_, i)| liste[*i].pfad == *w)).unwrap_or(0);
        let hier = karten[jetzt].0;
        let ziel = if dx != 0 {
            (jetzt as i32 + dx).clamp(0, karten.len() as i32 - 1) as usize
        } else {
            // Die naechste Reihe in dieser Richtung, dort die Karte, die am besten darunter passt
            let in_richtung = |q: &Rect| (q.top() - hier.top()) * dy as f32 > 1.0;
            let reihe = karten.iter().filter(|(q, _)| in_richtung(q)).map(|(q, _)| (q.top() - hier.top()).abs()).min_by(f32::total_cmp);
            karten.iter().enumerate().filter(|(_, (q, _))| in_richtung(q) && Some((q.top() - hier.top()).abs()) == reihe).min_by(|a, b| (a.1 .0.left() - hier.left()).abs().total_cmp(&(b.1 .0.left() - hier.left()).abs())).map_or(jetzt, |(i, _)| i)
        };
        let (q, i) = karten[ziel];
        let p = liste[i].pfad.clone();
        self.waehlen(&p);
        // Mitblaettern, damit man sie sieht
        let id = Id::unique(("regal", nr));
        let ab = self.roll.get(&id).copied().unwrap_or(0.0);
        self.roll.insert(id, ab.clamp((q.bottom() + 16.0 - feld.height()).min(q.top() - 44.0).max(0.0), (q.top() - 44.0).max(0.0)));
    }
    fn gewaehltes_oeffnen(&mut self) {
        let Some(d) = self.fertig_benannt() else { return };
        if self.blatt == Blatt::Clips {
            self.bearbeiten(&d.pfad);
        } else {
            self.regal.gross = true;
        }
    }
    fn karte(&mut self, ui: &egui::Ui, d: &Datei, q: Rect, nr: usize) {
        let id = Id::unique(("karte", &d.pfad));
        let t = self.taste(ui, id, q);
        let wahl = self.bew.weich(id.with("wahl"), self.regal.wahl[nr].as_ref() == Some(&d.pfad), 0.2);
        let b = q.with_max_y(q.bottom() - 50.0);
        self.z.leuchte(b.expand(2.0), 13.5, misch(fein(0.10 + 0.26 * t.an), glut2(), wahl), 1.0 + 0.5 * wahl, 14.0, 0.55 * wahl);
        self.z.kaestchen(b, 12.0, rgba(0x0c0a0b, 1.0));
        let (bild, _, dauer) = self.klein(d);
        let da = self.bew.weich(id.with("bild"), bild.is_some(), 0.25);
        if let Some((tex, form)) = bild {
            self.z.bild_fuellend(tex, form, b, 12.0, da, 1.0 + 0.04 * t.an);
        }
        if nr == 0 && dauer > 0.0 {
            let s = stil(12.5, 620.0, rgb(0xffffff));
            let text = sammlung::dauer(dauer);
            let g = self.z.messen(&text, s).x + 14.0;
            let l = Rect::from_min_max(b.max - vec2(g + 8.0, 30.0), b.max - vec2(8.0, 8.0));
            self.z.kaestchen(l, 7.0, rgba(0x0c0a0b, 0.78));
            self.z.mittig(l.center().x, l.center().y, &text, s);
        }
        self.z.text_in(pos2(q.left() + 4.0, b.bottom() + 17.0), Align2::LEFT_CENTER, &sammlung::kurzname(&d.name), stil(14.0, 580.0, misch(t2(), t1(), t.an.max(wahl))), q.width() - 8.0, 1);
        self.z.links(q.left() + 4.0, b.bottom() + 36.0, &format!("{}  ·  {}", sammlung::uhrzeit(d.zeit), sammlung::groesse(d.bytes)), stil(12.5, 440.0, t3()));
        if t.klick {
            self.waehlen(&d.pfad);
            if self.regal.klick.take_if(|k| self.zeit - k.1 < 0.4 && k.0 == d.pfad).is_some() {
                self.gewaehltes_oeffnen();
            } else {
                self.regal.klick = Some((d.pfad.clone(), self.zeit));
            }
        }
    }
    fn noch_leer(&mut self, ui: &egui::Ui, r: Rect, t0: f64, nr: usize) {
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 14.0 * (1.0 - k)));
        let c = r.center() - vec2(0.0, 40.0);
        self.z.licht(c - vec2(0.0, 70.0), Vec2::splat(120.0), mit(glut2(), 0.22));
        self.z.symbol(["film", "bild"][nr], c - vec2(0.0, 70.0), 54.0, glut());
        let e = self.e.clone();
        let (titel, vor, taste, nach) = if nr == 0 {
            ("Noch keine Clips", "Spiel etwas und drück", e.taste_clip, format!("Dann liegen die letzten {} Sekunden hier, fertig zum Kürzen und Teilen.", e.sekunden))
        } else {
            ("Noch keine Screenshots", "Drück", e.taste_bereich, "Dann ziehst du den Bereich, markierst oder verdeckst etwas, und er liegt hier.".into())
        };
        self.z.mittig(c.x, c.y, titel, stil(21.0, 660.0, kopf()));
        let s = stil(14.5, 460.0, t2());
        if taste.is_empty() {
            self.z.mittig(c.x, c.y + 44.0, "Dafür ist gerade keine Taste eingestellt.", s);
        } else {
            let (bv, bt) = (self.z.messen(vor, s).x, self.tastenbreite(&taste));
            let x = c.x - (bv + 12.0 + bt) * 0.5;
            self.z.links(x, c.y + 44.0, vor, s);
            self.tastenbild(x + bv + 12.0, c.y + 44.0, &taste);
        }
        self.z.mittig(c.x, c.y + 86.0, &nach, stil(13.5, 440.0, t3()));
        if self.pille(ui, Id::unique("tasten-aendern"), Rect::from_center_size(pos2(c.x, c.y + 136.0), vec2(150.0, 38.0)), Some("tasten"), "Tasten ändern", false, 13.5) {
            self.blatt_wechseln(Blatt::Einstellungen);
            self.seite.reiter = 2;
        }
        self.z.zurueck(m);
    }
    fn voll_holen(&mut self, d: &Datei) {
        if self.regal.voll.as_ref().is_some_and(|v| v.0 == d.pfad) {
            return;
        }
        if self.regal.voll_kommt.as_ref().is_none_or(|v| v.0 != d.pfad) {
            let (tx, rx) = channel();
            let (p, w) = (d.pfad.clone(), self.wecken.clone());
            std::thread::spawn(move || {
                let b = image::open(&p).ok().map(|i| {
                    let i = if i.width().max(i.height()) > 4096 { i.thumbnail(4096, 4096) } else { i }.into_rgba8();
                    egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw())
                });
                let _ = tx.send(b);
                w();
            });
            self.regal.voll_kommt = Some((d.pfad.clone(), rx));
        }
        let Some((p, rx)) = &self.regal.voll_kommt else { return };
        if let Ok(b) = if self.stumm { rx.recv().map_err(|_| ()) } else { rx.try_recv().map_err(|_| ()) } {
            if let Some(b) = b {
                self.regal.voll = Some((p.clone(), self.z.ctx.load_texture("voll", b, egui::TextureOptions::LINEAR)));
            }
        }
    }
    fn grossansicht(&mut self, ui: &egui::Ui, r: Rect) {
        let Some(d) = self.gewaehlt() else {
            self.regal.gross = false;
            return;
        };
        self.voll_holen(&d);
        if self.pille(ui, Id::unique("klein"), Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 14.0), vec2(104.0, 36.0)), Some("zurueck"), "Zurück", false, 13.5) || ui.input(|i| i.key_pressed(egui::Key::Escape) && !self.schrieb) {
            self.regal.gross = false;
        }
        self.z.text_in(pos2(r.left() + 138.0, r.top() + 32.0), Align2::LEFT_CENTER, &d.name, stil(16.0, 620.0, kopf()), r.width() - 160.0, 1);
        let feld = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 66.0), pos2(r.right() - 16.0, r.bottom() - 16.0));
        let (klein, ..) = self.klein(&d);
        let voll = self.regal.voll.as_ref().filter(|v| v.0 == d.pfad).map(|v| (v.1.id(), v.1.size_vec2().x / v.1.size_vec2().y.max(1.0)));
        if let Some((t, form)) = voll.or(klein) {
            let q = einpassen(feld, form);
            self.z.bild(t, q, 10.0, 1.0);
        }
    }

    // ---------- Rechts ----------
    pub(super) fn einzeln(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let nr = self.nr();
        let Some(d) = self.gewaehlt() else { return self.tastenzettel(r, t0) };
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        let (klein, groesse, dauer) = self.klein(&d);
        let form = if groesse.1 > 0 { groesse.0 as f32 / groesse.1 as f32 } else { 16.0 / 9.0 };
        let platz = Rect::from_min_size(r.min + vec2(16.0, 16.0), vec2(r.width() - 32.0, ((r.width() - 32.0) / form).clamp(120.0, 340.0)));
        let q = einpassen(platz, form);
        self.z.kaestchen(platz, 12.0, rgba(0x0c0a0b, 1.0));
        let film = self.regal.film.as_ref().map(|f| f.1.id()).filter(|_| nr == 0);
        if let Some(t) = film.or(klein.map(|k| k.0)) {
            self.z.bild(t, q, if q == platz { 12.0 } else { 0.0 }, 1.0);
        }
        let mut y = platz.bottom();
        let laeuft = self.regal.lage.laeuft;
        let t = self.taste(ui, Id::unique("ansehen"), platz);
        if t.klick {
            if nr == 0 { self.spielen_umschalten() } else { self.regal.gross ^= true }
        }
        if nr == 0 {
            // Der Knopf in der Mitte geht weg, solange der Clip laeuft
            let an = self.bew.weich(Id::unique("ansehen-an"), !laeuft, 0.18).max(t.an);
            let m = self.z.auf_lage(1);
            self.z.mit(an, Vec2::ZERO);
            let c = Rect::from_center_size(platz.center(), Vec2::splat(58.0));
            self.z.pille(c, 29.0, 1.0, t.an, t.druck);
            self.z.symbol(if laeuft { "pause9" } else { "medien" }, c.center(), 26.0, auf_glut());
            self.z.zurueck(m);
            y += 18.0;
            let dauer = self.regal.lage.dauer.max(dauer);
            let l = Rect::from_min_max(pos2(r.left() + 20.0, y - 3.0), pos2(r.right() - 20.0, y + 3.0));
            let steht = if dauer > 0.0 { (self.regal.lage.zeit / dauer) as f32 } else { 0.0 };
            if let Some(k) = self.ziehleiste(ui, Id::unique("stelle"), l, steht) {
                if let Some(s) = &self.regal.spieler {
                    s.zu(k as f64 * dauer);
                }
            }
            y += 24.0;
            self.z.links(r.left() + 18.0, y, &format!("{} von {}", sammlung::dauer(self.regal.lage.zeit), sammlung::dauer(dauer)), stil(12.5, 500.0, t2()));
            self.lautstaerke(ui, r.right() - 130.0, y, 112.0);
            if let Some(f) = self.regal.lage.fehler.clone() {
                self.z.text_in(pos2(platz.center().x, platz.bottom() - 18.0), Align2::CENTER_CENTER, &f, stil(12.5, 500.0, rgb(0xffffff)), platz.width() - 20.0, 2);
            }
        }
        y += 34.0;
        self.namenszeile(ui, &d, Rect::from_min_max(pos2(r.left() + 16.0, y - 17.0), pos2(r.right() - 16.0, y + 17.0)));
        // Gerade umbenannt: ab hier unter dem neuen Namen
        let d = self.gewaehlt().unwrap_or(d);
        y += 32.0;
        let mut zeilen = vec![("Aufgenommen", sammlung::wann(d.zeit)), ("Größe", sammlung::groesse(d.bytes))];
        if groesse.0 > 0 {
            zeilen.push(("Bild", format!("{} × {}", groesse.0, groesse.1)));
        }
        for (was, wert) in zeilen {
            self.z.links(r.left() + 20.0, y, was, stil(13.0, 440.0, t3()));
            self.z.rechts(r.right() - 20.0, y, &wert, stil(13.0, 540.0, t1()));
            y += 26.0;
        }

        // Knoepfe unten, das Wichtigste gross
        let (l, b) = (r.left() + 16.0, r.width() - 32.0);
        let halb = (b - 10.0) * 0.5;
        let u = r.bottom() - 16.0;
        let bis = self.regal.weg.as_ref().filter(|w| w.0 == d.pfad).map_or(-9.0, |w| w.1);
        let loescht = self.zeit < bis;
        let q = |links: bool, y: f32| Rect::from_min_size(pos2(if links { l } else { l + halb + 10.0 }, y - 40.0), vec2(halb, 40.0));
        if self.pille(ui, Id::unique("zeigen"), q(true, u), Some("ordner"), "Im Ordner", false, 13.5) && !self.stumm {
            if let Some(d) = self.fertig_benannt() {
                griff::zeigen(&d.pfad);
            }
        }
        if self.warnpille(ui, Id::unique("weg"), q(false, u), Some("papierkorb"), if loescht { "Wirklich?" } else { "Löschen" }, loescht, 13.5) {
            if let Some(d) = self.fertig_benannt() {
                if teile::bestaetigt(self.zeit, bis) { self.loeschen(&d) } else { self.regal.weg = Some((d.pfad, self.zeit + teile::RUECKFRAGE)) }
            }
        }
        let gross = Rect::from_min_size(pos2(l, u - 40.0 - 10.0 - 40.0 - 10.0 - 46.0), vec2(b, 46.0));
        if self.pille(ui, Id::unique("kopieren"), Rect::from_min_size(pos2(l, u - 90.0), vec2(b, 40.0)), Some("kopieren"), "Kopieren für Discord", false, 13.5) && !self.stumm {
            match self.fertig_benannt().map(|d| griff::kopieren(&d.pfad)) {
                Some(Ok(())) => self.hinweisen("Kopiert. In Discord oder im Explorer mit Strg+V einfügen."),
                Some(Err(e)) => self.hinweisen(&e),
                None => {}
            }
        }
        let (sy, text) = if nr == 0 { ("schere", "Bearbeiten") } else { ("auge", if self.regal.gross { "Wieder klein" } else { "Groß ansehen" }) };
        if self.pille(ui, Id::unique("oeffnen"), gross, Some(sy), text, true, 15.0) {
            if nr == 1 && self.regal.gross { self.regal.gross = false } else { self.gewaehltes_oeffnen() }
        }
        self.z.zurueck(m);
    }
    fn namenszeile(&mut self, ui: &egui::Ui, d: &Datei, q: Rect) {
        let id = Id::unique("name");
        if let Some((p, mut text)) = self.regal.name.take().filter(|n| n.0 == d.pfad) {
            let f = self.schreibzeile(ui, id, q, &mut text, "Name");
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.fokus_weg();
            } else if f.fertig {
                self.umbenennen(d, &text);
            } else {
                self.regal.name = Some((p, text));
            }
            return;
        }
        let t = self.taste(ui, id.with("stift"), q);
        self.z.flaeche(q, 11.0, fein(0.07 * t.an), fein(0.04 * t.an));
        self.z.text_in(pos2(q.left() + 6.0, q.center().y), Align2::LEFT_CENTER, &d.name, stil(15.5, 640.0, kopf()), q.width() - 40.0, 1);
        self.z.symbol("stift", pos2(q.right() - 16.0, q.center().y), 16.0, misch(t3(), t1(), t.an));
        if t.klick {
            self.regal.name = Some((d.pfad.clone(), d.name.clone()));
            self.fokus(id);
        }
    }
    /// Ein halb getippter Name geht nicht verloren, wenn man woanders hinklickt. false: Das Umbenennen ging nicht
    pub(super) fn name_fertig(&mut self) -> bool {
        let Some((p, text)) = self.regal.name.take() else { return true };
        let d = self.liste(self.nr()).iter().find(|d| d.pfad == p).cloned();
        d.is_none_or(|d| self.umbenennen(&d, &text))
    }
    /// Das Gewaehlte, schon unter dem Namen, der gerade noch im Feld stand
    fn fertig_benannt(&mut self) -> Option<Datei> {
        if self.name_fertig() { self.gewaehlt() } else { None }
    }
    fn umbenennen(&mut self, d: &Datei, name: &str) -> bool {
        if name.trim() == d.name || self.stumm {
            return true;
        }
        self.spieler_los(&d.pfad);
        let r = griff::umbenennen(&d.pfad, name);
        let ging = r.is_ok();
        match r {
            Ok(neu) => {
                // Das kleine Bild bleibt, es ist ja derselbe Clip
                if let Some(k) = self.regal.klein.remove(&d.pfad) {
                    self.regal.klein.insert(neu.clone(), k);
                }
                let nr = self.nr();
                let nach = |l: &Arc<Vec<Datei>>| {
                    let mut v = (**l).clone();
                    for x in v.iter_mut().filter(|x| x.pfad == d.pfad) {
                        (x.name, x.pfad) = (neu.file_stem().unwrap_or_default().to_string_lossy().into_owned(), neu.clone());
                    }
                    Arc::new(v)
                };
                if nr == 0 { self.clips = nach(&self.clips) } else { self.screenshots = nach(&self.screenshots) }
                if self.regal.oben[nr].as_ref() == Some(&d.pfad) {
                    self.regal.oben[nr] = Some(neu.clone());
                }
                self.regal.wahl[nr] = Some(neu);
            }
            Err(e) => self.hinweisen(&e),
        }
        self.sammlung.anstossen();
        ging
    }
    fn loeschen(&mut self, d: &Datei) {
        self.regal.weg = None;
        if self.stumm || self.regal.geht.is_some() {
            return;
        }
        self.spieler_los(&d.pfad);
        let (tx, rx) = channel();
        let (h, p, w) = (self.griff, d.pfad.clone(), self.wecken.clone());
        std::thread::spawn(move || {
            let _ = tx.send(griff::papierkorb(h, &p));
            w();
        });
        self.regal.geht = Some((d.pfad.clone(), rx));
    }
    /// Ist das Loeschen durch?
    pub(super) fn geloescht_holen(&mut self) {
        let Some((p, r)) = &self.regal.geht else { return };
        let r = match r.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            r => r.unwrap_or_else(|_| Err("Das ließ sich nicht löschen.".into())),
        };
        let p = p.clone();
        self.regal.geht = None;
        match r {
            Ok(korb) => {
                // Inzwischen kann eine andere Seite offen sein
                let nr = self.screenshots.iter().any(|x| x.pfad == p) as usize;
                let l = self.liste(nr);
                if let Some(i) = l.iter().position(|x| x.pfad == p) {
                    // Der Naechste in der Reihe rueckt nach
                    if self.regal.wahl[nr].as_ref() == Some(&p) {
                        self.regal.wahl[nr] = l.get(i + 1).or(if i > 0 { l.get(i - 1) } else { None }).map(|x| x.pfad.clone());
                        self.regal.wahl_seit = self.zeit;
                    }
                    let rest = Arc::new(l.iter().filter(|x| x.pfad != p).cloned().collect::<Vec<_>>());
                    if nr == 0 { self.clips = rest } else { self.screenshots = rest }
                    self.regal_pflegen();
                }
                self.hinweisen(if korb { "Liegt im Papierkorb. Von dort kannst du es zurückholen." } else { "Endgültig gelöscht. Für den Papierkorb war es zu groß." });
            }
            Err(e) => self.hinweisen(&e),
        }
        self.sammlung.anstossen();
    }
    /// Beim Schliessen: ein Loeschen, das schon laeuft, noch zu Ende bringen. Auf die Frage von Windows warten wir nicht
    pub(super) fn loeschen_schluss(&mut self) {
        if let Some((_, r)) = self.regal.geht.take() {
            let _ = r.recv_timeout(std::time::Duration::from_secs(2));
        }
    }
    /// Nach dem Ausgeben: der neue Clip ist gewaehlt
    pub(super) fn neuer_clip(&mut self, p: &Path) {
        self.regal.wahl[0] = Some(p.into());
        self.sammlung.anstossen();
    }
}
/// Das groesste Rechteck dieser Form in `r`, mittig
pub(super) fn einpassen(r: Rect, form: f32) -> Rect {
    let b = r.width().min(r.height() * form);
    Rect::from_center_size(r.center(), vec2(b, b / form.max(0.01)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beim_tippen_bleibt_die_auswahl() {
        let o = std::env::temp_dir().join(format!("lunox-capture-regal-{}", std::process::id()));
        let mut a = App::neu(egui::Context::default(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), Arc::new(|| {}), true);
        fn d(n: &str) -> Datei { Datei { pfad: n.into(), name: n.into(), zeit: SystemTime::UNIX_EPOCH, bytes: 1 } }
        let mut kommt = |namen: &[&str], tippt: bool| {
            a.clips = Arc::new(namen.iter().map(|n| d(n)).collect());
            a.regal.name = tippt.then(|| ("a".into(), "Mein Tor".into()));
            a.regal_pflegen();
            a.regal.wahl[0].clone().unwrap()
        };
        assert_eq!((kommt(&["a"], false), kommt(&["b", "a"], true)), (PathBuf::from("a"), PathBuf::from("a")));
        assert_eq!(kommt(&["c", "b"], false), PathBuf::from("c"));
        assert_eq!(kommt(&["e", "c", "b"], false), PathBuf::from("e"));
    }
    #[test]
    fn ganz_kurzer_klick_auf_die_lautstaerke() {
        let o = std::env::temp_dir().join(format!("lunox-capture-kurz-{}", std::process::id()));
        let ctx = egui::Context::default();
        let mut a = App::neu(ctx.clone(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), Arc::new(|| {}), true);
        let m = pos2(125.0, 50.0);
        let knopf = |pressed| egui::Event::PointerButton { pos: m, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let mut wert = 0.8;
        for (i, events) in [vec![], vec![egui::Event::PointerMoved(m)], vec![knopf(true), knopf(false)], vec![]].into_iter().enumerate() {
            let roh = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 200.0))), time: Some(i as f64 * 0.05), focused: true, events, ..Default::default() };
            let _ = ctx.run_ui(roh, |ui| {
                a.z.leeren(1.0);
                wert = a.ziehleiste(ui, Id::unique("probe-laut"), Rect::from_min_max(pos2(100.0, 47.0), pos2(200.0, 53.0)), wert).unwrap_or(wert);
            });
        }
        assert_eq!(wert, 0.25);
    }
    #[test]
    fn geloescht_wird_nebenher() {
        let o = std::env::temp_dir().join(format!("lunox-capture-weg-{}", std::process::id()));
        let mut a = App::neu(egui::Context::default(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), Arc::new(|| {}), true);
        a.clips = Arc::new(["a", "b", "c"].map(|n| Datei { pfad: n.into(), name: n.into(), zeit: SystemTime::UNIX_EPOCH, bytes: 1 }).to_vec());
        a.regal_pflegen();
        // Klick auf „b“, dann die Antwort: Was ist gewaehlt, wie viele sind noch da, was steht oben?
        let mut fertig = |r: Result<bool, String>| {
            let (tx, rx) = channel();
            a.regal.wahl[0] = Some("b".into());
            a.regal.geht = Some(("b".into(), rx));
            a.geloescht_holen();
            a.spieler_pflegen();
            assert!(a.regal.geht.is_some() && a.regal.spieler.is_none() && a.clips.len() == 3);
            tx.send(r).unwrap();
            a.geloescht_holen();
            assert!(a.regal.geht.is_none());
            (a.regal.wahl[0].clone().unwrap(), a.clips.len(), a.hinweis.clone().unwrap().0.contains("Liegt im Papierkorb"))
        };
        assert_eq!(fertig(Err("Bleibt liegen".into())), ("b".into(), 3, false));
        assert_eq!(fertig(Ok(true)), ("c".into(), 2, true));
    }
}
