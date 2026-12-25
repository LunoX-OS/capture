//! Laeuft vorne ein Spiel? Gefragt wird nur Windows (Fenster, Pfad der exe), das Spiel selbst wird nie angefasst.

use windows::core::{BOOL, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Spiel {
    pub fenster: isize,
    pub pid: u32,
    pub exe: String,
    /// Fuer den Dateinamen
    pub name: String,
    pub groesse: (u32, u32),
}
/// Ordner, in denen Spiele liegen
const ORTE: [&str; 9] = ["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\ubisoft game launcher\\games\\", "\\ea games\\", "\\battle.net\\games\\"];
/// Spiele, die woanders liegen
const SPIELE: [&str; 4] = ["robloxplayerbeta.exe", "javaw.exe", "minecraft.windows.exe", "fortniteclient-win64-shipping.exe"];
/// Liegt bei den Spielen oder fuellt den Schirm, ist aber keins
const NIE: [&str; 38] = [
    "explorer.exe", "searchhost.exe", "startmenuexperiencehost.exe", "shellexperiencehost.exe", "lockapp.exe", "applicationframehost.exe", "textinputhost.exe", "snippingtool.exe", "screenclippinghost.exe",
    "chrome.exe", "msedge.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "vlc.exe", "mpc-hc64.exe", "spotify.exe", "discord.exe", "obs64.exe", "medal.exe", "nvidia overlay.exe", "nvidia app.exe",
    "steam.exe", "steamwebhelper.exe", "epicgameslauncher.exe", "riotclientux.exe", "riotclientservices.exe", "battle.net.exe",
    "wallpaper32.exe", "wallpaper64.exe", "wallpaperservice32.exe", "ui32.exe", "cursorqt.exe", "crosshairx.exe", "code.exe", "powerpnt.exe", "claude.exe",
];

fn exe(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut b, mut n) = ([0u16; 1024], 1024);
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&b[..n as usize]))
    }
}
pub fn titel(h: HWND) -> String {
    let mut b = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut b) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
/// `fuellt`: Das Fenster bedeckt seinen ganzen Bildschirm
fn gilt(pfad: &str, fuellt: bool, immer: &[String], nie: &[String]) -> bool {
    let p = pfad.to_lowercase();
    let n = p.rsplit('\\').next().unwrap_or_default();
    let in_liste = |l: &[String]| l.iter().any(|x| x.trim().to_lowercase() == n);
    if in_liste(nie) {
        return false;
    }
    if in_liste(immer) {
        return true;
    }
    if NIE.contains(&n) || n.starts_with("lunox") || n.contains("launcher") || p.contains("\\windows\\system32\\") || p.contains("\\windows\\systemapps\\") {
        return false;
    }
    fuellt || SPIELE.contains(&n) || ORTE.iter().any(|o| p.contains(o))
}
/// Aus Fenstertitel oder exe ein kurzer Name
fn benennen(titel: &str, pfad: &str) -> String {
    let datei = pfad.rsplit('\\').next().unwrap_or_default();
    let datei = datei.strip_suffix(".exe").unwrap_or(datei);
    // Der Ordner bei Steam heisst wie das Spiel, der Titel verraet manchmal Spielernamen oder Server
    let l = pfad.to_lowercase();
    if let Some(i) = l.find("\\steamapps\\common\\") {
        // Kleinschreiben aendert bei seltenen Zeichen die Laenge
        if let Some(o) = pfad.get(i + 18..).and_then(|r| r.split('\\').next()).filter(|o| !o.is_empty()) {
            return o.to_string();
        }
    }
    if datei.eq_ignore_ascii_case("javaw") && titel.starts_with("Minecraft") {
        return "Minecraft".into();
    }
    if datei.eq_ignore_ascii_case("robloxplayerbeta") {
        return "Roblox".into();
    }
    if (2..=40).contains(&titel.trim().chars().count()) { titel.trim().into() } else { datei.into() }
}
/// Beim Ausprobieren gilt ein Fenster nach seinem Titel als vorne, damit niemandem die Eingabe weggenommen wird
fn vorderes() -> HWND {
    unsafe {
        match std::env::var("LUNOX_VORNE") {
            Ok(t) if crate::dienst::ist_probe() => FindWindowW(None, &windows::core::HSTRING::from(t)).unwrap_or_default(),
            _ => GetForegroundWindow(),
        }
    }
}
pub fn vorne(immer: &[String], nie: &[String]) -> Option<Spiel> {
    unsafe {
        let h = vorderes();
        if h.is_invalid() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let pfad = exe(pid)?;
        let (mut r, mut c) = (RECT::default(), RECT::default());
        GetWindowRect(h, &mut r).ok()?;
        GetClientRect(h, &mut c).ok()?;
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
        let s = m.rcMonitor;
        // Ein maximiertes Fenster hat eine Titelleiste, ein Spiel im Vollbild nicht
        let fuellt = r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0;
        // Startfenster und kleine Werkzeuge
        if c.right < 640 || c.bottom < 400 || !gilt(&pfad, fuellt, immer, nie) {
            return None;
        }
        Some(Spiel { fenster: h.0 as isize, pid, name: benennen(&titel(h), &pfad), exe: pfad.rsplit('\\').next().unwrap_or_default().into(), groesse: (c.right as u32, c.bottom as u32) })
    }
}
/// exe-Namen der Programme mit Fenster, zum Aussuchen in den Einstellungen
pub fn programme() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for (h, _) in fenster() {
        let mut pid = 0;
        // SAFETY: Fragt nur, zu welchem Prozess das Fenster gehoert.
        unsafe { GetWindowThreadProcessId(HWND(h as _), Some(&mut pid)) };
        let Some(n) = exe(pid).and_then(|p| p.rsplit('\\').next().map(String::from)) else { continue };
        let k = n.to_lowercase();
        if !NIE.contains(&k.as_str()) && !k.starts_with("lunox") && !v.contains(&n) {
            v.push(n);
        }
    }
    v.sort_by_key(|n| n.to_lowercase());
    v
}
/// Sichtbare Fenster von vorn nach hinten mit ihrem wirklichen Rand, zum Anklicken beim Screenshot
pub fn fenster() -> Vec<(isize, RECT)> {
    unsafe extern "system" fn eins(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let v = &mut *(l.0 as *mut Vec<(isize, RECT)>);
            let mut weg = 0u32;
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut weg as *mut _ as _, 4);
            let art = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && weg == 0 && art & (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0) == 0 {
                let mut r = RECT::default();
                if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok() && r.right - r.left > 40 && r.bottom - r.top > 30 {
                    v.push((h.0 as isize, r));
                }
            }
            true.into()
        }
    }
    let mut v: Vec<(isize, RECT)> = Vec::new();
    let _ = unsafe { EnumWindows(Some(eins), LPARAM(&mut v as *mut _ as isize)) };
    v
}
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn was_ein_spiel_ist() {
        let g = |p: &str, f| gilt(p, f, &["meins.exe".into()], &["nicht.exe".into()]);
        assert!(g("C:\\Program Files (x86)\\Steam\\steamapps\\common\\Satisfactory\\FactoryGame.exe", false));
        assert!(!g("C:\\Program Files (x86)\\Steam\\steamapps\\common\\MouseX\\cursorqt.exe", false));
        assert!(!g("C:\\Program Files (x86)\\Steam\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe", true));
        assert!(g("D:\\Irgendwo\\Spiel.exe", true) && !g("D:\\Irgendwo\\Programm.exe", false));
        assert!(!g("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", true));
        assert!(!g("C:\\Lunox OS\\Lunox Deck.exe", true));
        assert!(g("C:\\x\\Meins.exe", false) && !g("C:\\XboxGames\\nicht.exe", true));
        assert!(!g("C:\\Riot Games\\Riot Client\\RiotClientUx.exe", false));
    }
    #[test]
    fn namen() {
        assert_eq!(benennen("irgendwas", "C:\\Steam\\steamapps\\common\\Satisfactory\\FactoryGame.exe"), "Satisfactory");
        assert_eq!(benennen("Minecraft* 26.3 - Mehrspieler (Server)", "C:\\java\\javaw.exe"), "Minecraft");
        assert_eq!(benennen("", "D:\\Spiele\\Foo.exe"), "Foo");
    }
}
