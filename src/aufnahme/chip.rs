//! Der Video-Chip der Grafikkarte (NVENC, AMF, Quick Sync) ueber Windows. Er rechnet neben dem Spiel, nicht mit ihm.

use super::{Erg, Wo};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use windows::core::{Interface, GUID};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Variant::VARIANT;

/// NVIDIA gibt normalen Karten nur wenige Plaetze zugleich. Discord belegt mit Clips und Uebertragung zeitweise alle.
pub const BELEGT: &str = "Video-Chip belegt, oft durch Discord.";

pub struct Chip {
    mft: IMFTransform,
    ereignisse: IMFMediaEventGenerator,
    bedarf: u32,
    pub name: String,
}
pub struct Fertig {
    pub zeit: i64,
    pub voll: bool,
    pub daten: Arc<[u8]>,
}

pub fn paar(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}
/// H.264 im Farbraum, den Handy, Discord und TikTok erwarten
pub fn h264(b: u32, h: u32, fps: u32, kbit: u32) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_H264)?;
        t.SetUINT32(&MF_MT_AVG_BITRATE, kbit * 1_000)?;
        t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
        rahmen(&t, b, h, fps)?;
        Ok(t)
    }
}
fn rahmen(t: &IMFMediaType, b: u32, h: u32, fps: u32) -> windows::core::Result<()> {
    unsafe {
        t.SetUINT64(&MF_MT_FRAME_SIZE, paar(b, h))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, paar(fps, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, paar(1, 1))?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)
    }
}
pub fn nv12(b: u32, h: u32, fps: u32) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
        rahmen(&t, b, h, fps)?;
        Ok(t)
    }
}

impl Chip {
    pub fn neu(manager: &IMFDXGIDeviceManager, b: u32, h: u32, fps: u32, kbit: u32) -> Erg<Self> {
        let mut letzter = "Diese Grafikkarte hat keinen Video-Chip, den Windows kennt.".to_string();
        for a in alle()? {
            let name = unsafe { text(&a, &MFT_FRIENDLY_NAME_Attribute) };
            // Rechner mit zwei Grafikkarten: der Chip der anderen lehnt ab, dann der naechste
            match einrichten(&a, manager, b, h, fps, kbit) {
                Ok((mft, ereignisse)) => return Ok(Self { mft, ereignisse, bedarf: 0, name }),
                Err(e) => {
                    if letzter != BELEGT {
                        letzter = if e == BELEGT { e } else { format!("{name}: {e}") };
                    }
                    let _ = unsafe { a.ShutdownObject() };
                }
            }
        }
        Err(letzter)
    }
    /// Nimmt der Chip gerade ein Bild?
    pub fn frei(&self) -> bool {
        self.bedarf > 0
    }
    pub fn geben(&mut self, s: &IMFSample) -> Erg<()> {
        self.bedarf -= 1;
        unsafe { self.mft.ProcessInput(0, s, 0).wo("Bild an den Video-Chip") }
    }
    /// Was inzwischen fertig ist. Wartet nicht.
    pub fn holen(&mut self, mut f: impl FnMut(Fertig)) -> Erg<()> {
        unsafe {
            loop {
                let e = match self.ereignisse.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    Ok(e) => e,
                    Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => return Ok(()),
                    Err(e) => return Err(e).wo("Video-Chip"),
                };
                let art = MF_EVENT_TYPE(e.GetType().wo("Video-Chip")? as i32);
                if art == METransformNeedInput {
                    self.bedarf += 1;
                } else if art == METransformHaveOutput {
                    if let Some(p) = self.eins()? {
                        f(p);
                    }
                }
            }
        }
    }
    unsafe fn eins(&mut self) -> Erg<Option<Fertig>> {
        unsafe {
            let mut a = MFT_OUTPUT_DATA_BUFFER::default();
            let mut lage = 0;
            let r = self.mft.ProcessOutput(0, std::slice::from_mut(&mut a), &mut lage);
            let probe = ManuallyDrop::take(&mut a.pSample);
            drop(ManuallyDrop::take(&mut a.pEvents));
            if let Err(e) = r {
                if e.code() == MF_E_TRANSFORM_STREAM_CHANGE {
                    let t = self.mft.GetOutputAvailableType(0, 0).wo("Video-Chip, neues Format")?;
                    self.mft.SetOutputType(0, &t, 0).wo("Video-Chip, neues Format")?;
                    return Ok(None);
                }
                return Err(e).wo("Video vom Chip");
            }
            let Some(s) = probe else { return Ok(None) };
            let zeit = s.GetSampleTime().wo("Zeit des Bildes")?;
            let voll = s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) != 0;
            let p = s.ConvertToContiguousBuffer().wo("Video lesen")?;
            let (mut z, mut n) = (std::ptr::null_mut(), 0);
            p.Lock(&mut z, None, Some(&mut n)).wo("Video lesen")?;
            let daten: Arc<[u8]> = std::slice::from_raw_parts(z, n as usize).into();
            let _ = p.Unlock();
            Ok(Some(Fertig { zeit, voll, daten }))
        }
    }
    /// Es kommt nichts mehr: wartet, bis der Chip alles herausgegeben hat
    pub fn leeren(&mut self, mut f: impl FnMut(Fertig)) -> Erg<()> {
        unsafe {
            self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0).wo("Video-Chip")?;
            self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_DRAIN, 0).wo("Video-Chip")?;
            let seit = std::time::Instant::now();
            while seit.elapsed().as_secs() < 10 {
                match self.ereignisse.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    #[allow(non_upper_case_globals)]
                    Ok(e) => match MF_EVENT_TYPE(e.GetType().wo("Video-Chip")? as i32) {
                        METransformDrainComplete => return Ok(()),
                        METransformHaveOutput => {
                            if let Some(p) = self.eins()? {
                                f(p);
                            }
                        }
                        _ => {}
                    },
                    Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => std::thread::sleep(std::time::Duration::from_millis(1)),
                    Err(e) => return Err(e).wo("Video-Chip"),
                }
            }
            Err("Der Video-Chip antwortet nicht mehr.".into())
        }
    }
    pub fn kopf(&self) -> Arc<[u8]> {
        unsafe {
            let Ok(t) = self.mft.GetOutputCurrentType(0) else { return Arc::default() };
            let n = t.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).unwrap_or(0);
            let mut v = vec![0u8; n as usize];
            match t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut v, None) {
                Ok(()) => v.into(),
                Err(_) => Arc::default(),
            }
        }
    }
}
impl Drop for Chip {
    fn drop(&mut self) {
        unsafe {
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_COMMAND_FLUSH, 0);
            let _ = self.mft.ProcessMessage(MFT_MESSAGE_NOTIFY_END_STREAMING, 0);
            if let Ok(s) = self.mft.cast::<IMFShutdown>() {
                let _ = s.Shutdown();
            }
        }
    }
}

fn alle() -> Erg<Vec<IMFActivate>> {
    unsafe {
        let art = |sub| MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: sub };
        let (mut z, mut n) = (std::ptr::null_mut::<Option<IMFActivate>>(), 0);
        MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER, Some(&art(MFVideoFormat_NV12)), Some(&art(MFVideoFormat_H264)), &mut z, &mut n).wo("Video-Chips suchen")?;
        let l = (0..n as usize).filter_map(|i| std::ptr::read(z.add(i))).collect();
        CoTaskMemFree(Some(z as *const _));
        Ok(l)
    }
}
unsafe fn text(a: &IMFActivate, g: &GUID) -> String {
    unsafe {
        let n = a.GetStringLength(g).unwrap_or(0) as usize;
        let mut b = vec![0u16; n + 1];
        let _ = a.GetString(g, &mut b, None);
        String::from_utf16_lossy(&b[..n])
    }
}
fn einrichten(a: &IMFActivate, manager: &IMFDXGIDeviceManager, b: u32, h: u32, fps: u32, kbit: u32) -> Erg<(IMFTransform, IMFMediaEventGenerator)> {
    unsafe {
        let mft: IMFTransform = a.ActivateObject().wo("öffnen")?;
        let at = mft.GetAttributes().wo("Eigenschaften")?;
        at.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1).wo("freischalten")?;
        mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, manager.as_raw() as usize).wo("Grafikkarte verbinden")?;
        if let Ok(c) = mft.cast::<ICodecAPI>() {
            // Was ein Chip nicht kennt, laesst er weg
            let setz = |g: &GUID, v: VARIANT| {
                let _ = c.SetValue(g, &v);
            };
            setz(&CODECAPI_AVEncCommonRateControlMode, VARIANT::from(eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32));
            setz(&CODECAPI_AVEncCommonMeanBitRate, VARIANT::from(kbit * 1_000));
            setz(&CODECAPI_AVEncCommonMaxBitRate, VARIANT::from(kbit * 1_500));
            // Jede Sekunde ein vollstaendiges Bild: dort darf ein Clip beginnen
            setz(&CODECAPI_AVEncMPVGOPSize, VARIANT::from(fps));
            setz(&CODECAPI_AVEncMPVDefaultBPictureCount, VARIANT::from(0u32));
        }
        match mft.SetOutputType(0, &h264(b, h, fps, kbit).wo("Format")?, 0) {
            // So meldet es Windows, wenn kein Platz mehr frei ist
            Err(e) if e.code() == MF_E_UNSUPPORTED_D3D_TYPE => return Err(BELEGT.into()),
            r => r.wo("Format H.264")?,
        }
        mft.SetInputType(0, &nv12(b, h, fps).wo("Format")?, 0).wo("Format NV12")?;
        let e: IMFMediaEventGenerator = mft.cast().wo("Ereignisse")?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0).wo("starten")?;
        mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0).wo("starten")?;
        Ok((mft, e))
    }
}
