//! Einstellungen: Aufnahme, Screenshots, Tasten, der Look und das Programm selbst.

use super::*;
use crate::schnippen;
use crate::tasten::Taste as Kuerzel;

pub(super) const REITER: [&str; 7] = ["Aufnahme", "Screenshots", "Tasten", "Look", "Hintergrund", "Feinheiten", "Programm"];
const ZEILE: f32 = 54.0;
const HOEHEN: [u32; 4] = [0, 1440, 1080, 720];
const BILDER: [u32; 3] = [30, 60, 120];
const TOENE: [&str; 3] = ["spiel", "alles", "aus"];
const TASTEN: [(&str, &str); 4] = [
    ("Clip speichern", "Sichert die letzten Sekunden aus dem Spiel"),
    ("Aufnahme an und aus", "Nimmt auf, bis du noch einmal drückst"),
    ("Screenshot vom Bereich", "Ziehen, markieren, verdecken"),
    ("Screenshot vom Bildschirm", "Sofort, ohne Auswahl"),
];

#[derive(Default)]
pub(super) struct Seite {
    pub reiter: usize,
    /// Fuer diese Zeile wird gerade eine neue Taste gedrueckt, seit wann
    kuerzel: Option<(usize, f64)>,
    /// Warum die letzte nicht ging, und bei welcher Zeile
    einwand: Option<(usize, String)>,
    /// Offene Liste laufender Programme: fuer „immer“ (0) oder „nie“ (1)
    suche: Option<(usize, Vec<String>)>,
    ordner: Option<Receiver<Option<PathBuf>>>,
    /// Win+Umschalt+S: wann nachgesehen, angemeldet, in Windows ausgewaehlt
    schnippen: Option<(f64, bool, bool)>,
}

fn feld_von(e: &mut Einstellungen, i: usize) -> &mut String {
    [&mut e.taste_clip, &mut e.taste_aufnahme, &mut e.taste_bereich, &mut e.taste_schirm].into_iter().nth(i).unwrap()
}
impl App {
    pub(super) fn einstellungen(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        let mut y = r.top() + 32.0;
        let k = self.auftritt(t0, 0);
        let m = self.z.mit(k, Vec2::ZERO);
        let (neu, links) = self.auswahl(ui, "reiter", r.right() - 16.0, y, &REITER, self.seite.reiter);
        if links > r.left() + 150.0 {
            self.z.links(r.left() + 20.0, y, "Einstellungen", stil(21.0, 660.0, kopf()));
        }
        self.z.linie(pos2(r.left() + 14.0, r.top() + 62.0), pos2(r.right() - 14.0, r.top() + 62.0), 1.0, fein(0.08));
        self.z.zurueck(m);
        if let Some(n) = neu {
            self.kuerzel_schluss();
            self.seite = Seite { reiter: n, ordner: self.seite.ordner.take(), ..Default::default() };
            self.filter_seit = self.zeit;
        }
        self.kuerzel_pflegen(ui);
        if let Some(o) = self.seite.ordner.as_ref().and_then(|r| r.try_recv().ok()) {
            self.seite.ordner = None;
            if let Some(o) = o {
                self.e.ordner = o.to_string_lossy().into_owned();
            }
        }
        let feld = Rect::from_min_max(pos2(r.left() + 16.0, r.top() + 63.0), pos2(r.right() - 16.0, r.bottom() - 1.0));
        let reiter = self.seite.reiter;
        if (3..=5).contains(&reiter) {
            return self.design(ui, feld, t0, reiter - 3);
        }
        let id = Id::unique(("einstellungen", reiter));
        let hoch = self.roll.get(&id.with("hoch")).copied().unwrap_or(0.0);
        let ab = self.blaettern(ui, id, feld, hoch);
        let schnitt = self.z.geschnitten(feld.expand2(vec2(8.0, 0.0)));
        y = feld.top() - ab;
        let anfang = y;
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 14.0 * (1.0 - k)));
        let mut e = self.e.clone();
        match reiter {
            0 => self.s_aufnahme(ui, feld, &mut y, &mut e),
            1 => self.s_bilder(ui, feld, &mut y, &mut e),
            2 => self.s_tasten(ui, feld, &mut y, &mut e),
            _ => self.s_programm(ui, feld, &mut y, &mut e),
        }
        self.e = e;
        self.z.zurueck(m);
        self.z.zurueck(schnitt);
        // Wie hoch die Seite ist, weiss erst, wer sie gemalt hat
        self.roll.insert(id.with("hoch"), y - anfang + 16.0);
    }
    fn s_titel(&mut self, feld: Rect, y: &mut f32, text: &str) {
        self.z.links(feld.left() + 8.0, *y + 30.0, text, stil(15.0, 640.0, kopf()));
        *y += 50.0;
    }
    fn s_zeile(&mut self, feld: Rect, y: &mut f32, name: &str, satz: &str) -> Rect {
        let q = Rect::from_min_size(pos2(feld.left(), *y), vec2(feld.width(), ZEILE));
        self.posten(q, name, satz);
        *y += ZEILE;
        q
    }
    fn s_schalter(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, name: &'static str, satz: &str, an: &mut bool) {
        let q = self.s_zeile(feld, y, name, satz);
        *an ^= self.schalter(ui, Id::unique(("s", name)), pos2(q.right() - 26.0, q.center().y), *an);
    }
    fn s_wahl(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, name: &'static str, satz: &str, texte: &[&str], wahl: usize) -> usize {
        let q = self.s_zeile(feld, y, name, satz);
        self.auswahl(ui, name, q.right() - 4.0, q.center().y, texte, wahl).0.unwrap_or(wahl)
    }

    fn s_aufnahme(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, e: &mut Einstellungen) {
        self.s_titel(feld, y, "Clips");
        self.s_schalter(ui, feld, y, "Letzte Sekunden merken", "Läuft nur, solange du ein Spiel vorne hast", &mut e.vorrat);
        let q = self.s_zeile(feld, y, "Länge eines Clips", "So viele Sekunden vor dem Tastendruck");
        e.sekunden = self.regler(ui, Id::unique("sekunden"), q, 10.0, 120.0, e.sekunden as f32, 30.0).round() as u32;

        self.s_titel(feld, y, "Bild und Ton");
        e.hoehe = HOEHEN[self.s_wahl(ui, feld, y, "Auflösung", "Kleiner spart Platz, nie wird vergrößert", &["Wie das Spiel", "1440p", "1080p", "720p"], HOEHEN.iter().position(|h| *h == e.hoehe).unwrap_or(0))];
        e.fps = BILDER[self.s_wahl(ui, feld, y, "Bilder pro Sekunde", "60 reicht für TikTok, YouTube und Discord", &["30", "60", "120"], BILDER.iter().position(|f| *f == e.fps).unwrap_or(1))];
        e.guete = self.s_wahl(ui, feld, y, "Qualität", "Mehr Qualität macht größere Dateien, nicht weniger FPS", &["Klein", "Gut", "Sehr gut"], e.guete as usize) as u32;
        e.ton = TOENE[self.s_wahl(ui, feld, y, "Ton", "Nur Spiel lässt Discord und Musik weg", &["Nur Spiel", "Alles", "Aus"], TOENE.iter().position(|t| *t == e.ton).unwrap_or(0))].into();
        self.s_schalter(ui, feld, y, "Mikrofon", "Deine Stimme kommt mit in den Clip", &mut e.mikro);
        self.s_schalter(ui, feld, y, "Mauszeiger", "Ist im Clip zu sehen", &mut e.zeiger);

        self.s_titel(feld, y, "Ablage");
        let ort = e.ablage().display().to_string();
        let q = self.s_zeile(feld, y, "Ordner", &ort);
        let a = Rect::from_min_size(pos2(q.right() - 104.0, q.center().y - 17.0), vec2(100.0, 34.0));
        if self.pille(ui, Id::unique("ordner-auf"), a, None, "Öffnen", false, 13.0) && !self.stumm {
            griff::oeffnen(&e.ablage());
        }
        if self.pille(ui, Id::unique("ordner-neu"), a.translate(vec2(-108.0, 0.0)), None, "Ändern", false, 13.0) && !self.stumm && self.seite.ordner.is_none() {
            let (tx, rx) = channel();
            let (h, ab, w) = (self.griff, e.ablage(), self.wecken.clone());
            std::thread::spawn(move || {
                let _ = tx.send(griff::ordner_waehlen(h, &ab));
                w();
            });
            self.seite.ordner = Some(rx);
        }

        self.s_titel(feld, y, "Spiele");
        for (nr, (name, satz)) in [("Auch als Spiel behandeln", "Für Spiele, die nicht von selbst erkannt werden"), ("Nie aufnehmen", "Diese Programme gelten nie als Spiel")].into_iter().enumerate() {
            self.s_programme(ui, feld, y, nr, name, satz, e);
        }
    }
    fn s_programme(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, nr: usize, name: &str, satz: &str, e: &mut Einstellungen) {
        let q = self.s_zeile(feld, y, name, satz);
        let offen = self.seite.suche.as_ref().is_some_and(|s| s.0 == nr);
        let k = Rect::from_min_size(pos2(q.right() - 134.0, q.center().y - 17.0), vec2(130.0, 34.0));
        if self.pille(ui, Id::unique(("programm-dazu", nr)), k, Some(if offen { "x" } else { "plus" }), if offen { "Schließen" } else { "Hinzufügen" }, false, 13.0) {
            self.seite.suche = if offen { None } else { Some((nr, if self.stumm { Vec::new() } else { crate::spiel::programme() })) };
        }
        let liste = if nr == 0 { e.spiele.clone() } else { e.keine_spiele.clone() };
        // Eingetragene mit Kreuz, darunter was gerade laeuft mit Plus
        let laufend: Vec<String> = self.seite.suche.as_ref().filter(|_| offen).map(|s| s.1.iter().filter(|p| !liste.iter().any(|l| l.eq_ignore_ascii_case(p))).cloned().collect()).unwrap_or_default();
        for (dazu, namen) in [(false, liste), (true, laufend)] {
            if dazu && offen {
                let t = if namen.is_empty() { "Gerade läuft kein anderes Programm mit Fenster. Starte das Spiel und öffne die Liste noch einmal." } else { "Läuft gerade, anklicken fügt es hinzu:" };
                self.z.links(feld.left() + 8.0, *y + 12.0, t, stil(12.5, 440.0, t3()));
                *y += 28.0;
            }
            if namen.is_empty() {
                continue;
            }
            let mut x = feld.left() + 8.0;
            for n in &namen {
                let b = self.z.messen(n, stil(13.0, 520.0, t1())).x + 44.0;
                if x + b > feld.right() - 8.0 {
                    x = feld.left() + 8.0;
                    *y += 38.0;
                }
                if self.pille(ui, Id::unique(("programm", nr, dazu, n)), Rect::from_min_size(pos2(x, *y), vec2(b, 32.0)), Some(if dazu { "plus" } else { "x" }), n, false, 13.0) {
                    let l = if nr == 0 { &mut e.spiele } else { &mut e.keine_spiele };
                    if dazu { l.push(n.clone()) } else { l.retain(|p| p != n) }
                    if dazu {
                        let anderes = if nr == 0 { &mut e.keine_spiele } else { &mut e.spiele };
                        anderes.retain(|p| !p.eq_ignore_ascii_case(n));
                    }
                }
                x += b + 8.0;
            }
            *y += 44.0;
        }
    }
    fn s_bilder(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, e: &mut Einstellungen) {
        self.s_titel(feld, y, "Nach dem Screenshot");
        self.s_schalter(ui, feld, y, "In die Zwischenablage", "Mit Strg+V gleich in Discord oder WhatsApp einfügen", &mut e.bild_kopieren);
        self.s_schalter(ui, feld, y, "Als Datei speichern", "Liegt dann hier unter Screenshots", &mut e.bild_speichern);
        // Ohne beides waere das Bild einfach weg
        if !e.bild_kopieren && !e.bild_speichern {
            if self.e.bild_kopieren { e.bild_speichern = true } else { e.bild_kopieren = true }
        }
        self.s_schalter(ui, feld, y, "Sofort fertig", "Nach dem Ziehen ohne Markieren und Verdecken", &mut e.bild_sofort);
    }
    fn s_tasten(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, e: &mut Einstellungen) {
        self.s_titel(feld, y, "Tasten im Spiel und überall sonst");
        for (i, (name, satz)) in TASTEN.into_iter().enumerate() {
            let jetzt = feld_von(e, i).clone();
            let nimmt = self.seite.kuerzel.is_some_and(|k| k.0 == i);
            let belegt = !jetzt.is_empty() && self.drueben.stand.belegt.contains(&jetzt);
            let einwand = self.seite.einwand.as_ref().filter(|w| w.0 == i).map(|w| w.1.clone());
            let satz = einwand.clone().unwrap_or(if belegt { "Hat schon ein anderes Programm, nimm eine andere".into() } else { satz.to_string() });
            let q = Rect::from_min_size(pos2(feld.left(), *y), vec2(feld.width(), 62.0));
            self.posten(q, name, "");
            *y += 62.0;
            self.z.text_in(pos2(q.left() + 8.0, q.center().y + 18.0), Align2::LEFT_CENTER, &satz, stil(12.0, 440.0, if belegt || einwand.is_some() { warnung() } else { t3() }), q.width() * 0.6, 1);
            let m = q.center().y;
            let knopf = Rect::from_min_size(pos2(q.right() - 104.0, m - 17.0), vec2(100.0, 34.0));
            if self.pille(ui, Id::unique(("kuerzel", i)), knopf, None, if nimmt { "Abbrechen" } else { "Ändern" }, nimmt, 13.0) {
                if nimmt {
                    self.kuerzel_schluss();
                } else {
                    self.kuerzel_schluss();
                    self.seite.kuerzel = Some((i, self.zeit));
                    self.seite.einwand = None;
                    self.kuerzel_melden(Befehl::TastenAus);
                }
            }
            let x = knopf.left() - 16.0;
            if nimmt {
                let an = if self.still() { 1.0 } else { (self.zeit * 5.0).sin() as f32 * 0.2 + 0.8 };
                self.z.rechts(x, m, "Drück jetzt die Tasten …", stil(14.0, 580.0, mit(wichtig(), an)));
            } else if jetzt.is_empty() {
                self.z.rechts(x, m, "Aus", stil(14.0, 520.0, t3()));
            } else {
                if self.zeichen(ui, Id::unique(("kuerzel-weg", i)), pos2(x - 8.0, m), "x", 13.0) {
                    feld_von(e, i).clear();
                }
                let b = self.tastenbreite(&jetzt);
                self.tastenbild(x - 34.0 - b, m, &jetzt);
            }
        }
        *y += 14.0;
        self.z.text_in(pos2(feld.left() + 8.0, *y), Align2::LEFT_TOP, "Das Kreuz schaltet eine Taste aus. Escape bricht das Aufnehmen einer neuen Taste ab.", stil(12.5, 440.0, t3()), feld.width() - 16.0, 2);
        *y += 30.0;
        self.s_schnippen(ui, feld, y);
    }
    fn s_schnippen(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32) {
        let (seit, mut an, mut gewaehlt) = self.seite.schnippen.unwrap_or((-9.0, false, false));
        if !self.stumm && self.zeit - seit > 1.0 {
            (an, gewaehlt) = schnippen::stand();
            self.seite.schnippen = Some((self.zeit, an, gewaehlt));
        }
        self.s_titel(feld, y, "Taste von Windows");
        let satz = match (an, gewaehlt) {
            (false, _) => "Öffnet Lunox Capture statt des Snipping Tools",
            (_, false) => "Gleich fertig, die Auswahl in Windows fehlt noch",
            _ => "Öffnet Lunox Capture. Video und Text bleiben beim Snipping Tool",
        };
        let vorher = an;
        self.s_schalter(ui, feld, y, "Win + Umschalt + S", satz, &mut an);
        if an != vorher {
            match if self.stumm { Ok(()) } else { schnippen::setzen(an) } {
                Ok(()) => {
                    if an && !self.stumm {
                        schnippen::waehlen();
                    } else if gewaehlt {
                        self.hinweisen("Windows fragt vielleicht einmal, womit es ab jetzt Screenshots macht.");
                    }
                    self.seite.schnippen = Some((self.zeit, an, false));
                }
                Err(e) => self.hinweisen(&e),
            }
        }
        if vorher && !gewaehlt {
            let q = self.s_zeile(feld, y, "In Windows auswählen", "Dort „MS-SCREENCLIP“ anklicken und Lunox Capture nehmen");
            let k = Rect::from_min_size(pos2(q.right() - 104.0, q.center().y - 17.0), vec2(100.0, 34.0));
            if self.pille(ui, Id::unique("schnippen"), k, None, "Öffnen", false, 13.0) && !self.stumm {
                schnippen::waehlen();
            }
        }
    }
    fn s_programm(&mut self, ui: &egui::Ui, feld: Rect, y: &mut f32, e: &mut Einstellungen) {
        self.s_titel(feld, y, "Verhalten");
        let satz = if self.gesperrt { "Im Task-Manager ausgeschaltet. Hier einmal aus und wieder an hilft." } else { "Dann sind Tasten und Clips immer bereit, ohne Fenster" };
        self.s_schalter(ui, feld, y, "Mit Windows starten", satz, &mut e.autostart);
        self.s_schalter(ui, feld, y, "Hinweis nach dem Speichern", "Klein unten rechts, nie im Clip zu sehen", &mut e.hinweis);
        self.s_schalter(ui, feld, y, "Ton nach dem Speichern", "Leise, damit du es im Spiel hörst", &mut e.klang);
        let q = self.s_zeile(feld, y, "Tastenklänge im Fenster", "Ein leises Klicken bei jedem Knopf. 0 ist aus.");
        self.eigene.klang = self.regler(ui, Id::unique("klang"), q, 0.0, 100.0, self.eigene.klang, 0.0).round();
        if self.arbeit.installiert {
            let mut an = self.eigene.nachsehen;
            self.s_schalter(ui, feld, y, "Von selbst nach neuen Versionen sehen", "Fragt höchstens einmal am Tag bei GitHub, sonst geht nichts ins Netz", &mut an);
            self.eigene.nachsehen = an;
        }
        let q = self.s_zeile(feld, y, "Einführung", "Die wichtigsten Tasten und was man wissen sollte");
        let k = Rect::from_min_size(pos2(q.right() - 104.0, q.center().y - 17.0), vec2(100.0, 34.0));
        if self.pille(ui, Id::unique("einfuehrung"), k, None, "Ansehen", false, 13.0) {
            self.einfuehrung_auf(0);
        }
        let q = self.s_zeile(feld, y, "Lizenzen", "Freie Software und Schriften, die hier mit drinstecken");
        let k = Rect::from_min_size(pos2(q.right() - 104.0, q.center().y - 17.0), vec2(100.0, 34.0));
        if self.pille(ui, Id::unique("lizenzen"), k, None, "Ansehen", false, 13.0) {
            self.lizenzen_auf();
        }
        self.s_titel(feld, y, "Beenden");
        let q = self.s_zeile(feld, y, "Alles beenden", "Schaltet auch Tasten und Clip-Speicher aus, bis du neu startest");
        let k = Rect::from_min_size(pos2(q.right() - 104.0, q.center().y - 17.0), vec2(100.0, 34.0));
        if self.pille(ui, Id::unique("alles-aus"), k, None, "Beenden", false, 13.0) && !self.stumm {
            dienst::rufen(Befehl::Ende);
            self.wuensche.push(Wunsch::Zu);
        }
    }

    // ---------- Neue Taste aufnehmen ----------
    pub(super) fn nimmt_tasten(&self) -> bool {
        self.seite.kuerzel.is_some()
    }
    fn kuerzel_melden(&self, b: Befehl) {
        if !self.stumm {
            dienst::rufen(b);
        }
    }
    pub(super) fn kuerzel_schluss(&mut self) {
        if self.seite.kuerzel.take().is_some() {
            self.kuerzel_melden(Befehl::TastenAn);
        }
    }
    fn kuerzel_pflegen(&mut self, ui: &egui::Ui) {
        let Some((i, seit)) = self.seite.kuerzel else { return };
        self.bew.unruhig = true;
        if ui.input(|x| x.key_pressed(egui::Key::Escape)) || self.zeit - seit > 15.0 {
            return self.kuerzel_schluss();
        }
        if self.stumm {
            return;
        }
        let Some(t) = Kuerzel::gedrueckt() else { return };
        let text = t.text();
        let doppelt = (0..4).find(|n| *n != i && *feld_von(&mut self.e, *n) == text);
        let einwand = match (t.einwand(), doppelt) {
            (Some(w), _) => Some(w.to_string()),
            (_, Some(n)) => Some(format!("{text} ist schon „{}“", TASTEN[n].0)),
            _ => None,
        };
        if einwand.is_some() {
            self.seite.einwand = einwand.map(|w| (i, w));
            return;
        }
        *feld_von(&mut self.e, i) = text;
        self.seite.einwand = None;
        // Erst steht es in der Datei, dann hoert der stille Teil wieder zu
        self.sichern();
        self.kuerzel_schluss();
    }

    // ---------- Rechts ----------
    pub(super) fn daneben(&mut self, ui: &egui::Ui, r: Rect, t0: f64) {
        match self.seite.reiter {
            0 => self.clip_rechnung(r, t0),
            1 | 2 => self.tastenzettel(r, t0),
            6 => self.fassung(ui, r, t0),
            _ => self.wie_alle(ui, r, t0),
        }
    }
    pub(super) fn tafelkopf(&mut self, r: Rect, titel: &str) {
        self.z.links(r.left() + 20.0, r.top() + 32.0, titel, stil(17.0, 640.0, kopf()));
        self.z.linie(pos2(r.left() + 14.0, r.top() + 62.0), pos2(r.right() - 14.0, r.top() + 62.0), 1.0, fein(0.08));
    }
    fn clip_rechnung(&mut self, r: Rect, t0: f64) {
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        self.tafelkopf(r, "Ein Clip damit");
        let e = self.e.clone();
        // SAFETY: Fragt nur die Groesse des Hauptbildschirms.
        let (b, h) = if self.stumm { (2560, 1440) } else { unsafe { (GetSystemMetrics(SM_CXSCREEN).max(1) as u32, GetSystemMetrics(SM_CYSCREEN).max(1) as u32) } };
        let (b, h) = if e.hoehe > 0 && e.hoehe < h { ((b as f32 * e.hoehe as f32 / h as f32) as u32 & !1, e.hoehe) } else { (b, h) };
        let mbit = e.mbit(b, h);
        let mb = |s: u32| mbit as f32 / 8.0 * s as f32;
        let gross = self.bew.zahl(Id::unique("rechnung"), mb(e.sekunden));
        let y = r.top() + 116.0;
        let x = self.z.links(r.left() + 20.0, y, &format!("{gross:.0}"), stil(46.0, 680.0, t1())).right();
        self.z.links(x + 8.0, y + 10.0, "MB", stil(17.0, 560.0, t3()));
        self.z.links(r.left() + 20.0, y + 42.0, &format!("für {} Sekunden, höchstens", e.sekunden), stil(13.0, 440.0, t3()));
        let mut y = y + 84.0;
        for (was, wert) in [
            ("Bild", format!("{b} × {h}")),
            ("Bilder pro Sekunde", e.fps.to_string()),
            ("Eine Minute Aufnahme", sammlung::groesse((mb(60) * 1e6) as u64)),
            ("Arbeitsspeicher im Spiel", if e.vorrat { format!("bis {}", sammlung::groesse((mb(e.sekunden + 3) * 1e6) as u64)) } else { "keiner".into() }),
        ] {
            self.z.linie(pos2(r.left() + 20.0, y - 17.0), pos2(r.right() - 20.0, y - 17.0), 1.0, fein(0.07));
            self.z.links(r.left() + 20.0, y, was, stil(13.0, 440.0, t3()));
            self.z.rechts(r.right() - 20.0, y, &wert, stil(13.5, 560.0, t1()));
            y += 34.0;
        }
        self.z.text_in(pos2(r.left() + 20.0, y + 6.0), Align2::LEFT_TOP, "Gerechnet für ein Spiel im Vollbild auf dem Hauptbildschirm. Das Bild packt die Grafikkarte in einem eigenen Teil zusammen, der fürs Spiel nichts zu tun hat. Auf die Festplatte kommt erst etwas, wenn du die Taste drückst.", stil(12.5, 440.0, t3()), r.width() - 40.0, 8);
        self.z.zurueck(m);
    }
    pub(super) fn tastenzettel(&mut self, r: Rect, t0: f64) {
        let k = self.auftritt(t0, 1);
        let m = self.z.mit(k, vec2(0.0, 10.0 * (1.0 - k)));
        self.tafelkopf(r, "Deine Tasten");
        let mut e = self.e.clone();
        let mut y = r.top() + 92.0;
        for (i, (name, _)) in TASTEN.into_iter().enumerate() {
            let t = feld_von(&mut e, i).clone();
            self.z.links(r.left() + 20.0, y, name, stil(13.0, 520.0, t2()));
            if t.is_empty() {
                self.z.links(r.left() + 20.0, y + 30.0, "Aus", stil(14.0, 520.0, t3()));
            } else {
                self.tastenbild(r.left() + 20.0, y + 32.0, &t);
            }
            y += 82.0;
        }
        self.z.text_in(pos2(r.left() + 20.0, y - 6.0), Align2::LEFT_TOP, "Im Bild nach dem Ziehen: Enter speichert, Escape bricht ab, Strg+Z nimmt den letzten Strich zurück.", stil(12.5, 440.0, t3()), r.width() - 40.0, 4);
        self.z.zurueck(m);
    }
}
