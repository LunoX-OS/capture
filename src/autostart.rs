//! Start mit Windows. Aus Lunox Deck uebernommen.

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::System::Registry::{RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ};

/// Mit dieser Angabe startet Windows das Programm: es zeigt kein Fenster und wartet
pub const WARTEND: &str = "--wartend";

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
/// Hier merkt sich Windows, was im Task-Manager unter „Autostart“ ausgeschaltet wurde
const ERLAUBT: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");

fn befehl(exe: &std::path::Path) -> String {
    format!("\"{}\" {WARTEND}", exe.display())
}
/// Die exe aus einem solchen Befehl
pub(crate) fn exe_aus(befehl: &str) -> Option<&str> {
    befehl.strip_prefix('"')?.split('"').next()
}
fn eintrag(name: &str) -> Option<String> {
    let mut b = [0u16; 1024];
    let mut n = std::mem::size_of_val(&b) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&b[..n as usize / 2]).trim_end_matches('\0').to_string())
}
/// Hat ihn jemand im Task-Manager ausgeschaltet?
pub fn gesperrt(name: &str) -> bool {
    let mut b = [0u8; 64];
    let mut n = b.len() as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, ERLAUBT, &HSTRING::from(name), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as _), Some(&mut n)) }.is_ok() && n > 0 && b[0] & 1 == 1
}
/// Gilt der Start mit Windows wirklich, auch nach dem Task-Manager?
pub fn autostart(name: &str) -> bool {
    eintrag(name).is_some() && !gesperrt(name)
}
/// Beim Start: Der Eintrag soll sein, wie es eingestellt ist. Umgestellt wurde vielleicht, als hier nichts lief.
/// Ein Nein aus dem Task-Manager bleibt.
pub fn autostart_angleichen(name: &str, an: bool) -> Result<(), String> {
    if an != eintrag(name).is_some() {
        return autostart_setzen(name, an);
    }
    autostart_heilen(name);
    Ok(())
}
pub fn autostart_setzen(name: &str, an: bool) -> Result<(), String> {
    let n = HSTRING::from(name);
    unsafe {
        // Das alte Nein aus dem Task-Manager gilt nach einer neuen Wahl hier nicht mehr
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, ERLAUBT, &n);
        if an {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let b: Vec<u16> = befehl(&exe).encode_utf16().chain([0]).collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, &n, REG_SZ.0, Some(b.as_ptr() as _), b.len() as u32 * 2).ok().map_err(|e| e.message())
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &n);
            if eintrag(name).is_some() { Err("Der Eintrag lässt sich nicht entfernen.".into()) } else { Ok(()) }
        }
    }
}
/// Wurde das Programm verschoben, zeigt der Eintrag ins Leere: dann auf den neuen Ort setzen
fn autostart_heilen(name: &str) {
    if autostart(name) && !eintrag(name).as_deref().and_then(exe_aus).is_some_and(|p| std::path::Path::new(p).exists()) {
        let _ = autostart_setzen(name, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn befehl_mit_leerzeichen() {
        let b = befehl(std::path::Path::new("C:\\Lunox OS\\Lunox Deck.exe"));
        assert_eq!(b, "\"C:\\Lunox OS\\Lunox Deck.exe\" --wartend");
        assert_eq!(exe_aus(&b), Some("C:\\Lunox OS\\Lunox Deck.exe"));
        assert_eq!(exe_aus("C:\\ohne.exe"), None);
    }
    /// Mit einem Eintrag, der nur so heisst wie diese Pruefung und danach wieder weg ist
    #[test]
    fn autostart_an_und_aus() {
        let name = format!("Lunox-Test-{}", std::process::id());
        assert!(!autostart(&name));
        autostart_setzen(&name, true).unwrap();
        let da = (autostart(&name), eintrag(&name));
        // So schaltet der Task-Manager aus
        let nein = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let ging = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ERLAUBT, &HSTRING::from(&*name), 3, Some(nein.as_ptr() as _), 12) }.is_ok();
        let gesperrt = autostart(&name);
        autostart_setzen(&name, true).unwrap();
        let wieder = autostart(&name);
        // Zeigt der Eintrag ins Leere, kommt er zurecht
        let falsch: Vec<u16> = "\"C:\\gibt es nicht\\x.exe\" --wartend\0".encode_utf16().collect();
        let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, &HSTRING::from(&*name), REG_SZ.0, Some(falsch.as_ptr() as _), falsch.len() as u32 * 2) };
        autostart_heilen(&name);
        let heil = eintrag(&name);
        autostart_angleichen(&name, false).unwrap();
        let weg = eintrag(&name);
        autostart_angleichen(&name, true).unwrap();
        assert_eq!((weg, eintrag(&name)), (None, heil.clone()));
        autostart_setzen(&name, false).unwrap();
        assert_eq!((da.0, ging, gesperrt, wieder, autostart(&name), eintrag(&name)), (true, true, false, true, false, None));
        assert_eq!((da.1.clone(), heil), (Some(befehl(&std::env::current_exe().unwrap())), da.1));
    }
}
