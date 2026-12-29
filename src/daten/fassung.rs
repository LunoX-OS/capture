//! Neue Fassungen an ihren Platz legen, nach dem Verfahren aus Lunox Deck: erst kopieren und pruefen, dann tauschen.
//! Ein laufendes Programm merkt davon nichts und nimmt die neue Fassung beim naechsten Start.
//! Einstellungen werden nie angefasst, nur die exe.

use super::exe;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, OpenEventW, OpenProcess, ResetEvent, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, PROCESS_SYNCHRONIZE};

pub fn eigene() -> u64 {
    env!("BAU").parse().unwrap_or(0)
}
fn neben(p: &Path, zusatz: &str) -> PathBuf {
    p.with_file_name(format!("{} ({zusatz}).exe", p.file_stem().unwrap_or_default().to_string_lossy()))
}
/// Was von frueheren Wechseln daneben liegt
fn reste(p: &Path) -> impl Iterator<Item = PathBuf> + '_ {
    ["alt", "alt 2", "alt 3", "alt 4", "alt 5", "alt 6", "alt 7", "alt 8", "alt 9", "neu", "laeuft noch"].into_iter().map(|z| neben(p, z))
}
/// Eine exe, die gerade laeuft, laesst Windows nicht zum Schreiben oeffnen
fn gesperrt(p: &Path) -> bool {
    std::fs::OpenOptions::new().write(true).open(p).is_err_and(|e| e.raw_os_error() == Some(32))
}
/// Laeuft noch die vorige Fassung, waehrend die neue schon am Platz liegt?
pub fn wartet(platz: &Path) -> bool {
    reste(platz).any(|p| p.exists() && gesperrt(&p))
}

/// Legt `neu` an den Platz und nimmt es danach aus dem Ordner. Ging etwas schief, bleibt alles, wie es war.
pub fn einspielen(neu: &Path, kennung: &str, bau: u64, platz: &Path) -> Result<(), String> {
    let kopie = neben(platz, "neu");
    let weg = |t: &str| {
        let _ = std::fs::remove_file(&kopie);
        Err(t.to_string())
    };
    if std::fs::copy(neu, &kopie).is_err() {
        return weg("Die neue Fassung lässt sich nicht kopieren.");
    }
    let gleich = matches!((std::fs::read(neu), std::fs::read(&kopie)), (Ok(a), Ok(b)) if a == b);
    if !gleich || exe::lesen(&kopie).is_none_or(|e| e.kennung != kennung || e.bau != bau) {
        return weg("Die Kopie der neuen Fassung ist nicht in Ordnung.");
    }
    let mut alt = None;
    if platz.exists() {
        let Some(a) = reste(platz).filter(|p| *p != kopie).find(|p| !p.exists() || std::fs::remove_file(p).is_ok()) else {
            return weg("Neben dem Programm liegen zu viele alte Fassungen.");
        };
        if std::fs::rename(platz, &a).is_err() {
            return weg("Das Programm lässt sich an diesem Ort nicht ersetzen.");
        }
        alt = Some(a);
    }
    if std::fs::rename(&kopie, platz).is_err() {
        if let Some(a) = alt {
            let _ = std::fs::rename(a, platz);
        }
        return weg("Das Programm lässt sich an diesem Ort nicht ersetzen.");
    }
    let _ = std::fs::remove_file(neu);
    Ok(())
}

/// Raeumt eigene alte Fassungen weg. Was noch laeuft, bleibt.
pub fn aufraeumen() {
    if let Ok(p) = std::env::current_exe() {
        reste(&p).for_each(|r| _ = std::fs::remove_file(r));
    }
}
/// Die neue Fassung raeumt auf, sobald die vorige zu ist
pub fn nachher_aufraeumen(pid: u32) {
    std::thread::spawn(move || {
        // SAFETY: Der Griff gehoert uns und wird geschlossen.
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                WaitForSingleObject(Griff(h).0, 60_000);
            }
        }
        aufraeumen();
    });
}
struct Griff(HANDLE);
impl Drop for Griff {
    fn drop(&mut self) {
        // SAFETY: Jeder Griff steckt nur in einem `Griff`.
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn bereit_name(kennung: &str) -> HSTRING {
    HSTRING::from(format!("Local\\{kennung}-bereit"))
}
/// Die neue Fassung: mein Fenster steht
pub fn bereit(kennung: &str) {
    // SAFETY: Der Griff wird gleich wieder geschlossen.
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &bereit_name(kennung)) {
            let _ = SetEvent(Griff(h).0);
        }
    }
}
/// Startet die Fassung am eigenen Platz und kehrt erst zurueck, wenn ihr Fenster steht.
/// Kommt es nicht, liegt danach wieder die laufende Fassung am Platz.
pub fn neu_starten(kennung: &str, mit: &[String], geduld: Duration) -> Result<(), String> {
    let platz = std::env::current_exe().map_err(|e| e.to_string())?;
    let r = starten(&platz, kennung, mit, geduld);
    if r.is_err() {
        zurueckholen(&platz);
    }
    r
}
/// Der Grafiktreiber ist weg: noch einmal von vorn, ohne auf die Neue zu warten
pub fn von_vorn(mit: &[String]) -> bool {
    std::env::current_exe().is_ok_and(|e| std::process::Command::new(e).args(mit).args(["--nach", &std::process::id().to_string()]).spawn().is_ok())
}
/// Womit dieses Programm gestartet wurde, fuer den naechsten Start
pub fn startworte() -> Vec<String> {
    let mut mit: Vec<String> = std::env::args().skip(1).collect();
    if let Some(i) = mit.iter().position(|a| a == "--nach") {
        mit.drain(i..(i + 2).min(mit.len()));
    }
    mit
}
/// Wo liegt die Fassung `bau`, seit eine andere ihren Platz hat? Fremdes mit passendem Namen zaehlt nicht
fn vorige(platz: &Path, bau: u64) -> Option<PathBuf> {
    reste(platz).find(|p| exe::lesen(p).is_some_and(|e| e.kennung == crate::name::KENNUNG && e.bau == bau))
}
fn zurueckholen(platz: &Path) {
    if let Some(alt) = vorige(platz, eigene()) {
        let _ = std::fs::remove_file(platz);
        if std::fs::rename(&alt, platz).is_err() {
            let _ = std::fs::copy(&alt, platz);
        }
    }
}
fn starten(exe: &Path, kennung: &str, mit: &[String], geduld: Duration) -> Result<(), String> {
    // SAFETY: Der Griff lebt bis zum Ende der Funktion.
    let h = unsafe {
        let h = Griff(CreateEventW(None, true, false, &bereit_name(kennung)).map_err(|e| e.message())?);
        let _ = ResetEvent(h.0);
        h
    };
    let mut k = std::process::Command::new(exe).args(mit).args(["--nach", &std::process::id().to_string()]).spawn().map_err(|_| "Die neue Fassung lässt sich nicht starten, die bisherige bleibt.".to_string())?;
    let seit = Instant::now();
    while seit.elapsed() < geduld {
        if unsafe { WaitForSingleObject(h.0, 200) } == WAIT_OBJECT_0 {
            return Ok(());
        }
        if let Ok(Some(_)) = k.try_wait() {
            return Err("Die neue Fassung ist gleich wieder zugegangen, die bisherige bleibt.".into());
        }
    }
    // Nur der selbst gestartete Versuch
    let _ = k.kill();
    let _ = k.wait();
    Err("Die neue Fassung hat kein Fenster gezeigt, die bisherige bleibt.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ordner(n: &str) -> PathBuf {
        let o = std::env::temp_dir().join(format!("lunox-capture-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(o.join("Neu")).unwrap();
        o
    }
    #[test]
    fn tauscht_nur_heile_dateien() {
        let o = ordner("tausch");
        let (platz, neu) = (o.join("P.exe"), o.join("Neu/P.exe"));
        std::fs::write(&platz, b"alt").unwrap();
        std::fs::write(&neu, b"kein Programm").unwrap();
        assert!(einspielen(&neu, "Lunox-Capture", 7, &platz).is_err());
        assert!(std::fs::read(&platz).unwrap() == b"alt" && neu.exists() && !neben(&platz, "neu").exists());
        // Diese Testdatei ist ein echtes Programm mit Kennung und Alter
        std::fs::copy(std::env::current_exe().unwrap(), &neu).unwrap();
        assert!(einspielen(&neu, "Lunox-PC", eigene(), &platz).is_err());
        assert!(einspielen(&neu, crate::name::KENNUNG, eigene(), &platz).is_ok());
        assert!(!neu.exists() && exe::lesen(&platz).unwrap().bau == eigene());
        assert_eq!(std::fs::read(neben(&platz, "alt")).unwrap(), b"alt");
        assert!(!wartet(&platz));
        let _ = std::fs::remove_dir_all(o);
    }
    #[test]
    fn installiert_auch_wo_noch_nichts_liegt() {
        let o = ordner("erst");
        std::fs::copy(std::env::current_exe().unwrap(), o.join("Neu/P.exe")).unwrap();
        assert!(einspielen(&o.join("Neu/P.exe"), crate::name::KENNUNG, eigene(), &o.join("P.exe")).is_ok());
        assert!(o.join("P.exe").exists() && !neben(&o.join("P.exe"), "alt").exists());
        let _ = std::fs::remove_dir_all(o);
    }
    #[test]
    fn holt_nur_die_eigene_fassung_zurueck() {
        let o = ordner("zurueck");
        let platz = o.join("P.exe");
        std::fs::write(&platz, b"neu und kaputt").unwrap();
        std::fs::write(neben(&platz, "alt"), b"fremd").unwrap();
        zurueckholen(&platz);
        assert_eq!(std::fs::read(&platz).unwrap(), b"neu und kaputt");
        std::fs::copy(std::env::current_exe().unwrap(), neben(&platz, "alt 2")).unwrap();
        assert_eq!(vorige(&platz, eigene() + 1), None);
        zurueckholen(&platz);
        assert_eq!(exe::lesen(&platz).unwrap().bau, eigene());
        assert_eq!(std::fs::read(neben(&platz, "alt")).unwrap(), b"fremd");
        let _ = std::fs::remove_dir_all(o);
    }
    #[test]
    fn laufendes_ist_gesperrt() {
        assert!(gesperrt(&std::env::current_exe().unwrap()));
    }
}
