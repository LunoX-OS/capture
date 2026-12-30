//! Die letzten Sekunden, fertig eingepackt. Weggeworfen wird immer bis zum naechsten vollstaendigen Bild, sonst waere der Anfang kaputt.

use super::SEKUNDE;
use std::collections::VecDeque;
use std::sync::Arc;

/// Fehlt zwischen zwei Bildern so viel, war der PC im Energiesparen
pub const LUECKE: i64 = 5 * SEKUNDE;

#[derive(Clone)]
pub struct Paket {
    pub zeit: i64,
    pub voll: bool,
    pub daten: Arc<[u8]>,
}
/// Ton: 48 kHz, 16 Bit, zwei Kanaele
#[derive(Clone)]
pub struct Stueck {
    pub zeit: i64,
    pub werte: Arc<[i16]>,
}
#[derive(Default)]
pub struct Ring {
    dauer: i64,
    bild: VecDeque<Paket>,
    ton: [VecDeque<Stueck>; 2],
    bytes: usize,
    /// Kopf des Videos (SPS und PPS) und Groesse
    pub kopf: Arc<[u8]>,
    pub groesse: (u32, u32),
    /// Zaehlt jeden Neuanfang: danach gehoert das Video in eine neue Datei
    pub stand: u32,
}
#[derive(Clone, Default)]
pub struct Auszug {
    pub bild: Vec<Paket>,
    pub ton: [Vec<Stueck>; 2],
    pub kopf: Arc<[u8]>,
    pub groesse: (u32, u32),
}

impl Ring {
    pub fn neu(sekunden: u32) -> Self {
        Self { dauer: sekunden as i64 * SEKUNDE, ..Default::default() }
    }
    /// Andere Groesse oder anderer Chip: was vorher war, passt nicht in dieselbe Datei
    pub fn von_vorn(&mut self, groesse: (u32, u32)) {
        self.bild.clear();
        self.bytes = 0;
        self.kopf = Arc::default();
        self.groesse = groesse;
        self.stand += 1;
    }
    pub fn bild_dazu(&mut self, p: Paket) {
        // Was vor der Luecke war, gehoert nicht in denselben Clip: Dort stuende das Bild stundenlang
        if self.bild.back().is_some_and(|b| p.zeit - b.zeit > LUECKE) {
            self.bild.clear();
            self.bytes = 0;
            self.stand += 1;
        }
        if self.bild.is_empty() && !p.voll {
            return;
        }
        let ab = p.zeit - self.dauer;
        self.bytes += p.daten.len();
        self.bild.push_back(p);
        // Den aeltesten Abschnitt erst weglegen, wenn der naechste allein lang genug zurueckreicht
        while let Some(n) = self.bild.iter().skip(1).position(|p| p.voll).map(|n| n + 1) {
            if self.bild[n].zeit > ab {
                break;
            }
            for p in self.bild.drain(..n) {
                self.bytes -= p.daten.len();
            }
        }
    }
    pub fn ton_dazu(&mut self, spur: usize, s: Stueck) {
        // Zwei Sekunden Luft, weil das Video bis zum vollstaendigen Bild davor zurueckreicht
        let ab = s.zeit - self.dauer - 2 * SEKUNDE;
        self.ton[spur].push_back(s);
        while self.ton[spur].front().is_some_and(|s| s.zeit < ab) {
            self.ton[spur].pop_front();
        }
    }
    pub fn fuellung(&self) -> (usize, f32) {
        let s = match (self.bild.front(), self.bild.back()) {
            (Some(a), Some(b)) => (b.zeit - a.zeit) as f32 / SEKUNDE as f32,
            _ => 0.0,
        };
        (self.bytes + self.ton.iter().flatten().map(|s| s.werte.len() * 2).sum::<usize>(), s)
    }
    /// Alles ab dem letzten vollstaendigen Bild vor `ab`. Kopiert nur Verweise.
    pub fn auszug(&self, ab: i64) -> Auszug {
        let n = self.bild.iter().rposition(|p| p.voll && p.zeit <= ab).unwrap_or(0);
        let bild: Vec<Paket> = self.bild.iter().skip(n).cloned().collect();
        let von = bild.first().map_or(0, |p| p.zeit);
        let ton = [0, 1].map(|i| self.ton[i].iter().filter(|s| s.zeit + SEKUNDE > von).cloned().collect());
        Auszug { bild, ton, kopf: self.kopf.clone(), groesse: self.groesse }
    }
    /// Nur was seit den genannten Zeiten dazukam, fuer Aufnahmen ohne Ende
    pub fn neues(&self, bild: i64, ton: [i64; 2]) -> Auszug {
        // Von hinten zaehlen: es sind immer nur wenige
        let n = self.bild.iter().rev().take_while(|p| p.zeit > bild).count();
        let bild = self.bild.iter().skip(self.bild.len() - n).cloned().collect();
        let ton = [0, 1].map(|i| {
            let n = self.ton[i].iter().rev().take_while(|s| s.zeit > ton[i]).count();
            self.ton[i].iter().skip(self.ton[i].len() - n).cloned().collect()
        });
        Auszug { bild, ton, kopf: self.kopf.clone(), groesse: self.groesse }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn paket(n: i64) -> Paket {
        Paket { zeit: n * SEKUNDE / 10, voll: n % 10 == 0, daten: vec![0u8; 100].into() }
    }
    #[test]
    fn haelt_die_zeit_und_beginnt_mit_vollem_bild() {
        let mut r = Ring::neu(5);
        for n in 3..200 {
            r.bild_dazu(paket(n));
        }
        let (b, s) = r.fuellung();
        assert!((5.0..6.1).contains(&s), "{s}");
        assert_eq!(b, r.bild.len() * 100);
        assert!(r.bild[0].voll);
        let a = r.auszug(199 * SEKUNDE / 10 - 2 * SEKUNDE);
        assert!(a.bild[0].voll && a.bild[0].zeit == 170 * SEKUNDE / 10);
        // Mehr verlangt als da ist: dann eben alles
        assert_eq!(r.auszug(0).bild.len(), r.bild.len());
    }
    #[test]
    fn nach_dem_energiesparen_von_vorn() {
        let mut r = Ring::neu(5);
        r.kopf = vec![1u8].into();
        for n in 0..25 {
            r.bild_dazu(paket(n));
        }
        // Eine Stunde spaeter, erst halbe Bilder, dann wieder ein volles
        for n in 36025..36045 {
            r.bild_dazu(paket(n));
        }
        let a = r.auszug(0);
        assert!(a.bild[0].voll && a.bild[0].zeit == 36030 * SEKUNDE / 10);
        assert_eq!((a.bild.len(), r.bytes, r.stand, r.kopf.len()), (15, 1500, 1, 1));
        // Ein kurzer Haenger ist keine Luecke
        r.bild_dazu(paket(36080));
        assert_eq!((r.bild.len(), r.stand), (16, 1));
    }
    #[test]
    fn ohne_volles_bild_kein_anfang() {
        let mut r = Ring::neu(5);
        r.bild_dazu(paket(1));
        assert_eq!(r.auszug(0).bild.len(), 0);
    }
}
