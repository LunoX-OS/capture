// Alle Werkstoffe der Oberflaeche: Glas, Mulden, Drehregler, Schieberegler, Bildroehre.
// Jede Form ist ein Rechteck mit Rand, die Gestalt entsteht hier aus Abstandsfunktionen.
// Farben sind wie in CSS gammakodiert, Werte ueber 1 leuchten (daraus wird der Schein).

struct Bild {
  groesse: vec2<f32>,   // Pixel
  ppp: f32,             // Pixel je Punkt
  zeit: f32,
  zeiger: vec2<f32>,    // Punkte
  zeiger_an: f32,
  phase: f32,
  roehre: vec4<f32>,    // Einschalten 0..1, Lichtband 0..1, Tiefe des Reliefs, Truebung der Scheiben
  modus: vec4<f32>,     // hell 0..1, Farbton 0..1, Kraft der Roehre (1 normal), Warnfarbe gelb statt rot
  relief: vec4<f32>,    // Wo das Licht herkommt (x, y), Glanz der Kanten (1 normal), 1 in „Polarlicht“
  ton: vec4<f32>,       // Welcher Look auf dem Grund von „Polarlicht“ liegt, siehe ton.wgsl
  st: Stoffe,           // Alle Farben des Looks, aus looks.rs
};
@group(0) @binding(0) var<uniform> u: Bild;
@group(0) @binding(1) var scharf: texture_2d<f32>;
@group(0) @binding(2) var weich: texture_2d<f32>;
@group(0) @binding(3) var s: sampler;
@group(0) @binding(4) var schirmbild: texture_2d<f32>;

struct V {
  @builtin(position) pos: vec4<f32>,
  @location(0) rel: vec2<f32>,
  @location(1) pkt: vec2<f32>,
  @location(2) @interpolate(flat) mitte: vec4<f32>,
  @location(3) @interpolate(flat) art: vec4<f32>,
  @location(4) @interpolate(flat) a: vec4<f32>,
  @location(5) @interpolate(flat) b: vec4<f32>,
  @location(6) @interpolate(flat) c: vec4<f32>,
  @location(7) @interpolate(flat) p: vec4<f32>,
  @location(8) @interpolate(flat) clip: vec4<f32>,
};

@vertex fn vs(@builtin(vertex_index) i: u32,
  @location(0) mitte: vec4<f32>, @location(1) art: vec4<f32>, @location(2) a: vec4<f32>, @location(3) b: vec4<f32>,
  @location(4) c: vec4<f32>, @location(5) p: vec4<f32>, @location(6) clip: vec4<f32>) -> V {
  var o: V;
  let ecke = vec2<f32>(f32(i & 1u) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
  o.rel = ecke * (mitte.zw + art.w);
  o.pkt = mitte.xy + o.rel;
  let n = o.pkt * u.ppp / u.groesse;
  o.pos = vec4<f32>(n.x * 2.0 - 1.0, 1.0 - n.y * 2.0, 0.0, 1.0);
  o.mitte = mitte; o.art = art; o.a = a; o.b = b; o.c = c; o.p = p; o.clip = clip;
  return o;
}

// ---------- Werkzeug ----------
// Alles Warme rueckt an den gewaehlten Farbton heran, Saettigung und Helligkeit bleiben (wie in palette.rs)
fn drehen(c: vec3<f32>, h: f32) -> vec3<f32> {
  let hoch = max(c.r, max(c.g, c.b));
  let nied = min(c.r, min(c.g, c.b));
  let d = hoch - nied;
  if (d < 0.00001) { return c; }
  var t = (c.r - c.g) / d + 4.0;
  if (hoch == c.r) { t = (c.g - c.b) / d; } else if (hoch == c.g) { t = (c.b - c.r) / d + 2.0; }
  let ab = t / 6.0 - 0.0555556;
  let f = fract((ab - round(ab)) * 0.35 + h + 1.0);
  return nied + d * clamp(abs(fract(vec3<f32>(f, f + 0.6666667, f + 0.3333333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
}
// Alles Warme laeuft hier durch
fn warm(c: vec3<f32>) -> vec3<f32> { return drehen(c, u.st.dreh.y); }
// Die Bildroehre darf anders leuchten als der Rest
fn leucht(c: vec3<f32>) -> vec3<f32> { return drehen(c, u.st.dreh.z); }
fn sd(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
  let q = abs(p) - h + r;
  let m = max(q, vec2<f32>(0.0));
  // Ecken laufen etwas weicher in die Kanten aus als ein Kreisbogen; Pillen und Kreise bleiben rund
  var l = length(m);
  if (r < min(h.x, h.y) - 0.6) { l = pow(pow(m.x, 2.45) + pow(m.y, 2.45), 1.0 / 2.45); }
  return min(max(q.x, q.y), 0.0) + l - r;
}
fn richtung(p: vec2<f32>, h: vec2<f32>, r: f32) -> vec2<f32> {
  let e = 0.6;
  let g = vec2<f32>(sd(p + vec2<f32>(e, 0.0), h, r) - sd(p - vec2<f32>(e, 0.0), h, r), sd(p + vec2<f32>(0.0, e), h, r) - sd(p - vec2<f32>(0.0, e), h, r));
  return g / max(length(g), 0.0001);
}
fn deck(d: f32) -> f32 { return clamp(0.5 - d * u.ppp, 0.0, 1.0); }
fn deckw(d: f32, w: f32) -> f32 { return clamp(0.5 - d / w, 0.0, 1.0); }
fn ueber(unten: vec4<f32>, oben: vec4<f32>) -> vec4<f32> { return oben + unten * (1.0 - oben.a); }
fn voll(c: vec4<f32>) -> vec4<f32> { return vec4<f32>(c.rgb * c.a, c.a); }
fn schatten(d: f32, w: f32) -> f32 { let x = clamp(0.5 - d / (2.0 * w), 0.0, 1.0); return x * x * (3.0 - 2.0 * x); }
fn zufall(p0: vec2<f32>) -> f32 {
  // Ganzzahlig gerechnet: sonst rundet die Grafikkarte an den Zellgrenzen verschieden und es entstehen Kanten
  var q = vec2<u32>(bitcast<u32>(i32(p0.x)), bitcast<u32>(i32(p0.y))) * 1664525u + 1013904223u;
  q.x = q.x + q.y * 1664525u;
  q.y = q.y + q.x * 1664525u;
  q = q ^ (q >> vec2<u32>(16u));
  q.x = q.x + q.y * 1664525u;
  q.y = q.y + q.x * 1664525u;
  q = q ^ (q >> vec2<u32>(16u));
  return f32(q.x >> 8u) / 16777216.0;
}
fn rausch(p: vec2<f32>) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(zufall(i), zufall(i + vec2<f32>(1.0, 0.0)), f.x), mix(zufall(i + vec2<f32>(0.0, 1.0)), zufall(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
fn saettigen(c: vec3<f32>, k: f32) -> vec3<f32> { let l = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); return max(vec3<f32>(l) + (c - l) * k, vec3<f32>(0.0)); }
fn plasma(t: f32) -> vec3<f32> {
  if (polar_an()) { return balkenrot(0.75 - 0.75 * t); }
  let a = vec3<f32>(1.0, 0.824, 0.478);
  let b = vec3<f32>(1.0, 0.541, 0.180);
  let c = vec3<f32>(1.0, 0.239, 0.431);
  let d = vec3<f32>(0.690, 0.302, 1.0);
  if (t < 0.38) { return warm(mix(a, b, t / 0.38)); }
  if (t < 0.82) { return warm(mix(b, c, (t - 0.38) / 0.44)); }
  return warm(mix(c, d, (t - 0.82) / 0.18));
}
// Weichgezeichneter Grund; stufe 0 ist die halbe Aufloesung
fn milch(pkt: vec2<f32>, stufe: f32) -> vec3<f32> {
  let uv = pkt * u.ppp / u.groesse;
  let e = exp2(stufe) * 1.25 / u.groesse;
  var c = textureSampleLevel(weich, s, uv, stufe).rgb * 0.28;
  c = c + textureSampleLevel(weich, s, uv + e * vec2<f32>(0.9, 0.35), stufe).rgb * 0.18;
  c = c + textureSampleLevel(weich, s, uv + e * vec2<f32>(-0.35, 0.9), stufe).rgb * 0.18;
  c = c + textureSampleLevel(weich, s, uv + e * vec2<f32>(-0.9, -0.35), stufe).rgb * 0.18;
  c = c + textureSampleLevel(weich, s, uv + e * vec2<f32>(0.35, -0.9), stufe).rgb * 0.18;
  return c;
}
fn klarsicht(pkt: vec2<f32>) -> vec3<f32> { return textureSampleLevel(scharf, s, pkt * u.ppp / u.groesse, 0.0).rgb; }
fn zeigernaehe(pkt: vec2<f32>, r: f32) -> f32 { let d = (pkt - u.zeiger) / r; return exp(-dot(d, d) * 2.2) * u.zeiger_an; }

// ---------- 0 Flaeche: Verlauf a nach b, Rand c, p = Randbreite, Schein-Radius, Schein-Staerke, Deckkraft ----------
fn flaeche(v: V) -> vec4<f32> {
  let d = sd(v.rel, v.mitte.zw, v.art.x);
  let t = clamp(v.rel.y / (2.0 * v.mitte.w) + 0.5, 0.0, 1.0);
  var c = voll(mix(v.a, v.b, t)) * deck(d);
  if (v.p.x > 0.0) { c = ueber(c, voll(v.c) * deck(abs(d + v.p.x * 0.5) - v.p.x * 0.5)); }
  if (v.p.y > 0.0 && d > -1.0) {
    let g = exp(-max(d, 0.0) / v.p.y * 2.6) * v.p.z * (1.0 - deck(d));
    c = c + vec4<f32>(mix(v.a.rgb, v.b.rgb, t) * g, g * 0.35);
  }
  return c * v.p.w;
}

// ---------- 1 Glas: a = Toenung, b.x Randbreite, b.y Brechung, b.z Truebung, b.w Hervorhebung, p.x Schatten, p.w Deckkraft ----------
fn glas(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let hell = u.modus.x;
  var c = vec4<f32>(0.0);
  // Schlagschatten: faellt nach unten, liegt unter der Scheibe
  if (v.p.x > 0.0) {
    let ds = sd(v.rel - vec2<f32>(0.0, 14.0), h - vec2<f32>(9.0, 6.0), r);
    let k = schatten(ds, 24.0) * v.p.x * (1.0 - deck(d + 1.0)) * mix(1.0, 0.42, hell);
    c = vec4<f32>(vec3<f32>(0.20, 0.10, 0.06) * k * hell, k);
  }
  if (d > 1.0) { return c * v.p.w; }
  let n = richtung(v.rel, h, r);
  // Gewoelbter Rand: nach aussen immer staerker gebrochen, innen plan
  let w = min(v.b.x, min(h.x, h.y));
  let t = clamp(1.0 + d / w, 0.0, 1.0);
  let bogen = 1.0 - sqrt(max(1.0 - t * t, 0.0));
  let zug = -n * bogen * v.b.y;
  let trueb = mix(v.b.z, max(v.b.z - 2.2, 0.0), smoothstep(0.15, 0.9, t));
  var g: vec3<f32>;
  if (t > 0.02) {
    // Leichte Farbsaeume wie bei echtem Glas
    g = vec3<f32>(milch(v.pkt + zug * 0.93, trueb).r, milch(v.pkt + zug, trueb).g, milch(v.pkt + zug * 1.07, trueb).b);
  } else {
    g = milch(v.pkt, trueb);
  }
  g = saettigen(g, mix(1.10, 1.45, t)) * mix(mix(0.78, 1.25, t * t), mix(1.0, 1.04, t * t), hell);
  // Toenung: in der Mitte ruhig (Schrift bleibt lesbar), am Rand klar
  let ton = v.a.a * mix(1.0, 0.36, smoothstep(0.20, 1.0, t));
  g = mix(g, v.a.rgb, ton);
  // Schimmer auf der Flaeche
  let dir = vec2<f32>(0.259, 0.966);
  let l1 = clamp(dot(v.rel, dir) / dot(h, dir) * 0.5 + 0.5, 0.0, 1.0);
  let sch = mix(mix(0.078, 0.018, clamp(l1 / 0.45, 0.0, 1.0)), 0.050, clamp((l1 - 0.45) / 0.55, 0.0, 1.0));
  g = g + (1.0 - g) * sch;
  // Licht, das unten in der Scheibe haengen bleibt
  let unten = smoothstep(h.y - min(h.y, 46.0), h.y, v.rel.y);
  g = g + vec3<f32>(1.0, 0.86, 0.74) * unten * unten * 0.040;
  // Zeigerlicht in der Scheibe
  let nah = zeigernaehe(v.pkt, 230.0);
  g = g + warm(vec3<f32>(1.0, 0.60, 0.28)) * nah * (0.055 + 0.05 * v.b.w) * (1.0 - hell);
  g = mix(g, warm(vec3<f32>(1.0, 0.66, 0.36)), nah * (0.16 + 0.10 * v.b.w) * hell);
  g = g + warm(vec3<f32>(1.0, 0.70, 0.42)) * v.b.w * 0.045 * (1.0 - hell);
  c = ueber(c, vec4<f32>(g, 1.0) * deck(d));
  // Im Hellen haelt eine dunkle Haarlinie die Scheibe zusammen
  c = ueber(c, vec4<f32>(0.10, 0.05, 0.03, 1.0) * deck(abs(d - 0.3) - 0.5) * 0.17 * hell);
  // Kante: ein Haar breit, Licht von oben links, Gegenlicht unten rechts
  let g2 = clamp(dot(v.rel, vec2<f32>(0.5, 0.866)) / dot(h, vec2<f32>(0.5, 0.866)) * 0.5 + 0.5, 0.0, 1.0);
  var k = 0.0;
  if (g2 < 0.22) { k = mix(0.50, 0.15, g2 / 0.22); } else if (g2 < 0.6) { k = mix(0.15, 0.075, (g2 - 0.22) / 0.38); } else { k = mix(0.075, 0.30, (g2 - 0.6) / 0.4); }
  let linie = deck(abs(d + 0.6) - 0.6);
  var kante = vec3<f32>(1.0) * k;
  let nahk = zeigernaehe(v.pkt, 190.0);
  kante = kante * mix(1.0, 1.7, hell) + mix(warm(vec3<f32>(1.0, 0.42, 0.18)), vec3<f32>(1.0, 0.82, 0.62), nahk) * nahk * 0.95;
  kante = kante + warm(vec3<f32>(1.0, 0.58, 0.24)) * v.b.w * 0.55;
  c = vec4<f32>(c.rgb + kante * linie * (1.0 - 0.25 * c.rgb), c.a);
  // Zweite, weiche Lichtlinie innen: gibt der Scheibe Dicke
  let innen = exp(-pow((d + 3.6) / 1.9, 2.0)) * max(dot(n, vec2<f32>(-0.45, -0.89)), 0.0);
  let innen2 = exp(-pow((d + 3.0) / 1.6, 2.0)) * max(dot(n, vec2<f32>(0.55, 0.83)), 0.0);
  c = vec4<f32>(c.rgb + vec3<f32>(1.0, 0.97, 0.94) * (innen * 0.105 + innen2 * 0.055) * deck(d), c.a);
  return c * v.p.w;
}

// ---------- 2 Mulde: a = Fuellung, p.x Tiefe, p.w Deckkraft ----------
fn mulde(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let t = v.p.x;
  var c = voll(v.a);
  let ob = sd(v.rel - vec2<f32>(t * 0.55, t * 0.9), h, r);
  let dunkel = smoothstep(-t * 1.9, t * 0.4, ob);
  c = ueber(c, vec4<f32>(vec3<f32>(0.12, 0.06, 0.03) * dunkel * 0.24 * u.modus.x, dunkel * mix(0.62, 0.24, u.modus.x)));
  let un = sd(v.rel + vec2<f32>(t * 0.35, t * 0.5), h, r);
  let hell = smoothstep(-t * 0.9, t * 0.5, un) * (1.0 - dunkel);
  c = vec4<f32>(c.rgb + vec3<f32>(1.0, 0.93, 0.87) * hell * mix(0.055, 0.30, u.modus.x) * c.a, c.a);
  c = c * deck(d);
  // Lichtkante unten rechts ausserhalb
  let n = richtung(v.rel, h, r);
  let l = deck(abs(d - 0.5) - 0.5) * max(dot(n, vec2<f32>(0.5, 0.86)), 0.0);
  c = c + vec4<f32>(vec3<f32>(1.0) * l * 0.16, l * 0.05);
  return c * v.p.w;
}

// ---------- 3 Drehregler: p.x Wert 0..100, p.y Hervorhebung, p.z veraltet, p.w Deckkraft ----------
fn drehregler(v: V) -> vec4<f32> {
  let k = 60.0 / v.mitte.z;
  let x = v.rel * k;
  let aa = k / u.ppp;
  let wert = clamp(v.p.x, 0.0, 100.0);
  let alt = v.p.z;
  // Stellknoepfe warnen nicht: ganz aufgedreht ist dort nichts Schlimmes
  let warnt = 1.0 - v.a.x;
  var c = vec4<f32>(0.0);
  // Schale: weich in die Scheibe gedrueckt
  let ds = length(x) - 50.0;
  let so = schatten(length(x - vec2<f32>(-3.0, -4.0)) - 47.0, 7.0);
  let mul = deckw(ds, aa * 1.4);
  c = vec4<f32>(0.0, 0.0, 0.0, mul * (0.30 + 0.34 * (1.0 - so)));
  let rl = exp(-pow((ds - 0.4) / 1.3, 2.0));
  c = c + vec4<f32>(vec3<f32>(1.0, 0.95, 0.9) * rl * max(dot(normalize(x + 0.001), vec2<f32>(0.5, 0.86)), 0.0) * 0.17, 0.0);
  // 25 Leuchtpunkte
  let win = atan2(x.y, x.x);
  let j = round(fract((win / 6.2831853) + 0.625) * 32.0) % 32.0;
  if (j < 24.5) {
    let th = (j * 11.25 - 225.0) * 0.017453293;
    let dp = length(x - vec2<f32>(cos(th), sin(th)) * 56.0) - 2.15;
    // Bei Messwerten bleibt der erste Punkt an: ein Server im Leerlauf pendelt um 0,5 %, da blitzte er sonst alle paar Sekunden
    let null_ = mix(1.0, smoothstep(0.0, 1.0, wert), v.a.x);
    let an = clamp(wert * 0.24 - j + 1.0, 0.0, 1.0) * null_ * (1.0 - alt);
    let wt = mix(warm(vec3<f32>(1.0, 0.72, 0.28)), warm(vec3<f32>(1.0, 0.40, 0.14)), smoothstep(6.0, 19.0, j));
    let ton = mix(wt, mix(vec3<f32>(1.0, 0.16, 0.22), vec3<f32>(1.0, 0.80, 0.30), u.modus.w), smoothstep(19.5, 23.0, j) * warnt);
    let aus = vec4<f32>(0.0, 0.0, 0.0, 0.55) * deckw(dp, aa) + vec4<f32>(vec3<f32>(0.10) * deckw(abs(dp) - 0.2, aa), 0.0) * 0.6;
    c = ueber(c, aus);
    c = ueber(c, vec4<f32>(ton * 1.75, 1.0) * deckw(dp, aa) * an);
    c = c + vec4<f32>(ton * exp(-max(dp, 0.0) * 0.62) * 0.55 * an, 0.0);
  }
  // Koerper: Schatten, Mantel, Rillen, Kappe
  let m = x - vec2<f32>(0.0, -1.0);
  let l = length(m);
  let fall = schatten(length(m - vec2<f32>(4.0, 9.0)) - 38.0, 9.0) * 0.72;
  c = ueber(c, vec4<f32>(0.0, 0.0, 0.0, fall));
  let dreh = (wert * 2.7 - 135.0) * 0.017453293;
  let q = length(m - vec2<f32>(-13.0, -21.0)) / 66.0;
  var mantel = mix(u.st.mantel_a.rgb, u.st.mantel_b.rgb, clamp(q / 0.55, 0.0, 1.0));
  mantel = mix(mantel, u.st.mantel_c.rgb, clamp((q - 0.55) / 0.45, 0.0, 1.0));
  let rille = fract((atan2(m.y, m.x) - dreh) / 6.2831853 * 48.0);
  let ring = smoothstep(35.4, 36.4, l) * (1.0 - smoothstep(40.6, 41.4, l));
  mantel = mantel * mix(1.0, mix(0.42, 1.18, smoothstep(0.30, 0.46, abs(rille - 0.5) * 2.0)), ring);
  c = ueber(c, vec4<f32>(mantel, 1.0) * deckw(l - 41.0, aa));
  let ob = exp(-pow((l - 40.4) / 0.9, 2.0)) * max(dot(normalize(m + 0.001), vec2<f32>(-0.45, -0.89)), 0.0);
  c = c + vec4<f32>(vec3<f32>(1.0, 0.98, 0.95) * ob * 0.55, 0.0);
  // Kappe: gedrehtes Metall, Glanz wandert nicht mit
  let kr = atan2(m.y, m.x);
  let buer = pow(abs(cos(kr - 0.72)), 14.0) * 0.105 + pow(abs(cos(kr + 0.62)), 22.0) * 0.050;
  let fein = (rausch(vec2<f32>(l * 2.6, 3.0)) - 0.5) * 0.022;
  var kappe = mix(u.st.deckel_a.rgb, u.st.deckel_b.rgb, clamp((m.y + 31.0) / 62.0, 0.0, 1.0));
  kappe = kappe + u.st.deckel_glanz.rgb * (buer * u.st.deckel_glanz.w * smoothstep(2.0, 24.0, l) + fein);
  let rand = exp(-pow((l - 31.6) / 0.85, 2.0));
  c = ueber(c, vec4<f32>(0.0, 0.0, 0.0, 0.55) * rand);
  c = ueber(c, vec4<f32>(kappe, 1.0) * deckw(l - 31.0, aa));
  let ko = exp(-pow((l - 30.3) / 0.8, 2.0)) * max(dot(normalize(m + 0.001), vec2<f32>(-0.4, -0.91)), 0.0);
  c = c + vec4<f32>(vec3<f32>(1.0) * ko * 0.30, 0.0);
  // Zeiger: leuchtende Kerbe
  let cs = cos(-dreh);
  let sn = sin(-dreh);
  let z = vec2<f32>(m.x * cs - m.y * sn, m.x * sn + m.y * cs) - vec2<f32>(0.0, -21.5);
  let dz = sd(z, vec2<f32>(2.0, 7.6), 2.0);
  let zt = mix(warm(vec3<f32>(1.0, 0.66, 0.24)), mix(vec3<f32>(1.0, 0.24, 0.20), vec3<f32>(1.0, 0.82, 0.36), u.modus.w), smoothstep(80.0, 97.0, wert) * warnt);
  let zf = mix(mix(zt * 1.95, u.st.zeiger.rgb, u.st.zeiger.w), vec3<f32>(0.46, 0.46, 0.50), alt);
  c = ueber(c, vec4<f32>(0.0, 0.0, 0.0, 0.75) * deckw(dz - 1.1, aa * 1.5));
  c = ueber(c, vec4<f32>(zf, 1.0) * deckw(dz, aa));
  c = c + vec4<f32>(zt * exp(-max(dz, 0.0) * 0.30) * 0.20 * (1.0 - alt) * step(l, 41.0), 0.0);
  // Unter dem Zeiger: warmer Saum
  let hv = v.p.y;
  if (hv > 0.0) { c = c + vec4<f32>(warm(vec3<f32>(1.0, 0.52, 0.18)) * exp(-abs(l - 43.0) * 0.34) * 0.42 * hv, 0.0); }
  return c * v.p.w;
}

// ---------- 4 Schiene eines Schiebereglers: p.x Wert 0..1, p.y gewaehlt, p.z leer, p.w Deckkraft, a = eigene Farbe ----------
fn schiene(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let d = sd(v.rel, h, h.x);
  var c = vec4<f32>(0.0);
  let hoch = clamp(0.5 - v.rel.y / (2.0 * h.y), 0.0, 1.0);
  let wert = v.p.x;
  // Teilstriche links und rechts
  let ax = abs(v.rel.x);
  if (ax > h.x + 5.0 && ax < h.x + 13.5) {
    let t10 = (v.rel.y + h.y - 10.0) / (2.0 * h.y - 20.0) * 10.0;
    let nr = round(t10);
    if (nr >= 0.0 && nr <= 10.0) {
      let ab = abs(t10 - nr) * (2.0 * h.y - 20.0) / 10.0;
      let lang = select(h.x + 9.5, h.x + 13.0, nr == 0.0 || nr == 5.0 || nr == 10.0);
      let str = deck(ab - 0.5) * deck(ax - lang);
      let an = step(1.0 - nr / 10.0, wert + 0.001) * (1.0 - v.p.z);
      let ton = mix(vec3<f32>(0.70, 0.71, 0.75), mix(v.a.rgb, plasma(1.0 - nr / 10.0), v.p.y), an);
      c = vec4<f32>(ton, 1.0) * str * mix(0.24, 0.24 + 0.42 * v.p.y, an);
    }
  }
  // Rinne
  let t = 3.0;
  let ob = sd(v.rel - vec2<f32>(1.4, 2.4), h, h.x);
  let dunkel = smoothstep(-t * 1.5, t * 0.6, ob);
  var rinne = ueber(vec4<f32>(0.040, 0.041, 0.048, 1.0), vec4<f32>(0.0, 0.0, 0.0, dunkel * 0.7));
  let n = richtung(v.rel, h, h.x);
  let li = deck(abs(d - 0.5) - 0.5) * max(dot(n, vec2<f32>(0.62, 0.78)), 0.0);
  c = ueber(c, rinne * deck(d));
  c = c + vec4<f32>(vec3<f32>(1.0) * li * 0.20, 0.0);
  // Fuellung: eigene Farbe ruhig, gewaehlt fliessendes Plasma
  let di = sd(v.rel, h - 1.7, h.x - 1.7);
  let oben = h.y - wert * 2.0 * h.y;
  let fuell = deck(di) * clamp((v.rel.y - oben) * 1.0 + 0.5, 0.0, 1.0) * (1.0 - v.p.z);
  let fluss = rausch(vec2<f32>(v.rel.x * 0.16 + 3.0, v.rel.y * 0.055 + u.zeit * 0.9)) * 0.65 + rausch(vec2<f32>(v.rel.x * 0.3, v.rel.y * 0.13 + u.zeit * 1.7)) * 0.35;
  let ruhig = v.a.rgb * mix(0.40, 0.78, hoch / max(wert, 0.05));
  let pl = plasma(clamp(hoch, 0.0, 1.0)) * (0.95 + 1.25 * fluss);
  let rund = 1.0 - pow(abs(v.rel.x) / h.x, 2.0) * 0.45;
  let ton = mix(ruhig, pl, v.p.y) * rund;
  c = ueber(c, vec4<f32>(ton, 1.0) * fuell);
  // Schein des Plasmas neben der Rinne
  if (v.p.y > 0.0) {
    let sp = smoothstep(oben - 10.0, oben + 14.0, v.rel.y);
    c = c + vec4<f32>(plasma(hoch) * exp(-max(d, 0.0) / 5.5) * 0.40 * sp * v.p.y * (1.0 - deck(d)) * step(0.004, wert), 0.0);
  }
  return c * v.p.w;
}

// ---------- 5 Glasgriff (zweiter Durchgang: bricht, was darunter liegt) ----------
// a.rgb Strichfarbe, p.x gewaehlt, p.y gedrueckt/Zeiger, p.z leer, p.w Deckkraft
fn griff(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  var c = vec4<f32>(0.0);
  let ds = sd(v.rel - vec2<f32>(0.0, 5.0), h - 1.5, r);
  c = vec4<f32>(0.0, 0.0, 0.0, schatten(ds, 8.0) * mix(0.62, 0.34, u.modus.x) * (1.0 - deck(d + 0.5)));
  if (d < 1.0) {
    let n = richtung(v.rel, h, r);
    let w = min(h.x, h.y);
    let t = clamp(1.0 + d / w, 0.0, 1.0);
    let bogen = 1.0 - sqrt(max(1.0 - t * t, 0.0));
    let zug = -n * bogen * 26.0;
    // Lupe: in der Mitte leicht vergroessert, am Rand gestuerzt
    let lupe = v.mitte.xy + v.rel * 0.86 + zug;
    var g = vec3<f32>(klarsicht(lupe + zug * 0.06).r, klarsicht(lupe).g, klarsicht(lupe - zug * 0.06).b);
    g = mix(g, milch(lupe, 0.0), 0.35) * 1.08;
    let ho = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
    g = g + (1.0 - min(g, vec3<f32>(1.0))) * mix(0.34, 0.10, smoothstep(0.0, 0.62, ho));
    g = g + vec3<f32>(1.0, 0.95, 0.90) * smoothstep(0.72, 1.0, ho) * 0.10;
    g = g + warm(vec3<f32>(1.0, 0.62, 0.30)) * v.p.y * 0.12;
    c = ueber(c, vec4<f32>(g, 1.0) * deck(d));
    // Glanzfleck oben und Kante
    let gl = sd(v.rel - vec2<f32>(0.0, -h.y * 0.50), vec2<f32>(h.x - r * 0.75, h.y * 0.20), h.y * 0.20);
    c = c + vec4<f32>(vec3<f32>(1.0) * schatten(gl, 2.2) * 0.30 * deck(d + 1.0), 0.0);
    let li = deck(abs(d + 0.55) - 0.55);
    let k = mix(0.72, 0.24, smoothstep(-0.9, 0.5, n.y)) + 0.34 * smoothstep(0.55, 1.0, n.y);
    c = c + vec4<f32>(vec3<f32>(1.0, 0.985, 0.97) * k * li, 0.0);
    // Markierung
    let st = sd(v.rel, vec2<f32>(h.x * 0.46, 1.15), 1.15);
    let sf = mix(vec3<f32>(0.96), v.a.rgb * 2.1, v.p.x) * mix(1.0, 0.62, v.p.z);
    c = ueber(c, vec4<f32>(0.0, 0.0, 0.0, 0.40) * deck(st - 1.0));
    c = ueber(c, vec4<f32>(sf, 1.0) * deck(st));
    c = c + vec4<f32>(v.a.rgb * exp(-max(st, 0.0) * 0.55) * 0.42 * v.p.x * deck(d), 0.0);
  }
  return c * v.p.w;
}

// ---------- 6 Bildroehre: zeigt das eigene Schirmbild ----------
fn roehre(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  var c = vec4<f32>(0.0, 0.0, 0.0, schatten(sd(v.rel - vec2<f32>(0.0, 14.0), h - vec2<f32>(9.0, 6.0), r), 24.0) * 0.62 * (1.0 - deck(d + 1.0)));
  if (polar_an()) { c = rahmen_polar(v, d); }
  if (d > 1.0) { return c * v.p.w; }
  let n = richtung(v.rel, h, r);
  // Rahmen aus mattem Schwarz
  let ho = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
  var ra = mix(vec3<f32>(0.112, 0.113, 0.124), vec3<f32>(0.050, 0.050, 0.056), ho);
  ra = ra + warm(vec3<f32>(1.0, 0.6, 0.28)) * zeigernaehe(v.pkt, 200.0) * 0.10;
  let hi = h - 8.0;
  let ri = r - 6.0;
  let di = sd(v.rel, hi, ri);
  let ni = richtung(v.rel, hi, ri);
  ra = ra * mix(1.0, 0.25, exp(-max(di, 0.0) * 0.55) * max(dot(ni, vec2<f32>(-0.4, -0.9)), 0.0));
  ra = ra + leucht(vec3<f32>(1.0, 0.72, 0.45)) * exp(-max(di, 0.0) * 0.75) * max(dot(ni, vec2<f32>(0.3, 0.95)), 0.0) * 0.16;
  if (!polar_an()) {
    c = ueber(c, vec4<f32>(ra, 1.0) * deck(d));
    let li = deck(abs(d + 0.6) - 0.6);
    let kk = mix(0.34, 0.07, smoothstep(-1.0, 0.1, n.y)) + 0.10 * smoothstep(0.4, 1.0, n.y);
    c = c + vec4<f32>((vec3<f32>(1.0) * kk + warm(vec3<f32>(1.0, 0.55, 0.25)) * zeigernaehe(v.pkt, 190.0) * 0.9) * li, 0.0);
  }
  if (di < 1.0) {
    // Gewoelbtes Glas
    var q = v.rel / hi;
    let kr = u.modus.z;
    q = q * (1.0 + 0.030 * min(kr, 1.6) * q.yx * q.yx);
    let an = u.roehre.x;
    // Einschalten: Strich in der Mitte, dann springt das Bild auf
    let auf = smoothstep(0.22, 0.72, an);
    let breit = smoothstep(0.0, 0.25, an);
    let qy = q.y / max(auf, 0.006);
    let uv = vec2<f32>(q.x / max(breit, 0.02), qy) * 0.5 + 0.5;
    var b = mix(leucht(vec3<f32>(0.132, 0.064, 0.016)), leucht(vec3<f32>(0.040, 0.021, 0.008)), smoothstep(0.0, 0.75, length(q * vec2<f32>(0.80, 0.95))));
    b = mix(b, vec3<f32>(0.010, 0.006, 0.004), smoothstep(0.62, 1.35, length(q)));
    b = b * auf;
    if (abs(qy) < 1.0 && abs(q.x) < breit) {
      let px = 1.0 / vec2<f32>(textureDimensions(schirmbild));
      let vs = 0.45 * kr * u.ppp * px.x;
      var t = textureSampleLevel(schirmbild, s, uv, 0.0).rgb;
      t = vec3<f32>(mix(t.r, textureSampleLevel(schirmbild, s, uv + vec2<f32>(vs, 0.0), 0.0).r, 0.65), t.g, mix(t.b, textureSampleLevel(schirmbild, s, uv - vec2<f32>(vs, 0.0), 0.0).b, 0.8));
      let g1 = textureSampleLevel(schirmbild, s, uv, 2.0).rgb;
      let g2 = textureSampleLevel(schirmbild, s, uv, 3.4).rgb;
      let g3 = textureSampleLevel(schirmbild, s, uv, 4.6).rgb;
      // Zeilen: drei Pixel je Zeile, zwischen den Zeilen glimmt es nach
      let ze = 0.5 + 0.5 * cos(v.rel.y * 6.2831853 / 3.0);
      let zeil = mix(1.0 - 0.28 * kr, 1.0 + 0.10 * kr, ze);
      let band = exp(-pow((q.y - (u.roehre.y * 3.2 - 1.6)) / 0.16, 2.0));
      b = b + t * zeil * 1.42 * (1.0 + band * 0.22);
      b = b + (g1 * 0.42 + g2 * 0.46 + g3 * 0.50) * kr;
      b = b + leucht(vec3<f32>(1.0, 0.55, 0.18)) * band * 0.022 * kr;
      b = b * mix(1.0 - 0.07 * kr, 1.0, ze);
    }
    // Strich beim Einschalten
    let blitz = (1.0 - smoothstep(0.35, 0.95, an)) * step(0.001, an);
    b = b + leucht(vec3<f32>(1.0, 0.80, 0.50)) * exp(-abs(q.y) * mix(260.0, 9.0, auf)) * step(abs(q.x), breit) * blitz * 1.7;
    b = b * (1.0 - 0.34 * smoothstep(0.45, 1.25, length(q)));
    // Spiegelung auf dem Schirm
    let sp = smoothstep(0.30, -0.95, q.y + q.x * 0.22) * smoothstep(-1.12, -0.70, q.y);
    b = b + vec3<f32>(1.0, 0.97, 0.94) * sp * 0.045;
    let kante = exp(-pow((di + 1.4) / 1.3, 2.0));
    b = b + vec3<f32>(1.0, 0.9, 0.8) * kante * (0.05 + 0.12 * max(dot(ni, vec2<f32>(0.2, 0.97)), 0.0));
    b = b * mix(0.35, 1.0, smoothstep(0.0, 7.0, -di + max(dot(ni, vec2<f32>(0.0, 1.0)), 0.0) * 7.0));
    c = ueber(c, vec4<f32>(b, 1.0) * deck(di));
  }
  return c * v.p.w;
}

// ---------- 7 Licht: weicher Fleck, nur addiert ----------
fn licht(v: V) -> vec4<f32> {
  let q = v.rel / v.mitte.zw;
  let k = max(1.0 - dot(q, q), 0.0);
  return vec4<f32>(v.a.rgb * k * k * v.a.a * v.p.w, 0.0);
}

// ---------- 8 Pille: a oben, b unten, p.x Kraft (0 Glas, 1 Glut), p.y Zeiger, p.z gedrueckt, p.w Deckkraft ----------
fn pille(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let glut = v.p.x;
  var c = vec4<f32>(0.0);
  let ds = sd(v.rel - vec2<f32>(0.0, 7.0 * (1.0 - v.p.z)), h - 2.0, r);
  c = vec4<f32>(mix(vec3<f32>(0.0), warm(vec3<f32>(0.55, 0.18, 0.02)), glut), 1.0) * schatten(ds, mix(11.0, 17.0, glut)) * mix(0.55, 0.60, glut) * mix(1.0, 0.45, u.modus.x) * (1.0 - deck(d + 0.5));
  if (glut > 0.0) { c = c + vec4<f32>(warm(vec3<f32>(1.0, 0.46, 0.12)) * exp(-max(d, 0.0) / 15.0) * (0.17 + 0.20 * v.p.y) * glut * (1.0 - deck(d)), 0.0); }
  if (d < 1.0) {
    let n = richtung(v.rel, h, r);
    let w = min(h.x, h.y);
    let t = clamp(1.0 + d / w, 0.0, 1.0);
    let bogen = 1.0 - sqrt(max(1.0 - t * t, 0.0));
    let ho = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
    let g0 = saettigen(milch(v.pkt - n * bogen * 30.0, 1.6), 1.5);
    let ton = mix(v.a, v.b, ho);
    var g = mix(g0, ton.rgb, ton.a);
    g = g + (1.0 - min(g, vec3<f32>(1.0))) * mix(0.10, 0.0, smoothstep(0.0, 0.55, ho)) * (1.0 - 0.5 * glut);
    // Glut: Licht sammelt sich unten, oben liegt ein heller Saum
    g = g + glut * warm(vec3<f32>(1.0, 0.62, 0.22)) * smoothstep(0.55, 1.0, ho) * 0.20;
    g = g + glut * vec3<f32>(0.22, 0.16, 0.10) * exp(-pow((d + 4.5) / 3.4, 2.0)) * max(-n.y, 0.0);
    g = g * (1.0 + 0.10 * v.p.y - 0.12 * v.p.z);
    g = g + warm(vec3<f32>(1.0, 0.62, 0.30)) * zeigernaehe(v.pkt, 120.0) * 0.09 * (1.0 - glut);
    c = ueber(c, vec4<f32>(g, 1.0) * deck(d));
    let li = deck(abs(d + 0.55) - 0.55);
    let k = mix(0.46, 0.085, smoothstep(-0.95, 0.2, n.y)) + 0.16 * smoothstep(0.5, 1.0, n.y);
    c = c + vec4<f32>((vec3<f32>(1.0, 0.98, 0.95) * k * (1.0 + 0.5 * glut) + warm(vec3<f32>(1.0, 0.55, 0.22)) * zeigernaehe(v.pkt, 110.0) * 0.75 * (1.0 - glut)) * li, 0.0);
  }
  return c * v.p.w;
}

// ---------- 9 Rinne mit Fuellung (waagerecht): p.x Wert 0..1, p.y Waerme, p.w Deckkraft ----------
fn rinne(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let d = sd(v.rel, h, h.y);
  let ob = sd(v.rel - vec2<f32>(1.0, 2.0), h, h.y);
  var c = ueber(vec4<f32>(0.040, 0.041, 0.048, 0.92), vec4<f32>(0.0, 0.0, 0.0, smoothstep(-4.0, 1.6, ob) * 0.62)) * deck(d);
  let n = richtung(v.rel, h, h.y);
  c = c + vec4<f32>(vec3<f32>(1.0) * deck(abs(d - 0.5) - 0.5) * max(dot(n, vec2<f32>(0.4, 0.92)), 0.0) * 0.18, 0.0);
  let quer = clamp(v.rel.x / (2.0 * h.x) + 0.5, 0.0, 1.0);
  let bis = -h.x + v.p.x * 2.0 * h.x;
  let hi = vec2<f32>(max((bis + h.x) * 0.5 - 1.6, h.y - 1.6), h.y - 1.6);
  let di = sd(v.rel - vec2<f32>(-h.x + 1.6 + hi.x, 0.0), hi, h.y - 1.6);
  let fluss = rausch(vec2<f32>(v.rel.x * 0.045 - u.zeit * 0.8, v.rel.y * 0.2 + 2.0));
  let ton = plasma(clamp(quer * mix(0.72, 1.0, v.p.y), 0.0, 1.0)) * (0.92 + 0.60 * fluss) * (1.0 - pow(abs(v.rel.y) / h.y, 2.0) * 0.35);
  let an = step(0.002, v.p.x);
  c = ueber(c, vec4<f32>(ton, 1.0) * deck(di) * an);
  c = c + vec4<f32>(plasma(quer * mix(0.72, 1.0, v.p.y)) * exp(-max(di, 0.0) / 5.0) * 0.34 * an * (1.0 - deck(d)), 0.0);
  return c * v.p.w;
}

// ---------- 10 Schleier mit Loch: a Farbe, b Mitte und halbe Groesse des Lochs, c Ring darum, p.x Rundung, p.y weicher Rand, p.w Deckkraft ----------
fn schleier(v: V) -> vec4<f32> {
  let d = sd(v.pkt - v.b.xy, v.b.zw, v.p.x);
  let grund = voll(v.a) * smoothstep(0.0, v.p.y, d);
  let ring = (1.0 - smoothstep(0.5, 1.7, abs(d))) + 0.42 * exp(-max(d, 0.0) / 11.0) * smoothstep(-0.5, 0.5, d);
  let r = voll(v.c) * clamp(ring, 0.0, 1.0);
  return (r + grund * (1.0 - r.a)) * v.p.w;
}

// ---------- Relief: Tasten, Kappen, Mulden und Rinnen ----------
// Stil nach „bti4-neu“ (Copyright (c) 2026 Beyond The Innovation, MIT, Text in res/lizenzen), hier fuer Scheiben aus Glas nachgebaut.
// Tasten und Mulden sind aus dem Stoff der Scheibe; nur Licht und Schatten heben sie heraus oder druecken sie hinein.
// u.roehre.z ist die Tiefe (1 normal), u.roehre.w die Truebung der Scheiben, u.relief.xy zeigt zum Licht.
const BRAUN = vec3<f32>(0.22, 0.11, 0.06);

// Die Scheibe an dieser Stelle, `ton` ist ihre Toenung
fn stoff(pkt: vec2<f32>, ton: vec4<f32>) -> vec3<f32> {
  let g = mix(saettigen(milch(pkt, u.roehre.w), 1.10) * mix(0.78, 1.0, u.modus.x), ton.rgb, ton.a);
  return g + (1.0 - g) * 0.032;
}
// Woelbung: -1 dem Licht zugewandt, 1 abgewandt. Vor allem von oben nach unten, sonst verschwindet bei breiten Tasten das rechte Ende
fn abgewandt(rel: vec2<f32>, h: vec2<f32>) -> f32 { return clamp(dot(rel / h, -u.relief.xy * vec2<f32>(0.48, 0.8776)), -1.0, 1.0); }

// Taste: c = Toenung der Scheibe, a und b Farben der Glut, p.x Glut, p.y Zeiger, p.w Deckkraft
fn taste(v: V, druck: f32) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let hell = u.modus.x;
  let glut = v.p.x;
  let hoch = 1.0 - druck;
  let gr = min(min(h.x, h.y), 22.0);
  let weg = u.relief.xy * gr * 0.23 * u.roehre.z;
  let weit = gr * 0.58;
  // Zwei Abdruecke der Form: einer faellt vom Licht weg, einer zum Licht hin
  let ab = schatten(sd(v.rel + weg, h, r), weit);
  let zu = schatten(sd(v.rel - weg, h, r), weit);
  let aussen = 1.0 - deck(d + 0.5);
  var c = mix(vec4<f32>(vec3<f32>(0.055), 0.0), vec4<f32>(0.62), hell) * zu * hoch * aussen;
  let kd = ab * hoch * mix(0.52, 0.17, hell) * clamp(0.55 + 0.45 * u.roehre.z, 0.6, 1.25) * aussen;
  c = ueber(c, vec4<f32>(BRAUN * hell * kd, kd));
  c = c + vec4<f32>(warm(vec3<f32>(1.0, 0.46, 0.12)) * exp(-max(d, 0.0) / 12.0) * (0.10 + 0.18 * v.p.y) * glut * (0.4 + 0.6 * hoch) * aussen, 0.0);
  if (d < 1.0) {
    // Gewoelbt, zum Licht hin heller. Eingedrueckt kehrt sich das um
    let bauch = -abgewandt(v.rel, h) * mix(1.0, -0.8, druck);
    var g = stoff(v.pkt, v.c) + bauch * mix(0.042, 0.026, hell) * min(u.roehre.z, 1.3);
    g = mix(g, mix(v.a.rgb, v.b.rgb, clamp(0.5 - 0.46 * bauch, 0.0, 1.0)), glut);
    g = mix(g, vec3<f32>(1.0 - hell), v.p.y * mix(0.075, 0.045, hell));
    g = g + warm(vec3<f32>(1.0, 0.62, 0.30)) * zeigernaehe(v.pkt, 120.0) * 0.07 * (1.0 - glut) * (1.0 - hell);
    // Eingedrueckt faellt der Schatten hinein, gegenueber faengt sich Licht
    g = g * (1.0 - (1.0 - ab) * druck * mix(0.62, 0.20, hell));
    g = g + (1.0 - g) * (1.0 - zu) * druck * mix(0.060, 0.50, hell);
    c = ueber(c, vec4<f32>(g, 1.0) * deck(d));
    // Haarfeine Kante
    let n = richtung(v.rel, h, r);
    let li = deck(abs(d + 0.55) - 0.55);
    let zum = dot(n, u.relief.xy);
    let licht_ = max(zum, 0.0) * hoch + max(-zum, 0.0) * druck;
    c = vec4<f32>(c.rgb * (1.0 - li * max(-zum, 0.0) * hoch * mix(0.34, 0.13, hell)), c.a);
    c = c + vec4<f32>((vec3<f32>(1.0, 0.98, 0.96) * licht_ * u.relief.z * mix(0.17 + 0.20 * glut, 0.45, hell) + warm(vec3<f32>(1.0, 0.55, 0.22)) * zeigernaehe(v.pkt, 110.0) * 0.42 * (1.0 - glut)) * li, 0.0);
  }
  return c * v.p.w;
}

// Helle Kappe, die in einer Mulde gleitet: c = ihre Farbe, p.y Zeiger, p.z gedrueckt. Sie wirft nur Schatten
fn kappe(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let hell = u.modus.x;
  let hoch = 1.0 - 0.6 * v.p.z;
  let nah = schatten(sd(v.rel + u.relief.xy * 1.6 * hoch, h, r), 2.6) * mix(0.42, 0.20, hell);
  let fern = schatten(sd(v.rel + u.relief.xy * 5.5 * u.roehre.z * hoch, h - 1.0, r), 9.0) * mix(0.46, 0.17, hell);
  let k = (1.0 - (1.0 - nah) * (1.0 - fern)) * (1.0 - deck(d + 0.5));
  var c = vec4<f32>(BRAUN * hell * k, k);
  if (d < 1.0) {
    let ho = clamp(v.rel.y / (2.0 * h.y) + 0.5, 0.0, 1.0);
    c = ueber(c, vec4<f32>(v.c.rgb * mix(1.0, 0.945, ho) * (1.0 - 0.05 * v.p.z), 1.0) * deck(d));
    let zum = dot(richtung(v.rel, h, r), u.relief.xy);
    c = vec4<f32>(c.rgb + deck(abs(d + 0.55) - 0.55) * (max(zum, 0.0) * 0.10 * u.relief.z - max(-zum, 0.0) * 0.11), c.a);
  }
  return c * v.p.w;
}

// Wie `mulde`, aber weicher und hohl: zum Licht hin dunkler
fn mulde_relief(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let r = v.art.x;
  let d = sd(v.rel, h, r);
  let hell = u.modus.x;
  let t = v.p.x * u.roehre.z;
  let weg = u.relief.xy * t * 1.05;
  let weit = 2.0 + t * 2.3;
  let ab = 1.0 - schatten(sd(v.rel + weg, h, r), weit);
  let zu = (1.0 - schatten(sd(v.rel - weg, h, r), weit)) * (1.0 - ab);
  // Bunte Fuellungen, etwa im eingeschalteten Schalter, bleiben satt
  let bunt = smoothstep(0.15, 0.45, max(v.a.r, max(v.a.g, v.a.b)) - min(v.a.r, min(v.a.g, v.a.b)));
  let hohl = mix(0.74, 0.46, abgewandt(v.rel, h) * 0.5 + 0.5);
  var c = voll(vec4<f32>(v.a.rgb, v.a.a * mix(hohl, 1.0, bunt)));
  let kd = ab * mix(0.68, 0.20, hell);
  c = ueber(c, vec4<f32>(BRAUN * hell * kd, kd));
  c = ueber(c, mix(vec4<f32>(vec3<f32>(0.045), 0.0), vec4<f32>(0.42), hell) * zu);
  c = c * deck(d);
  // Lippe: die Kante gegenueber dem Licht glaenzt
  let li = deck(abs(d - 0.5) - 0.5) * max(-dot(richtung(v.rel, h, r), u.relief.xy), 0.0);
  c = c + mix(vec4<f32>(vec3<f32>(0.15 * u.relief.z), 0.04), vec4<f32>(min(0.70 * u.relief.z, 0.95)), hell) * li;
  return c * v.p.w;
}

// Wie `rinne`, aber eingraviert und mit einer Fuellung, die obenauf liegt
fn rinne_relief(v: V) -> vec4<f32> {
  let h = v.mitte.zw;
  let d = sd(v.rel, h, h.y);
  let hell = u.modus.x;
  let ab = 1.0 - schatten(sd(v.rel + u.relief.xy * min(h.y * 0.45, 2.4) * u.roehre.z, h, h.y), 1.2 + h.y * 0.55);
  var c = mix(vec4<f32>(0.0, 0.0, 0.0, 0.46), vec4<f32>(vec3<f32>(0.36, 0.29, 0.26) * 0.28, 0.28), hell);
  let kd = ab * mix(0.62, 0.22, hell);
  c = ueber(c, vec4<f32>(BRAUN * hell * kd, kd)) * deck(d);
  c = c + mix(vec4<f32>(vec3<f32>(0.17 * u.relief.z), 0.04), vec4<f32>(min(0.70 * u.relief.z, 0.95)), hell) * deck(abs(d - 0.5) - 0.5) * max(-dot(richtung(v.rel, h, h.y), u.relief.xy), 0.0);
  let quer = clamp(v.rel.x / (2.0 * h.x) + 0.5, 0.0, 1.0);
  let bis = -h.x + v.p.x * 2.0 * h.x;
  let hi = vec2<f32>(max((bis + h.x) * 0.5 - 1.2, h.y - 1.2), h.y - 1.2);
  let q = v.rel - vec2<f32>(-h.x + 1.2 + hi.x, 0.0);
  let di = sd(q, hi, h.y - 1.2);
  let an = step(0.002, v.p.x);
  let ks = schatten(sd(q + u.relief.xy * 1.8, hi, h.y - 1.2), 2.6) * mix(0.55, 0.22, hell) * an * deck(d);
  c = ueber(c, vec4<f32>(BRAUN * hell * ks, ks));
  let fluss = rausch(vec2<f32>(v.rel.x * 0.045 - u.zeit * 0.8, v.rel.y * 0.2 + 2.0));
  let y = clamp(v.rel.y / h.y, -1.0, 1.0);
  let farbe = plasma(clamp(quer * mix(0.72, 1.0, v.p.y), 0.0, 1.0));
  c = ueber(c, vec4<f32>(farbe * (0.92 + 0.36 * fluss) * (1.0 - 0.16 * y - 0.12 * y * y), 1.0) * deck(di) * an);
  c = c + vec4<f32>(farbe * exp(-max(di, 0.0) / 5.0) * 0.20 * an * (1.0 - deck(d)), 0.0);
  return c * v.p.w;
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
  if (v.pkt.x < v.clip.x || v.pkt.y < v.clip.y || v.pkt.x > v.clip.z || v.pkt.y > v.clip.w) { discard; }
  // art.z: 0 Glas, 1 Relief, dazwischen geht eines ins andere ueber
  let k = v.art.z;
  if (polar_an()) {
    switch (u32(v.art.y)) {
      case 1u: { return glas_polar(v); }
      case 2u: { return mulde_polar(v); }
      case 8u: { return taste_polar(v, v.p.z); }
      case 9u: { return rinne_polar(v); }
      case 11u: { return kappe_polar(v); }
      case 12u: { return wahl_polar(v); }
      case 13u: { return liegt(v); }
      default: {}
    }
  }
  switch (u32(v.art.y)) {
    case 0u: { return flaeche(v); }
    case 1u: { return glas(v); }
    case 2u: { if (k <= 0.0) { return mulde(v); } if (k >= 1.0) { return mulde_relief(v); } return mix(mulde(v), mulde_relief(v), k); }
    case 3u: { return drehregler(v); }
    case 4u: { return schiene(v); }
    case 5u: { return griff(v); }
    case 6u: { return roehre(v); }
    case 7u: { return licht(v); }
    case 8u: { if (k <= 0.0) { return pille(v); } if (k >= 1.0) { return taste(v, v.p.z); } return mix(pille(v), taste(v, v.p.z), k); }
    case 9u: { if (k <= 0.0) { return rinne(v); } if (k >= 1.0) { return rinne_relief(v); } return mix(rinne(v), rinne_relief(v), k); }
    case 10u: { return schleier(v); }
    case 11u: { if (k <= 0.0) { return pille(v); } if (k >= 1.0) { return kappe(v); } return mix(pille(v), kappe(v), k); }
    // Gewaehlt: im Relief eingedrueckt
    case 12u: { if (k <= 0.0) { return pille(v); } if (k >= 1.0) { return taste(v, 1.0); } return mix(pille(v), taste(v, 1.0), k); }
    default: { return vec4<f32>(1.0, 0.0, 1.0, 1.0); }
  }
}
