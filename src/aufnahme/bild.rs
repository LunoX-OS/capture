//! Bilder holen, umwandeln, einpacken: ein Faden, ein fester Takt. Nichts davon verlaesst die Grafikkarte.

use super::chip::{nv12, Chip};
use super::ring::Paket;
use super::{jetzt, Erg, Gemeinsam, Quelle, Wo, SEKUNDE};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::atomic::Ordering::Relaxed;
use windows::core::{Interface, HSTRING};
use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::IsWindow;

#[derive(Clone)]
pub struct Karte {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    pub manager: IMFDXGIDeviceManager,
}
/// `vorrang`: vor dem Spiel dran, nur fuer die Aufnahme
pub fn karte(vorrang: bool) -> Erg<Karte> {
    unsafe {
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).wo("Grafikkarte öffnen")?;
        let (dev, ctx) = (dev.ok_or("Keine Grafikkarte")?, ctx.ok_or("Keine Grafikkarte")?);
        // Der Video-Chip greift aus eigenen Faeden zu
        let _ = dev.cast::<ID3D11Multithread>().wo("Grafikkarte")?.SetMultithreadProtected(true);
        let dxgi: IDXGIDevice = dev.cast().wo("Grafikkarte")?;
        // Unsere winzige Arbeit vorlassen. Gemessen am 24.12.2026: ohne Vorrang fehlen unter voller Last einzelne Bilder, das Spiel gewinnt dadurch kaum etwas.
        if vorrang {
            let _ = dxgi.SetGPUThreadPriority(7);
        }
        let winrt = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).wo("Grafikkarte")?.cast().wo("Grafikkarte")?;
        let (mut marke, mut m) = (0, None);
        MFCreateDXGIDeviceManager(&mut marke, &mut m).wo("Video einrichten")?;
        let manager = m.ok_or("Video einrichten")?;
        manager.ResetDevice(&dev, marke).wo("Video einrichten")?;
        Ok(Karte { dev, ctx, winrt, manager })
    }
}

struct Fang {
    pool: Direct3D11CaptureFramePool,
    sitzung: GraphicsCaptureSession,
    groesse: SizeInt32,
}
impl Fang {
    fn neu(k: &Karte, q: Quelle, fps: u32, zeiger: bool) -> Erg<Self> {
        unsafe {
            let f = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().wo("Bildschirmaufnahme")?;
            let was: GraphicsCaptureItem = match q {
                Quelle::Fenster(h) => f.CreateForWindow(HWND(h as *mut _)).wo("Fenster aufnehmen")?,
                Quelle::Schirm(h) => f.CreateForMonitor(HMONITOR(h as *mut _)).wo("Bildschirm aufnehmen")?,
            };
            let groesse = was.Size().wo("Größe")?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&k.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, groesse).wo("Bildschirmaufnahme")?;
            let sitzung = pool.CreateCaptureSession(&was).wo("Bildschirmaufnahme")?;
            // Aeltere Windows-Fassungen kennen nicht alles davon
            let _ = sitzung.SetIsBorderRequired(false);
            let _ = sitzung.SetIsCursorCaptureEnabled(zeiger);
            // Ein 165-Hz-Schirm soll nicht jedes Bild kopieren. Etwas oefter als der Takt, sonst ruckelt es.
            let _ = sitzung.SetMinUpdateInterval(TimeSpan { Duration: SEKUNDE * 6 / 10 / fps as i64 });
            sitzung.StartCapture().wo("Aufnahme starten")?;
            Ok(Self { pool, sitzung, groesse })
        }
    }
    /// Das neueste Bild, aeltere gehen zurueck
    fn neuestes(&self) -> Option<Direct3D11CaptureFrame> {
        let mut n = None;
        while let Ok(f) = self.pool.TryGetNextFrame() {
            if let Some(alt) = n.replace(f) {
                let _ = Direct3D11CaptureFrame::Close(&alt);
            }
        }
        n
    }
}
impl Drop for Fang {
    fn drop(&mut self) {
        let _ = self.sitzung.Close();
        let _ = self.pool.Close();
    }
}

/// Bildwandler der Karte: BGRA in jeder Groesse zu NV12 in unserer
pub struct Wandler {
    dev: ID3D11VideoDevice,
    ctx: ID3D11VideoContext,
    aufz: ID3D11VideoProcessorEnumerator,
    proz: ID3D11VideoProcessor,
    vorrat: IMFVideoSampleAllocatorEx,
    ziel: (u32, u32),
}
impl Wandler {
    pub fn neu(k: &Karte, ziel: (u32, u32), fps: u32) -> Erg<Self> {
        unsafe {
            let dev: ID3D11VideoDevice = k.dev.cast().wo("Bildwandler")?;
            let ctx: ID3D11VideoContext = k.ctx.cast().wo("Bildwandler")?;
            let takt = DXGI_RATIONAL { Numerator: fps, Denominator: 1 };
            let d = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: takt, InputWidth: ziel.0, InputHeight: ziel.1, OutputFrameRate: takt, OutputWidth: ziel.0, OutputHeight: ziel.1, Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL };
            let aufz = dev.CreateVideoProcessorEnumerator(&d).wo("Bildwandler")?;
            let proz = dev.CreateVideoProcessor(&aufz, 0).wo("Bildwandler")?;
            ctx.VideoProcessorSetStreamFrameFormat(&proz, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            // Sonst „verbessert“ mancher Treiber die Farben
            ctx.VideoProcessorSetStreamAutoProcessingMode(&proz, 0, false);
            if let Ok(c) = ctx.cast::<ID3D11VideoContext1>() {
                c.VideoProcessorSetStreamColorSpace1(&proz, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
                c.VideoProcessorSetOutputColorSpace1(&proz, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);
            }
            let mut v = std::ptr::null_mut();
            MFCreateVideoSampleAllocatorEx(&IMFVideoSampleAllocatorEx::IID, &mut v).wo("Bildvorrat")?;
            let vorrat = IMFVideoSampleAllocatorEx::from_raw(v);
            vorrat.SetDirectXManager(&k.manager).wo("Bildvorrat")?;
            let mut a = None;
            MFCreateAttributes(&mut a, 2).wo("Bildvorrat")?;
            let a = a.ok_or("Bildvorrat")?;
            a.SetUINT32(&MF_SA_D3D11_BINDFLAGS, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32).wo("Bildvorrat")?;
            a.SetUINT32(&MF_SA_D3D11_USAGE, D3D11_USAGE_DEFAULT.0 as u32).wo("Bildvorrat")?;
            vorrat.InitializeSampleAllocatorEx(4, 12, &a, &nv12(ziel.0, ziel.1, fps).wo("Bildvorrat")?).wo("Bildvorrat")?;
            Ok(Self { dev, ctx, aufz, proz, vorrat, ziel })
        }
    }
    /// None: Alle Bilder sind noch beim Chip
    pub fn wandeln(&self, von: &ID3D11Texture2D, inhalt: (i32, i32)) -> Erg<Option<IMFSample>> {
        unsafe {
            let s = match self.vorrat.AllocateSample() {
                Ok(s) => s,
                Err(e) if e.code() == MF_E_SAMPLEALLOCATOR_EMPTY => return Ok(None),
                Err(e) => return Err(e).wo("Bildvorrat"),
            };
            let p: IMFDXGIBuffer = s.GetBufferByIndex(0).wo("Bildvorrat")?.cast().wo("Bildvorrat")?;
            let mut t = std::ptr::null_mut();
            p.GetResource(&ID3D11Texture2D::IID, &mut t).wo("Bildvorrat")?;
            let nach = ID3D11Texture2D::from_raw(t);
            let lage = p.GetSubresourceIndex().wo("Bildvorrat")?;
            let mut d = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
            if lage > 0 {
                d.ViewDimension = D3D11_VPOV_DIMENSION_TEXTURE2DARRAY;
                d.Anonymous.Texture2DArray = D3D11_TEX2D_ARRAY_VPOV { MipSlice: 0, FirstArraySlice: lage, ArraySize: 1 };
            }
            let (mut aus, mut ein) = (None, None);
            self.dev.CreateVideoProcessorOutputView(&nach, &self.aufz, &d, Some(&mut aus)).wo("Bildwandler, Ziel")?;
            let e = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
            self.dev.CreateVideoProcessorInputView(von, &self.aufz, &e, Some(&mut ein)).wo("Bildwandler, Quelle")?;
            let (q, z) = einpassen(inhalt, self.ziel);
            self.ctx.VideoProcessorSetStreamSourceRect(&self.proz, 0, true, Some(&q));
            self.ctx.VideoProcessorSetStreamDestRect(&self.proz, 0, true, Some(&z));
            let mut strom = D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(ein), ..Default::default() };
            let r = self.ctx.VideoProcessorBlt(&self.proz, aus.as_ref(), 0, std::slice::from_ref(&strom));
            ManuallyDrop::drop(&mut strom.pInputSurface);
            r.wo("Bild umwandeln")?;
            Ok(Some(s))
        }
    }
}
/// Ganz zeigen, notfalls mit schwarzem Rand
fn einpassen(q: (i32, i32), z: (u32, u32)) -> (RECT, RECT) {
    let (qb, qh, zb, zh) = (q.0.max(1) as f64, q.1.max(1) as f64, z.0 as f64, z.1 as f64);
    let k = (zb / qb).min(zh / qh);
    let gerade = |w: f64| (w / 2.0).round() as i32 * 2;
    let (b, h) = (gerade(qb * k).min(z.0 as i32), gerade(qh * k).min(z.1 as i32));
    let (x, y) = ((z.0 as i32 - b) / 4 * 2, (z.1 as i32 - h) / 4 * 2);
    (RECT { left: 0, top: 0, right: q.0, bottom: q.1 }, RECT { left: x, top: y, right: x + b, bottom: y + h })
}
/// Hoechstens `hoehe` Zeilen, gerade Zahlen, nie groesser als die Quelle
pub fn zielgroesse(q: (i32, i32), hoehe: u32) -> (u32, u32) {
    let (b, h) = (q.0.max(64) as f64, q.1.max(64) as f64);
    // H.264 endet bei 4096
    let k = (hoehe as f64 / h).min(4096.0 / b).min(1.0);
    let g = |w: f64| ((w * k / 2.0).round() as u32 * 2).max(64);
    (g(b), g(h))
}

/// Weckt genau genug fuer 120 Bilder, ohne den Takt von ganz Windows hochzusetzen
struct Wecker(HANDLE);
impl Wecker {
    fn neu() -> Erg<Self> {
        unsafe { CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, 0x1F0003).or_else(|_| CreateWaitableTimerExW(None, None, 0, 0x1F0003)).map(Self).wo("Takt") }
    }
    fn bis(&self, zeit: i64) {
        let rest = zeit - jetzt();
        if rest > 2000 {
            unsafe {
                let r = -rest;
                if SetWaitableTimer(self.0, &r, 0, None, None, false).is_ok() {
                    WaitForSingleObject(self.0, 1000);
                }
            }
        }
    }
}
impl Drop for Wecker {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn laufen(g: &Gemeinsam) -> Erg<()> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        // Auch wenn ein Spiel alle Kerne belegt, kommt dieser Faden dran
        let mut n = 0;
        let vorrang = AvSetMmThreadCharacteristicsW(&HSTRING::from("Capture"), &mut n);
        let r = schleife(g);
        if let Ok(h) = vorrang {
            let _ = AvRevertMmThreadCharacteristics(h);
        }
        g.lage.lock().unwrap().laeuft = false;
        r
    }
}
fn schleife(g: &Gemeinsam) -> Erg<()> {
    let v = &g.v;
    let k = karte(true)?;
    let mut fang = Fang::neu(&k, v.quelle, v.fps, v.zeiger)?;
    let wecker = Wecker::neu()?;
    let fps = v.fps as i64;
    'neu: loop {
        let inhalt = fang.groesse;
        let ziel = zielgroesse((inhalt.Width, inhalt.Height), v.hoehe);
        let wandler = Wandler::neu(&k, ziel, v.fps)?;
        let mut chip = Chip::neu(&k.manager, ziel.0, ziel.1, v.fps, v.kbit(ziel))?;
        g.ring.lock().unwrap().von_vorn(ziel);
        {
            let mut l = g.lage.lock().unwrap();
            (l.laeuft, l.groesse, l.chip) = (true, ziel, chip.name.clone());
        }
        let start = jetzt();
        let mut n = 0i64;
        // Bilder, die noch beim Chip liegen, mit ihrer Nummer. Das letzte bleibt immer da, falls es noch einmal gilt.
        let mut belegt: VecDeque<(i64, IMFSample)> = VecDeque::new();
        let mut anders: Option<(SizeInt32, i64)> = None;
        let mut kopf_fehlt = true;
        loop {
            wecker.bis(start + n * SEKUNDE / fps);
            if g.stopp.load(Relaxed) {
                return Ok(());
            }
            let soll = (jetzt() - start) * fps / SEKUNDE;
            if soll > n {
                g.z.verloren.fetch_add((soll - n) as u64, Relaxed);
                n = soll;
            }
            let mut fertig = -1;
            chip.holen(|p| {
                fertig = p.zeit * fps / SEKUNDE;
                g.z.bytes.fetch_add(p.daten.len() as u64, Relaxed);
                g.ring.lock().unwrap().bild_dazu(Paket { zeit: start + p.zeit, voll: p.voll, daten: p.daten });
            })?;
            while belegt.len() > 1 && belegt[0].0 < fertig {
                belegt.pop_front();
            }
            if kopf_fehlt && fertig >= 0 {
                g.ring.lock().unwrap().kopf = chip.kopf();
                kopf_fehlt = false;
            }
            let neu = match fang.neuestes() {
                Some(f) => {
                    let ist = f.ContentSize().unwrap_or(fang.groesse);
                    if ist != fang.groesse && ist.Width > 0 && ist.Height > 0 {
                        fang.groesse = ist;
                        anders = Some((ist, jetzt()));
                        let _ = f.Close();
                        fang.pool.Recreate(&k.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, ist).wo("Neue Größe")?;
                        None
                    } else {
                        let z: IDirect3DDxgiInterfaceAccess = f.Surface().and_then(|s| s.cast()).wo("Bild")?;
                        let t: ID3D11Texture2D = unsafe { z.GetInterface() }.wo("Bild")?;
                        let s = wandler.wandeln(&t, (ist.Width, ist.Height))?;
                        let _ = f.Close();
                        s
                    }
                }
                None => None,
            };
            // Erst wenn die neue Groesse eine Sekunde gilt, faengt ein neues Video an
            if anders.is_some_and(|(s, seit)| jetzt() - seit > SEKUNDE && zielgroesse((s.Width, s.Height), v.hoehe) != ziel) {
                continue 'neu;
            }
            if n % fps == 0 && weg(v.quelle) {
                return match v.quelle {
                    Quelle::Fenster(_) => Ok(()),
                    // Sonst liefe die Aufnahme mit dem letzten Bild einfach weiter
                    Quelle::Schirm(_) => Err("Der aufgenommene Bildschirm ist nicht mehr da.".into()),
                };
            }
            let gleich = neu.is_none();
            if let Some(s) = neu {
                belegt.push_back((n, s));
            }
            if let Some((letzte, s)) = belegt.back_mut() {
                if chip.frei() {
                    let (zeit, dauer) = (n * SEKUNDE / fps, SEKUNDE / fps);
                    let probe = if gleich { noch_einmal(s)? } else { s.clone() };
                    unsafe {
                        probe.SetSampleTime(zeit).wo("Zeit")?;
                        probe.SetSampleDuration(dauer).wo("Zeit")?;
                    }
                    *letzte = n;
                    chip.geben(&probe)?;
                    g.z.bilder.fetch_add(1, Relaxed);
                    g.z.gleich.fetch_add(gleich as u64, Relaxed);
                } else {
                    g.z.verloren.fetch_add(1, Relaxed);
                }
            }
            n += 1;
        }
    }
}
/// Fenster zu oder Bildschirm abgezogen
fn weg(q: Quelle) -> bool {
    let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    !unsafe {
        match q {
            Quelle::Fenster(h) => IsWindow(Some(HWND(h as *mut _))),
            Quelle::Schirm(h) => GetMonitorInfoW(HMONITOR(h as *mut _), &mut m),
        }
    }
    .as_bool()
}
/// Dasselbe Bild mit neuer Zeit
fn noch_einmal(s: &IMFSample) -> Erg<IMFSample> {
    unsafe {
        let n = MFCreateSample().wo("Bild")?;
        n.AddBuffer(&s.GetBufferByIndex(0).wo("Bild")?).wo("Bild")?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abgezogen_oder_zu() {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
        assert!(weg(Quelle::Schirm(0)) && weg(Quelle::Schirm(0x7fff_fff0)) && weg(Quelle::Fenster(0)));
        assert!(!weg(Quelle::Schirm(unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }.0 as isize)));
    }
    #[test]
    fn groessen() {
        assert_eq!(zielgroesse((2560, 1440), 1440), (2560, 1440));
        assert_eq!(zielgroesse((2560, 1440), 1080), (1920, 1080));
        assert_eq!(zielgroesse((1280, 721), 1080), (1280, 722));
        assert_eq!(zielgroesse((5120, 1440), 1440).0, 4096);
        let (_, z) = einpassen((1000, 1000), (1920, 1080));
        assert_eq!((z.left, z.right - z.left, z.bottom), (420, 1080, 1080));
    }
}
