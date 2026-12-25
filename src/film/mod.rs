//! Clips ansehen, kuerzen, verdecken und neu ausgeben. Vorschau und fertige Datei kommen aus demselben `Bauer`: Was man sieht, kommt auch heraus.

pub mod ausgabe;
pub mod bauer;
pub mod lesen;
pub mod spieler;
pub mod vorschau;

pub const DECKEN_MAX: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Form {
    #[default]
    Original,
    /// 9:16, ein Ausschnitt fuellt das ganze Bild
    Ausschnitt,
    /// 9:16, das Bild ist ganz zu sehen, dahinter liegt es noch einmal gross und unscharf
    Ganz,
}
/// Eine verdeckte Stelle. Lage und Groesse als Anteil des Clips (0 bis 1), Zeiten in Sekunden des Clips.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Decke {
    pub r: [f32; 4],
    pub von: f64,
    pub bis: f64,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub von: f64,
    pub bis: f64,
    pub form: Form,
    /// Mitte des Ausschnitts als Anteil des Clips
    pub mitte: [f32; 2],
    /// 1: so viel wie moeglich zu sehen, darueber naeher dran
    pub nah: f32,
    pub decken: Vec<Decke>,
    /// 0 ist stumm, 1 wie aufgenommen
    pub laut: f32,
    /// Klein genug fuer Discord
    pub klein: bool,
}
impl Plan {
    pub fn neu(dauer: f64) -> Self {
        Self { von: 0.0, bis: dauer, form: Form::Original, mitte: [0.5; 2], nah: 1.0, decken: Vec::new(), laut: 1.0, klein: false }
    }
    /// Breite und Hoehe der fertigen Datei
    pub fn ziel(&self, quelle: (u32, u32)) -> (u32, u32) {
        let (b, h) = if self.form == Form::Original { (quelle.0.max(2) as f64, quelle.1.max(2) as f64) } else { (1080.0, 1920.0) };
        let k = if self.klein { (1280.0 / b.max(h)).min(1.0) } else { (4096.0 / b.max(h)).min(1.0) };
        let g = |w: f64| ((w * k / 2.0).round() as u32 * 2).max(64);
        (g(b), g(h))
    }
    /// Welches Stueck des Clips im ganzen fertigen Bild liegt: links, oben, Breite, Hoehe als Anteil des Clips. Ueber 1 bleibt oben und unten Platz.
    pub fn blick(&self, quelle: (u32, u32)) -> [f32; 4] {
        let q = quelle.0.max(1) as f32 / quelle.1.max(1) as f32;
        let z = 9.0 / 16.0;
        let nah = self.nah.clamp(1.0, 4.0);
        let (b, h) = match self.form {
            Form::Original => return [0.0, 0.0, 1.0, 1.0],
            Form::Ausschnitt if q > z => (z / q / nah, 1.0 / nah),
            Form::Ausschnitt => (1.0 / nah, q / z / nah),
            Form::Ganz => (1.0 / nah, q / z / nah),
        };
        // Am Rand des Clips ist Schluss. Passt er ganz hinein, liegt er in der Mitte.
        let lage = |m: f32, g: f32| if g >= 1.0 { 0.5 - g * 0.5 } else { (m - g * 0.5).clamp(0.0, 1.0 - g) };
        [lage(self.mitte[0], b), lage(self.mitte[1], h), b, h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groessen_und_ausschnitt() {
        let mut p = Plan::neu(10.0);
        assert_eq!((p.ziel((2560, 1440)), p.blick((2560, 1440))), ((2560, 1440), [0.0, 0.0, 1.0, 1.0]));
        p.klein = true;
        assert_eq!(p.ziel((2560, 1440)), (1280, 720));
        (p.klein, p.form) = (false, Form::Ausschnitt);
        assert_eq!(p.ziel((2560, 1440)), (1080, 1920));
        p.mitte = [0.0, 0.5];
        let b = p.blick((2560, 1440));
        // 9:16 aus 16:9: 810 von 2560 Punkten, ganz links
        assert!(b[0] == 0.0 && (b[2] - 810.0 / 2560.0).abs() < 1e-4 && b[3] == 1.0, "{b:?}");
        p.form = Form::Ganz;
        let b = p.blick((2560, 1440));
        assert!(b[2] == 1.0 && b[3] > 3.1 && (b[1] + b[3] * 0.5 - 0.5).abs() < 1e-5, "{b:?}");
        // Hochkant aufgenommen passt genau
        p.form = Form::Ausschnitt;
        assert_eq!(p.blick((1080, 1920)), [0.0, 0.0, 1.0, 1.0]);
    }
}
