//! Was Windows mit einer Datei tun soll: kopieren, zeigen, in den Papierkorb, einen Ordner waehlen.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{E_ABORT, GlobalFree, HANDLE, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;

/// Danach laesst sich die Datei in Discord, im Explorer und in Mails einfuegen
pub fn kopieren(p: &Path) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    let mut b: Vec<u8> = Vec::new();
    // DROPFILES: Anfang der Liste, Punkt, Bereich, Schrift in 16 Bit
    b.extend(20u32.to_le_bytes());
    b.extend([0u8; 12]);
    b.extend(1u32.to_le_bytes());
    b.extend(p.to_string_lossy().encode_utf16().chain([0, 0]).flat_map(u16::to_le_bytes));
    let nein = || "Die Zwischenablage ist gerade belegt.".to_string();
    // SAFETY: Der Speicher ist so gross wie `b`; nimmt Windows ihn nicht, wird er freigegeben.
    unsafe {
        if !(0..10).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(20)); false }) {
            return Err(nein());
        }
        let _ = EmptyClipboard();
        let r = GlobalAlloc(GMEM_MOVEABLE, b.len()).map_err(|e| e.message()).and_then(|g| {
            let z = GlobalLock(g);
            if !z.is_null() {
                std::ptr::copy_nonoverlapping(b.as_ptr(), z as *mut u8, b.len());
                let _ = GlobalUnlock(g);
            }
            SetClipboardData(CF_HDROP, Some(HANDLE(g.0))).map(|_| ()).map_err(|_| { let _ = GlobalFree(Some(g)); nein() })
        });
        let _ = CloseClipboard();
        r
    }
}
/// Fuer alles, was ein eigenes COM braucht und dauern darf
pub(crate) fn com<T>(f: impl FnOnce() -> T) -> T {
    // SAFETY: Jedes gelungene Anmelden wird im selben Faden wieder abgemeldet.
    unsafe {
        let an = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok();
        let r = f();
        if an {
            CoUninitialize();
        }
        r
    }
}
/// Den Ordner oeffnen und die Datei darin markieren
pub fn zeigen(p: &Path) {
    let p = p.to_path_buf();
    std::thread::spawn(move || com(|| unsafe {
        let l: *mut ITEMIDLIST = ILCreateFromPathW(&HSTRING::from(p.as_path()));
        if !l.is_null() {
            let _ = SHOpenFolderAndSelectItems(l, None, 0);
            ILFree(Some(l));
        }
    }));
}
/// Mit dem Programm, das Windows dafuer vorsieht. Ordner gehen im Explorer auf
pub fn oeffnen(p: &Path) {
    let p = HSTRING::from(p);
    std::thread::spawn(move || com(|| unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &p, PCWSTR::null(), PCWSTR::null(), windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
    }));
}
mod korb {
    //! Windows fragt vor jeder Datei nach. Gibt es keinen Papierkorb, wuerde sie endgueltig geloescht; dann sagen wir Nein.
    //! Ist sie nur zu gross dafuer, erfahren wir das hier nicht. Danach fragt Windows selbst (FOF_WANTNUKEWARNING).
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use windows::core::{implement, Ref, Result, HRESULT, PCWSTR};
    use windows::Win32::Foundation::E_ABORT;
    use windows::Win32::UI::Shell::*;

    #[implement(IFileOperationProgressSink)]
    pub struct Waechter {
        /// Liegt die Datei danach wirklich im Papierkorb?
        pub drin: std::sync::Arc<AtomicBool>,
    }
    #[rustfmt::skip]
    #[allow(non_snake_case)]
    impl IFileOperationProgressSink_Impl for Waechter_Impl {
        fn PreDeleteItem(&self, wie: u32, _: Ref<IShellItem>) -> Result<()> {
            if wie & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 { Ok(()) } else { Err(E_ABORT.into()) }
        }
        fn StartOperations(&self) -> Result<()> { Ok(()) }
        fn FinishOperations(&self, _: HRESULT) -> Result<()> { Ok(()) }
        fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, r: HRESULT, dort: Ref<IShellItem>) -> Result<()> { self.drin.store(r.is_ok() && !dort.is_null(), Relaxed); Ok(()) }
        fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> { Ok(()) }
        fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> { Ok(()) }
        fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> { Ok(()) }
        fn ResetTimer(&self) -> Result<()> { Ok(()) }
        fn PauseTimer(&self) -> Result<()> { Ok(()) }
        fn ResumeTimer(&self) -> Result<()> { Ok(()) }
    }
}
/// Aus dem Papierkorb kommt alles zurueck. Gibt es keinen, passiert nichts. Ist die Datei zu gross dafuer, fragt Windows.
/// Ok(false): Dort hat jemand Ja gesagt, sie ist endgueltig weg. Wartet auf die Antwort, also nur nebenher aufrufen
pub fn papierkorb(fenster: isize, p: &Path) -> Result<bool, String> {
    let drin = Arc::new(AtomicBool::new(false));
    let r = com(|| unsafe {
        let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        o.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
        // Ohne geht es auch, dann liegt die Frage nur nicht sicher ueber dem Fenster
        let _ = o.SetOwnerWindow(HWND(fenster as _));
        let d: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None)?;
        let s: IFileOperationProgressSink = korb::Waechter { drin: drin.clone() }.into();
        o.DeleteItem(&d, &s)?;
        o.PerformOperations()?;
        Ok::<_, windows::core::Error>(!o.GetAnyOperationsAborted()?.as_bool() && !p.exists())
    });
    match r {
        Ok(true) => Ok(drin.load(Relaxed)),
        Err(e) if e.code() != E_ABORT && e.code().0 as u32 >> 16 != 0x8027 && e.message().len() > 3 => Err(format!("Das ließ sich nicht löschen: {}", e.message())),
        // Vom Waechter abgebrochen, in der Frage von Windows, oder von Windows selbst: 0x8027 sind die Fehler beim Verschieben von Dateien
        _ => Err("Bleibt liegen: zu groß für den Papierkorb, gerade geöffnet, oder das Laufwerk hat keinen.".into()),
    }
}
/// Fragt mit dem Fenster von Windows. Wartet, also nur nebenher aufrufen
pub fn ordner_waehlen(fenster: isize, ab: &Path) -> Option<PathBuf> {
    com(|| unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR).ok()?;
        let da = ab.ancestors().find(|p| p.is_dir());
        if let Some(i) = da.and_then(|p| SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(p), None).ok()) {
            let _ = d.SetFolder(&i);
        }
        d.Show(Some(HWND(fenster as _))).ok()?;
        let n = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let t = n.to_string().ok();
        CoTaskMemFree(Some(n.0 as _));
        t.map(Into::into)
    })
}
/// Neuer Name im selben Ordner. Gibt den neuen Pfad zurueck
pub fn umbenennen(p: &Path, name: &str) -> Result<PathBuf, String> {
    let name: String = name.chars().filter(|c| !c.is_control() && !"\\/:*?\"<>|".contains(*c)).take(120).collect();
    let name = name.trim().trim_end_matches('.');
    if name.is_empty() {
        return Err("So kann eine Datei nicht heißen.".into());
    }
    if name.to_lowercase().ends_with(".teil") {
        return Err("„.teil“ am Ende steht für unfertige Dateien. Nimm bitte einen anderen Namen.".into());
    }
    let neu = p.with_file_name(format!("{name}.{}", p.extension().unwrap_or_default().to_string_lossy()));
    if neu == p {
        return Ok(neu);
    }
    // Nur gross und klein geaendert: Das ist dieselbe Datei
    if neu.exists() && neu.to_string_lossy().to_lowercase() != p.to_string_lossy().to_lowercase() {
        return Err("Diesen Namen gibt es hier schon.".into());
    }
    std::fs::rename(p, &neu).map_err(|e| if e.raw_os_error() == Some(32) { "Ein anderes Programm hat die Datei gerade offen.".into() } else { format!("Das ließ sich nicht umbenennen: {e}") })?;
    Ok(neu)
}
/// „Tor (Hochformat).mp4“ neben dem Original, nie ein Name, den es schon gibt
pub fn daneben(p: &Path, zusatz: &str) -> PathBuf {
    let n = p.file_stem().unwrap_or_default().to_string_lossy();
    (1..).map(|i| p.with_file_name(if i == 1 { format!("{n} ({zusatz}).mp4") } else { format!("{n} ({zusatz} {i}).mp4") })).find(|p| !p.exists()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Von Hand, mit Ordnern in LUNOX_KORB_JA und LUNOX_KORB_NEIN: einer mit Papierkorb, einer ohne, etwa ein Netzpfad
    #[test]
    #[ignore]
    fn papierkorb_echt() {
        for (wo, ja) in [("LUNOX_KORB_JA", true), ("LUNOX_KORB_NEIN", false)] {
            let p = PathBuf::from(std::env::var_os(wo).unwrap()).join("lunox-wegwerf.txt");
            std::fs::write(&p, b"kann weg").unwrap();
            let r = papierkorb(0, &p);
            println!("{wo}: {r:?}, noch da: {}", p.exists());
            assert_eq!((r.ok(), p.exists()), (ja.then_some(true), !ja));
        }
    }
    #[test]
    fn ohne_papierkorb_wird_nichts_geloescht() {
        let drin = Arc::new(AtomicBool::new(true));
        let s: IFileOperationProgressSink = korb::Waechter { drin: drin.clone() }.into();
        // SAFETY: Der Waechter sieht sich die Datei nicht an, nur wie geloescht wuerde.
        unsafe { assert!(s.PreDeleteItem(TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32, None).is_ok() && s.PreDeleteItem(0, None).is_err()) };
        // Geloescht, aber es liegt nichts im Papierkorb: Das war endgueltig
        unsafe { s.PostDeleteItem(0, None, windows::Win32::Foundation::S_OK, None).unwrap() };
        assert!(!drin.load(Relaxed));
    }
    #[test]
    fn umbenennen_und_papierkorb() {
        let o = std::env::temp_dir().join(format!("lunox-capture-griff-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let a = o.join("a.mp4");
        std::fs::write(&a, b"1").unwrap();
        std::fs::write(o.join("b.mp4"), b"2").unwrap();
        assert!(umbenennen(&a, "b").is_err() && umbenennen(&a, " ?. ").is_err() && umbenennen(&a, "Tor.teil. ").is_err() && a.exists());
        let c = umbenennen(&a, "Mein: Tor").unwrap();
        assert_eq!(c.file_name().unwrap(), "Mein Tor.mp4");
        assert_eq!(umbenennen(&c, "mein tor").unwrap().file_name().unwrap(), "mein tor.mp4");
        assert_eq!(daneben(&o.join("b.mp4"), "Hochformat").file_name().unwrap(), "b (Hochformat).mp4");
        let _ = std::fs::remove_dir_all(o);
    }
}
