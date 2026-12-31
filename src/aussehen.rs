//! Der Look. Dieselben Felder wie in Lunox Deck, denn alle Programme teilen sie sich (docs/Gemeinsame-Einstellungen.md).

use crate::daten::gemeinsam::RUHIG;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Signalrot: reines, kraeftiges Rot
pub const FARBTON: f32 = 0.0;

/// Kennung, Name, ein Satz dazu
pub const HINTERGRUENDE: [(&str, &str, &str); 24] = [
    ("anthrazit", "Anthrazit", "Glatt und neutral"),
    ("verlauf", "Verlauf", "Weich von Ton zu Ton"),
    ("seide", "Seide", "Stoff in weiten Falten"),
    ("schichten", "Schichten", "Wie Papier übereinander"),
    ("horizont", "Horizont", "Ein Saum aus Licht"),
    ("sterne", "Sterne", "Klare Nacht"),
    ("mond", "Mond", "Krater im Streiflicht"),
    ("berge", "Berge", "Ketten im Nebel vor tiefer Sonne"),
    ("duenen", "Dünen", "Lange Schatten im Sand"),
    ("stadt", "Stadt bei Nacht", "Lautlos über Dächer und Straßen"),
    ("regen", "Regen am Fenster", "Tropfen vor den Lichtern draußen"),
    ("quallen", "Quallen", "Leuchten in der Tiefsee"),
    ("galaxie", "Galaxie", "Zwei Arme drehen sich um den Kern"),
    ("wellen", "Lichtwellen", "Bänder, die ineinander gleiten"),
    ("linien", "Klanglinien", "Ein Gebirge aus Linien"),
    ("rauchrot", "Dichter Rauch", "Kräftig, im Gegenlicht"),
    ("rauch", "Rauch", "Weiche Schwaden"),
    ("rot", "Flüssig", "Zäh wie Lack"),
    ("glut", "Lava", "Risse und Funken"),
    ("metall", "Metall", "Tropfen, die sich verbinden"),
    ("loch", "Schwarzes Loch", "Das Licht biegt sich darum"),
    ("schuppen", "Drachenhaut", "Darunter atmet die Glut"),
    ("nordlicht", "Nordlicht", "Vorhänge über stillem Wasser"),
    ("bisher", "Lichtflecken", "Schlicht und sparsam"),
];

/// Anteil von weichem Plasma-Licht und leuchtenden Faeden. Bilder mit klarem Motiv vertragen weniger davon.
pub fn plasma_anteil(hintergrund: &str) -> (f32, f32) {
    match hintergrund {
        h if RUHIG.contains(&h) => (0.0, 0.0),
        "rauchrot" | "rauch" | "rot" | "metall" | "schuppen" | "bisher" => (1.0, 1.0),
        "glut" => (0.7, 0.0),
        _ => (0.4, 0.0),
    }
}

/// Ein ganzer Look. Alle Staerken von 0 bis 100: 0 ist aus, 50 ist normal, 100 ist doppelt.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Aussehen {
    pub hell: bool,
    /// Farbton des Looks in Grad: 0 Rot, 120 Gruen, 240 Blau
    pub farbton: f32,
    pub hintergrund: String,
    pub hg_staerke: f32,
    pub hg_tempo: f32,
    /// Wie dicht die Scheiben getoent sind
    pub toenung: f32,
    pub unschaerfe: f32,
    pub brechung: f32,
    pub schatten: f32,
    pub schein: f32,
    pub plasma: f32,
    pub zeigerlicht: f32,
    pub roehre: f32,
    /// Tempo der Fluege und Uebergaenge
    pub bewegung: f32,
    pub ecken: f32,
    /// Bedienteile als Relief aus dem Stoff der Scheiben: wie hoch und tief. 0: Glas wie frueher
    pub relief: f32,
    /// Dazu: Glanz der Kanten, woher das Licht kommt (0 links, 50 oben, 100 rechts) und wie rund die Tasten sind
    pub relief_glanz: f32,
    pub relief_licht: f32,
    pub relief_ecken: f32,
    /// Eigene Bilder in ihren eigenen Farben (nur Lunox Deck)
    pub bunt: bool,
    /// Wie gross alles ist, in Prozent
    pub groesse: f32,
    /// Fertiger Look aus `FERTIGE`, er geht vor `stil`. Leer: keiner
    pub look: String,
    /// `glas`, `schlicht` oder `polar`. Das aendert nur, was gezeigt wird, die Regler bleiben stehen
    pub stil: String,
    /// Was in „Polarlicht“ faellt, eines aus `JAHRESZEITEN`
    pub jahreszeit: String,
}
/// Name und Prozent
pub const GROESSEN: [(&str, f32); 3] = [("Kompakt", 88.0), ("Normal", 100.0), ("Groß", 115.0)];
pub const GLAS: &str = "glas";
pub const SCHLICHT: &str = "schlicht";
pub const POLAR: &str = "polar";
pub const STILE: [(&str, &str); 3] = [("Polarlicht", POLAR), ("Glas", GLAS), ("Schlicht", SCHLICHT)];
/// Die Looks auf dem Grund von „Polarlicht“, in jedem Lunox-Programm dieselben: Kennung, Name, Grundton
pub const FERTIGE: [(&str, &str, f32); 10] = [
    ("polarlicht", "Polarlicht", FARBTON),
    ("lunox", "Lunox", FARBTON),
    ("morgen", "Morgenrot", 336.0),
    ("nacht", "Nachtblau", 216.0),
    ("himmel", "Echter Himmel", FARBTON),
    ("kupfer", "Kupfer", 30.0),
    ("schwarz", "Tiefschwarz", FARBTON),
    ("nordlicht", "Nordlicht", 146.0),
    ("cover", "Farben vom Cover", FARBTON),
    ("porzellan", "Porzellan", 222.0),
];
/// `auto` geht nach dem Kalender
pub const JAHRESZEITEN: [&str; 6] = ["auto", "winter", "fruehling", "sommer", "herbst", "aus"];
/// Name, dahinter `bewegung` und `hg_tempo`
pub const BEWEGUNGEN: [(&str, f32, f32); 3] = [("Voll", 50.0, 50.0), ("Wenig", 75.0, 0.0), ("Aus", 0.0, 0.0)];
impl Default for Aussehen {
    fn default() -> Self {
        let n = 50.0;
        Self { hell: false, farbton: FARBTON, hintergrund: "rauchrot".into(), hg_staerke: 100.0, hg_tempo: n, toenung: n, unschaerfe: n, brechung: n, schatten: n, schein: n, plasma: n, zeigerlicht: n, roehre: n, bewegung: n, ecken: n, relief: n, relief_glanz: n, relief_licht: 25.0, relief_ecken: n, bunt: true, groesse: 100.0, look: String::new(), stil: GLAS.into(), jahreszeit: JAHRESZEITEN[0].into() }
    }
}
impl Aussehen {
    fn staerken(&mut self) -> [&mut f32; 16] {
        [
            &mut self.hg_staerke, &mut self.hg_tempo, &mut self.toenung, &mut self.unschaerfe, &mut self.brechung, &mut self.schatten, &mut self.schein, &mut self.plasma,
            &mut self.zeigerlicht, &mut self.roehre, &mut self.bewegung, &mut self.ecken, &mut self.relief, &mut self.relief_glanz, &mut self.relief_licht, &mut self.relief_ecken,
        ]
    }
    /// Unterwegs zu `ziel`: 0 ist noch dieser Look, 1 der neue. Die Farbe nimmt den kuerzeren Weg um den Kreis.
    pub fn mischen(&self, ziel: &Self, k: f32) -> Self {
        let (mut a, mut von) = (ziel.clone(), self.clone());
        a.farbton = (von.farbton + ((ziel.farbton - von.farbton + 540.0).rem_euclid(360.0) - 180.0) * k).rem_euclid(360.0);
        for (x, v) in a.staerken().into_iter().zip(von.staerken()) {
            *x = *v + (*x - *v) * k;
        }
        a
    }
    pub fn grenzen(&mut self) {
        let v = Self::default();
        self.farbton = if self.farbton.is_finite() { self.farbton.rem_euclid(360.0) } else { v.farbton };
        for (x, vor) in [
            (&mut self.hg_staerke, v.hg_staerke), (&mut self.hg_tempo, v.hg_tempo), (&mut self.toenung, v.toenung), (&mut self.unschaerfe, v.unschaerfe), (&mut self.brechung, v.brechung),
            (&mut self.schatten, v.schatten), (&mut self.schein, v.schein), (&mut self.plasma, v.plasma), (&mut self.zeigerlicht, v.zeigerlicht), (&mut self.roehre, v.roehre),
            (&mut self.bewegung, v.bewegung), (&mut self.ecken, v.ecken), (&mut self.relief, v.relief),
            (&mut self.relief_glanz, v.relief_glanz), (&mut self.relief_licht, v.relief_licht), (&mut self.relief_ecken, v.relief_ecken),
        ] {
            *x = if x.is_finite() { x.clamp(0.0, 100.0) } else { vor };
        }
        self.groesse = if self.groesse.is_finite() { self.groesse.clamp(75.0, 130.0) } else { v.groesse };
        if ![SCHLICHT, POLAR].contains(&self.stil.as_str()) {
            self.stil = v.stil;
        }
        if !FERTIGE.iter().any(|l| l.0 == self.look) {
            self.look.clear();
        }
        if !JAHRESZEITEN.contains(&self.jahreszeit.as_str()) {
            self.jahreszeit = v.jahreszeit;
        }
        // Eigene Bilder liegen bei der App, die sie kennt. Hier gibt es sie nicht
        let da = HINTERGRUENDE.iter().any(|h| h.0 == self.hintergrund);
        if !da {
            self.hintergrund = v.hintergrund;
        }
    }
    /// Dieser Look, aber so gross und so bewegt wie `a`: Das gehoert zum Bildschirm und zum Menschen, nicht zum Look
    pub fn so_gross_wie(self, a: &Self) -> Self {
        Self { groesse: a.groesse, bewegung: a.bewegung, hg_tempo: if a.hg_tempo < 0.5 { 0.0 } else { self.hg_tempo }, jahreszeit: a.jahreszeit.clone(), ..self }
    }
    pub fn schlicht(&self) -> bool {
        self.stil == SCHLICHT
    }
    /// „Polarlicht“ oder einer der Looks auf seinem Grund
    pub fn polar(&self) -> bool {
        self.stil == POLAR || !self.look.is_empty()
    }
    /// Der Farbton, mit dem der Look gedacht ist
    pub fn grundton(&self) -> f32 {
        FERTIGE.iter().find(|l| l.0 == self.look).map_or(FARBTON, |l| l.2)
    }
    /// So weit ist die Hauptfarbe davon weggedreht, -180 bis 180
    pub fn dreh(&self) -> f32 {
        (self.farbton - self.grundton() + 540.0).rem_euclid(360.0) - 180.0
    }
    /// Steht alles still?
    pub fn still(&self) -> bool {
        self.bewegung < 1.0
    }
    /// Nummer in `BEWEGUNGEN`
    pub fn bewegt(&self) -> usize {
        if self.still() { 2 } else if self.hg_tempo < 0.5 { 1 } else { 0 }
    }
}

/// Der Look von Lunox Deck. Damit faengt dieses Programm an, solange es keinen gemeinsamen und keinen eigenen gibt. Hier wird nur gelesen.
pub fn look_von_deck(deck: &Path) -> Option<Aussehen> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(deck.join("einstellungen.json")).ok()?).ok()?;
    let mut a: Aussehen = serde_json::from_value(v.get("aussehen")?.clone()).ok()?;
    // Bei sich nennt es Lunox Deck `ton`
    if let Some(t) = v["aussehen"]["ton"].as_str().filter(|_| a.stil == POLAR) {
        a.look = t.into();
    }
    a.grenzen();
    Some(a)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deck_wird_gelesen_und_kaputtes_schadet_nicht() {
        let d = std::env::temp_dir().join(format!("lunox-capture-look-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(look_von_deck(&d).is_none());
        std::fs::write(d.join("einstellungen.json"), r#"{"version":3,"aussehen":{"farbton":353.9,"hintergrund":"eigen-1","toenung":-4}}"#).unwrap();
        let a = look_von_deck(&d).unwrap();
        assert_eq!((a.farbton, a.hintergrund.as_str(), a.toenung, a.relief_licht), (353.9, "rauchrot", 0.0, 25.0));
        let b = a.mischen(&Aussehen { farbton: 10.0, toenung: 100.0, ..Default::default() }, 0.5);
        assert!(b.toenung == 50.0 && (b.farbton < 3.0 || b.farbton > 359.0), "{}", b.farbton);
        std::fs::write(d.join("einstellungen.json"), r#"{"aussehen":{"farbton":40,"stil":"polar","ton":"kupfer"}}"#).unwrap();
        let a = look_von_deck(&d).unwrap();
        assert_eq!((a.look.as_str(), a.dreh()), ("kupfer", 10.0));
        let _ = std::fs::remove_dir_all(d);
    }
}
