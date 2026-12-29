//! Was nur das Fenster angeht: sein eigener Look, Lautstaerke, Groesse. Liegt als `fenster.json` neben den Einstellungen.

use super::gemeinsam::Felder;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Eigene {
    /// Der eigene Look. Bleibt gemerkt, auch solange der gemeinsame gilt. Leer: noch nie einer eingestellt
    pub aussehen: Felder,
    /// Tastenklaenge, 0 ist aus
    pub klang: f32,
    /// Lautstaerke beim Ansehen
    pub laut: f32,
    /// Breite und Hoehe des Fensters in Punkten; 0: noch nie veraendert
    pub breite: f32,
    pub hoehe: f32,
    pub maximiert: bool,
    /// Die Einfuehrung war schon zu sehen
    pub begruesst: bool,
    /// „Polarlicht“ kam schon einmal von selbst: beim eigenen Look, beim gemeinsamen
    pub look_neu: [bool; 2],
    /// Faellt der Schnee? Von Haus aus liegt er nur da, dann gibt es in Ruhe nichts zu zeichnen
    pub bewegt: bool,
    /// Einmal am Tag bei GitHub nach einer neuen Version sehen
    pub nachsehen: bool,
    /// Wann zuletzt gefragt, in Sekunden seit 1970, und wann zuletzt eine Antwort kam (0: noch nie)
    pub nachgesehen: i64,
    pub geantwortet: i64,
    /// Baudatum der Version aus der Antwort
    pub neueste: u64,
    /// Felder einer neueren Fassung bleiben stehen
    #[serde(flatten)]
    rest: Felder,
}
impl Default for Eigene {
    fn default() -> Self {
        Self { aussehen: Felder::new(), klang: 0.0, laut: 80.0, breite: 0.0, hoehe: 0.0, maximiert: false, begruesst: false, look_neu: [false; 2], bewegt: false, nachsehen: true, nachgesehen: 0, geantwortet: 0, neueste: 0, rest: Felder::new() }
    }
}
/// Der zweite Wert: Die Datei ist da, aber nicht zu lesen. Dann wird sie auch nicht ueberschrieben
pub fn laden(daten: &Path) -> (Eigene, bool) {
    let (mut e, fest) = match std::fs::read(daten.join("fenster.json")) {
        Ok(b) => serde_json::from_slice(&b).map_or((Eigene::default(), true), |e| (e, false)),
        Err(e) => (Eigene::default(), e.kind() != std::io::ErrorKind::NotFound),
    };
    let v = Eigene::default();
    for (x, vor) in [(&mut e.klang, v.klang), (&mut e.laut, v.laut)] {
        *x = if x.is_finite() { x.clamp(0.0, 100.0) } else { vor };
    }
    (e, fest)
}
pub fn sichern(daten: &Path, e: &Eigene) -> std::io::Result<()> {
    std::fs::create_dir_all(daten)?;
    let neu = daten.join("fenster.neu");
    std::fs::write(&neu, serde_json::to_vec_pretty(e).map_err(std::io::Error::other)?)?;
    std::fs::rename(neu, daten.join("fenster.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fremde_felder_bleiben() {
        let o = std::env::temp_dir().join(format!("lunox-capture-eigene-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        assert_eq!(laden(&o), (Eigene::default(), false));
        std::fs::write(o.join("fenster.json"), r#"{"klang": 900, "morgen": 7}"#).unwrap();
        let (e, fest) = laden(&o);
        assert!(!fest && e.klang == 100.0);
        sichern(&o, &e).unwrap();
        assert!(std::fs::read_to_string(o.join("fenster.json")).unwrap().contains("\"morgen\": 7"));
        std::fs::write(o.join("fenster.json"), "{halb").unwrap();
        assert!(laden(&o).1);
        let _ = std::fs::remove_dir_all(o);
    }
}
