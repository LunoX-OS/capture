//! Was man einstellt. Fehlende Felder bekommen die Vorgabe, eine kaputte Datei wird nie ueberschrieben.

use crate::name::{KENNUNG, NAME};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Profile, FOLDERID_RoamingAppData, FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Einstellungen {
    /// Die letzten Sekunden eines Spiels bereithalten
    pub vorrat: bool,
    pub sekunden: u32,
    /// Hoechstens so viele Zeilen; 0: wie das Spiel
    pub hoehe: u32,
    pub fps: u32,
    /// 0 klein, 1 gut, 2 sehr gut
    pub guete: u32,
    /// „spiel“, „alles“ oder „aus“
    pub ton: String,
    pub mikro: bool,
    pub zeiger: bool,
    /// Leer: Videos\Lunox Capture
    pub ordner: String,
    pub taste_clip: String,
    pub taste_aufnahme: String,
    pub taste_bereich: String,
    pub taste_schirm: String,
    pub bild_kopieren: bool,
    pub bild_speichern: bool,
    /// Nach dem Ziehen gleich fertig, ohne Markieren und Verdecken
    pub bild_sofort: bool,
    /// Kleiner Hinweis unten rechts und ein leiser Ton
    pub hinweis: bool,
    pub klang: bool,
    pub autostart: bool,
    /// Programme (exe-Namen), die immer oder nie als Spiel gelten
    pub spiele: Vec<String>,
    pub keine_spiele: Vec<String>,
}
impl Default for Einstellungen {
    fn default() -> Self {
        Self {
            vorrat: true,
            sekunden: 30,
            hoehe: 0,
            fps: 60,
            guete: 1,
            ton: "spiel".into(),
            mikro: false,
            zeiger: true,
            ordner: String::new(),
            taste_clip: "Strg+F9".into(),
            taste_aufnahme: "Strg+F10".into(),
            taste_bereich: "Strg+Druck".into(),
            taste_schirm: "Strg+Umschalt+Druck".into(),
            bild_kopieren: true,
            bild_speichern: true,
            bild_sofort: false,
            hinweis: true,
            klang: true,
            autostart: false,
            spiele: Vec::new(),
            keine_spiele: Vec::new(),
        }
    }
}
fn bekannt(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        t.map(Into::into)
    }
}
/// Liegt der Ordner Videos in OneDrive, ginge jeder Clip gleich ins Netz: dann der im Benutzerordner
fn videos(v: PathBuf, profil: Option<PathBuf>) -> PathBuf {
    match profil {
        Some(p) if v.iter().any(|t| t.to_string_lossy().starts_with("OneDrive")) => p.join("Videos"),
        _ => v,
    }
}
/// Hier liegen die Einstellungen. `--ordner` legt sie zum Ausprobieren woanders hin. None: Windows nennt keinen Ordner dafuer
pub fn datenordner(ordner: Option<&Path>) -> Option<PathBuf> {
    ordner.map(Path::to_path_buf).or_else(|| bekannt(&FOLDERID_RoamingAppData)).map(|o| o.join(KENNUNG))
}
/// Beim Ausprobieren liegen auch Clips und Screenshots im eigenen Ordner, nicht bei den echten
static ABLAGE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
pub fn ablage_in(ordner: &Path) {
    let _ = ABLAGE.set(ordner.join(NAME));
}
impl Einstellungen {
    pub fn datei(daten: &Path) -> PathBuf {
        daten.join("einstellungen.json")
    }
    /// Err: Die Datei ist da, aber nicht zu lesen. Dann gilt die Vorgabe, und sie bleibt liegen.
    pub fn laden(daten: &Path) -> Result<Self, String> {
        match std::fs::read(Self::datei(daten)) {
            Ok(b) => serde_json::from_slice(&b).map(Self::gezaehmt).map_err(|e| format!("Die Einstellungen sind nicht lesbar: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("Die Einstellungen sind nicht lesbar: {e}")),
        }
    }
    pub fn sichern(&self, daten: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(daten)?;
        let (ziel, neu) = (Self::datei(daten), daten.join("einstellungen.neu"));
        std::fs::write(&neu, serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(neu, ziel)
    }
    /// Werte von Hand oder von einer anderen Fassung in ihre Grenzen holen
    fn gezaehmt(mut self) -> Self {
        self.sekunden = self.sekunden.clamp(10, 120);
        self.fps = if self.fps >= 90 { 120 } else if self.fps <= 40 { 30 } else { 60 };
        self.guete = self.guete.min(2);
        if self.hoehe != 0 {
            self.hoehe = self.hoehe.clamp(480, 2160);
        }
        self
    }
    /// Mbit je Sekunde fuer diese Bildgroesse
    pub fn mbit(&self, b: u32, h: u32) -> u32 {
        mbit(self.guete, self.fps, b, h)
    }
    pub fn ablage(&self) -> PathBuf {
        if !self.ordner.trim().is_empty() {
            return self.ordner.trim().replace('/', "\\").into();
        }
        ABLAGE.get().cloned().unwrap_or_else(|| videos(bekannt(&FOLDERID_Videos).or_else(|| bekannt(&FOLDERID_Profile).map(|p| p.join("Videos"))).unwrap_or_default(), bekannt(&FOLDERID_Profile)).join(NAME))
    }
    pub fn clips(&self) -> PathBuf {
        self.ablage().join("Clips")
    }
    pub fn bilder(&self) -> PathBuf {
        self.ablage().join("Screenshots")
    }
}
/// Was hier umgestellt wurde, kommt in das, was inzwischen in der Datei steht. Sonst ginge ein Wunsch aus Lunox OS verloren
pub fn zusammen(alt: &Einstellungen, neu: &Einstellungen, datei: &Einstellungen) -> Einstellungen {
    let w = |e: &Einstellungen| serde_json::to_value(e).unwrap_or_default();
    let (alt, hier, mut aus) = (w(alt), w(neu), w(datei));
    for (k, v) in hier.as_object().into_iter().flatten().filter(|(k, v)| alt.get(k.as_str()) != Some(*v)) {
        aus[k.as_str()] = v.clone();
    }
    serde_json::from_value(aus).unwrap_or_else(|_| neu.clone())
}
pub fn mbit(guete: u32, fps: u32, b: u32, h: u32) -> u32 {
    // Bit je Bildpunkt und Bild; 120 Bilder brauchen nicht das Doppelte, sie aendern sich weniger
    let bpp = [0.08, 0.14, 0.22][guete.min(2) as usize];
    let fps = if fps > 60 { 90.0 } else { fps as f64 };
    ((b as f64 * h as f64 * fps * bpp / 1e6).round() as u32).clamp(6, 120)
}
/// „Minecraft 2026-12-24 14.31.05.mp4“, nie ein Name, den es schon gibt
pub fn dateiname(ordner: &Path, was: &str, endung: &str) -> PathBuf {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let was: String = was.chars().map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { ' ' } else { c }).take(60).collect();
    let was = was.split_whitespace().collect::<Vec<_>>().join(" ");
    let was = was.trim_matches(['.', ' ']);
    let kopf = format!("{} {:04}-{:02}-{:02} {:02}.{:02}.{:02}", if was.is_empty() { "Clip" } else { was }, t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    // Die Datei entsteht erst gleich nebenher: Ein zweiter Clip in derselben Sekunde saehe sie noch nicht
    static VERGEBEN: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut v = VERGEBEN.lock().unwrap_or_else(|e| e.into_inner());
    let p = (1..).map(|n| ordner.join(if n == 1 { format!("{kopf}.{endung}") } else { format!("{kopf} ({n}).{endung}") })).find(|p| !p.exists() && !v.contains(p)).unwrap();
    v.push(p.clone());
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_nie_in_onedrive() {
        let p = Some(PathBuf::from("C:\\Users\\a"));
        assert_eq!(videos("C:\\Users\\a\\OneDrive\\Videos".into(), p.clone()), Path::new("C:\\Users\\a\\Videos"));
        assert_eq!(videos("C:\\Users\\a\\OneDrive - Firma\\Videos".into(), p.clone()), Path::new("C:\\Users\\a\\Videos"));
        assert_eq!(videos("D:\\Videos".into(), p), Path::new("D:\\Videos"));
    }
    #[test]
    fn beide_aenderungen_bleiben() {
        let alt = Einstellungen::default();
        let (hier, dort) = (Einstellungen { sekunden: 90, ..alt.clone() }, Einstellungen { sekunden: 45, fps: 30, ..alt.clone() });
        assert_eq!(zusammen(&alt, &hier, &dort), Einstellungen { sekunden: 90, fps: 30, ..alt.clone() });
        assert_eq!(zusammen(&alt, &alt, &dort), dort);
    }
    #[test]
    fn alte_und_kaputte_dateien() {
        let o = std::env::temp_dir().join(format!("lunox-capture-test-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        assert_eq!(Einstellungen::laden(&o), Ok(Einstellungen::default()));
        std::fs::write(Einstellungen::datei(&o), br#"{"sekunden": 9000, "gibtsnicht": 1, "fps": 144}"#).unwrap();
        let e = Einstellungen::laden(&o).unwrap();
        assert_eq!((e.sekunden, e.fps, e.taste_clip.as_str()), (120, 120, "Strg+F9"));
        e.sichern(&o).unwrap();
        assert_eq!(Einstellungen::laden(&o), Ok(e));
        std::fs::write(Einstellungen::datei(&o), b"{kaputt").unwrap();
        assert!(Einstellungen::laden(&o).is_err());
        let n = dateiname(&o, " A: B/C. ", "mp4");
        assert!(n.file_name().unwrap().to_string_lossy().starts_with("A B C 20"), "{n:?}");
        // Auch wenn die erste Datei noch gar nicht da ist
        assert_ne!(dateiname(&o, "A: B/C", "mp4"), n);
        std::fs::write(&n, b"").unwrap();
        assert_ne!(dateiname(&o, "A: B/C", "mp4"), n);
        std::fs::remove_dir_all(o).unwrap();
        // 1440p60 in guter Qualitaet: rund 31 Mbit
        assert_eq!(Einstellungen::default().mbit(2560, 1440), 31);
    }
}
