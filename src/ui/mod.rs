//! Oberflaeche: Kopf, Leiste und zwei Tafeln ueber die volle Hoehe. Aussehen und Masse wie in Lunox Deck.

mod bilder;
mod clips;
mod design;
mod einfuehrung;
mod einstellseite;
mod lizenzen;
mod schnitt;
#[allow(dead_code)]
mod schreiben;
#[allow(dead_code)]
mod teile;
mod updates;

use crate::aussehen::{look_von_deck, Aussehen, POLAR};
use crate::bewegung::{anteil, flugkurve, sanft, Bewegung};
use crate::daten::abgleich::Abgleich;
use crate::daten::eigene::{self, Eigene};
use crate::daten::sammlung::{self, Datei, Sammlung};
use crate::daten::{exe, griff, neuigkeit, Orte};
use crate::dienst::{self, Befehl};
use crate::einstellungen::Einstellungen;
use crate::malen::*;
use egui::{pos2, vec2, Align2, Id, Pos2, Rect, Sense, Vec2};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::SystemTime;

pub const KOPF_H: f32 = 46.0;
const KNOPF_B: f32 = 46.0;
/// Abstand zwischen den Tafeln und zum Fensterrand
const SPALT: f32 = 12.0;
const TAFEL_RADIUS: f32 = 18.0;
const LEISTE_B: f32 = 192.0;
const EINZELN_B: f32 = 292.0;
/// Beim Bearbeiten steht rechts mehr
const SCHNITT_B: f32 = 372.0;

/// Ruft das Fenster zum Zeichnen, aus jedem Faden
pub type Wecker = Arc<dyn Fn() + Send + Sync>;

/// 1600x950 ist das Mass. Auf grossen Bildschirmen gibt es mehr Platz statt groesserer Schrift.
/// In kleinen Stufen, damit beim Ziehen am Rand nicht jede Breite neue Schriftzeichen braucht.
/// `groesse` in Prozent. Gross geht nur, soweit noch alles ins Fenster passt.
fn massstab(breite: f32, hoehe: f32, groesse: f32) -> f32 {
    let k = (breite / 1600.0).min(hoehe / 950.0).clamp(0.84, 1.08) * groesse / 100.0;
    let passt = (breite / 1333.0).min(hoehe / 833.0);
    // Unter 0,72 nur, wenn der Bildschirm nicht mehr hergibt. Die 0,05 fangen ab, dass Windows das kleinste Fenster etwas abrundet
    ((k * 25.0).round() / 25.0).max(0.72).min((passt * 25.0 + 0.05).floor() / 25.0).max(0.52)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Blatt {
    Clips,
    Screenshots,
    Einstellungen,
}
pub const BLAETTER: [(Blatt, &str); 3] = [(Blatt::Clips, "Clips"), (Blatt::Screenshots, "Screenshots"), (Blatt::Einstellungen, "Einstellungen")];

/// Wuensche an das Fenster
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wunsch {
    Klein,
    Gross,
    Voll,
    Zu,
}
/// Was der Look fuer die Grafikkarte bedeutet
#[derive(Clone, Copy)]
pub struct Wirkung {
    pub hell: f32,
    pub farbton: f32,
    pub plasma: f32,
    pub schein: f32,
    pub roehre: f32,
}
/// Was der stille Teil gerade tut
#[derive(Default)]
struct Drueben {
    da: bool,
    stand: dienst::Stand,
    gesehen: f64,
    /// Seit wann eine lange Aufnahme laeuft
    seit: Option<f64>,
}

pub struct App {
    pub z: Zeichner,
    pub bew: Bewegung,
    orte: Orte,
    /// Angaben, mit denen auch der stille Teil laeuft
    mit: Vec<String>,
    wecken: Wecker,
    sammlung: Sammlung,
    clips: Arc<Vec<Datei>>,
    screenshots: Arc<Vec<Datei>>,
    /// So kamen die Listen zuletzt an. Was hier umbenannt oder geloescht wurde, gilt, bis wieder nachgesehen ist
    geholt: [Arc<Vec<Datei>>; 2],
    /// Es wurde schon einmal nachgesehen, vorher steht nirgends „noch keine“
    gesehen: bool,
    drueben: Drueben,
    /// Der Start mit Windows ist gewuenscht, aber im Task-Manager ausgeschaltet
    gesperrt: bool,
    pub blatt: Blatt,
    /// So heisst dieses laufende Fenster fuer Windows, bei Pruefungen mit Zusatz
    pub kennung: String,
    /// Das Fenster selbst, fuer Fragen von Windows
    pub griff: isize,
    e: Einstellungen,
    e_alt: Einstellungen,
    e_stempel: Option<SystemTime>,
    /// Die Datei liess sich nicht lesen. Dann wird sie auch nicht ueberschrieben
    e_fest: bool,
    e_ab: f64,
    pub eigene: Eigene,
    eigene_alt: Eigene,
    eigene_fest: bool,
    seite: einstellseite::Seite,
    arbeit: updates::Arbeit,
    /// Der eingestellte Look, und der, den man gerade sieht
    look: Aussehen,
    sicht: Aussehen,
    abgleich: Abgleich,
    gemeinsam: Option<Arc<crate::daten::gemeinsam::Gemeinsam>>,
    design: design::Design,
    regal: clips::Regal,
    schnitt: Option<schnitt::Schnitt>,
    /// Satz zu dem, worueber der Zeiger gerade steht
    tipp: Option<&'static str>,
    zeit: f64,
    beginn: Option<f64>,
    /// Wann zuletzt Seite oder Reiter gewechselt haben
    filter_seit: f64,
    licht: Pos2,
    licht_an: f32,
    pub maximiert: bool,
    /// Ueber den ganzen Bildschirm, auch ueber die Taskleiste
    pub vollbild: bool,
    /// Zeiger ueber der Titelzeile: dort gehoert er Windows, egui sieht ihn nicht
    pub zeiger_oben: Option<Pos2>,
    pub wuensche: Vec<Wunsch>,
    /// Freie Stellen im Kopf: hier zieht man das Fenster
    pub ziehen: Vec<Rect>,
    /// Schon auf den Bildpunkt genau verkleinert; bei anderer Groesse neu
    symbol: Option<((bool, [usize; 2]), egui::TextureHandle)>,
    /// Wo in der Kopfzeile Schrift steht: Name und Meldung
    kopfschrift: [Rect; 2],
    logo: Option<(usize, egui::TextureHandle)>,
    /// Einfuehrung: offen seit, auf welchem Blatt
    einfuehrung: Option<(f64, usize)>,
    /// Lizenzen: offen seit, Breite und Hoehen der Textstuecke
    lizenzen: Option<(f64, f32, Vec<f32>)>,
    pub deckel: f32,
    anteil: (f32, f32),
    /// Wie viel von Lunox, Morgenrot und Nachtblau zu sehen ist, und wie viel von einem der Looks aus looks.rs
    ton: [f32; 3],
    neu: f32,
    looks: crate::looks::Stand,
    pub schnell_an: bool,
    /// 0 dunkel, 1 hell, dazwischen im Wechsel
    hell: f32,
    /// Ausblendendes wird gezeichnet, aber nicht bedient
    tot: bool,
    /// Bilder ohne Fenster: keine Toene, nichts oeffnen, nichts schreiben
    pub stumm: bool,
    letzter_ton: f64,
    /// Der zuletzt gezogene Regler und sein genauer Stand
    drehrest: Option<(Id, f32)>,
    roll: std::collections::HashMap<Id, f32>,
    bilder: bilder::Bilder,
    hinweis: Option<(String, f64)>,
    post: (Sender<String>, Receiver<String>),
    /// Hier gleich hineinschreiben, bis wann es gilt
    gleich: Option<(Id, f64)>,
    schreibt: bool,
    schrieb: bool,
    schreibzeiger: Option<(usize, usize)>,
}

impl App {
    pub fn neu(ctx: egui::Context, orte: Orte, mit: Vec<String>, wecken: Wecker, stumm: bool) -> Self {
        ctx.set_fonts(crate::schrift::schriften());
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = false;
            o.repaint_on_widget_change = false;
            // Sonst geht ein Klick ins Leere, wenn die Taste laenger als 0,8 s unten war
            o.input_options.max_click_duration = f64::INFINITY;
            // Oder wenn die Maus beim Druecken ein Stueck rutscht. Wo feines Ziehen zaehlt, beginnt es trotzdem frueher
            o.input_options.max_click_dist = 12.0;
        });
        let (eigene, eigene_fest) = eigene::laden(&orte.daten);
        let eigener = design::eigener_look(&eigene, &orte);
        // Bilder ohne Fenster lesen nur
        let abgleich = Abgleich::starten(orte.gemeinsam.clone(), (!stumm).then(|| design::grundstock(&eigener)));
        let geladen = Einstellungen::laden(&orte.daten);
        let (e_fest, e) = (geladen.is_err(), geladen.unwrap_or_default());
        let w = wecken.clone();
        let sammlung = Sammlung::starten([e.clips(), e.bilder()], stumm, move || w());
        let mut a = Self {
            z: Zeichner::neu(ctx),
            bew: Bewegung::default(),
            regal: clips::Regal::neu(wecken.clone()),
            mit,
            wecken,
            sammlung,
            clips: Default::default(),
            screenshots: Default::default(),
            geholt: Default::default(),
            gesehen: false,
            gesperrt: false,
            drueben: Drueben { gesehen: -9.0, ..Default::default() },
            blatt: Blatt::Clips,
            kennung: String::new(),
            griff: 0,
            e_alt: e.clone(),
            e,
            e_stempel: None,
            e_fest,
            e_ab: 0.0,
            eigene_alt: eigene.clone(),
            eigene,
            eigene_fest,
            seite: Default::default(),
            arbeit: Default::default(),
            orte,
            look: eigener.clone(),
            sicht: eigener,
            abgleich,
            gemeinsam: None,
            design: Default::default(),
            schnitt: None,
            tipp: None,
            zeit: 0.0,
            beginn: None,
            filter_seit: -9.0,
            licht: pos2(-500.0, -500.0),
            licht_an: 0.0,
            maximiert: false,
            vollbild: false,
            zeiger_oben: None,
            wuensche: Vec::new(),
            ziehen: Vec::new(),
            symbol: None,
            kopfschrift: [Rect::ZERO; 2],
            logo: None,
            einfuehrung: None,
            lizenzen: None,
            deckel: 0.0,
            anteil: (1.0, 1.0),
            ton: [0.0; 3],
            neu: 0.0,
            looks: Default::default(),
            schnell_an: false,
            hell: 0.0,
            tot: false,
            stumm,
            letzter_ton: 0.0,
            drehrest: None,
            roll: Default::default(),
            bilder: Default::default(),
            hinweis: None,
            post: channel(),
            gleich: None,
            schreibt: false,
            schrieb: false,
            schreibzeiger: None,
        };
        a.e_stempel = a.stempel();
        a.look_pflegen();
        // Der erste Look steht gleich da, statt vom Grundlook herueberzublenden
        a.look_steht();
        a.sammlung_holen();
        if !stumm && !a.eigene.begruesst && !eigene_fest {
            a.einfuehrung_auf(0);
        }
        if e_fest {
            a.hinweisen("Die Einstellungen sind nicht lesbar. Es gelten die üblichen Werte, und die Datei bleibt unverändert.");
        }
        a
    }
    /// Hierueber sagt ein anderer Faden etwas in der Kopfzeile
    pub fn sagen(&self) -> Sender<String> {
        self.post.0.clone()
    }
    fn stempel(&self) -> Option<SystemTime> {
        std::fs::metadata(Einstellungen::datei(&self.orte.daten)).and_then(|m| m.modified()).ok()
    }
    fn sammlung_holen(&mut self) {
        let s = self.sammlung.stand();
        self.gesehen |= s.da;
        if !Arc::ptr_eq(&s.clips, &self.geholt[0]) || !Arc::ptr_eq(&s.bilder, &self.geholt[1]) {
            self.geholt = [s.clips.clone(), s.bilder.clone()];
            (self.clips, self.screenshots) = (s.clips, s.bilder);
            self.regal_pflegen();
        }
    }
    /// Was der stille Teil tut, und ob jemand anders etwas umgestellt hat
    fn drueben_holen(&mut self) {
        if self.zeit - self.drueben.gesehen < 0.5 {
            return;
        }
        self.drueben.gesehen = self.zeit;
        let da = !self.stumm && dienst::da();
        let stand = dienst::stand_lesen(&self.orte.daten).filter(|_| da || self.stumm).unwrap_or_default();
        self.drueben.da = da || self.stumm && !stand.spiel.is_empty();
        if stand.neu != self.drueben.stand.neu {
            self.sammlung.anstossen();
        }
        self.drueben.seit = if stand.nimmt_auf { self.drueben.seit.or(Some(self.zeit)) } else { None };
        self.drueben.stand = stand;
        self.gesperrt = !dienst::ist_probe() && self.e.autostart && crate::autostart::gesperrt(crate::name::KENNUNG);
        if self.e == self.e_alt {
            let s = self.stempel();
            if s != self.e_stempel {
                if let Ok(e) = Einstellungen::laden(&self.orte.daten) {
                    if (e.clips(), e.bilder()) != (self.e.clips(), self.e.bilder()) {
                        self.sammlung.ordner_setzen([e.clips(), e.bilder()]);
                    }
                    (self.e, self.e_alt, self.e_fest) = (e.clone(), e, false);
                }
                self.e_stempel = s;
            }
        }
    }
    /// Schreibt erst nach kurzer Ruhe, damit ein gezogener Regler nicht hundertmal schreibt
    fn sichern_pflegen(&mut self) {
        if self.e == self.e_alt && self.eigene == self.eigene_alt {
            self.e_ab = self.zeit + 0.4;
        } else if self.zeit >= self.e_ab {
            self.sichern();
        }
    }
    pub fn sichern(&mut self) {
        if self.stumm {
            return;
        }
        let mut fehler = None;
        if self.e != self.e_alt {
            // Lunox OS hat in der Zwischenzeit auch etwas umgestellt: beides gilt
            if self.stempel().is_some_and(|s| Some(s) != self.e_stempel) {
                if let Ok(d) = Einstellungen::laden(&self.orte.daten) {
                    self.e = crate::einstellungen::zusammen(&self.e_alt, &self.e, &d);
                }
            }
            if (self.e.clips(), self.e.bilder()) != (self.e_alt.clips(), self.e_alt.bilder()) {
                self.sammlung.ordner_setzen([self.e.clips(), self.e.bilder()]);
            }
            if self.e_fest {
                fehler = Some("die Datei mit den Einstellungen ist beschädigt und bleibt unverändert".to_string());
            } else if let Err(e) = self.e.sichern(&self.orte.daten) {
                fehler = Some(e.to_string());
            }
            self.e_alt = self.e.clone();
            self.e_stempel = self.stempel();
        }
        if self.eigene != self.eigene_alt {
            if self.eigene_fest {
                fehler = Some("fenster.json ist beschädigt und bleibt unverändert".into());
            } else if let Err(e) = eigene::sichern(&self.orte.daten, &self.eigene) {
                fehler = Some(e.to_string());
            }
            self.eigene_alt = self.eigene.clone();
        }
        if let Some(f) = fehler {
            self.hinweisen(&format!("Das ließ sich nicht speichern: {f}"));
        }
    }
    /// Beim Beenden: alles Offene schreiben und darauf warten
    pub fn schluss(&mut self) {
        self.name_fertig();
        self.look_schreiben();
        self.sichern();
        self.abgleich.beenden();
        self.schnitt_schluss();
        self.loeschen_schluss();
        self.arbeit.abwarten();
        self.kuerzel_schluss();
    }
    /// Darf das Fenster zu? Fragt einmal nach, wenn im Schnitt etwas ungespeichert ist
    pub fn darf_zu(&mut self, zeit: f64) -> bool {
        // Von aussen kommt die Frage auch, wenn lange nichts gezeichnet wurde
        self.zeit = zeit;
        let ja = self.schnitt_darf_weg();
        if !ja {
            self.hinweisen("Noch nicht gespeichert. Schließ noch einmal, dann ist die Bearbeitung weg.");
        }
        ja
    }
    pub fn sichtbar_setzen(&mut self, an: bool) {
        self.sammlung.sichtbar_setzen(an);
        if !an {
            self.sichern();
            self.spieler_halten();
        }
    }
    pub fn vorne_setzen(&mut self, an: bool) {
        if an {
            self.sammlung.anstossen();
        } else {
            self.kuerzel_schluss();
        }
    }
    /// Solange jemand schreibt oder etwas uebergeht, gehoert die Tastatur dorthin
    fn sperre(&self) -> bool {
        self.tot || self.z.deckung < 0.5
    }

    // ---------- Look ----------
    pub fn licht(&self) -> ([f32; 2], f32) {
        ([self.licht.x, self.licht.y], self.licht_an * self.sicht.zeigerlicht / 50.0)
    }
    pub fn wirkung(&self) -> Wirkung {
        let a = &self.sicht;
        Wirkung { hell: self.hell, farbton: a.farbton / 360.0, plasma: a.plasma / 50.0, schein: a.schein / 50.0, roehre: a.roehre / 50.0 }
    }
    pub fn hintergrund(&self) -> crate::gpu::Hintergrund<'_> {
        crate::gpu::Hintergrund { id: &self.sicht.hintergrund, foto: None, licht: self.anteil.0, faden: self.anteil.1, bunt: false }
    }
    /// Den eingestellten Look an Farben, Scheiben und Bewegung weitergeben
    fn look_anwenden(&mut self) {
        self.look_pflegen();
        let a = self.sicht.clone();
        self.bew.tempo = match a.bewegung {
            // Aus heisst: alles steht sofort an seinem Platz
            b if b < 1.0 => 60.0,
            b => 0.4 + b / 50.0 * 0.6 + (b / 50.0 - 1.0).max(0.0) * 0.6,
        };
        self.z.kraft = Kraft { toenung: a.toenung / 50.0, truebung: a.unschaerfe / 50.0, brechung: a.brechung / 50.0, schatten: a.schatten / 50.0, ecken: a.ecken / 50.0, relief_ecken: a.relief_ecken / 50.0, relief: self.bew.weich(Id::unique("relief"), a.relief >= 1.0, 0.25).clamp(0.0, 1.0) };
        let (l, f) = crate::aussehen::plasma_anteil(&a.hintergrund);
        self.anteil = (self.bew.feder(Id::unique("pl-licht"), l, 1.6, 1.0).max(0.0), self.bew.feder(Id::unique("pl-faden"), f, 1.6, 1.0).max(0.0));
        self.hell = self.bew.feder(Id::unique("hell"), if a.hell { 1.0 } else { 0.0 }, 1.1, 1.0).clamp(0.0, 1.0);
        self.look_farben();
        crate::palette::setzen(self.hell, a.farbton, self.polar(), self.ton, (self.neu > 0.0 && self.polar()).then(|| (self.neu, self.looks.jetzt.schrift)));
        self.z.liegt = self.polar_werte(0.0).and_then(|p| p.zeit).map(|z| z.0);
    }
    /// Woher das Licht auf die Knoepfe faellt, und wie sehr ihre Kanten glaenzen
    pub fn relief(&self) -> [f32; 4] {
        let w = ((self.sicht.relief_licht - 50.0) * 1.2).to_radians();
        [w.sin(), -w.cos(), self.sicht.relief_glanz / 50.0, 0.0]
    }
    /// Einschalten der Roehre (0..1), Lage des Lichtbands, Tiefe des Reliefs, Truebung der Scheiben
    pub fn roehre(&self) -> [f32; 4] {
        let t = if self.still() { 9.0 } else { self.zeit - self.beginn.unwrap_or(self.zeit) };
        [anteil(t, 0.35, 0.75), if self.ruht() { 0.0 } else { (self.zeit / 7.0).fract() as f32 }, 0.25 + 0.015 * self.sicht.relief, (Glas::default().truebung * self.sicht.unschaerfe / 50.0).min(4.6)]
    }
    /// Staerke und Tempo des Hintergrunds
    pub fn hg_werte(&self) -> (f32, f32) {
        (3.4 * (self.sicht.hg_staerke / 70.0).powf(1.5), self.sicht.hg_tempo / 50.0)
    }

    /// Steht gerade alles still?
    pub fn still(&self) -> bool {
        self.sicht.still()
    }
    pub fn polar(&self) -> bool {
        self.sicht.stil == POLAR
    }
    /// Bewegt sich nichts von selbst? Was in „Polarlicht“ faellt, zeichnet `Grafik::nur_zeit`
    pub fn ruht(&self) -> bool {
        self.still() || self.polar()
    }
    /// Fuer „Polarlicht“: was zur Jahreszeit gehoert, `zeit` ist seine Uhr
    pub fn polar_werte(&self, zeit: f32) -> Option<crate::gpu::Polar<'_>> {
        use crate::gpu::Jahreszeit::*;
        let monat = chrono::Datelike::month(&chrono::Local::now()) as usize;
        let art = match self.sicht.jahreszeit.as_str() {
            "aus" => None,
            "winter" => Some(Winter),
            "fruehling" => Some(Fruehling),
            "sommer" => Some(Sommer),
            "herbst" => Some(Herbst),
            _ => Some([Winter, Fruehling, Sommer, Herbst][monat % 12 / 3]),
        };
        let schrift = self.kopfschrift.map(|r| [r.center().x, r.center().y, r.width() * 0.5, r.height() * 0.5]);
        let look = (self.neu > 0.0).then(|| crate::gpu::Look { farben: &self.looks.jetzt, art: self.looks.art, kraft: self.neu, nr: self.looks.nr });
        self.polar().then(|| crate::gpu::Polar { zeit: art.map(|a| (a, zeit)), hinter: 0.12, ton: self.ton, look, schrift })
    }
    /// Ist gerade ein Spiel vorne? Der stille Teil sucht nur fuer den Clip-Speicher, deshalb hier selbst nachsehen
    pub fn spiel_vorne(&self) -> bool {
        crate::spiel::vorne(&self.e.spiele, &self.e.keine_spiele).is_some()
    }
    /// Wie schnell es faellt, 1 ist normal. 0 von Haus aus, ohne Bewegung und solange ein Spiel laeuft
    pub fn fall_tempo(&self) -> f32 {
        if self.eigene.bewegt && self.polar() && !self.still() && self.drueben.stand.spiel.is_empty() { self.sicht.hg_tempo / 50.0 } else { 0.0 }
    }

    // ---------- Ein Bild ----------
    pub fn massstab(&self, breite: f32, hoehe: f32) -> f32 {
        massstab(breite, hoehe, self.look.groesse)
    }
    /// `zeit` in Sekunden, beliebiger Anfang.
    pub fn rahmen(&mut self, ui: &egui::Ui, zeit: f64) {
        self.bew.beginne(zeit);
        self.zeit = zeit;
        // Damit loescht egui in jedem Textfeld Zeichen, Wort oder den Rest der Zeile. Unter Windows erwartet das niemand.
        ui.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Key { key: egui::Key::H | egui::Key::K | egui::Key::U | egui::Key::W, modifiers, .. } if modifiers.ctrl)));
        let beginn = *self.beginn.get_or_insert(zeit);
        self.schrieb = std::mem::take(&mut self.schreibt);
        while let Ok(t) = self.post.1.try_recv() {
            self.hinweisen(&t);
        }
        self.geloescht_holen();
        self.sammlung_holen();
        self.drueben_holen();
        self.arbeit_holen();
        self.bilder_pflegen();
        self.kleine_holen();
        self.look_anwenden();
        self.z.leeren(ui.ctx().pixels_per_point());
        self.ziehen.clear();
        let r = ui.ctx().viewport_rect();
        self.zeigerlicht(ui);
        self.deckel = self.bew.feder_von(Id::unique("deckel"), 0.0, 0.08, 0.9, 1.0).max(0.0);
        self.kopf(ui, r);
        // Waehrend jemand neue Tasten aufnimmt, gehoert F11 dorthin
        if ui.input(|i| i.key_pressed(egui::Key::F11)) && !self.nimmt_tasten() {
            self.wuensche.push(Wunsch::Voll);
            if !self.vollbild {
                self.hinweisen("Vollbild. Mit F11 geht es zurück.");
            }
        }

        let t0 = if self.still() { 9.0 } else { zeit - beginn };
        let feld = Rect::from_min_max(pos2(r.left() + SPALT, r.top() + KOPF_H), pos2(r.right() - SPALT, r.bottom() - SPALT));
        if self.einfuehrung.is_some() || self.lizenzen.is_some() {
            if self.einfuehrung.is_some() { self.einfuehrung_zeigen(ui, feld, t0) } else { self.lizenzen_zeigen(ui, feld) }
            self.z.auflegen();
            self.sichern_pflegen();
            self.schnell_an = self.bew.unruhig || t0 < 2.5;
            return;
        }
        let auf = sanft(anteil(t0, 0.05, 0.45));
        let m = self.z.mit(auf, vec2(-14.0 * (1.0 - auf), 0.0));
        self.leiste(ui, feld.with_max_x(feld.left() + LEISTE_B));
        self.z.zurueck(m);
        let rechts = feld.with_min_x(feld.right() - if self.schnitt.is_some() { SCHNITT_B } else { EINZELN_B });
        let mitte = Rect::from_min_max(pos2(feld.left() + LEISTE_B + SPALT, feld.top()), pos2(rechts.left() - SPALT, feld.bottom()));
        for (i, q) in [mitte, rechts].into_iter().enumerate() {
            // Die Tafeln kommen nacheinander aus der Tiefe
            let t = anteil(t0, 0.10 + 0.07 * i as f64, 0.55);
            let m = self.z.mit(sanft(t * 1.6), vec2(0.0, 26.0 * (1.0 - flugkurve(t))));
            self.z.kachel = i as u32;
            self.z.glas(q, TAFEL_RADIUS, &Glas::default());
            self.z.zurueck(m);
        }
        self.z.auflegen();
        self.spieler_pflegen();
        match self.blatt {
            _ if self.schnitt.is_some() => {
                self.schneiden(ui, mitte, t0);
                self.schnitt_rechts(ui, rechts, t0);
            }
            Blatt::Clips | Blatt::Screenshots => {
                self.regal(ui, mitte, t0);
                self.einzeln(ui, rechts, t0);
            }
            Blatt::Einstellungen => {
                self.einstellungen(ui, mitte, t0);
                self.daneben(ui, rechts, t0);
            }
        }
        self.sichern_pflegen();
        if t0 < 2.5 {
            self.bew.unruhig = true;
        }
        self.schnell_an = self.bew.unruhig;
    }

    fn zeigerlicht(&mut self, ui: &egui::Ui) {
        if self.sicht.zeigerlicht < 0.5 {
            self.licht_an = 0.0;
            return;
        }
        let p = ui.input(|i| i.pointer.latest_pos()).or(self.zeiger_oben);
        if let Some(p) = p {
            if self.licht_an < 0.02 {
                self.licht = p;
            }
            let weg = p - self.licht;
            self.licht += weg * (1.0 - (-self.bew.dt * 13.0).exp());
            if weg.length() > 0.5 {
                self.bew.unruhig = true;
            }
        }
        self.licht_an = self.bew.feder_von(Id::unique("licht"), 0.0, if p.is_some() { 1.0 } else { 0.0 }, 1.2, 1.0);
    }

    // ---------- Kopf ----------
    fn kopf(&mut self, ui: &egui::Ui, r: Rect) {
        let k = Rect::from_min_size(r.min, vec2(r.width(), KOPF_H));
        // Kein eigener Balken: Name und Knoepfe liegen frei auf dem Hintergrund, nur ein Hauch Schatten haelt sie lesbar
        self.z.flaeche(k, 0.0, balken(0.42), balken(0.0));
        let y = k.center().y;
        let ppp = self.z.ppp;
        let ctx = self.z.ctx.clone();
        // Schriftzug: das X in Lunox ist das Logo, der Zusatz steht in der Farbe des Looks
        let hell = self.hell > 0.5;
        let g = [(16.0 * 152.0 / 172.0 * ppp).round() as usize, (16.0 * ppp).round() as usize];
        if self.symbol.as_ref().is_none_or(|s| s.0 != (hell, g)) {
            let roh: &[u8] = if hell { include_bytes!("../../res/x-hell.png") } else { include_bytes!("../../res/x.png") };
            self.symbol = Some(((hell, g), scharf(&ctx, "symbol", roh, g)));
        }
        if let (Some((vorn, zusatz)), Some(bild)) = (crate::name::NAME.split_once('x'), self.symbol.as_ref().map(|s| s.1.id())) {
            let a = self.z.links(r.left() + 26.0, y, vorn, stil(16.0, 700.0, t1())).right();
            let q = punktgenau(pos2(a + 8.0, y + 0.5), g, ppp);
            self.z.bild(bild, q, 0.0, 1.0);
            let ende = self.z.links(q.right() + 5.0, y, zusatz.trim(), stil(16.0, 420.0, wichtig()));
            self.kopfschrift[0] = ende.with_min_x(r.left() + 26.0);
        }
        let mut x = r.right();
        for (w, id) in [(Wunsch::Zu, "zu"), (Wunsch::Gross, "gross"), (Wunsch::Klein, "klein")] {
            let q = Rect::from_min_max(pos2(x - KNOPF_B, r.top()), pos2(x, k.bottom() - 6.0));
            x -= KNOPF_B;
            let t = self.taste(ui, Id::unique(("fenster", id)), q);
            if t.an > 0.0 {
                let f = if w == Wunsch::Zu { rgba(0xc42b1c, t.an) } else { fein(0.10 * t.an) };
                self.z.flaeche(q, 0.0, f, f);
            }
            let (c, f, s) = (q.center(), t1(), 5.0);
            match w {
                Wunsch::Klein => self.z.linie(c + vec2(-s, 0.0), c + vec2(s, 0.0), 1.1, f),
                Wunsch::Voll => {}
                Wunsch::Gross if self.maximiert || self.vollbild => {
                    self.z.rahmen(Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(8.0)), 1.5, 1.0, f);
                    self.z.kurve(vec![c + vec2(-3.0, -5.0), c + vec2(5.0, -5.0), c + vec2(5.0, 3.0)], 1.0, f);
                }
                Wunsch::Gross => self.z.rahmen(Rect::from_center_size(c, Vec2::splat(10.0)), 1.5, 1.0, f),
                Wunsch::Zu => {
                    self.z.linie(c + vec2(-s, -s), c + vec2(s, s), 1.1, f);
                    self.z.linie(c + vec2(-s, s), c + vec2(s, -s), 1.1, f);
                }
            }
            if t.klick && (w != Wunsch::Zu || self.darf_zu(self.zeit)) {
                self.wuensche.push(w);
            }
        }
        self.ziehen.push(Rect::from_min_max(r.min, pos2(x, k.bottom())));
        // In der Mitte: was es zu sagen gibt, sonst was eingestellt ist
        if self.hinweis.as_ref().is_some_and(|h| h.1 < self.zeit) {
            self.hinweis = None;
        }
        let e = &self.e;
        let (satz, st, an) = match &self.hinweis {
            Some((h, _)) => (h.clone(), stil(13.0, 520.0, t1()), funke()),
            None if e.vorrat => (format!("{} Sekunden Vorrat, {} Bilder pro Sekunde", e.sekunden, e.fps), stil(12.5, 440.0, t3()), gut()),
            None => ("Clip-Speicher aus".into(), stil(12.5, 440.0, t3()), fein(0.4)),
        };
        let l = r.left() + 2.0 * SPALT + LEISTE_B + 14.0;
        self.z.led(pos2(l + 3.0, y), 3.2, an, 0.8);
        self.kopfschrift[1] = self.z.text_in(pos2(l + 16.0, y), Align2::LEFT_CENTER, &satz, st, x - l - 30.0, 1).with_min_x(l);
    }

    // ---------- Leiste ----------
    pub fn reiter_setzen(&mut self, n: usize) {
        self.seite.reiter = n.min(einstellseite::REITER.len() - 1);
    }
    fn blatt_wechseln(&mut self, b: Blatt) {
        if self.blatt != b {
            self.name_fertig();
            self.kuerzel_schluss();
            self.blatt = b;
            self.filter_seit = self.zeit;
            self.regal.gross = false;
        }
    }
    /// Kacheln: oben das Menue und was gerade laeuft, darunter der belegte Platz
    fn leiste(&mut self, ui: &egui::Ui, r: Rect) {
        const ZEILE: f32 = 41.0;
        const INNEN: f32 = 10.0;
        let mut feld = r;
        let bytes: u64 = self.clips.iter().chain(self.screenshots.iter()).map(|d| d.bytes).sum();
        if bytes > 0 {
            let q = r.with_min_y(r.bottom() - 52.0);
            feld.max.y = q.top() - SPALT;
            let t = self.taste(ui, Id::unique("ablage"), q);
            self.z.kachel = 8;
            self.z.glas(q, TAFEL_RADIUS, &Glas { an: 0.4 * t.an, ..Default::default() });
            self.z.links(q.left() + INNEN + 14.0, q.center().y, "Belegt", stil(13.0, 440.0, t3()));
            self.z.rechts(q.right() - INNEN - 14.0, q.center().y, &sammlung::groesse(bytes), stil(13.0, 560.0, t1()));
            if t.klick && !self.stumm {
                griff::oeffnen(&self.e.ablage());
            }
        }
        self.z.kachel = 9;
        self.z.glas(feld, TAFEL_RADIUS, &Glas::default());
        for (i, (b, name)) in BLAETTER.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + INNEN, r.top() + INNEN + i as f32 * ZEILE), vec2(r.width() - 2.0 * INNEN, ZEILE));
            let t = self.taste(ui, Id::unique(("seite", i)), q);
            let k = self.bew.weich(Id::unique(("seite-wahl", i)), self.blatt == b, 0.18);
            // Auch eine geschlossene Zeile drueckt sich ein
            if k.max(t.druck) > 0.01 {
                let m = self.z.mit(k.max(t.druck), Vec2::ZERO);
                self.z.pille(q, 13.0, k, t.an, t.druck);
                self.z.zurueck(m);
            }
            self.z.links(q.left() + 14.0, q.center().y, name, stil(15.0, 500.0 + 150.0 * k, misch(misch(t2(), t1(), t.an), auf_glut(), k)));
            let zahl = match b {
                Blatt::Clips => self.clips.len(),
                Blatt::Screenshots => self.screenshots.len(),
                Blatt::Einstellungen => 0,
            };
            if b == Blatt::Einstellungen && (self.arbeit.neu.is_some() || self.eigene.nachsehen && self.im_netz().is_some()) {
                self.z.led(pos2(q.right() - 18.0, q.center().y), 3.4, misch(funke(), auf_glut(), k), 1.0);
            } else if zahl > 0 {
                self.z.rechts(q.right() - 14.0, q.center().y, &zahl.to_string(), stil(12.5, 520.0, misch(t3(), auf_glut(), k)));
            }
            if t.klick {
                if self.schnitt_darf_weg() {
                    self.schnitt_verlassen();
                    self.blatt_wechseln(b);
                } else {
                    self.hinweisen("Noch nicht gespeichert. Klick noch einmal, dann ist die Bearbeitung weg.");
                }
            }
        }
        let y = r.top() + INNEN + BLAETTER.len() as f32 * ZEILE + 14.0;
        self.z.linie(pos2(r.left() + INNEN, y), pos2(r.right() - INNEN, y), 1.0, fein(0.10));
        self.gerade(ui, Rect::from_min_max(pos2(r.left() + INNEN, y + 4.0), pos2(r.right() - INNEN, feld.bottom())));
    }
    /// Was gerade passiert, und die Knoepfe dazu
    fn gerade(&mut self, ui: &egui::Ui, r: Rect) {
        let d = &self.drueben;
        let (da, auf, spiel, seit, belegt) = (d.da, d.stand.nimmt_auf, d.stand.spiel.clone(), d.seit, !d.stand.belegt.is_empty());
        let (kopf, satz) = match (da, auf, spiel.is_empty()) {
            (false, ..) => ("Läuft nicht".to_string(), "Tasten und Clips aus".to_string()),
            (_, true, _) => (format!("Nimmt auf, {}", sammlung::dauer(seit.map_or(0.0, |s| self.zeit - s))), if spiel.is_empty() { "ganzer Bildschirm".into() } else { spiel.clone() }),
            (_, _, false) => (spiel.clone(), format!("{} Sekunden bereit", self.e.sekunden)),
            _ if !self.e.vorrat => ("Bereit".into(), "Clip-Speicher ist aus".into()),
            _ => ("Bereit".into(), "Wartet auf ein Spiel".into()),
        };
        let y = r.top() + 24.0;
        let an = auf || !spiel.is_empty();
        let puls = if auf && !self.ruht() { (self.zeit * 4.0).sin() as f32 * 0.3 + 0.7 } else { 1.0 };
        self.z.led(pos2(r.left() + 8.0, y), 4.0, if auf { warnung() } else { gut() }, if da { if an { puls } else { 0.35 } } else { 0.0 });
        self.z.text_in(pos2(r.left() + 24.0, y), Align2::LEFT_CENTER, &kopf, stil(14.0, 600.0, t1()), r.width() - 26.0, 1);
        self.z.text_in(pos2(r.left() + 24.0, y + 20.0), Align2::LEFT_CENTER, &satz, stil(12.5, 440.0, t3()), r.width() - 26.0, 1);
        let mut q = Rect::from_min_size(pos2(r.left(), y + 42.0), vec2(r.width(), 38.0));
        if !da {
            if self.pille(ui, Id::unique("anwerfen"), q, None, "Starten", true, 13.5) && !self.stumm {
                let (daten, mit, sagen) = (self.orte.daten.clone(), self.mit.clone(), self.sagen());
                std::thread::spawn(move || if let Err(e) = dienst::sorgen(&daten, &mit) { let _ = sagen.send(e); });
            }
            return;
        }
        let e = self.e.clone();
        for (id, symbol, text, taste, warm, b, geht) in [
            ("clip", "sichern", "Clip speichern", &e.taste_clip, !spiel.is_empty() && !auf, Befehl::Clip, !spiel.is_empty()),
            ("lang", if auf { "halt" } else { "punkt" }, if auf { "Aufnahme beenden" } else { "Aufnahme starten" }, &e.taste_aufnahme, auf, Befehl::Aufnahme, true),
            ("bereich", "kamera", "Screenshot", &e.taste_bereich, false, Befehl::Bereich, true),
        ] {
            let m = self.z.mit(if geht { 1.0 } else { 0.55 }, Vec2::ZERO);
            let klick = if id == "lang" { self.warnpille(ui, Id::unique(("gerade", id)), q, Some(symbol), text, warm, 13.0) } else { self.pille(ui, Id::unique(("gerade", id)), q, Some(symbol), text, warm, 13.0) };
            if klick && !self.stumm {
                dienst::rufen(b);
            }
            self.z.zurueck(m);
            if !taste.is_empty() {
                let f = if self.drueben.stand.belegt.contains(taste) { warnung() } else { t3() };
                self.z.mittig(q.center().x, q.bottom() + 12.0, taste, stil(12.0, 460.0, f));
            }
            q = q.translate(vec2(0.0, 66.0));
        }
        if belegt {
            self.z.text_in(pos2(r.left() + 4.0, q.top() - 2.0), Align2::LEFT_TOP, "Die farbige Taste hat schon ein anderes Programm. Unter Einstellungen, Tasten kannst du sie ändern.", stil(12.0, 440.0, t3()), r.width() - 8.0, 5);
        } else if !self.drueben.stand.fehler.is_empty() {
            let mut f = self.drueben.stand.fehler.clone();
            if f == crate::aufnahme::chip::BELEGT {
                f += " Beende dort Clips oder Übertragung, dann geht es von selbst weiter.";
            }
            self.z.text_in(pos2(r.left() + 4.0, q.top() - 2.0), Align2::LEFT_TOP, &f, stil(12.0, 440.0, t2()), r.width() - 8.0, 9);
        }
    }
}
/// Ein Bild genau so gross, wie es gezeichnet wird. Skaliert die Grafikkarte, wird es weich
fn scharf(ctx: &egui::Context, name: &str, roh: &[u8], [b, h]: [usize; 2]) -> egui::TextureHandle {
    let i = image::load_from_memory(roh).map(|i| i.resize_exact(b as u32, h as u32, image::imageops::FilterType::Lanczos3).to_rgba8()).unwrap_or_default();
    let i = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
    ctx.load_texture(name, i, egui::TextureOptions::LINEAR)
}
/// Platz fuer so ein Bild um `m`, ohne halbe Bildpunkte
fn punktgenau(m: Pos2, [b, h]: [usize; 2], ppp: f32) -> Rect {
    let g = vec2(b as f32, h as f32) / ppp;
    let o = m - g * 0.5;
    Rect::from_min_size(pos2((o.x * ppp).round() / ppp, (o.y * ppp).round() / ppp), g)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gross_geht_nur_soweit_es_passt() {
        assert_eq!(massstab(1600.0, 950.0, 100.0), 1.0);
        assert_eq!(massstab(1920.0, 1080.0, 130.0), 1.28);
        // Das kleinste Fenster: Groesser als bisher wird dort nichts, kleiner schon
        assert_eq!((massstab(1120.0, 700.0, 100.0), massstab(1120.0, 700.0, 130.0), massstab(1120.0, 700.0, 75.0)), (0.84, 0.84, 0.72));
        // Kleiner Bildschirm (1024x768): lieber kleiner als abgeschnitten
        assert_eq!((massstab(1008.0, 712.0, 100.0), massstab(1264.0, 664.0, 100.0)), (0.72, 0.76));
        assert_eq!(massstab(1119.2, 699.2, 100.0), 0.84);
    }
}
