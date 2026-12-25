//! Symbole als Vektorpfade (24er-Raster), uebernommen aus der jetzigen App. Bei Bedarf in Pixel gerechnet.

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

#[rustfmt::skip]
const PFADE: &[(&str, &[&str])] = &[
    ("agents", &["M7 8h10a2.5 2.5 0 0 1 2.5 2.5v6A2.5 2.5 0 0 1 17 19H7a2.5 2.5 0 0 1-2.5-2.5v-6A2.5 2.5 0 0 1 7 8z", "M12 4v4", "M9 13h.01", "M15 13h.01", "M9.5 16h5"]),
    ("aufgaben", &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M12 7.5V12l3 2"]),
    ("auge", &["M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z", "M12 9.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6z"]),
    ("bild", &["M4 5h16v14H4z", "M4 16l5-5 4 4 3-3 4 4", "M15.5 9h.01"]),
    ("blitz", &["M13 3 5 13.5h6L10 21l8-10.5h-6z"]),
    ("chip", &["M7 7h10v10H7z", "M10 3.5V7", "M14 3.5V7", "M10 17v3.5", "M14 17v3.5", "M3.5 10H7", "M3.5 14H7", "M17 10h3.5", "M17 14h3.5"]),
    ("claude", &["M12 3.5v17", "M3.5 12h17", "M6 6l12 12", "M18 6 6 18"]),
    ("code", &["M8 7l-5 5 5 5", "M16 7l5 5-5 5", "M13.5 4.5l-3 15"]),
    ("credits", &["M3 12h4l3 8 4-16 3 8h4"]),
    ("datei", &["M6 3h9l4 4v14H6z", "M15 3v4h4"]),
    ("dokument", &["M6 3h9l4 4v14H6z", "M15 3v4h4", "M9 12h6", "M9 16h6"]),
    ("druck3d", &["M12 3l8 4.5v9L12 21l-8-4.5v-9z", "M12 12l8-4.5", "M12 12v9", "M12 12L4 7.5"]),
    ("einstellungen7", &["M3 6h4m4 0h10M3 18h10m4 0h4M7 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0M13 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0"]),
    ("anhang", &["M19 11.5l-7.6 7.6a4.6 4.6 0 0 1-6.5-6.5l8-8a3.1 3.1 0 0 1 4.4 4.4l-7.9 7.9a1.5 1.5 0 0 1-2.2-2.2l7.2-7.2"]),
    ("extern", &["M14 4h6v6", "M20 4l-9 9", "M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"]),
    ("fokus", &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M12 7v5l3.5 2"]),
    ("git", &["M6 3.5v12", "M18 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z", "M6 20.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z", "M18 9c0 5.5-12 2.5-12 6.5"]),
    ("glocke", &["M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z", "M10 20.5a2.2 2.2 0 0 0 4 0"]),
    ("haken", &["M5 12.5l4.5 4.5L19 7.5"]),
    ("handy7", &["M7 2h10a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V3a1 1 0 0 1 1-1M11 19h2"]),
    ("herz", &["M12 20s-7.5-4.6-7.5-10A4.3 4.3 0 0 1 12 7.2 4.3 4.3 0 0 1 19.5 10c0 5.4-7.5 10-7.5 10z"]),
    ("hochladen", &["M12 16V4.5", "M7 9.5l5-5 5 5", "M4.5 20h15"]),
    ("ideen", &["M9 18h6", "M10 21h4", "M12 3a6 6 0 0 0-3.6 10.8c.7.5 1.1 1.3 1.1 2.1v.1h5v-.1c0-.8.4-1.6 1.1-2.1A6 6 0 0 0 12 3z"]),
    ("info", &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M12 11v6", "M12 7.6v.4"]),
    ("kalender", &["M4 6h16v14H4z", "M4 10h16", "M8.5 3.5v4", "M15.5 3.5v4"]),
    ("kopieren", &["M9 9h11v11H9z", "M5 15H4V4h11v1"]),
    ("layout", &["M4 4h7v7H4z", "M13 4h7v4h-7z", "M13 10h7v10h-7z", "M4 13h7v7H4z"]),
    ("liste", &["M9 6h11", "M9 12h11", "M9 18h11", "M4.5 6h.01", "M4.5 12h.01", "M4.5 18h.01"]),
    ("medien", &["M8 5l11 7-11 7z"]),
    ("menue", &["M4 7h16", "M4 12h16", "M4 17h16"]),
    ("minifenster", &["M3.5 5h17v14h-17z", "M12.5 12.5h5v3.5h-5z"]),
    ("minus", &["M5 12h14"]),
    ("nachricht", &["M4 5h16v11H9.5L5 20v-4H4z"]),
    ("netz7", &["M8 6a3 3 0 1 1-6 0 3 3 0 1 1 6 0M22 9a3 3 0 1 1-6 0 3 3 0 1 1 6 0M13 19a3 3 0 1 1-6 0 3 3 0 1 1 6 0M8 6.5l8 2M6 9l3 7m3-1 5-4"]),
    ("neu", &["M20 11.5a8 8 0 1 0-2.4 5.8", "M20 5v6.5h-6.5"]),
    ("notizen", &["M6 3h9l4 4v14H6z", "M15 3v4h4", "M9 12h7", "M9 16h5"]),
    ("ordner", &["M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"]),
    ("paket", &["M4 7.5 12 3.5l8 4v9l-8 4-8-4z", "M4 7.5l8 4 8-4", "M12 11.5v9"]),
    ("papierkorb", &["M4 7h16", "M9.5 7V4.5h5V7", "M6.5 7l1 13.5h9l1-13.5", "M10 11v6", "M14 11v6"]),
    ("pause9", &["M9 6v12", "M15 6v12"]),
    ("pin", &["M9 4h6l-1 5 3 3v1.5H7V12l3-3z", "M12 13.5V20"]),
    ("plus", &["M12 5v14", "M5 12h14"]),
    ("praesentation", &["M3 4h18", "M5 4v11h14V4", "M12 15v4.5", "M8.5 20h7", "M8.5 11.5l2.5-2.5 2 2 3-3"]),
    ("probleme", &["M12 3.5 2.5 20h19z", "M12 10v4.5", "M12 17.2v.3"]),
    ("projekte", &["M3 7.5A2.5 2.5 0 0 1 5.5 5H9l2 2h7.5A2.5 2.5 0 0 1 21 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"]),
    ("raster", &["M4 4h7v7H4z", "M13 4h7v7h-7z", "M4 13h7v7H4z", "M13 13h7v7h-7z"]),
    ("schalter", &["M12 3.5v8", "M6.5 6.8a8 8 0 1 0 11 0"]),
    ("schloss", &["M6 11h12v9.5H6z", "M8.5 11V8a3.5 3.5 0 0 1 7 0v3"]),
    ("schlossoffen", &["M6 11h12v9.5H6z", "M8.5 11V7a3.5 3.5 0 0 1 6.8-1.2"]),
    ("senden", &["M21 3 3 10l7 4 4 7z", "m10 14 4.5-4.5"]),
    ("sichern", &["M12 4v11.5", "M7 10.5l5 5 5-5", "M4.5 20h15"]),
    ("skills", &["M12 3l1.9 4.9L19 10l-5.1 2.1L12 17l-1.9-4.9L5 10l5.1-2.1z", "M19 15.5l.8 1.9 1.9.8-1.9.8-.8 1.9-.8-1.9-1.9-.8 1.9-.8z"]),
    ("sonstiges", &["M6 3h9l4 4v14H6z", "M15 3v4h4"]),
    ("stern", &["M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.8z"]),
    ("stift", &["M4 20h4L19 9l-4-4L4 16z", "M13.5 6.5l4 4"]),
    ("suche", &["M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z", "M20.5 20.5 16 16"]),
    ("tabelle", &["M4 5h16v14H4z", "M4 10h16", "M4 15h16", "M10 5v14"]),
    ("terminal9", &["m5 7 5 5-5 5", "M12.5 17H19"]),
    ("titelvor", &["M17 6v12", "M6 6.5v11l8.5-5.5z"]),
    ("titelzurueck", &["M7 6v12", "M18 6.5v11L9.5 12z"]),
    ("uhr7", &["M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20M12 6v6l4 2"]),
    ("wGewitter", &["M7 15a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17 6.1a4.5 4.5 0 0 1 .3 8.9z", "M12.8 12l-2.6 4.2h3.4L11 20.8"]),
    ("wHeiter", &["M9.2 4.2V3M4.6 6.1l-.8-.8M3.9 10.6H2.8M13.8 6.1l.8-.8M6.2 9.5a3.2 3.2 0 0 1 5.6-1.9", "M9 19.5a3.4 3.4 0 0 1-.3-6.8 4.8 4.8 0 0 1 9-.8 3.9 3.9 0 0 1 .3 7.6z"]),
    ("wMond", &["M19.5 14.2A8 8 0 0 1 9.8 4.5a8 8 0 1 0 9.7 9.7z"]),
    ("wNebel", &["M7 13.5a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17 4.6a4.5 4.5 0 0 1 .3 8.9z", "M5 17h14M7.5 20.5h9"]),
    ("wRegen", &["M7 15a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17 6.1a4.5 4.5 0 0 1 .3 8.9z", "M8.5 18l-1 2.5M12.5 18l-1 2.5M16.5 18l-1 2.5"]),
    ("wSchnee", &["M7 15a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17 6.1a4.5 4.5 0 0 1 .3 8.9z", "M8 18.5v.01M12 18.5v.01M16 18.5v.01M10 21v.01M14 21v.01"]),
    ("wSonne", &["M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0", "M12 3v1.5M12 19.5V21M3 12h1.5M19.5 12H21M5.6 5.6l1.1 1.1M17.3 17.3l1.1 1.1M18.4 5.6l-1.1 1.1M6.7 17.3l-1.1 1.1"]),
    ("wWolke", &["M7 18.5a4 4 0 0 1-.4-8A5.5 5.5 0 0 1 17 9.6a4.5 4.5 0 0 1 .3 8.9z"]),
    ("webseite", &["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z", "M3.5 12h17", "M12 3c3 3.4 3 14.6 0 18", "M12 3c-3 3.4-3 14.6 0 18"]),
    ("weiter", &["M9 5l7 7-7 7"]),
    ("werkzeuge", &["M9 2.5v5", "M15 2.5v5", "M6 7.5h12v3.5a6 6 0 0 1-12 0z", "M12 17v4.5"]),
    ("wifi7", &["M2 8a16 16 0 0 1 20 0M5 12a11 11 0 0 1 14 0M8 16a7 7 0 0 1 8 0M12 20h.01"]),
    ("x", &["M6 6l12 12", "M18 6 6 18"]),
    ("zauber", &["M4 20 15 9", "M14.5 4v2.5", "M20 9.5h-2.5", "M18.5 5.5 17 7", "M13 3.5l-.1.1"]),
    ("ziel", &["M4 17l6-6 4 4 6-8", "M14.5 7H20v5.5"]),
    ("zurueck", &["M15 5l-7 7 7 7"]),
    ("rueck", &["M8.5 8H15a4.5 4.5 0 0 1 0 9H8", "M12 4.5 8.5 8l3.5 3.5"]),
    ("film", &["M4 5h16v14H4z", "M8 5v14", "M16 5v14", "M4 9.7h4", "M4 14.3h4", "M16 9.7h4", "M16 14.3h4"]),
    ("schere", &["M6 9a2.8 2.8 0 1 0 0-5.6A2.8 2.8 0 0 0 6 9z", "M6 20.6A2.8 2.8 0 1 0 6 15a2.8 2.8 0 0 0 0 5.6z", "M8.3 7.8 20 18", "M8.3 16.2 20 6"]),
    ("augeaus", &["M4 4l16 16", "M9.5 5.9A9 9 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a17 17 0 0 1-2.8 3.5", "M6.2 7.6A16 16 0 0 0 2.5 12S6 18.5 12 18.5c1.6 0 3-.5 4.3-1.1", "M10 10.1a2.8 2.8 0 0 0 3.9 3.9"]),
    ("kamera", &["M4 7.5h3.5L9.3 5h5.4l1.8 2.5H20V19H4z", "M12 9.8a3.2 3.2 0 1 0 0 6.4 3.2 3.2 0 0 0 0-6.4z"]),
    ("tasten", &["M3 6.5h18v11H3z", "M6.5 10h.01", "M10 10h.01", "M13.5 10h.01", "M17 10h.01", "M8 14h8"]),
    ("ton", &["M4 9.5h3.5L12 5.5v13l-4.5-4H4z", "M15.5 9a4.2 4.2 0 0 1 0 6", "M18 6.5a7.8 7.8 0 0 1 0 11"]),
    ("stumm", &["M4 9.5h3.5L12 5.5v13l-4.5-4H4z", "M16 9.5l5 5", "M21 9.5l-5 5"]),
    ("punkt", &["M12 6.5a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11z"]),
    ("halt", &["M7.5 7.5h9v9h-9z"]),
    ("hochkant", &["M8 3.5h8v17H8z"]),
    ("quer", &["M3 7h18v10H3z"]),
    ("spiel", &["M7.5 7.5h9a5 5 0 0 1 4.9 5.8l-.5 2.9a2.2 2.2 0 0 1-3.9 1L15 15H9l-2 2.2a2.2 2.2 0 0 1-3.9-1l-.5-2.9A5 5 0 0 1 7.5 7.5z", "M8 10v3", "M6.5 11.5h3", "M15.5 11h.01", "M17.5 12.5h.01"]),
];
/// Diese werden gefuellt statt gezeichnet
const GEFUELLT: &[&str] = &["medien", "titelvor", "titelzurueck", "punkt", "halt"];

#[derive(Default)]
pub struct Symbole {
    fertig: HashMap<(String, u32), Option<TextureHandle>>,
}

impl Symbole {
    pub fn hole(&mut self, ctx: &egui::Context, name: &str, px: u32) -> Option<TextureId> {
        self.fertig
            .entry((name.to_string(), px))
            .or_insert_with(|| rechne(name, px).map(|b| ctx.load_texture(format!("symbol-{name}-{px}"), b, TextureOptions::LINEAR)))
            .as_ref()
            .map(|t| t.id())
    }
}

fn rechne(name: &str, px: u32) -> Option<ColorImage> {
    let pfade = PFADE.iter().find(|(n, _)| *n == name)?.1;
    let fuell = if GEFUELLT.contains(&name) { "#fff" } else { "none" };
    // Kleine Symbole brauchen etwas mehr Strich, sonst verlieren sie sich auf dem Glas
    let strich = if px <= 20 { 1.9 } else if px <= 28 { 1.75 } else { 1.5 };
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" width=\"24\" height=\"24\"><g fill=\"{fuell}\" stroke=\"#fff\" stroke-width=\"{strich}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">");
    for p in pfade {
        svg.push_str(&format!("<path d=\"{p}\"/>"));
    }
    svg.push_str("</g></svg>");
    let baum = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut bild = tiny_skia::Pixmap::new(px, px)?;
    let k = px as f32 / 24.0;
    resvg::render(&baum, tiny_skia::Transform::from_scale(k, k), &mut bild.as_mut());
    Some(ColorImage::from_rgba_premultiplied([px as usize, px as usize], bild.data()))
}

#[cfg(test)]
mod test {
    #[test]
    fn alle_symbole_lassen_sich_zeichnen() {
        for (n, _) in super::PFADE {
            let b = super::rechne(n, 24).unwrap_or_else(|| panic!("{n}"));
            assert!(b.pixels.iter().any(|p| p.a() > 100), "{n} ist leer");
        }
    }
}
