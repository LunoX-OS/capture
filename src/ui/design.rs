//! Der Look dieses Programms. In der Mitte die Regler, rechts, ob es so aussieht wie alle.
//! Das ganze Fenster ist die Vorschau.

use super::*;
use crate::daten::abgleich::Tat;
use crate::daten::gemeinsam::{Felder, RUHIG};
use crate::aussehen::{BEWEGUNGEN, FARBTON, GLAS as GLASSTIL, GROESSEN, HINTERGRUENDE, JAHRESZEITEN, POLAR, SCHLICHT, STILE};
use crate::name::KENNUNG;
use serde_json::Value;

type Regler = (&'static str, &'static str, fn(&mut Aussehen) -> &mut f32);
const GLAS: [Regler; 5] = [("Tönung", "wie dicht", |a| &mut a.toenung), ("Milchglas", "wie trüb", |a| &mut a.unschaerfe), ("Lichtbrechung", "am Rand", |a| &mut a.brechung), ("Schatten", "wie tief", |a| &mut a.schatten), ("Rundung", "der Ecken", |a| &mut a.ecken)];
const KNOEPFE: [Regler; 4] = [("Tiefe", "wie weit heraus", |a| &mut a.relief), ("Glanz", "an den Kanten", |a| &mut a.relief_glanz), ("Licht", "links bis rechts", |a| &mut a.relief_licht), ("Ecken", "wie rund", |a| &mut a.relief_ecken)];
const LICHT: [Regler; 5] = [("Leuchten", "Schein um Helles", |a| &mut a.schein), ("Plasma", "Linien im Grund", |a| &mut a.plasma), ("Mauslicht", "folgt dem Zeiger", |a| &mut a.zeigerlicht), ("Röhre", "alter Bildschirm", |a| &mut a.roehre), ("Bewegung", "Flug und Wechsel", |a| &mut a.bewegung)];
const GRUND: [Regler; 2] = [("Stärke", "wie hell", |a| &mut a.hg_staerke), ("Tempo", "wie schnell", |a| &mut a.hg_tempo)];

/// Fertige Looks, dieselben wie in Lunox Deck. Die Knoepfe bleiben dabei, wie sie sind
const LOOKS: [(&str, fn(&mut Aussehen)); 6] = [
    ("Lunox", |_| {}),
    ("Morgenrot", |a| (a.farbton, a.hintergrund, a.schein) = (336.0, "rauch".into(), 60.0)),
    ("Nachtblau", |a| (a.farbton, a.hintergrund, a.hg_staerke) = (218.0, "rauch".into(), 80.0)),
    ("Kaminglut", |a| (a.farbton, a.hintergrund, a.schein) = (20.0, "glut".into(), 65.0)),
    ("Papier", |a| (a.hell, a.hintergrund, a.hg_staerke, a.schatten) = (true, "rauch".into(), 55.0, 65.0)),
    ("Ruhig", |a| (a.hintergrund, a.stil) = ("verlauf".into(), SCHLICHT.into())),
];
fn fertiger_look(n: usize, jetzt: &Aussehen) -> Aussehen {
    let mut a = Aussehen { relief: jetzt.relief, relief_glanz: jetzt.relief_glanz, relief_licht: jetzt.relief_licht, relief_ecken: jetzt.relief_ecken, bunt: jetzt.bunt, ..Default::default() };
    LOOKS[n].1(&mut a);
    a.so_gross_wie(jetzt)
}
fn farbname(grad: f32) -> &'static str {
    match grad.rem_euclid(360.0) as i32 {
        g if !(8..345).contains(&g) => "Rot",
        8..=17 => "Glutrot",
        18..=38 => "Orange",
        39..=64 => "Gold",
        65..=90 => "Limette",
        91..=150 => "Grün",
        151..=190 => "Türkis",
        191..=212 => "Eisblau",
        213..=248 => "Blau",
        249..=285 => "Violett",
        286..=318 => "Magenta",
        _ => "Pink",
    }
}
/// Was in die Datei kommt. Eine Nachkommastelle reicht jedem Regler
pub(super) fn felder(a: &Aussehen) -> Felder {
    let mut f = serde_json::to_value(a).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    for v in f.values_mut() {
        if let Some(z) = v.as_f64() {
            *v = ((z * 10.0).round() / 10.0).into();
        }
    }
    f
}
/// „Polarlicht“ kann noch nicht jedes Programm. Es bleibt deshalb hier und geht nie an alle
fn nur_hier(feld: &str, wert: &Value) -> bool {
    feld == "jahreszeit" || feld == "stil" && wert == POLAR
}
/// Womit der gemeinsame Look anfaengt, wenn es noch keinen gibt
pub(super) fn grundstock(a: &Aussehen) -> Felder {
    let mut f = felder(&if a.stil == POLAR { Aussehen { stil: GLASSTIL.into(), ..a.clone() } } else { a.clone() });
    f.remove("jahreszeit");
    f
}
/// Ein Hintergrund, den es hier nicht gibt (etwa ein eigenes Bild aus Lunox Deck), laesst den bisherigen stehen
fn aus_feldern(f: Felder, sonst: &str) -> Aussehen {
    let mut a: Aussehen = serde_json::from_value(Value::Object(f)).unwrap_or_default();
    if !HINTERGRUENDE.iter().any(|h| h.0 == a.hintergrund) {
        a.hintergrund = sonst.into();
    }
    a.grenzen();
    a
}
/// Was davon gezeichnet wird. Das kommt nie in eine Datei
fn wirksam(a: &Aussehen) -> Aussehen {
    let mut f = felder(a);
    crate::daten::gemeinsam::wirksam(&mut f);
    aus_feldern(f, &a.hintergrund)
}
/// Der Look, wenn dieses Programm nicht mitgeht oder es noch keinen gemeinsamen gibt
pub(super) fn eigener_look(e: &Eigene, orte: &Orte) -> Aussehen {
    if e.aussehen.is_empty() { look_von_deck(&orte.deck).unwrap_or_default() } else { aus_feldern(e.aussehen.clone(), "rauchrot") }
}
/// So lange dauert der Wechsel, wenn der Look von aussen kommt
const BLENDE: f64 = 0.5;

#[derive(Default)]
pub(super) struct Design {
    /// So steht es in der Datei; was in `look` davon abweicht, ist noch zu schreiben
    basis: Option<Aussehen>,
    ab: f64,
    /// Fuer Rueckgaengig: der Look davor
    davor: Vec<Aussehen>,
    regung: f64,
    /// Von diesem Look, seit wann
    blende: Option<(Aussehen, f64)>,
    /// Der eingestellte Look, und was davon gezeichnet wird
    wirkt: (Aussehen, Aussehen),
    /// Diesmal schon auf „Polarlicht“ umgestellt, wie `Eigene::look_neu`
    umgestellt: [bool; 2],
}

/// In einer schmalen Spalte liefe der Satz unter die Auswahl
fn wenn_platz(q: Rect, satz: &str) -> &str {
    if q.width() < 440.0 { "" } else { satz }
}

impl App {
    /// Haelt den Look aktuell: von anderen geaendert, hier gezogen, noch zu schreiben
    pub(super) fn look_pflegen(&mut self) {
        self.look_abgleichen();
        if self.design.wirkt.0 != self.look {
            self.design.wirkt = (self.look.clone(), wirksam(&self.look));
        }
        self.sicht = match &self.design.blende {
            Some((von, seit)) => {
                let k = anteil(self.zeit, *seit, BLENDE / self.bew.tempo.max(0.2) as f64);
                let s = von.mischen(&self.design.wirkt.1, sanft(k));
                self.bew.unruhig = true;
                if k >= 1.0 {
                    self.design.blende = None;
                }
                s
            }
            None => self.design.wirkt.1.clone(),
        };
    }
    pub(super) fn look_steht(&mut self) {
        self.design.blende = None;
        self.sicht = self.design.wirkt.1.clone();
    }
    fn look_abgleichen(&mut self) {
        if self.design.basis.as_ref().is_some_and(|b| *b != self.look) {
            if self.zeit >= self.design.ab {
                self.look_schreiben();
            }
            return;
        }
        if self.abgleich.beschaeftigt() {
            return;
        }
        if let Some(f) = self.abgleich.fehler_holen() {
            self.hinweisen(&f);
        }
        self.gemeinsam = self.abgleich.stand().g;
        let eigener = eigener_look(&self.eigene, &self.orte);
        let neu = match &self.gemeinsam {
            Some(g) if self.folgt() => aus_feldern(g.look(KENNUNG, &felder(&Aussehen::default())), &eigener.hintergrund),
            _ => eigener,
        };
        if neu.stil == POLAR && !self.eigene.look_neu[self.folgt() as usize] {
            // Erst jetzt steht es sicher in der Datei
            self.eigene.look_neu[self.folgt() as usize] = true;
        }
        if self.design.basis.as_ref() == Some(&neu) {
            return;
        }
        if neu != self.look {
            self.design.blende = Some((self.sicht.clone(), self.zeit));
        }
        self.look = neu.clone();
        self.design.basis = Some(neu);
        self.neuer_look();
    }
    /// Einmal: Der Stil wird „Polarlicht“, alles andere bleibt. „Rückgängig“ und „Stil“ holen den alten zurueck
    fn neuer_look(&mut self) {
        let i = self.folgt() as usize;
        // Ist der gemeinsame Look nur gerade nicht zu lesen, dann beim naechsten Start
        let unklar = self.gemeinsam.is_none() && self.orte.gemeinsam.join("gemeinsam.json").exists();
        if self.stumm || self.eigene_fest || unklar || self.eigene.look_neu[i] || self.look.stil == POLAR || std::mem::replace(&mut self.design.umgestellt[i], true) {
            return;
        }
        self.design.davor.push(self.look.clone());
        self.look.stil = POLAR.into();
        self.design.ab = self.zeit;
        if self.eigene.begruesst {
            self.hinweisen("Neues Aussehen. Das bisherige holst du unter Einstellungen, Look, „Stil“ zurück.");
        }
    }
    pub(super) fn look_schreiben(&mut self) {
        let Some(b) = self.design.basis.clone().filter(|b| *b != self.look && !self.stumm) else { return };
        if self.folgt() {
            let (alt, neu) = (felder(&b), felder(&self.look));
            self.abgleich.geben(neu.into_iter().filter(|(k, w)| alt.get(k) != Some(w)).map(|(k, w)| Tat::Feld(Some(KENNUNG.into()), k, w)).collect());
        } else {
            self.eigene.aussehen = felder(&self.look);
        }
        self.design.basis = Some(self.look.clone());
    }
    /// Ein neues Programm macht von selbst mit, sobald es den gemeinsamen Look gibt
    pub(super) fn folgt(&self) -> bool {
        self.gemeinsam.as_ref().is_some_and(|g| g.folgt(KENNUNG).unwrap_or(true))
    }

    // ---------- Mitte ----------
    /// `was`: 0 Look, 1 Hintergrund, 2 Feinheiten
    pub(super) fn design(&mut self, ui: &egui::Ui, feld: Rect, t0: f64, was: usize) {
        let vorher = self.look.clone();
        let hoch = feld.height().max([700.0, 640.0, 610.0][was]);
        let ab = self.blaettern(ui, Id::unique(("design", was)), feld, hoch);
        let schnitt = self.z.geschnitten(feld.expand2(vec2(8.0, 0.0)));
        let q = Rect::from_min_size(pos2(feld.left(), feld.top() - ab), vec2(feld.width(), hoch));
        match was {
            0 => self.d_look(ui, q, t0),
            1 => self.d_hintergrund(ui, q, t0),
            _ => self.d_feinheiten(ui, q, t0),
        }
        self.z.zurueck(schnitt);
        self.look_gezogen(vorher);
    }
    /// Nach jedem Bild, in dem man etwas umstellen konnte: fuer Rueckgaengig merken und bald schreiben
    pub(super) fn look_gezogen(&mut self, vorher: Aussehen) {
        if self.look != vorher {
            // Ein Zug am Regler ist ein Schritt, nicht hundert
            if self.zeit - self.design.regung > 1.0 {
                self.design.davor.push(vorher);
                if self.design.davor.len() > 40 {
                    self.design.davor.remove(0);
                }
            }
            self.design.blende = None;
            self.design.regung = self.zeit;
            self.design.ab = self.zeit + 0.5;
        }
    }
    fn ueberschrift(&mut self, x: f32, y: f32, text: &str) {
        self.z.links(x + 4.0, y, text, stil(14.0, 600.0, teile::zwischen()));
    }
    fn d_look(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        self.ueberschrift(r.left(), r.top() + 26.0, "Fertige Looks");
        const L: f32 = 14.0;
        let spalten = if r.width() > 760.0 { 6 } else { 3 };
        let b = (r.width() - L * (spalten - 1) as f32) / spalten as f32;
        let h = (b * 0.62).min(118.0) + 28.0;
        for (i, look) in LOOKS.iter().enumerate() {
            let a = fertiger_look(i, &self.look);
            let q = Rect::from_min_size(pos2(r.left() + (i % spalten) as f32 * (b + L), r.top() + 46.0 + (i / spalten) as f32 * (h + 10.0)), vec2(b, h));
            let k = self.auftritt(t0, i);
            let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
            let gewaehlt = self.look == a;
            if self.look_karte(ui, Id::unique(("look", i)), q, &a, look.0, gewaehlt) {
                self.look = a;
            }
            self.z.zurueck(m);
        }
        let y = r.top() + 46.0 + (6 / spalten) as f32 * (h + 10.0) + 12.0;
        let k = self.auftritt(t0, 4);
        let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
        self.z.linie(pos2(r.left(), y), pos2(r.right(), y), 1.0, fein(0.07));
        let links = Rect::from_min_max(pos2(r.left(), y), pos2(r.left() + r.width() * 0.46, r.bottom() - 14.0));
        self.farbring(ui, links);
        let rechts = Rect::from_min_max(pos2(links.right() + 24.0, y), pos2(r.right(), r.bottom() - 14.0));
        self.z.linie(pos2(links.right() + 6.0, y + 20.0), pos2(links.right() + 6.0, rechts.bottom()), 1.0, fein(0.07));
        self.ueberschrift(rechts.left(), y + 28.0, "So soll es sein");
        let h = ((rechts.bottom() - y - 50.0) / 5.0).min(66.0);
        self.d_ansicht(ui, Rect::from_min_size(pos2(rechts.left(), y + 50.0), vec2(rechts.width(), h * 4.0)));
        let q = Rect::from_min_size(pos2(rechts.left(), y + 50.0 + 4.0 * h), vec2(rechts.width(), h));
        self.posten(q, "Knöpfe", wenn_platz(q, "Genauer unter Feinheiten"));
        if let (Some(n), _) = self.auswahl(ui, "relief", q.right() - 2.0, q.center().y, &["Aus Glas", "Als Relief"], (self.look.relief >= 1.0) as usize) {
            self.look.relief = if n == 1 { Aussehen::default().relief } else { 0.0 };
        }
        self.z.zurueck(m);
    }
    /// Die vier Fragen, die jeder hat. Auch die Einfuehrung stellt sie
    pub(super) fn d_ansicht(&mut self, ui: &egui::Ui, r: Rect) {
        let zeile = |i: usize| Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * r.height() / 4.0), vec2(r.width(), r.height() / 4.0));
        let x = r.right() - 2.0;
        let (q, da) = (zeile(0), GROESSEN.iter().position(|g| g.1 == self.look.groesse));
        self.posten(q, "Größe", wenn_platz(q, &da.map_or(format!("Eigene Größe, {:.0} %", self.look.groesse), |_| "Kompakt zeigt mehr auf einmal".into())));
        if let (Some(n), _) = self.auswahl(ui, "groesse", x, q.center().y, &GROESSEN.map(|g| g.0), da.unwrap_or(GROESSEN.len())) {
            self.look.groesse = GROESSEN[n].1;
        }
        let q = zeile(1);
        self.posten(q, "Stil", wenn_platz(q, "Polarlicht geht mit der Jahreszeit"));
        if let (Some(n), _) = self.auswahl(ui, "stil", x, q.center().y, &STILE.map(|s| s.0), STILE.iter().position(|s| s.1 == self.look.stil).unwrap_or(STILE.len())) {
            self.look.stil = STILE[n].1.into();
        }
        let q = zeile(2);
        self.posten(q, "Bewegung", wenn_platz(q, "Aus schont auch den Akku"));
        if let (Some(n), _) = self.auswahl(ui, "bewegung", x, q.center().y, &BEWEGUNGEN.map(|b| b.0), self.look.bewegt()) {
            (self.look.bewegung, self.look.hg_tempo) = (BEWEGUNGEN[n].1, BEWEGUNGEN[n].2);
        }
        let q = zeile(3);
        self.posten(q, "Helligkeit", "");
        if let (Some(n), _) = self.auswahl(ui, "hell", x, q.center().y, &["Dunkel", "Hell"], self.look.hell as usize) {
            self.look.hell = n == 1;
        }
    }
    /// In „Polarlicht“ ist der Grund immer derselbe, waehlen kann man, was davor faellt
    fn d_jahreszeit(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        const NAMEN: [(&str, &str); 6] = [("Automatisch", "Wechselt mit dem Kalender."), ("Winter", "Schnee liegt auf den Kacheln."), ("Frühling", "Blüten liegen auf den Kacheln."), ("Sommer", "Ein paar Blätter und warmes Licht."), ("Herbst", "Buntes Laub liegt auf den Kacheln."), ("Aus", "Nur der ruhige Grund.")];
        let k = self.auftritt(t0, 0);
        let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
        self.ueberschrift(r.left(), r.top() + 26.0, "Jahreszeit");
        let wahl = JAHRESZEITEN.iter().position(|j| *j == self.look.jahreszeit).unwrap_or(0);
        let b = (r.width() - 20.0) / 3.0;
        for (i, (name, _)) in NAMEN.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + (i % 3) as f32 * (b + 10.0), r.top() + 48.0 + (i / 3) as f32 * 52.0), vec2(b, 42.0));
            if self.pille(ui, Id::unique(("jahreszeit", i)), q, None, name, i == wahl, 14.0) {
                self.look.jahreszeit = JAHRESZEITEN[i].into();
            }
        }
        self.z.links(r.left() + 4.0, r.top() + 168.0, NAMEN[wahl].1, stil(13.0, 440.0, t3()));
        let q = Rect::from_min_size(pos2(r.left(), r.top() + 196.0), vec2(r.width(), 58.0));
        let ruht = self.look.still() || self.look.hg_tempo < 0.5;
        self.posten(q, "Jahreszeit bewegt sich", if ruht { "Steht still: So will es „Bewegung“ unter Look" } else { "Aus ist am sparsamsten. Im Spiel und am Akku steht es immer still" });
        self.eigene.bewegt ^= self.schalter(ui, Id::unique("bewegt"), pos2(q.right() - 26.0, q.center().y), self.eigene.bewegt);
        self.z.linie(q.left_bottom(), q.right_bottom(), 1.0, fein(0.07));
        self.z.text_in(pos2(r.left() + 4.0, q.bottom() + 16.0), Align2::LEFT_TOP, "Die bewegten Hintergründe von früher gibt es im Stil „Glas“, unter Look.", stil(13.0, 440.0, t3()), r.width() - 8.0, 2);
        self.z.zurueck(m);
    }
    fn d_hintergrund(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        if self.look.stil == POLAR {
            return self.d_jahreszeit(ui, r, t0);
        }
        const L: f32 = 12.0;
        let spalten = if r.width() > 760.0 { 6 } else { 3 };
        let zeilen = HINTERGRUENDE.len().div_ceil(spalten);
        let unten = 142.0;
        let b = (r.width() - L * (spalten - 1) as f32) / spalten as f32;
        let h = (r.height() - unten - 20.0) / zeilen as f32 - L;
        for (i, (id, name, satz)) in HINTERGRUENDE.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + (i % spalten) as f32 * (b + L), r.top() + 16.0 + (i / spalten) as f32 * (h + L)), vec2(b, h));
            let k = self.auftritt(t0, i / 2);
            let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
            let kid = Id::unique(("hg", id));
            let t = self.taste(ui, kid, q);
            let wahl = self.bew.weich(kid.with("wahl"), self.sicht.hintergrund == id, 0.2);
            self.z.leuchte(q.expand(2.5), 14.5, misch(fein(0.12 + 0.30 * t.an), glut2(), wahl), 1.0 + 0.5 * wahl, 14.0, 0.6 * wahl);
            let a = self.look.clone();
            self.grundbild(id, a.farbton, a.hell, q, 12.0, 1.0 + 0.05 * t.an);
            // Name auf dunklem Saum, sonst geht er im Bild unter
            let saum = Rect::from_min_max(pos2(q.left() + 8.0, q.bottom() - 32.0), pos2(q.left() + 8.0 + self.z.messen(name, stil(12.5, 580.0, t1())).x + 18.0, q.bottom() - 8.0));
            self.z.kaestchen(saum, 8.0, if a.hell { rgba(0xffffff, 0.82) } else { rgba(0x100c0e, 0.74) });
            self.z.mittig(saum.center().x, saum.center().y, name, stil(12.5, 580.0, t1()));
            if t.an > 0.5 {
                self.tipp = Some(satz);
            }
            if t.klick {
                self.look.hintergrund = id.into();
                // Im schlichten Stil waere ein lebhafter nie zu sehen: Der Klick gilt
                if self.look.schlicht() && !RUHIG.contains(&id) {
                    self.look.stil = GLASSTIL.into();
                    self.hinweisen("Lebhafte Hintergründe gibt es nur im Stil „Glas“, er ist jetzt an.");
                }
            }
            self.z.zurueck(m);
        }
        let k = self.auftritt(t0, 9);
        let m = self.z.mit(k, Vec2::ZERO);
        let q = Rect::from_min_max(pos2(r.left(), r.bottom() - unten), r.max);
        self.z.linie(q.left_top(), q.right_top(), 1.0, fein(0.07));
        let b = (r.width() * 0.4).min(330.0);
        self.reihe(ui, q.with_max_x(q.left() + b), &GRUND);
        let jetzt = HINTERGRUENDE.iter().find(|h| h.0 == self.sicht.hintergrund).unwrap_or(&HINTERGRUENDE[0]);
        let satz = self.tipp.take().unwrap_or(if self.sicht.hg_tempo < 1.0 && self.look.hg_tempo >= 1.0 { "Steht still: So wollen es Stil und Bewegung" } else { jetzt.2 });
        self.z.links(q.left() + b + 24.0, q.center().y - 12.0, jetzt.1, stil(17.0, 640.0, kopf()));
        self.z.text_in(pos2(q.left() + b + 24.0, q.center().y + 12.0), Align2::LEFT_CENTER, satz, stil(13.0, 440.0, t3()), q.width() - b - 30.0, 1);
        self.z.zurueck(m);
    }
    fn d_feinheiten(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        // Regler, die gerade nichts tun, brauchen eine Erklaerung
        let licht = if self.look.stil == POLAR { "Im Stil „Polarlicht“ bleiben Plasma und Mauslicht aus" } else if self.look.schlicht() { "Im Stil „Schlicht“ bleiben Plasma, Mauslicht und Röhre aus" } else if self.look.still() { "Ohne Bewegung bleibt das Mauslicht aus" } else { "0 schaltet den Effekt ab" };
        let h = (r.height() - 12.0) / 3.0;
        for (i, (name, satz, liste)) in [("Glas", "die Scheiben, auf denen alles liegt", &GLAS[..]), ("Knöpfe", "Tiefe 0 macht sie wieder aus Glas", &KNOEPFE[..]), ("Licht und Bewegung", licht, &LICHT[..])].into_iter().enumerate() {
            let k = self.auftritt(t0, i * 2);
            let m = self.z.mit(k, vec2(0.0, 16.0 * (1.0 - k)));
            let q = Rect::from_min_size(pos2(r.left(), r.top() + i as f32 * h), vec2(r.width(), h));
            if i > 0 {
                self.z.linie(q.left_top(), q.right_top(), 1.0, fein(0.07));
            }
            let x = self.z.links(q.left() + 4.0, q.top() + 26.0, name, stil(14.5, 620.0, kopf())).right();
            self.z.links(x + 12.0, q.top() + 26.5, satz, stil(12.5, 440.0, t3()));
            self.reihe(ui, q.with_min_y(q.top() + 40.0), liste);
            self.z.zurueck(m);
        }
    }
    /// Drehknoepfe nebeneinander, darunter Zahl, Name und Satz
    fn reihe(&mut self, ui: &egui::Ui, r: Rect, liste: &[Regler]) {
        let b = r.width() / liste.len() as f32;
        let dm = (r.height() - 62.0).min(b * 0.66).clamp(40.0, 104.0);
        let y = r.center().y - 26.0;
        for (i, (name, satz, feld)) in liste.iter().enumerate() {
            let m = pos2(r.left() + b * (i as f32 + 0.5), y);
            let (alt, vor) = (*feld(&mut self.look), *feld(&mut Aussehen::default()));
            let neu = self.dreh(ui, Id::unique(("regler", name, satz)), m, dm, alt, vor);
            if neu != alt {
                *feld(&mut self.look) = neu;
            }
            let u = m.y + dm * 0.5 + 15.0;
            let zahl = format!("{neu:.0}");
            let (sn, sz) = (stil(13.5, 580.0, t1()), stil(13.5, 640.0, glut()));
            let (bn, bz) = (self.z.messen(name, sn).x, self.z.messen(&zahl, sz).x);
            let x = m.x - (bn + 7.0 + bz) * 0.5;
            self.z.links(x, u, name, sn);
            self.z.links(x + bn + 7.0, u, &zahl, sz);
            if b > 104.0 {
                self.z.mittig(m.x, u + 18.0, satz, stil(12.0, 440.0, t3()));
            }
        }
    }
    fn farbring(&mut self, ui: &egui::Ui, r: Rect) {
        self.ueberschrift(r.left(), r.top() + 28.0, "Farbe");
        let oben = r.top() + 44.0;
        let radius = ((r.bottom() - oben) * 0.5 - 16.0).min(r.width() * 0.40).min(176.0);
        let m = pos2(r.center().x, (oben + r.bottom()) * 0.5);
        let mut grad = self.look.farbton;
        let id = Id::unique("farbring");
        let mut nah = 0.0;
        let flaeche = Rect::from_center_size(m, Vec2::splat(radius * 2.0 + 24.0)).translate(self.z.versatz).intersect(self.z.clip);
        if !self.tot && flaeche.is_positive() {
            let a = ui.interact(flaeche, id, Sense::click_and_drag());
            nah = self.bew.weich(id.with("nah"), a.hovered() || a.dragged(), 0.16);
            if a.hovered() || a.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let mitte = m + self.z.versatz;
            if a.double_clicked() {
                grad = FARBTON;
            } else if let Some(p) = teile::zugriff(ui, &a).filter(|p| p.distance(mitte) > radius * 0.45) {
                grad = ((p - mitte).angle().to_degrees() + 90.0).rem_euclid(360.0);
            }
            if grad != self.look.farbton {
                if (grad / 7.5).floor() != (self.look.farbton / 7.5).floor() {
                    self.klang(crate::klang::Ton::Raste);
                }
                self.look.farbton = grad;
            }
        }
        self.z.licht(m, Vec2::splat(radius * 0.95), mit(glut2(), 0.30));
        self.z.mulde(Rect::from_center_size(m, Vec2::splat(radius * 1.44)), radius * 0.72, 7.0, tief(0.80));
        const N: usize = 48;
        for i in 0..N {
            let g = i as f32 / N as f32 * 360.0;
            let an = (1.0 - ((g - grad + 540.0).rem_euclid(360.0) - 180.0).abs() / 16.0).clamp(0.0, 1.0);
            let w = (g - 90.0).to_radians();
            let f = crate::palette::farbkreis(rgb(0xff2a2a), g);
            self.z.leuchte(Rect::from_center_size(m + vec2(w.cos(), w.sin()) * radius, Vec2::splat(6.0 + 4.0 * an + nah)), 3.0 + 2.0 * an + nah * 0.5, mit(f, 0.55 + 0.45 * an), 0.9 + 0.9 * an, 10.0, 0.7 * an);
        }
        let w = (grad - 90.0).to_radians();
        self.z.griff(m + vec2(w.cos(), w.sin()) * radius, vec2(26.0, 26.0), glut2(), 1.0, 0.0, 0.0);
        self.z.mittig(m.x, m.y - 7.0, farbname(grad), stil((radius * 0.20).clamp(15.0, 26.0), 640.0, t1()));
        self.z.mittig(m.x, m.y + 17.0, "am Ring ziehen", stil(12.0, 440.0, t3()));
    }
    /// Karte eines Looks: sein Hintergrund, davor ein Stueck Oberflaeche in seinen Farben
    fn look_karte(&mut self, ui: &egui::Ui, id: Id, q: Rect, a: &Aussehen, name: &str, gewaehlt: bool) -> bool {
        let t = self.taste(ui, id, q);
        let k = self.bew.weich(id.with("wahl"), gewaehlt, 0.2);
        let b = q.with_max_y(q.bottom() - 28.0);
        self.z.leuchte(b.expand(2.5), 14.5, misch(fein(0.16 + 0.30 * t.an), glut2(), k), 1.0 + 0.5 * k, 14.0, 0.6 * k);
        self.grundbild(&a.hintergrund, a.farbton, a.hell, b, 12.0, 1.0 + 0.05 * t.an);
        let f = Rect::from_min_max(pos2(b.left() + 10.0, b.bottom() - 10.0 - (b.height() * 0.30).clamp(26.0, 40.0)), b.max - vec2(10.0, 10.0));
        self.z.kaestchen(f, 9.0, if a.hell { rgba(0xffffff, 0.84) } else { rgba(0x161214, 0.80) });
        let g = crate::palette::drehen(rgb(0xff7a45), a.farbton);
        let c = pos2(f.left() + f.height() * 0.5, f.center().y);
        self.z.kaestchen(Rect::from_center_size(c, Vec2::splat(f.height() * 0.46)), f.height() * 0.23, g);
        let (x, zart) = (f.left() + f.height() * 0.95, if a.hell { rgba(0x2a1a12, 0.62) } else { rgba(0xffffff, 0.72) });
        self.z.kaestchen(Rect::from_min_size(pos2(x, c.y - 6.0), vec2(f.width() * 0.34, 4.5)), 2.2, zart);
        self.z.kaestchen(Rect::from_min_size(pos2(x, c.y + 3.0), vec2(f.width() * 0.22, 3.5)), 1.7, mit(zart, 0.45));
        self.z.kaestchen(Rect::from_min_max(pos2(f.right() - f.width() * 0.24, c.y - 5.0), pos2(f.right() - 8.0, c.y + 5.0)), 5.0, g);
        self.z.links(q.left() + 4.0, b.bottom() + 16.0, name, stil(13.5, 580.0, misch(t2(), t1(), k.max(t.an))));
        t.klick
    }

    // ---------- Rechts: wie alle ----------
    pub(super) fn wie_alle(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        self.z.links(r.left() + 20.0, r.top() + 32.0, "Wie alle", stil(17.0, 640.0, kopf()));
        self.z.linie(pos2(r.left() + 14.0, r.top() + 62.0), pos2(r.right() - 14.0, r.top() + 62.0), 1.0, fein(0.08));
        let (gibt_es, folgt) = (self.gemeinsam.is_some(), self.folgt());
        let namen: Vec<String> = self.gemeinsam.as_ref().and_then(|g| g.ausnahmen(KENNUNG)).map(|a| a.iter().filter(|(k, w)| !nur_hier(k, w)).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
        let anders = if folgt { bereiche(&namen) } else { Vec::new() };
        let q = Rect::from_min_size(pos2(r.left() + 14.0, r.top() + 74.0), vec2(r.width() - 28.0, 58.0));
        self.z.links(q.left() + 8.0, q.center().y - 9.0, "Look aller Lunox-Programme", stil(14.0, 560.0, t1()));
        let satz = if !gibt_es { "Gibt es noch nicht" } else if folgt { "Dieses Programm macht mit" } else { "Dieses Programm hat seinen eigenen" };
        self.z.links(q.left() + 8.0, q.center().y + 10.0, satz, stil(12.5, 440.0, t3()));
        if gibt_es && self.schalter(ui, Id::unique("folgt"), pos2(q.right() - 28.0, q.center().y), folgt) {
            self.look_schreiben();
            if folgt && self.eigene.aussehen.is_empty() {
                // Zum ersten Mal allein: Es faengt mit dem an, was gerade da ist
                self.eigene.aussehen = felder(&self.look);
            }
            // Wer selbst umschaltet, bekommt das neue Aussehen nicht noch einmal ungefragt
            self.eigene.look_neu = [true; 2];
            self.abgleich.geben(vec![Tat::Folgen(KENNUNG.into(), !folgt)]);
        }
        let text = if !gibt_es {
            "Sobald du in Lunox OS oder hier einen Look für alle festlegst, sehen alle Lunox-Programme gleich aus.".to_string()
        } else if !folgt {
            "Was du hier änderst, gilt nur für Lunox Capture. Dein Look für alle bleibt, wie er ist.".into()
        } else if anders.is_empty() && self.look.stil == POLAR {
            "Farbe, Helligkeit und Größe sind wie bei den anderen. Den Stil „Polarlicht“ hat jedes Programm für sich.".into()
        } else if anders.is_empty() {
            "Es sieht genauso aus wie die anderen. Was du hier änderst, gilt nur für Lunox Capture, bis du es für alle nimmst.".into()
        } else {
            format!("Nur hier anders: {}. Alles andere kommt vom gemeinsamen Look.", anders.join(", "))
        };
        self.z.text_in(pos2(r.left() + 22.0, q.bottom() + 14.0), Align2::LEFT_TOP, &text, stil(13.0, 440.0, t3()), r.width() - 44.0, 5);

        let u = r.bottom() - 24.0;
        let halb = |links: bool, y: f32| if links { Rect::from_min_max(pos2(r.left() + 20.0, y - 38.0), pos2(r.center().x - 5.0, y)) } else { Rect::from_min_max(pos2(r.center().x + 5.0, y - 38.0), pos2(r.right() - 20.0, y)) };
        let geht = !self.design.davor.is_empty();
        let m2 = self.z.mit(if geht { 1.0 } else { 0.45 }, Vec2::ZERO);
        if self.pille(ui, Id::unique("rueck"), halb(true, u), Some("rueck"), "Rückgängig", false, 13.0) {
            if let Some(a) = self.design.davor.pop() {
                self.look = a;
                (self.design.regung, self.design.ab) = (self.zeit - 9.0, self.zeit);
            }
        }
        self.z.zurueck(m2);
        if self.pille(ui, Id::unique("anfang"), halb(false, u), None, "Auf Anfang", false, 13.0) {
            self.design.davor.push(self.look.clone());
            self.look = Aussehen { stil: POLAR.into(), ..Default::default() };
            self.design.ab = self.zeit;
        }
        let o = u - 50.0;
        if !gibt_es || !folgt || !anders.is_empty() {
            let q = if folgt { halb(true, o) } else { halb(true, o).union(halb(false, o)) };
            if self.pille(ui, Id::unique("fuer-alle"), q, None, "Für alle nehmen", false, 13.0) {
                self.eigene.look_neu = [true; 2];
                self.design.basis = Some(self.look.clone());
                self.abgleich.geben(fuer_alle(&self.look));
            }
            if folgt && self.pille(ui, Id::unique("wieder"), halb(false, o), None, "Wieder wie alle", true, 13.0) {
                self.look = self.design.basis.clone().unwrap_or_default();
                self.abgleich.geben(ohne_ausnahmen(&self.look));
                self.design.davor.clear();
            }
        }
        self.z.zurueck(m);
    }
}
/// Alle Ausnahmen weg, bis auf das, was es nur hier gibt
fn ohne_ausnahmen(a: &Aussehen) -> Vec<Tat> {
    let hier = felder(a).into_iter().filter(|(k, w)| nur_hier(k, w)).map(|(k, w)| Tat::Feld(Some(KENNUNG.into()), k, w));
    std::iter::once(Tat::AusnahmenWeg(KENNUNG.into())).chain(hier).collect()
}
fn fuer_alle(a: &Aussehen) -> Vec<Tat> {
    let mut t: Vec<Tat> = felder(a).into_iter().filter(|(k, w)| !nur_hier(k, w)).map(|(k, w)| Tat::Feld(None, k, w)).collect();
    t.extend(ohne_ausnahmen(a));
    t.push(Tat::Folgen(KENNUNG.into(), true));
    t
}
/// Felder in Worten, jedes nur einmal
fn bereiche(felder: &[String]) -> Vec<&'static str> {
    let mut v = Vec::new();
    for f in felder {
        let n = match f.as_str() {
            "hell" => "Hell oder dunkel",
            "farbton" => "Farbe",
            "hintergrund" | "hg_staerke" | "hg_tempo" | "bunt" | "jahreszeit" => "Hintergrund",
            "schein" | "plasma" | "zeigerlicht" | "roehre" => "Licht",
            "bewegung" => "Bewegung",
            "groesse" => "Größe",
            "stil" => "Stil",
            f if f.starts_with("relief") => "Knöpfe",
            _ => "Glas",
        };
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ganz_kurzer_klick_auf_den_farbkreis() {
        let o = std::env::temp_dir().join(format!("lunox-capture-ring-{}", std::process::id()));
        let ctx = egui::Context::default();
        let mut a = App::neu(ctx.clone(), Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") }, Vec::new(), Arc::new(|| {}), true);
        a.look.farbton = 10.0;
        // Rechts auf dem Ring, das sind 90 Grad
        let m = pos2(312.0, 172.0);
        let knopf = |pressed| egui::Event::PointerButton { pos: m, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for (i, events) in [vec![], vec![egui::Event::PointerMoved(m)], vec![knopf(true), knopf(false)], vec![]].into_iter().enumerate() {
            let feld = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0));
            let roh = egui::RawInput { screen_rect: Some(feld), time: Some(i as f64 * 0.05), focused: true, events, ..Default::default() };
            let _ = ctx.run_ui(roh, |ui| {
                a.z.leeren(1.0);
                a.farbring(ui, feld);
            });
        }
        assert_eq!(a.look.farbton.round(), 90.0);
    }
    #[test]
    fn schlicht_und_still_aendern_nur_die_anzeige() {
        let a = Aussehen { stil: SCHLICHT.into(), hintergrund: "glut".into(), groesse: 88.0, ..Default::default() };
        let s = wirksam(&a);
        assert_eq!((s.hintergrund.as_str(), s.plasma, s.hg_tempo, s.schatten, s.groesse), ("anthrazit", 0.0, 0.0, 50.0, 88.0));
        let g = Aussehen { stil: GLASSTIL.into(), ..a.clone() };
        assert_eq!(wirksam(&g), g);
        assert_eq!(wirksam(&Aussehen { bewegung: 0.0, ..g }).zeigerlicht, 0.0);
        // Ein fertiger Look laesst Groesse und Bewegung, wie sie sind
        let f = fertiger_look(3, &Aussehen { bewegung: 0.0, hg_tempo: 0.0, ..a });
        assert_eq!((f.groesse, f.bewegung, f.hg_tempo, f.stil.as_str()), (88.0, 0.0, 0.0, GLASSTIL));
        assert_eq!(aus_feldern(serde_json::json!({"groesse": 900, "stil": "bunt"}).as_object().cloned().unwrap(), "mond").groesse, 130.0);
    }
    /// Zweimal gestartet: einmal „Polarlicht“, nur hier, und der Weg zurueck haelt
    #[test]
    fn neuer_look_einmal_und_nur_hier() {
        let o = std::env::temp_dir().join(format!("lunox-capture-neuer-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let orte = Orte { daten: o.join("d"), gemeinsam: o.join("g"), deck: o.join("deck") };
        std::fs::create_dir_all(&orte.gemeinsam).unwrap();
        std::fs::create_dir_all(&orte.daten).unwrap();
        std::fs::write(orte.daten.join("einstellungen.json"), serde_json::json!({ "ordner": o.join("clips") }).to_string()).unwrap();
        let datei = orte.gemeinsam.join("gemeinsam.json");
        std::fs::write(&datei, r#"{"fassung": 1, "aussehen": {"farbton": 200.0, "hell": true, "stil": "schlicht"}}"#).unwrap();
        let lesen = || serde_json::from_str::<Value>(&std::fs::read_to_string(&datei).unwrap()).unwrap();
        let auf = || App::neu(egui::Context::default(), orte.clone(), Vec::new(), Arc::new(|| {}), false);
        let runde = |a: &mut App| {
            for _ in 0..300 {
                a.zeit += 1.0;
                a.look_pflegen();
                std::thread::sleep(std::time::Duration::from_millis(5));
                if !a.abgleich.beschaeftigt() && a.design.basis.as_ref() == Some(&a.look) {
                    break;
                }
            }
            a.zeit += 1.0;
            a.look_pflegen();
        };
        let mut a = auf();
        assert_eq!((a.sicht.stil.as_str(), a.look.hell, a.look.farbton), (POLAR, true, 200.0));
        runde(&mut a);
        a.schluss();
        let v = lesen();
        assert_eq!(v["aussehen"], serde_json::json!({"farbton": 200.0, "hell": true, "stil": "schlicht"}));
        assert_eq!(v["apps"][KENNUNG]["ausnahmen"], serde_json::json!({"stil": "polar"}));
        assert_eq!(a.eigene.look_neu, [false, true]);
        // Zurueck auf den alten Stil: Beim naechsten Start bleibt es dabei
        a = auf();
        a.look.stil = SCHLICHT.into();
        runde(&mut a);
        a.schluss();
        a = auf();
        runde(&mut a);
        assert_eq!(a.look.stil, SCHLICHT);
        // Fuer alle nehmen gibt den anderen kein „Polarlicht“, hier bleibt es
        a.look.stil = POLAR.into();
        a.look.farbton = 90.0;
        runde(&mut a);
        a.abgleich.geben(fuer_alle(&a.look));
        runde(&mut a);
        assert_eq!((a.look.stil.as_str(), a.look.farbton), (POLAR, 90.0));
        a.schluss();
        let v = lesen();
        assert_eq!((&v["aussehen"]["stil"], &v["aussehen"]["farbton"], v["aussehen"].get("jahreszeit")), (&Value::from("schlicht"), &Value::from(90.0), None));
        assert_eq!(v["apps"][KENNUNG]["ausnahmen"]["stil"], "polar");
        // Ganz neu, ohne jede Datei: gleich „Polarlicht“, auch nach dem Neustart
        std::fs::remove_file(&datei).unwrap();
        std::fs::remove_file(orte.daten.join("fenster.json")).unwrap();
        for _ in 0..2 {
            a = auf();
            assert_eq!(a.sicht.stil, POLAR);
            runde(&mut a);
            a.schluss();
            assert_eq!((a.look.stil.as_str(), a.eigene.look_neu), (POLAR, [true, false]));
        }
        // Kommt spaeter ein gemeinsamer Look dazu, bleibt er fuer die anderen, wie er ist
        std::fs::write(&datei, r#"{"fassung": 1, "aussehen": {"hell": true, "stil": "glas"}}"#).unwrap();
        for _ in 0..2 {
            a = auf();
            runde(&mut a);
            a.schluss();
            assert_eq!((a.look.stil.as_str(), a.look.hell), (POLAR, true));
        }
        assert_eq!(lesen()["aussehen"], serde_json::json!({"hell": true, "stil": "glas"}));
        // Eine kaputte Datei stellt nichts um
        std::fs::write(&datei, "{halb").unwrap();
        std::fs::remove_file(orte.daten.join("fenster.json")).unwrap();
        a = auf();
        assert_eq!(a.look.stil, GLASSTIL);
        a.schluss();
        assert_eq!(std::fs::read(&datei).unwrap(), b"{halb");
        let _ = std::fs::remove_dir_all(o);
    }
    #[test]
    fn look_geht_heil_durch_die_datei() {
        for i in 0..LOOKS.len() {
            let a = fertiger_look(i, &Aussehen::default());
            assert_eq!(aus_feldern(felder(&a), "mond"), a, "{}", LOOKS[i].0);
        }
        assert_eq!(felder(&Aussehen { toenung: 82.8, ..Default::default() })["toenung"].to_string(), "82.8");
    }
}
