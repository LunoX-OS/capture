//! Kleine Meldung unten rechts und ein leiser Klang. Nimmt dem Spiel nie die Eingabe weg und ist in Aufnahmen nicht zu sehen.

use crate::zeichnen::{farbe, kreis, rund, Stift, HELL, LEISE, ROT};
use std::cell::RefCell;
use std::time::Instant;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT, SND_SYSTEM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

const B: f32 = 340.0;
const H: f32 = 76.0;
const DAUER: f32 = 2.6;

struct Bild {
    fenster: HWND,
    stift: Stift,
    dc: HDC,
    bmp: HBITMAP,
    groesse: (i32, i32),
    seit: Instant,
    rand: RECT,
}
impl Drop for Bild {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.dc);
            let _ = DeleteObject(self.bmp.into());
            let _ = DestroyWindow(self.fenster);
        }
    }
}
thread_local! {
    static JETZT: RefCell<Option<Bild>> = const { RefCell::new(None) };
}

/// Zeigt die Meldung auf dem Bildschirm, auf dem gerade gearbeitet oder gespielt wird
pub fn zeigen(titel: &str, text: &str, gut: bool) -> windows::core::Result<()> {
    unsafe {
        JETZT.take();
        let m = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let i = GetModuleHandleW(None)?;
        let k = w!("LunoxCaptureHinweis");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(verfahren), hInstance: i.into(), lpszClassName: k, ..Default::default() });
        let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, k, w!(""), WS_POPUP, mi.rcWork.right - 10, mi.rcWork.bottom - 10, 1, 1, None, None, Some(i.into()), None)?;
        let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        let s = GetDpiForWindow(h) as f32 / 96.0;
        let g = ((B * s) as i32, (H * s) as i32);
        let dc = CreateCompatibleDC(None);
        let kopf = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: g.0, biHeight: -g.1, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut daten = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &kopf, DIB_RGB_COLORS, &mut daten, None, 0)?;
        SelectObject(dc, bmp.into());
        let stift = Stift::auf_dc(dc, RECT { left: 0, top: 0, right: g.0, bottom: g.1 }, s)?;
        let b = Bild { fenster: h, stift, dc, bmp, groesse: g, seit: Instant::now(), rand: mi.rcWork };
        b.stift.rahmen(|z| malen(z, titel, text, gut))?;
        b.setzen();
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        SetTimer(Some(h), 1, 10, None);
        JETZT.set(Some(b));
        Ok(())
    }
}
pub fn malen(z: &Stift, titel: &str, text: &str, gut: bool) {
    let r = D2D_RECT_F { left: 1.0, top: 1.0, right: B - 1.0, bottom: H - 1.0 };
    z.flaeche(&rund(r, 18.0), farbe(0x15, 0x11, 0x13, 0.97));
    z.linie(&rund(D2D_RECT_F { left: 1.5, top: 1.5, right: B - 1.5, bottom: H - 1.5 }, 17.5), farbe(0xff, 0xff, 0xff, 0.13), 1.0);
    let (x, y) = (37.0, H / 2.0);
    z.scheibe(&kreis(x, y, 17.0), farbe(0xff, 0xff, 0xff, 0.07));
    z.scheibe(&kreis(x, y, 7.5), if gut { ROT } else { LEISE });
    z.text(titel, D2D_RECT_F { left: 68.0, top: 17.0, right: B - 16.0, bottom: 40.0 }, 14.5, true, HELL);
    z.text(text, D2D_RECT_F { left: 68.0, top: 39.0, right: B - 16.0, bottom: 62.0 }, 12.5, false, LEISE);
}
impl Bild {
    /// false: vorbei
    fn setzen(&self) -> bool {
        let t = self.seit.elapsed().as_secs_f32();
        let weich = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
        let da = weich(t / 0.28) * (1.0 - weich((t - DAUER) / 0.25));
        let rand = (16.0 * self.stift.mass) as i32;
        let p = POINT { x: self.rand.right - self.groesse.0 - rand + ((1.0 - da) * 28.0 * self.stift.mass) as i32, y: self.rand.bottom - self.groesse.1 - rand };
        let bl = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (da * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let _ = unsafe { UpdateLayeredWindow(self.fenster, None, Some(&p), Some(&SIZE { cx: self.groesse.0, cy: self.groesse.1 }), Some(self.dc), Some(&POINT::default()), COLORREF(0), Some(&bl), ULW_ALPHA) };
        t < DAUER + 0.25
    }
}
unsafe extern "system" fn verfahren(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_TIMER {
        let laeuft = JETZT.with_borrow(|b| b.as_ref().filter(|b| b.fenster == h).is_some_and(|b| b.setzen()));
        if !laeuft {
            let _ = unsafe { KillTimer(Some(h), 1) };
            // Erst herausnehmen, dann fallen lassen: beim Zerstoeren ruft Windows hier wieder an
            let alt = JETZT.take();
            drop(alt);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

/// Zwei kurze Toene nach oben: gespeichert. Einer nach unten: ging nicht.
pub fn klang(gut: bool) {
    static KLAENGE: std::sync::OnceLock<[Vec<u8>; 2]> = std::sync::OnceLock::new();
    let k = &KLAENGE.get_or_init(|| [wav(&[(330.0, 0.0), (247.0, 0.07)]), wav(&[(659.0, 0.0), (988.0, 0.06)])])[gut as usize];
    // Die Daten leben bis zum Programmende, Windows darf sie nebenher lesen
    let _ = unsafe { PlaySoundW(windows::core::PCWSTR(k.as_ptr() as _), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM) };
}
fn wav(toene: &[(f32, f32)]) -> Vec<u8> {
    const R: u32 = 44100;
    let n = R as usize / 3;
    let mut d = vec![0f32; n];
    for (f, ab) in toene {
        for (i, w) in d.iter_mut().enumerate() {
            let t = i as f32 / R as f32 - ab;
            if t > 0.0 {
                let p = t * f * std::f32::consts::TAU;
                *w += (p.sin() + 0.25 * (2.0 * p).sin()) * (t * 400.0).min(1.0) * (-t * 22.0).exp() * 0.11;
            }
        }
    }
    let mut w = b"RIFF".to_vec();
    w.extend((36 + n as u32 * 2).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend([1u16, 1].iter().flat_map(|x| x.to_le_bytes()));
    w.extend([R, R * 2].iter().flat_map(|x| x.to_le_bytes()));
    w.extend([2u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    w.extend(b"data");
    w.extend((n as u32 * 2).to_le_bytes());
    w.extend(d.iter().flat_map(|x| ((x * 32767.0) as i16).to_le_bytes()));
    w
}
