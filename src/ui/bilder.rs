//! Die Vorschaubilder der Hintergruende.

use super::*;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};

macro_rules! vorschaubilder {
    ($($n:literal)*) => { &[$(($n, include_bytes!(concat!("../../res/hg/", $n, ".jpg")))),*] };
}
/// Gleiche Kennungen wie `HINTERGRUENDE`
const VORSCHAU: &[(&str, &[u8])] = vorschaubilder!["anthrazit" "verlauf" "seide" "schichten" "horizont" "sterne" "mond" "berge" "duenen" "stadt" "regen" "quallen" "galaxie" "wellen" "linien" "rauchrot" "rauch" "rot" "glut" "metall" "loch" "schuppen" "nordlicht" "bisher"];

type Marke = (String, i32, bool);
#[derive(Default)]
pub(super) struct Bilder {
    /// Hintergruende klein, je Farbe in Stufen von 3 Grad
    grund: HashMap<Marke, (egui::TextureHandle, f64)>,
    fehlt: Vec<Marke>,
    kommt: Option<Receiver<(Marke, Option<egui::ColorImage>)>>,
}

impl App {
    /// Ein Hintergrund als kleines Bild. Gerechnet wird nebenher; bis dahin steht er in der vorigen Farbe da
    pub(super) fn grundbild(&mut self, id: &str, grad: f32, hell: bool, r: Rect, ecke: f32, naeher: f32) {
        let marke: Marke = (id.into(), (grad / 3.0).round() as i32, hell);
        let b = &mut self.bilder;
        let jetzt = self.zeit;
        let da = if b.grund.contains_key(&marke) { Some(marke.clone()) } else { b.grund.iter().filter(|(k, _)| k.0 == id && k.2 == hell).max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|x| x.0.clone()) };
        let t = da.and_then(|k| b.grund.get_mut(&k)).map(|(t, gesehen)| {
            *gesehen = jetzt;
            t.id()
        });
        if !b.grund.contains_key(&marke) && !b.fehlt.contains(&marke) {
            b.fehlt.push(marke);
        }
        if let Some(t) = t {
            self.z.bild_fuellend(t, 16.0 / 9.0, r, ecke, naeher, 1.0);
        }
    }
    /// Fertiges uebernehmen, Fehlendes rechnen lassen
    pub(super) fn bilder_pflegen(&mut self) {
        let b = &mut self.bilder;
        // Was niemand mehr sieht, gibt seinen Platz auf der Grafikkarte frei
        b.grund.retain(|_, g| self.zeit - g.1 < 4.0);
        if let Some(k) = &b.kommt {
            loop {
                match k.try_recv() {
                    Ok((m, i)) => {
                        if let Some(i) = i {
                            b.grund.insert(m, (self.z.ctx.load_texture("grund", i, egui::TextureOptions::LINEAR), self.zeit));
                            self.bew.unruhig = true;
                        }
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => {
                        b.kommt = None;
                        break;
                    }
                }
            }
        }
        if b.kommt.is_none() && !b.fehlt.is_empty() {
            let v = std::mem::take(&mut b.fehlt);
            let (tx, rx) = channel();
            b.kommt = Some(rx);
            let rechne = move || {
                for m in v {
                    let i = rechnen(&m.0, m.1 as f32 * 3.0, m.2);
                    if tx.send((m, i)).is_err() {
                        return;
                    }
                }
            };
            if self.stumm { rechne() } else { _ = std::thread::spawn(rechne) }
        } else {
            b.fehlt.clear();
        }
    }
}
fn rechnen(id: &str, grad: f32, hell: bool) -> Option<egui::ColorImage> {
    let roh = image::load_from_memory(VORSCHAU.iter().find(|v| v.0 == id)?.1).ok()?.into_rgb8();
    let hoch = roh.height() as f32;
    let px = roh
        .enumerate_pixels()
        .map(|(_, y, p)| {
            let c = crate::palette::farbkreis([p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0, 1.0], grad - crate::aussehen::FARBTON);
            c32(if hell { blatt(c, y as f32 / hoch) } else { c })
        })
        .collect();
    Some(egui::ColorImage::new([roh.width() as usize, roh.height() as usize], px))
}
/// Im Hellen faerbt der Hintergrund ein helles Blatt (wie am Ende von `fs_grund`), hier kraeftiger, damit man das Motiv erkennt
fn blatt(c: Farbe, y: f32) -> Farbe {
    let l = c[0].max(c[1]).max(c[2]);
    let k = sanft(l * 1.25) * 0.92;
    let (oben, unten) = ([0.965, 0.955, 0.948], [0.905, 0.890, 0.882]);
    let f = |i: usize| {
        let ton = 1.0 + (c[i] / l.max(1e-4) - 1.0) * 0.88;
        let b: f32 = oben[i] + (unten[i] - oben[i]) * y;
        b + (ton * 0.86 - b) * k
    };
    [f(0), f(1), f(2), 1.0]
}

#[cfg(test)]
mod tests {
    #[test]
    fn jeder_hintergrund_hat_sein_vorschaubild() {
        assert!(super::VORSCHAU.iter().map(|v| v.0).eq(crate::aussehen::HINTERGRUENDE.iter().map(|h| h.0)));
        assert!(super::VORSCHAU.iter().all(|v| super::rechnen(v.0, 218.0, true).is_some()));
    }
}
