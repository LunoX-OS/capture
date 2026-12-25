//! Kleine Bilder fuer die Sammlung. Nur im Arbeitsspeicher: Von einem geloeschten Clip bleibt nirgends eins liegen.

use super::bauer::Bauer;
use super::lesen::Leser;
use super::spieler::passend;
use super::Plan;
use crate::aufnahme::bild::{karte, Karte};
use crate::aufnahme::{windows_bereit, Erg};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Klein {
    pub pfad: PathBuf,
    pub groesse: (u32, u32),
    /// 0 bei Screenshots
    pub dauer: f64,
    pub bild: Option<Px>,
}
type Px = ((u32, u32), Vec<u8>);
pub enum Fund {
    Klein(Klein),
    /// Viele kleine Bilder nebeneinander fuer die Zeitleiste
    Streifen(PathBuf, Option<Px>),
}
#[derive(PartialEq)]
enum Wunsch {
    Klein(PathBuf),
    /// Breite durch Hoehe der Zeitleiste
    Streifen(PathBuf, f32),
}
/// Rechnet in einem eigenen Faden, zuletzt Gewuenschtes zuerst: Das sieht man gerade
pub struct Vorschauen {
    hin: Sender<Wunsch>,
    pub her: Receiver<Fund>,
}
const PLATZ: (u32, u32) = (480, 480);

impl Vorschauen {
    pub fn neu(wecken: impl Fn() + Send + 'static) -> Self {
        let (hin, auf) = channel::<Wunsch>();
        let (fertig, her) = channel();
        std::thread::spawn(move || {
            let mut werk: Option<(Karte, Bauer)> = None;
            let mut offen: Vec<Wunsch> = Vec::new();
            loop {
                if offen.is_empty() {
                    match auf.recv() {
                        Ok(p) => offen.push(p),
                        Err(_) => return,
                    }
                }
                offen.extend(auf.try_iter());
                let Some(p) = offen.pop() else { continue };
                let f = match p {
                    Wunsch::Klein(p) => Fund::Klein(machen(&p, &mut werk).unwrap_or(Klein { pfad: p, groesse: (0, 0), dauer: 0.0, bild: None })),
                    Wunsch::Streifen(p, form) => {
                        let b = reihe(&p, form, &mut werk).ok();
                        Fund::Streifen(p, b)
                    }
                };
                if fertig.send(f).is_err() {
                    return;
                }
                wecken();
            }
        });
        Self { hin, her }
    }
    pub fn holen(&self, p: &Path) {
        let _ = self.hin.send(Wunsch::Klein(p.into()));
    }
    pub fn streifen(&self, p: &Path, form: f32) {
        let _ = self.hin.send(Wunsch::Streifen(p.into(), form));
    }
}
pub fn ist_video(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}
fn machen(p: &Path, werk: &mut Option<(Karte, Bauer)>) -> Erg<Klein> {
    if !ist_video(p) {
        let i = image::open(p).map_err(|e| e.to_string())?;
        let k = i.thumbnail(PLATZ.0, PLATZ.1).into_rgba8();
        return Ok(Klein { pfad: p.into(), groesse: (i.width(), i.height()), dauer: 0.0, bild: Some((k.dimensions(), k.into_raw())) });
    }
    let (k, b) = werkzeug(werk)?;
    let mut l = Leser::neu(k, p)?;
    let (groesse, dauer) = (l.groesse, l.dauer);
    // Am Anfang ist oft noch nichts los. Danach kommt das volle Bild davor, das geht sofort
    l.zu(dauer * 0.4)?;
    let klein = passend(groesse, PLATZ);
    let bild = match l.naechstes()? {
        Some((z, f)) => {
            b.bauen(f, &Plan::neu(dauer), z, klein)?;
            Some((klein, b.holen()?))
        }
        None => None,
    };
    Ok(Klein { pfad: p.into(), groesse, dauer, bild })
}
fn werkzeug(werk: &mut Option<(Karte, Bauer)>) -> Erg<&mut (Karte, Bauer)> {
    windows_bereit();
    if werk.is_none() {
        let k = karte(false)?;
        let b = Bauer::neu(&k)?;
        *werk = Some((k, b));
    }
    werk.as_mut().ok_or("Grafikkarte".into())
}
fn reihe(p: &Path, form: f32, werk: &mut Option<(Karte, Bauer)>) -> Erg<Px> {
    const HOCH: u32 = 72;
    let (k, b) = werkzeug(werk)?;
    let mut l = Leser::neu(k, p)?;
    let breit = (HOCH as f32 * l.groesse.0 as f32 / l.groesse.1.max(1) as f32).round().max(24.0) as u32;
    let n = ((HOCH as f32 * form / breit as f32).ceil() as u32).clamp(1, 40);
    let g = (n * breit, HOCH);
    let mut v = vec![0u8; (g.0 * g.1 * 4) as usize];
    let dauer = l.dauer;
    for i in 0..n {
        l.zu(dauer * (i as f64 + 0.5) / n as f64)?;
        // Vom vollen Bild davor bis zur Stelle, hoechstens aber zwei Sekunden weit
        let ziel = dauer * (i as f64 + 0.5) / n as f64 - 0.02;
        let mut da = false;
        for _ in 0..120 {
            let Some((z, _)) = l.naechstes()? else { break };
            da = true;
            if z >= ziel {
                break;
            }
        }
        let Some(f) = l.zuletzt().filter(|_| da) else { continue };
        b.bauen(f, &Plan::neu(dauer), ziel, (breit, HOCH))?;
        let (px, zeile) = (b.holen()?, breit as usize * 4);
        for (y, q) in px.chunks_exact(zeile).enumerate() {
            let ab = y * g.0 as usize * 4 + i as usize * zeile;
            v[ab..ab + zeile].copy_from_slice(q);
        }
    }
    Ok((g, v))
}
