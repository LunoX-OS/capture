//! Farben des gewaehlten Looks. Alles Warme rueckt an den gewaehlten Farbton heran, hell und dunkel gehen fliessend ineinander ueber.
//! Statusfarben drehen nicht mit; ist der Look selbst rot, warnt Gelb statt Rot. Was als Schrift dient, wird nachgezogen, bis es lesbar ist.

use crate::looks::Schrift;
use crate::malen::{misch, rgb, rgba, Farbe};
use std::cell::Cell;

/// Schrift auf Glas mindestens so deutlich
const KONTRAST: f32 = 4.6;
/// Ungünstigster Untergrund unter Schrift: helle Stelle hinter dunklem Glas, dunkle Stelle hinter hellem
const GLAS_DUNKEL: Farbe = rgb(0x2f2a2c);
const GLAS_HELL: Farbe = rgb(0xe0d8d5);
const POLAR_DUNKEL: Farbe = rgb(0x1f515e);
const POLAR_HELL: Farbe = rgb(0xd6e8ee);
/// Mitte des roten Knopfs, wie in polar.wgsl
const POLAR_KNOPF: u32 = 0xdf2433;

/// Je Look auf dem Grund von „Polarlicht“ (in der Reihenfolge von `TOENE` ab dem zweiten): was aus Petrol wird und was aus Mint.
/// Farbton in Grad, dann mal Saettigung und mal Helligkeit
const TON: [[f32; 3]; 6] = [[355.0, 0.90, 0.62], [4.0, 0.62, 1.03], [322.0, 0.62, 0.92], [18.0, 0.75, 1.04], [222.0, 0.88, 1.0], [208.0, 0.75, 1.05]];
/// Dieselben Zahlen fuer ton.wgsl
pub fn ton_wgsl() -> String {
    format!("const TON = array<vec3<f32>, 6>({});\n", TON.map(|t| format!("vec3<f32>({:?}, {:?}, {:?})", t[0], t[1], t[2])).join(", "))
}
/// Petrol und Mint im Ton des Looks, Rot und alles andere bleibt. Wie `ton3` in ton.wgsl.
pub fn toenen(f: Farbe, w: [f32; 3]) -> Farbe {
    toenen_mit(f, w, [[TON[0], TON[1]], [TON[2], TON[3]], [TON[4], TON[5]]])
}
/// Dasselbe mit eigenen Zahlen je Look: was aus Petrol wird, was aus Mint
fn toenen_mit<const N: usize>(f: Farbe, w: [f32; N], paare: [[[f32; 3]; 2]; N]) -> Farbe {
    let v = f[0].max(f[1]).max(f[2]);
    let d = v - f[0].min(f[1]).min(f[2]);
    if w == [0.0; N] || d < 1e-5 {
        return f;
    }
    let t = if v == f[0] { (f[1] - f[2]) / d } else if v == f[1] { (f[2] - f[0]) / d + 2.0 } else { (f[0] - f[1]) / d + 4.0 };
    let h = (t / 6.0).rem_euclid(1.0) * 360.0;
    let weich = |a: f32, b: f32, x: f32| {
        let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let (an, licht) = (weich(128.0, 142.0, h) * (1.0 - weich(232.0, 246.0, h)), weich(0.42, 0.72, v));
    let bunt = |h: f32, s: f32, v: f32| {
        let k = |x: f32| (((h / 360.0 + x).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        [k(0.0), k(2.0 / 3.0), k(1.0 / 3.0)].map(|k| v * (1.0 + (k - 1.0) * s))
    };
    let mut o = f;
    for (i, w) in w.iter().enumerate().filter(|(_, w)| **w > 0.0) {
        let (g, m) = (paare[i][0], paare[i][1]);
        let (a, b) = (bunt(g[0], (d / v * g[1]).min(1.0), v * g[2]), bunt(m[0], (d / v * m[1]).min(1.0), (v * m[2]).min(v.max(1.0))));
        for k in 0..3 {
            o[k] += (a[k] + (b[k] - a[k]) * licht - f[k]) * w * an;
        }
    }
    [o[0].max(0.0), o[1].max(0.0), o[2].max(0.0), f[3]]
}

#[derive(Clone, Copy, PartialEq)]
struct Palette {
    hell: f32,
    grad: f32,
    polar: bool,
    ton: [f32; 3],
    /// Ein Look aus looks.rs und wie viel davon zu sehen ist
    look: Option<(f32, Schrift)>,
    t1: Farbe,
    t2: Farbe,
    t3: Farbe,
    glut: Farbe,
    glut2: Farbe,
    gut: Farbe,
    rot: Farbe,
    auf_glut: Farbe,
    kappe: Farbe,
    auf_kappe: Farbe,
}
thread_local!(static JETZT: Cell<Palette> = Cell::new(Palette::neu(0.0, crate::aussehen::FARBTON, false, [0.0; 3], None)));

impl Palette {
    fn neu(hell: f32, grad: f32, polar: bool, ton: [f32; 3], look: Option<(f32, Schrift)>) -> Self {
        let mut p = Self { look, ..Self::alt(hell, grad, polar, ton) };
        if let Some((k, s)) = look {
            let m = |a: &mut Farbe, b: Farbe| *a = misch(*a, b, k);
            for (a, b) in [(&mut p.t1, s.t1), (&mut p.t2, s.t2), (&mut p.t3, s.t3), (&mut p.glut, s.glut), (&mut p.glut2, s.glut2), (&mut p.gut, s.gut), (&mut p.rot, s.rot), (&mut p.auf_glut, s.auf_glut), (&mut p.kappe, s.kappe), (&mut p.auf_kappe, s.auf_kappe)] {
                m(a, b);
            }
        }
        p
    }
    fn alt(hell: f32, grad: f32, polar: bool, ton: [f32; 3]) -> Self {
        let m = |d: u32, h: u32| misch(rgb(d), rgb(h), hell);
        if polar {
            let (dunkel, heller) = (toenen(POLAR_DUNKEL, ton), toenen(POLAR_HELL, ton));
            let lf = |d: Farbe, h: Farbe| misch(lesbar_auf(d, dunkel, true), lesbar_auf(h, heller, false), hell);
            let l = |d: u32, h: u32| lf(toenen(rgb(d), ton), toenen(rgb(h), ton));
            let m = |d: u32, h: u32| misch(toenen(rgb(d), ton), toenen(rgb(h), ton), hell);
            // Mit eigenem Farbton kann der Knopf auch hellgruen sein, dann braucht er dunkle Schrift
            let (creme, dunkel, knopf) = (rgb(0xfff6e9), rgb(0x241003), farbkreis(rgb(POLAR_KNOPF), grad));
            return Self {
                hell,
                grad,
                polar,
                ton,
                look: None,
                t1: m(0xeff4f6, 0x0d2329),
                t2: l(0xdae5e8, 0x1b333a),
                t3: l(0xa6bec5, 0x436069),
                glut: l(0x96ebd1, 0x00795b),
                glut2: farbkreis(misch(rgb(0xf23a41), rgb(0xd9202f), hell), grad),
                // Gruen heisst ueberall „laeuft“, auch wenn der Look rot ist
                gut: lf(rgb(0x62cb99), rgb(0x1f8156)),
                rot: lf(farbkreis(rgb(0xff7f7c), grad), farbkreis(rgb(0xb3142a), grad)),
                auf_glut: if kontrast(creme, knopf) >= kontrast(dunkel, knopf) { creme } else { dunkel },
                kappe: m(0x7ee9c9, 0x00795b),
                auf_kappe: m(0x061a14, 0xffffff),
            };
        }
        let l = |f: Farbe| misch(lesbar_auf(f, GLAS_DUNKEL, true), lesbar_auf(f, GLAS_HELL, false), hell);
        let (oben, unten) = (drehen(rgb(0xffc778), grad), drehen(rgb(0xff8424), grad));
        let schlechter = |f: Farbe| kontrast(f, oben).min(kontrast(f, unten));
        let (dunkel, weiss) = (rgb(0x241003), rgb(0xffffff));
        // Helle Kappe im Relief, ein Hauch vom Farbton. Unten ist sie dunkler, dort muss die Schrift auch noch stimmen
        let kappe = misch(m(0xe4e2e3, 0xffffff), drehen(rgb(0xff6a2c), grad), 0.04);
        Self {
            hell,
            grad,
            polar,
            ton,
            look: None,
            t1: m(0xf6f6f7, 0x1a1412),
            t2: m(0xc2c2cb, 0x433a36),
            t3: m(0xa0a0aa, 0x5a504b),
            glut: l(drehen(rgb(0xffb03f), grad)),
            glut2: drehen(rgb(0xff6a2c), grad),
            gut: l(rgb(0x7ff0c0)),
            rot: l(rgb(if warnt_gelb(grad) { 0xffcf4a } else { 0xff5a5f })),
            auf_glut: if schlechter(dunkel) >= schlechter(weiss) { dunkel } else { weiss },
            kappe,
            auf_kappe: lesbar_auf(drehen(rgb(0xff6a2c), grad), kappe.map(|x| x * 0.93), false),
        }
    }
}
/// `hell` 0 bis 1, `grad` Farbton des Looks (0 Rot, 120 Gruen, 240 Blau). In „Polarlicht“ dreht nur das Rot mit, den Rest
/// faerbt `ton`: wie viel von Lunox, Morgenrot und Nachtblau. `look` bringt alle Farben fertig mit
pub fn setzen(hell: f32, grad: f32, polar: bool, ton: [f32; 3], look: Option<(f32, Schrift)>) {
    let p = JETZT.get();
    if (p.hell, p.grad, p.polar, p.ton, p.look) != (hell, grad, polar, ton, look) {
        JETZT.set(Palette::neu(hell, grad, polar, ton, look));
    }
}
/// Ueberschriften: in „Polarlicht“ in der Zweitfarbe
pub fn kopf() -> Farbe {
    if polar() { glut() } else { t1() }
}
/// Schrift, die auffallen soll: gewaehlt, offen, dringend. In „Polarlicht“ rot, sonst der Akzent
pub fn wichtig() -> Farbe {
    if polar() { rot() } else { glut() }
}
/// Was warnt oder gerade aufnimmt, auch wenn die Hauptfarbe gruen oder blau ist: Rot. Muesste es fuer die Lesbarkeit fast weiss werden, dann Gelb
pub fn warnung() -> Farbe {
    if !polar() {
        return glut();
    }
    let (rot, gelb) = (lesbar(0xff5a5f), lesbar(0xffcf4a));
    let kraft = |f| crate::looks::nach_ok(f)[1];
    if kraft(rot) >= 0.13 || kraft(rot) >= kraft(gelb) { rot } else { gelb }
}
/// Wie `wichtig` fuer Punkte, Linien und Balken
pub fn funke() -> Farbe {
    if polar() { glut2() } else { glut() }
}
/// Feste Farbe der bisherigen Stile. „Polarlicht“ kommt mit Petrol, Mint und Rot aus und nimmt dafuer `p`
pub fn sonst(p: Farbe, h: u32) -> Farbe {
    if polar() { p } else { lesbar(h) }
}
/// Eine Farbe des Entwurfs von „Polarlicht“ im jetzigen Look
pub fn getoent(f: Farbe) -> Farbe {
    let p = JETZT.get();
    let o = toenen(f, p.ton);
    let Some((k, s)) = p.look else { return o };
    let drei = |f: Farbe| [f[0], f[1], f[2]];
    misch(o, toenen_mit(f, [1.0], [[drei(s.petrol), drei(s.mint)]]), k)
}
/// Gilt „Polarlicht“ oder einer der Looks auf seinem Grund?
pub fn polar() -> bool {
    JETZT.get().polar
}
macro_rules! farben {
    ($($n:ident)*) => { $(pub fn $n() -> Farbe { JETZT.get().$n })* };
}
// Schrift: wichtig, normal, nebensaechlich. Akzent lesbar und Akzent leuchtend. Schrift auf dem Akzent.
// Helle Kappe im Relief und die Schrift darauf.
farben!(t1 t2 t3 glut glut2 gut rot auf_glut kappe auf_kappe);

pub fn hell() -> f32 {
    JETZT.get().hell
}
/// Feine Linie oder Flaeche auf Glas: weiss im Dunkeln, dunkel im Hellen
pub fn fein(a: f32) -> Farbe {
    if polar() {
        return getoent(misch(rgba(0xb4d4de, a), rgba(0x234e5a, a), hell()));
    }
    misch(rgba(0xffffff, a), rgba(0x2a1a12, a * 1.15), hell())
}
/// Fuellung einer Vertiefung
pub fn tief(a: f32) -> Farbe {
    if polar() {
        return getoent(misch(rgba(0x000305, a * 0.62), rgba(0x386c7a, a * 0.16), hell()));
    }
    misch(rgba(0x0f0f12, a), rgba(0x9a8c84, a * 0.32), hell())
}
/// Kopf- und Fusszeile
pub fn balken(a: f32) -> Farbe {
    if polar() {
        return [0.0; 4];
    }
    misch(rgba(0x080709, a), rgba(0xf4efec, a), hell())
}
/// Warmer Ton, dreht mit der gewaehlten Farbe
pub fn warm(h: u32, a: f32) -> Farbe {
    let p = JETZT.get();
    let k = leuchtdichte(rgb(h)).sqrt();
    let mut f = if p.polar { farbkreis(misch(rgb(0xc9152a), rgb(0xff7a6e), k), p.grad) } else { drehen(rgb(h), p.grad) };
    if let Some((w, s)) = p.look {
        f = misch(f, misch(s.warm_a, s.warm_b, k), w);
    }
    [f[0], f[1], f[2], a]
}
/// Feste Farbe, auf dem jetzigen Glas lesbar gemacht
pub fn lesbar(h: u32) -> Farbe {
    let p = JETZT.get();
    let (mut d, mut w) = if p.polar { (toenen(POLAR_DUNKEL, p.ton), toenen(POLAR_HELL, p.ton)) } else { (GLAS_DUNKEL, GLAS_HELL) };
    if let Some((k, s)) = p.look {
        // Der Untergrund steht nur fuer das Licht da, das gerade gilt
        (d, w) = (misch(d, if p.hell < 0.5 { s.unter } else { d }, k), misch(w, if p.hell < 0.5 { w } else { s.unter }, k));
    }
    misch(lesbar_auf(rgb(h), d, true), lesbar_auf(rgb(h), w, false), hell())
}

/// Rot als Warnfarbe faellt neben einem roten Akzent nicht auf
pub fn warnt_gelb(grad: f32) -> bool {
    !(28.0..=325.0).contains(&grad)
}
/// Fiele eine gefuellte Taste in der Hauptfarbe als Warnung auf?
pub fn haupt_warnt() -> bool {
    !polar() || warnt_gelb(JETZT.get().grad)
}
/// Mitte der warmen Festwerte und wie weit sie um den gewaehlten Ton streuen duerfen
const MITTE: f32 = 20.0;
const SPIEL: f32 = 0.35;
/// Rueckt an den Farbton `grad`, Saettigung und Helligkeit bleiben (wie `drehen` in den Shadern).
pub fn drehen(f: Farbe, grad: f32) -> Farbe {
    let (r, g, b) = (f[0], f[1], f[2]);
    let (hoch, nied) = (r.max(g).max(b), r.min(g).min(b));
    let d = hoch - nied;
    if d < 1e-5 {
        return f;
    }
    let t = if hoch == r { (g - b) / d } else if hoch == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    let ab = t / 6.0 - MITTE / 360.0;
    let t = ((ab - ab.round()) * SPIEL + grad / 360.0).rem_euclid(1.0);
    let k = |v: f32| (((t + v).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    [nied + d * k(0.0), nied + d * k(2.0 / 3.0), nied + d * k(1.0 / 3.0), f[3]]
}
/// Aus einem bunten Bild eines in einem einzigen Ton (dem mittleren, `drehen` rueckt ihn an den des Looks):
/// Tiefen bleiben dunkel, die Mitte ist satt, Lichter werden blass.
pub fn einfaerben(f: Farbe) -> Farbe {
    let l = (0.299 * f[0] + 0.587 * f[1] + 0.114 * f[2]).clamp(0.0, 1.0);
    let (hoch, nied) = (l.powf(0.8), 0.72 * l * l);
    [hoch, nied + (hoch - nied) * MITTE / 60.0, nied, f[3]]
}
/// Reine Drehung im Farbkreis, Saettigung und Helligkeit bleiben
pub fn farbkreis(f: Farbe, grad: f32) -> Farbe {
    let (hoch, nied) = (f[0].max(f[1]).max(f[2]), f[0].min(f[1]).min(f[2]));
    let d = hoch - nied;
    if d < 1e-5 {
        return f;
    }
    let t = if hoch == f[0] { (f[1] - f[2]) / d } else if hoch == f[1] { (f[2] - f[0]) / d + 2.0 } else { (f[0] - f[1]) / d + 4.0 };
    let t = (t / 6.0 + grad / 360.0).rem_euclid(1.0);
    let k = |v: f32| (((t + v).fract() * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    [nied + d * k(0.0), nied + d * k(2.0 / 3.0), nied + d * k(1.0 / 3.0), f[3]]
}
pub fn leuchtdichte(f: Farbe) -> f32 {
    let l = |x: f32| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    0.2126 * l(f[0]) + 0.7152 * l(f[1]) + 0.0722 * l(f[2])
}
pub fn kontrast(a: Farbe, b: Farbe) -> f32 {
    let (a, b) = (leuchtdichte(a), leuchtdichte(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
pub fn lesbar_auf(f: Farbe, grund: Farbe, heller: bool) -> Farbe {
    let ziel = if heller { rgb(0xffffff) } else { rgb(0x000000) };
    (0..=40).map(|i| misch(f, ziel, i as f32 / 40.0)).find(|x| kontrast(*x, grund) >= KONTRAST).unwrap_or(ziel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schrift_ist_in_jeder_farbe_lesbar() {
        for grad in (0..360).step_by(5) {
            let toene = [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
            let polar = toene.iter().flat_map(|t| [(0.0, toenen(POLAR_DUNKEL, *t), true, *t), (1.0, toenen(POLAR_HELL, *t), true, *t)]);
            for (hell, grund, polar, ton) in [(0.0, GLAS_DUNKEL, false, [0.0; 3]), (1.0, GLAS_HELL, false, [0.0; 3])].into_iter().chain(polar) {
                let p = Palette::neu(hell, grad as f32, polar, ton, None);
                assert!(!polar || kontrast(p.auf_kappe, p.kappe) >= 4.5, "Schrift auf der Kappe, {ton:?} hell {hell}");
                for (n, f) in [("t1", p.t1), ("t2", p.t2), ("t3", p.t3), ("glut", p.glut), ("gut", p.gut), ("rot", p.rot)] {
                    let k = kontrast(f, grund);
                    assert!(k >= 4.5, "{n} bei {grad} Grad, hell {hell}: {k:.2}");
                }
                if polar {
                    let k = kontrast(p.auf_glut, farbkreis(rgb(POLAR_KNOPF), grad as f32));
                    assert!(k >= 3.8, "Knopfschrift bei {grad} Grad: {k:.2}");
                    continue;
                }
                // Akzentschrift auf der hellen Kappe, auch auf ihrer schattigen Seite
                for s in [1.0, 0.93] {
                    let k = kontrast(p.auf_kappe, p.kappe.map(|x| x * s));
                    assert!(k >= 4.5, "Schrift auf der Kappe bei {grad} Grad, hell {hell}: {k:.2}");
                }
                for h in [0xffc778, 0xff8424] {
                    let k = kontrast(p.auf_glut, drehen(rgb(h), grad as f32));
                    assert!(k >= 3.0, "Knopfschrift bei {grad} Grad: {k:.2}");
                }
            }
        }
    }
    #[test]
    fn looks_faerben_petrol_und_mint_aber_nicht_rot() {
        let nah = |a: Farbe, b: Farbe| (0..3).all(|i| (a[i] - b[i]).abs() < 0.004);
        for i in 0..3 {
            let mut w = [0.0; 3];
            w[i] = 1.0;
            for f in [0xf23a41, 0xffffff, 0x000000, 0x8a8a8a, 0xffcf4a] {
                assert!(nah(toenen(rgb(f), w), rgb(f)), "{f:06x} bleibt");
            }
            assert!(!nah(toenen(rgb(0x003f4d), w), rgb(0x003f4d)) && !nah(toenen(rgb(0x7ee9c9), w), rgb(0x7ee9c9)));
        }
        let l = toenen(rgb(0x003f4d), [1.0, 0.0, 0.0]);
        assert!(l[0] > 0.17 && l[1] < 0.03 && l[2] < 0.05, "Lunox ist rot auf schwarz: {l:?}");
        assert_eq!(toenen(rgb(0x003f4d), [0.0; 3]), rgb(0x003f4d));
        assert!(ton_wgsl().starts_with("const TON = array<vec3<f32>, 6>(vec3<f32>(355.0, 0.9, 0.62), "));
    }
    #[test]
    fn der_ton_trifft_und_der_akzent_bleibt_rot() {
        // Hellrot mit leichtem Zug ins Orange, deutlich entfernt vom Orange
        let f = drehen(rgb(0xff6a2c), 6.0);
        assert!(f[0] > 0.99 && f[1] < 0.30 && f[2] < f[1] + 0.03, "{f:?}");
        let b = drehen(rgb(0xff6a2c), 225.0);
        assert!(b[2] > 0.99 && b[0] < 0.25, "{b:?}");
        assert!(warnt_gelb(6.0) && warnt_gelb(340.0) && !warnt_gelb(210.0));
    }
}
