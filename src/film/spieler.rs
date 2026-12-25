//! Spielt einen Clip ab. Windows haelt Bild und Ton zusammen, der `Bauer` macht aus jedem Bild die Vorschau. Alles in einem eigenen Faden.

use super::bauer::{Bauer, Flaeche};
use super::Plan;
use crate::aufnahme::bild::karte;
use crate::aufnahme::{windows_bereit, Erg, Wo, SEKUNDE};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::{implement, Interface, BSTR};
use windows::Win32::Foundation::{RECT, S_OK};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};

enum Tat {
    Spielen(bool),
    Zu(f64),
    Plan(Box<Plan>),
    Groesse((u32, u32)),
    Laut(f32),
    /// Vom Abspieler selbst: nachsehen
    Weck,
    Ende,
}
#[derive(Clone, Default)]
pub struct Bild {
    pub nr: u64,
    pub px: Arc<egui::ColorImage>,
}
#[derive(Clone, Default)]
pub struct Lage {
    pub zeit: f64,
    pub dauer: f64,
    pub laeuft: bool,
    /// Des Clips selbst
    pub groesse: (u32, u32),
    pub fehler: Option<String>,
    pub bild: Bild,
}
pub struct Spieler {
    pub pfad: PathBuf,
    hin: Sender<Tat>,
    lage: Arc<Mutex<Lage>>,
    faden: Option<std::thread::JoinHandle<()>>,
}
impl Spieler {
    /// `hoechstens`: so gross ist die Vorschau auf dem Schirm, in Bildpunkten. `wecken`: ein neues Bild ist da
    pub fn neu(pfad: &Path, hoechstens: (u32, u32), plan: Option<Plan>, laut: f32, spielen: bool, wecken: impl Fn() + Send + 'static) -> Self {
        let (hin, her) = channel();
        let lage = Arc::new(Mutex::new(Lage::default()));
        let (l, p, h) = (lage.clone(), pfad.to_path_buf(), hin.clone());
        let faden = std::thread::spawn(move || {
            if let Err(e) = laufen(&p, hoechstens, plan, laut, spielen, h, &her, &l, &wecken) {
                let mut l = l.lock().unwrap_or_else(|e| e.into_inner());
                (l.fehler, l.laeuft) = (Some(e), false);
                drop(l);
                wecken();
            }
        });
        Self { pfad: pfad.into(), hin, lage, faden: Some(faden) }
    }
    pub fn lage(&self) -> Lage {
        self.lage.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn tun(&self, t: Tat) {
        let _ = self.hin.send(t);
    }
    pub fn spielen(&self, an: bool) {
        // Gleich so zeigen, sonst springt der Knopf erst einen Moment spaeter um
        self.lage.lock().unwrap_or_else(|e| e.into_inner()).laeuft = an;
        self.tun(Tat::Spielen(an));
    }
    pub fn zu(&self, zeit: f64) {
        self.lage.lock().unwrap_or_else(|e| e.into_inner()).zeit = zeit;
        self.tun(Tat::Zu(zeit));
    }
    pub fn plan(&self, p: &Plan) {
        self.tun(Tat::Plan(Box::new(p.clone())));
    }
    pub fn groesse(&self, g: (u32, u32)) {
        self.tun(Tat::Groesse(g));
    }
    pub fn laut(&self, l: f32) {
        self.tun(Tat::Laut(l));
    }
}
impl Drop for Spieler {
    fn drop(&mut self) {
        self.tun(Tat::Ende);
    }
}
impl Spieler {
    /// Wartet, bis die Datei frei ist: Danach gehen Umbenennen und Loeschen
    pub fn beenden(mut self) {
        self.tun(Tat::Ende);
        if let Some(f) = self.faden.take() {
            let _ = f.join();
        }
    }
}

#[implement(IMFMediaEngineNotify)]
struct Melder(Mutex<Sender<Tat>>, Arc<Mutex<Option<String>>>);
impl IMFMediaEngineNotify_Impl for Melder_Impl {
    fn EventNotify(&self, was: u32, p1: usize, p2: u32) -> windows::core::Result<()> {
        if was == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            *self.1.lock().unwrap_or_else(|e| e.into_inner()) = Some(format!("Dieser Clip lässt sich nicht abspielen ({p1}, {p2:08x})."));
        }
        let _ = self.0.lock().unwrap_or_else(|e| e.into_inner()).send(Tat::Weck);
        Ok(())
    }
}
struct Maschine(IMFMediaEngine);
impl Drop for Maschine {
    fn drop(&mut self) {
        let _ = unsafe { self.0.Shutdown() };
    }
}

/// Passt `g` in `platz`, ohne zu verzerren, und nie groesser als noetig
pub fn passend(g: (u32, u32), platz: (u32, u32)) -> (u32, u32) {
    let k = (platz.0 as f64 / g.0.max(1) as f64).min(platz.1 as f64 / g.1.max(1) as f64).min(1.0);
    (((g.0 as f64 * k).round() as u32).max(2), ((g.1 as f64 * k).round() as u32).max(2))
}

#[allow(clippy::too_many_arguments)]
fn laufen(pfad: &Path, mut platz: (u32, u32), mut plan: Option<Plan>, laut: f32, mut spielen: bool, melden: Sender<Tat>, her: &Receiver<Tat>, lage: &Mutex<Lage>, wecken: &dyn Fn()) -> Erg<()> {
    windows_bereit();
    let k = karte(false)?;
    let mut bauer = Bauer::neu(&k)?;
    let fehler = Arc::new(Mutex::new(None));
    let m = unsafe {
        let melder: IMFMediaEngineNotify = Melder(Mutex::new(melden), fehler.clone()).into();
        let mut a = None;
        MFCreateAttributes(&mut a, 3).wo("Abspielen")?;
        let a = a.ok_or("Abspielen")?;
        a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &melder).wo("Abspielen")?;
        a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &k.manager).wo("Abspielen")?;
        a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32).wo("Abspielen")?;
        let f: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER).wo("Abspielen")?;
        Maschine(f.CreateInstance(0, &a).wo("Abspielen")?)
    };
    let e = &m.0;
    unsafe {
        e.SetVolume(laut.clamp(0.0, 1.0) as f64).wo("Lautstärke")?;
        e.SetSource(&BSTR::from(pfad.to_string_lossy().as_ref())).wo("Clip öffnen")?;
        e.Load().wo("Clip öffnen")?;
    }
    let mut roh: Option<Flaeche> = None;
    let (mut da, mut zeit, mut neu_bauen, mut nr) = (false, 0.0f64, false, 0u64);
    let mut soll: Option<f64> = plan.as_ref().map(|p| p.von).filter(|v| *v > 0.0);
    let mut bereit = false;
    loop {
        // Solange es laeuft, oefter nachsehen als der Schirm Bilder zeigt
        let mut t = match her.recv_timeout(Duration::from_millis(if spielen { 4 } else { 60 })) {
            Ok(t) => Some(t),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        while let Some(x) = t {
            match x {
                Tat::Spielen(an) => {
                    spielen = an;
                    if bereit {
                        unsafe { if an { e.Play() } else { e.Pause() }.wo("Abspielen")? };
                    }
                }
                Tat::Zu(z) => soll = Some(z),
                Tat::Plan(p) => (plan, neu_bauen) = (Some(*p), true),
                Tat::Groesse(g) => (platz, neu_bauen) = (g, neu_bauen || g != platz),
                Tat::Laut(l) => unsafe { e.SetVolume(l.clamp(0.0, 1.0) as f64).wo("Lautstärke")? },
                Tat::Weck => {}
                Tat::Ende => return Ok(()),
            }
            t = her.try_recv().ok();
        }
        if let Some(f) = fehler.lock().unwrap_or_else(|e| e.into_inner()).take() {
            return Err(f);
        }
        unsafe {
            if !bereit {
                // 2: Bilder zur jetzigen Stelle sind da
                if e.GetReadyState() < 2 {
                    continue;
                }
                bereit = true;
                let (mut b, mut h) = (0, 0);
                e.GetNativeVideoSize(Some(&mut b), Some(&mut h)).wo("Größe des Clips")?;
                Flaeche::passend(&mut roh, &k.dev, (b.max(2), h.max(2)), false)?;
                let mut l = lage.lock().unwrap_or_else(|e| e.into_inner());
                (l.groesse, l.dauer, l.laeuft) = ((b, h), e.GetDuration(), spielen);
                drop(l);
                if spielen {
                    e.Play().wo("Abspielen")?;
                }
            }
            let dauer = e.GetDuration();
            // Zwischen Anfang und Ende im Kreis
            let (von, bis) = plan.as_ref().map_or((0.0, dauer), |p| (p.von, p.bis.min(dauer)));
            if spielen && soll.is_none() && !e.IsSeeking().as_bool() {
                let j = e.GetCurrentTime();
                if e.IsEnded().as_bool() || j >= bis - 0.005 || j < von - 0.3 {
                    soll = Some(von);
                }
            }
            if let Some(z) = soll.filter(|_| !e.IsSeeking().as_bool()) {
                soll = None;
                e.SetCurrentTime(z.clamp(0.0, (dauer - 0.02).max(0.0))).wo("Im Clip springen")?;
                if spielen {
                    // Nach dem Ende bleibt er sonst stehen
                    e.Play().wo("Abspielen")?;
                }
            }
            let Some(f) = &roh else { continue };
            let mut pts = 0i64;
            // Direkt gefragt: Nur S_OK heisst, dass es ein neues Bild gibt
            if (Interface::vtable(e).OnVideoStreamTick)(Interface::as_raw(e), &mut pts) == S_OK {
                let r = RECT { left: 0, top: 0, right: f.groesse.0 as i32, bottom: f.groesse.1 as i32 };
                if e.TransferVideoFrame(&f.t, None, &r, None).is_ok() {
                    (da, neu_bauen, zeit) = (true, true, pts as f64 / SEKUNDE as f64);
                }
            }
            if da && neu_bauen {
                neu_bauen = false;
                let p = plan.clone().unwrap_or_else(|| Plan::neu(dauer));
                let g = passend(p.ziel(f.groesse), platz);
                bauer.bauen(f, &p, zeit, g)?;
                let px = Arc::new(egui::ColorImage::from_rgba_premultiplied([g.0 as usize, g.1 as usize], &bauer.holen()?));
                nr += 1;
                let mut l = lage.lock().unwrap_or_else(|e| e.into_inner());
                l.bild = Bild { nr, px };
                if soll.is_none() {
                    l.zeit = zeit;
                }
                drop(l);
                wecken();
            }
        }
    }
}
