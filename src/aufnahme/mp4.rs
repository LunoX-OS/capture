//! Lange Aufnahmen entstehen in Stuecken, jedes fuer sich vollstaendig: Ein Absturz kostet nur den letzten Augenblick.
//! Hier wird daraus am Ende eine gewoehnliche MP4, die jedes Schnittprogramm oeffnet. Umkopiert wird dabei nichts: Hinten kommt
//! ein Verzeichnis (`moov`) fuer alles dazu, und vorn werden das alte und alle Stuecke zusammen ein einziges `mdat`.

use std::collections::BTreeMap;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Liest Zahlen der Reihe nach
struct Zeiger<'a>(&'a [u8]);
impl Zeiger<'_> {
    fn zahl(&mut self, n: usize) -> Option<u64> {
        let (z, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(z.iter().fold(0, |s, b| s << 8 | *b as u64))
    }
    fn wenn(&mut self, da: bool, n: usize) -> Option<Option<u64>> {
        if da { self.zahl(n).map(Some) } else { Some(None) }
    }
}
/// Was nebeneinander in `b` steckt: Art und Inhalt
fn kisten(mut b: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    std::iter::from_fn(move || {
        let g = Zeiger(b).zahl(4)? as usize;
        let k = (b.get(4..8)?, b.get(8..g)?);
        b = &b[g..];
        Some(k)
    })
}
fn finde<'a>(b: &'a [u8], art: &[u8; 4]) -> Option<&'a [u8]> {
    kisten(b).find(|k| k.0 == art).map(|k| k.1)
}
fn kiste(art: &[u8], inhalt: &[u8]) -> Vec<u8> {
    [&(inhalt.len() as u32 + 8).to_be_bytes()[..], art, inhalt].concat()
}

/// Ein Bild oder ein Stueck Ton
#[derive(Clone, Copy)]
struct Probe {
    dauer: u32,
    groesse: u32,
    voll: bool,
    versatz: u32,
}
#[derive(Default)]
struct Spur {
    proben: Vec<Probe>,
    /// Was am Stueck in der Datei liegt: ab wo und wie viele Proben
    gruppen: Vec<(u64, u32)>,
}
/// Was gilt, wenn bei einer Probe nichts dabeisteht: Dauer, Groesse, Merkmale. Je Spur.
type Vorgaben = BTreeMap<u32, [u64; 3]>;

/// Mehr Proben hat kein Stueck, es sind immer nur Sekunden. Steht dort mehr, ist die Zahl kaputt und wuerde den Speicher fuellen
const PROBEN_MAX: u32 = 1_000_000;

/// Liest ein `moof`, das bei `ab` liegt. None: nicht zu gebrauchen
fn stueck(moof: &[u8], ab: u64, ende: u64, vor: &Vorgaben) -> Option<Vec<(u32, Spur)>> {
    let (mut alle, mut rest) = (Vec::new(), PROBEN_MAX);
    for (_, traf) in kisten(moof).filter(|k| k.0 == b"traf") {
        let mut k = Zeiger(finde(traf, b"tfhd")?);
        let (art, id) = (k.zahl(4)?, k.zahl(4)? as u32);
        let v = vor.get(&id)?;
        let basis = k.wenn(art & 1 != 0, 8)?.unwrap_or(ab);
        k.wenn(art & 2 != 0, 4)?;
        let v = [k.wenn(art & 8 != 0, 4)?.unwrap_or(v[0]), k.wenn(art & 0x10 != 0, 4)?.unwrap_or(v[1]), k.wenn(art & 0x20 != 0, 4)?.unwrap_or(v[2])];
        let (mut s, mut wo) = (Spur::default(), basis);
        for (_, trun) in kisten(traf).filter(|k| k.0 == b"trun") {
            let mut t = Zeiger(trun);
            let (art, n) = (t.zahl(4)?, t.zahl(4)? as u32);
            rest = rest.checked_sub(n)?;
            if let Some(o) = t.wenn(art & 1 != 0, 4)? {
                wo = basis.checked_add_signed(o as u32 as i32 as i64)?;
            }
            let mut erstes = t.wenn(art & 4 != 0, 4)?;
            s.gruppen.push((wo, n));
            for _ in 0..n {
                let dauer = t.wenn(art & 0x100 != 0, 4)?.unwrap_or(v[0]) as u32;
                let groesse = t.wenn(art & 0x200 != 0, 4)?.unwrap_or(v[1]) as u32;
                let merkmale = t.wenn(art & 0x400 != 0, 4)?.or(erstes.take()).unwrap_or(v[2]);
                let versatz = t.wenn(art & 0x800 != 0, 4)?.unwrap_or(0) as u32;
                wo += groesse as u64;
                // Dieses Merkmal heisst: braucht ein anderes Bild davor
                s.proben.push(Probe { dauer, groesse, voll: merkmale & 0x10000 == 0, versatz });
            }
            if wo > ende {
                return None;
            }
        }
        alle.push((id, s));
    }
    Some(alle)
}

/// Eine Tabelle mit Zahlen zu 32 Bit, davor Fassung und Anzahl
fn tafel(art: &[u8; 4], fassung: u8, anzahl: usize, werte: impl IntoIterator<Item = u32>) -> Vec<u8> {
    let mut b = vec![fassung, 0, 0, 0];
    b.extend((anzahl as u32).to_be_bytes());
    b.extend(werte.into_iter().flat_map(u32::to_be_bytes));
    kiste(art, &b)
}
/// Gleiche hintereinander stehen nur einmal da: Anzahl und Wert
fn laeufe(art: &[u8; 4], fassung: u8, werte: impl Iterator<Item = u32>) -> Vec<u8> {
    let mut v: Vec<[u32; 2]> = Vec::new();
    for w in werte {
        match v.last_mut() {
            Some(l) if l[1] == w => l[0] += 1,
            _ => v.push([1, w]),
        }
    }
    tafel(art, fassung, v.len(), v.into_iter().flatten())
}
impl Spur {
    fn dauer(&self) -> u64 {
        self.proben.iter().map(|p| p.dauer as u64).sum()
    }
    fn tabellen(&self) -> Vec<u8> {
        let p = &self.proben;
        let mut b = laeufe(b"stts", 0, p.iter().map(|p| p.dauer));
        if p.iter().any(|p| p.versatz != 0) {
            b.extend(laeufe(b"ctts", 1, p.iter().map(|p| p.versatz)));
        }
        if p.iter().any(|p| !p.voll) {
            let voll: Vec<u32> = (1..).zip(p).filter(|(_, p)| p.voll).map(|(i, _)| i).collect();
            b.extend(tafel(b"stss", 0, voll.len(), voll));
        }
        let mut je: Vec<[u32; 3]> = Vec::new();
        for (i, (_, n)) in (1..).zip(&self.gruppen) {
            if je.last().is_none_or(|l| l[1] != *n) {
                je.push([i, *n, 1]);
            }
        }
        b.extend(tafel(b"stsc", 0, je.len(), je.into_iter().flatten()));
        // Hier steht vor der Anzahl noch die gemeinsame Groesse, 0 heisst: jede hat ihre eigene
        b.extend(tafel(b"stsz", 0, 0, std::iter::once(p.len() as u32).chain(p.iter().map(|p| p.groesse))));
        b.extend(tafel(b"co64", 0, self.gruppen.len(), self.gruppen.iter().flat_map(|(o, _)| [(o >> 32) as u32, *o as u32])));
        b
    }
}
/// `bei`: wo die Dauer in Fassung 0 steht. Fassung 1 hat davor zwei Zeiten mit 64 statt 32 Bit.
fn mit_dauer(k: &[u8], bei: usize, dauer: u64) -> Vec<u8> {
    let mut k = k.to_vec();
    let (ab, n) = if k.first() == Some(&1) { (bei + 8, 8) } else { (bei, 4) };
    if let Some(z) = k.get_mut(ab..ab + n) {
        z.copy_from_slice(&dauer.to_be_bytes()[8 - n..]);
    }
    k
}
/// Einheiten je Sekunde aus `mvhd` oder `mdhd`
fn takt(k: &[u8]) -> Option<u64> {
    Zeiger(k.get(if *k.first()? == 1 { 20 } else { 12 }..)?).zahl(4).filter(|t| *t > 0)
}
/// Baut eine Spur nach. Alles bleibt, nur Dauer und Tabellen sind neu.
/// `tiefe`: 0 in `trak`, 1 in `mdia`, 2 in `minf`. Tiefer geht es nie, auch wenn eine kaputte Datei das behauptet
fn spur_neu(b: &[u8], s: &Spur, dauer: u64, tiefe: usize) -> Vec<u8> {
    kisten(b)
        .flat_map(|(art, k)| {
            let neu = match art {
                b"mdia" if tiefe == 0 => spur_neu(k, s, dauer, 1),
                b"minf" if tiefe == 1 => spur_neu(k, s, dauer, 2),
                b"tkhd" => mit_dauer(k, 20, dauer),
                b"mdhd" => mit_dauer(k, 16, s.dauer()),
                b"stbl" => [kiste(b"stsd", finde(k, b"stsd").unwrap_or_default()), s.tabellen()].concat(),
                _ => k.to_vec(),
            };
            kiste(art, &neu)
        })
        .collect()
}
fn spur_id(trak: &[u8]) -> Option<u32> {
    let k = finde(trak, b"tkhd")?;
    Some(Zeiger(k.get(if *k.first()? == 1 { 20 } else { 12 }..)?).zahl(4)? as u32)
}
fn verzeichnis(alt: &[u8], spuren: &BTreeMap<u32, Spur>) -> Option<Vec<u8>> {
    let kopf = finde(alt, b"mvhd")?;
    let film = takt(kopf)?;
    let (mut laengste, mut rest) = (0, Vec::new());
    for (art, k) in kisten(alt) {
        match art {
            b"mvhd" | b"mvex" => {}
            b"trak" => {
                // Eine Spur ohne Inhalt faellt weg
                let Some(s) = spuren.get(&spur_id(k)?).filter(|s| !s.proben.is_empty()) else { continue };
                let d = (s.dauer() as u128 * film as u128 / takt(finde(finde(k, b"mdia")?, b"mdhd")?)? as u128) as u64;
                laengste = d.max(laengste);
                rest.extend(kiste(art, &spur_neu(k, s, d, 0)));
            }
            _ => rest.extend(kiste(art, k)),
        }
    }
    Some(kiste(b"moov", &[kiste(b"mvhd", &mit_dauer(kopf, 16, laengste)), rest].concat()))
}

trait Platte: Read + Write + Seek {
    fn kuerzen(&mut self, n: u64) -> Result<()>;
    /// Kehrt erst zurueck, wenn alles wirklich auf der Platte steht
    fn sichern(&mut self) -> Result<()>;
}
impl Platte for std::fs::File {
    fn kuerzen(&mut self, n: u64) -> Result<()> {
        self.set_len(n)
    }
    fn sichern(&mut self) -> Result<()> {
        self.sync_data()
    }
}
/// true: Die Datei ist jetzt eine gewoehnliche MP4 mit allem, was ganz geschrieben wurde. false: Es ist nichts Brauchbares darin.
fn umbauen(d: &mut impl Platte) -> Result<bool> {
    let laenge = d.seek(SeekFrom::End(0))?;
    let mut ab = 0u64;
    let mut alt: Option<(u64, Vec<u8>)> = None;
    let mut offen: Option<(u64, Vec<u8>)> = None;
    let (mut vor, mut spuren, mut ende, mut inhalt) = (Vorgaben::new(), BTreeMap::<u32, Spur>::new(), 0, false);
    while ab + 16 <= laenge {
        let mut k = [0u8; 16];
        d.seek(SeekFrom::Start(ab))?;
        d.read_exact(&mut k)?;
        let zahl = |b: &[u8]| Zeiger(b).zahl(b.len()).unwrap_or(0);
        // Eine 1 heisst: Die Groesse steht mit 64 Bit dahinter
        let g = if zahl(&k[..4]) == 1 { zahl(&k[8..]) } else { zahl(&k[..4]) };
        // Nach einem Stromausfall koennen hinten Nullen stehen
        if g < 8 || ab.checked_add(g).is_none_or(|e| e > laenge) {
            break;
        }
        let art = &k[4..8];
        let mut lesen = || -> Result<Vec<u8>> {
            let mut b = vec![0; g as usize - 8];
            d.seek(SeekFrom::Start(ab + 8))?;
            d.read_exact(&mut b)?;
            Ok(b)
        };
        let klein = g < 100_000_000;
        match art {
            b"moov" if klein && alt.is_none() => {
                let b = lesen()?;
                for (_, t) in kisten(finde(&b, b"mvex").unwrap_or_default()).filter(|k| k.0 == b"trex") {
                    let mut t = Zeiger(t.get(4..).unwrap_or_default());
                    let mut z = || t.zahl(4).unwrap_or(0);
                    let id = z() as u32;
                    z();
                    vor.insert(id, [z(), z(), z()]);
                }
                alt = Some((ab, b));
            }
            b"moof" if klein => offen = Some((ab, lesen()?)),
            b"mdat" => {
                inhalt = true;
                if let Some((wo, moof)) = offen.take() {
                    let Some(neu) = stueck(&moof, wo, ab + g, &vor) else { break };
                    for (id, s) in neu {
                        let z = spuren.entry(id).or_default();
                        z.proben.extend(s.proben);
                        z.gruppen.extend(s.gruppen);
                    }
                    ende = ab + g;
                }
            }
            _ => {}
        }
        ab += g;
    }
    let Some((wo, alt)) = alt else { return Ok(false) };
    if ende == 0 {
        // Schon umgebaut oder von Anfang an gewoehnlich
        return Ok(inhalt && ab == laenge);
    }
    let neu = verzeichnis(&alt, &spuren).ok_or(Error::from(ErrorKind::InvalidData))?;
    // Bis zum letzten Schritt gilt noch das alte Verzeichnis. Geht hier etwas schief, laesst es sich noch einmal versuchen.
    d.kuerzen(ende)?;
    d.seek(SeekFrom::Start(ende))?;
    d.write_all(&neu)?;
    // Sonst koennte bei einem Stromausfall vorn schon das neue gelten, das hinten noch fehlt
    d.sichern()?;
    d.seek(SeekFrom::Start(wo))?;
    d.write_all(&[&1u32.to_be_bytes()[..], b"mdat", &(ende - wo).to_be_bytes()].concat())?;
    Ok(true)
}
/// Macht aus den Stuecken eine gewoehnliche MP4. Schreibt gerade noch jemand hinein, ist das ein Fehler.
pub fn zusammensetzen(p: &Path) -> Result<bool> {
    use std::os::windows::fs::OpenOptionsExt;
    let mut d = std::fs::OpenOptions::new().read(true).write(true).share_mode(1).open(p)?;
    umbauen(&mut d)
}
/// Was nach einem Absturz oder Stromausfall liegen blieb, bekommt wieder einen richtigen Namen: „… (gerettet).mp4“.
/// Laesst sich nichts retten, heisst es danach „… .kaputt“, damit davon nur einmal die Rede ist. Geloescht wird nichts.
pub fn retten(ordner: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut gerettet, mut kaputt) = (Vec::new(), Vec::new());
    for p in std::fs::read_dir(ordner).into_iter().flatten().flatten().map(|e| e.path()) {
        let Some(name) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".teil.mp4")) else { continue };
        let Ok(gut) = zusammensetzen(&p) else { continue };
        let (zusatz, liste) = if gut { (" (gerettet).mp4", &mut gerettet) } else { (".kaputt", &mut kaputt) };
        let ziel = (1..).map(|n| ordner.join(if n == 1 { format!("{name}{zusatz}") } else { format!("{name} {n}{zusatz}") })).find(|z| !z.exists()).unwrap();
        if std::fs::rename(&p, &ziel).is_ok() {
            liste.push(ziel);
        }
    }
    (gerettet, kaputt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn zahlen(z: &[u32]) -> Vec<u8> {
        z.iter().flat_map(|z| z.to_be_bytes()).collect()
    }
    /// Kopf und zwei Stuecke mit je einem vollen und einem halben Bild, so wie Windows sie schreibt
    fn datei() -> Vec<u8> {
        let stbl = kiste(b"stbl", &[kiste(b"stsd", b"format"), kiste(b"stts", &zahlen(&[0, 0]))].concat());
        let mdia = kiste(b"mdia", &[kiste(b"mdhd", &zahlen(&[0, 0, 0, 60, 0, 0])), kiste(b"minf", &stbl)].concat());
        let trak = kiste(b"trak", &[kiste(b"tkhd", &zahlen(&[0, 0, 0, 1, 0, 0])), mdia].concat());
        let mvhd = kiste(b"mvhd", &[&[1, 0, 0, 0][..], &[0; 16], &zahlen(&[600, 0, 0])].concat());
        let mvex = kiste(b"mvex", &kiste(b"trex", &zahlen(&[0, 1, 1, 1, 0, 0x10000])));
        let mut d = [kiste(b"ftyp", b"mp42mp42"), kiste(b"moov", &[mvhd, trak, mvex].concat())].concat();
        for n in [5u32, 9] {
            // Kopf von `moof` und `traf`, dann `tfhd`, `trun` und der Kopf von `mdat`
            let inhalt = d.len() as u32 + 8 + 8 + 24 + 36 + 8;
            let tfhd = kiste(b"tfhd", &zahlen(&[1, 1, 0, inhalt]));
            let trun = kiste(b"trun", &zahlen(&[0x601, 2, 0, n, 0, 3, 0x10000]));
            d.extend(kiste(b"moof", &kiste(b"traf", &[tfhd, trun].concat())));
            assert_eq!(d.len() as u32 + 8, inhalt);
            d.extend(kiste(b"mdat", &vec![n as u8; n as usize + 3]));
        }
        d
    }
    impl Platte for Cursor<Vec<u8>> {
        fn kuerzen(&mut self, n: u64) -> Result<()> {
            self.get_mut().truncate(n as usize);
            Ok(())
        }
        fn sichern(&mut self) -> Result<()> {
            Ok(())
        }
    }
    fn um(d: &[u8]) -> (bool, Vec<u8>) {
        let mut c = Cursor::new(d.to_vec());
        let r = umbauen(&mut c).unwrap();
        (r, c.into_inner())
    }
    #[test]
    fn endlos_verschachtelt_bleibt_wie_es_ist() {
        // Von innen nach aussen, 100000 Kisten ineinander
        let n = 100_000u32;
        let b: Vec<u8> = (1..=n).rev().flat_map(|i| [&(i * 8).to_be_bytes()[..], b"mdia"].concat()).collect();
        assert_eq!(spur_neu(&b, &Spur::default(), 1, 0), b);
    }
    #[test]
    fn aus_stuecken_wird_eine_mp4() {
        let d = datei();
        let (gut, neu) = um(&d);
        assert!(gut);
        // Ein grosses `mdat`, dahinter das neue Verzeichnis. Der Inhalt liegt, wo er lag
        assert_eq!(&neu[16..32], [&1u32.to_be_bytes()[..], b"mdat", &(d.len() as u64 - 16).to_be_bytes()].concat());
        assert_eq!(neu[32..d.len()], d[32..]);
        let moov = finde(&neu[d.len()..], b"moov").unwrap();
        assert!(finde(moov, b"mvex").is_none());
        // 4 Bilder zu 1/60 s sind 40 von 600
        assert_eq!(finde(moov, b"mvhd").unwrap()[24..32], 40u64.to_be_bytes());
        let trak = finde(moov, b"trak").unwrap();
        let mdia = finde(trak, b"mdia").unwrap();
        assert_eq!((finde(trak, b"tkhd").unwrap()[20..24].to_vec(), finde(mdia, b"mdhd").unwrap()[16..20].to_vec()), (zahlen(&[40]), zahlen(&[4])));
        let stbl = finde(finde(mdia, b"minf").unwrap(), b"stbl").unwrap();
        let t = |a| finde(stbl, a).map(|b| b.to_vec());
        assert_eq!((t(b"stsd"), t(b"stts"), t(b"stss")), (Some(b"format".to_vec()), Some(zahlen(&[0, 1, 4, 1])), Some(zahlen(&[0, 2, 1, 3]))));
        assert_eq!((t(b"stsc"), t(b"stsz"), t(b"ctts")), (Some(zahlen(&[0, 1, 1, 2, 1])), Some(zahlen(&[0, 0, 4, 5, 3, 9, 3])), None));
        // Die Zeiger treffen den Inhalt
        let co = t(b"co64").unwrap();
        let zeiger: Vec<usize> = co[8..].chunks(8).map(|z| u64::from_be_bytes(z.try_into().unwrap()) as usize).collect();
        assert_eq!((neu[zeiger[0]], neu[zeiger[1]], neu[zeiger[0] - 1], zeiger.len()), (5, 9, b't', 2));
        // Noch einmal aendert nichts mehr
        assert_eq!(um(&neu), (true, neu.clone()));
    }
    #[test]
    fn abgebrochen_an_jeder_stelle() {
        let d = datei();
        let bilder = |d: &[u8]| {
            let (gut, neu) = um(d);
            let i = neu.windows(4).rposition(|w| w == b"stsz").filter(|_| gut)?;
            Some(neu[i + 15])
        };
        let zweites = d.len() - 20 - 76;
        for n in 0..d.len() {
            assert_eq!(bilder(&d[..n]), (n >= zweites).then_some(2), "{n}");
            // Nach einem Stromausfall stimmt die Laenge, der Inhalt fehlt
            let mut leer = d.clone();
            leer[n..].fill(0);
            if n < zweites - 16 {
                assert_eq!(bilder(&leer), None, "{n}");
            }
        }
        assert_eq!((um(b"").0, um(&[0; 64]).0, um(&[kiste(b"ftyp", b"mp42"), kiste(b"mdat", &[1; 90])].concat()).0), (false, false, false));
        // Eine kaputte Anzahl ohne Angaben je Probe: Was davor kam, bleibt
        let trun = kiste(b"trun", &zahlen(&[0, u32::MAX]));
        let moof = kiste(b"moof", &kiste(b"traf", &[kiste(b"tfhd", &zahlen(&[0, 1])), trun].concat()));
        assert_eq!(um(&[&d[..], &moof, &kiste(b"mdat", &[1; 90])].concat()), um(&d));
        // Abgestuerzt, waehrend das neue Verzeichnis geschrieben wurde
        assert_eq!(um(&[&d[..], &kiste(b"moov", &[0; 90])].concat()), um(&d));
    }
    #[test]
    fn reste_werden_gerettet() {
        use std::os::windows::fs::OpenOptionsExt;
        let o = std::env::temp_dir().join(format!("lunox-capture-reste-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        for n in ["a.teil.mp4", "laeuft.teil.mp4", "fertig.mp4"] {
            std::fs::write(o.join(n), datei()).unwrap();
        }
        std::fs::write(o.join("b.teil.mp4"), &datei()[..80]).unwrap();
        std::fs::write(o.join("a (gerettet).mp4"), b"frueher").unwrap();
        let laeuft = std::fs::OpenOptions::new().write(true).share_mode(1).open(o.join("laeuft.teil.mp4")).unwrap();
        assert_eq!(retten(&o), (vec![o.join("a 2 (gerettet).mp4")], vec![o.join("b.kaputt")]));
        assert_eq!((std::fs::read(o.join("a 2 (gerettet).mp4")).unwrap(), std::fs::read(o.join("a (gerettet).mp4")).unwrap()), (um(&datei()).1, b"frueher".to_vec()));
        assert!(o.join("laeuft.teil.mp4").exists() && retten(&o) == (vec![], vec![]));
        assert_eq!(std::fs::read(o.join("fertig.mp4")).unwrap(), datei());
        drop(laeuft);
        std::fs::remove_dir_all(o).unwrap();
    }
}
