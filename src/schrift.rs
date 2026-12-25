//! Schriften: Geist fuer die Oberflaeche, DotGothic16 fuer das Schirmbild. Beide liegen in der exe.

use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

pub fn schriften() -> FontDefinitions {
    let mut d = FontDefinitions::empty();
    d.font_data.insert("geist".into(), Arc::new(FontData::from_static(include_bytes!("../res/schrift/Geist-Latin.ttf"))));
    d.font_data.insert("punkt".into(), Arc::new(FontData::from_static(include_bytes!("../res/schrift/DotGothic16-Latin.ttf"))));
    let mut ersatz = Vec::new();
    // Was Geist nicht kennt (Pfeile, fremde Schriftzeichen in Liedtiteln), kommt von Windows
    for (name, datei) in [("segoe", "segoeui.ttf"), ("zeichen", "seguisym.ttf")] {
        if let Ok(b) = std::fs::read(std::path::Path::new("C:\\Windows\\Fonts").join(datei)) {
            d.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
            ersatz.push(name.to_string());
        }
    }
    let liste = |erst: &str| std::iter::once(erst.to_string()).chain(ersatz.iter().cloned()).collect::<Vec<_>>();
    d.families.insert(FontFamily::Proportional, liste("geist"));
    d.families.insert(FontFamily::Monospace, liste("geist"));
    d.families.insert(FontFamily::Name("punkt".into()), liste("punkt"));
    // Gleich breite Zeichen fuers Terminal
    let fest = ["CascadiaMono.ttf", "consola.ttf"].iter().find_map(|x| std::fs::read(std::path::Path::new("C:\\Windows\\Fonts").join(x)).ok());
    if let Some(b) = fest {
        d.font_data.insert("fest".into(), Arc::new(FontData::from_owned(b)));
        d.families.insert(FontFamily::Monospace, liste("fest"));
    }
    d
}
