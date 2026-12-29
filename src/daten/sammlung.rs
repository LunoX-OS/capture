//! Was in den Ordnern liegt. Nachgesehen wird nebenher, und nur solange man das Fenster sieht.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Clone, Debug, PartialEq)]
pub struct Datei {
    pub pfad: PathBuf,
    /// Ohne Endung
    pub name: String,
    pub zeit: SystemTime,
    pub bytes: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stand {
    pub clips: Arc<Vec<Datei>>,
    pub bilder: Arc<Vec<Datei>>,
    /// Einmal wurde schon nachgesehen
    pub da: bool,
}
pub struct Sammlung {
    stand: Arc<Mutex<Stand>>,
    ordner: Arc<Mutex<[PathBuf; 2]>>,
    sichtbar: Arc<AtomicBool>,
    stoss: Sender<()>,
}
/// Neueste zuerst. Was gerade erst geschrieben wird, fehlt noch.
fn lesen(o: &Path, endungen: &[&str]) -> Vec<Datei> {
    let mut v: Vec<Datei> = std::fs::read_dir(o)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let pfad = e.path();
            let endung = pfad.extension()?.to_str()?.to_lowercase();
            let name = pfad.file_stem()?.to_string_lossy().into_owned();
            let m = e.metadata().ok()?;
            (endungen.contains(&endung.as_str()) && !name.ends_with(".teil") && m.is_file() && m.len() > 0).then_some(())?;
            Some(Datei { name, zeit: m.modified().ok()?, bytes: m.len(), pfad })
        })
        .collect();
    v.sort_by(|a, b| b.zeit.cmp(&a.zeit).then_with(|| a.name.cmp(&b.name)));
    v
}
fn beide(o: &[PathBuf; 2]) -> Stand {
    Stand { clips: Arc::new(lesen(&o[0], &["mp4"])), bilder: Arc::new(lesen(&o[1], &["png", "jpg", "jpeg"])), da: true }
}
impl Sammlung {
    pub fn starten(ordner: [PathBuf; 2], sofort: bool, wecken: impl Fn() + Send + 'static) -> Self {
        let (stoss, her) = channel();
        let stand = Arc::new(Mutex::new(if sofort { beide(&ordner) } else { Stand::default() }));
        let s = Self { stand: stand.clone(), ordner: Arc::new(Mutex::new(ordner)), sichtbar: Arc::new(AtomicBool::new(true)), stoss };
        let (ordner, sichtbar) = (s.ordner.clone(), s.sichtbar.clone());
        std::thread::spawn(move || loop {
            if sichtbar.load(Relaxed) {
                let o = ordner.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let neu = beide(&o);
                let mut s = stand.lock().unwrap_or_else(|e| e.into_inner());
                if *s != neu {
                    *s = neu;
                    drop(s);
                    wecken();
                }
            }
            if her.recv_timeout(Duration::from_millis(1500)) == Err(RecvTimeoutError::Disconnected) {
                return;
            }
        });
        s
    }
    pub fn stand(&self) -> Stand {
        self.stand.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn ordner_setzen(&self, o: [PathBuf; 2]) {
        *self.ordner.lock().unwrap_or_else(|e| e.into_inner()) = o;
        self.anstossen();
    }
    pub fn anstossen(&self) {
        let _ = self.stoss.send(());
    }
    pub fn sichtbar_setzen(&self, an: bool) {
        self.sichtbar.store(an, Relaxed);
        if an {
            self.anstossen();
        }
    }
}

// ---------- Texte ----------
fn tag(t: SystemTime) -> chrono::DateTime<chrono::Local> {
    t.into()
}
/// „Heute“, „Gestern“, „Montag, 21. Dezember“
pub fn tagname(t: SystemTime) -> String {
    const TAGE: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
    const MONATE: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    use chrono::Datelike;
    let (d, heute) = (tag(t).date_naive(), chrono::Local::now().date_naive());
    match (heute - d).num_days() {
        0 => "Heute".into(),
        1 => "Gestern".into(),
        _ => {
            let kurz = format!("{}, {}. {}", TAGE[d.weekday().num_days_from_monday() as usize], d.day(), MONATE[d.month0() as usize]);
            if d.year() == heute.year() { kurz } else { format!("{kurz} {}", d.year()) }
        }
    }
}
pub fn uhrzeit(t: SystemTime) -> String {
    tag(t).format("%H:%M").to_string()
}
/// Fuer schmale Stellen: „Heute, 16:08“, „15.12.2026, 16:08“
pub fn wann(t: SystemTime) -> String {
    let lang = tagname(t);
    // Nur ausgeschriebene Tage haben ein Komma
    let kurz = if lang.contains(',') { tag(t).format("%d.%m.%Y").to_string() } else { lang };
    format!("{kurz}, {}", uhrzeit(t))
}
/// „14,2 MB“
pub fn groesse(b: u64) -> String {
    let f = b as f64;
    let (z, e) = if f >= 1e9 { (f / 1e9, "GB") } else if f >= 1e6 { (f / 1e6, "MB") } else { (f / 1e3, "KB") };
    if z >= 100.0 || e == "KB" { format!("{z:.0} {e}") } else { format!("{z:.1} {e}").replace('.', ",") }
}
/// „0:07“, „12:30“, „1:02:03“
pub fn dauer(s: f64) -> String {
    let s = s.max(0.0).round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// Zeit und Datum hinten am Namen stehen schon daneben: „Minecraft 2026-12-24 14.31.05“ wird „Minecraft“
pub fn kurzname(n: &str) -> String {
    let w: Vec<&str> = n.split(' ').collect();
    let zahlen = |t: &str, c: char, l: [usize; 3]| { let v: Vec<&str> = t.split(c).collect(); v.len() == 3 && v.iter().zip(l).all(|(z, l)| z.len() == l && z.bytes().all(|b| b.is_ascii_digit())) };
    for i in 1..w.len().saturating_sub(1) {
        if zahlen(w[i], '-', [4, 2, 2]) && zahlen(w[i + 1], '.', [2, 2, 2]) {
            return [&w[..i], &w[i + 2..]].concat().join(" ");
        }
    }
    n.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texte() {
        assert_eq!(kurzname("Minecraft 2026-12-24 14.31.05"), "Minecraft");
        assert_eq!(kurzname("Rocket League 2026-12-24 14.31.05 (2)"), "Rocket League (2)");
        assert_eq!((kurzname("Mein Tor"), kurzname("2026-12-24 14.31.05")), ("Mein Tor".into(), "2026-12-24 14.31.05".into()));
        assert_eq!((groesse(14_230_000), groesse(940), groesse(2_500_000_000)), ("14,2 MB".into(), "1 KB".into(), "2,5 GB".into()));
        assert_eq!((dauer(7.4), dauer(750.0), dauer(3723.0)), ("0:07".into(), "12:30".into(), "1:02:03".into()));
        assert_eq!(tagname(SystemTime::now()), "Heute");
        assert!(wann(SystemTime::now()).starts_with("Heute, "));
        assert_eq!(wann(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(43_200)).len(), "01.01.1970, 13:00".len());
    }
    #[test]
    fn halbe_dateien_fehlen() {
        let o = std::env::temp_dir().join(format!("lunox-capture-sammlung-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        for n in ["a.mp4", "b.teil.mp4", "c.txt", "d.MP4"] {
            std::fs::write(o.join(n), b"x").unwrap();
        }
        std::fs::write(o.join("leer.mp4"), b"").unwrap();
        let mut n: Vec<_> = lesen(&o, &["mp4"]).into_iter().map(|d| d.name).collect();
        n.sort();
        assert_eq!(n, ["a", "d"]);
        let _ = std::fs::remove_dir_all(o);
    }
}
