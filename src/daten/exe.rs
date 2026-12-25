//! Was in einer exe steht, ohne sie zu starten: innere Kennung und Alter.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Exe {
    pub pfad: PathBuf,
    /// Etwa „Lunox-PC“. Bleibt gleich, auch wenn das Programm umbenannt wird
    pub kennung: String,
    /// Jahr, Monat+Tag, Stunde+Minute, Sekunde in je 16 Bit (Weltzeit)
    pub bau: u64,
}

/// „22.12.2026, 23:04“
pub fn wann(bau: u64) -> String {
    let t = |n: u32| (bau >> n) as u32 & 0xffff;
    chrono::NaiveDate::from_ymd_opt(t(48) as i32, t(32) / 100, t(32) % 100)
        .and_then(|d| d.and_hms_opt(t(16) / 100, t(16) % 100, t(0).min(59)))
        .map(|d| d.and_utc().with_timezone(&chrono::Local).format("%d.%m.%Y, %H:%M").to_string())
        .unwrap_or_else(|| "unbekannt".into())
}

/// Kennung und Alter aus den Angaben der Datei. Gelesen wird die Datei selbst: Windows gaebe fuer ein laufendes
/// Programm dessen Angaben zurueck, auch wenn dort laengst eine neue Datei liegt.
pub fn lesen(p: &Path) -> Option<Exe> {
    use std::io::{Read, Seek, SeekFrom};
    let zahl = |b: &[u8], i: usize, n: usize| b.get(i..i.checked_add(n)?).map(|x| x.iter().rev().fold(0u64, |z, b| z << 8 | *b as u64));
    let mut f = std::fs::File::open(p).ok()?;
    let mut k = Vec::new();
    f.by_ref().take(4096).read_to_end(&mut k).ok()?;
    let pe = zahl(&k, 0x3c, 4)? as usize;
    if k.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let (anzahl, kopf) = (zahl(&k, pe + 6, 2)? as usize, zahl(&k, pe + 20, 2)? as usize);
    let s = (0..anzahl).map(|i| pe + 24 + kopf + 40 * i).find(|s| k.get(*s..s + 6) == Some(b".rsrc\0"))?;
    let mut r = vec![0u8; zahl(&k, s + 16, 4)?.min(8 << 20) as usize];
    f.seek(SeekFrom::Start(zahl(&k, s + 20, 4)?)).ok()?;
    f.read_exact(&mut r).ok()?;
    let finde = |was: &[u8]| r.windows(was.len()).position(|w| w == was);
    let name: Vec<u8> = "InternalName\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut i = finde(&name)? + name.len();
    // Der Wert folgt auf den Namen, hoechstens um zwei Byte versetzt
    if zahl(&r, i, 2)? == 0 {
        i += 2;
    }
    let kennung: String = r.get(i..)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).take(64).take_while(|z| *z != 0).filter_map(|z| char::from_u32(z as u32)).collect();
    let v = finde(&0xFEEF04BDu32.to_le_bytes())?;
    Some(Exe { pfad: p.into(), kennung, bau: zahl(&r, v + 8, 4)? << 32 | zahl(&r, v + 12, 4)? })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eigene_angaben() {
        let ich = std::env::current_exe().unwrap();
        let e = lesen(&ich).unwrap();
        assert_eq!(e.kennung, crate::name::KENNUNG);
        assert_eq!(e.bau, env!("BAU").parse::<u64>().unwrap());
    }
    #[test]
    fn fremdes_und_fehlendes() {
        assert!(lesen(Path::new("C:\\Windows\\System32\\notepad.exe")).is_none_or(|e| !e.kennung.starts_with("Lunox-")));
        assert_eq!(lesen(Path::new("C:\\gibt\\es\\nicht.exe")), None);
        assert_eq!(wann(0), "unbekannt");
    }
}
