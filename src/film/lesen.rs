//! Eine Videodatei Bild fuer Bild oder als Ton. Entpackt wird auf der Grafikkarte.

use super::bauer::Flaeche;
use crate::aufnahme::bild::Karte;
use crate::aufnahme::ton::RATE;
use crate::aufnahme::{Erg, Wo, SEKUNDE};
use std::path::Path;
use windows::core::{Interface, GUID, HSTRING};
use windows::Win32::Graphics::Direct3D11::{ID3D11Texture2D, D3D11_BOX};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const TON: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const ENDE: u32 = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32;

fn eigenschaften(k: Option<&Karte>) -> Erg<IMFAttributes> {
    unsafe {
        let mut a = None;
        MFCreateAttributes(&mut a, 3).wo("Video öffnen")?;
        let a = a.ok_or("Video öffnen")?;
        if let Some(k) = k {
            a.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &k.manager).wo("Video öffnen")?;
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).wo("Video öffnen")?;
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1).wo("Video öffnen")?;
        }
        Ok(a)
    }
}
fn oeffnen(pfad: &Path, a: &IMFAttributes, spur: u32) -> Erg<IMFSourceReader> {
    unsafe {
        let l = MFCreateSourceReaderFromURL(&HSTRING::from(pfad), a).wo("Video öffnen")?;
        l.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false).wo("Video öffnen")?;
        l.SetStreamSelection(spur, true).wo("Video öffnen")?;
        Ok(l)
    }
}
fn springen(l: &IMFSourceReader, sekunden: f64) -> Erg<()> {
    let p = PROPVARIANT::from((sekunden.max(0.0) * SEKUNDE as f64) as i64);
    unsafe { l.SetCurrentPosition(&GUID::zeroed(), &p).wo("Im Video springen") }
}

pub struct Leser {
    l: IMFSourceReader,
    k: Karte,
    pub groesse: (u32, u32),
    pub fps: f64,
    pub dauer: f64,
    pub ton: bool,
    roh: Option<Flaeche>,
}
impl Leser {
    pub fn neu(k: &Karte, pfad: &Path) -> Erg<Self> {
        unsafe {
            let l = oeffnen(pfad, &eigenschaften(Some(k))?, VIDEO)?;
            let ton = l.GetNativeMediaType(TON, 0).is_ok();
            let t = MFCreateMediaType().wo("Video öffnen")?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).wo("Video öffnen")?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_ARGB32).wo("Video öffnen")?;
            // Sonst rechnet mancher Treiber auf 16 bis 235, und alles wirkt flau
            t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as u32).wo("Video öffnen")?;
            l.SetCurrentMediaType(VIDEO, None, &t).wo("Dieses Video lässt sich nicht entpacken")?;
            let jetzt = l.GetCurrentMediaType(VIDEO).wo("Video öffnen")?;
            let paar = |g: &GUID| jetzt.GetUINT64(g).map(|p| ((p >> 32) as u32, p as u32));
            let groesse = paar(&MF_MT_FRAME_SIZE).wo("Video öffnen")?;
            let fps = paar(&MF_MT_FRAME_RATE).ok().filter(|p| p.0 > 0 && p.1 > 0).map_or(60.0, |p| p.0 as f64 / p.1 as f64);
            let d = l.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).wo("Länge des Videos")?;
            let dauer = u64::try_from(&d).unwrap_or(0) as f64 / SEKUNDE as f64;
            Ok(Self { l, k: k.clone(), groesse, fps, dauer, ton, roh: None })
        }
    }
    /// Danach kommt zuerst das volle Bild davor
    pub fn zu(&self, sekunden: f64) -> Erg<()> {
        springen(&self.l, sekunden)
    }
    /// Das Bild, das `naechstes` zuletzt brachte
    pub fn zuletzt(&self) -> Option<&Flaeche> {
        self.roh.as_ref()
    }
    /// Das naechste Bild mit seiner Zeit. None: Ende
    pub fn naechstes(&mut self) -> Erg<Option<(f64, &Flaeche)>> {
        unsafe {
            loop {
                let (mut lage, mut zeit, mut s) = (0, 0, None);
                self.l.ReadSample(VIDEO, 0, None, Some(&mut lage), Some(&mut zeit), Some(&mut s)).wo("Video lesen")?;
                let Some(s) = s else {
                    if lage & ENDE != 0 {
                        return Ok(None);
                    }
                    continue;
                };
                let p: IMFDXGIBuffer = s.GetBufferByIndex(0).wo("Video lesen")?.cast().wo("Video lesen")?;
                let mut t = std::ptr::null_mut();
                p.GetResource(&ID3D11Texture2D::IID, &mut t).wo("Video lesen")?;
                let (t, n) = (ID3D11Texture2D::from_raw(t), p.GetSubresourceIndex().wo("Video lesen")?);
                let g = self.groesse;
                let ziel = Flaeche::passend(&mut self.roh, &self.k.dev, g, false)?;
                let k = D3D11_BOX { left: 0, top: 0, front: 0, right: g.0, bottom: g.1, back: 1 };
                self.k.ctx.CopySubresourceRegion(&ziel.t, 0, 0, 0, 0, &t, n, Some(&k));
                return Ok(self.roh.as_ref().map(|r| (zeit as f64 / SEKUNDE as f64, r)));
            }
        }
    }
}

/// Der Ton als 48 kHz, 16 Bit, zwei Kanaele
pub struct TonLeser(IMFSourceReader);
impl TonLeser {
    pub fn neu(pfad: &Path, ab: f64) -> Erg<Self> {
        unsafe {
            let l = oeffnen(pfad, &eigenschaften(None)?, TON)?;
            let t = MFCreateMediaType().wo("Ton öffnen")?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio).wo("Ton öffnen")?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM).wo("Ton öffnen")?;
            for (g, w) in [(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE), (&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16), (&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4), (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4)] {
                t.SetUINT32(g, w).wo("Ton öffnen")?;
            }
            l.SetCurrentMediaType(TON, None, &t).wo("Dieser Ton lässt sich nicht entpacken")?;
            springen(&l, ab)?;
            Ok(Self(l))
        }
    }
    /// Zeit in 100 ns und Werte. None: Ende
    pub fn naechstes(&mut self) -> Erg<Option<(i64, Vec<i16>)>> {
        unsafe {
            loop {
                let (mut lage, mut zeit, mut s) = (0, 0, None);
                self.0.ReadSample(TON, 0, None, Some(&mut lage), Some(&mut zeit), Some(&mut s)).wo("Ton lesen")?;
                let Some(s) = s else {
                    if lage & ENDE != 0 {
                        return Ok(None);
                    }
                    continue;
                };
                let p = s.ConvertToContiguousBuffer().wo("Ton lesen")?;
                let (mut z, mut n) = (std::ptr::null_mut(), 0);
                p.Lock(&mut z, None, Some(&mut n)).wo("Ton lesen")?;
                let v = std::slice::from_raw_parts(z, n as usize).chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
                let _ = p.Unlock();
                return Ok(Some((zeit, v)));
            }
        }
    }
}
