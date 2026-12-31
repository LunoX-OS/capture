//! Bilder ohne Fenster: zum Pruefen beim Entwickeln und fuer die Vorschau.
//! Die Zeit wird vorgegeben, dieselbe Oberflaeche und dieselben Shader wie im Fenster.

use crate::daten::Orte;
use crate::gpu::{Auftrag, Grafik};
use crate::ui::App;
use egui::{pos2, vec2, Event, Modifiers, PointerButton, RawInput, Rect};

pub struct Vorgabe {
    /// Mehrere Zeitpunkte: % im Namen wird zur Nummer
    pub ziel: String,
    pub w: u32,
    pub h: u32,
    pub ppp: f32,
    /// Zeitpunkte (Sekunden nach dem Start), je einer gibt ein Bild
    pub zeiten: Vec<f64>,
    /// (Zeit, x, y) in Punkten der Oberflaeche: dorthin zeigen, dort klicken
    pub zeiger: Vec<(f64, f32, f32)>,
    pub klicks: Vec<(f64, f32, f32)>,
    /// (Beginn, Ende, x, y, x, y): druecken, ziehen, loslassen
    pub zuege: Vec<[f64; 6]>,
    /// Nummer der Seite in der Leiste
    pub blatt: usize,
    pub reiter: usize,
    /// Den ersten Clip gleich zum Bearbeiten oeffnen
    pub schnitt: bool,
    /// Blatt der Einfuehrung
    pub einfuehrung: Option<usize>,
    pub orte: Orte,
}

pub fn erzeugen(v: Vorgabe) -> Result<(), String> {
    let (mut g, _) = Grafik::neu(None)?;
    let ctx = egui::Context::default();
    let mut app = App::neu(ctx.clone(), v.orte.clone(), Vec::new(), std::sync::Arc::new(|| {}), true);
    app.blatt = crate::ui::BLAETTER[v.blatt.min(crate::ui::BLAETTER.len() - 1)].0;
    app.reiter_setzen(v.reiter);
    if let Some(n) = v.einfuehrung {
        app.einfuehrung_auf(n);
    }
    if v.schnitt {
        app.ersten_bearbeiten();
    }
    let k = app.massstab(v.w as f32 / v.ppp, v.h as f32 / v.ppp);
    ctx.set_zoom_factor(k);
    let ppp = v.ppp * k;
    let mut zeiten = v.zeiten;
    zeiten.sort_by(f64::total_cmp);
    let ende = zeiten.last().copied().unwrap_or(0.0);
    let mut ereignisse: Vec<(f64, Event)> = v.zeiger.iter().map(|(t, x, y)| (*t, Event::PointerMoved(pos2(*x, *y)))).collect();
    for (t, x, y) in &v.klicks {
        let k = |p| Event::PointerButton { pos: pos2(*x, *y), button: PointerButton::Primary, pressed: p, modifiers: Modifiers::NONE };
        ereignisse.extend([(*t - 0.10, Event::PointerMoved(pos2(*x, *y))), (*t - 0.03, k(true)), (*t, k(false))]);
    }
    for [ab, bis, x0, y0, x1, y1] in v.zuege {
        let k = |x, y, p| Event::PointerButton { pos: pos2(x as f32, y as f32), button: PointerButton::Primary, pressed: p, modifiers: Modifiers::NONE };
        ereignisse.extend([(ab - 0.05, Event::PointerMoved(pos2(x0 as f32, y0 as f32))), (ab, k(x0, y0, true)), (bis, k(x1, y1, false))]);
        for i in 1..=20 {
            let t = i as f64 / 20.0;
            ereignisse.push((ab + (bis - ab) * (t - 0.02), Event::PointerMoved(pos2((x0 + (x1 - x0) * t) as f32, (y0 + (y1 - y0) * t) as f32))));
        }
    }
    ereignisse.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut delta = egui::TexturesDelta::default();
    let (mut t, mut naechste) = (0.0, 0);
    while t <= ende + 0.5 / 60.0 {
        let mut roh = RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(v.w as f32, v.h as f32) / ppp)), time: Some(t), focused: true, max_texture_side: Some(8192), ..Default::default() };
        roh.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(v.ppp);
        while ereignisse.last().is_some_and(|e| e.0 <= t) {
            roh.events.extend(ereignisse.pop().map(|e| e.1));
        }
        let aus = ctx.run_ui(roh, |ui| app.rahmen(ui, t));
        delta.append(aus.textures_delta);
        while naechste < zeiten.len() && zeiten[naechste] <= t + 0.5 / 60.0 {
            let px = malen(&mut g, &ctx, &mut app, aus.shapes.clone(), &delta, v.w, v.h, ppp, t);
            delta = Default::default();
            let ziel = if zeiten.len() == 1 { v.ziel.clone() } else { v.ziel.replace('%', &format!("{naechste:04}")) };
            image::save_buffer(&ziel, &px, v.w, v.h, image::ColorType::Rgba8).map_err(|e| format!("{ziel}: {e}"))?;
            naechste += 1;
        }
        t += 1.0 / 60.0;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn malen(g: &mut Grafik, ctx: &egui::Context, app: &mut App, oben: Vec<egui::epaint::ClippedShape>, delta: &egui::TexturesDelta, w: u32, h: u32, ppp: f32, t: f64) -> Vec<u8> {
    let (lagen, formen, werte) = lagen(ctx, app, oben, ppp);
    let (zeiger, zeiger_an) = app.licht();
    let w_ = app.wirkung();
    let a = Auftrag {
        ppp,
        zeit: t,
        zeiger,
        zeiger_an,
        roehre: app.roehre(),
        relief: app.relief(),
        schirm: [8.0, 8.0],
        formen: [&formen[0], &formen[1], &formen[2]],
        lagen: [&lagen[0], &lagen[1], &lagen[2], &lagen[3]],
        delta,
        hg_zeit: 40.0 + t as f32 * if app.polar() { app.fall_tempo() } else { werte.1 },
        hg_staerke: werte.0,
        hg_deckel: app.deckel,
        plasma: w_.plasma,
        deckkraft: 1.0,
        hintergrund: app.hintergrund(),
        hell: w_.hell,
        farbton: w_.farbton,
        schein: w_.schein,
        roehre_kraft: w_.roehre,
        polar: app.polar_werte(40.0 + t as f32 * app.fall_tempo()),
        still: app.ruht(),
        still_ganz: app.still(),
    };
    g.als_bild(w, h, &a)
}

pub type Lagen = [Vec<egui::epaint::ClippedPrimitive>; 4];
/// Schrift und Linien in Dreiecke zerlegen; dazu Staerke und Tempo des Hintergrunds aus dem Look.
pub fn lagen(ctx: &egui::Context, app: &mut App, oben: Vec<egui::epaint::ClippedShape>, ppp: f32) -> (Lagen, [Vec<crate::gpu::Form>; 3], (f32, f32)) {
    let [a, mut b, c, d] = std::mem::take(&mut app.z.striche);
    b.extend(oben);
    let l = [ctx.tessellate(a, ppp), ctx.tessellate(b, ppp), ctx.tessellate(c, ppp), ctx.tessellate(d, ppp)];
    (l, std::mem::take(&mut app.z.formen), app.hg_werte())
}
