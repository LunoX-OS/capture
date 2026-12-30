//! Aus dem Vorrat wird eine MP4. Das Video wird nur umgefuellt, allein der Ton wird gepackt.

use super::chip::h264;
use super::ring::{Auszug, Paket, LUECKE};
use super::ton::RATE;
use super::{Erg, Wo, SEKUNDE};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use windows::core::HSTRING;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

#[derive(Clone, Debug)]
pub struct Clip {
    pub pfad: PathBuf,
    pub sekunden: f32,
    pub bytes: u64,
}

/// Eine MP4, die nach und nach waechst
pub struct Schreiber {
    w: IMFSinkWriter,
    video: u32,
    ton: Option<u32>,
    halb: PathBuf,
    ziel: PathBuf,
    takt: i64,
    /// Zeit des ersten Bildes
    von: i64,
    /// Ende des letzten Bildes
    bis: i64,
    /// Das letzte Bild wartet, bis das naechste sagt, wie lange es zu sehen ist
    wartet: Option<Paket>,
    misch: Mischer,
    fertig: bool,
    lang: bool,
}
impl Schreiber {
    /// `erstes`: Der Anfang, mit vollstaendigem Bild. Mit `ton` bekommt die Datei eine Tonspur, auch wenn es erst einmal still ist.
    /// `lang`: in Stuecken, die jedes fuer sich vollstaendig sind. Bricht etwas ab, bleibt alles bis dahin abspielbar.
    pub fn neu(erstes: &Auszug, ziel: &Path, fps: u32, kbit: u32, ton: bool, lang: bool) -> Erg<Self> {
        let von = erstes.bild.first().ok_or("Es ist noch nichts aufgenommen.")?.zeit;
        if let Some(o) = ziel.parent() {
            std::fs::create_dir_all(o).map_err(|e| format!("Ordner für Clips: {e}"))?;
        }
        // Erst unter anderem Namen, damit nie eine halbe Datei wie ein fertiger Clip aussieht
        let halb = ziel.with_extension("teil.mp4");
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
            let mut at = None;
            MFCreateAttributes(&mut at, 2).wo("Datei")?;
            let at = at.ok_or("Datei")?;
            at.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1).wo("Datei")?;
            at.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, if lang { &MFTranscodeContainerType_FMPEG4 } else { &MFTranscodeContainerType_MPEG4 }).wo("Datei")?;
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(&*halb), None, &at).wo("Datei anlegen")?;
            let art = h264(erstes.groesse.0, erstes.groesse.1, fps, kbit).wo("Format")?;
            if !erstes.kopf.is_empty() {
                art.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &erstes.kopf).wo("Format")?;
            }
            let video = w.AddStream(&art).wo("Videospur")?;
            w.SetInputMediaType(video, &art, None).wo("Videospur")?;
            let mut spur = None;
            if ton {
                let t = w.AddStream(&tonart(MFAudioFormat_AAC, 24_000)?).wo("Tonspur")?;
                w.SetInputMediaType(t, &tonart(MFAudioFormat_PCM, RATE * 4)?, None).wo("Tonspur")?;
                spur = Some(t);
            }
            w.BeginWriting().wo("Datei schreiben")?;
            Ok(Self { w, video, ton: spur, halb, ziel: ziel.into(), takt: SEKUNDE / fps as i64, von, bis: von, wartet: None, misch: Mischer::default(), fertig: false, lang })
        }
    }
    /// Haengt an. Ton wird nur bis `ton_bis` geschrieben, spaeterer wartet auf das naechste Mal.
    pub fn dazu(&mut self, a: &Auszug, ton_bis: i64) -> Erg<()> {
        // Ton von weit hinter dem letzten Bild kommt von nach dem Energiesparen: Bis dorthin wuerde alles mit Stille gefuellt
        let ende = a.bild.last().map_or(self.bis, |p| p.zeit) + LUECKE;
        for (i, s) in a.ton.iter().enumerate() {
            for s in s.iter().filter(|s| s.zeit < ende) {
                self.misch.dazu(i, je(s.zeit - self.von), &s.werte);
            }
        }
        // Bild und Ton abwechselnd, damit die Datei sich ohne Springen abspielen laesst
        for p in &a.bild {
            self.ton_schreiben(p.zeit.min(ton_bis))?;
            self.bild_schreiben(p.zeit)?;
            self.wartet = Some(p.clone());
            self.bis = p.zeit + self.takt;
        }
        self.ton_schreiben(ton_bis.min(self.bis))
    }
    /// In einer Datei aus Stuecken zaehlen nur die Dauern. Ginge ein ausgefallenes Bild nicht mit hinein, liefe der Ton davon.
    fn bild_schreiben(&mut self, bis: i64) -> Erg<()> {
        let Some(p) = self.wartet.take() else { return Ok(()) };
        unsafe { self.w.WriteSample(self.video, &probe(&p.daten, p.zeit - self.von, bis - p.zeit, p.voll)?).wo("Video schreiben") }
    }
    fn ton_schreiben(&mut self, bis: i64) -> Erg<()> {
        let Some(t) = self.ton else { return Ok(()) };
        // In Stuecken von einer Zehntelsekunde, am Schluss der Rest
        let block = RATE as i64 / 10;
        while je(bis - self.von) - self.misch.ab >= block || (self.fertig && je(bis - self.von) > self.misch.ab) {
            let n = block.min(je(bis - self.von) - self.misch.ab);
            let ab = self.misch.ab;
            let w = self.misch.nehmen(n as usize);
            let zeit = |n: i64| n * SEKUNDE / RATE as i64;
            unsafe { self.w.WriteSample(t, &probe(bytes(&w), zeit(ab), zeit(n), false)?).wo("Ton schreiben")? };
        }
        Ok(())
    }
    pub fn sekunden(&self) -> f32 {
        (self.bis - self.von) as f32 / SEKUNDE as f32
    }
    /// Auch nach einem Fehler: Bei langen Aufnahmen ist alles bis dahin zu gebrauchen
    pub fn schliessen(mut self) -> Zu {
        self.fertig = true;
        let rest = self.bild_schreiben(self.bis).and(self.ton_schreiben(self.bis));
        let gut = rest.and(unsafe { self.w.Finalize().wo("Datei abschließen") });
        Zu { sekunden: self.sekunden(), halb: self.halb, ziel: self.ziel, lang: self.lang, gut }
    }
}
/// Alles ist geschrieben, aber noch unter dem vorlaeufigen Namen
pub struct Zu {
    sekunden: f32,
    halb: PathBuf,
    ziel: PathBuf,
    lang: bool,
    gut: Erg<()>,
}
impl Zu {
    pub fn fertig(self) -> Erg<Clip> {
        // Geht das Umbauen einmal nicht, laesst sich auch die Datei in Stuecken abspielen, sobald sie abgeschlossen ist
        if !(self.lang && super::mp4::zusammensetzen(&self.halb).unwrap_or(false)) {
            self.gut?;
        }
        umziehen(&self.halb, &self.ziel).map_err(|e| format!("Der Clip ist fertig, ließ sich aber nicht umbenennen: {e}. Er heißt noch „{}“, beim nächsten Start holt Capture ihn zurück.", self.halb.file_name().unwrap_or_default().to_string_lossy()))?;
        Ok(Clip { sekunden: self.sekunden, bytes: std::fs::metadata(&self.ziel).map_or(0, |m| m.len()), pfad: self.ziel })
    }
}
/// Der Virenschutz haelt eine neue Datei gern einen Augenblick fest, deshalb zwei Sekunden lang immer wieder
pub fn umziehen(von: &Path, nach: &Path) -> std::io::Result<()> {
    for _ in 0..20 {
        if std::fs::rename(von, nach).is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::fs::rename(von, nach)
}
/// Ein Auszug, eine Datei
pub fn schreiben(a: &Auszug, ziel: &Path, fps: u32, kbit: u32, ton: bool) -> Erg<Clip> {
    ganz(
        Schreiber::neu(a, ziel, fps, kbit, ton, false).and_then(|mut s| {
            s.dazu(a, i64::MAX)?;
            Ok(s.schliessen())
        }),
        ziel,
    )
}
/// Eine Datei am Stueck gilt ganz oder gar nicht. Scheitert nur noch das Umbenennen, bleibt sie liegen, und `retten` holt sie.
pub fn ganz(r: Erg<Zu>, ziel: &Path) -> Erg<Clip> {
    match r.and_then(|z| z.gut.clone().map(|_| z)) {
        Ok(z) => z.fertig(),
        Err(e) => {
            let _ = std::fs::remove_file(ziel.with_extension("teil.mp4"));
            Err(e)
        }
    }
}
fn je(zeit: i64) -> i64 {
    (zeit as i128 * RATE as i128 / SEKUNDE as i128) as i64
}
fn bytes(w: &[i16]) -> &[u8] {
    // i16 ohne Luecken, Windows liest sie in derselben Reihenfolge
    unsafe { std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2) }
}
fn tonart(art: windows::core::GUID, je_sekunde: u32) -> Erg<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType().wo("Ton")?;
        (|| {
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &art)?;
            t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, je_sekunde)?;
            if art == MFAudioFormat_PCM {
                t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            }
            Ok(())
        })()
        .wo("Ton")?;
        Ok(t)
    }
}
fn probe(d: &[u8], zeit: i64, dauer: i64, voll: bool) -> Erg<IMFSample> {
    unsafe {
        let b = MFCreateMemoryBuffer(d.len() as u32).wo("Speicher")?;
        let mut z = std::ptr::null_mut();
        b.Lock(&mut z, None, None).wo("Speicher")?;
        std::ptr::copy_nonoverlapping(d.as_ptr(), z, d.len());
        b.Unlock().wo("Speicher")?;
        b.SetCurrentLength(d.len() as u32).wo("Speicher")?;
        let s = MFCreateSample().wo("Speicher")?;
        s.AddBuffer(&b).wo("Speicher")?;
        s.SetSampleTime(zeit).wo("Speicher")?;
        s.SetSampleDuration(dauer).wo("Speicher")?;
        if voll {
            s.SetUINT32(&MFSampleExtension_CleanPoint, 1).wo("Speicher")?;
        }
        Ok(s)
    }
}

/// Beide Spuren auf einer Zeitleiste. Wo nichts kam, bleibt es still.
#[derive(Default)]
struct Mischer {
    /// Erster Wert im Puffer, gezaehlt ab dem ersten Bild
    ab: i64,
    puffer: VecDeque<[i16; 2]>,
    dran: [Option<i64>; 2],
}
impl Mischer {
    fn dazu(&mut self, spur: usize, soll: i64, werte: &[i16]) {
        // Die Uhr zittert um einzelne Werte. Nahtlos anschliessen, solange es keine echte Luecke ist, sonst knackt es.
        let von = self.dran[spur].filter(|d| (d - soll).abs() < RATE as i64 / 50).unwrap_or(soll);
        for (i, w) in werte.chunks_exact(2).enumerate() {
            let Ok(p) = usize::try_from(von + i as i64 - self.ab) else { continue };
            if p >= self.puffer.len() {
                self.puffer.resize(p + 1, [0; 2]);
            }
            let z = &mut self.puffer[p];
            *z = [z[0].saturating_add(w[0]), z[1].saturating_add(w[1])];
        }
        self.dran[spur] = Some(von + werte.len() as i64 / 2);
    }
    fn nehmen(&mut self, n: usize) -> Vec<i16> {
        let da = n.min(self.puffer.len());
        let mut v: Vec<i16> = self.puffer.drain(..da).flatten().collect();
        v.resize(n * 2, 0);
        self.ab += n as i64;
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ton_liegt_an_seiner_stelle() {
        let w = |w: i16, n: usize| vec![w; n * 2];
        let mut m = Mischer::default();
        // 10 ms Ton, dann 14 Werte zu spaet gestempelt, dann eine Luecke von 100 ms
        m.dazu(0, 0, &w(5, 480));
        m.dazu(0, 494, &w(6, 480));
        m.dazu(1, 0, &w(1, 100));
        // Stueckweise abholen aendert nichts
        let mut v = m.nehmen(900);
        m.dazu(0, 5760, &w(7, 480));
        v.extend(m.nehmen(8700));
        assert_eq!(v.len(), 9600 * 2);
        assert_eq!((v[0], v[200], v[480 * 2], v[960 * 2]), (6, 5, 6, 0));
        assert_eq!((v[5760 * 2 - 1], v[5760 * 2]), (0, 7));
        // Was zu spaet kommt, faellt weg, statt alles zu verschieben
        m.dazu(1, 0, &w(9, 10));
        assert_eq!(m.nehmen(10), vec![0; 20]);
        // Zu laut wird gekappt, nicht umgeschlagen
        let mut l = Mischer::default();
        l.dazu(0, 0, &w(30000, 10));
        l.dazu(1, 0, &w(30000, 10));
        assert_eq!(l.nehmen(1), [i16::MAX; 2]);
    }
}
