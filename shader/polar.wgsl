// Werkstoffe des Looks „Polarlicht“: Glas, Tasten, Vertiefungen. Alle Zahlen aus dem Entwurf (WERTE.txt).
// Davor steht laub.wgsl, danach form.wgsl. `u.relief.w` ist 1, wenn er gilt.
fn polar_an() -> bool { return u.relief.w > 0.5; }
// Dunkel und hell, vormultipliziert
fn dh(d: vec4<f32>, h: vec4<f32>) -> vec4<f32> { return mix(voll(d), voll(h), u.modus.x); }
// Das Rot dreht im Farbkreis mit dem Farbton des Looks, 0 ist das Apfelrot des Entwurfs
fn rot_(c: vec3<f32>) -> vec3<f32> {
  let hoch = max(c.r, max(c.g, c.b));
  let nied = min(c.r, min(c.g, c.b));
  let d = hoch - nied;
  if (d < 0.00001 || u.modus.y == 0.0) { return c; }
  var t = (c.r - c.g) / d + 4.0;
  if (hoch == c.r) { t = (c.g - c.b) / d; } else if (hoch == c.g) { t = (c.b - c.r) / d + 2.0; }
  let f = fract(t / 6.0 + u.modus.y + 1.0);
  return nied + d * clamp(abs(fract(vec3<f32>(f, f + 0.6666667, f + 0.3333333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}
fn rot4(c: vec4<f32>) -> vec4<f32> { return vec4<f32>(rot_(c.rgb), c.a); }
// Strecke eines Verlaufs wie in CSS, `r` zeigt dorthin, wo er endet
fn strecke(p: vec2<f32>, h: vec2<f32>, r: vec2<f32>) -> f32 { return clamp(dot(p, r) / (2.0 * dot(h, abs(r))) + 0.5, 0.0, 1.0); }
const W135 = vec2<f32>(0.70710678, 0.70710678);
const W145 = vec2<f32>(0.57357644, 0.81915204);
const W150 = vec2<f32>(0.5, 0.86602540);
const W165 = vec2<f32>(0.25881905, 0.96592583);
// Schatten nach innen: versetzt um `weg`, `b` weich, `s` ausgedehnt
fn hinein(p: vec2<f32>, h: vec2<f32>, r: f32, weg: vec2<f32>, b: f32, s: f32) -> f32 {
  return 1.0 - schatten(sd(p - weg, h - s, max(r - s, 0.0)), max(b, 0.6 / u.ppp));
}
fn heraus(p: vec2<f32>, h: vec2<f32>, r: f32, weg: vec2<f32>, b: f32) -> f32 { return schatten(sd(p - weg, h, r), b); }
fn fleck(p: vec2<f32>, m: vec2<f32>, h: vec2<f32>) -> f32 { return clamp(1.0 - length((p - m) / h), 0.0, 1.0); }

// Kachel. c.x: 1, wenn sie ueber anderem liegt; dann ist sie dicht. b.w Hervorhebung, p.x Schatten
fn glas_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let da = deck(d);
  let hell = u.modus.x;
  var c = dh(vec4<f32>(0.0000, 0.0078, 0.0157, 0.4200), vec4<f32>(0.1647, 0.3647, 0.4196, 0.1700)) * heraus(v.rel, h, r, vec2<f32>(0.0, 12.0), 26.0) * min(v.p.x * 1.6, 1.0) * (1.0 - da);
  if (d > 1.0) { return c * v.p.w; }
  let t = strecke(v.rel, h, W165);
  let gd = mix(mix(voll(vec4<f32>(0.6471, 0.8275, 0.8824, 0.1800)), voll(vec4<f32>(0.4392, 0.7020, 0.7804, 0.1000)), clamp(t / 0.46, 0.0, 1.0)), voll(vec4<f32>(0.4353, 0.7333, 0.8157, 0.1300)), clamp((t - 0.46) / 0.54, 0.0, 1.0));
  let gh = voll(vec4<f32>(1.0, 1.0, 1.0, mix(mix(0.82, 0.42, clamp(t / 0.48, 0.0, 1.0)), 0.60, clamp((t - 0.48) / 0.52, 0.0, 1.0))));
  var g = mix(gd, gh, hell);
  if (v.c.x > 0.0) { g = ueber(vec4<f32>(mix(milch(v.pkt, 4.2), mix(vec4<f32>(0.0196, 0.1647, 0.2000, 1.0000).rgb, vec4<f32>(0.8627, 0.9255, 0.9451, 1.0000).rgb, hell), 0.90), 1.0) * v.c.x, g); }
  g = ueber(g, dh(vec4<f32>(0.5882, 0.8549, 0.9333, 0.1200), vec4<f32>(0.0)) * fleck(v.rel, vec2<f32>(0.76 * h.x, h.y), vec2<f32>(240.0, 60.0)));
  g = ueber(g, dh(vec4<f32>(1.0000, 1.0000, 1.0000, 0.1300), vec4<f32>(1.0000, 1.0000, 1.0000, 0.8000)) * fleck(v.rel, vec2<f32>(-0.70 * h.x, -h.y), vec2<f32>(260.0, 70.0)));
  g = ueber(g, dh(vec4<f32>(0.7882, 0.8902, 0.9216, 0.0350), vec4<f32>(1.0000, 1.0000, 1.0000, 0.2200)) * hinein(v.rel, h, r, vec2<f32>(0.0), 0.0, 4.0));
  g = ueber(g, dh(vec4<f32>(0.5765, 0.8118, 0.8824, 0.3600), vec4<f32>(0.3725, 0.6706, 0.7529, 0.4200)) * hinein(v.rel, h, r, vec2<f32>(0.0, mix(-16.0, -22.0, hell)), mix(22.0, 30.0, hell), mix(-18.0, -22.0, hell)));
  g = ueber(g, dh(vec4<f32>(1.0000, 1.0000, 1.0000, 0.3600), vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)) * hinein(v.rel, h, r, vec2<f32>(0.0, mix(16.0, 20.0, hell)), mix(22.0, 26.0, hell), mix(-19.0, -20.0, hell)));
  // Kante: nur der Rand, das Licht kommt von oben links
  let k = strecke(v.rel, h, W135);
  var kd = mix(voll(vec4<f32>(0.7412, 0.9529, 0.8824, 1.0000)), voll(vec4<f32>(1.0000, 1.0000, 1.0000, 0.3400)), clamp(k / 0.09, 0.0, 1.0));
  kd = mix(kd, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 0.1000)), clamp((k - 0.09) / 0.21, 0.0, 1.0));
  kd = mix(kd, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 0.0500)), clamp((k - 0.30) / 0.32, 0.0, 1.0));
  kd = mix(kd, voll(vec4<f32>(0.4941, 0.9137, 0.7882, 0.3400)), clamp((k - 0.62) / 0.26, 0.0, 1.0));
  kd = mix(kd, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 0.7000)), clamp((k - 0.88) / 0.12, 0.0, 1.0));
  var kh = mix(voll(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)), voll(vec4<f32>(1.0000, 1.0000, 1.0000, 0.8000)), clamp(k / 0.30, 0.0, 1.0));
  kh = mix(kh, voll(vec4<f32>(0.3373, 0.5373, 0.5961, 0.2400)), clamp((k - 0.30) / 0.42, 0.0, 1.0));
  kh = mix(kh, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)), clamp((k - 0.72) / 0.28, 0.0, 1.0));
  let rand = deck(abs(d + 0.7) - 0.7);
  g = ueber(g, mix(kd, kh, hell) * rand);
  g = ueber(g, dh(vec4<f32>(0.4941, 0.9137, 0.7882, 1.0000), vec4<f32>(0.0000, 0.4745, 0.3569, 1.0000)) * rand * 0.75 * clamp(v.b.w, 0.0, 1.0));
  c = ueber(c, g * da);
  // Im Hellen haelt eine Haarlinie die Scheibe zusammen
  c = ueber(c, voll(vec4<f32>(0.1373, 0.3059, 0.3529, 0.1600)) * deck(abs(d - 0.25) - 0.25) * hell);
  return c * v.p.w;
}

fn rotverlauf(p: vec2<f32>, h: vec2<f32>) -> vec4<f32> {
  let t = strecke(p, h, W145);
  let a = mix(vec4<f32>(0.9608, 0.2784, 0.2941, 1.0000).rgb, vec4<f32>(0.9412, 0.2627, 0.2902, 1.0000).rgb, u.modus.x);
  let e = mix(vec4<f32>(0.7882, 0.0824, 0.1647, 1.0000).rgb, vec4<f32>(0.7725, 0.0706, 0.1647, 1.0000).rgb, u.modus.x);
  let g = vec4<f32>(mix(mix(a, vec4<f32>(0.8745, 0.1412, 0.2000, 1.0000).rgb, clamp(t / 0.42, 0.0, 1.0)), e, clamp((t - 0.42) / 0.58, 0.0, 1.0)), 1.0);
  let f = clamp(1.0 - length((p - vec2<f32>(-0.6 * h.x, -h.y)) / (vec2<f32>(1.5, 1.2) * h)) / 0.72, 0.0, 1.0);
  return rot4(ueber(g, voll(vec4<f32>(1.0000, 0.8078, 0.5294, 0.4200)) * f));
}
// Taste: p.x Glut (dann rot), p.y Zeiger, `druck` 0..1
fn taste_polar(v: V, druck: f32) -> vec4<f32> {
  // Gross ist 48 hoch, klein 36, darunter schrumpfen die Schatten mit
  let gr = clamp((v.mitte.w * 2.0 - 36.0) / 12.0, 0.0, 1.0);
  let f = clamp(min(v.mitte.z, v.mitte.w) / 18.0, 0.35, 1.0);
  let rel = v.rel / (1.0 - 0.025 * druck);
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(rel, h, r);
  let da = deck(d);
  let hell = u.modus.x;
  let glut = v.p.x;
  let hoch = 1.0 - druck;
  let dunkel = dh(vec4<f32>(0.0000, 0.0039, 0.0078, 0.8800), vec4<f32>(0.1804, 0.3647, 0.4157, 0.3400));
  let licht_ = dh(vec4<f32>(0.4902, 0.6824, 0.7373, 0.4000), vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000));
  let naht = dh(vec4<f32>(0.0000, 0.0157, 0.0275, 0.5000), vec4<f32>(0.2196, 0.4235, 0.4784, 0.2000));
  var c = licht_ * heraus(rel, h, r, -mix(vec2<f32>(4.0), vec2<f32>(6.0), gr) * f, mix(10.0, 14.0, gr) * f);
  c = ueber(c, dunkel * heraus(rel, h, r, mix(vec2<f32>(5.0, 6.0), vec2<f32>(8.0, 9.0), gr) * f, mix(12.0, 17.0, gr) * f));
  c = c * hoch * (1.0 - da);
  c = ueber(c, naht * druck * deck(abs(d - 0.25) - 0.25));
  if (d > 1.0) { return c * v.p.w; }
  let t = strecke(rel, h, W145);
  let a = mix(vec4<f32>(0.2392, 0.3882, 0.4275, 1.0000), vec4<f32>(0.9765, 0.9922, 0.9961, 1.0000), hell);
  let b = mix(vec4<f32>(0.0863, 0.1961, 0.2275, 1.0000), vec4<f32>(0.8235, 0.8902, 0.9098, 1.0000), hell);
  // Heraus
  var g = mix(mix(a, b, t), rotverlauf(rel, h), glut);
  g = ueber(g, mix(naht, rot4(voll(vec4<f32>(0.4314, 0.0000, 0.0706, 0.5500))), glut) * hinein(rel, h, r, mix(vec2<f32>(-1.5, -2.0), vec2<f32>(-2.0, -3.0), max(gr, glut)) * f, mix(3.0, 4.0 + 2.0 * glut, gr) * f, 0.0));
  g = ueber(g, voll(vec4<f32>(0.9647, 0.7451, 0.4314, 0.5500)) * glut * hinein(rel, h, r, vec2<f32>(-1.0), 0.0, 0.0));
  g = ueber(g, mix(dh(vec4<f32>(1.0000, 1.0000, 1.0000, 0.4000), vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)), voll(vec4<f32>(1.0000, 0.8784, 0.6471, 0.9500)), glut) * hinein(rel, h, r, vec2<f32>(mix(1.2, 1.5, gr)) * max(f, 0.7), 0.0, 0.0));
  // Hinein
  if (druck > 0.0) {
    var e = mix(mix(b, a, t), rot4(mix(vec4<f32>(0.6627, 0.0588, 0.1373, 1.0000), vec4<f32>(0.8353, 0.1216, 0.1882, 1.0000), t)), glut);
    e = ueber(e, mix(licht_, rot4(voll(vec4<f32>(1.0000, 0.5882, 0.4314, 0.5000))), glut) * hinein(rel, h, r, -mix(vec2<f32>(3.0), vec2<f32>(4.0), gr) * f, mix(7.0, 9.0, gr) * f, 0.0));
    e = ueber(e, mix(dunkel, rot4(voll(vec4<f32>(0.2745, 0.0000, 0.0471, 0.7500))), glut) * hinein(rel, h, r, mix(vec2<f32>(4.0), vec2<f32>(5.0), gr) * f, mix(9.0, 11.0, gr) * f, 0.0));
    g = mix(g, e, druck);
  }
  // Unter der Maus ein Hauch heller
  g = vec4<f32>(g.rgb + (vec3<f32>(1.0) - g.rgb) * v.p.y * hoch * 0.07, g.a);
  return ueber(c, g * da) * v.p.w;
}
// Gewaehlte Zeile
fn wahl_polar(v: V) -> vec4<f32> {
  let d = sd(v.rel, v.mitte.zw, v.art.x);
  var c = dh(vec4<f32>(0.1490, 0.5059, 0.5922, 0.5000), vec4<f32>(0.0000, 0.4745, 0.3569, 0.1700)) * (1.0 + 0.35 * v.p.y);
  c = ueber(c, dh(vec4<f32>(1.0000, 1.0000, 1.0000, 0.1200), vec4<f32>(0.0)) * hinein(v.rel, v.mitte.zw, v.art.x, vec2<f32>(0.0, 1.0), 0.0, 0.0));
  return c * deck(d) * v.p.w;
}
// Was in einer Vertiefung gleitet: rund der weisse Knopf eines Schalters, breit das gewaehlte Feld in Mint
fn kappe_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let rund = h.x < h.y * 1.2;
  var c = select(dh(vec4<f32>(0.4902, 0.6824, 0.7373, 0.4000), vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)) * heraus(v.rel, h, r, vec2<f32>(-2.0), 5.0), vec4<f32>(0.0), rund);
  c = ueber(c, select(dh(vec4<f32>(0.0000, 0.0039, 0.0078, 0.8800), vec4<f32>(0.1804, 0.3647, 0.4157, 0.3400)), voll(vec4<f32>(0.0000, 0.0000, 0.0000, 0.4500)), rund) * heraus(v.rel, h, r, select(vec2<f32>(3.0), vec2<f32>(0.0, 2.0), rund), select(7.0, 4.0, rund)));
  c = c * (1.0 - deck(d));
  let t = strecke(v.rel, h, W145);
  var g = mix(mix(vec4<f32>(0.7176, 0.9490, 0.8706, 1.0000), vec4<f32>(0.4941, 0.9137, 0.7882, 1.0000), t), mix(vec4<f32>(0.1020, 0.5569, 0.4510, 1.0000), vec4<f32>(0.0000, 0.4745, 0.3569, 1.0000), t), u.modus.x);
  if (rund) { g = mix(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000), vec4<f32>(0.8510, 0.8863, 0.8980, 1.0000), t); }
  g = ueber(g, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)) * hinein(v.rel, h, r, vec2<f32>(1.0), 0.0, 0.0) * mix(1.0, 0.45, u.modus.x));
  return ueber(c, vec4<f32>(g.rgb * (1.0 - 0.05 * v.p.z), g.a) * deck(d)) * v.p.w;
}
fn vertieft(rel: vec2<f32>, h: vec2<f32>, r: f32, kraft: f32) -> vec4<f32> {
  let d = sd(rel, h, r);
  let f = clamp(min(h.x, h.y) / 14.0, 0.3, 1.0);
  var g = dh(vec4<f32>(0.0000, 0.0118, 0.0196, 0.5000), vec4<f32>(0.2196, 0.4235, 0.4784, 0.1300)) * kraft;
  g = ueber(g, dh(vec4<f32>(0.6000, 0.7765, 0.8314, 0.1600), vec4<f32>(1.0000, 1.0000, 1.0000, 0.8500)) * hinein(rel, h, r, vec2<f32>(mix(-1.0, -1.5, u.modus.x)), 0.0, 0.0));
  g = ueber(g, dh(vec4<f32>(0.0000, 0.0039, 0.0039, 0.7500), vec4<f32>(0.1020, 0.3098, 0.3647, 0.2400)) * kraft * hinein(rel, h, r, vec2<f32>(3.0) * f, mix(7.0, 6.0, u.modus.x) * f, 0.0));
  return ueber(dh(vec4<f32>(0.0000, 0.0039, 0.0039, 0.4000), vec4<f32>(0.0)) * kraft * deck(abs(d - 0.25) - 0.25), g * deck(d));
}
// Mulde: bunt gefuellt ist es ein eingeschalteter Schalter
fn mulde_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let bunt = smoothstep(0.15, 0.45, max(v.a.r, max(v.a.g, v.a.b)) - min(v.a.r, min(v.a.g, v.a.b))) * smoothstep(0.2, 0.5, v.a.a);
  // `tief` deckt hell nur ein Viertel so stark wie dunkel
  var c = vertieft(v.rel, h, r, clamp(v.a.a / mix(0.4, 0.103, u.modus.x), 0.35, 1.0));
  if (bunt > 0.0) {
    let t = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
    var g = rot4(mix(vec4<f32>(0.6627, 0.0588, 0.1373, 1.0000), vec4<f32>(0.8941, 0.1922, 0.2314, 1.0000), t));
    g = ueber(g, rot4(voll(vec4<f32>(0.2745, 0.0000, 0.0235, 0.6000))) * hinein(v.rel, h, r, vec2<f32>(0.0, 2.0), 4.0, 0.0)) * deck(sd(v.rel, h, r));
    c = mix(c, g, bunt);
  }
  return c * v.p.w;
}
fn balkenrot(t: f32) -> vec3<f32> { return rot_(mix(mix(vec4<f32>(1.0000, 0.4784, 0.4314, 1.0000).rgb, vec4<f32>(0.8902, 0.1490, 0.2118, 1.0000).rgb, clamp(t / 0.55, 0.0, 1.0)), vec4<f32>(0.7882, 0.0824, 0.1647, 1.0000).rgb, clamp((t - 0.55) / 0.45, 0.0, 1.0))); }
// Balken: p.x Wert, p.y Warnung, p.z 1 fuer Messwerte in der Zweitfarbe
fn rinne_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  var c = vertieft(v.rel, h, h.y, 1.0);
  let bis = v.p.x * 2.0 * h.x;
  let hi = vec2<f32>(max(bis * 0.5, h.y), h.y);
  let q = v.rel - vec2<f32>(-h.x + hi.x, 0.0);
  let t = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
  let farbe = mix(balkenrot(t), mix(vec4<f32>(0.4941, 0.9137, 0.7882, 1.0000).rgb, vec4<f32>(0.0000, 0.4745, 0.3569, 1.0000).rgb, u.modus.x), v.p.z * (1.0 - step(0.5, v.p.y)));
  c = ueber(c, vec4<f32>(farbe, 1.0) * deck(sd(q, hi, h.y)) * step(0.002, v.p.x));
  return c * v.p.w;
}
// Schatten und Rahmen des Bildschirms, innen bleibt die Roehre
fn rahmen_polar(v: V, d: f32) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  var c = dh(vec4<f32>(0.4902, 0.6824, 0.7373, 0.4000), vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)) * heraus(v.rel, h, r, vec2<f32>(-4.0), 12.0);
  c = ueber(c, dh(vec4<f32>(0.0000, 0.0039, 0.0078, 0.8800), vec4<f32>(0.1804, 0.3647, 0.4157, 0.3400)) * heraus(v.rel, h, r, vec2<f32>(7.0, 9.0), 20.0)) * (1.0 - deck(d));
  let t = strecke(v.rel, h, W150);
  var g = mix(vec4<f32>(0.2941, 0.4118, 0.4431, 1.0000), vec4<f32>(0.0902, 0.1647, 0.1843, 1.0000), clamp(t / 0.16, 0.0, 1.0));
  g = mix(g, vec4<f32>(0.0392, 0.0980, 0.1137, 1.0000), clamp((t - 0.16) / 0.68, 0.0, 1.0));
  g = mix(g, vec4<f32>(0.1490, 0.2588, 0.2902, 1.0000), clamp((t - 0.84) / 0.16, 0.0, 1.0));
  g = ueber(g, voll(vec4<f32>(0.0000, 0.0000, 0.0000, 0.4000)) * hinein(v.rel, h, r, vec2<f32>(-1.0), 0.0, 0.0));
  g = ueber(g, voll(vec4<f32>(1.0000, 0.9255, 0.8039, 0.5500)) * hinein(v.rel, h, r, vec2<f32>(1.0), 0.0, 0.0));
  return ueber(c, g * deck(d));
}
// Was auf den oberen Kanten liegt: a.x Jahreszeit (1 Winter, 2 Fruehling, 4 Herbst), a.y Nummer der Farbe, a.z Groesse, a.w Winkel
fn liegt(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  if (v.a.x < 1.5) {
    // Schnee, die Kante der Kachel liegt bei y = 1
    let b = 2.0 * h.x;
    let f = clamp(v.rel.x / b + 0.5, 0.0, 1.0);
    let ph = v.a.w;
    let bogen = sin(3.1415927 * f);
    let oben = 2.0 - v.a.z * pow(bogen, 0.42) * (0.74 + 0.17 * sin(f * b / 19.0 + ph) + 0.09 * sin(f * b / 7.0 + ph * 2.0));
    let unten = 2.2 + min(2.2, b * 0.02) * bogen * (0.7 + 0.3 * sin(f * b * 0.15 + ph));
    let da = clamp((v.rel.y - oben) * u.ppp + 0.5, 0.0, 1.0) * clamp((unten - v.rel.y) * u.ppp + 0.5, 0.0, 1.0);
    let t = clamp((v.rel.y - 1.0 + v.a.z) / (v.a.z + 3.4), 0.0, 1.0);
    let farbe = mix(mix(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000).rgb, vec4<f32>(0.9529, 0.9686, 1.0000, 1.0000).rgb, clamp(t / 0.6, 0.0, 1.0)), mix(vec4<f32>(0.8118, 0.8588, 0.9412, 1.0000).rgb, vec4<f32>(0.8353, 0.8745, 0.9373, 1.0000).rgb, u.modus.x), clamp((t - 0.6) / 0.4, 0.0, 1.0));
    let sc = smoothstep(oben - 0.5, oben + 2.0, v.rel.y) * (1.0 - smoothstep(unten - 0.5, unten + 2.5, v.rel.y)) * smoothstep(0.0, 0.04, bogen);
    return ueber(dh(vec4<f32>(0.0000, 0.0000, 0.0000, 0.4500), vec4<f32>(0.2745, 0.3529, 0.5098, 0.4000)) * sc, vec4<f32>(farbe, 1.0) * da) * v.p.w;
  }
  let w = v.a.w;
  let q = vec2<f32>(v.rel.x * cos(w) + v.rel.y * sin(w), -v.rel.x * sin(w) + v.rel.y * cos(w));
  let sw = v.rel - vec2<f32>(1.5, 2.5);
  let qs = vec2<f32>(sw.x * cos(w) + sw.y * sin(w), -sw.x * sin(w) + sw.y * cos(w));
  let nr = i32(v.a.y);
  let k = 1.0 / v.a.z;
  var c: vec4<f32>;
  var sc: f32;
  if (v.a.x > 2.5) {
    c = laubblatt(q * 42.0 * k, nr, 42.0 * k / u.ppp);
    sc = laubblatt(qs * 42.0 * k, nr, 42.0 * k * 5.0).a;
  } else if (nr > 2) {
    c = bluete(q * k, k / u.ppp);
    sc = bluete(qs * k, k * 5.0).a;
  } else {
    c = bluetenblatt(q * vec2<f32>(1.0, 1.25) * 42.0 * k, nr, 42.0 * k / u.ppp);
    sc = bluetenblatt(qs * vec2<f32>(1.0, 1.25) * 42.0 * k, nr, 42.0 * k * 5.0).a;
  }
  return ueber(vec4<f32>(0.0, 0.0, 0.0, 0.42 * sc), c) * v.p.w;
}
