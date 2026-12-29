//! Gibt es bei GitHub eine neuere Version? Die einzige Stelle, an der Capture ins Netz geht.
//! Mit geht nur der Programmname. Geladen oder gestartet wird nichts, das macht man auf der Seite selbst.

use crate::name::KENNUNG;
use std::path::Path;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

/// Immer diese Adresse, nie eine aus der Antwort
pub const SEITE: &str = "https://github.com/LunoX-OS/capture/releases/latest";
const PFAD: PCWSTR = w!("/repos/LunoX-OS/capture/releases/latest");
const TAG: i64 = 24 * 60 * 60;

/// Nur wer mit dem Setup installiert hat, bekommt den Hinweis: Sonst passt die Download-Seite nicht dazu
pub fn installiert(exe: &Path) -> bool {
    exe.with_file_name("Entfernen").join(KENNUNG).is_dir()
}
/// Sekunden seit 1970. Liegt die letzte Frage in der Zukunft, ging die Uhr falsch
pub fn faellig(zuletzt: i64, jetzt: i64) -> bool {
    !(0..TAG).contains(&jetzt.saturating_sub(zuletzt))
}
/// „v2026.1229.205.38“ ist das Baudatum der exe, wie `exe::lesen` es liefert
fn bau_aus(marke: &str) -> Option<u64> {
    let t: Vec<u16> = marke.strip_prefix('v')?.split('.').map(|z| z.parse().ok()).collect::<Option<_>>()?;
    let [a, b, c, d] = t[..] else { return None };
    // Fuehrende Nullen oder ein Plus kaemen sonst durch
    (format!("v{a}.{b}.{c}.{d}") == marke).then_some((a as u64) << 48 | (b as u64) << 32 | (c as u64) << 16 | d as u64)
}

struct Griff(*mut core::ffi::c_void);
impl Griff {
    fn neu(h: *mut core::ffi::c_void) -> Option<Self> {
        (!h.is_null()).then_some(Self(h))
    }
}
impl Drop for Griff {
    fn drop(&mut self) {
        // SAFETY: Jeder Griff steckt nur in einem `Griff`.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
/// Baudatum der neuesten Version. Kein Netz, keine Version oder Unsinn: None, morgen wieder
pub fn fragen() -> Option<u64> {
    let mut inhalt = Vec::new();
    // SAFETY: Jeder Griff lebt bis zum Ende des Aufrufs und wird genau einmal geschlossen. Die Puffer nennen ihre echte Groesse.
    unsafe {
        let s = Griff::neu(WinHttpOpen(&HSTRING::from(KENNUNG), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(s.0, 8000, 8000, 8000, 12000).ok()?;
        let v = Griff::neu(WinHttpConnect(s.0, w!("api.github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let a = Griff::neu(WinHttpOpenRequest(v.0, w!("GET"), PFAD, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        WinHttpSendRequest(a.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(a.0, std::ptr::null_mut()).ok()?;
        let mut b = [0u8; 16384];
        loop {
            let mut n = 0;
            WinHttpReadData(a.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut n).ok()?;
            if n == 0 {
                break;
            }
            inhalt.extend_from_slice(&b[..n as usize]);
            if inhalt.len() > 1 << 20 {
                return None;
            }
        }
    }
    // Eine Absage von GitHub hat kein `tag_name`
    bau_aus(serde_json::from_slice::<serde_json::Value>(&inhalt).ok()?["tag_name"].as_str()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nur_echte_marken_zaehlen() {
        assert_eq!(bau_aus("v2026.1229.205.38"), Some(2026 << 48 | 1229 << 32 | 205 << 16 | 38));
        assert!(bau_aus("v2027.101.0.0") > bau_aus("v2026.1231.2359.59"));
        for m in ["", "v1.0", "2026.1229.205.38", "v2026.1229.0205.38", "v2026.1229.+205.38", "v2026.1229.205.38.1", "v2026.1229.205.38-beta", "v2026.1229.205.99999"] {
            assert_eq!(bau_aus(m), None, "{m}");
        }
    }
    #[test]
    fn hoechstens_einmal_am_tag() {
        assert!(faellig(0, 1_800_000_000) && faellig(1_000, 1_000 + TAG));
        assert!(!faellig(1_000, 1_000) && !faellig(1_000, 999 + TAG));
        // Die Uhr stand einmal vor
        assert!(faellig(2_000, 1_000));
    }
}
