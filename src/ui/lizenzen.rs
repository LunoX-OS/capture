//! Die eigene Lizenz und was von anderen mit drinsteckt, samt Texten. Es liegt in der exe, denn sie wird allein weitergegeben.

use super::*;

const TEXT: &str = concat!(include_str!("../../res/lizenzen/lunox-capture.txt"), "\n\nLUNOX CAPTURE: GPL-3.0, Lutrix09\n\n", include_str!("../../LICENSE"));
/// Zeilen, die zusammen gesetzt werden
const STUECK: usize = 40;

impl App {
    pub fn lizenzen_auf(&mut self) {
        self.lizenzen = Some((self.zeit, 0.0, Vec::new()));
        self.roll.remove(&Id::unique("lizenz-text"));
        self.bew.unruhig = true;
    }
    /// Steht wie die Einfuehrung anstelle der Seiten
    pub(super) fn lizenzen_zeigen(&mut self, ui: &egui::Ui, r: Rect) {
        let Some((seit, mut breite, mut hoehen)) = self.lizenzen.take() else { return };
        let auf = if self.still() { 1.0 } else { sanft(anteil((self.zeit - seit) * self.bew.tempo as f64, 0.0, 0.28)) };
        self.bew.unruhig |= auf < 1.0;
        let m = self.z.mit(auf, vec2(0.0, 18.0 * (1.0 - auf)));
        self.z.glas(r, TAFEL_RADIUS, &Glas::default());
        let f = Rect::from_center_size(r.center(), vec2(900.0_f32.min(r.width() - 100.0), r.height() - 48.0));
        self.z.links(f.left(), f.top() + 14.0, "Lizenzen", stil(24.0, 660.0, kopf()));
        self.z.links(f.left(), f.top() + 42.0, "Lunox Capture: GPL-3.0, Lutrix09. Dazu freie Software und Schriften anderer, danke dafür. Alle Texte stehen hier.", stil(14.0, 440.0, t3()));
        let zu = self.rund(ui, Id::unique("lz-zu"), pos2(r.right() - 34.0, r.top() + 34.0), 36.0, "x", false);
        let q = f.with_min_y(f.top() + 68.0);
        self.z.mulde(q, 16.0, 3.0, tief(0.72));
        let q = q.shrink2(vec2(20.0, 16.0));
        // Alles auf einmal zu setzen kostet 25 ms je Bild. Also in Stuecken, und nur die, die zu sehen sind
        let zeilen: Vec<&str> = TEXT.lines().collect();
        let (ctx, b, farbe) = (self.z.ctx.clone(), q.width() - 14.0, c32(t2()));
        let setzen = |t: &[&str]| ctx.fonts_mut(|s| s.layout(t.join("\n"), egui::FontId::proportional(12.5), farbe, b));
        if breite != b {
            hoehen = zeilen.chunks(STUECK).map(|t| setzen(t).size().y).collect();
            breite = b;
        }
        let ab = self.blaettern(ui, Id::unique("lizenz-text"), q, hoehen.iter().sum());
        let alt = self.z.geschnitten(q);
        let mut y = q.top() - ab;
        for (t, h) in zeilen.chunks(STUECK).zip(&hoehen) {
            if y < q.bottom() && y + h > q.top() {
                self.z.galley(pos2(q.left(), y), setzen(t));
            }
            y += h;
        }
        self.z.zurueck(alt);
        self.z.zurueck(m);
        if zu || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.bew.unruhig = true;
        } else {
            self.lizenzen = Some((seit, breite, hoehen));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn jedes_paket_steht_in_der_liste() {
        let schloss = include_str!("../../Cargo.lock");
        assert!(["Lunox Capture enthält", "GNU GENERAL PUBLIC LICENSE\n                       Version 3", "Beyond The Innovation", "Geist Project Authors", "DotGothic16 Project Authors"].iter().all(|n| super::TEXT.contains(n)));
        // Steht eins hier und nicht dort, ist die Liste veraltet
        for n in ["egui", "wgpu", "winit", "windows", "resvg", "image", "arboard", "serde_json"] {
            let v = schloss.split(&format!("name = \"{n}\"\nversion = \"")).nth(1).and_then(|r| r.split('"').next()).unwrap();
            assert!(super::TEXT.contains(&format!("\n{n} | {v} |")), "{n} {v}");
        }
    }
}
