//! Ton: nur das Spiel, alles aus den Lautsprechern oder das Mikrofon. 48 kHz, 16 Bit, zwei Kanaele.
//! Ist es still, schickt Windows nichts. Die Zeit an jedem Stueck haelt den Ton trotzdem beim Bild.

use super::ring::Stueck;
use super::{jetzt, Erg, Gemeinsam, Ton, Wo, SEKUNDE};
use std::mem::ManuallyDrop;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::core::{implement, Interface, IUnknown, Ref, HRESULT};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, BLOB, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

pub const RATE: u32 = 48_000;

fn format() -> WAVEFORMATEX {
    WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 }
}
struct Griff(HANDLE);
impl Drop for Griff {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn signal() -> Erg<Griff> {
    unsafe { CreateEventW(None, false, false, None) }.map(Griff).wo("Ton")
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Da(HANDLE);
impl IActivateAudioInterfaceCompletionHandler_Impl for Da_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> windows::core::Result<()> {
        unsafe { SetEvent(self.0) }
    }
}
/// Mischpulte wie Voicemeeter spielen alles ein zweites Mal ab. Bei „alles“ bleibt ihr Ausgang weg, sonst hallt es.
fn mischpult() -> u32 {
    const NAMEN: [&str; 3] = ["voicemeeter", "steelseriessonar", "wavelink"];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return std::process::id() };
        let s = Griff(s);
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut da = Process32FirstW(s.0, &mut p).is_ok();
        while da {
            let n = String::from_utf16_lossy(&p.szExeFile).to_lowercase();
            if NAMEN.iter().any(|x| n.starts_with(x)) {
                return p.th32ProcessID;
            }
            da = Process32NextW(s.0, &mut p).is_ok();
        }
        std::process::id()
    }
}
/// Nur ein Programm oder alles ausser einem, ab Windows 10 2004. Kommt vor dem Lautsprecher an, also ohne dessen Verzoegerung.
fn vom_programm(pid: u32, nur: bool) -> Erg<IAudioClient> {
    unsafe {
        let mut p = AUDIOCLIENT_ACTIVATION_PARAMS {
            ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
            Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 { ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: if nur { PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE } else { PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE } } },
        };
        // Zeigt auf `p`, deshalb darf niemand es freigeben
        let w = ManuallyDrop::new(PROPVARIANT {
            Anonymous: PROPVARIANT_0 {
                Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 { vt: VT_BLOB, Anonymous: PROPVARIANT_0_0_0 { blob: BLOB { cbSize: size_of_val(&p) as u32, pBlobData: &mut p as *mut _ as *mut u8 } }, ..Default::default() }),
            },
        });
        let s = signal()?;
        let da: IActivateAudioInterfaceCompletionHandler = Da(s.0).into();
        let o = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*w), &da).wo("Ton des Spiels")?;
        // Ohne Antwort bliebe `p` in fremder Hand: lieber warten
        WaitForSingleObject(s.0, u32::MAX);
        let (mut r, mut c): (HRESULT, Option<IUnknown>) = (HRESULT(0), None);
        o.GetActivateResult(&mut r, &mut c).wo("Ton des Spiels")?;
        r.ok().wo("Ton des Spiels")?;
        c.ok_or("Ton des Spiels")?.cast().wo("Ton des Spiels")
    }
}
fn geraet(mikro: bool) -> Erg<(IAudioClient, String)> {
    unsafe {
        let l: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).wo("Tongeräte")?;
        let g = l.GetDefaultAudioEndpoint(if mikro { eCapture } else { eRender }, eConsole).wo("Tongerät")?;
        let id = g.GetId().wo("Tongerät")?;
        let name = id.to_string().unwrap_or_default();
        windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as *const _));
        Ok((g.Activate(CLSCTX_ALL, None).wo("Tongerät")?, name))
    }
}

pub fn laufen(g: &Gemeinsam, spur: usize, ton: Ton) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    while !g.stopp.load(Relaxed) {
        // Kopfhoerer abgezogen, anderes Geraet gewaehlt: neu verbinden
        let _ = hoeren(g, spur, ton);
        for _ in 0..10 {
            if g.stopp.load(Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
fn hoeren(g: &Gemeinsam, spur: usize, ton: Ton) -> Erg<()> {
    unsafe {
        let mikro = spur == 1;
        let (c, id) = match ton {
            Ton::Programm(p) => (vom_programm(p, true)?, String::new()),
            _ if !mikro => match vom_programm(mischpult(), false) {
                Ok(c) => (c, String::new()),
                Err(_) => geraet(false)?,
            },
            _ => geraet(mikro)?,
        };
        let art = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if mikro { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, art, SEKUNDE / 5, 0, &format(), None).wo("Ton einrichten")?;
        let s = signal()?;
        c.SetEventHandle(s.0).wo("Ton einrichten")?;
        let k: IAudioCaptureClient = c.GetService().wo("Ton einrichten")?;
        c.Start().wo("Ton starten")?;
        let mut geprueft = Instant::now();
        while !g.stopp.load(Relaxed) {
            WaitForSingleObject(s.0, 200);
            while k.GetNextPacketSize().wo("Ton")? > 0 {
                let (mut z, mut n, mut art, mut zeit) = (std::ptr::null_mut(), 0, 0, 0);
                k.GetBuffer(&mut z, &mut n, &mut art, None, Some(&mut zeit)).wo("Ton")?;
                if art & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && n > 0 {
                    let werte = std::slice::from_raw_parts(z as *const i16, n as usize * 2).into();
                    let zeit = if zeit == 0 || art & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 { jetzt() - n as i64 * SEKUNDE / RATE as i64 } else { zeit as i64 };
                    g.ring.lock().unwrap().ton_dazu(spur, Stueck { zeit, werte });
                }
                k.ReleaseBuffer(n).wo("Ton")?;
            }
            if !id.is_empty() && geprueft.elapsed().as_secs() >= 2 {
                geprueft = Instant::now();
                if geraet(mikro).is_ok_and(|(_, neu)| neu != id) {
                    break;
                }
            }
        }
        let _ = c.Stop();
        Ok(())
    }
}
