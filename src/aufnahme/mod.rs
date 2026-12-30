//! Aufnahme: Das Bild bleibt auf der Grafikkarte. Windows gibt es heraus (kein Eingriff ins Spiel), der Bildwandler der Karte
//! macht daraus NV12, ihr eigener Video-Chip packt es ein. Nur das fertige, kleine Ergebnis kommt in den Arbeitsspeicher,
//! dort liegen immer die letzten Sekunden bereit. Ein Clip ist eine Abschrift davon, ohne noch einmal zu rechnen.

pub mod bild;
pub mod chip;
pub mod datei;
pub mod mp4;
pub mod ring;
pub mod ton;

pub use datei::Clip;
use windows::Win32::Media::MediaFoundation::{MFStartup, MFSTARTUP_FULL, MF_VERSION};
use ring::Ring;
#[cfg(test)]
use ring::Paket;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

pub type Erg<T> = Result<T, String>;

/// Fehler mit der Stelle, an der es klemmt
pub trait Wo<T> {
    fn wo(self, was: &str) -> Erg<T>;
}
impl<T> Wo<T> for windows::core::Result<T> {
    fn wo(self, was: &str) -> Erg<T> {
        self.map_err(|e| format!("{was}: {} ({:08x})", e.message().trim(), e.code().0))
    }
}

/// Zeit in 100 ns, dieselbe Uhr wie bei Bild und Ton von Windows
pub fn jetzt() -> i64 {
    static TAKT: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let f = *TAKT.get_or_init(|| {
        let mut f = 0;
        let _ = unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    let mut t = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    (t as i128 * 10_000_000 / f as i128) as i64
}
pub const SEKUNDE: i64 = 10_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quelle {
    /// Fenster (HWND): nur dieses, auch wenn etwas davor liegt
    Fenster(isize),
    /// Bildschirm (HMONITOR)
    Schirm(isize),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ton {
    Aus,
    /// Alles, was aus den Lautsprechern kommt
    Alles,
    /// Nur dieses Programm und was es gestartet hat
    Programm(u32),
}
/// Wie viel Platz das Bild bekommt
#[derive(Clone, Copy, Debug)]
pub enum Rate {
    Mbit(u32),
    /// Stufe aus den Einstellungen. Gerechnet wird mit der wirklichen Bildgroesse, denn manches Spiel startet klein und geht dann ins Vollbild
    Guete(u32),
}
#[derive(Clone, Debug)]
pub struct Vorgabe {
    pub quelle: Quelle,
    /// Hoechstens so viele Zeilen, kleiner wird nie vergroessert
    pub hoehe: u32,
    pub fps: u32,
    pub rate: Rate,
    /// So viele Sekunden bleiben bereit
    pub sekunden: u32,
    pub ton: Ton,
    pub mikro: bool,
    pub zeiger: bool,
}

impl Vorgabe {
    fn kbit(&self, (b, h): (u32, u32)) -> u32 {
        1000 * match self.rate {
            Rate::Mbit(m) => m,
            Rate::Guete(g) => crate::einstellungen::mbit(g, self.fps, b, h),
        }
    }
    fn mit_ton(&self) -> bool {
        self.ton != Ton::Aus || self.mikro
    }
}

/// Zaehler fuer Anzeige und Messung
#[derive(Default)]
pub struct Zaehler {
    pub bilder: AtomicU64,
    /// Takte, zu denen es kein neues Bild gab: das vorige gilt weiter
    pub gleich: AtomicU64,
    /// Takte, die ausgefallen sind
    pub verloren: AtomicU64,
    pub bytes: AtomicU64,
}
#[derive(Clone, Debug, Default)]
pub struct Lage {
    pub laeuft: bool,
    pub fehler: Option<String>,
    pub groesse: (u32, u32),
    pub chip: String,
}

pub(crate) struct Gemeinsam {
    pub v: Vorgabe,
    pub ring: Mutex<Ring>,
    pub lage: Mutex<Lage>,
    pub z: Zaehler,
    pub stopp: AtomicBool,
}
impl Gemeinsam {
    fn fehler(&self, e: String) {
        let mut l = self.lage.lock().unwrap();
        l.laeuft = false;
        l.fehler.get_or_insert(e);
    }
}

pub struct Aufnahme {
    g: Arc<Gemeinsam>,
    faeden: Vec<JoinHandle<()>>,
}
/// Media Foundation und COM bleiben bis zum Programmende an. Sonst entlaedt Windows den Treiber des
/// Video-Chips nach dem letzten Faden, waehrend dessen eigene Faeden noch laufen, und das Programm stuerzt ab.
pub fn windows_bereit() {
    static EINMAL: std::sync::Once = std::sync::Once::new();
    EINMAL.call_once(|| unsafe {
        let _ = windows::Win32::System::Com::CoIncrementMTAUsage();
        let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL);
    });
}

impl Aufnahme {
    pub fn starten(v: Vorgabe) -> Self {
        windows_bereit();
        let g = Arc::new(Gemeinsam { ring: Mutex::new(Ring::neu(v.sekunden)), lage: Default::default(), z: Default::default(), stopp: AtomicBool::new(false), v });
        let mut faeden = Vec::new();
        let faden = |name: &str, f: Box<dyn FnOnce() + Send>| std::thread::Builder::new().name(name.into()).spawn(f).expect("Faden");
        let b = g.clone();
        faeden.push(faden("bild", Box::new(move || {
            if let Err(e) = bild::laufen(&b) {
                b.fehler(e);
            }
        })));
        for (spur, ton) in [(0, g.v.ton), (1, if g.v.mikro { Ton::Alles } else { Ton::Aus })] {
            if ton != Ton::Aus {
                let t = g.clone();
                // Ohne Ton geht die Aufnahme weiter
                faeden.push(faden("ton", Box::new(move || ton::laufen(&t, spur, ton))));
            }
        }
        Self { g, faeden }
    }
    pub fn lage(&self) -> Lage {
        self.g.lage.lock().unwrap().clone()
    }
    pub fn zaehler(&self) -> &Zaehler {
        &self.g.z
    }
    /// Bytes im Arbeitsspeicher und Sekunden, die bereitliegen
    pub fn bereit(&self) -> (usize, f32) {
        self.g.ring.lock().unwrap().fuellung()
    }
    /// Die letzten Sekunden als Datei. Kostet fast nichts und haelt die Aufnahme nicht an; darf in einem eigenen Faden laufen.
    pub fn clip(&self, sekunden: f32, ziel: &Path) -> Erg<Clip> {
        self.clipper()(sekunden, ziel.to_path_buf())
    }
    pub fn clipper(&self) -> impl Fn(f32, PathBuf) -> Erg<Clip> + Send + 'static {
        let g = self.g.clone();
        move |sekunden, ziel| {
            let bis = jetzt();
            let a = g.ring.lock().unwrap().auszug(bis - (sekunden as f64 * SEKUNDE as f64) as i64);
            datei::schreiben(&a, &ziel, g.v.fps, g.v.kbit(a.groesse), g.v.mit_ton())
        }
    }
    /// Ab jetzt alles in eine Datei, bis `Mitschnitt::stopp`. Der Vorrat laeuft daneben weiter.
    pub fn mitschneiden(&self, ziel: PathBuf) -> Mitschnitt {
        let (g, ende, seit) = (self.g.clone(), Arc::new(AtomicBool::new(false)), jetzt());
        let e = ende.clone();
        let faden = std::thread::Builder::new().name("mitschnitt".into()).spawn(move || mitschnitt(&g, &e, seit, &ziel)).expect("Faden");
        Mitschnitt { ende, faden }
    }
    pub fn beenden(mut self) {
        self.schluss();
    }
    fn schluss(&mut self) {
        self.g.stopp.store(true, Relaxed);
        for f in self.faeden.drain(..) {
            let _ = f.join();
        }
    }
}
impl Drop for Aufnahme {
    fn drop(&mut self) {
        self.schluss();
    }
}

/// Eine Aufnahme ohne feste Laenge
pub struct Mitschnitt {
    ende: Arc<AtomicBool>,
    faden: JoinHandle<Erg<Lang>>,
}
/// Was dabei herauskam. Mehrere Dateien sind es, wenn sich unterwegs die Groesse des Fensters geaendert hat.
#[derive(Debug)]
pub struct Lang {
    pub clips: Vec<Clip>,
    /// Warum sie von selbst aufgehoert hat, wenn etwas schiefging
    pub grund: Option<String>,
}
impl Mitschnitt {
    /// Von selbst zu Ende, weil das Fenster weg ist oder etwas schiefging
    pub fn vorbei(&self) -> bool {
        self.faden.is_finished()
    }
    /// Wartet, bis die Datei fertig ist
    pub fn stopp(self) -> Erg<Lang> {
        self.ende.store(true, Relaxed);
        self.faden.join().unwrap_or_else(|_| Err("Die Aufnahme ist abgestürzt.".into()))
    }
}
/// So viel bleibt auf der Platte frei, damit sich die Aufnahme noch abschliessen laesst und Windows Luft hat
const RESERVE: u64 = 1_000_000_000;
/// Freie Bytes dort, wo die Datei hinkommt. None: Windows sagt es nicht
fn frei(ziel: &Path) -> Option<u64> {
    let da = ziel.ancestors().skip(1).find(|p| p.is_dir())?;
    let mut n = 0;
    unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&windows::core::HSTRING::from(da), Some(&mut n), None, None) }.ok()?;
    Some(n)
}
fn mitschnitt(g: &Gemeinsam, ende: &AtomicBool, seit: i64, ziel: &Path) -> Erg<Lang> {
    let (mut zu, mut offen) = (Vec::new(), None);
    // Was bis zu einem Fehler geschrieben ist, bleibt erhalten
    let mut grund = mitschreiben(g, ende, seit, ziel, &mut zu, &mut offen).err().or_else(|| g.lage.lock().unwrap().fehler.clone());
    zu.extend(offen.map(|(s, _)| s.schliessen()));
    let mut clips = Vec::new();
    for z in zu {
        match z.fertig() {
            Ok(c) => clips.push(c),
            Err(e) => _ = grund.get_or_insert(e),
        }
    }
    if clips.is_empty() { Err(grund.unwrap_or("Es ist nichts aufgenommen worden.".into())) } else { Ok(Lang { clips, grund }) }
}
fn mitschreiben(g: &Gemeinsam, ende: &AtomicBool, seit: i64, ziel: &Path, zu: &mut Vec<datei::Zu>, offen: &mut Option<(datei::Schreiber, u32)>) -> Erg<()> {
    let mut bild = seit - 1;
    let mut ton = [seit - SEKUNDE; 2];
    loop {
        if frei(ziel).is_some_and(|f| f < RESERVE) {
            return Err("Auf dem Laufwerk für Clips ist weniger als 1 GB frei.".into());
        }
        let schluss = ende.load(Relaxed) || g.stopp.load(Relaxed) || g.lage.lock().unwrap().fehler.is_some();
        let (a, stand) = {
            let r = g.ring.lock().unwrap();
            (r.neues(bild, ton), r.stand)
        };
        if offen.as_ref().is_some_and(|(_, s)| *s != stand) {
            // Den richtigen Namen gibt es erst am Schluss. Das dauert bei grossen Dateien, und hier geht es gleich weiter
            zu.push(offen.take().unwrap().0.schliessen());
        }
        let mut a = a;
        if offen.is_none() {
            // Eine Datei beginnt mit einem vollstaendigen Bild, davon kommt jede Sekunde eins
            let n = a.bild.iter().position(|p| p.voll).unwrap_or(a.bild.len());
            a.bild.drain(..n);
            if !a.bild.is_empty() && !a.kopf.is_empty() {
                let z = if zu.is_empty() { ziel.to_path_buf() } else { ziel.with_file_name(format!("{} Teil {}.mp4", ziel.file_stem().unwrap_or_default().to_string_lossy(), zu.len() + 1)) };
                *offen = Some((datei::Schreiber::neu(&a, &z, g.v.fps, g.v.kbit(a.groesse), g.v.mit_ton(), true)?, stand));
            }
        }
        if let Some((s, _)) = offen {
            // Ton darf eine halbe Sekunde spaeter eintreffen als sein Bild
            s.dazu(&a, if schluss { i64::MAX } else { jetzt() - SEKUNDE / 2 })?;
            bild = a.bild.last().map_or(bild, |p| p.zeit);
            for (z, n) in ton.iter_mut().zip(&a.ton) {
                *z = n.last().map_or(*z, |s| s.zeit);
            }
        }
        if schluss || !g.lage.lock().unwrap().laeuft && jetzt() - seit > 5 * SEKUNDE {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TAKT: i64 = SEKUNDE / 30;
    /// Zwei Sekunden Testbild, 64 mal 64, jede Sekunde ein volles Bild
    fn fuellen(g: &Gemeinsam, seit: i64) {
        let d = include_bytes!("probe.h264");
        let teile = |d: &[u8], art: fn(u8) -> bool| -> Vec<usize> { (0..d.len() - 3).filter(|i| d[*i..i + 3] == [0, 0, 1] && art(d[i + 3] & 31)).collect() };
        // 9 beginnt ein Bild, 7 und 8 sind der Kopf, 5 ist ein volles Bild
        let mut ab = teile(d, |a| a == 9);
        ab.push(d.len());
        let mut r = g.ring.lock().unwrap();
        r.von_vorn((64, 64));
        r.kopf = d[teile(d, |a| a == 7)[0]..teile(d, |a| a == 5)[0]].into();
        for (n, b) in (0..).zip(ab.windows(2)) {
            r.bild_dazu(Paket { zeit: seit + n * TAKT, voll: n % 30 == 0, daten: d[b[0]..b[1]].into() });
        }
    }
    fn gemeinsam() -> Gemeinsam {
        windows_bereit();
        let v = Vorgabe { quelle: Quelle::Schirm(0), hoehe: 64, fps: 30, rate: Rate::Mbit(1), sekunden: 10, ton: Ton::Alles, mikro: false, zeiger: false };
        let g = Gemeinsam { ring: Mutex::new(Ring::neu(10)), lage: Default::default(), z: Default::default(), stopp: AtomicBool::new(false), v };
        fuellen(&g, jetzt());
        g
    }
    fn heil(c: &Clip) -> bool {
        // Diese Tabelle hat nur das Verzeichnis, das am Schluss dazukommt
        let d = std::fs::read(&c.pfad).unwrap();
        (c.sekunden - 2.0).abs() < 0.01 && c.bytes == d.len() as u64 && d.windows(4).any(|w| w == b"co64")
    }
    #[test]
    fn lange_aufnahme_bleibt_auch_bei_fehlern() {
        use std::os::windows::fs::OpenOptionsExt;
        // Der Baurechner hat vielleicht kein Medienpaket
        if crate::fehlt(&["mfplat.dll", "mfreadwrite.dll"]) {
            return;
        }
        let o = std::env::temp_dir().join(format!("lunox-capture-lang-{}", std::process::id()));
        let namen = || { let mut n: Vec<_> = std::fs::read_dir(&o).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); n.sort(); n };
        // Von Hand beendet
        let (g, ende) = (gemeinsam(), AtomicBool::new(true));
        let l = mitschnitt(&g, &ende, 0, &o.join("a.mp4")).unwrap();
        assert!(l.clips.len() == 1 && l.grund.is_none() && heil(&l.clips[0]), "{l:?}");
        // Der Video-Chip faellt aus
        let g = gemeinsam();
        g.fehler("Chip weg".into());
        let l = mitschnitt(&g, &AtomicBool::new(false), 0, &o.join("b.mp4")).unwrap();
        assert!(l.clips.len() == 1 && l.grund.as_deref() == Some("Chip weg") && heil(&l.clips[0]), "{l:?}");
        // Unterwegs aendert sich zweimal die Groesse, und die dritte Datei laesst sich nicht anlegen
        let gesperrt = std::fs::OpenOptions::new().write(true).create_new(true).share_mode(0).open(o.join("c Teil 3.teil.mp4")).unwrap();
        let g = gemeinsam();
        g.lage.lock().unwrap().laeuft = true;
        let (ab, ende) = (jetzt(), AtomicBool::new(false));
        let l = std::thread::scope(|s| {
            let f = s.spawn(|| mitschnitt(&g, &ende, ab - SEKUNDE, &o.join("c.mp4")));
            for n in 1..3 {
                std::thread::sleep(std::time::Duration::from_millis(900));
                fuellen(&g, ab + n * 3 * SEKUNDE);
            }
            std::thread::sleep(std::time::Duration::from_millis(900));
            ende.store(true, Relaxed);
            f.join().unwrap().unwrap()
        });
        assert!(l.clips.len() == 2 && l.grund.is_some() && l.clips.iter().all(heil), "{l:?}");
        assert_eq!(namen(), ["a.mp4", "b.mp4", "c Teil 2.mp4", "c Teil 3.teil.mp4", "c.mp4"]);
        drop(gesperrt);
        std::fs::remove_dir_all(o).unwrap();
    }
    #[test]
    fn ein_fertiger_clip_geht_nicht_verloren() {
        if crate::fehlt(&["mfplat.dll", "mfreadwrite.dll"]) {
            return;
        }
        let o = std::env::temp_dir().join(format!("lunox-capture-clip-{}", std::process::id()));
        // Den Namen haelt schon ein Ordner, also scheitert nur das Umbenennen
        std::fs::create_dir_all(o.join("a.mp4").join("x")).unwrap();
        let g = gemeinsam();
        let schreiben = |n: &str| datei::schreiben(&g.ring.lock().unwrap().auszug(0), &o.join(n), 30, 1000, true);
        let e = schreiben("a.mp4").unwrap_err();
        assert!(e.contains("a.teil.mp4") && o.join("a.teil.mp4").exists(), "{e}");
        assert_eq!(mp4::retten(&o), (vec![o.join("a (gerettet).mp4")], vec![]));
        // Ton von 1000 Stunden spaeter: Bis dorthin mit Stille gefuellt, reichte kein Speicher
        g.ring.lock().unwrap().ton_dazu(0, ring::Stueck { zeit: jetzt() + 3_600_000 * SEKUNDE, werte: vec![1i16; 960].into() });
        assert!((schreiben("b.mp4").unwrap().sekunden - 2.0).abs() < 0.01);
        std::fs::remove_dir_all(o).unwrap();
    }
    #[test]
    fn vollbild_bekommt_mehr_platz() {
        let v = Vorgabe { fps: 60, rate: Rate::Guete(1), ..gemeinsam().v };
        assert_eq!((v.kbit((854, 480)), v.kbit((2560, 1440))), (6_000, 31_000));
    }
    #[test]
    fn freier_platz_auch_ohne_ordner() {
        assert!(super::frei(&std::env::temp_dir().join("gibt es noch nicht\\Clips\\a.mp4")).is_some_and(|f| f > 0));
        assert_eq!(super::frei("a.mp4".as_ref()), None);
    }
}
