//! Leises Klicken: zwei kurze, selbst gerechnete Toene. Ohne Lautstaerke passiert nichts.

use std::sync::OnceLock;
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

#[derive(Clone, Copy, PartialEq)]
pub enum Ton {
    /// Knopf oder Schalter
    Klack,
    /// Eine Raste am Drehregler
    Raste,
}
const STUFEN: usize = 10;
const RATE: u32 = 44_100;

/// WAV im Speicher. Der Klang bleibt bis zum Programmende liegen, Windows spielt ihn im Hintergrund ab.
fn wav(ton: Ton, laut: f32) -> Vec<u8> {
    let (dauer, hoch, tief, ab) = if ton == Ton::Klack { (0.030, 2100.0, 420.0, 260.0) } else { (0.012, 3200.0, 900.0, 620.0) };
    let mut zufall = 0x2545_f491u32;
    datei(dauer, |t| {
        zufall ^= zufall << 13;
        zufall ^= zufall >> 17;
        zufall ^= zufall << 5;
        let rauschen = zufall as f32 / u32::MAX as f32 * 2.0 - 1.0;
        let w = std::f32::consts::TAU * t;
        ((w * hoch).sin() * 0.5 * (-t * ab * 1.6).exp() + (w * tief).sin() * 0.6 * (-t * ab).exp() + rauschen * 0.35 * (-t * ab * 3.0).exp()) * laut
    })
}
/// Zwei weiche Glockentoene, wenn der Timer um ist
pub fn glocke() {
    static TON: OnceLock<Vec<u8>> = OnceLock::new();
    let b = TON.get_or_init(|| {
        datei(1.9, |t| {
            let schlag = |ab: f32, f: f32| {
                let t = t - ab;
                if t < 0.0 { 0.0 } else { let w = std::f32::consts::TAU * f * t; (w.sin() + 0.35 * (w * 2.0).sin() * (-t * 4.0).exp()) * (-t * 3.4).exp() * (t * 200.0).min(1.0) }
            };
            (schlag(0.0, 659.3) + schlag(0.28, 880.0)) * 0.34
        })
    });
    // SAFETY: Der Speicher liegt in einem `static` und wird nie wieder veraendert.
    unsafe {
        let _ = PlaySoundW(PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}
fn datei(dauer: f32, mut welle: impl FnMut(f32) -> f32) -> Vec<u8> {
    let n = (RATE as f32 * dauer) as u32;
    let mut b = Vec::with_capacity(44 + n as usize * 2);
    b.extend(b"RIFF");
    b.extend((36 + n * 2).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 1, 0]);
    b.extend(RATE.to_le_bytes());
    b.extend((RATE * 2).to_le_bytes());
    b.extend([2, 0, 16, 0]);
    b.extend(b"data");
    b.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let x = welle(i as f32 / RATE as f32);
        // Weich anfangen und enden, sonst knackt es
        let huelle = (i as f32 / 20.0).min(1.0) * ((n - i) as f32 / 60.0).min(1.0);
        b.extend(((x * huelle * 20_000.0).clamp(-32_000.0, 32_000.0) as i16).to_le_bytes());
    }
    b
}
/// `laut` von 0 bis 100
pub fn spielen(ton: Ton, laut: f32) -> bool {
    static TOENE: OnceLock<Vec<[Vec<u8>; 2]>> = OnceLock::new();
    let stufe = (laut / 100.0 * STUFEN as f32).ceil() as usize;
    if stufe == 0 {
        return false;
    }
    let toene = TOENE.get_or_init(|| (1..=STUFEN).map(|s| { let l = (s as f32 / STUFEN as f32).powi(2); [wav(Ton::Klack, l), wav(Ton::Raste, l * 0.6)] }).collect());
    let b = &toene[stufe.min(STUFEN) - 1][ton as usize];
    // SAFETY: Der Speicher liegt in einem `static` und wird nie wieder veraendert.
    unsafe {
        PlaySoundW(PCWSTR(b.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT).as_bool()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Braucht einen Lautsprecher, deshalb nur von Hand: cargo test -- --ignored
    #[test]
    #[ignore]
    fn windows_nimmt_den_ton_an() {
        assert!(spielen(Ton::Klack, 1.0) && !spielen(Ton::Klack, 0.0));
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
    #[test]
    fn wav_ist_vollstaendig_und_nie_zu_laut() {
        for t in [Ton::Klack, Ton::Raste] {
            let b = wav(t, 1.0);
            assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize + 8, b.len());
            assert_eq!(u32::from_le_bytes(b[40..44].try_into().unwrap()) as usize + 44, b.len());
            assert!(b[44..].chunks_exact(2).any(|x| i16::from_le_bytes([x[0], x[1]]).abs() > 2000));
        }
    }
}
