//! Win+Umschalt+S. Windows ruft dafuer „ms-screenclip:“ auf und nimmt das Programm, das man in den Einstellungen von
//! Windows dafuer ausgewaehlt hat. Hier melden wir uns nur als eines davon an, die Wahl selbst stellen wir nie um.

use crate::name::NAME;
use crate::{autostart, daten, dienst};
use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows::Win32::UI::Shell::{ApplicationAssociationRegistration, IApplicationAssociationRegistration, SHChangeNotify, AL_EFFECTIVE, AT_URLPROTOCOL, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

/// Damit ruft Windows uns auf, dahinter steht die Adresse
pub const ANGABE: &str = "--screenclip";
/// Diese Namen stehen auch in setup/capture.iss, dort gehen sie beim Entfernen weg
const ART: &str = "Lunox-Capture.Screenshot";
const KLASSE: &str = "Software\\Classes\\Lunox-Capture.Screenshot";
const PROGRAMM: &str = "Software\\Lunox-Capture";
const LISTE: &str = "Software\\RegisteredApplications";

/// Schluessel, Name (leer: der Standardwert) und Wert
fn eintraege(exe: &Path) -> [(String, &'static str, String); 8] {
    let (exe, koennen) = (exe.display(), format!("{PROGRAMM}\\Capabilities"));
    [
        (KLASSE.into(), "", NAME.into()),
        (KLASSE.into(), "URL Protocol", String::new()),
        (format!("{KLASSE}\\DefaultIcon"), "", format!("\"{exe}\",0")),
        (format!("{KLASSE}\\shell\\open\\command"), "", format!("\"{exe}\" {ANGABE} \"%1\"")),
        (koennen.clone(), "ApplicationName", NAME.into()),
        (koennen.clone(), "ApplicationDescription", "Screenshots zum Markieren und Verdecken".into()),
        (format!("{koennen}\\URLAssociations"), "ms-screenclip", ART.into()),
        // Zuletzt: Erst damit sieht Windows den Rest
        (LISTE.into(), NAME, koennen),
    ]
}
/// `vor` steht vor jedem Schluessel, nur zum Pruefen
fn schreiben(vor: &str, exe: &Path) -> Result<(), String> {
    for (k, n, w) in eintraege(exe) {
        let b: Vec<u16> = w.encode_utf16().chain([0]).collect();
        // SAFETY: Die Laenge gehoert zu `b`, und das lebt bis nach dem Aufruf.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{vor}{k}")), &HSTRING::from(n), REG_SZ.0, Some(b.as_ptr() as _), b.len() as u32 * 2) }.ok().map_err(|e| e.message())?;
    }
    Ok(())
}
fn entfernen(vor: &str) {
    let k = |k: &str| HSTRING::from(format!("{vor}{k}"));
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &k(LISTE), &HSTRING::from(NAME));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &k(PROGRAMM));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &k(KLASSE));
    }
}
fn befehl(vor: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = std::mem::size_of_val(&b) as u32;
    // SAFETY: `n` ist die Groesse von `b` in Byte.
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(format!("{vor}{KLASSE}\\shell\\open\\command")), PCWSTR::null(), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..n as usize / 2]).trim_end_matches('\0').to_string())
}
/// Sind wir angemeldet, und hat man uns in Windows auch ausgewaehlt?
pub fn stand() -> (bool, bool) {
    if befehl("").is_none() {
        return (false, false);
    }
    let gewaehlt = daten::griff::com(|| unsafe {
        let r: IApplicationAssociationRegistration = CoCreateInstance(&ApplicationAssociationRegistration, None, CLSCTX_INPROC_SERVER).ok()?;
        let p = r.QueryCurrentDefault(w!("ms-screenclip"), AT_URLPROTOCOL, AL_EFFECTIVE).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        t
    });
    (true, gewaehlt.as_deref() == Some(ART))
}
pub fn setzen(an: bool) -> Result<(), String> {
    if dienst::ist_probe() {
        return Err("Beim Ausprobieren bleibt Windows, wie es ist.".into());
    }
    let r = if an {
        std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| schreiben("", &exe))
    } else {
        Ok(())
    };
    // Halb angemeldet waere schlimmer als gar nicht
    if !an || r.is_err() {
        entfernen("");
    }
    // SAFETY: Sagt Windows nur, dass sich Zuordnungen geaendert haben.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    if !an && befehl("").is_some() { Err("Der Eintrag lässt sich nicht entfernen.".into()) } else { r }
}
/// Wurde das Programm verschoben, zeigt der Eintrag ins Leere: dann auf den neuen Ort setzen
pub fn heilen() {
    if befehl("").is_some_and(|b| !autostart::exe_aus(&b).is_some_and(|p| Path::new(p).exists())) {
        let _ = setzen(true);
    }
}
/// Die Seite von Windows, auf der man uns auswaehlt
pub fn waehlen() {
    daten::griff::oeffnen(format!("ms-settings:defaultapps?registeredAppUser={}", NAME.replace(' ', "%20")).as_ref());
}

/// Nur der gewoehnliche Ausschnitt ist fuer uns. Win+Umschalt+R nimmt auf, Win+Umschalt+T liest Text, und unter
/// „capture“ warten andere Programme auf eine Antwort vom Snipping Tool
fn fuer_uns(adresse: &str) -> bool {
    let rest = adresse.split_once(':').map_or("", |a| a.1).trim_start_matches('/');
    let (wo, angaben) = rest.split_once('?').unwrap_or((rest, ""));
    wo.is_empty() && angaben.split('&').filter_map(|a| a.split_once('=')).all(|(k, w)| !k.eq_ignore_ascii_case("type") || w.eq_ignore_ascii_case("snipping"))
}
fn weiterreichen(adresse: &str) -> windows::core::Result<bool> {
    use windows::{Foundation::Uri, System::{Launcher, LauncherOptions}};
    let o = LauncherOptions::new()?;
    // Ausdruecklich dorthin, sonst kaeme es wieder zu uns
    o.SetTargetApplicationPackageFamilyName(&HSTRING::from("Microsoft.ScreenSketch_8wekyb3d8bbwe"))?;
    Launcher::LaunchUriWithOptionsAsync(&Uri::CreateUri(&HSTRING::from(adresse))?, &o)?.join()
}
/// Windows hat uns mit dieser Adresse aufgerufen. Sie kann auch von einer Webseite kommen: Mehr als hier passiert damit nie
pub fn gerufen(adresse: &str) -> Result<(), String> {
    if !fuer_uns(adresse) {
        return if matches!(weiterreichen(adresse), Ok(true)) { Ok(()) } else { Err("Das macht sonst das Snipping Tool von Windows, und das lässt sich gerade nicht öffnen.".into()) };
    }
    if dienst::rufen(dienst::Befehl::Bereich) {
        return Ok(());
    }
    let orte = daten::Orte::neu(None).ok_or("Windows findet den Ordner für Einstellungen (AppData) nicht.")?;
    dienst::sorgen(&orte.daten, &[])?;
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        if dienst::rufen(dienst::Befehl::Bereich) {
            return Ok(());
        }
    }
    Err("Der Teil im Hintergrund startet nicht.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::name::KENNUNG;
    #[test]
    fn nur_der_ausschnitt_ist_fuer_uns() {
        for a in ["ms-screenclip:", "ms-screenclip://?source=HotKey", "ms-screenclip:///?source=PrintScreen", "ms-screenclip:?type=snipping", ""] {
            assert!(fuer_uns(a), "{a}");
        }
        for a in ["ms-screenclip://?source=ScreenRecorderHotKey&type=recording", "ms-screenclip://?source=TextExtractorHotKey&type=textExtractor", "ms-screenclip://capture/image?rectangle&redirect-uri=x://y", "ms-screenclip://discover?user-agent=x"] {
            assert!(!fuer_uns(a), "{a}");
        }
    }
    /// Unter einem eigenen Schluessel, damit Windows nichts davon sieht
    #[test]
    fn an_und_wieder_ganz_weg() {
        assert_eq!((ART, PROGRAMM), (&*format!("{KENNUNG}.Screenshot"), &*format!("Software\\{KENNUNG}")));
        assert_eq!(KLASSE, format!("Software\\Classes\\{ART}"));
        let oben = format!("Software\\Lunox-Test-{}", std::process::id());
        let vor = format!("{oben}\\");
        assert_eq!(befehl(&vor), None);
        schreiben(&vor, Path::new("C:\\Lunox OS\\Lunox Capture.exe")).unwrap();
        let da = befehl(&vor);
        entfernen(&vor);
        let weg = befehl(&vor);
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&*oben)) };
        assert_eq!(da.as_deref(), Some("\"C:\\Lunox OS\\Lunox Capture.exe\" --screenclip \"%1\""));
        assert_eq!(da.as_deref().and_then(autostart::exe_aus), Some("C:\\Lunox OS\\Lunox Capture.exe"));
        assert_eq!(weg, None);
    }
}
