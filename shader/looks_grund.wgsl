// Hintergruende der Looks vom 30.12.2026. Je Look ein eigener kleiner Shader, gebaut beim ersten Zeigen. Davor steht kopf.wgsl.
// Jeder wird zweimal gezeichnet: scharf fuer das Fenster und klein mit l.weich = 1 fuer das Bild hinter dem Glas.
// Danach stehen beide, bis sich eine Zahl aendert.
struct LookGrund {
  boden: vec4<f32>, licht1: vec4<f32>, licht2: vec4<f32>,
  zen: vec4<f32>, hor: vec4<f32>, glut: vec4<f32>, wolke_hell: vec4<f32>, wolke_dunkel: vec4<f32>,
  wetter: vec4<f32>,    // Wolken, Nacht, Nebel, Grau
  himmel: vec4<f32>,    // Mondphase, hinter Glas Helligkeit und Saettigung, hell 0..1
  orte: vec4<f32>,      // Sonne, Mond
  bild: array<vec4<f32>, 64>,
  punkte: vec2<f32>,    // Groesse des Fensters in Punkten
  zeit: f32,
  weich: f32,           // 1: das Bild hinter dem Glas
};
@group(0) @binding(0) var<uniform> l: LookGrund;

fn drehfbm(p0: vec2<f32>) -> f32 {
  var p = p0;
  var a = 0.5;
  var r = 0.0;
  for (var i = 0; i < 5; i = i + 1) {
    r = r + a * vnoise(p);
    p = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p * 2.03 + 7.1;
    a = a * 0.5;
  }
  return r;
}
fn h22(p: vec2<f32>) -> vec2<f32> { return vec2<f32>(h21(p), h21(p + 171.0)); }
fn sterne(px: vec2<f32>, n: f32) -> vec3<f32> {
  let g = px / 17.0;
  let i = floor(g);
  let f = fract(g) - 0.2 - 0.6 * h22(i);
  let v = h21(i + 33.0);
  let r = 0.035 + 0.05 * v * v;
  return vec3<f32>(0.86, 0.92, 1.0) * step(0.62, v) * (1.0 - smoothstep(r * 0.3, r, length(f))) * (0.35 + 0.65 * h21(i + 91.0)) * n;
}
fn hell_genug(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
// Hinter dunklem Glas nie heller als noetig (hoechstens 0,25), damit Schrift immer lesbar bleibt
fn fertig(c: vec3<f32>) -> vec4<f32> {
  let h = hell_genug(c);
  let grenze = 0.14 + 0.11 * (1.0 - exp((0.14 - max(h, 0.14)) / 0.11));
  let k = select(1.0, grenze / h, h > 0.14);
  return vec4<f32>(max(c * mix(1.0, k, l.weich * (1.0 - l.himmel.w)), vec3<f32>(0.0)), 1.0);
}
// Licht oben rechts und unten links auf dem Boden
fn verlauf(uv: vec2<f32>) -> vec3<f32> {
  let p = uv * vec2<f32>(1920.0, 1032.0);
  let rechts = clamp(1.0 - length((p - vec2<f32>(1596.0, -138.0)) / vec2<f32>(1440.0, 803.0)), 0.0, 1.0);
  let links = clamp(1.0 - length((p - vec2<f32>(312.0, 1158.0)) / vec2<f32>(1200.0, 780.0)), 0.0, 1.0);
  return mix(mix(l.boden.rgb, l.licht2.rgb, links), l.licht1.rgb, rechts);
}

// ---------- Echter Himmel ----------
@fragment fn fs_himmel(e: Aus) -> @location(0) vec4<f32> {
  let uv = e.uv;
  let hell = l.himmel.w;
  let dichte = l.wetter.x;
  let nacht = l.wetter.y;
  let grau = l.wetter.w;
  let a = l.punkte.x / l.punkte.y;
  let q = vec2<f32>((uv.x - 0.5) * a, uv.y);
  let s_ = vec2<f32>((l.orte.x - 0.5) * a, l.orte.y);
  let m = vec2<f32>((l.orte.z - 0.5) * a, l.orte.w);
  var c = mix(l.zen.rgb, l.hor.rgb, smoothstep(0.0, 1.0, pow(uv.y, 1.15)));
  let ds = length((q - s_) * vec2<f32>(1.0, 1.25));
  c = c + l.glut.rgb * (exp(-ds * ds * 3.2) * 0.55 + exp(-ds * 1.7) * 0.22) * (1.0 - 0.75 * grau);
  c = c + sterne(uv * l.punkte, nacht * (1.0 - dichte) * (1.0 - uv.y * 0.5));
  // Mond mit seiner echten Phase, hinter Glas nur ein kuehler Schein
  c = c + vec3<f32>(0.55, 0.66, 0.9) * exp(-length(q - m) * 5.0) * (0.28 + 0.12 * l.weich) * nacht * (1.0 - dichte * 0.7);
  let k = (q - m) / 0.052;
  let r2 = dot(k, k);
  if (r2 < 1.0) {
    let n = vec3<f32>(k, sqrt(1.0 - r2));
    let li = smoothstep(-0.06, 0.16, dot(n, vec3<f32>(sin(l.himmel.x), 0.0, -cos(l.himmel.x))));
    let fleck = 0.8 + 0.2 * vnoise(k * 3.0 + 4.0) - 0.16 * smoothstep(0.45, 0.7, vnoise(k * 2.1 + 9.0));
    c = mix(c, vec3<f32>(0.97, 0.95, 0.9) * fleck, li * nacht * (1.0 - l.weich) * (1.0 - smoothstep(0.93, 1.0, r2)) * (1.0 - dichte * 0.75));
  }
  let ks = length(q - s_);
  let da = (1.0 - nacht) * (1.0 - dichte * 0.9) * (1.0 - grau);
  c = mix(c, mix(vec3<f32>(1.06, 1.0, 0.88), vec3<f32>(1.06, 0.85, 0.62), smoothstep(0.45, 0.8, l.orte.y)), (1.0 - smoothstep(0.042, 0.05, ks)) * da * (1.0 - l.weich));
  // Wolken, zum Horizont hin flacher. Zur Sonne hin sind sie hell
  let hh = 1.32 - uv.y;
  let w = vec2<f32>(q.x / hh, 1.7 / hh) * 1.15 + vec2<f32>(l.zeit * 0.0012, l.zeit * 0.0002) + 40.0;
  let zug = 0.55 * vec2<f32>(drehfbm(w * 1.3 + 3.0), drehfbm(w * 1.3 + 8.0));
  let zur = (s_ - q) / (length(s_ - q) + 0.22) * 0.17;
  let n1 = drehfbm(w + zug);
  let n2 = drehfbm(w + zur + zug);
  let d = smoothstep(0.72 - 0.62 * dichte, 1.02 - 0.62 * dichte, n1 + 0.06);
  c = mix(c, mix(l.wolke_dunkel.rgb, l.wolke_hell.rgb, clamp(0.48 + (n1 - n2) * 3.4, 0.0, 1.0)), d * (0.35 + 0.6 * dichte));
  let nebel = l.wetter.z * smoothstep(-0.1, 1.0, uv.y + 0.35 * (drehfbm(vec2<f32>(q.x * 1.3 + l.zeit * 0.002, uv.y * 2.6)) - 0.5));
  c = mix(c, mix(l.hor.rgb, vec3<f32>(dot(l.hor.rgb, vec3<f32>(0.33))), 0.7) * 1.12, nebel * 0.85);
  // Oben steht die Kopfzeile mit Schrift: am Tag dort etwas dunkler
  let oben = (0.34 + 0.16 * grau) * (1.0 - nacht) * (1.0 - smoothstep(0.0, 0.075, uv.y)) * (1.0 - l.weich);
  c = mix(c * (1.0 - oben), mix(c, vec3<f32>(1.0), 0.46 + 0.26 * nacht), hell);
  let glas = max(mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, l.himmel.z), vec3<f32>(0.0)) * l.himmel.y
    + l.glut.rgb * (exp(-ks * ks * 26.0) * 0.24 + (1.0 - smoothstep(0.02, 0.09, ks)) * 0.2) * (da * 0.8 + 0.2 * (1.0 - nacht) * (1.0 - grau)) * (1.0 - hell);
  return fertig(mix(c, glas, l.weich));
}

// ---------- Kupfer: gebuerstetes Metall, die Rillen laufen um einen Punkt weit unten rechts ----------
@fragment fn fs_kupfer(e: Aus) -> @location(0) vec4<f32> {
  let hell = l.himmel.w;
  let z = e.uv * l.punkte - l.punkte * vec2<f32>(1.198, 1.647);
  let r = length(z);
  let w = atan2(z.y, z.x);
  let n = vnoise(vec2<f32>(r * 0.9, w * 7.0 + 30.0)) * 0.5 + vnoise(vec2<f32>(r * 0.33, w * 4.0 + 40.0)) * 0.5;
  let glanz = pow(0.5 + 0.5 * cos(w * 9.0 + 1.2), 6.0) * 0.8 + pow(0.5 + 0.5 * cos(w * 17.0 + 4.0), 10.0) * 0.35;
  let c = verlauf(e.uv) * (1.0 + (n - 0.5) * mix(0.34, 0.05, hell));
  return fertig(c + l.licht1.rgb * glanz * (0.28 + n * 0.3) * 0.55 * (1.0 - hell));
}

// ---------- Tiefschwarz: eine einzige Farbe ----------
@fragment fn fs_schwarz(e: Aus) -> @location(0) vec4<f32> { return vec4<f32>(l.boden.rgb, 1.0); }

// ---------- Nordlicht: drei Vorhaenge, unten gruen, oben violett ----------
@fragment fn fs_nordlicht(e: Aus) -> @location(0) vec4<f32> {
  let uv = e.uv;
  let hell = l.himmel.w;
  let t = l.zeit * 0.0125;
  let x = (uv.x - 0.5) * l.punkte.x / l.punkte.y;
  var c = mix(l.zen.rgb, l.hor.rgb, pow(uv.y, 1.3)) + sterne(uv * l.punkte, 0.75 * (1.0 - hell)) * (1.0 - uv.y * 0.6);
  var su = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let f = f32(i);
    let u = x + 0.22 * sin(x * 1.7 + f * 2.1 + t * 0.7) + 0.12 * sin(x * 3.9 - f + t);
    let yb = 0.62 - 0.17 * f + 0.13 * sin(x * 1.25 + f * 1.9 + t * 0.5) + 0.07 * sin(x * 3.1 + f * 4.0 + t * 0.8) + 0.05 * (vnoise(vec2<f32>(x * 2.0 + f * 9.0 + 20.0, t)) - 0.5);
    let st = 0.42 + 0.58 * vnoise(vec2<f32>(u * 13.0 + f * 31.0 + 60.0, t * 0.6)) * (0.55 + 0.45 * vnoise(vec2<f32>(u * 41.0 + f * 7.0 + 160.0, t)));
    let ho = yb - uv.y;
    let v = select(exp(ho * 26.0), exp(-ho * (3.1 + 1.4 * f)), ho > 0.0);
    let br = (0.35 + 0.65 * smoothstep(0.2, 0.8, vnoise(vec2<f32>(x * 0.9 + f * 5.3 + 10.0, 3.0 + t * 0.3)))) * (1.0 - 0.24 * f);
    let farbe = mix(mix(l.glut.rgb, l.wolke_hell.rgb, smoothstep(0.02, 0.3, ho)), l.wolke_dunkel.rgb, smoothstep(0.26, 0.66, ho));
    su = su + farbe * v * st * br;
  }
  let blatt = mix(c, mix(vec3<f32>(1.0), su / (0.2 + max(su.r, max(su.g, su.b))), 0.2), 0.72);
  c = mix(c + su * 0.95, blatt, hell);
  return fertig(c);
}

// ---------- Farben vom Cover: 8 mal 8 Farben, weich gemischt (B-Spline), damit keine Kaestchen zu sehen sind ----------
fn spline(f: f32) -> vec4<f32> {
  let g = 1.0 - f;
  return vec4<f32>(g * g * g, 4.0 - 6.0 * f * f + 3.0 * f * f * f, 1.0 + 3.0 * f + 3.0 * f * f - 3.0 * f * f * f, f * f * f) / 6.0;
}
@fragment fn fs_cover(e: Aus) -> @location(0) vec4<f32> {
  let p = e.uv * 8.0 - 0.5;
  let i = vec2<i32>(floor(p));
  let wx = spline(p.x - floor(p.x));
  let wy = spline(p.y - floor(p.y));
  var c = vec3<f32>(0.0);
  for (var y = 0; y < 4; y = y + 1) {
    for (var x = 0; x < 4; x = x + 1) {
      let o = clamp(i + vec2<i32>(x - 1, y - 1), vec2<i32>(0), vec2<i32>(7));
      c = c + l.bild[o.y * 8 + o.x].rgb * wx[x] * wy[y];
    }
  }
  c = mix(c, l.boden.rgb * (0.4 + dot(c, vec3<f32>(0.33)) * 1.6), 0.4);
  let v = max(c.r, max(c.g, c.b));
  let dunkel = mix(vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))), c, 1.15) * min(1.0, 0.36 / max(v, 0.001) + 0.12);
  return fertig(mix(dunkel, mix(vec3<f32>(1.0), c / max(v, 0.001), 0.26), l.himmel.w));
}

// ---------- Porzellan: feine Risse in der Glasur ----------
@fragment fn fs_porzellan(e: Aus) -> @location(0) vec4<f32> {
  let px = e.uv * l.punkte;
  let g = px / 118.0 + 0.35 * vec2<f32>(vnoise(px / 90.0), vnoise(px / 90.0 + 5.0));
  let i = floor(g);
  let f = fract(g);
  var d1 = 9.0;
  var d2 = 9.0;
  for (var y = -1; y <= 1; y = y + 1) {
    for (var x = -1; x <= 1; x = x + 1) {
      let o = vec2<f32>(f32(x), f32(y));
      let r = o + h22(i + o) - f;
      let d = dot(r, r);
      d2 = min(d2, max(d, d1));
      d1 = min(d1, d);
    }
  }
  let k = 1.0 - smoothstep(0.0, 0.02, sqrt(d2) - sqrt(d1));
  return fertig(mix(verlauf(e.uv), l.glut.rgb, k * mix(0.3, 0.24, l.himmel.w) * smoothstep(0.35, 0.7, vnoise(px / 260.0 + 2.0))));
}
