// Werkstoffe des Stils „Polarlicht“: Glas, Tasten, Vertiefungen. Die Farben stehen in looks.rs und kommen als u.st.…
// Davor stehen ton.wgsl und laub.wgsl, danach form.wgsl. `u.relief.w` ist 1, wenn er gilt.
fn polar_an() -> bool { return u.relief.w > 0.5; }
// Dunkel und hell, vormultipliziert
fn dh(d: vec4<f32>, h: vec4<f32>) -> vec4<f32> { return mix(voll(d), voll(h), u.modus.x); }
// Das Rot dreht im Farbkreis mit dem gewaehlten Farbton, 0 ist das Apfelrot des Entwurfs. Die Looks aus looks.rs bringen ihre Hauptfarbe fertig mit
fn rot_(c: vec3<f32>) -> vec3<f32> {
  let hoch = max(c.r, max(c.g, c.b));
  let nied = min(c.r, min(c.g, c.b));
  let d = hoch - nied;
  if (d < 0.00001 || u.st.dreh.x == 0.0) { return c; }
  var t = (c.r - c.g) / d + 4.0;
  if (hoch == c.r) { t = (c.g - c.b) / d; } else if (hoch == c.g) { t = (c.b - c.r) / d + 2.0; }
  let f = fract(t / 6.0 + u.st.dreh.x + 1.0);
  return nied + d * clamp(abs(fract(vec3<f32>(f, f + 0.6666667, f + 0.3333333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}
// Im Ton des Looks, `an` 0: bleibt, wie es ist
fn ton4(c: vec4<f32>, an: f32) -> vec4<f32> {
  if (c.a < 0.0005) { return c; }
  return vec4<f32>(ton3(c.rgb / c.a, u.ton.xyz * an) * c.a, c.a);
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
  var c = u.st.glas_schatten * heraus(v.rel, h, r, vec2<f32>(0.0, 12.0), 26.0) * min(v.p.x * 1.6, 1.0) * (1.0 - da);
  if (d > 1.0) { return ton4(c, 1.0) * v.p.w; }
  let t = strecke(v.rel, h, W165 * u.st.licht.xy);
  let m = mix(0.46, 0.48, hell);
  var g = mix(mix(u.st.glas_a, u.st.glas_b, clamp(t / m, 0.0, 1.0)), u.st.glas_c, clamp((t - m) / (1.0 - m), 0.0, 1.0));
  // Liegt die Scheibe ueber anderem, ist sie dicht. Manche Looks haben hinter jeder Scheibe das weiche Bild
  let dicht = max(v.c.x, u.st.glas_decke.w);
  if (dicht > 0.0) { g = ueber(vec4<f32>(mix(milch(v.pkt, u.st.licht.w), u.st.glas_decke.rgb, 0.90 * v.c.x / dicht), 1.0) * dicht, g); }
  g = ueber(g, u.st.glanz_unten * fleck(v.rel, vec2<f32>(0.76 * h.x, h.y), vec2<f32>(240.0, 60.0)));
  g = ueber(g, u.st.glanz_oben * fleck(v.rel, vec2<f32>(-0.70 * h.x, -h.y), vec2<f32>(260.0, 70.0)));
  g = ueber(g, u.st.glas_saum * hinein(v.rel, h, r, vec2<f32>(0.0), 0.0, 4.0));
  g = ueber(g, u.st.innen_unten * hinein(v.rel, h, r, vec2<f32>(0.0, mix(-16.0, -22.0, hell)), mix(22.0, 30.0, hell), mix(-18.0, -22.0, hell)));
  g = ueber(g, u.st.innen_oben * hinein(v.rel, h, r, vec2<f32>(0.0, mix(16.0, 20.0, hell)), mix(22.0, 26.0, hell), mix(-19.0, -20.0, hell)));
  // Kante: nur der Rand, das Licht kommt von oben links oder von der Sonne
  let k = strecke(v.rel, h, W135 * u.st.licht.xy);
  var ka = mix(u.st.kante_0, u.st.kante_1, clamp(k / 0.09, 0.0, 1.0));
  ka = mix(ka, u.st.kante_2, clamp((k - 0.09) / 0.21, 0.0, 1.0));
  ka = mix(ka, u.st.kante_3, clamp((k - 0.30) / 0.32, 0.0, 1.0));
  ka = mix(ka, u.st.kante_4, clamp((k - 0.62) / 0.10, 0.0, 1.0));
  ka = mix(ka, u.st.kante_5, clamp((k - 0.72) / 0.16, 0.0, 1.0));
  ka = mix(ka, u.st.kante_6, clamp((k - 0.88) / 0.12, 0.0, 1.0));
  let rand = deck(abs(d + 0.5 * u.st.licht.z) - 0.5 * u.st.licht.z);
  g = ueber(g, ka * rand);
  g = ueber(g, u.st.kante_wahl * rand * 0.75 * clamp(v.b.w, 0.0, 1.0));
  c = ueber(c, g * da);
  // Im Hellen haelt eine Haarlinie die Scheibe zusammen
  c = ueber(c, u.st.haarlinie * deck(abs(d - 0.25) - 0.25));
  return ton4(c, 1.0) * v.p.w;
}

fn rotverlauf(p: vec2<f32>, h: vec2<f32>) -> vec4<f32> {
  let t = strecke(p, h, W145 * u.st.licht.xy);
  let g = mix(mix(u.st.rot_a, u.st.rot_b, clamp(t / 0.42, 0.0, 1.0)), u.st.rot_c, clamp((t - 0.42) / 0.58, 0.0, 1.0));
  let f = clamp(1.0 - length((p - vec2<f32>(-0.6 * h.x * u.st.licht.x, -h.y)) / (vec2<f32>(1.5, 1.2) * h)) / 0.72, 0.0, 1.0);
  return rot4(ueber(g, u.st.rot_fleck * f));
}
// Wie sehr die Kante zum Licht zeigt, 0 bis 1
fn zum_licht(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
  let q = abs(p) - h + r;
  let m = max(q, vec2<f32>(0.0));
  let n = select(select(vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), q.x > q.y), m / max(length(m), 0.001), length(m) > 0.001) * sign(p);
  return clamp(dot(n, -normalize(W145 * u.st.licht.xy)), 0.0, 1.0);
}
// Was die Taste unter sich wirft
fn taste_schatten(p: vec2<f32>, h: vec2<f32>, r: f32, f: f32, gr: f32) -> vec4<f32> {
  let c = u.st.taste_licht * heraus(p, h, r, -vec2<f32>(3.0) * u.st.licht.xy * f, 9.0 * f);
  return ueber(c, u.st.taste_schatten * heraus(p, h, r, vec2<f32>(3.5, 6.0) * u.st.licht.xy * f, mix(15.0, 20.0, gr) * f));
}
// Die Taste selbst, solange sie nicht gedrueckt ist
fn taste_oben(p: vec2<f32>, h: vec2<f32>, r: f32, f: f32, gr: f32, glut: f32, a: vec4<f32>, b: vec4<f32>, naht: vec4<f32>) -> vec4<f32> {
  let d = sd(p, h, r);
  var g = mix(mix(a, b, strecke(p, h, W145 * u.st.licht.xy)), rotverlauf(p, h), glut);
  g = ueber(g, mix(naht, rot4(u.st.rot_tief), glut) * hinein(p, h, r, mix(vec2<f32>(-1.5, -2.0), vec2<f32>(-2.0, -3.0), max(gr, glut)) * u.st.licht.xy * f, mix(3.0, 4.0 + 2.0 * glut, gr) * f, 0.0));
  g = ueber(g, u.st.rot_saum * glut * hinein(p, h, r, -u.st.licht.xy, 0.0, 0.0));
  return ueber(g, mix(u.st.taste_glanz, u.st.rot_glanz, glut) * deck(abs(d + 0.65) - 0.65) * smoothstep(0.0, 0.95, zum_licht(p, h, r)));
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
  let glut = v.p.x;
  let hoch = 1.0 - druck;
  var c = taste_schatten(rel, h, r, f, gr) * hoch * (1.0 - da);
  c = ueber(c, u.st.taste_naht * druck * deck(abs(d - 0.25) - 0.25));
  c = ton4(c, 1.0);
  if (d > 1.0) { return c * v.p.w; }
  let t = strecke(rel, h, W145 * u.st.licht.xy);
  var g = taste_oben(rel, h, r, f, gr, glut, u.st.taste_a, u.st.taste_b, u.st.taste_naht);
  // Hinein
  if (druck > 0.0) {
    var e = mix(mix(u.st.taste_b, u.st.taste_a, t), rot4(mix(u.st.rot_druck_a, u.st.rot_druck_b, t)), glut);
    e = ueber(e, mix(u.st.druck_licht, rot4(u.st.rot_druck_licht), glut) * hinein(rel, h, r, -mix(vec2<f32>(3.0), vec2<f32>(4.0), gr) * u.st.licht.xy * f, mix(7.0, 9.0, gr) * f, 0.0));
    e = ueber(e, mix(u.st.druck_dunkel, rot4(u.st.rot_druck_dunkel), glut) * hinein(rel, h, r, mix(vec2<f32>(4.0), vec2<f32>(5.0), gr) * u.st.licht.xy * f, mix(9.0, 11.0, gr) * f, 0.0));
    g = mix(g, e, druck);
  }
  // Unter der Maus ein Hauch heller
  g = vec4<f32>(g.rgb + (vec3<f32>(1.0) - g.rgb) * v.p.y * hoch * 0.07, g.a);
  return ueber(c, mix(ton4(g, 1.0), g, glut) * da) * v.p.w;
}
// Gewaehlte Zeile
fn wahl_polar(v: V) -> vec4<f32> {
  let d = sd(v.rel, v.mitte.zw, v.art.x);
  var c = u.st.wahl * (1.0 + 0.35 * v.p.y);
  c = ueber(c, u.st.wahl_saum * hinein(v.rel, v.mitte.zw, v.art.x, vec2<f32>(0.0, 1.0), 0.0, 0.0));
  return ton4(c, 1.0) * deck(d) * v.p.w;
}
// Was in einer Vertiefung gleitet: rund der weisse Knopf eines Schalters, breit das gewaehlte Feld in Mint
fn kappe_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let rund = h.x < h.y * 1.2;
  var c = select(u.st.taste_licht * heraus(v.rel, h, r, -2.0 * u.st.licht.xy, 5.0), vec4<f32>(0.0), rund);
  c = ueber(c, select(u.st.kappe_schatten, vec4<f32>(0.0, 0.0, 0.0, 0.45), rund) * heraus(v.rel, h, r, select(3.0 * u.st.licht.xy, vec2<f32>(0.0, 2.0), rund), select(7.0, 4.0, rund)));
  c = c * (1.0 - deck(d));
  let t = strecke(v.rel, h, W145 * u.st.licht.xy);
  var g = mix(u.st.kappe_a, u.st.kappe_b, t);
  if (rund) { g = mix(u.st.knauf_a, u.st.knauf_b, t); }
  g = ueber(g, voll(vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000)) * hinein(v.rel, h, r, u.st.licht.xy, 0.0, 0.0) * mix(1.0, 0.45, u.modus.x));
  return ton4(ueber(c, vec4<f32>(g.rgb * (1.0 - 0.05 * v.p.z), g.a) * deck(d)), 1.0) * v.p.w;
}
fn vertieft(rel: vec2<f32>, h: vec2<f32>, r: f32, kraft: f32) -> vec4<f32> {
  let d = sd(rel, h, r);
  let f = clamp(min(h.x, h.y) / 14.0, 0.3, 1.0);
  var g = u.st.mulde * kraft;
  g = ueber(g, u.st.mulde_licht * hinein(rel, h, r, mix(-1.0, -1.5, u.modus.x) * u.st.licht.xy, 0.0, 0.0));
  g = ueber(g, u.st.mulde_schatten * kraft * hinein(rel, h, r, 3.0 * u.st.licht.xy * f, mix(7.0, 6.0, u.modus.x) * f, 0.0));
  return ton4(ueber(u.st.mulde_saum * kraft * deck(abs(d - 0.25) - 0.25), g * deck(d)), 1.0);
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
    var g = rot4(mix(u.st.rot_druck_a, u.st.schalter_b, t));
    g = ueber(g, rot4(u.st.schalter_schatten) * hinein(v.rel, h, r, vec2<f32>(0.0, 2.0), 4.0, 0.0)) * deck(sd(v.rel, h, r));
    c = mix(c, g, bunt);
  }
  return c * v.p.w;
}
fn balkenrot(t: f32) -> vec3<f32> { return rot_(mix(mix(u.st.balken_a.rgb, u.st.balken_b.rgb, clamp(t / 0.55, 0.0, 1.0)), u.st.balken_c.rgb, clamp((t - 0.55) / 0.45, 0.0, 1.0))); }
// Balken: p.x Wert, p.y Warnung, p.z 1 fuer Messwerte in der Zweitfarbe
fn rinne_polar(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  var c = vertieft(v.rel, h, h.y, 1.0);
  let bis = v.p.x * 2.0 * h.x;
  let hi = vec2<f32>(max(bis * 0.5, h.y), h.y);
  let q = v.rel - vec2<f32>(-h.x + hi.x, 0.0);
  let t = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
  let farbe = mix(balkenrot(t), ton3(u.st.zweit.rgb, u.ton.xyz), v.p.z * (1.0 - step(0.5, v.p.y)));
  c = ueber(c, vec4<f32>(farbe, 1.0) * deck(sd(q, hi, h.y)) * step(0.002, v.p.x));
  return c * v.p.w;
}
// Schatten und Rahmen des Bildschirms, innen bleibt die Roehre
fn rahmen_polar(v: V, d: f32) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  // Licht und Schatten wie bei den Tasten
  var c = u.st.rahmen_schatten * heraus(v.rel, h, r, vec2<f32>(2.0, 10.0) * u.st.licht.xy, 24.0);
  c = ueber(c, u.st.rahmen_nah * heraus(v.rel, h, r, vec2<f32>(0.6, 2.6) * u.st.licht.xy, 6.0)) * (1.0 - deck(d));
  let t = strecke(v.rel, h, W165 * u.st.licht.xy);
  var g = mix(u.st.rahmen_a, u.st.rahmen_b, clamp(t / 0.16, 0.0, 1.0));
  g = mix(g, u.st.rahmen_c, clamp((t - 0.16) / 0.68, 0.0, 1.0));
  g = mix(g, u.st.rahmen_d, clamp((t - 0.84) / 0.16, 0.0, 1.0));
  g = ueber(g, u.st.rahmen_naht * hinein(v.rel, h, r, -u.st.licht.xy, 0.0, 0.0));
  g = ueber(g, u.st.rahmen_licht * hinein(v.rel, h, r, u.st.licht.xy, 0.0, 0.0));
  return ton4(ueber(c, g * deck(d)), 1.0);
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
