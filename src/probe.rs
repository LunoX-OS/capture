//! Aufnahme ohne Oberflaeche, zum Messen und Pruefen:
//! lunox-capture --probe --fenster <Titel> --sekunden 10 --clip x.mp4 [--hoehe 1440 --fps 60 --mbit 30 --ton spiel|alles|aus]

use crate::aufnahme::*;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::{FILETIME, POINT};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};

/// Rechenzeit dieses Programms in Sekunden
fn rechenzeit() -> f64 {
    unsafe {
        let mut t = [FILETIME::default(); 4];
        let [a, b, k, u] = &mut t;
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, k, u);
        [t[2], t[3]].iter().map(|f| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7).sum()
    }
}
fn speicher() -> f64 {
    unsafe {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let _ = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, size_of_val(&m) as u32);
        m.PrivateUsage as f64 / 1e6
    }
}

/// Bearbeiten ohne Fenster: --probe --film in.mp4 [--nach out.mp4] [--form 0|1|2 --von 1 --bis 3 --decke x,y,b,h --mitte 0.3 --klein --laut 1] [--abspielen bild.png] [--vorschau bild.png]
fn film(p: &std::path::Path, a: &[String]) -> Erg<()> {
    use crate::film::{ausgabe, spieler, vorschau, Decke, Form, Plan};
    let wert = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    let zahl = |n: &str, s: f64| wert(n).and_then(|w| w.parse().ok()).unwrap_or(s);
    let mut plan = Plan::neu(zahl("--bis", 1e9));
    plan.von = zahl("--von", 0.0);
    plan.form = [Form::Original, Form::Ausschnitt, Form::Ganz][zahl("--form", 0.0) as usize];
    plan.mitte[0] = zahl("--mitte", 0.5) as f32;
    plan.nah = zahl("--nah", 1.0) as f32;
    plan.laut = zahl("--laut", 1.0) as f32;
    plan.klein = a.iter().any(|x| x == "--klein");
    if let Some(d) = wert("--decke") {
        let z: Vec<f32> = d.split(',').filter_map(|z| z.parse().ok()).collect();
        plan.decken.push(Decke { r: [z[0], z[1], z[2], z[3]], von: 0.0, bis: 1e9 });
    }
    let sichern = |ziel: String, g: (u32, u32), v: &[u8]| image::save_buffer(ziel, v, g.0, g.1, image::ColorType::Rgba8).map_err(|e| e.to_string());
    if let Some(z) = wert("--vorschau") {
        let t = Instant::now();
        let v = vorschau::Vorschauen::neu(|| {});
        v.holen(p);
        let vorschau::Fund::Klein(k) = v.her.recv().map_err(|e| e.to_string())? else { return Err("Kein Bild".into()) };
        println!("Vorschau {:?} {:.2} s in {} ms", k.groesse, k.dauer, t.elapsed().as_millis());
        let (g, b) = k.bild.ok_or("Kein Bild")?;
        sichern(z.clone(), g, &b)?;
        let t = Instant::now();
        v.streifen(p, 12.0);
        if let vorschau::Fund::Streifen(_, Some((g, b))) = v.her.recv().map_err(|e| e.to_string())? {
            println!("Streifen {g:?} in {} ms", t.elapsed().as_millis());
            sichern(z.replace(".png", "-streifen.png"), g, &b)?;
        }
    }
    if let Some(z) = wert("--abspielen") {
        plan.bis = plan.bis.min(1e6);
        let s = spieler::Spieler::neu(p, (900, 900), Some(plan.clone()), 0.0, true, || {});
        let ab = Instant::now();
        let (mut erstes, mut nr, mut zeiten) = (None, 0, Vec::new());
        while ab.elapsed().as_secs_f64() < 3.0 {
            let l = s.lage();
            if let Some(f) = l.fehler {
                return Err(f);
            }
            if l.bild.nr != nr {
                nr = l.bild.nr;
                erstes.get_or_insert(ab.elapsed().as_millis());
                zeiten.push(l.zeit);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        s.spielen(false);
        s.zu(plan.von + 0.5);
        std::thread::sleep(Duration::from_millis(400));
        let l = s.lage();
        println!("Erstes Bild nach {erstes:?} ms, {} Bilder in 3 s, Zeiten {:.2} bis {:.2}, Clip {:?} {:.2} s, steht bei {:.3}", nr, zeiten.first().unwrap_or(&0.0), zeiten.last().unwrap_or(&0.0), l.groesse, l.dauer, l.zeit);
        sichern(z, (l.bild.px.width() as u32, l.bild.px.height() as u32), l.bild.px.as_raw())?;
        let t = Instant::now();
        drop(s);
        println!("Zu in {} ms", t.elapsed().as_millis());
    }
    if let Some(z) = wert("--nach") {
        let t = Instant::now();
        println!("{:?} in {} ms", ausgabe::ausgeben(p, &plan, z.as_ref(), &Default::default())?, t.elapsed().as_millis());
    }
    Ok(())
}

pub fn laufen(a: &[String]) -> i32 {
    if let Some(p) = a.iter().position(|x| x == "--film").and_then(|i| a.get(i + 1)) {
        let r = film(p.as_ref(), a);
        if let Err(e) = &r {
            println!("Fehler: {e}");
        }
        return r.is_err() as i32;
    }
    let wert = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    let zahl = |n: &str, s: u32| wert(n).and_then(|w| w.parse().ok()).unwrap_or(s);
    let mut pid = 0;
    let quelle = unsafe {
        match wert("--fenster") {
            Some(t) => match FindWindowW(None, &HSTRING::from(t)) {
                Ok(h) => {
                    GetWindowThreadProcessId(h, Some(&mut pid));
                    Quelle::Fenster(h.0 as isize)
                }
                Err(_) => {
                    println!("Fenster nicht gefunden");
                    return 2;
                }
            },
            None => {
                let (x, y) = wert("--schirm").and_then(|w| w.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))).unwrap_or((1, 1));
                Quelle::Schirm(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY).0 as isize)
            }
        }
    };
    let ton = match wert("--ton").as_deref() {
        Some("alles") => Ton::Alles,
        Some("spiel") => Ton::Programm(pid),
        _ => Ton::Aus,
    };
    let sek = zahl("--sekunden", 10);
    let vorgabe = Vorgabe { quelle, hoehe: zahl("--hoehe", 1440), fps: zahl("--fps", 60), rate: Rate::Mbit(zahl("--mbit", 30)), sekunden: zahl("--vorrat", 30), ton, mikro: false, zeiger: true };
    // Im Wechsel an und aus, waehrend die Messlast laeuft: so stoert nicht, was sonst noch auf dem PC passiert
    if let Some(t) = wert("--takt") {
        let ab = Instant::now();
        let stufen: Vec<&str> = t.split(',').collect();
        while ab.elapsed().as_secs() < sek as u64 {
            for s in &stufen {
                // „aus“ oder die Zeilen der Aufnahme
                let auf = s.parse().ok().map(|hoehe| Aufnahme::starten(Vorgabe { hoehe, ..vorgabe.clone() }));
                std::thread::sleep(Duration::from_millis(500));
                let von = jetzt();
                std::thread::sleep(Duration::from_millis(1500));
                println!("{s} {von} {}", jetzt());
                if let Some(a) = auf {
                    println!("  {s} {:?}: {} Bilder, {} verloren, {} gleich", a.lage().fehler, a.zaehler().bilder.load(Relaxed), a.zaehler().verloren.load(Relaxed), a.zaehler().gleich.load(Relaxed));
                    a.beenden();
                }
            }
        }
        return 0;
    }
    let auf = Aufnahme::starten(vorgabe);
    let lang = wert("--mitschnitt").map(|m| auf.mitschneiden(m.into()));
    // Die erste Sekunde ist Anlauf
    std::thread::sleep(Duration::from_secs(1));
    let (t, r) = (Instant::now(), rechenzeit());
    let z = auf.zaehler();
    let n = || [&z.bilder, &z.gleich, &z.verloren, &z.bytes].map(|x| x.load(Relaxed));
    let vor = n();
    std::thread::sleep(Duration::from_secs(sek.max(2) as u64 - 1));
    let (dauer, nach) = (t.elapsed().as_secs_f64(), n());
    let d: Vec<f64> = (0..4).map(|i| (nach[i] - vor[i]) as f64).collect();
    let l = auf.lage();
    let (b, s) = auf.bereit();
    println!("{:?}\n{:.1} Bilder/s, davon gleich {:.1}, verloren {:.0}, {:.1} Mbit/s", l, d[0] / dauer, d[1] / dauer, d[2], d[3] * 8.0 / dauer / 1e6);
    println!("Prozessor {:.2} % eines Kerns, Speicher {:.0} MB, bereit {:.1} s in {:.0} MB", (rechenzeit() - r) / dauer * 100.0, speicher(), s, b as f64 / 1e6);
    let mut code = l.fehler.is_some() as i32;
    if let Some(c) = wert("--clip") {
        let t = Instant::now();
        match auf.clip(zahl("--clip-sekunden", 10) as f32, c.as_ref()) {
            Ok(c) => println!("{c:?} in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0),
            Err(e) => {
                println!("Clip: {e}");
                code = 1;
            }
        }
    }
    if let Some(m) = lang {
        println!("{:?}", m.stopp());
    }
    auf.beenden();
    code
}
