//! Wie sich Lunox Capture bei Lunox OS vorstellt, und welche Schalter von dort aus gehen.
//! Das macht der stille Teil, denn der laeuft immer. Er schreibt nur in die eigenen Einstellungen und in den eigenen Steckbrief.

use super::gemeinsam::{self, Felder};
use crate::einstellungen::Einstellungen;
use crate::name::{KENNUNG, NAME};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

type Welcher<T> = fn(&mut Einstellungen) -> &mut T;
enum Art {
    AnAus(Welcher<bool>),
    Regler(u32, u32, Welcher<u32>),
    Wahl(&'static [(&'static str, &'static str)], fn(&mut Einstellungen) -> String, fn(&mut Einstellungen, &str)),
}
struct Schalter(&'static str, &'static str, &'static str, Art);

/// Nur was gefahrlos von aussen geht. Mikrofon, Ordner, Tasten und die Liste der Spiele stellt man nur hier um.
const SCHALTER: [Schalter; 12] = [
    Schalter("vorrat", "Letzte Sekunden bereithalten", "Clips", Art::AnAus(|e| &mut e.vorrat)),
    Schalter("sekunden", "So viele Sekunden", "Clips", Art::Regler(10, 120, |e| &mut e.sekunden)),
    Schalter("fps", "Bilder pro Sekunde", "Clips", Art::Wahl(&[("30", "30"), ("60", "60"), ("120", "120")], |e| e.fps.to_string(), |e, w| e.fps = w.parse().unwrap_or(60))),
    Schalter("guete", "Qualität", "Clips", Art::Wahl(&[("0", "Klein"), ("1", "Gut"), ("2", "Sehr gut")], |e| e.guete.to_string(), |e, w| e.guete = w.parse().unwrap_or(1))),
    Schalter("ton", "Ton", "Clips", Art::Wahl(&[("spiel", "Nur das Spiel"), ("alles", "Alles"), ("aus", "Aus")], |e| e.ton.clone(), |e, w| e.ton = w.into())),
    Schalter("zeiger", "Mauszeiger mit aufnehmen", "Clips", Art::AnAus(|e| &mut e.zeiger)),
    Schalter("bild_kopieren", "In die Zwischenablage", "Screenshots", Art::AnAus(|e| &mut e.bild_kopieren)),
    Schalter("bild_speichern", "Als Datei speichern", "Screenshots", Art::AnAus(|e| &mut e.bild_speichern)),
    Schalter("bild_sofort", "Nach dem Ziehen gleich fertig", "Screenshots", Art::AnAus(|e| &mut e.bild_sofort)),
    Schalter("hinweis", "Kurzer Hinweis unten rechts", "Programm", Art::AnAus(|e| &mut e.hinweis)),
    Schalter("klang", "Leiser Ton beim Speichern", "Programm", Art::AnAus(|e| &mut e.klang)),
    Schalter("autostart", "Mit Windows starten", "Programm", Art::AnAus(|e| &mut e.autostart)),
];

fn brief(e: &Einstellungen) -> Felder {
    let mut e = e.clone();
    let schalter: Vec<Value> = SCHALTER
        .iter()
        .map(|Schalter(id, name, gruppe, art)| {
            let mut f = json!({ "id": id, "name": name, "gruppe": gruppe });
            let (art, wert) = match art {
                Art::AnAus(w) => ("an_aus", json!(*w(&mut e))),
                Art::Regler(von, bis, w) => {
                    (f["von"], f["bis"]) = (json!(von), json!(bis));
                    ("regler", json!(*w(&mut e)))
                }
                Art::Wahl(werte, ist, _) => {
                    f["werte"] = json!(werte);
                    ("wahl", json!(ist(&mut e)))
                }
            };
            (f["art"], f["wert"]) = (json!(art), wert);
            f
        })
        .collect();
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    json!({ "fassung": 1, "name": NAME, "kurz": "Clips, Aufnahmen und Screenshots", "exe": exe, "bau": super::fassung::eigene(), "schalter": schalter }).as_object().cloned().unwrap_or_default()
}
/// Was nicht in der Liste steht oder nicht passt, bleibt, wie es ist
fn erfuellen(e: &mut Einstellungen, wunsch: &Felder) {
    for (Schalter(.., art), v) in SCHALTER.iter().filter_map(|s| Some((s, wunsch.get(s.0)?))) {
        match art {
            Art::AnAus(w) => {
                if let Some(b) = v.as_bool() {
                    *w(e) = b;
                }
            }
            Art::Regler(von, bis, w) => {
                if let Some(z) = v.as_f64().filter(|z| z.is_finite()) {
                    *w(e) = z.round().clamp(*von as f64, *bis as f64) as u32;
                }
            }
            Art::Wahl(werte, _, setzen) => {
                if let Some(w) = werte.iter().find(|w| v.as_str() == Some(w.0)) {
                    setzen(e, w.0);
                }
            }
        }
    }
}

/// Sieht einmal je Sekunde nach. Laeuft, solange das Programm laeuft
pub fn starten(daten: PathBuf, gemeinsam_ordner: PathBuf) {
    std::thread::spawn(move || {
        let stempel = || std::fs::metadata(Einstellungen::datei(&daten)).and_then(|m| m.modified()).ok();
        // None: noch nie geschrieben
        let (mut brief_von, mut wunsch_von) = (None, None);
        loop {
            let w = gemeinsam::wunsch_stempel(&gemeinsam_ordner, KENNUNG);
            if w.is_some() && w != wunsch_von {
                if let (Ok(offen), Ok(alt)) = (gemeinsam::wunsch(&gemeinsam_ordner, KENNUNG), Einstellungen::laden(&daten)) {
                    let mut e = alt.clone();
                    erfuellen(&mut e, &offen);
                    // Erst wenn es wirklich gespeichert ist, sonst kommt der Wunsch noch einmal dran
                    if (e == alt || e.sichern(&daten).is_ok()) && gemeinsam::wunsch_erledigt(&gemeinsam_ordner, KENNUNG, &offen).is_ok() {
                        wunsch_von = w;
                    }
                }
            }
            let s = stempel();
            if brief_von != Some(s) {
                if let Ok(e) = Einstellungen::laden(&daten) {
                    if gemeinsam::steckbrief_schreiben(&gemeinsam_ordner, KENNUNG, &brief(&e)).is_ok() {
                        brief_von = Some(s);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brief_und_wunsch() {
        let mut e = Einstellungen::default();
        let f = brief(&e);
        let text = serde_json::to_string(&f).unwrap();
        for nie in ["mikro", "ordner", "taste_", "spiele"] {
            assert!(!text.contains(&format!("\"id\":\"{nie}")), "{nie}");
        }
        assert_eq!(f["schalter"].as_array().unwrap().len(), SCHALTER.len());
        let w = json!({ "sekunden": 900, "fps": "120", "guete": "7", "ton": "aus", "vorrat": false, "zeiger": 1, "mikro": true, "ordner": "C:\\fremd" });
        erfuellen(&mut e, w.as_object().unwrap());
        assert_eq!((e.sekunden, e.fps, e.guete, e.ton.as_str(), e.vorrat, e.zeiger, e.mikro, e.ordner.as_str()), (120, 120, 1, "aus", false, true, false, ""));
    }
}
