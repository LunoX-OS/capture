//! Kurze Einfuehrung beim ersten Start: hoechstens drei Blaetter, jederzeit zu ueberspringen.
//! Sie steht anstelle der Seiten, damit darunter nichts mitklickt.

use super::*;

impl App {
    /// Beim ersten Start und aus den Einstellungen heraus
    pub fn einfuehrung_auf(&mut self, blatt: usize) {
        self.einfuehrung = Some((self.zeit, blatt));
        self.filter_seit = self.zeit;
        self.bew.unruhig = true;
    }
    /// Was Lunox OS schon gefragt hat, fragt hier niemand noch einmal
    fn einfuehrung_blaetter(&self) -> &'static [usize] {
        if self.gemeinsam.as_ref().is_some_and(|g| g.einrichtung().fertig) { &[0, 2] } else { &[0, 1, 2] }
    }
    pub(super) fn einfuehrung_zeigen(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let Some((seit, n)) = self.einfuehrung else { return };
        let blaetter = self.einfuehrung_blaetter();
        let n = n.min(blaetter.len() - 1);
        let auf = sanft(anteil(t0.min(if self.still() { 9.0 } else { self.zeit - seit }), 0.05, 0.45));
        let m = self.z.mit(auf, vec2(0.0, 26.0 * (1.0 - auf)));
        self.z.glas(r, TAFEL_RADIUS, &Glas::default());
        // Nicht breiter, als man bequem liest
        let f = Rect::from_center_size(r.center(), vec2(720.0_f32.min(r.width() - 60.0), 590.0_f32.min(r.height() - 40.0)));
        self.logo_malen(Rect::from_min_size(f.min, Vec2::splat(56.0)));
        let titel = ["Willkommen bei Lunox Capture", "So soll es aussehen", "Gut zu wissen"][blaetter[n]];
        let satz = ["Clips, Aufnahmen und Screenshots, von denen dein Spiel kaum etwas merkt.", "Alles wirkt sofort und lässt sich jederzeit ändern.", "Danach kann es losgehen."][blaetter[n]];
        self.z.links(f.left() + 76.0, f.top() + 17.0, titel, stil(24.0, 660.0, kopf()));
        self.z.links(f.left() + 76.0, f.top() + 43.0, satz, stil(14.0, 440.0, t3()));
        let mut zu = self.rund(ui, Id::unique("ef-zu"), pos2(r.right() - 34.0, r.top() + 34.0), 36.0, "x", false);
        let q = Rect::from_min_max(pos2(f.left(), f.top() + 84.0), pos2(f.right(), f.bottom() - 64.0));
        let k = sanft(anteil((self.zeit - self.filter_seit) * self.bew.tempo as f64, 0.0, 0.28));
        self.bew.unruhig |= k < 1.0;
        let m2 = self.z.mit(k, vec2(16.0 * (1.0 - k), 0.0));
        match blaetter[n] {
            0 => self.ef_tasten(q),
            1 => {
                let vorher = self.look.clone();
                self.d_ansicht(ui, q.with_max_y(q.top() + 300.0_f32.min(q.height())));
                self.look_gezogen(vorher);
            }
            _ => self.ef_wissen(ui, q),
        }
        self.z.zurueck(m2);
        // Unten: wo man ist, zurueck und weiter
        let y = f.bottom() - 22.0;
        for i in 0..blaetter.len() {
            self.z.led(pos2(f.left() + 8.0 + i as f32 * 20.0, y), 3.6, funke(), if i == n { 1.0 } else { 0.0 });
        }
        let letztes = n + 1 == blaetter.len();
        let taste = |k| ui.input(|i| i.key_pressed(k));
        let mut neu = n;
        if self.pille(ui, Id::unique("ef-weiter"), Rect::from_min_size(pos2(f.right() - 144.0, y - 20.0), vec2(144.0, 40.0)), None, if letztes { "Los geht's" } else { "Weiter" }, true, 14.5) || taste(egui::Key::Enter) {
            if letztes { zu = true } else { neu += 1 }
        }
        if n > 0 && self.pille(ui, Id::unique("ef-zurueck"), Rect::from_min_size(pos2(f.right() - 264.0, y - 20.0), vec2(108.0, 40.0)), None, "Zurück", false, 14.0) {
            neu -= 1;
        }
        self.z.zurueck(m);
        if neu != n {
            self.filter_seit = self.zeit;
        }
        if zu || taste(egui::Key::Escape) {
            self.einfuehrung = None;
            self.eigene.begruesst = true;
            // Die Seiten kommen herein wie beim Start
            self.beginn = Some(self.zeit);
            self.bew.unruhig = true;
        } else {
            self.einfuehrung = Some((seit, neu));
        }
    }
    /// Zeile mit Symbol, Name und Satz. `rechts` bleibt frei
    fn ef_zeile(&mut self, q: Rect, symbol: &str, name: &str, satz: &str, rechts: f32) {
        self.z.linie(q.left_top(), q.right_top(), 1.0, fein(0.07));
        let c = pos2(q.left() + 24.0, q.center().y);
        self.z.mulde(Rect::from_center_size(c, Vec2::splat(46.0)), 14.0, 3.0, tief(0.62));
        self.z.symbol(symbol, c, 22.0, glut());
        let (s, b) = (stil(13.0, 440.0, t2()), q.width() - 86.0 - rechts);
        let y = q.center().y - if self.z.messen(satz, s).x > b { 20.0 } else { 11.0 };
        self.z.links(q.left() + 66.0, y, name, stil(15.5, 620.0, t1()));
        self.z.text_in(pos2(q.left() + 66.0, y + 13.0), Align2::LEFT_TOP, satz, s, b, 2);
    }
    fn ef_tasten(&mut self, q: Rect) {
        let e = self.e.clone();
        let h = q.height() / 4.0;
        for (i, (symbol, name, satz, taste)) in [
            ("sichern", "Clip speichern", format!("Im Spiel merkt sich Lunox Capture die letzten {} Sekunden. Ein Tastendruck macht daraus einen Clip.", e.sekunden), e.taste_clip),
            ("punkt", "Aufnahme an und aus", "Nimmt auf, bis du noch einmal drückst. Das geht auch ohne Spiel.".into(), e.taste_aufnahme),
            ("kamera", "Screenshot vom Bereich", "Ziehen, markieren, Namen verdecken und gleich in Discord einfügen.".into(), e.taste_bereich),
            ("bild", "Screenshot vom Bildschirm", "Sofort, ohne Auswahl.".into(), e.taste_schirm),
        ].into_iter().enumerate() {
            let z = Rect::from_min_size(pos2(q.left(), q.top() + i as f32 * h), vec2(q.width(), h));
            let belegt = self.drueben.stand.belegt.contains(&taste);
            let satz = if belegt { "Diese Taste hat schon ein anderes Programm. Unter Einstellungen, Tasten nimmst du eine andere.".into() } else { satz };
            let b = if taste.is_empty() { 40.0 } else { self.tastenbreite(&taste) };
            self.ef_zeile(z, symbol, name, &satz, b);
            if taste.is_empty() {
                self.z.rechts(z.right(), z.center().y, "Aus", stil(14.0, 520.0, t3()));
            } else {
                self.tastenbild(z.right() - b, z.center().y, &taste);
            }
        }
    }
    fn ef_wissen(&mut self, ui: &egui::Ui, q: Rect) {
        let h = q.height() / 5.0;
        let z = |i: usize| Rect::from_min_size(pos2(q.left(), q.top() + i as f32 * h), vec2(q.width(), h));
        self.ef_zeile(z(0), "einstellungen7", "Mit Windows starten", "Dann sind Tasten und Clips immer bereit, ohne dass sich ein Fenster öffnet.", 60.0);
        self.e.autostart ^= self.schalter(ui, Id::unique("ef-autostart"), pos2(q.right() - 26.0, z(0).center().y), self.e.autostart);
        self.ef_zeile(z(1), "uhr7", "Läuft neben der Uhr weiter", "Auch wenn du dieses Fenster schließt. Ganz beenden: Rechtsklick auf das Symbol unten rechts.", 0.0);
        let ort = format!("Alles bleibt auf deinem PC, nichts wird hochgeladen. Es liegt in {}", self.e.ablage().display());
        self.ef_zeile(z(2), "ordner", "Deine Clips gehören dir", &ort, 0.0);
        self.ef_zeile(z(3), "ton", "Was zu hören ist", "Zuerst nur das Spiel. Discord, Musik und Mikrofon schaltest du unter Einstellungen, Aufnahme dazu.", 0.0);
        self.ef_zeile(z(4), "quer", "Vollbild", "F11 macht dieses Fenster so groß wie den Bildschirm. Noch einmal F11, und es ist wieder wie vorher.", 0.0);
    }
}
