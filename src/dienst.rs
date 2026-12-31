//! Der stille Teil: Symbol neben der Uhr, Tastenkuerzel, Clip-Vorrat. Kein grosses Fenster, keine Grafik, damit im Spiel nichts davon zu merken ist.
//! Das Fenster ist ein eigener Prozess und verschwindet beim Schliessen ganz aus dem Speicher.

use crate::aufnahme::{mp4::retten, Aufnahme, Clip, Erg, Lang, Mitschnitt, Quelle, Rate, Ton, Vorgabe};
use crate::einstellungen::{dateiname, Einstellungen};
use crate::daten::Orte;
use crate::name::{KENNUNG, NAME};
use crate::spiel::{vorne, Spiel};
use crate::tasten::Taste;
use crate::{autostart, hinweis, knips, schnippen};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Beim Ausprobieren mit eigenem Ordner darf neben dem echten Dienst noch einer laufen
static PROBE: AtomicBool = AtomicBool::new(false);
pub fn als_probe() {
    PROBE.store(true, Relaxed);
}
pub fn ist_probe() -> bool {
    PROBE.load(Relaxed)
}
/// Name der Fensterklasse, daran finden sich die Teile gegenseitig
fn klasse() -> PCWSTR {
    if PROBE.load(Relaxed) { w!("LunoxCaptureProbe") } else { w!("LunoxCaptureDienst") }
}
const SYMBOL: u32 = WM_APP + 1;
const ERGEBNIS: u32 = WM_APP + 2;
/// Auftrag von aussen, `wParam` ist die Nummer aus `Befehl`
pub const AUFTRAG: u32 = WM_APP + 3;

#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(usize)]
pub enum Befehl {
    Clip = 1,
    Aufnahme,
    Bereich,
    Schirm,
    Fenster,
    Ende,
    /// Das Fenster nimmt gerade ein neues Kuerzel auf: so lange keins ausloesen
    TastenAus,
    TastenAn,
}
impl Befehl {
    const ALLE: [Self; 8] = [Self::Clip, Self::Aufnahme, Self::Bereich, Self::Schirm, Self::Fenster, Self::Ende, Self::TastenAus, Self::TastenAn];
    fn von(n: usize) -> Option<Self> {
        Self::ALLE.into_iter().find(|b| *b as usize == n)
    }
}

/// Was das Fenster ueber den stillen Teil wissen will. Liegt als `lage.json` neben den Einstellungen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stand {
    /// Der Vorrat laeuft fuer dieses Spiel
    pub spiel: String,
    pub nimmt_auf: bool,
    pub fehler: String,
    /// Kuerzel, die schon ein anderes Programm hat
    pub belegt: Vec<String>,
    /// Zaehlt hoch, wenn etwas Neues in den Ordnern liegt
    pub neu: u64,
    /// Welche Fassung hier laeuft
    pub bau: u64,
}

enum Fertig {
    Clip(Erg<Clip>),
    Lang(Erg<Lang>),
    Bild(Erg<Option<knips::Ergebnis>>),
    /// Reste einer abgebrochenen Aufnahme: wieder abspielbar, nicht mehr zu retten
    Reste(Vec<PathBuf>, Vec<PathBuf>),
}
struct Lauf {
    auf: Aufnahme,
    spiel: Option<Spiel>,
}
struct Dienst {
    fenster: HWND,
    daten: PathBuf,
    mit: Vec<String>,
    e: Einstellungen,
    geaendert: Option<SystemTime>,
    lauf: Option<Lauf>,
    lang: Option<Mitschnitt>,
    /// Waehrend der langen Aufnahme umgestellt: Danach faengt der Vorrat mit den neuen Einstellungen an
    veraltet: bool,
    zuletzt_vorn: Instant,
    /// Nach einem Fehler nicht jede halbe Sekunde neu versuchen
    pause: Option<Instant>,
    /// Dass nichts mitgeschnitten wird, steht schon da. Einmal je Ausfall reicht.
    gesagt: bool,
    stand: Stand,
    symbol: Option<bool>,
    tipp: String,
    tasten: Vec<Taste>,
    tasten_aus: Option<Instant>,
    knipst: bool,
    hin: Sender<Fertig>,
    her: Receiver<Fertig>,
    leiste_neu: u32,
    /// Dateien, die gerade noch geschrieben werden
    offen: usize,
}
thread_local! {
    static DIENST: RefCell<Option<Dienst>> = const { RefCell::new(None) };
}

/// Laeuft schon einer? Dann bekommt er den Auftrag.
pub fn rufen(b: Befehl) -> bool {
    unsafe {
        let Ok(h) = FindWindowW(klasse(), None) else { return false };
        // Er darf dafuer nach vorn, sonst blinkt nur die Taskleiste
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        PostMessageW(Some(h), AUFTRAG, WPARAM(b as usize), LPARAM(0)).is_ok()
    }
}

/// Laeuft der stille Teil?
pub fn da() -> bool {
    unsafe { FindWindowW(klasse(), None).is_ok() }
}
pub fn stand_lesen(daten: &Path) -> Option<Stand> {
    serde_json::from_slice(&std::fs::read(daten.join("lage.json")).ok()?).ok()
}
/// Vom Fenster aus: Laeuft er nicht, wird er gestartet. Ist er von einer aelteren Fassung, macht er Platz, aber nie mitten in einer Aufnahme.
pub fn sorgen(daten: &Path, mit: &[String]) -> Result<(), String> {
    if da() {
        let s = stand_lesen(daten).unwrap_or_default();
        if s.bau == crate::daten::fassung::eigene() || s.nimmt_auf {
            return Ok(());
        }
        rufen(Befehl::Ende);
        let seit = Instant::now();
        while da() {
            if seit.elapsed().as_secs() > 15 {
                return Err("Der Teil im Hintergrund reagiert nicht.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        // Der Prozess gibt sein Schloss einen Augenblick nach seinem Fenster frei
        std::thread::sleep(Duration::from_millis(400));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg(autostart::WARTEND).args(mit).spawn().map(|_| ()).map_err(|e| format!("Der Teil im Hintergrund startet nicht: {e}"))
}

pub fn laufen(orte: Orte, mit: Vec<String>, still: bool) -> Erg<()> {
    let daten = orte.daten;
    let f = |e: windows::core::Error| e.message();
    unsafe {
        let probe = PROBE.load(Relaxed);
        let _mutex = CreateMutexW(None, false, if probe { w!("Local\\Lunox-Capture-Probe") } else { w!("Local\\Lunox-Capture") }).map_err(f)?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if !still {
                rufen(Befehl::Fenster);
            }
            return Ok(());
        }
        let i = GetModuleHandleW(None).map_err(f)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(verfahren), hInstance: i.into(), lpszClassName: klasse(), ..Default::default() });
        // Kein reines Nachrichtenfenster: nur richtige erfahren, dass die Taskleiste neu gestartet ist
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, klasse(), w!("Lunox Capture Dienst"), WS_POPUP, 0, 0, 0, 0, None, None, Some(i.into()), None).map_err(f)?;
        let (hin, her) = channel();
        let e = Einstellungen::laden(&daten);
        let lesbar = e.is_ok();
        let mut d = Dienst {
            fenster: h,
            daten,
            mit,
            e: e.clone().unwrap_or_default(),
            geaendert: None,
            lauf: None,
            lang: None,
            veraltet: false,
            zuletzt_vorn: Instant::now(),
            pause: None,
            gesagt: false,
            stand: Stand { fehler: e.err().unwrap_or_default(), bau: crate::daten::fassung::eigene(), ..Default::default() },
            symbol: None,
            tipp: String::new(),
            tasten: Vec::new(),
            tasten_aus: None,
            knipst: false,
            hin,
            her,
            leiste_neu: RegisterWindowMessageW(w!("TaskbarCreated")),
            offen: 0,
        };
        d.geaendert = d.stempel();
        d.tasten_anmelden();
        // Aus einer kaputten Datei kaeme die Vorgabe, und die naehme den Eintrag weg
        if !probe && lesbar {
            if let Err(e) = autostart::autostart_angleichen(KENNUNG, d.e.autostart) {
                d.stand.fehler = format!("Start mit Windows: {e}");
            }
        }
        if !ist_probe() {
            schnippen::heilen();
            // Lief bis eben noch die vorige Fassung, ist ihre Datei erst jetzt frei
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(5));
                crate::daten::fassung::aufraeumen();
            });
        }
        crate::daten::steckbrief::starten(d.daten.clone(), orte.gemeinsam);
        d.reste();
        d.takt();
        d.stand_schreiben(true);
        if !still {
            d.fenster_oeffnen();
        }
        DIENST.set(Some(d));
        SetTimer(Some(h), 1, 500, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        if let Some(mut d) = DIENST.take() {
            d.schluss();
        }
        Ok(())
    }
}
unsafe extern "system" fn verfahren(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Waehrend das Menue offen ist, laufen Nachrichten hier noch einmal herein
    let mit = |f: &mut dyn FnMut(&mut Dienst)| {
        DIENST.with(|d| {
            if let Ok(mut d) = d.try_borrow_mut() {
                if let Some(d) = d.as_mut() {
                    f(d);
                }
            }
        })
    };
    match m {
        WM_TIMER => mit(&mut |d| d.takt()),
        WM_HOTKEY => mit(&mut |d| {
            if let Some(b) = Befehl::von(wp.0) {
                d.befehl(b);
            }
        }),
        AUFTRAG => mit(&mut |d| {
            if let Some(b) = Befehl::von(wp.0) {
                d.befehl(b);
            }
        }),
        ERGEBNIS => mit(&mut |d| d.ergebnisse()),
        SYMBOL => match lp.0 as u32 {
            WM_LBUTTONUP => mit(&mut |d| d.befehl(Befehl::Fenster)),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                let mut zeilen = Vec::new();
                mit(&mut |d| zeilen = d.menue());
                if let Some(b) = waehlen(h, &zeilen) {
                    let _ = unsafe { PostMessageW(Some(h), AUFTRAG, WPARAM(b as usize), LPARAM(0)) };
                }
            }
            _ => {}
        },
        // Von aussen geschlossen, etwa vom Setup: Sonst ginge nur dieses Fenster weg, und der Prozess bliebe ohne Symbol stehen
        WM_CLOSE => mit(&mut |d| d.befehl(Befehl::Ende)),
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION if wp.0 != 0 => {
            // Windows faehrt herunter: eine laufende Aufnahme noch zu Ende schreiben
            if let Some(mut d) = DIENST.take() {
                d.schluss();
            }
        }
        _ => {
            mit(&mut |d| {
                if m == d.leiste_neu {
                    d.symbol = None;
                    d.symbol_pflegen();
                }
            });
            return unsafe { DefWindowProcW(h, m, wp, lp) };
        }
    }
    LRESULT(0)
}
type Zeile = (Option<Befehl>, String);
fn waehlen(h: HWND, zeilen: &[Zeile]) -> Option<Befehl> {
    unsafe {
        let m = CreatePopupMenu().ok()?;
        for (b, t) in zeilen {
            let _ = match b {
                Some(b) => AppendMenuW(m, MF_STRING, *b as usize, &HSTRING::from(t)),
                None if t.is_empty() => AppendMenuW(m, MF_SEPARATOR, 0, None),
                None => AppendMenuW(m, MF_STRING | MF_GRAYED, 0, &HSTRING::from(t)),
            };
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Ohne diese beiden ginge das Menue bei einem Klick daneben nicht zu
        let _ = SetForegroundWindow(h);
        let w = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, h, None).0;
        let _ = PostMessageW(Some(h), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(m);
        Befehl::von(w as usize)
    }
}

impl Dienst {
    fn stempel(&self) -> Option<SystemTime> {
        std::fs::metadata(Einstellungen::datei(&self.daten)).and_then(|m| m.modified()).ok()
    }
    /// Zweimal je Sekunde
    fn takt(&mut self) {
        let s = self.stempel();
        if s != self.geaendert {
            self.geaendert = s;
            // Halb geschrieben oder kaputt: Es gilt weiter, was galt
            if let Ok(neu) = Einstellungen::laden(&self.daten) {
                self.uebernehmen(neu);
            }
        }
        // Ist das Fenster dabei zugegangen, kommen die Kuerzel von selbst wieder
        if self.tasten_aus.is_some_and(|t| t.elapsed().as_secs() >= 20) {
            self.befehl(Befehl::TastenAn);
        }
        if self.lang.as_ref().is_some_and(|l| l.vorbei()) {
            self.lang_beenden();
        }
        if let Some(l) = &self.lauf {
            let lage = l.auf.lage();
            if let Some(f) = lage.fehler {
                // Eine lange Aufnahme meldet sich selbst
                if self.lang.is_none() && !std::mem::replace(&mut self.gesagt, true) {
                    self.melden("Gerade keine Clips möglich", &f, false);
                }
                self.stand.fehler = f;
                self.pause = Some(Instant::now());
                self.lauf = None;
            } else if lage.laeuft {
                // Erst wenn es eine Weile haelt, sonst kaeme die Meldung bei jedem Versuch
                self.gesagt &= l.auf.zaehler().bilder.load(Relaxed) < 3600;
            } else if lage.groesse.0 > 0 && self.lang.is_none() {
                // Das Spiel ist zu
                self.lauf = None;
            }
        }
        if self.lang.is_none() {
            self.vorrat_pflegen();
        }
        self.symbol_pflegen();
        self.stand_schreiben(false);
    }
    fn vorrat_pflegen(&mut self) {
        let v = if self.e.vorrat { vorne(&self.e.spiele, &self.e.keine_spiele) } else { None };
        match v {
            Some(s) => {
                self.zuletzt_vorn = Instant::now();
                let gleich = self.lauf.as_ref().is_some_and(|l| l.spiel.as_ref().is_some_and(|a| a.fenster == s.fenster));
                if !gleich && self.pause.is_none_or(|p| p.elapsed().as_secs() >= 10) {
                    self.pause = None;
                    self.lauf = None;
                    self.lauf = Some(self.starten(Some(s)));
                }
            }
            // Kurz auf den Desktop gewechselt: der Vorrat bleibt noch einen Moment
            None if !self.e.vorrat || self.zuletzt_vorn.elapsed().as_secs() >= 30 => self.lauf = None,
            None => {}
        }
    }
    fn starten(&mut self, spiel: Option<Spiel>) -> Lauf {
        self.stand.fehler.clear();
        self.veraltet = false;
        let e = &self.e;
        let (quelle, ton) = match &spiel {
            Some(s) => (Quelle::Fenster(s.fenster), Ton::Programm(s.pid)),
            None => (Quelle::Schirm(unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) }.0 as isize), Ton::Alles),
        };
        let ton = match e.ton.as_str() {
            "aus" => Ton::Aus,
            "alles" => Ton::Alles,
            _ => ton,
        };
        let v = Vorgabe {
            quelle,
            hoehe: if e.hoehe == 0 { 2160 } else { e.hoehe },
            fps: e.fps,
            rate: Rate::Guete(e.guete),
            // Fuer eine lange Aufnahme allein braucht es keinen Vorrat
            sekunden: if spiel.is_some() && e.vorrat { e.sekunden } else { 3 },
            ton,
            mikro: e.mikro,
            zeiger: e.zeiger,
        };
        Lauf { auf: Aufnahme::starten(v), spiel }
    }
    fn uebernehmen(&mut self, neu: Einstellungen) {
        let alt = std::mem::replace(&mut self.e, neu);
        let e = &self.e;
        let gleich = |a: &Einstellungen| (a.vorrat, a.sekunden, a.hoehe, a.fps, a.guete, a.ton.clone(), a.mikro, a.zeiger, a.spiele.clone(), a.keine_spiele.clone());
        if gleich(&alt) != gleich(e) {
            if self.lang.is_some() {
                self.veraltet = true;
            } else {
                self.lauf = None;
                self.pause = None;
            }
        }
        if alt.autostart != self.e.autostart && !ist_probe() {
            if let Err(e) = autostart::autostart_setzen(KENNUNG, self.e.autostart) {
                self.stand.fehler = format!("Start mit Windows: {e}");
            }
        }
        self.tasten_aus = None;
        self.tasten_anmelden();
    }
    fn tasten_abmelden(&mut self) {
        for b in Befehl::ALLE {
            let _ = unsafe { UnregisterHotKey(Some(self.fenster), b as i32) };
        }
        self.tasten.clear();
    }
    fn tasten_anmelden(&mut self) {
        unsafe {
            self.tasten_abmelden();
            self.stand.belegt.clear();
            for (b, t) in [(Befehl::Clip, &self.e.taste_clip), (Befehl::Aufnahme, &self.e.taste_aufnahme), (Befehl::Bereich, &self.e.taste_bereich), (Befehl::Schirm, &self.e.taste_schirm)] {
                let Some(k) = Taste::lesen(t) else { continue };
                match RegisterHotKey(Some(self.fenster), b as i32, HOT_KEY_MODIFIERS(k.mit.0 | MOD_NOREPEAT.0), k.vk as u32) {
                    Ok(()) => self.tasten.push(k),
                    Err(_) => self.stand.belegt.push(t.clone()),
                }
            }
        }
    }
    fn befehl(&mut self, b: Befehl) {
        match b {
            Befehl::Clip => self.clip(),
            Befehl::Aufnahme => self.lang_umschalten(),
            Befehl::Bereich | Befehl::Schirm => self.knipsen(b == Befehl::Schirm),
            Befehl::Fenster => self.fenster_oeffnen(),
            Befehl::TastenAus => {
                self.tasten_abmelden();
                self.tasten_aus = Some(Instant::now());
            }
            Befehl::TastenAn => {
                self.tasten_aus = None;
                self.tasten_anmelden();
            }
            Befehl::Ende => {
                self.schluss();
                unsafe { PostQuitMessage(0) };
            }
        }
        self.symbol_pflegen();
        self.stand_schreiben(false);
    }
    fn melden(&self, titel: &str, text: &str, gut: bool) {
        if self.e.hinweis {
            let _ = hinweis::zeigen(titel, text, gut);
        }
        if self.e.klang {
            hinweis::klang(gut);
        }
    }
    /// Rechnet in einem eigenen Faden, das Ergebnis kommt als Nachricht zurueck
    fn nebenher(&mut self, f: impl FnOnce() -> Fertig + Send + 'static, sonst: fn(String) -> Fertig) {
        self.offen += 1;
        let (hin, h) = (self.hin.clone(), self.fenster.0 as isize);
        std::thread::spawn(move || {
            // Auch nach einem Absturz kommt ein Ergebnis, sonst wartet der Dienst fuer immer darauf
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| sonst("Dabei ist etwas abgestürzt.".into()));
            let _ = hin.send(r);
            let _ = unsafe { PostMessageW(Some(HWND(h as _)), ERGEBNIS, WPARAM(0), LPARAM(0)) };
        });
    }
    fn clip(&mut self) {
        let Some(l) = self.lauf.as_ref().filter(|l| l.spiel.is_some()) else {
            let text: &str = match (self.e.vorrat, &self.pause) {
                (false, _) => "Der Clip-Speicher ist in den Einstellungen aus.",
                (true, Some(_)) => &self.stand.fehler,
                (true, None) => "Es läuft gerade kein Spiel, das mitgeschnitten wird.",
            };
            return self.melden("Kein Clip", text, false);
        };
        let ziel = dateiname(&self.e.clips(), l.spiel.as_ref().map_or("Clip", |s| &s.name), "mp4");
        let (f, sekunden) = (l.auf.clipper(), self.e.sekunden as f32);
        self.nebenher(move || Fertig::Clip(f(sekunden, ziel)), |e| Fertig::Clip(Err(e)));
    }
    /// Was von einer abgebrochenen Aufnahme uebrig ist, wieder zu einem Clip machen
    fn reste(&mut self) {
        let o = self.e.clips();
        self.nebenher(
            move || {
                let (gut, kaputt) = retten(&o);
                Fertig::Reste(gut, kaputt)
            },
            |_| Fertig::Reste(Vec::new(), Vec::new()),
        );
    }
    fn lang_umschalten(&mut self) {
        if self.lang.is_some() {
            return self.lang_beenden();
        }
        if self.lauf.is_none() {
            // Ein Spiel als Fenster, alles andere als ganzer Bildschirm
            let s = vorne(&self.e.spiele, &self.e.keine_spiele);
            self.lauf = Some(self.starten(s));
        }
        let Some(l) = &self.lauf else { return };
        let ziel = dateiname(&self.e.clips(), l.spiel.as_ref().map_or("Aufnahme", |s| &s.name), "mp4");
        self.lang = Some(l.auf.mitschneiden(ziel));
        self.melden("Aufnahme läuft", &format!("{} beendet sie.", self.e.taste_aufnahme), true);
    }
    fn lang_beenden(&mut self) {
        let Some(l) = self.lang.take() else { return };
        // Der Bildschirm wurde nur dafuer aufgenommen. Er endet erst, wenn die Datei fertig ist.
        let veraltet = std::mem::take(&mut self.veraltet);
        let lauf = self.lauf.take_if(|l| veraltet || l.spiel.is_none());
        self.nebenher(
            move || {
                let r = l.stopp();
                drop(lauf);
                Fertig::Lang(r)
            },
            |e| Fertig::Lang(Err(e)),
        );
    }
    fn knipsen(&mut self, ganz: bool) {
        if self.knipst {
            return;
        }
        self.knipst = true;
        let e = self.e.clone();
        self.nebenher(move || Fertig::Bild(knips::knipsen(&e, ganz)), |e| Fertig::Bild(Err(e)));
    }
    fn ergebnisse(&mut self) {
        while let Ok(f) = self.her.try_recv() {
            let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            self.stand.neu += 1;
            self.offen = self.offen.saturating_sub(1);
            match f {
                Fertig::Clip(Ok(c)) => self.melden(&format!("Clip gespeichert, {:.0} s", c.sekunden), &name(&c.pfad), true),
                Fertig::Lang(Ok(l)) => {
                    let s: f32 = l.clips.iter().map(|c| c.sekunden).sum();
                    let s = format!("{}:{:02} min", s as u32 / 60, s as u32 % 60);
                    match l.grund {
                        None => self.melden(&format!("Aufnahme gespeichert, {s}"), &name(&l.clips[0].pfad), true),
                        Some(g) => {
                            self.melden(&format!("Aufnahme vorzeitig beendet, {s} gespeichert"), &g, false);
                            self.reste();
                        }
                    }
                }
                Fertig::Clip(Err(e)) => self.melden("Clip nicht gespeichert", &e, false),
                Fertig::Lang(Err(e)) => {
                    self.melden("Aufnahme nicht gespeichert", &e, false);
                    self.reste();
                }
                Fertig::Reste(gut, kaputt) => {
                    if let Some(p) = gut.first() {
                        self.melden("Abgebrochene Aufnahme gerettet", &name(p), true);
                    } else if let Some(p) = kaputt.first() {
                        self.melden("Unfertige Datei nicht zu retten", &name(p), false);
                    }
                }
                Fertig::Bild(r) => {
                    self.knipst = false;
                    match r {
                        Ok(Some(b)) => self.melden(b.titel(), &b.datei.as_deref().map(name).unwrap_or_else(|| "In der Zwischenablage".into()), true),
                        Ok(None) => {}
                        Err(e) => self.melden("Kein Screenshot", &e, false),
                    }
                }
            }
        }
        self.stand_schreiben(false);
    }
    fn fenster_oeffnen(&self) {
        // Es sorgt selbst dafuer, dass es nur einmal da ist
        if let Ok(exe) = std::env::current_exe() {
            unsafe {
                let _ = AllowSetForegroundWindow(u32::MAX);
            }
            let _ = std::process::Command::new(exe).arg("--fenster").args(&self.mit).spawn();
        }
    }
    fn menue(&self) -> Vec<Zeile> {
        let mit = |t: &str, k: &str| if k.is_empty() { t.to_string() } else { format!("{t}\t{k}") };
        vec![
            (None, self.tipp.replace('\n', ": ")),
            (None, String::new()),
            (Some(Befehl::Fenster), format!("{NAME} öffnen")),
            (Some(Befehl::Clip), mit(&format!("Letzte {} Sekunden speichern", self.e.sekunden), &self.e.taste_clip)),
            (Some(Befehl::Aufnahme), mit(if self.lang.is_some() { "Aufnahme beenden" } else { "Aufnahme starten" }, &self.e.taste_aufnahme)),
            (Some(Befehl::Bereich), mit("Screenshot, Bereich ziehen", &self.e.taste_bereich)),
            (None, String::new()),
            (Some(Befehl::Ende), "Beenden".into()),
        ]
    }
    fn symbol_pflegen(&mut self) {
        let an = self.lang.is_some() || self.lauf.is_some();
        let tipp = if let Some(l) = &self.lauf {
            let was = l.spiel.as_ref().map_or("Bildschirm", |s| &s.name);
            if self.lang.is_some() { format!("{NAME}\nNimmt auf: {was}") } else { format!("{NAME}\nMerkt sich die letzten {} s: {was}", self.e.sekunden) }
        } else {
            format!("{NAME}\n{}", if self.e.vorrat { "Wartet auf ein Spiel" } else { "Clip-Speicher aus" })
        };
        if self.symbol == Some(an) && tipp == self.tipp {
            return;
        }
        let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.fenster, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP, uCallbackMessage: SYMBOL, ..Default::default() };
        let n = d.szTip.len() - 1;
        for (z, b) in d.szTip[..n].iter_mut().zip(tipp.encode_utf16()) {
            *z = b;
        }
        unsafe {
            let g = GetSystemMetrics(SM_CXSMICON);
            // 1 ist das Symbol der exe, 2 dasselbe ohne roten Punkt
            let i = GetModuleHandleW(None).ok().and_then(|m| LoadImageW(Some(m.into()), PCWSTR(if an { 1 } else { 2 } as _), IMAGE_ICON, g, g, LR_SHARED).ok());
            d.hIcon = i.map(|i| HICON(i.0)).unwrap_or_default();
            // Nach dem Anmelden bei Windows ist die Leiste manchmal noch nicht so weit, dann beim naechsten Takt
            if Shell_NotifyIconW(if self.symbol.is_some() { NIM_MODIFY } else { NIM_ADD }, &d).as_bool() {
                self.symbol = Some(an);
                self.tipp = tipp;
            } else {
                self.symbol = None;
            }
        }
    }
    fn stand_schreiben(&mut self, immer: bool) {
        let alt = self.stand.clone();
        self.stand.spiel = self.lauf.as_ref().and_then(|l| l.spiel.as_ref()).map(|s| s.name.clone()).unwrap_or_default();
        self.stand.nimmt_auf = self.lang.is_some();
        thread_local!(static ZULETZT: RefCell<Stand> = RefCell::default());
        if immer || alt != self.stand || ZULETZT.with_borrow(|z| *z != self.stand) {
            let _ = std::fs::create_dir_all(&self.daten);
            // Erst daneben: Auf einer vollen Platte bliebe sonst eine leere Datei, und das Fenster hielte die Aufnahme fuer beendet
            let neu = self.daten.join("lage.neu");
            if std::fs::write(&neu, serde_json::to_vec(&self.stand).unwrap_or_default()).and_then(|_| std::fs::rename(&neu, self.daten.join("lage.json"))).is_ok() {
                ZULETZT.set(self.stand.clone());
            } else {
                let _ = std::fs::remove_file(neu);
            }
        }
    }
    fn schluss(&mut self) {
        if let Some(l) = self.lang.take() {
            let _ = l.stopp();
        }
        self.lauf = None;
        // Was gerade geschrieben wird, noch fertig werden lassen. Ein offener Screenshot haelt niemanden auf.
        for _ in self.knipst as usize..std::mem::take(&mut self.offen) {
            let _ = self.her.recv_timeout(Duration::from_secs(5));
        }
        unsafe {
            if self.symbol.take().is_some() {
                let _ = Shell_NotifyIconW(NIM_DELETE, &NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.fenster, uID: 1, ..Default::default() });
            }
        }
        let _ = std::fs::remove_file(self.daten.join("lage.json"));
    }
}
