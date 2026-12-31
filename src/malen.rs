//! Zeichenstift: Werkstoffe (Glas, Mulde, Regler …), Schrift und Symbole auf drei Lagen.
//!
//! Lage 0: Scheiben und Inhalt. Lage 1: liegt darueber und bricht Lage 0 (Glasgriffe, Suchfeld).
//! Lage 2: Schirmbild der Roehre, eigene Koordinaten ab (0, 0).

use crate::gpu::Form;
use crate::symbole::Symbole;
use egui::epaint::{ClippedShape, PathShape, PathStroke, Shape, TextShape};
use egui::epaint::text::VariationCoords;
use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Align, Align2, Color32, FontFamily, FontId, Galley, Pos2, Rect, Stroke, Vec2};
use std::sync::Arc;

pub type Farbe = [f32; 4];

pub const fn rgb(h: u32) -> Farbe {
    rgba(h, 1.0)
}
pub const fn rgba(h: u32, a: f32) -> Farbe {
    [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0, a]
}
pub fn mit(f: Farbe, a: f32) -> Farbe {
    [f[0], f[1], f[2], f[3] * a]
}
pub fn misch(a: Farbe, b: Farbe, t: f32) -> Farbe {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn c32(f: Farbe) -> Color32 {
    let b = |x: f32| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let a = f[3].clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(b(f[0] * a), b(f[1] * a), b(f[2] * a), b(a))
}

pub use crate::palette::{auf_glut, auf_kappe, balken, fein, funke, glut, glut2, gut, hell, kopf, t1, t2, t3, tief, warm, warnung, wichtig};

#[derive(Clone, Copy, PartialEq)]
pub enum Art {
    Geist,
    Punkt,
}

#[derive(Clone, Copy)]
pub struct Stil {
    pub g: f32,
    pub w: f32,
    pub farbe: Farbe,
    pub art: Art,
    pub sperr: f32,
}
pub const fn stil(g: f32, w: f32, farbe: Farbe) -> Stil {
    Stil { g, w, farbe, art: Art::Geist, sperr: 0.0 }
}
pub const fn punkt(g: f32, farbe: Farbe) -> Stil {
    Stil { g, w: 400.0, farbe, art: Art::Punkt, sperr: 0.0 }
}

pub struct Glas {
    pub toenung: Farbe,
    /// Breite des gewoelbten Randes und Staerke der Brechung in Punkten
    pub rand: f32,
    pub brechung: f32,
    pub truebung: f32,
    pub schatten: f32,
    pub an: f32,
}
impl Default for Glas {
    fn default() -> Self {
        Self { toenung: misch(rgba(0x19181b, 0.74), rgba(0xf8f5f3, 0.60), hell()), rand: 26.0, brechung: 62.0, truebung: 2.6, schatten: 0.62, an: 0.0 }
    }
}

/// Gemerkter Zustand des Stifts
#[derive(Clone, Copy)]
pub struct Merk {
    deckung: f32,
    versatz: Vec2,
    clip: Rect,
    lage: usize,
}

/// Wie stark die Scheiben wirken
#[derive(Clone, Copy)]
pub struct Kraft {
    pub toenung: f32,
    pub truebung: f32,
    pub brechung: f32,
    pub schatten: f32,
    pub ecken: f32,
    /// Bedienteile als Relief statt aus Glas: 0 bis 1, dazwischen geht eines ins andere ueber
    pub relief: f32,
    /// Wie rund die Tasten im Relief sind
    pub relief_ecken: f32,
}
impl Default for Kraft {
    fn default() -> Self {
        Self { toenung: 1.0, truebung: 1.0, brechung: 1.0, schatten: 1.0, ecken: 1.0, relief: 0.0, relief_ecken: 1.0 }
    }
}

/// Form fuer Schnee, Laub und Blueten auf einer Kachel
const LIEGT: u32 = 13;

pub struct Zeichner {
    pub ctx: egui::Context,
    pub formen: [Vec<Form>; 3],
    /// Was auf den Kacheln liegt, wartet hier, bis alle Kacheln stehen: Sonst faellt der Schatten der naechsten darauf
    schnee: Vec<Form>,
    /// 0 Seite, 1 Griffe, 2 Schirmbild (nur Schrift), 3 Suche und Menues
    pub striche: [Vec<ClippedShape>; 4],
    pub symbole: Symbole,
    pub lage: usize,
    pub deckung: f32,
    pub versatz: Vec2,
    pub clip: Rect,
    pub ppp: f32,
    /// Staerken der Effekte, 1 ist normal
    pub kraft: Kraft,
    /// Im Flug: Griffe bleiben auf der Lage ihrer Scheibe, damit sie nicht ueber anderen schweben
    pub flach: bool,
    /// Toenung der zuletzt gemalten Scheibe: Tasten im Relief sind aus demselben Stoff
    stoff: Farbe,
    /// Was in „Polarlicht“ auf den Kacheln liegt, und die wievielte Kachel dieses Bildes gerade dran ist
    pub liegt: Option<crate::gpu::Jahreszeit>,
    /// Nummer der Kachel, daraus wird gewuerfelt, was auf ihr liegt. Feste Kacheln setzen sie, damit nichts umspringt.
    pub kachel: u32,
}

impl Zeichner {
    pub fn neu(ctx: egui::Context) -> Self {
        Self {
            ctx,
            formen: Default::default(),
            schnee: Vec::new(),
            striche: Default::default(),
            symbole: Symbole::default(),
            lage: 0,
            deckung: 1.0,
            versatz: Vec2::ZERO,
            clip: Rect::EVERYTHING,
            ppp: 1.0,
            kraft: Kraft::default(),
            flach: false,
            stoff: Glas::default().toenung,
            liegt: None,
            kachel: 0,
        }
    }
    pub fn leeren(&mut self, ppp: f32) {
        self.formen.iter_mut().for_each(Vec::clear);
        self.schnee.clear();
        self.striche.iter_mut().for_each(Vec::clear);
        self.lage = 0;
        self.deckung = 1.0;
        self.versatz = Vec2::ZERO;
        self.clip = Rect::EVERYTHING;
        self.ppp = ppp;
        self.kachel = 0;
        self.stoff = self.getoent(Glas::default().toenung);
    }
    /// Ab hier durchscheinend und verschoben; `zurueck` stellt den alten Zustand wieder her.
    pub fn mit(&mut self, deckung: f32, versatz: Vec2) -> Merk {
        let m = self.merk();
        self.deckung *= deckung.clamp(0.0, 1.0);
        self.versatz += versatz;
        m
    }
    pub fn geschnitten(&mut self, r: Rect) -> Merk {
        let m = self.merk();
        self.clip = self.clip.intersect(r.translate(self.versatz));
        m
    }
    pub fn auf_lage(&mut self, n: usize) -> Merk {
        let m = self.merk();
        self.lage = n;
        m
    }
    /// Alle Kacheln stehen: jetzt der Schnee darauf
    pub fn auflegen(&mut self) {
        self.formen[0].append(&mut self.schnee);
    }
    fn merk(&self) -> Merk {
        Merk { deckung: self.deckung, versatz: self.versatz, clip: self.clip, lage: self.lage }
    }
    pub fn zurueck(&mut self, m: Merk) {
        (self.deckung, self.versatz, self.clip, self.lage) = (m.deckung, m.versatz, m.clip, m.lage);
    }

    #[allow(clippy::too_many_arguments)]
    fn form(&mut self, r: Rect, radius: f32, art: u32, rand: f32, a: Farbe, b: [f32; 4], c: Farbe, mut p: [f32; 4]) {
        if self.deckung <= 0.003 || r.width() <= 0.0 || r.height() <= 0.0 || self.lage == 2 {
            return;
        }
        let r = r.translate(self.versatz);
        if !self.clip.intersects(r.expand(rand)) {
            return;
        }
        p[3] *= self.deckung;
        let (m, h) = (r.center(), r.size() * 0.5);
        let k = self.clip;
        let wohin = if art == LIEGT { &mut self.schnee } else { &mut self.formen[self.lage.min(2)] };
        wohin.push(Form {
            mitte: [m.x, m.y, h.x, h.y],
            art: [radius.min(h.x).min(h.y), art as f32, self.kraft.relief, rand],
            a,
            b,
            c,
            p,
            clip: [k.min.x.max(-1e6), k.min.y.max(-1e6), k.max.x.min(1e6), k.max.y.min(1e6)],
        });
    }
    pub fn flaeche(&mut self, r: Rect, radius: f32, oben: Farbe, unten: Farbe) {
        self.form(r, radius, 0, 1.5, oben, unten, [0.0; 4], [0.0, 0.0, 0.0, 1.0]);
    }
    pub fn rahmen(&mut self, r: Rect, radius: f32, breite: f32, farbe: Farbe) {
        self.form(r, radius, 0, 1.5, [0.0; 4], [0.0; 4], farbe, [breite, 0.0, 0.0, 1.0]);
    }
    /// Leuchtende Flaeche: `kraft` ueber 1 gibt Schein.
    pub fn leuchte(&mut self, r: Rect, radius: f32, farbe: Farbe, kraft: f32, hof: f32, hof_kraft: f32) {
        let f = [farbe[0] * kraft, farbe[1] * kraft, farbe[2] * kraft, farbe[3]];
        self.form(r, radius, 0, hof * 1.6 + 1.5, f, f, [0.0; 4], [0.0, hof, hof_kraft / kraft.max(0.01), 1.0]);
    }
    pub fn led(&mut self, m: Pos2, radius: f32, farbe: Farbe, an: f32) {
        let r = Rect::from_center_size(m, Vec2::splat(radius * 2.0));
        self.flaeche(r.expand(1.2), radius + 1.2, rgba(0x000000, 0.55), rgba(0x000000, 0.35));
        self.leuchte(r, radius, misch(rgb(0x3a3a40), farbe, an), 1.0 + 0.7 * an, 9.0, 0.55 * an);
    }
    /// Ganz ohne Toenung waere Schrift auf dem Rauch nicht zu lesen, ein Rest bleibt
    fn getoent(&self, mut ton: Farbe) -> Farbe {
        let k = self.kraft.toenung;
        ton[3] = if k <= 1.0 { 0.34 + (ton[3] - 0.34) * k } else { ton[3] + (0.97 - ton[3]) * (k - 1.0) };
        ton
    }
    pub fn glas(&mut self, r: Rect, radius: f32, g: &Glas) {
        let k = self.kraft;
        let ton = self.getoent(g.toenung);
        self.stoff = ton;
        let schatten = (g.schatten * k.schatten).min(1.0);
        // Nur in „Polarlicht“: Was ueber anderem liegt, darf es nicht durchscheinen lassen
        let dicht = self.lage != 0 || g.toenung != Glas::default().toenung;
        let radius = if crate::palette::polar() { radius.min(18.0) } else { radius };
        self.form(r, radius * k.ecken, 1, if schatten > 0.0 { 40.0 } else { 2.0 }, ton, [g.rand, g.brechung * k.brechung, (g.truebung * k.truebung).min(4.6), g.an], [dicht as u8 as f32, 0.0, 0.0, 0.0], [schatten, 0.0, 0.0, 1.0]);
        if !dicht {
            self.belegen(r, radius * k.ecken);
        }
    }
    /// Legt auf die obere Kante einer Kachel, was zur Jahreszeit gehoert. Fest gewuerfelt: Es liegt in jedem Bild gleich
    pub fn belegen(&mut self, r: Rect, radius: f32) {
        use crate::gpu::Jahreszeit::*;
        self.kachel += 1;
        let Some(j) = self.liegt.filter(|_| !self.flach && r.width() > 100.0 && r.height() > 40.0) else { return };
        let mut w = self.kachel.wrapping_mul(2_654_435_769);
        let mut z = || {
            w = w.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
            ((w >> 15 ^ w).wrapping_mul(277_803_737) >> 8) as f32 / 16_777_216.0
        };
        let form = |m: Pos2, h: Vec2| Rect::from_center_size(m, h * 2.0);
        match j {
            Winter => {
                let n = if r.width() > 900.0 { 3 } else if r.width() > 500.0 { 2 } else { 1 };
                let st = r.width() / n as f32;
                for i in 0..n {
                    let l = radius * 0.7 + i as f32 * st + z() * st * 0.3;
                    let b = (st * (0.3 + z() * 0.34)).min(r.width() - radius * 0.7 - l);
                    let a = [1.0, 0.0, 3.8 + z() * 3.2, z() * 6.0];
                    if b >= 40.0 {
                        self.form(form(pos2(r.left() + l + b * 0.5, r.top() - 1.0), vec2(b * 0.5, 8.0)), 0.0, LIEGT, 0.0, a, [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]);
                    }
                }
            }
            Herbst | Fruehling if r.width() > 150.0 => {
                let nr = self.kachel as usize;
                for i in 0..1 + (r.width() > 600.0) as usize + (nr % 3 == 0) as usize {
                    let links = (nr + i) % 2 == 0;
                    let x = 14.0 + z() * (r.width() * 0.3).min(90.0);
                    let x = if links { r.left() + x } else { r.right() - x };
                    let (y, farbe, g, winkel) = if j == Herbst {
                        (r.top() - 3.0 + z() * 3.0, (nr * 2 + i) % 5, 17.0 + z() * 8.0, (1.2 + z() * 1.1) * if links { 1.0 } else { -1.0 })
                    } else if (nr + i) % 3 == 0 {
                        (r.top() - 1.0, 3, 17.0 + z() * 5.0, z() * 6.0)
                    } else {
                        (r.top() - 1.0, (nr + i) % 3, 11.0 + z() * 5.0, 1.3 + z() * 1.2)
                    };
                    self.form(form(pos2(x, y), Vec2::splat(g * 0.8 + 5.0)), 0.0, LIEGT, 0.0, [j as u32 as f32, farbe as f32, g, winkel], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]);
                }
            }
            _ => {}
        }
    }
    pub fn mulde(&mut self, r: Rect, radius: f32, tiefe: f32, fuellung: Farbe) {
        self.form(r, self.rundung(r, radius), 2, 2.0, fuellung, [0.0; 4], [0.0; 4], [tiefe, 0.0, 0.0, 1.0]);
    }
    /// Im Relief sind breite Teile keine Pillen mehr, sondern weich gerundete Tasten. Kreise, Schalter und Balken bleiben rund.
    pub fn rundung(&self, r: Rect, radius: f32) -> f32 {
        let e = self.kraft.relief_ecken;
        let weich = r.height() * if e < 1.0 { 0.10 + 0.32 * e } else { 0.42 + 0.08 * (e - 1.0) };
        if r.height() > 23.0 && r.width() > r.height() * 1.25 && radius > weich { radius.min(r.height() * 0.5) + (weich - radius.min(r.height() * 0.5)) * self.kraft.relief } else { radius }
    }
    pub fn drehregler(&mut self, mitte: Pos2, durchmesser: f32, wert: f32, an: f32, alt: f32) {
        self.form(Rect::from_center_size(mitte, Vec2::splat(durchmesser)), durchmesser, 3, 6.0, [0.0; 4], [0.0; 4], [0.0; 4], [wert, an, alt, 1.0]);
    }
    /// Drehknopf zum Einstellen: gleiche Form, aber ohne Warnfarbe am Ende
    pub fn stellknopf(&mut self, mitte: Pos2, durchmesser: f32, wert: f32, an: f32, alt: f32) {
        self.form(Rect::from_center_size(mitte, Vec2::splat(durchmesser)), durchmesser, 3, 6.0, [1.0, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [wert, an, alt, 1.0]);
    }
    /// Senkrechte Schiene; `r` ist nur die Rinne.
    pub fn schiene(&mut self, r: Rect, wert: f32, farbe: Farbe, gewaehlt: f32, leer: f32) {
        self.form(r, r.width() * 0.5, 4, 26.0, farbe, [0.0; 4], [0.0; 4], [wert, gewaehlt, leer, 1.0]);
    }
    pub fn griff(&mut self, mitte: Pos2, g: Vec2, farbe: Farbe, gewaehlt: f32, druck: f32, leer: f32) {
        let m = self.auf_lage(if self.flach || self.lage == 3 { self.lage } else { 1 });
        self.form(Rect::from_center_size(mitte, g), g.y * 0.5, 5, 16.0, farbe, [0.0; 4], [0.0; 4], [gewaehlt, druck, leer, 1.0]);
        self.zurueck(m);
    }
    pub fn roehre(&mut self, r: Rect, radius: f32) {
        self.form(r, radius * self.kraft.ecken, 6, 40.0, [0.0; 4], [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]);
    }
    pub fn licht(&mut self, m: Pos2, radius: Vec2, farbe: Farbe) {
        self.form(Rect::from_center_size(m, radius * 2.0), 0.0, 7, 0.0, farbe, [0.0; 4], [0.0; 4], [0.0, 0.0, 0.0, 1.0]);
    }
    /// Knopf: aus Glas, im Relief eine Taste, die sich eindruecken laesst
    pub fn pille(&mut self, r: Rect, radius: f32, glut: f32, an: f32, druck: f32) {
        self.erhaben(r, radius, 8, glut, an, druck, self.stoff);
    }
    /// Was gerade gewaehlt ist, in Listen und Leisten: aus Glas erhaben, im Relief eingedrueckt
    pub fn gewaehlt(&mut self, r: Rect, radius: f32, an: f32, druck: f32) {
        self.erhaben(r, radius, 12, 0.0, an, druck, self.stoff);
    }
    /// Was in einer Mulde gleitet oder kippt: im Relief eine helle Kappe, Schrift darauf in `auf_kappe`
    pub fn kappe(&mut self, r: Rect, radius: f32, an: f32, druck: f32) {
        self.erhaben(r, radius, 11, 0.0, an, druck, crate::palette::kappe());
    }
    #[allow(clippy::too_many_arguments)]
    fn erhaben(&mut self, r: Rect, radius: f32, art: u32, glut: f32, an: f32, druck: f32, stoff: Farbe) {
        let (o, u) = if glut > 0.5 { (warm(0xffc778, 0.985), warm(0xff8424, 0.985)) } else { (misch(rgba(0x47464c, 0.62), rgba(0xffffff, 0.78), hell()), misch(rgba(0x26262a, 0.68), rgba(0xefe9e6, 0.74), hell())) };
        self.form(r, self.rundung(r, radius), art, if glut > 0.5 { 46.0 } else { 26.0 }, o, u, stoff, [glut, an, druck, 1.0]);
    }
    pub fn rinne(&mut self, r: Rect, wert: f32, warm: f32) {
        self.form(r, r.height() * 0.5, 9, 14.0, [0.0; 4], [0.0; 4], [0.0; 4], [wert, warm, 0.0, 1.0]);
    }
    /// Dasselbe fuer Messwerte: in „Polarlicht“ in der Zweitfarbe, rot erst als Warnung
    pub fn messrinne(&mut self, r: Rect, wert: f32, warm: f32) {
        self.form(r, r.height() * 0.5, 9, 14.0, [0.0; 4], [0.0; 4], [0.0; 4], [wert, warm, 1.0, 1.0]);
    }

    // ---------- Linien ----------
    fn strich(&mut self, s: Shape) {
        if self.deckung <= 0.003 {
            return;
        }
        let mut s = s;
        s.translate(self.versatz);
        let clip = if self.lage == 2 { Rect::EVERYTHING } else { self.clip };
        self.striche[self.lage].push(ClippedShape { clip_rect: begrenzt(clip), shape: s, transform_after_tessellation: egui::emath::TSTransform::IDENTITY });
    }
    pub fn linie(&mut self, a: Pos2, b: Pos2, breite: f32, f: Farbe) {
        let d = self.deckung;
        self.strich(Shape::line_segment([a, b], Stroke::new(breite, c32(mit(f, d)))));
    }
    pub fn kurve(&mut self, p: Vec<Pos2>, breite: f32, f: Farbe) {
        let d = self.deckung;
        self.strich(Shape::line(p, Stroke::new(breite, c32(mit(f, d)))));
    }
    /// Kurve mit Schein und Fuellung nach unten.
    pub fn glutkurve(&mut self, p: &[Pos2], boden: f32, f: Farbe) {
        if p.len() < 2 {
            return;
        }
        let d = self.deckung;
        let mut m = egui::Mesh::default();
        let hoch = p.iter().map(|q| q.y).fold(f32::MAX, f32::min);
        for q in p {
            let a = 0.30 * (1.0 - (q.y - hoch) / (boden - hoch).max(1.0) * 0.7);
            m.colored_vertex(*q, c32(mit(f, a * d)));
            m.colored_vertex(pos2(q.x, boden), Color32::TRANSPARENT);
        }
        for i in 0..p.len() as u32 - 1 {
            m.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
            m.add_triangle(i * 2 + 1, i * 2 + 3, i * 2 + 2);
        }
        self.strich(Shape::mesh(m));
        for (b, a) in [(9.0, 0.07), (5.0, 0.13), (1.8, 1.0)] {
            self.strich(Shape::Path(PathShape::line(p.to_vec(), PathStroke::new(b, c32(mit(f, a * d))))));
        }
    }
    pub fn kaestchen(&mut self, r: Rect, radius: f32, f: Farbe) {
        let d = self.deckung;
        self.strich(Shape::rect_filled(r, radius, c32(mit(f, d))));
    }

    // ---------- Schrift ----------
    fn auftrag(&self, t: &str, s: Stil, breite: f32, zeilen: usize) -> Arc<Galley> {
        let mut f = TextFormat {
            font_id: FontId::new(s.g, if s.art == Art::Punkt { FontFamily::Name("punkt".into()) } else { FontFamily::Proportional }),
            color: Color32::PLACEHOLDER,
            extra_letter_spacing: s.sperr,
            valign: Align::BOTTOM,
            ..Default::default()
        };
        if s.art == Art::Geist {
            f.coords = VariationCoords::new([(b"wght", s.w)]);
        }
        let mut j = LayoutJob::single_section(t.to_string(), f);
        j.wrap.max_width = breite;
        j.wrap.max_rows = zeilen;
        j.wrap.break_anywhere = zeilen == 1 && breite.is_finite();
        j.break_on_newline = zeilen > 1;
        self.ctx.fonts_mut(|x| x.layout_job(j))
    }
    pub fn messen(&self, t: &str, s: Stil) -> Vec2 {
        self.auftrag(t, s, f32::INFINITY, 1).size()
    }
    /// Schreibt eine Zeile; `p` ist der Ankerpunkt. Gibt das Rechteck zurueck.
    pub fn text(&mut self, p: Pos2, anker: Align2, t: &str, s: Stil) -> Rect {
        self.text_in(p, anker, t, s, f32::INFINITY, 1)
    }
    /// Wie `text`, aber hoechstens `breite` breit und `zeilen` hoch, zu Langes endet mit „…“.
    pub fn text_in(&mut self, p: Pos2, anker: Align2, t: &str, s: Stil, breite: f32, zeilen: usize) -> Rect {
        let g = self.auftrag(t, s, breite, zeilen);
        let r = anker.anchor_size(p, g.size());
        if self.deckung > 0.003 {
            let f = c32(s.farbe);
            let mut ts = TextShape::new(r.min, g, f);
            ts.opacity_factor = self.deckung;
            self.strich(Shape::Text(ts));
        }
        r
    }
    /// Schon gesetzter Text, Farben stehen darin
    pub fn galley(&mut self, p: Pos2, g: Arc<Galley>) {
        let mut ts = TextShape::new(p, g, Color32::WHITE);
        ts.opacity_factor = self.deckung;
        self.strich(Shape::Text(ts));
    }
    /// Eine Zeile in fester Breite, etwa aus einer Datei
    pub fn fest(&mut self, p: Pos2, t: &str, g: f32, f: Farbe) {
        let g = self.ctx.fonts_mut(|x| x.layout_no_wrap(t.to_string(), egui::FontId::monospace(g), c32(f)));
        self.galley(pos2(p.x, p.y - g.size().y * 0.5), g);
    }
    pub fn links(&mut self, x: f32, y: f32, t: &str, s: Stil) -> Rect {
        self.text(pos2(x, y), Align2::LEFT_CENTER, t, s)
    }
    pub fn rechts(&mut self, x: f32, y: f32, t: &str, s: Stil) -> Rect {
        self.text(pos2(x, y), Align2::RIGHT_CENTER, t, s)
    }
    pub fn mittig(&mut self, x: f32, y: f32, t: &str, s: Stil) -> Rect {
        self.text(pos2(x, y), Align2::CENTER_CENTER, t, s)
    }
    /// Zahl, deren Ziffern rollen, wenn sie sich aendert. `wert` ist der gefederte Wert, `x` der linke Rand.
    pub fn rollzahl(&mut self, x: f32, y: f32, wert: f32, s: Stil) -> f32 {
        let ganz = wert.max(0.0);
        let stellen = if ganz >= 99.5 { 3 } else if ganz >= 9.5 { 2 } else { 1 };
        let hoehe = s.g * 1.18;
        let mut cx = x;
        for k in (0..stellen).rev() {
            let teil = 10f32.powi(k);
            // Hoehere Stellen drehen erst auf den letzten Metern mit
            let unten = ganz / teil;
            let mut z = unten.floor();
            let bruch = unten - z;
            let dreh = if k == 0 { bruch } else { ((ganz / teil * 10.0).rem_euclid(10.0) - 9.0).max(0.0) };
            let (d0, d1) = ((z as i32).rem_euclid(10), (z as i32 + 1).rem_euclid(10));
            z = dreh;
            let (a, b) = (d0.to_string(), d1.to_string());
            let (ba, bb) = (self.messen(&a, s).x, self.messen(&b, s).x);
            let br = ba + (bb - ba) * z;
            let feld = Rect::from_min_max(pos2(cx - 2.0, y - hoehe * 0.56), pos2(cx + br + 2.0, y + hoehe * 0.56));
            let s0 = self.geschnitten(feld);
            let s1 = self.mit(1.0 - (z * 1.15).min(1.0), vec2(0.0, -z * hoehe * 0.8));
            self.links(cx, y, &a, s);
            self.zurueck(s1);
            if z > 0.002 {
                self.mit((z * 1.15).min(1.0), vec2(0.0, (1.0 - z) * hoehe * 0.8));
                self.links(cx, y, &b, s);
            }
            self.zurueck(s0);
            cx += br;
        }
        cx - x
    }

    /// Fertige Formen von egui auf die jetzige Lage holen
    pub fn uebernehmen(&mut self, v: Vec<ClippedShape>) {
        self.striche[self.lage].extend(v);
    }

    // ---------- Symbole und Bilder ----------
    pub fn symbol(&mut self, name: &str, m: Pos2, g: f32, f: Farbe) {
        if self.deckung <= 0.003 {
            return;
        }
        let px = (g * self.ppp).round().max(8.0) as u32;
        let Some(id) = self.symbole.hole(&self.ctx, name, px) else { return };
        let r = Rect::from_center_size(m, Vec2::splat(px as f32 / self.ppp));
        // Auf ganze Pixel, sonst verschwimmen die feinen Striche
        let min = pos2((r.min.x * self.ppp).round() / self.ppp, (r.min.y * self.ppp).round() / self.ppp);
        let d = self.deckung;
        self.strich(Shape::image(id, Rect::from_min_size(min, r.size()), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), c32(mit(f, d))));
    }
    pub fn bild(&mut self, id: egui::TextureId, r: Rect, radius: f32, deckung: f32) {
        let d = self.deckung * deckung;
        if d <= 0.003 {
            return;
        }
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let s = egui::epaint::RectShape::filled(r, radius, c32([1.0, 1.0, 1.0, d])).with_texture(id, uv);
        self.strich(Shape::Rect(s));
    }
    /// Fuellt die Flaeche, ohne das Bild zu verzerren: Was uebersteht, wird abgeschnitten.
    /// `form`: Breite durch Hoehe des Bildes. `nah`: ueber 1 ein Stueck naeher dran.
    pub fn bild_fuellend(&mut self, id: egui::TextureId, form: f32, r: Rect, radius: f32, deckung: f32, nah: f32) {
        let d = self.deckung * deckung;
        if d <= 0.003 || !r.is_positive() {
            return;
        }
        let uv = Rect::from_center_size(pos2(0.5, 0.5), ausschnitt(r.size(), form) / nah.max(1.0));
        let s = egui::epaint::RectShape::filled(r, radius, c32([1.0, 1.0, 1.0, d])).with_texture(id, uv);
        self.strich(Shape::Rect(s));
    }
    /// Ein Mauszeiger fuer kleine Vorfuehrungen; `klick` von 0 bis 1 laesst einen Ring aufgehen
    pub fn zeiger(&mut self, p: Pos2, klick: f32) {
        let d = self.deckung;
        if klick > 0.0 && klick < 1.0 {
            self.strich(Shape::circle_stroke(p, 5.0 + 17.0 * klick, Stroke::new(2.0, Color32::WHITE.gamma_multiply(d * (1.0 - klick)))));
        }
        let e = |x: f32, y: f32| p + vec2(x, y);
        let (spitze, links, kerbe, rechts) = (e(0.0, 0.0), e(0.0, 18.0), e(4.6, 14.0), e(12.8, 13.0));
        let rand = Stroke::new(2.4, Color32::BLACK.gamma_multiply(0.55 * d));
        self.strich(Shape::closed_line(vec![spitze, links, kerbe, rechts], rand));
        for v in [vec![spitze, kerbe, links], vec![spitze, rechts, kerbe]] {
            self.strich(Shape::convex_polygon(v, Color32::WHITE.gamma_multiply(d), Stroke::NONE));
        }
    }
    /// Alles ausser dem Loch dunkler, um das Loch leuchtet ein Ring
    pub fn schleier(&mut self, r: Rect, loch: Rect, radius: f32, weich: f32, f: Farbe, ring: Farbe) {
        let (m, h) = (loch.center() + self.versatz, loch.size() * 0.5);
        self.form(r, 0.0, 10, 0.0, f, [m.x, m.y, h.x, h.y], ring, [radius.min(h.x).min(h.y), weich.max(0.5), 0.0, 1.0]);
    }
}
/// Welcher Teil eines Bildes (0..1) in eine Flaeche passt, ohne es zu verzerren
fn ausschnitt(g: Vec2, form: f32) -> Vec2 {
    let f = g.x / g.y / form;
    vec2(f.min(1.0), (1.0 / f).min(1.0))
}

fn begrenzt(r: Rect) -> Rect {
    Rect::from_min_max(r.min.max(pos2(-1e5, -1e5)), r.max.min(pos2(1e5, 1e5)))
}
