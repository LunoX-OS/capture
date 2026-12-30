//! Liest und schreibt nebenher, was sich alle Programme teilen. Das Fenster wartet nie auf eine Datei.

use super::gemeinsam::{self, Fehler, Felder, Gemeinsam};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Tat {
    /// Fuer alle oder, mit Kennung, als Ausnahme nur dort
    Feld(Option<String>, String, Value),
    Folgen(String, bool),
    AusnahmenWeg(String),
}
#[derive(Clone, Debug, Default)]
pub struct Stand {
    /// None: Es gibt noch keinen gemeinsamen Look, oder er laesst sich nicht lesen
    pub g: Option<Arc<Gemeinsam>>,
    pub fehler: Option<String>,
}
pub struct Abgleich {
    stand: Arc<Mutex<Stand>>,
    offen: Arc<AtomicUsize>,
    auftrag: Option<Sender<Vec<Tat>>>,
    faden: Option<std::thread::JoinHandle<()>>,
}

fn satz(f: &Fehler) -> String {
    match f {
        Fehler::Fehlt => "Der gemeinsame Look fehlt.".into(),
        Fehler::Unlesbar(_) => "Der gemeinsame Look ist beschädigt und bleibt unverändert liegen.".into(),
        Fehler::Belegt => "Ein anderes Programm hält den gemeinsamen Look gerade fest.".into(),
        Fehler::Schreiben(e) => format!("Der gemeinsame Look ließ sich nicht speichern: {e}"),
    }
}

impl Abgleich {
    /// `anlegen`: Fehlt der gemeinsame Look bei der ersten Aenderung, entsteht er damit. Ohne wird nur gelesen und nie geschrieben.
    pub fn starten(ordner: PathBuf, anlegen: Option<Felder>) -> Self {
        let (stand, offen) = (Arc::new(Mutex::new(Stand::default())), Arc::new(AtomicUsize::new(0)));
        let mut a = Self { stand: stand.clone(), offen: offen.clone(), auftrag: None, faden: None };
        let lesen = move |stand: &Mutex<Stand>, o: &PathBuf| {
            let neu = match gemeinsam::lesen(o) {
                Ok(g) => Stand { g: Some(Arc::new(g)), fehler: None },
                Err(Fehler::Fehlt) => Stand::default(),
                // Gleich noch einmal; bis dahin gilt, was da war
                Err(Fehler::Belegt) => return false,
                Err(e) => Stand { g: None, fehler: Some(satz(&e)) },
            };
            *stand.lock().unwrap_or_else(|e| e.into_inner()) = neu;
            true
        };
        let erst = gemeinsam::stempel(&ordner);
        // None: noch nie gelesen, etwa weil gerade ein anderes Programm daran war
        let mut marke = lesen(&stand, &ordner).then_some(erst);
        let Some(anlegen) = anlegen else { return a };
        let (tx, rx): (Sender<Vec<Tat>>, Receiver<Vec<Tat>>) = channel();
        a.auftrag = Some(tx);
        a.faden = Some(std::thread::spawn(move || {
            loop {
                let t = rx.recv_timeout(Duration::from_millis(700));
                let mut fehler = None;
                if let Ok(t) = &t {
                    // Belegt heisst: gleich noch einmal, ein paar Mal lohnt es sich
                    for _ in 0..4 {
                        fehler = tun(&ordner, &anlegen, t).err();
                        if fehler != Some(Fehler::Belegt) {
                            break;
                        }
                    }
                }
                let jetzt = gemeinsam::stempel(&ordner);
                if (marke != Some(jetzt) || t.is_ok()) && lesen(&stand, &ordner) {
                    marke = Some(jetzt);
                }
                if let Some(e) = fehler {
                    stand.lock().unwrap_or_else(|e| e.into_inner()).fehler = Some(satz(&e));
                }
                if t.is_ok() {
                    offen.fetch_sub(1, Ordering::SeqCst);
                }
                if matches!(t, Err(RecvTimeoutError::Disconnected)) {
                    return;
                }
            }
        }));
        a
    }
    pub fn stand(&self) -> Stand {
        self.stand.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn fehler_holen(&self) -> Option<String> {
        self.stand.lock().unwrap_or_else(|e| e.into_inner()).fehler.take()
    }
    /// Noch nicht alles geschrieben: Was in der Datei steht, ist dann schon ueberholt
    pub fn beschaeftigt(&self) -> bool {
        self.offen.load(Ordering::SeqCst) > 0
    }
    pub fn geben(&self, t: Vec<Tat>) {
        if let Some(a) = self.auftrag.as_ref().filter(|_| !t.is_empty()) {
            self.offen.fetch_add(1, Ordering::SeqCst);
            if a.send(t).is_err() {
                self.offen.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }
    /// Schreibt noch zu Ende, was offen ist
    pub fn beenden(&mut self) {
        self.auftrag = None;
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
    }
}
fn tun(ordner: &std::path::Path, anlegen: &Felder, taten: &[Tat]) -> Result<(), Fehler> {
    gemeinsam::aendern(ordner, Some(anlegen), |g| {
        for t in taten {
            match t {
                Tat::Feld(None, n, w) => g.feld(n, w.clone()),
                Tat::Feld(Some(k), n, w) => g.abweichen(k, n, w.clone()),
                Tat::Folgen(k, an) => g.folgen(k, *an),
                Tat::AusnahmenWeg(k) => g.ausnahmen_weg(k),
            }
        }
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn felder(v: Value) -> Felder {
        v.as_object().unwrap().clone()
    }
    #[test]
    fn schreibt_zu_ende_und_laesst_kaputtes_liegen() {
        let o = std::env::temp_dir().join(format!("lunox-capture-abgleich-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let vor = felder(json!({"hell": false, "farbton": 0.0}));
        // Nur lesen legt nichts an
        assert!(Abgleich::starten(o.clone(), None).stand().g.is_none() && !o.exists());
        let mut a = Abgleich::starten(o.clone(), Some(vor.clone()));
        // Auch mit Erlaubnis zum Schreiben entsteht erst etwas, wenn jemand etwas umstellt
        std::thread::sleep(Duration::from_millis(50));
        assert!(!o.exists());
        a.geben(vec![Tat::Feld(None, "farbton".into(), json!(218.0)), Tat::Feld(Some("Lunox-Week".into()), "hell".into(), json!(true)), Tat::Folgen("Lunox-Week".into(), true)]);
        a.beenden();
        assert!(!a.beschaeftigt());
        let g = a.stand().g.unwrap();
        assert_eq!(Value::Object(g.look("Lunox-Week", &vor)), json!({"hell": true, "farbton": 218.0}));
        assert_eq!(Value::Object(g.look_fuer_alle(&vor)), json!({"hell": false, "farbton": 218.0}));
        std::fs::write(o.join("gemeinsam.json"), "{halb").unwrap();
        let mut a = Abgleich::starten(o.clone(), Some(vor));
        a.geben(vec![Tat::Feld(None, "farbton".into(), json!(20.0))]);
        a.beenden();
        assert!(a.fehler_holen().is_some() && std::fs::read(o.join("gemeinsam.json")).unwrap() == b"{halb");
        let _ = std::fs::remove_dir_all(o);
    }
}
