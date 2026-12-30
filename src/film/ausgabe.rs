//! Der bearbeitete Clip als neue Datei. Das Original bleibt, wie es ist.

use super::bauer::Bauer;
use super::lesen::{Leser, TonLeser};
use super::{Form, Plan};
use crate::aufnahme::bild::{karte, Wandler};
use crate::aufnahme::chip::Chip;
use crate::aufnahme::datei::{ganz, Schreiber, Zu};
use crate::aufnahme::ring::{Auszug, Paket, Stueck};
use crate::aufnahme::{windows_bereit, Clip, Erg, Wo, SEKUNDE};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Discord nimmt ohne Abo 10 MB je Datei
pub const KLEIN: u64 = 10_000_000;

#[derive(Default)]
pub struct Fortschritt {
    /// In Tausendsteln
    pub steht: AtomicU32,
    pub abbruch: AtomicBool,
}
pub struct Ausgabe {
    pub f: Arc<Fortschritt>,
    faden: std::thread::JoinHandle<Erg<Clip>>,
}
impl Ausgabe {
    pub fn starten(quelle: PathBuf, plan: Plan, ziel: PathBuf, wecken: impl Fn() + Send + 'static) -> Self {
        let f = Arc::new(Fortschritt::default());
        let g = f.clone();
        let faden = std::thread::spawn(move || {
            let r = ausgeben(&quelle, &plan, &ziel, &g);
            wecken();
            r
        });
        Self { f, faden }
    }
    pub fn vorbei(&self) -> bool {
        self.faden.is_finished()
    }
    pub fn ergebnis(self) -> Erg<Clip> {
        self.faden.join().unwrap_or_else(|_| Err("Beim Ausgeben ist etwas abgestürzt. Das Original ist unverändert.".into()))
    }
}

/// Bits fuer das Bild, damit die Datei unter `KLEIN` bleibt. Fehler: So lang passt es nicht einmal mit dem schlechtesten Bild
fn klein_kbit(versuch: usize, sekunden: f64, ton: bool) -> Erg<u32> {
    const WENIGST: f64 = 150.0;
    // Der Ton braucht 192 kbit, ein Rest bleibt fuer die Datei selbst
    let ton = if ton { 200.0 } else { 0.0 };
    let platz = |v: usize| KLEIN as f64 * [0.90, 0.72, 0.5][v] * 8.0 / 1000.0;
    let s = platz(0) / (WENIGST + ton);
    if sekunden > s {
        return Err(format!("Unter 10 MB passen höchstens {}:{:02} Minuten. Kürze den Clip oder schalte „Klein für Discord“ aus.", s as u32 / 60, s as u32 % 60));
    }
    Ok((platz(versuch) / sekunden - ton).clamp(WENIGST, 20_000.0) as u32)
}

pub fn ausgeben(quelle: &Path, plan: &Plan, ziel: &Path, f: &Fortschritt) -> Erg<Clip> {
    windows_bereit();
    for versuch in 0..3 {
        let c = ganz(einmal(quelle, plan, ziel, f, versuch), ziel)?;
        if !plan.klein || c.bytes <= KLEIN {
            f.steht.store(1000, Relaxed);
            return Ok(c);
        }
        // Der Chip hat mehr genommen als erlaubt: noch einmal kleiner, an dieselbe Stelle
        let _ = std::fs::remove_file(ziel);
    }
    Err("Das wird nicht kleiner als 10 MB. Kürze den Clip oder schalte „Klein für Discord“ aus.".into())
}
fn einmal(quelle: &Path, plan: &Plan, ziel: &Path, f: &Fortschritt, versuch: usize) -> Erg<Zu> {
    let k = karte(false)?;
    let mut l = Leser::neu(&k, quelle)?;
    let g = plan.ziel(l.groesse);
    let mut fps = (l.fps.round() as u32).clamp(10, 120);
    // Handys und Discord zeigen hoechstens 60
    if plan.form != Form::Original || plan.klein {
        fps = fps.min(60);
    }
    if plan.klein && plan.bis - plan.von > 45.0 {
        fps = fps.min(30);
    }
    let mit_ton = l.ton && plan.laut > 0.0;
    let kbit = if plan.klein {
        klein_kbit(versuch, (plan.bis - plan.von).max(0.1), mit_ton)?
    } else {
        ((g.0 as f64 * g.1 as f64 * fps.min(90) as f64 * 0.17 / 1000.0) as u32).clamp(8_000, 120_000)
    };
    let mut bauer = Bauer::neu(&k)?;
    let wandler = Wandler::neu(&k, g, fps)?;
    let mut chip = Chip::neu(&k.manager, g.0, g.1, fps, kbit)?;
    let mut ton = if mit_ton { Some(TonLeser::neu(quelle, plan.von)?) } else { None };
    let (von, bis) = ((plan.von * SEKUNDE as f64) as i64, (plan.bis * SEKUNDE as f64) as i64);
    let takt = SEKUNDE / fps as i64;

    l.zu(plan.von)?;
    let mut datei: Option<Schreiber> = None;
    let mut fertig: Vec<Paket> = Vec::new();
    let mut n = 0i64;
    // Haengt an, was der Chip schon herausgegeben hat, und den Ton bis dorthin
    let mut ablegen = |fertig: &mut Vec<Paket>, kopf: Arc<[u8]>, schluss: bool| -> Erg<()> {
        let Some(letzte) = fertig.last().map(|p| p.zeit) else { return Ok(()) };
        let mut a = Auszug { bild: std::mem::take(fertig), kopf, groesse: g, ..Default::default() };
        while let Some(t) = &mut ton {
            let Some((zeit, mut werte)) = t.naechstes()? else {
                ton = None;
                break;
            };
            if plan.laut != 1.0 {
                werte.iter_mut().for_each(|w| *w = (*w as f32 * plan.laut).clamp(-32768.0, 32767.0) as i16);
            }
            let zeit = zeit - von;
            a.ton[0].push(Stueck { zeit, werte: werte.into() });
            if zeit > letzte + takt {
                break;
            }
        }
        if datei.is_none() {
            datei = Some(Schreiber::neu(&a, ziel, fps, kbit, mit_ton, false)?);
        }
        if let Some(d) = &mut datei {
            d.dazu(&a, if schluss { bis - von } else { letzte })?;
        }
        Ok(())
    };
    while let Some((zeit, bild)) = l.naechstes()? {
        if f.abbruch.load(Relaxed) {
            return Err("Abgebrochen. Das Original ist unverändert.".into());
        }
        let ab = (zeit * SEKUNDE as f64) as i64 - von;
        // Das Bild gehoert zu dem Platz, der ihm am naechsten liegt; doppelte fallen weg
        let platz = (ab + takt / 2).div_euclid(takt);
        if platz < n {
            continue;
        }
        if ab >= bis - von {
            break;
        }
        let t = bauer.bauen(bild, plan, zeit, g)?;
        let seit = Instant::now();
        let probe = loop {
            chip.holen(|p| fertig.push(Paket { zeit: p.zeit, voll: p.voll, daten: p.daten }))?;
            if chip.frei() {
                if let Some(s) = wandler.wandeln(t, (g.0 as i32, g.1 as i32))? {
                    break s;
                }
            }
            if seit.elapsed().as_secs() > 10 {
                return Err("Der Video-Chip antwortet nicht mehr.".into());
            }
            std::thread::sleep(Duration::from_micros(300));
        };
        unsafe {
            // Eine Luecke am Anfang gibt es nicht: das erste Bild beginnt bei null
            probe.SetSampleTime(if n == 0 { 0 } else { platz * SEKUNDE / fps as i64 }).wo("Zeit")?;
            probe.SetSampleDuration(takt).wo("Zeit")?;
        }
        chip.geben(&probe)?;
        n = platz + 1;
        f.steht.store((ab.max(0) as f64 / (bis - von).max(1) as f64 * 990.0) as u32, Relaxed);
        if fertig.len() >= 30 {
            ablegen(&mut fertig, chip.kopf(), false)?;
        }
    }
    chip.leeren(|p| fertig.push(Paket { zeit: p.zeit, voll: p.voll, daten: p.daten }))?;
    ablegen(&mut fertig, chip.kopf(), true)?;
    Ok(datei.ok_or("In diesem Stück ist kein Bild.")?.schliessen())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unter_10_mb_oder_gar_nicht() {
        assert_eq!(klein_kbit(0, 60.0, true), Ok(1000));
        assert_eq!(klein_kbit(2, 60.0, false), Ok(666));
        assert_eq!(klein_kbit(0, 0.1, true), Ok(20_000));
        // Mit Ton ist frueher Schluss
        assert!(klein_kbit(0, 205.0, true).is_ok() && klein_kbit(0, 480.0, false).is_ok());
        assert!(klein_kbit(0, 206.0, true).unwrap_err().contains("3:25 Minuten"));
        // Beim naechsten Versuch zaehlt nur noch, was herauskommt
        assert_eq!(klein_kbit(2, 200.0, true), Ok(150));
    }
}
