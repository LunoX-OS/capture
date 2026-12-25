//! Direct2D fuer alles, was ohne das grosse Fenster auskommt: Meldung und Screenshot. In einem Augenblick da, danach wieder weg.

use windows::core::{w, Interface, Result, HSTRING};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::Imaging::IWICBitmap;
use windows_numerics::Vector2;

pub type Farbe = D2D1_COLOR_F;
pub const fn farbe(r: u8, g: u8, b: u8, a: f32) -> Farbe {
    Farbe { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a }
}
/// Signalrot wie im Logo
pub const ROT: Farbe = farbe(0xf0, 0x2d, 0x3a, 1.0);
pub const HELL: Farbe = farbe(0xf6, 0xf0, 0xf1, 1.0);
pub const LEISE: Farbe = farbe(0xb4, 0xa8, 0xab, 1.0);

pub fn rund(r: D2D_RECT_F, ecke: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT { rect: r, radiusX: ecke, radiusY: ecke }
}
pub fn kreis(x: f32, y: f32, r: f32) -> D2D1_ELLIPSE {
    D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: r, radiusY: r }
}
pub fn p(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

pub struct Stift {
    pub fabrik: ID2D1Factory,
    schrift: IDWriteFactory,
    pub ziel: ID2D1RenderTarget,
    pinsel: ID2D1SolidColorBrush,
    rund_enden: ID2D1StrokeStyle,
    /// Bildpunkte je Einheit
    pub mass: f32,
}
fn eigenschaften(alpha: D2D1_ALPHA_MODE) -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: alpha }, dpiX: 96.0, dpiY: 96.0, ..Default::default() }
}
impl Stift {
    fn neu(fabrik: ID2D1Factory, ziel: ID2D1RenderTarget, mass: f32) -> Result<Self> {
        unsafe {
            ziel.SetDpi(96.0 * mass, 96.0 * mass);
            ziel.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let enden = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, dashCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10.0, ..Default::default() };
            Ok(Self {
                schrift: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                pinsel: ziel.CreateSolidColorBrush(&HELL, None)?,
                rund_enden: fabrik.CreateStrokeStyle(&enden, None)?,
                fabrik,
                ziel,
                mass,
            })
        }
    }
    fn fabrik() -> Result<ID2D1Factory> {
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
    }
    pub fn auf_dc(dc: HDC, r: RECT, mass: f32) -> Result<Self> {
        unsafe {
            let f = Self::fabrik()?;
            let z = f.CreateDCRenderTarget(&eigenschaften(D2D1_ALPHA_MODE_PREMULTIPLIED))?;
            z.BindDC(dc, &r)?;
            Self::neu(f, z.cast()?, mass)
        }
    }
    pub fn auf_fenster(h: HWND, b: u32, hoch: u32) -> Result<Self> {
        unsafe {
            let f = Self::fabrik()?;
            let z = f.CreateHwndRenderTarget(&eigenschaften(D2D1_ALPHA_MODE_IGNORE), &D2D1_HWND_RENDER_TARGET_PROPERTIES { hwnd: h, pixelSize: D2D_SIZE_U { width: b, height: hoch }, presentOptions: D2D1_PRESENT_OPTIONS_NONE })?;
            Self::neu(f, z.cast()?, 1.0)
        }
    }
    /// In den Arbeitsspeicher, fuer das fertige Bild
    pub fn auf_bild(b: &IWICBitmap) -> Result<Self> {
        unsafe {
            let f = Self::fabrik()?;
            let z = f.CreateWicBitmapRenderTarget(b, &eigenschaften(D2D1_ALPHA_MODE_PREMULTIPLIED))?;
            Self::neu(f, z, 1.0)
        }
    }
    pub fn rahmen(&self, f: impl FnOnce(&Self)) -> Result<()> {
        unsafe {
            self.ziel.BeginDraw();
            f(self);
            self.ziel.EndDraw(None, None)
        }
    }
    fn in_farbe(&self, f: Farbe) -> &ID2D1SolidColorBrush {
        unsafe { self.pinsel.SetColor(&f) };
        &self.pinsel
    }
    pub fn flaeche(&self, r: &D2D1_ROUNDED_RECT, f: Farbe) {
        unsafe { self.ziel.FillRoundedRectangle(r, self.in_farbe(f)) }
    }
    pub fn kasten(&self, r: &D2D_RECT_F, f: Farbe) {
        unsafe { self.ziel.FillRectangle(r, self.in_farbe(f)) }
    }
    pub fn linie(&self, r: &D2D1_ROUNDED_RECT, f: Farbe, d: f32) {
        unsafe { self.ziel.DrawRoundedRectangle(r, self.in_farbe(f), d, None) }
    }
    pub fn scheibe(&self, k: &D2D1_ELLIPSE, f: Farbe) {
        unsafe { self.ziel.FillEllipse(k, self.in_farbe(f)) }
    }
    pub fn ring(&self, k: &D2D1_ELLIPSE, f: Farbe, d: f32) {
        unsafe { self.ziel.DrawEllipse(k, self.in_farbe(f), d, None) }
    }
    pub fn strecke(&self, a: Vector2, b: Vector2, f: Farbe, d: f32) {
        unsafe { self.ziel.DrawLine(a, b, self.in_farbe(f), d, &self.rund_enden) }
    }
    /// Verlauf von oben nach unten
    pub fn verlauf(&self, r: &D2D1_ROUNDED_RECT, oben: Farbe, unten: Farbe) {
        unsafe {
            let s = [D2D1_GRADIENT_STOP { position: 0.0, color: oben }, D2D1_GRADIENT_STOP { position: 1.0, color: unten }];
            let Ok(s) = self.ziel.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let v = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: p(0.0, r.rect.top), endPoint: p(0.0, r.rect.bottom) };
            if let Ok(b) = self.ziel.CreateLinearGradientBrush(&v, None, &s) {
                self.ziel.FillRoundedRectangle(r, &b);
            }
        }
    }
    /// Zug durch viele Punkte, geglaettet. `zu`: gefuellte Flaeche
    pub fn zug(&self, punkte: &[Vector2], zu: bool, f: Farbe, d: f32) {
        let [erster, rest @ ..] = punkte else { return };
        unsafe {
            let Ok(g) = self.fabrik.CreatePathGeometry() else { return };
            let Ok(s) = g.Open() else { return };
            s.BeginFigure(*erster, if zu { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            if zu || rest.len() < 2 {
                s.AddLines(rest);
            } else {
                // Durch die Mitten, mit den Punkten als Griffen: rund ohne Rechnerei
                for w in rest.windows(2) {
                    s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: w[0], point2: p((w[0].X + w[1].X) / 2.0, (w[0].Y + w[1].Y) / 2.0) });
                }
                s.AddLine(rest[rest.len() - 1]);
            }
            s.EndFigure(if zu { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            if s.Close().is_err() {
                return;
            }
            if zu {
                self.ziel.FillGeometry(&g, self.in_farbe(f), None);
            } else {
                self.ziel.DrawGeometry(&g, self.in_farbe(f), d, &self.rund_enden);
            }
        }
    }
    fn satz(&self, groesse: f32, fett: bool, mittig: bool) -> Result<IDWriteTextFormat> {
        unsafe {
            let t = self.schrift.CreateTextFormat(w!("Segoe UI Variable Text"), None, if fett { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL }, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, groesse, w!("de"))?;
            t.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            t.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if mittig {
                t.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            }
            // Zu lang: … statt abgeschnitten
            if let Ok(e) = self.schrift.CreateEllipsisTrimmingSign(&t) {
                t.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &e)?;
            }
            Ok(t)
        }
    }
    pub fn text(&self, t: &str, r: D2D_RECT_F, groesse: f32, fett: bool, f: Farbe) {
        self.schreiben(t, r, groesse, fett, false, f);
    }
    pub fn text_mittig(&self, t: &str, r: D2D_RECT_F, groesse: f32, fett: bool, f: Farbe) {
        self.schreiben(t, r, groesse, fett, true, f);
    }
    fn schreiben(&self, t: &str, r: D2D_RECT_F, groesse: f32, fett: bool, mittig: bool, f: Farbe) {
        if let Ok(s) = self.satz(groesse, fett, mittig) {
            unsafe { self.ziel.DrawText(&HSTRING::from(t), &s, &r, self.in_farbe(f), D2D1_DRAW_TEXT_OPTIONS_CLIP, DWRITE_MEASURING_MODE_NATURAL) }
        }
    }
    pub fn breite(&self, t: &str, groesse: f32, fett: bool) -> f32 {
        let r: Result<f32> = (|| unsafe {
            let l = self.schrift.CreateTextLayout(&HSTRING::from(t), &self.satz(groesse, fett, false)?, 4000.0, 100.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.width)
        })();
        r.unwrap_or(0.0)
    }
}
