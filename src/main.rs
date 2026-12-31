#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Lunox Capture: Clips, Screenshots und Aufnahmen. Rust, eigene Grafik, kein Browser.

mod aufnahme;
mod aussehen;
mod autostart;
mod bewegung;
mod daten;
mod dienst;
mod einstellungen;
mod fenster;
mod film;
mod gpu;
mod hinweis;
#[allow(dead_code)]
mod klang;
mod knips;
mod looks;
#[allow(dead_code)]
mod malen;
mod name;
#[allow(dead_code)]
mod palette;
mod probe;
mod schnippen;
mod schrift;
mod spiel;
mod symbole;
mod tasten;
mod ui;
mod vorschau;
mod zeichnen;

use windows::core::HSTRING;
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MESSAGEBOX_STYLE};

pub fn meldung(t: &str) {
    kasten(MB_ICONERROR, t);
}
pub fn kasten(zeichen: MESSAGEBOX_STYLE, t: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(t), &HSTRING::from(name::NAME), zeichen) };
}
/// Fehlt etwas davon in Windows?
fn fehlt(dateien: &[&str]) -> bool {
    use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    dateien.iter().any(|d| unsafe { LoadLibraryExW(&HSTRING::from(*d), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_err())
}
fn main() {
    if fehlt(&["mfplat.dll", "mfreadwrite.dll"]) {
        meldung(&format!("In diesem Windows fehlt das Medienpaket, ohne das {} keine Videos aufnehmen kann. Das ist bei den Ausgaben mit „N“ so.\n\nSo kommt es dazu: Windows-Einstellungen öffnen, nach „Optionale Features“ suchen, dort das „Media Feature Pack“ hinzufügen und den PC neu starten.", name::NAME));
        std::process::exit(1);
    }
    // Sonst rechnet Windows Koordinaten um, und der Screenshot traefe daneben
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let a: Vec<String> = std::env::args().skip(1).collect();
    // Hier ruft Windows, und die Adresse dahinter kann von ueberall kommen: Alles andere gilt dann nicht
    if a.first().is_some_and(|x| x == schnippen::ANGABE) {
        if let Err(e) = schnippen::gerufen(a.get(1).map_or("", String::as_str)) {
            meldung(&e);
        }
        return;
    }
    let hat = |n: &str| a.iter().any(|x| x == n);
    let wert = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    if hat("--probe") {
        std::process::exit(probe::laufen(&a));
    }
    if let Some(z) = wert("--knips-vorschau") {
        if let Err(e) = knips::vorschau(z.as_ref()) {
            println!("{e}");
        }
        return;
    }
    let ordner = wert("--ordner");
    let mut mit = Vec::new();
    if let Some(o) = &ordner {
        dienst::als_probe();
        einstellungen::ablage_in(o.as_ref());
        mit = vec!["--ordner".to_string(), o.clone()];
    }
    let Some(orte) = daten::Orte::neu(ordner.as_deref().map(|o| o.as_ref())) else {
        meldung(&format!("{} kann nicht starten.\n\nWindows findet den Ordner für Einstellungen (AppData) nicht. Melde dich einmal ab und wieder an und versuch es dann noch einmal.", name::NAME));
        std::process::exit(1);
    };
    if let Some(ziel) = wert("--bild") {
        let g = wert("--groesse").unwrap_or("1600x950".into());
        let (w, h) = g.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1600, 950));
        // „3.0,120,80;4.0,…“: Zeit, x, y
        let punkte = |n: &str| -> Vec<(f64, f32, f32)> {
            wert(n).map(|t| t.split(';').filter_map(|k| { let z: Vec<f64> = k.split(',').filter_map(|z| z.parse().ok()).collect(); (z.len() == 3).then(|| (z[0], z[1] as f32, z[2] as f32)) }).collect()).unwrap_or_default()
        };
        let zahl = |n: &str| wert(n).and_then(|s| s.parse().ok()).unwrap_or(0);
        let r = vorschau::erzeugen(vorschau::Vorgabe {
            ziel,
            w,
            h,
            ppp: wert("--ppp").and_then(|p| p.parse().ok()).unwrap_or(1.0),
            zeiten: wert("--zeit").unwrap_or("3.0".into()).split(',').filter_map(|t| t.parse().ok()).collect(),
            zeiger: punkte("--zeiger"),
            klicks: punkte("--klick"),
            zuege: wert("--zug").map(|t| t.split(';').filter_map(|k| k.split(',').filter_map(|z| z.parse().ok()).collect::<Vec<f64>>().try_into().ok()).collect()).unwrap_or_default(),
            blatt: zahl("--seite"),
            reiter: zahl("--reiter"),
            schnitt: hat("--schnitt"),
            einfuehrung: wert("--einfuehrung").and_then(|n| n.parse().ok()),
            orte,
        });
        if let Err(e) = &r {
            println!("Fehler: {e}");
        }
        std::process::exit(r.is_err() as i32);
    }
    let fenster = hat("--fenster");
    // Ein Absturz soll nicht stumm bleiben
    std::panic::set_hook(Box::new(|i| {
        if std::thread::current().name() == Some("main") && !gpu::GESCHUETZT.get() {
            meldung(&format!("{} musste beendet werden.\n\n{i}", name::NAME));
        }
    }));
    let r = if fenster {
        let nach = wert("--nach").and_then(|p| p.parse().ok());
        fenster::laufen(fenster::Schalter { messen: hat("--messen"), ruhig: hat("--ruhig"), orte, mit, nach })
    } else {
        dienst::laufen(orte, mit, hat(autostart::WARTEND))
    };
    if let Err(e) = r {
        meldung(&format!("{} kann nicht starten.\n\n{e}", name::NAME));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fehlende_teile_von_windows() {
        assert!(!super::fehlt(&["kernel32.dll"]) && super::fehlt(&["kernel32.dll", "gibt-es-nicht.dll"]));
    }
}
