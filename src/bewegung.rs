//! Bewegung: Federn und Kurven. Jeder bewegte Wert hat einen Namen und behaelt seinen Schwung.

use egui::Id;
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Feder {
    x: f32,
    v: f32,
    bild: u64,
}

pub struct Bewegung {
    pub zeit: f64,
    pub dt: f32,
    /// 1 normal, groesser schneller
    pub tempo: f32,
    /// In diesem Bild hat sich noch etwas bewegt: gleich das naechste zeichnen
    pub unruhig: bool,
    bild: u64,
    federn: HashMap<Id, Feder>,
}

impl Default for Bewegung {
    fn default() -> Self {
        Self { zeit: 0.0, dt: 0.0, tempo: 1.0, unruhig: false, bild: 0, federn: HashMap::new() }
    }
}

impl Bewegung {
    pub fn beginne(&mut self, zeit: f64) {
        self.dt = if self.bild == 0 { 0.0 } else { (zeit - self.zeit).clamp(0.0, 0.1) as f32 * self.tempo };
        self.zeit = zeit;
        self.unruhig = false;
        self.bild += 1;
        // Was laenger nicht gezeichnet wurde, faengt beim naechsten Mal neu an
        if self.bild % 600 == 0 {
            let b = self.bild;
            self.federn.retain(|_, f| b - f.bild < 1200);
        }
    }

    /// Feder mit Schwingungen je Sekunde und Daempfung (1 = ohne Ueberschwingen).
    /// `von`: Startwert beim ersten Mal.
    pub fn feder_von(&mut self, id: Id, von: f32, ziel: f32, hz: f32, daempfung: f32) -> f32 {
        let (dt, bild) = (self.dt, self.bild);
        let f = self.federn.entry(id).or_insert(Feder { x: von, v: 0.0, bild });
        let w = hz * std::f32::consts::TAU;
        let d = f.x - ziel;
        let (x, v) = if daempfung >= 0.999 {
            let e = (-w * dt).exp();
            let c = f.v + w * d;
            ((d + c * dt) * e, (f.v - w * c * dt) * e)
        } else {
            let wd = w * (1.0 - daempfung * daempfung).sqrt();
            let e = (-daempfung * w * dt).exp();
            let (s, c) = (wd * dt).sin_cos();
            let b = (f.v + daempfung * w * d) / wd;
            let x = e * (d * c + b * s);
            (x, e * ((b * wd - daempfung * w * d) * c - (d * wd + daempfung * w * b) * s))
        };
        f.x = ziel + x;
        f.v = v;
        f.bild = bild;
        let mass = ziel.abs().max(von.abs()).max(1.0);
        if x.abs() < mass * 0.0006 && v.abs() < mass * 0.004 {
            f.x = ziel;
            f.v = 0.0;
        } else {
            self.unruhig = true;
        }
        f.x
    }
    pub fn feder(&mut self, id: Id, ziel: f32, hz: f32, daempfung: f32) -> f32 {
        self.feder_von(id, ziel, ziel, hz, daempfung)
    }
    /// Von Hand bewegt: von hier aus geht es weiter.
    pub fn setzen(&mut self, id: Id, x: f32) {
        if let Some(f) = self.federn.get_mut(&id) {
            (f.x, f.v) = (x, 0.0);
        }
    }
    /// Ruhiger Uebergang, z. B. fuer Zeiger-Hervorhebung.
    pub fn weich(&mut self, id: Id, an: bool, dauer: f32) -> f32 {
        let z = if an { 1.0 } else { 0.0 };
        self.feder_von(id, 0.0, z, 0.9 / dauer.max(0.02), 1.0)
    }
}

impl Bewegung {
    /// Zahl zu einem Messwert: zaehlt beim ersten Erscheinen hoch, danach steht sofort der neue Wert da.
    /// Ein Zeiger darf nachfedern, eine Zahl nicht: sie zeigte sonst kurz 12, 9 und wieder 12 Prozent.
    pub fn zahl(&mut self, id: Id, wert: f32) -> f32 {
        wert * self.weich(id.with("zahl"), true, 0.55)
    }
}

/// Kurve wie cubic-bezier() in CSS.
pub fn bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let f = |u: f32, a: f32, b: f32| 3.0 * (1.0 - u) * (1.0 - u) * u * a + 3.0 * (1.0 - u) * u * u * b + u * u * u;
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..22 {
        let m = (lo + hi) * 0.5;
        if f(m, x1, x2) < t {
            lo = m;
        } else {
            hi = m;
        }
    }
    f((lo + hi) * 0.5, y1, y2)
}
/// Die Flugkurve der Kacheln.
pub fn flugkurve(t: f32) -> f32 {
    bezier(t, 0.2, 0.8, 0.25, 1.0)
}
pub fn anteil(t: f64, ab: f64, dauer: f64) -> f32 {
    ((t - ab) / dauer).clamp(0.0, 1.0) as f32
}
pub fn sanft(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod test {
    use super::*;

    /// Nach dem ersten Hochzaehlen zeigt eine Zahl nur noch gemessene Werte, nie etwas dazwischen
    #[test]
    fn zahl_flackert_nicht() {
        let mut b = Bewegung::default();
        let id = Id::unique("z");
        let mut vorher = 0.0;
        for i in 0..240 {
            b.beginne(i as f64 / 120.0);
            let z = b.zahl(id, 40.0);
            assert!(z >= vorher && z <= 40.0);
            vorher = z;
        }
        assert_eq!(vorher, 40.0);
        for i in 240..400 {
            b.beginne(i as f64 / 120.0);
            assert_eq!(b.zahl(id, 12.0), 12.0);
        }
    }
    #[test]
    fn feder_kommt_an() {
        let mut b = Bewegung::default();
        let id = Id::unique("x");
        b.beginne(0.0);
        b.feder_von(id, 0.0, 10.0, 2.0, 0.6);
        let mut hoechstens = 0.0f32;
        for i in 1..400 {
            b.beginne(i as f64 / 120.0);
            hoechstens = hoechstens.max(b.feder(id, 10.0, 2.0, 0.6));
        }
        assert_eq!(b.feder(id, 10.0, 2.0, 0.6), 10.0);
        assert!(!b.unruhig);
        assert!(hoechstens > 10.3 && hoechstens < 11.5, "Schwung {hoechstens}");
    }

    #[test]
    fn feder_haengt_nicht_von_der_bildrate_ab() {
        let lauf = |hz: f64| {
            let mut b = Bewegung::default();
            let id = Id::unique("y");
            b.beginne(0.0);
            b.feder_von(id, 0.0, 1.0, 1.5, 0.7);
            let mut x = 0.0;
            for i in 1..=(hz * 0.5) as i32 {
                b.beginne(i as f64 / hz);
                x = b.feder(id, 1.0, 1.5, 0.7);
            }
            x
        };
        assert!((lauf(60.0) - lauf(240.0)).abs() < 0.004);
    }

    #[test]
    fn kurve_wie_in_css() {
        assert_eq!(flugkurve(0.0), 0.0);
        assert_eq!(flugkurve(1.0), 1.0);
        assert!(flugkurve(0.3) > 0.75);
        assert!((bezier(0.5, 0.0, 0.0, 1.0, 1.0) - 0.5).abs() < 0.01);
    }
}
