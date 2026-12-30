//! Screenshot: Erst wird der ganze Schreibtisch festgehalten, dann liegt das stehende Bild ueber allem. Ziehen, zuschneiden,
//! markieren, verdecken, fertig. Nichts wird vorher gespeichert, und was verdeckt ist, steht in keiner Datei.

use crate::einstellungen::{dateiname, Einstellungen};
use crate::spiel;
use crate::zeichnen::{farbe, kreis, p, rund, Farbe, Stift, HELL, LEISE, ROT};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::Instant;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STREAM_SEEK_SET};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Matrix3x2, Vector2};

pub struct Ergebnis {
    pub datei: Option<PathBuf>,
    pub kopiert: bool,
}
impl Ergebnis {
    pub fn titel(&self) -> &'static str {
        match (self.datei.is_some(), self.kopiert) {
            (true, true) => "Screenshot gespeichert und kopiert",
            (true, false) => "Screenshot gespeichert",
            _ => "Screenshot kopiert",
        }
    }
}
type Erg<T> = Result<T, String>;
fn text(e: windows::core::Error) -> String {
    e.message()
}

/// Bildpunkte BGRA, Zeile fuer Zeile. `x`, `y`: wo die linke obere Ecke auf dem Schreibtisch liegt
#[derive(Clone)]
pub struct Bild {
    x: i32,
    y: i32,
    b: i32,
    h: i32,
    punkte: Vec<u32>,
}
impl Bild {
    fn schreibtisch() -> Erg<Self> {
        unsafe {
            let [x, y, b, h] = [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN].map(|m| GetSystemMetrics(m));
            Self::holen(RECT { left: x, top: y, right: x + b, bottom: y + h })
        }
    }
    fn holen(r: RECT) -> Erg<Self> {
        unsafe {
            let (b, h) = (r.right - r.left, r.bottom - r.top);
            let von = GetDC(None);
            let dc = CreateCompatibleDC(Some(von));
            let kopf = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: b, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut z = std::ptr::null_mut();
            let r = CreateDIBSection(Some(dc), &kopf, DIB_RGB_COLORS, &mut z, None, 0).and_then(|bmp| {
                let alt = SelectObject(dc, bmp.into());
                let g = BitBlt(dc, 0, 0, b, h, Some(von), r.left, r.top, SRCCOPY | CAPTUREBLT);
                let _ = GdiFlush();
                // Die Durchsicht laesst Windows leer
                let punkte = std::slice::from_raw_parts(z as *const u32, (b * h) as usize).iter().map(|p| p | 0xff00_0000).collect();
                SelectObject(dc, alt);
                let _ = DeleteObject(bmp.into());
                g.map(|_| Self { x: r.left, y: r.top, b, h, punkte })
            });
            let _ = DeleteDC(dc);
            ReleaseDC(None, von);
            r.map_err(text)
        }
    }
    fn ausschnitt(&self, r: R) -> Self {
        let (x, y, b, h) = (r.x0 as i32, r.y0 as i32, r.b() as i32, r.h() as i32);
        let punkte = (y..y + h).flat_map(|z| &self.punkte[(z * self.b + x) as usize..][..b as usize]).copied().collect();
        Self { x: self.x + x, y: self.y + y, b, h, punkte }
    }
    fn auf(&self, z: &ID2D1RenderTarget) -> windows::core::Result<ID2D1Bitmap> {
        let e = D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE }, dpiX: 96.0, dpiY: 96.0 };
        unsafe { z.CreateBitmap(D2D_SIZE_U { width: self.b as u32, height: self.h as u32 }, Some(self.punkte.as_ptr() as _), self.b as u32 * 4, &e) }
    }
    /// Mittlere Farbe
    fn mittel(&self, r: R) -> [f32; 3] {
        let (mut s, mut n) = ([0f32; 3], 0f32);
        for y in (r.y0.max(0.0) as i32..(r.y1 as i32).min(self.h)).step_by(2) {
            for x in (r.x0.max(0.0) as i32..(r.x1 as i32).min(self.b)).step_by(2) {
                let p = self.punkte[(y * self.b + x) as usize];
                for (k, s) in s.iter_mut().enumerate() {
                    *s += (p >> (16 - 8 * k) & 255) as f32;
                }
                n += 1.0;
            }
        }
        s.map(|s| s / n.max(1.0))
    }
}

/// Rechteck in Bildpunkten des stehenden Bildes
#[derive(Clone, Copy, PartialEq, Debug, Default)]
struct R {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}
impl R {
    fn aus(a: Vector2, b: Vector2) -> Self {
        Self { x0: a.X.min(b.X).round(), y0: a.Y.min(b.Y).round(), x1: a.X.max(b.X).round(), y1: a.Y.max(b.Y).round() }
    }
    fn b(self) -> f32 {
        self.x1 - self.x0
    }
    fn h(self) -> f32 {
        self.y1 - self.y0
    }
    fn hat(self, q: Vector2) -> bool {
        q.X >= self.x0 && q.X < self.x1 && q.Y >= self.y0 && q.Y < self.y1
    }
    fn in_(self, o: R) -> Self {
        Self { x0: self.x0.clamp(o.x0, o.x1), y0: self.y0.clamp(o.y0, o.y1), x1: self.x1.clamp(o.x0, o.x1), y1: self.y1.clamp(o.y0, o.y1) }
    }
    fn d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x0, top: self.y0, right: self.x1, bottom: self.y1 }
    }
    fn weiter(self, d: f32) -> Self {
        Self { x0: self.x0 - d, y0: self.y0 - d, x1: self.x1 + d, y1: self.y1 + d }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Werkzeug {
    Schnitt,
    Stift,
    Pfeil,
    Rahmen,
    Marker,
    Verdecken,
}
const WERKZEUGE: [(Werkzeug, &str); 6] = [(Werkzeug::Schnitt, "Zuschneiden"), (Werkzeug::Stift, "Stift"), (Werkzeug::Pfeil, "Pfeil"), (Werkzeug::Rahmen, "Rahmen"), (Werkzeug::Marker, "Textmarker"), (Werkzeug::Verdecken, "Verdecken")];
const FARBEN: [Farbe; 4] = [ROT, farbe(0xff, 0xc4, 0x2e, 1.0), farbe(0x35, 0xc7, 0x8a, 1.0), farbe(0xff, 0xff, 0xff, 1.0)];

#[derive(Clone)]
enum Form {
    Zug(Vec<Vector2>, Farbe, f32),
    Marker(Vec<Vector2>, Farbe, f32),
    Pfeil(Vector2, Vector2, Farbe, f32),
    Rahmen(R, Farbe, f32),
    /// Nur die mittlere Farbe bleibt vom Verdeckten uebrig. Die Kacheln sind gewuerfelt, aus ihnen laesst sich nichts zurueckrechnen.
    Verdeckt(R, [f32; 3]),
}
impl Form {
    fn malen(&self, s: &Stift) {
        match self {
            Form::Zug(z, f, d) => s.zug(z, false, *f, *d),
            Form::Marker(z, f, d) => s.zug(z, false, Farbe { a: 0.38, ..*f }, *d),
            Form::Rahmen(r, f, d) => s.linie(&rund(r.d2d(), d * 1.2), *f, *d),
            Form::Pfeil(a, b, f, d) => {
                let (dx, dy) = (b.X - a.X, b.Y - a.Y);
                let l = dx.hypot(dy);
                if l < 1.0 {
                    return;
                }
                let (ex, ey) = (dx / l, dy / l);
                let k = (d * 4.5).min(l);
                let hals = p(b.X - ex * k * 0.8, b.Y - ey * k * 0.8);
                s.strecke(*a, hals, *f, *d);
                let seite = |v: f32| p(b.X - ex * k - ey * k * v, b.Y - ey * k + ex * k * v);
                s.zug(&[*b, seite(0.52), hals, seite(-0.52)], true, *f, 0.0);
            }
            Form::Verdeckt(r, m) => {
                let k = (r.b().min(r.h()) / 3.0).clamp(8.0, 22.0);
                unsafe { s.ziel.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED) };
                let (nx, ny) = ((r.b() / k).ceil() as u32, (r.h() / k).ceil() as u32);
                for (x, y) in (0..ny).flat_map(|y| (0..nx).map(move |x| (x, y))) {
                    let w = (wuerfel(x, y) - 0.5) * 44.0;
                    let [a, b, c] = m.map(|v| (v * 0.86 + 12.0 + w).clamp(0.0, 255.0) as u8);
                    let q = R { x0: r.x0 + x as f32 * k, y0: r.y0 + y as f32 * k, x1: r.x0 + (x + 1) as f32 * k, y1: r.y0 + (y + 1) as f32 * k }.in_(*r);
                    s.kasten(&q.d2d(), farbe(a, b, c, 1.0));
                }
                unsafe { s.ziel.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            }
        }
    }
}
fn wuerfel(x: u32, y: u32) -> f32 {
    let mut n = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    ((n ^ n >> 13) & 0xffff) as f32 / 65535.0
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Knopf {
    W(Werkzeug),
    Farbe(usize),
    Zurueck,
    Weg,
    Fertig,
}
#[derive(Clone, Copy, PartialEq)]
enum Zug {
    Nein,
    /// Neuer Bereich ab hier
    Neu(Vector2),
    /// Kanten: links, oben, rechts, unten
    Kante([bool; 4]),
    Schieben(Vector2, R),
    Form(Vector2),
}
struct Knips {
    bild: Bild,
    fenster: Vec<R>,
    schirme: Vec<(R, f32)>,
    wahl: Option<R>,
    zug: Zug,
    werkzeug: Werkzeug,
    farbe: usize,
    dick: f32,
    formen: Vec<Form>,
    maus: Vector2,
    druck: Option<Knopf>,
    seit: Instant,
    /// Ab wann die Leiste da ist
    leiste_seit: Option<Instant>,
    sofort: bool,
    ende: Option<bool>,
}
const KN: f32 = 40.0;
impl Knips {
    fn neu(bild: Bild, fenster: Vec<R>, schirme: Vec<(R, f32)>, sofort: bool) -> Self {
        Self { bild, fenster, schirme, wahl: None, zug: Zug::Nein, werkzeug: Werkzeug::Schnitt, farbe: 0, dick: 5.0, formen: Vec::new(), maus: p(-1.0, -1.0), druck: None, seit: Instant::now(), leiste_seit: None, sofort, ende: None }
    }
    fn alles(&self) -> R {
        R { x0: 0.0, y0: 0.0, x1: self.bild.b as f32, y1: self.bild.h as f32 }
    }
    fn schirm(&self, q: Vector2) -> (R, f32) {
        self.schirme.iter().find(|(r, _)| r.hat(q)).or(self.schirme.first()).copied().unwrap_or((self.alles(), 1.0))
    }
    /// Das Fenster unter der Maus, auf seinen Bildschirm begrenzt
    fn unter(&self) -> R {
        let (s, _) = self.schirm(self.maus);
        self.fenster.iter().find(|r| r.hat(self.maus)).map_or(s, |r| r.in_(s))
    }
    fn bearbeitet(&self) -> bool {
        self.leiste_seit.is_some()
    }
    /// Rahmen der Leiste, Knoepfe und Mass des Bildschirms
    fn leiste(&self) -> Option<(R, Vec<(Knopf, R)>, f32)> {
        let w = self.wahl.filter(|_| self.bearbeitet())?;
        let (s, m) = self.schirm(p((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0));
        let alle: Vec<(Knopf, f32)> = WERKZEUGE.iter().map(|(w, _)| (Knopf::W(*w), KN)).chain((0..FARBEN.len()).map(|i| (Knopf::Farbe(i), 28.0))).chain([(Knopf::Zurueck, KN), (Knopf::Weg, KN), (Knopf::Fertig, 92.0)]).collect();
        // Zwischen den Gruppen etwas mehr Luft
        let luft = |k: Knopf| match k {
            Knopf::Farbe(0) | Knopf::Zurueck | Knopf::Weg => 14.0,
            Knopf::W(Werkzeug::Schnitt) => 0.0,
            Knopf::Farbe(_) => 0.0,
            _ => 4.0,
        };
        let b: f32 = alle.iter().map(|(k, b)| b + luft(*k)).sum::<f32>() + 16.0;
        let (b, h) = (b * m, (KN + 16.0) * m);
        let x = ((w.x0 + w.x1 - b) / 2.0).clamp(s.x0 + 8.0, (s.x1 - b - 8.0).max(s.x0 + 8.0)).round();
        let l = 14.0 * m;
        let y = if w.y1 + l + h < s.y1 { w.y1 + l } else if w.y0 - l - h > s.y0 { w.y0 - l - h } else { w.y1.min(s.y1) - l - h };
        let r = R { x0: x, y0: y.round(), x1: x + b, y1: y.round() + h };
        let mut x = r.x0 + 8.0 * m;
        let k = alle.into_iter().map(|(k, b)| {
            x += luft(k) * m;
            let q = R { x0: x, y0: r.y0 + 8.0 * m, x1: x + b * m, y1: r.y0 + (8.0 + KN) * m };
            x += b * m;
            (k, q)
        });
        Some((r, k.collect(), m))
    }
    /// Welche Kanten liegen unter der Maus?
    fn kanten(&self) -> [bool; 4] {
        let Some(w) = self.wahl else { return [false; 4] };
        let (q, d) = (self.maus, 8.0 * self.schirm(self.maus).1);
        if !w.weiter(d).hat(q) {
            return [false; 4];
        }
        let nah = |a: f32, b: f32| (a - b).abs() < d;
        [nah(q.X, w.x0), nah(q.Y, w.y0), nah(q.X, w.x1), nah(q.Y, w.y1)]
    }
    fn zeiger(&self) -> windows::core::PCWSTR {
        if !self.bearbeitet() {
            return IDC_CROSS;
        }
        if self.leiste().is_some_and(|(r, ..)| r.hat(self.maus)) && self.zug == Zug::Nein {
            return IDC_ARROW;
        }
        let k = if let Zug::Kante(k) = self.zug { k } else { self.kanten() };
        match k {
            [true, true, ..] | [_, _, true, true] => IDC_SIZENWSE,
            [true, _, _, true] | [_, true, true, _] => IDC_SIZENESW,
            [true, ..] | [_, _, true, _] => IDC_SIZEWE,
            [_, true, ..] | [_, _, _, true] => IDC_SIZENS,
            _ if self.werkzeug == Werkzeug::Schnitt && self.wahl.is_some_and(|w| w.hat(self.maus)) => IDC_SIZEALL,
            _ => IDC_CROSS,
        }
    }
    /// Nimmt ein Doppelklick hier das Bild? Auf der Leiste, an den Kanten und beim Malen sind es nur zwei schnelle Klicks
    fn nimmt(&self) -> bool {
        self.werkzeug == Werkzeug::Schnitt && self.bearbeitet() && self.wahl.is_some_and(|w| w.hat(self.maus)) && !self.leiste().is_some_and(|(r, ..)| r.hat(self.maus)) && !self.kanten().contains(&true)
    }
    fn runter(&mut self) {
        let q = self.maus;
        if !self.bearbeitet() {
            self.zug = Zug::Neu(q);
            return;
        }
        if let Some((r, k, _)) = self.leiste() {
            if r.hat(q) {
                self.druck = k.iter().find(|(_, r)| r.hat(q)).map(|k| k.0);
                return;
            }
        }
        let k = self.kanten();
        let innen = self.wahl.is_some_and(|w| w.hat(q));
        if k.contains(&true) {
            self.zug = Zug::Kante(k);
        } else if self.werkzeug == Werkzeug::Schnitt {
            // Daneben: ein neuer Bereich
            self.zug = if innen { Zug::Schieben(q, self.wahl.unwrap()) } else { Zug::Neu(q) };
        } else if innen {
            self.zug = Zug::Form(q);
            let (f, d) = (FARBEN[self.farbe], self.dick * self.schirm(q).1);
            let leer = R { x0: q.X, y0: q.Y, x1: q.X, y1: q.Y };
            self.formen.push(match self.werkzeug {
                Werkzeug::Stift => Form::Zug(vec![q], f, d),
                Werkzeug::Marker => Form::Marker(vec![q], f, d * 4.0),
                Werkzeug::Pfeil => Form::Pfeil(q, q, f, d),
                Werkzeug::Rahmen => Form::Rahmen(leer, f, d),
                _ => Form::Verdeckt(leer, [0.0; 3]),
            });
        }
    }
    fn bewegt(&mut self, gerade: bool) {
        let (q, alles) = (self.maus, self.alles());
        match self.zug {
            Zug::Nein => {}
            Zug::Neu(a) => {
                // Ein paar Punkte Wackeln sind noch ein Klick
                if self.wahl.is_some_and(|_| !self.bearbeitet()) || (q.X - a.X).abs().max((q.Y - a.Y).abs()) > 5.0 {
                    self.leiste_seit = None;
                    self.formen.clear();
                    self.wahl = Some(R::aus(a, p(q.X + 1.0, q.Y + 1.0)).in_(alles));
                }
            }
            Zug::Kante(k) => {
                if let Some(w) = &mut self.wahl {
                    let (x, y) = (q.X.round(), q.Y.round());
                    if k[0] { w.x0 = x.min(w.x1 - 8.0) } else if k[2] { w.x1 = x.max(w.x0 + 8.0) }
                    if k[1] { w.y0 = y.min(w.y1 - 8.0) } else if k[3] { w.y1 = y.max(w.y0 + 8.0) }
                    *w = w.in_(alles);
                }
            }
            Zug::Schieben(a, r) => {
                let dx = (q.X - a.X).round().clamp(-r.x0, alles.x1 - r.x1);
                let dy = (q.Y - a.Y).round().clamp(-r.y0, alles.y1 - r.y1);
                self.wahl = Some(R { x0: r.x0 + dx, y0: r.y0 + dy, x1: r.x1 + dx, y1: r.y1 + dy });
            }
            Zug::Form(a) => {
                let w = self.wahl.unwrap_or(alles);
                let mitte = &self.bild;
                match self.formen.last_mut() {
                    Some(Form::Zug(z, ..)) => z.push(q),
                    Some(Form::Marker(z, ..)) if gerade => {
                        z.truncate(1);
                        z.push(p(q.X, a.Y));
                    }
                    Some(Form::Marker(z, ..)) => z.push(q),
                    Some(Form::Pfeil(_, b, ..)) => {
                        // Umschalt: in Schritten von 45 Grad
                        *b = if gerade {
                            let (l, t) = ((q.X - a.X).hypot(q.Y - a.Y), (q.Y - a.Y).atan2(q.X - a.X));
                            let t = (t / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                            p(a.X + l * t.cos(), a.Y + l * t.sin())
                        } else {
                            q
                        }
                    }
                    Some(Form::Rahmen(r, ..)) => *r = R::aus(a, q),
                    Some(Form::Verdeckt(r, m)) => {
                        *r = R::aus(a, q).in_(w);
                        *m = mitte.mittel(*r);
                    }
                    None => {}
                }
            }
        }
    }
    fn hoch(&mut self) {
        if let Some(k) = self.druck.take() {
            if self.leiste().is_some_and(|(_, l, _)| l.iter().any(|(a, r)| *a == k && r.hat(self.maus))) {
                self.knopf(k);
            }
            return;
        }
        match std::mem::replace(&mut self.zug, Zug::Nein) {
            Zug::Neu(_) if !self.bearbeitet() => {
                // Nur geklickt: das Fenster darunter
                let w = self.wahl.filter(|w| w.b() >= 4.0 && w.h() >= 4.0).unwrap_or_else(|| self.unter());
                self.wahl = Some(w.in_(self.alles()));
                if self.sofort {
                    self.ende = Some(true);
                } else {
                    self.leiste_seit = Some(Instant::now());
                }
            }
            Zug::Form(_) => {
                // Ein versehentlicher Klick hinterlaesst nichts
                let leer = match self.formen.last() {
                    Some(Form::Pfeil(a, b, ..)) => (a.X - b.X).hypot(a.Y - b.Y) < 6.0,
                    Some(Form::Rahmen(r, ..) | Form::Verdeckt(r, _)) => r.b() < 4.0 || r.h() < 4.0,
                    Some(Form::Zug(z, ..) | Form::Marker(z, ..)) => z.len() < 2,
                    None => false,
                };
                if leer {
                    self.formen.pop();
                }
            }
            _ => {}
        }
    }
    fn knopf(&mut self, k: Knopf) {
        match k {
            Knopf::W(w) => self.werkzeug = w,
            Knopf::Farbe(f) => {
                self.farbe = f;
                if matches!(self.werkzeug, Werkzeug::Schnitt | Werkzeug::Verdecken) {
                    self.werkzeug = Werkzeug::Pfeil;
                }
            }
            Knopf::Zurueck => {
                self.formen.pop();
            }
            Knopf::Weg => self.ende = Some(false),
            Knopf::Fertig => self.ende = Some(self.wahl.is_some()),
        }
    }
    fn taste(&mut self, vk: VIRTUAL_KEY, strg: bool) {
        match vk {
            VK_ESCAPE => self.ende = Some(false),
            VK_RETURN => self.ende = Some(self.wahl.is_some() && self.bearbeitet()),
            VK_C | VK_S if strg && self.bearbeitet() => self.ende = Some(true),
            // Mitten im Ziehen verschoebe die Maus sonst die Form davor
            VK_Z if strg && matches!(self.zug, Zug::Nein) => self.knopf(Knopf::Zurueck),
            VK_A if strg && !self.bearbeitet() => {
                self.wahl = Some(self.schirm(self.maus).0);
                self.leiste_seit = Some(Instant::now());
            }
            VK_1 | VK_2 | VK_3 | VK_4 | VK_5 | VK_6 if self.bearbeitet() => self.werkzeug = WERKZEUGE[(vk.0 - VK_1.0) as usize].0,
            _ => {}
        }
    }
    /// Laeuft noch eine Bewegung?
    fn lebt(&self) -> bool {
        self.seit.elapsed().as_secs_f32() < 0.25 || self.leiste_seit.is_some_and(|t| t.elapsed().as_secs_f32() < 0.35)
    }

    // ---------- Zeichnen ----------
    fn malen(&self, s: &Stift, bmp: &ID2D1Bitmap, da: f32, leiste_da: f32) {
        let alles = self.alles();
        unsafe { s.ziel.DrawBitmap(bmp, Some(&alles.d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None) };
        let w = self.wahl.unwrap_or_else(|| self.unter());
        let dunkel = farbe(0x0a, 0x07, 0x08, 0.55 * da);
        for r in [R { y1: w.y0, ..alles }, R { y0: w.y1, ..alles }, R { y0: w.y0, y1: w.y1, x1: w.x0, ..alles }, R { y0: w.y0, y1: w.y1, x0: w.x1, ..alles }] {
            if r.b() > 0.0 && r.h() > 0.0 {
                s.kasten(&r.d2d(), dunkel);
            }
        }
        unsafe { s.ziel.PushAxisAlignedClip(&w.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) };
        for f in &self.formen {
            f.malen(s);
        }
        unsafe { s.ziel.PopAxisAlignedClip() };
        let (schirm, m) = self.schirm(if self.bearbeitet() { p((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0) } else { self.maus });
        let rand = w.weiter(0.5 * m);
        if self.wahl.is_some() {
            s.linie(&rund(rand.d2d(), 0.0), Farbe { a: da, ..ROT }, 1.5 * m);
        } else {
            s.linie(&rund(rand.d2d(), 0.0), Farbe { a: 0.55 * da, ..HELL }, 1.5 * m);
        }
        if self.bearbeitet() {
            let (mx, my) = ((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0);
            for (x, y) in [(w.x0, w.y0), (mx, w.y0), (w.x1, w.y0), (w.x1, my), (w.x1, w.y1), (mx, w.y1), (w.x0, w.y1), (w.x0, my)] {
                s.scheibe(&kreis(x, y, 5.0 * m), farbe(0x15, 0x11, 0x13, 0.9));
                s.scheibe(&kreis(x, y, 3.6 * m), HELL);
            }
        }
        // Masse oben links am Bereich
        let t = format!("{} × {}", w.b() as i32, w.h() as i32);
        let b = s.breite(&t, 12.5 * m, true) + 18.0 * m;
        let y = if w.y0 - 32.0 * m > schirm.y0 { w.y0 - 32.0 * m } else { w.y0 + 8.0 * m };
        let x = w.x0.max(schirm.x0 + 4.0) + if y > w.y0 { 8.0 * m } else { 0.0 };
        let r = R { x0: x, y0: y, x1: x + b, y1: y + 24.0 * m };
        s.flaeche(&rund(r.d2d(), 8.0 * m), farbe(0x15, 0x11, 0x13, 0.88 * da));
        s.text_mittig(&t, r.d2d(), 12.5 * m, true, Farbe { a: da, ..HELL });
        if self.wahl.is_none() {
            self.anleitung(s, schirm, m, da);
        }
        if let Some((r, k, m)) = self.leiste() {
            self.leiste_malen(s, r, &k, m, leiste_da);
        }
    }
    fn anleitung(&self, s: &Stift, schirm: R, m: f32, da: f32) {
        let t = "Bereich ziehen oder Fenster anklicken    Esc bricht ab";
        let b = s.breite(t, 13.5 * m, false) + 36.0 * m;
        let x = (schirm.x0 + schirm.x1 - b) / 2.0;
        let y = schirm.y0 + (28.0 - 12.0 * (1.0 - da)) * m;
        let r = R { x0: x, y0: y, x1: x + b, y1: y + 38.0 * m };
        // Steht nie im Weg
        if r.weiter(30.0 * m).hat(self.maus) {
            return;
        }
        s.flaeche(&rund(r.d2d(), 19.0 * m), farbe(0x15, 0x11, 0x13, 0.9 * da));
        s.linie(&rund(r.d2d(), 19.0 * m), farbe(0xff, 0xff, 0xff, 0.12 * da), 1.0);
        s.text_mittig(t, r.d2d(), 13.5 * m, false, Farbe { a: da, ..HELL });
    }
    fn leiste_malen(&self, s: &Stift, r: R, knoepfe: &[(Knopf, R)], m: f32, da: f32) {
        unsafe { s.ziel.SetTransform(&Matrix3x2::translation(0.0, (1.0 - da) * 12.0 * m)) };
        for (i, a) in [(9.0, 0.05), (6.0, 0.08), (3.0, 0.12)] {
            let q = R { y0: r.y0 + 4.0 * m, y1: r.y1 + 6.0 * m, ..r }.weiter(i * m);
            s.flaeche(&rund(q.d2d(), (18.0 + i) * m), farbe(0, 0, 0, a * da));
        }
        s.verlauf(&rund(r.d2d(), 18.0 * m), farbe(0x26, 0x1f, 0x22, 0.98 * da), farbe(0x17, 0x12, 0x14, 0.98 * da));
        s.linie(&rund(r.weiter(-0.5).d2d(), 18.0 * m), farbe(0xff, 0xff, 0xff, 0.10 * da), 1.0);
        for (k, q) in knoepfe {
            let drauf = q.hat(self.maus) && self.zug == Zug::Nein;
            let unten = self.druck == Some(*k) && drauf;
            if let Knopf::Farbe(i) = k {
                let (x, y) = ((q.x0 + q.x1) / 2.0, (q.y0 + q.y1) / 2.0);
                if *i == self.farbe {
                    s.ring(&kreis(x, y, 11.0 * m), Farbe { a: 0.9 * da, ..HELL }, 1.6 * m);
                }
                s.scheibe(&kreis(x, y, if drauf { 8.0 } else { 7.0 } * m), Farbe { a: da, ..FARBEN[*i] });
                continue;
            }
            let an = *k == Knopf::W(self.werkzeug) || *k == Knopf::Fertig;
            let tot = *k == Knopf::Zurueck && self.formen.is_empty();
            // Relief: Licht von oben links, gedrueckt kehrt es sich um
            let (o, u) = match (an, unten) {
                (true, false) => (farbe(0xff, 0x4d, 0x58, da), farbe(0xc9, 0x18, 0x26, da)),
                (true, true) => (farbe(0xb8, 0x14, 0x21, da), farbe(0xe0, 0x2b, 0x38, da)),
                (false, false) => (farbe(0xff, 0xff, 0xff, if drauf { 0.17 } else { 0.10 } * da), farbe(0xff, 0xff, 0xff, if drauf { 0.08 } else { 0.03 } * da)),
                (false, true) => (farbe(0, 0, 0, 0.35 * da), farbe(0xff, 0xff, 0xff, 0.05 * da)),
            };
            let e = rund(q.d2d(), 12.0 * m);
            if !unten {
                let t = R { y0: q.y0 + 2.0 * m, y1: q.y1 + 2.0 * m, ..*q };
                s.flaeche(&rund(t.d2d(), 12.0 * m), farbe(0, 0, 0, 0.35 * da));
                if !an {
                    s.flaeche(&e, farbe(0x22, 0x1b, 0x1e, da));
                }
            }
            s.verlauf(&e, o, u);
            s.linie(&rund(q.weiter(-0.5 * m).d2d(), 11.5 * m), farbe(0xff, 0xff, 0xff, if an { 0.28 } else { 0.10 } * da), 1.0);
            let f = Farbe { a: if tot { 0.3 } else { 1.0 } * da, ..HELL };
            zeichen(s, *k, *q, m, f);
        }
        // Name des Knopfs unter der Maus
        if let Some((k, q)) = knoepfe.iter().find(|(_, q)| q.hat(self.maus)).filter(|_| self.zug == Zug::Nein) {
            let t = match k {
                Knopf::W(w) => WERKZEUGE.iter().position(|x| x.0 == *w).map(|i| format!("{}  {}", WERKZEUGE[i].1, i + 1)).unwrap_or_default(),
                Knopf::Zurueck => "Rückgängig  Strg+Z".into(),
                Knopf::Weg => "Abbrechen  Esc".into(),
                Knopf::Fertig => "Eingabe".into(),
                Knopf::Farbe(_) => String::new(),
            };
            if !t.is_empty() {
                let b = s.breite(&t, 12.0 * m, false) + 18.0 * m;
                let x = (q.x0 + q.x1 - b) / 2.0;
                let y = if r.y1 + 34.0 * m < self.schirm(p(q.x0, q.y0)).0.y1 { r.y1 + 8.0 * m } else { r.y0 - 32.0 * m };
                let q = R { x0: x, y0: y, x1: x + b, y1: y + 24.0 * m };
                s.flaeche(&rund(q.d2d(), 8.0 * m), farbe(0x15, 0x11, 0x13, 0.95 * da));
                s.text_mittig(&t, q.d2d(), 12.0 * m, false, Farbe { a: da, ..LEISE });
            }
        }
        unsafe { s.ziel.SetTransform(&Matrix3x2::identity()) };
    }
    /// Das fertige Bild: Ausschnitt mit allem, was daraufgemalt wurde
    fn fertig(&self) -> Erg<Bild> {
        let r = self.wahl.ok_or("Kein Bereich")?;
        let mut aus = self.bild.ausschnitt(r);
        if self.formen.is_empty() {
            return Ok(aus);
        }
        (|| unsafe {
            let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let b = w.CreateBitmap(aus.b as u32, aus.h as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let s = Stift::auf_bild(&b)?;
            let bmp = aus.auf(&s.ziel)?;
            s.rahmen(|s| {
                s.ziel.DrawBitmap(&bmp, None, 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
                s.ziel.SetTransform(&Matrix3x2::translation(-r.x0, -r.y0));
                for f in &self.formen {
                    f.malen(s);
                }
            })?;
            b.CopyPixels(std::ptr::null(), aus.b as u32 * 4, std::slice::from_raw_parts_mut(aus.punkte.as_mut_ptr() as *mut u8, aus.punkte.len() * 4))
        })()
        .map_err(text)?;
        Ok(aus)
    }
}
/// Kleine Bilder aus Strichen, 20 x 20 um die Mitte
fn zeichen(s: &Stift, k: Knopf, r: R, m: f32, f: Farbe) {
    let (mx, my) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
    let q = |x: f32, y: f32| p(mx + x * m, my + y * m);
    let l = |a: (f32, f32), b: (f32, f32)| s.strecke(q(a.0, a.1), q(b.0, b.1), f, 1.8 * m);
    match k {
        Knopf::W(Werkzeug::Schnitt) => {
            l((-5.0, -9.0), (-5.0, 5.0));
            l((-5.0, 5.0), (9.0, 5.0));
            l((-9.0, -5.0), (5.0, -5.0));
            l((5.0, -5.0), (5.0, 9.0));
        }
        Knopf::W(Werkzeug::Stift) => {
            s.zug(&[q(-8.0, 8.0), q(-6.8, 3.2), q(4.2, -7.8), q(7.8, -4.2), q(-3.2, 6.8), q(-8.0, 8.0)], true, Farbe { a: f.a * 0.28, ..f }, 0.0);
            for w in [(-8.0, 8.0), (-6.8, 3.2), (4.2, -7.8), (7.8, -4.2), (-3.2, 6.8), (-8.0, 8.0)].windows(2) {
                l(w[0], w[1]);
            }
        }
        Knopf::W(Werkzeug::Pfeil) => {
            l((-7.0, 7.0), (6.5, -6.5));
            l((-1.0, -7.0), (7.0, -7.0));
            l((7.0, -7.0), (7.0, 1.0));
        }
        Knopf::W(Werkzeug::Rahmen) => s.linie(&rund(R { x0: mx - 8.0 * m, y0: my - 6.5 * m, x1: mx + 8.0 * m, y1: my + 6.5 * m }.d2d(), 2.5 * m), f, 1.8 * m),
        Knopf::W(Werkzeug::Marker) => {
            s.strecke(q(-6.5, 1.0), q(6.5, 1.0), Farbe { a: f.a * 0.4, ..f }, 7.0 * m);
            l((-3.5, 4.5), (0.0, -6.5));
            l((0.0, -6.5), (3.5, 4.5));
            l((-2.3, 1.2), (2.3, 1.2));
        }
        Knopf::W(Werkzeug::Verdecken) => {
            for i in 0..9 {
                let (x, y) = ((i % 3) as f32 * 5.6 - 8.0, (i / 3) as f32 * 5.6 - 8.0);
                let a = [1.0, 0.35, 0.7, 0.5, 0.9, 0.3, 0.75, 0.45, 1.0][i];
                s.kasten(&R { x0: mx + x * m, y0: my + y * m, x1: mx + (x + 4.8) * m, y1: my + (y + 4.8) * m }.d2d(), Farbe { a: f.a * a, ..f });
            }
        }
        Knopf::Zurueck => {
            l((-7.5, -3.0), (3.0, -3.0));
            l((-7.5, -3.0), (-3.5, -7.0));
            l((-7.5, -3.0), (-3.5, 1.0));
            s.zug(&[q(3.0, -3.0), q(8.5, -3.0), q(8.5, 2.2), q(8.5, 7.0), q(-1.0, 7.0)], false, f, 1.8 * m);
        }
        Knopf::Weg => {
            l((-6.0, -6.0), (6.0, 6.0));
            l((6.0, -6.0), (-6.0, 6.0));
        }
        Knopf::Fertig => s.text_mittig("Fertig", r.d2d(), 14.0 * m, true, f),
        Knopf::Farbe(_) => {}
    }
}

// ---------- Fenster ----------
struct Offen {
    k: Knips,
    s: Stift,
    bmp: ID2D1Bitmap,
}
thread_local! {
    static OFFEN: RefCell<Option<Offen>> = const { RefCell::new(None) };
}
fn schirme(x: i32, y: i32) -> Vec<(R, f32)> {
    unsafe extern "system" fn eins(m: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        unsafe {
            let (mut a, mut b) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut a, &mut b);
            (*(l.0 as *mut Vec<(RECT, f32)>)).push((*r, a as f32 / 96.0));
            true.into()
        }
    }
    let mut v: Vec<(RECT, f32)> = Vec::new();
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(eins), LPARAM(&mut v as *mut _ as isize)) };
    v.into_iter().map(|(r, s)| (versetzt(r, x, y), s)).collect()
}
fn versetzt(r: RECT, x: i32, y: i32) -> R {
    R { x0: (r.left - x) as f32, y0: (r.top - y) as f32, x1: (r.right - x) as f32, y1: (r.bottom - y) as f32 }
}
/// Laeuft in einem eigenen Faden. None: abgebrochen
pub fn knipsen(e: &Einstellungen, ganz: bool) -> Erg<Option<Ergebnis>> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let bild = if ganz {
        unsafe {
            let mut q = POINT::default();
            let _ = GetCursorPos(&mut q);
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(q, MONITOR_DEFAULTTONEAREST), &mut m);
            Some(Bild::holen(m.rcMonitor)?)
        }
    } else {
        let b = Bild::schreibtisch()?;
        let f = spiel::fenster().into_iter().map(|(_, r)| versetzt(r, b.x, b.y)).collect();
        let s = schirme(b.x, b.y);
        waehlen(Knips::neu(b, f, s, e.bild_sofort)).map_err(text)?.map(|k| k.fertig()).transpose()?
    };
    let Some(b) = bild else { return Ok(None) };
    let png = png(&b).map_err(text)?;
    // Beides aus: Dann waere alles umsonst, also doch kopieren
    let kopieren = e.bild_kopieren || !e.bild_speichern;
    let kopiert = kopieren && in_ablage(&b, &png);
    let datei = if e.bild_speichern || !kopiert { Some(ablegen(&e.bilder(), &png)?) } else { None };
    Ok(Some(Ergebnis { datei, kopiert }))
}
fn ablegen(ordner: &Path, png: &[u8]) -> Erg<PathBuf> {
    std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
    let z = dateiname(ordner, "Screenshot", "png");
    // Erst unter anderem Namen: Ist die Platte voll, bleibt kein halbes Bild liegen
    let halb = z.with_extension("teil.png");
    std::fs::write(&halb, png).and_then(|_| crate::aufnahme::datei::umziehen(&halb, &z)).map_err(|e| {
        let _ = std::fs::remove_file(&halb);
        e.to_string()
    })?;
    Ok(z)
}
fn waehlen(k: Knips) -> windows::core::Result<Option<Knips>> {
    unsafe {
        let i = GetModuleHandleW(None)?;
        let name = w!("LunoxCaptureKnips");
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(verfahren), hInstance: i.into(), lpszClassName: name, ..Default::default() });
        let (x, y, b, h) = (k.bild.x, k.bild.y, k.bild.b, k.bild.h);
        let f = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, name, &HSTRING::from("Screenshot"), WS_POPUP, x, y, b, h, None, None, Some(i.into()), None)?;
        let s = Stift::auf_fenster(f, b as u32, h as u32)?;
        let bmp = k.bild.auf(&s.ziel)?;
        let mut o = Offen { k, s, bmp };
        o.k.maus = maus(f);
        o.k.seit = Instant::now();
        OFFEN.set(Some(o));
        let _ = ShowWindow(f, SW_SHOW);
        let _ = SetForegroundWindow(f);
        let _ = SetFocus(Some(f));
        SetTimer(Some(f), 1, 8, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
            if OFFEN.with_borrow(|o| o.as_ref().is_none_or(|o| o.k.ende.is_some())) {
                break;
            }
        }
        let o = OFFEN.take();
        let _ = DestroyWindow(f);
        Ok(o.map(|o| o.k).filter(|k| k.ende == Some(true)))
    }
}
fn maus(h: HWND) -> Vector2 {
    let mut q = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut q);
        let _ = ScreenToClient(h, &mut q);
    }
    p(q.x as f32, q.y as f32)
}
fn ort(lp: LPARAM) -> Vector2 {
    p((lp.0 & 0xffff) as i16 as f32, (lp.0 >> 16 & 0xffff) as i16 as f32)
}
unsafe extern "system" fn verfahren(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let strg = || GetKeyState(VK_CONTROL.0 as i32) < 0;
        let um = || GetKeyState(VK_SHIFT.0 as i32) < 0;
        // None: gehoert Windows
        let r = OFFEN.with(|o| {
            let mut o = o.try_borrow_mut().ok()?;
            let o = o.as_mut()?;
            let k = &mut o.k;
            match m {
                WM_PAINT => {
                    let weich = |t: f32, d: f32| 1.0 - (1.0 - (t / d).clamp(0.0, 1.0)).powi(3);
                    let da = weich(k.seit.elapsed().as_secs_f32(), 0.16);
                    let l = k.leiste_seit.map_or(0.0, |t| weich(t.elapsed().as_secs_f32(), 0.22));
                    if o.s.rahmen(|s| o.k.malen(s, &o.bmp, da, l)).is_err() {
                        // Grafikkarte weg (Treiber neu gestartet): lieber zu als ein schwarzer Schirm ueber allem
                        o.k.ende = Some(false);
                    }
                    let _ = ValidateRect(Some(h), None);
                    return Some(LRESULT(0));
                }
                WM_TIMER => {
                    if !k.lebt() {
                        return Some(LRESULT(0));
                    }
                }
                WM_MOUSEMOVE => {
                    k.maus = ort(lp);
                    k.bewegt(um());
                }
                WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                    k.maus = ort(lp);
                    if m == WM_LBUTTONDBLCLK && k.nimmt() {
                        k.ende = Some(true);
                    } else {
                        SetCapture(h);
                        k.runter();
                    }
                }
                WM_LBUTTONUP => {
                    k.maus = ort(lp);
                    k.bewegt(um());
                    k.hoch();
                    let _ = ReleaseCapture();
                }
                // Rechtsklick: einen Schritt zurueck
                WM_RBUTTONUP => {
                    if k.bearbeitet() {
                        (k.wahl, k.leiste_seit, k.zug) = (None, None, Zug::Nein);
                        k.formen.clear();
                    } else {
                        k.ende = Some(false);
                    }
                }
                WM_MOUSEWHEEL => k.dick = (k.dick * if (wp.0 >> 16) as i16 > 0 { 1.2 } else { 1.0 / 1.2 }).clamp(2.0, 20.0),
                WM_KEYDOWN => k.taste(VIRTUAL_KEY(wp.0 as u16), strg()),
                // Alt+Tab oder ein anderes Programm draengt sich vor
                WM_KILLFOCUS | WM_CLOSE => k.ende = Some(false),
                WM_SETCURSOR => {
                    SetCursor(LoadCursorW(None, k.zeiger()).ok());
                    return Some(LRESULT(1));
                }
                _ => return None,
            }
            SetCursor(LoadCursorW(None, k.zeiger()).ok());
            let _ = InvalidateRect(Some(h), None, false);
            Some(LRESULT(0))
        });
        r.unwrap_or_else(|| DefWindowProcW(h, m, wp, lp))
    }
}

// ---------- Datei und Zwischenablage ----------
fn png(b: &Bild) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let s = CreateStreamOnHGlobal(Default::default(), true)?;
        let e = w.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        e.Initialize(&s, WICBitmapEncoderNoCache)?;
        let (mut f, mut o) = (None, None);
        e.CreateNewFrame(&mut f, &mut o)?;
        let f = f.ok_or(windows::core::Error::empty())?;
        f.Initialize(o.as_ref())?;
        f.SetSize(b.b as u32, b.h as u32)?;
        // Ohne Durchsicht, ein Drittel kleiner
        let mut art = GUID_WICPixelFormat24bppBGR;
        f.SetPixelFormat(&mut art)?;
        let v: Vec<u8> = b.punkte.iter().flat_map(|p| [*p as u8, (p >> 8) as u8, (p >> 16) as u8]).collect();
        f.WritePixels(b.h as u32, b.b as u32 * 3, &v)?;
        f.Commit()?;
        e.Commit()?;
        let mut n = 0;
        s.Seek(0, windows::Win32::System::Com::STREAM_SEEK_CUR, Some(&mut n))?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        let mut aus = vec![0u8; n as usize];
        let mut da = 0;
        s.Read(aus.as_mut_ptr() as _, n as u32, Some(&mut da)).ok()?;
        aus.truncate(da as usize);
        Ok(aus)
    }
}
/// Als Bild fuer alle Programme und als PNG fuer die, die es verstehen
fn in_ablage(b: &Bild, png: &[u8]) -> bool {
    unsafe {
        // Ein anderes Programm kann sie gerade offen haben
        if !(0..10).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(20)); false }) {
            return false;
        }
        let _ = EmptyClipboard();
        let legen = |art: u32, d: &[u8]| {
            let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, d.len()) else { return false };
            let z = GlobalLock(g) as *mut u8;
            std::ptr::copy_nonoverlapping(d.as_ptr(), z, d.len());
            let _ = GlobalUnlock(g);
            // Klappt es, gehoert der Speicher Windows
            SetClipboardData(art, Some(HANDLE(g.0))).is_ok() || { let _ = GlobalFree(Some(g)); false }
        };
        let kopf = BITMAPINFOHEADER { biSize: 40, biWidth: b.b, biHeight: b.h, biPlanes: 1, biBitCount: 32, biSizeImage: b.punkte.len() as u32 * 4, ..Default::default() };
        let mut dib = std::slice::from_raw_parts(&kopf as *const _ as *const u8, 40).to_vec();
        for z in b.punkte.chunks(b.b as usize).rev() {
            dib.extend(z.iter().flat_map(|p| p.to_le_bytes()));
        }
        let gut = legen(CF_DIB, &dib);
        legen(RegisterClipboardFormatW(w!("PNG")), png);
        let _ = CloseClipboard();
        gut
    }
}
const CF_DIB: u32 = 8;

/// Zum Pruefen ohne Bildschirm: gemaltes Testbild, gespielte Eingaben, ein PNG von der Oberflaeche und eins vom Ergebnis
pub fn vorschau(ziel: &Path) -> Erg<()> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let (b, h) = (1600, 900);
    let punkte = (0..b * h).map(|i| { let (x, y) = (i % b, i / b); let s = if (x / 9 + y / 22) % 3 == 0 && y % 22 < 13 && x % 400 > 40 { 60 } else { 0 }; 0xff00_0000 | ((40 + x / 12 + s) << 16 | (50 + y / 9 + s) << 8 | (90 + s)) as u32 }).collect();
    let bild = Bild { x: 0, y: 0, b, h, punkte };
    let schirm = vec![(R { x0: 0.0, y0: 0.0, x1: b as f32, y1: h as f32 }, 1.0)];
    let mut k = Knips::neu(bild, vec![R { x0: 900.0, y0: 200.0, x1: 1400.0, y1: 700.0 }], schirm, false);
    let raus = |k: &Knips, n: &str| -> Erg<()> {
        let aus = (|| unsafe {
            let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let wb = w.CreateBitmap(b as u32, h as u32, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let s = Stift::auf_bild(&wb)?;
            let bmp = k.bild.auf(&s.ziel)?;
            s.rahmen(|s| {
                k.malen(s, &bmp, 1.0, 1.0);
                s.ziel.SetTransform(&Matrix3x2::translation(1240.0, 806.0));
                crate::hinweis::malen(s, "Clip gespeichert, 30 s", "Satisfactory 2026-12-24 15.01.37.mp4", true);
            })?;
            let mut aus = k.bild.clone();
            wb.CopyPixels(std::ptr::null(), b as u32 * 4, std::slice::from_raw_parts_mut(aus.punkte.as_mut_ptr() as *mut u8, aus.punkte.len() * 4))?;
            png(&aus)
        })()
        .map_err(text)?;
        std::fs::write(ziel.join(n), aus).map_err(|e| e.to_string())
    };
    let zug = |k: &mut Knips, w: &[(f32, f32)]| {
        k.maus = p(w[0].0, w[0].1);
        k.runter();
        for q in &w[1..] {
            k.maus = p(q.0, q.1);
            k.bewegt(false);
        }
        k.hoch();
    };
    k.maus = p(1000.0, 400.0);
    raus(&k, "knips1.png")?;
    zug(&mut k, &[(300.0, 180.0), (900.0, 400.0), (1180.0, 640.0)]);
    for (w, z) in [
        (Werkzeug::Verdecken, vec![(420.0, 250.0), (680.0, 300.0)]),
        (Werkzeug::Pfeil, vec![(620.0, 560.0), (840.0, 420.0)]),
        (Werkzeug::Rahmen, vec![(850.0, 300.0), (1120.0, 410.0)]),
        (Werkzeug::Marker, vec![(380.0, 380.0), (500.0, 382.0), (600.0, 380.0)]),
        (Werkzeug::Stift, vec![(400.0, 500.0), (430.0, 460.0), (460.0, 520.0), (500.0, 460.0), (540.0, 520.0)]),
    ] {
        k.werkzeug = w;
        zug(&mut k, &z);
    }
    k.farbe = 0;
    let l = k.leiste().ok_or("Leiste")?.1;
    let q = l.iter().find(|x| x.0 == Knopf::W(Werkzeug::Verdecken)).ok_or("Knopf")?.1;
    k.maus = p(q.x0 + 10.0, q.y0 + 10.0);
    raus(&k, "knips2.png")?;
    std::fs::write(ziel.join("knips3.png"), png(&k.fertig()?).map_err(text)?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn knips() -> Knips {
        let bild = Bild { x: -100, y: 0, b: 400, h: 200, punkte: (0..80000u32).map(|i| 0xff00_0000 | i).collect() };
        Knips::neu(bild, vec![R { x0: 50.0, y0: 20.0, x1: 500.0, y1: 90.0 }], vec![(R { x0: 0.0, y0: 0.0, x1: 400.0, y1: 200.0 }, 1.0)], false)
    }
    fn zug(k: &mut Knips, a: (f32, f32), b: (f32, f32)) {
        k.maus = p(a.0, a.1);
        k.runter();
        k.maus = p(b.0, b.1);
        k.bewegt(false);
        k.hoch();
    }
    #[test]
    fn ziehen_klicken_zuschneiden() {
        let mut k = knips();
        zug(&mut k, (300.0, 150.0), (100.0, 50.0));
        assert_eq!(k.wahl, Some(R { x0: 101.0, y0: 51.0, x1: 300.0, y1: 150.0 }));
        // Rechte untere Ecke nach innen
        zug(&mut k, (300.0, 150.0), (200.0, 100.0));
        assert_eq!(k.wahl, Some(R { x0: 101.0, y0: 51.0, x1: 200.0, y1: 100.0 }));
        let f = k.fertig().unwrap();
        assert_eq!((f.b, f.h, f.x, f.punkte[0]), (99, 49, 1, 0xff00_0000 | (51 * 400 + 101)));
        // Nur ein Klick: das Fenster darunter, ohne den Teil neben dem Schirm
        let mut k = knips();
        zug(&mut k, (60.0, 30.0), (61.0, 30.0));
        assert_eq!(k.wahl, Some(R { x0: 50.0, y0: 20.0, x1: 400.0, y1: 90.0 }));
    }
    #[test]
    fn doppelklick_nimmt_das_bild() {
        let mut k = knips();
        k.maus = p(200.0, 50.0);
        assert!(!k.nimmt());
        zug(&mut k, (200.0, 50.0), (200.0, 50.0));
        assert!(k.nimmt());
        let mut bei = |x: f32, y: f32, w: Werkzeug| {
            (k.maus, k.werkzeug) = (p(x, y), w);
            k.nimmt()
        };
        // Beim Malen, an der Kante und daneben nicht
        assert!(!bei(200.0, 50.0, Werkzeug::Pfeil) && !bei(51.0, 50.0, Werkzeug::Schnitt) && !bei(20.0, 180.0, Werkzeug::Schnitt));
        let (l, ..) = k.leiste().unwrap();
        (k.maus, k.werkzeug) = (p((l.x0 + l.x1) / 2.0, (l.y0 + l.y1) / 2.0), Werkzeug::Schnitt);
        assert!(!k.nimmt());
    }
    #[test]
    fn verdecktes_ist_wirklich_weg() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let ergebnis = |aendern: bool| {
            let mut k = knips();
            // Zwei Bilder, die sich nur im verdeckten Teil unterscheiden und dort im Mittel gleich sind
            for i in (0..80000).filter(|i| (i % 400) >= 160 && (i % 400) < 200 && (i / 400) >= 60 && (i / 400) < 90) {
                k.bild.punkte[i] = if (i / 400 / 2 + i % 400 / 2 + aendern as usize) % 2 == 0 { 0xff00_0000 } else { 0xffff_ffff };
            }
            zug(&mut k, (100.0, 40.0), (300.0, 150.0));
            k.werkzeug = Werkzeug::Verdecken;
            zug(&mut k, (160.0, 60.0), (200.0, 90.0));
            assert_eq!(k.formen.len(), 1);
            k.fertig().unwrap()
        };
        let (a, b) = (ergebnis(false), ergebnis(true));
        assert_eq!(a.punkte, b.punkte);
        // Daneben bleibt alles, wie es war
        assert_eq!(a.punkte[0] & 0xff_ffff, 40 * 400 + 100);
        assert!(png(&a).unwrap().starts_with(b"\x89PNG"));
    }
    #[test]
    fn klick_ohne_zug_malt_nichts() {
        let mut k = knips();
        zug(&mut k, (100.0, 40.0), (300.0, 150.0));
        for (w, _) in &WERKZEUGE[1..] {
            k.werkzeug = *w;
            k.maus = p(200.0, 90.0);
            k.runter();
            k.hoch();
            assert!(k.formen.is_empty(), "{w:?}");
        }
    }
}
