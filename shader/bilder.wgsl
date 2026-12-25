// Die Hintergruende. Jeder ist ein eigenes Programm fs_<Kennung> und wird erst beim ersten Zeigen gebaut.

struct Muster { f: f32, rx: f32 };
fn muster(p: vec2<f32>) -> Muster {
  let t0 = g.zeit * 0.045;
  let q = vec2<f32>(fbm(p + vec2<f32>(0.0, t0)), fbm(p + vec2<f32>(5.2, 1.3) - t0 * 0.8));
  let r = vec2<f32>(fbm(p + 3.2 * q + vec2<f32>(1.7, 9.2) + t0 * 0.6), fbm(p + 3.2 * q + vec2<f32>(8.3, 2.8) - t0 * 0.5));
  var m: Muster;
  m.f = fbm(p + 3.2 * r - vec2<f32>(0.0, t0 * 2.0));
  m.rx = r.x;
  return m;
}

// ---------- Rauch (30 Bilder je Sekunde, kleine Aufloesung) ----------
// Bildmitte ist 0, y zeigt nach oben, eine Hoehe ist 1
fn ort(uv: vec2<f32>) -> vec2<f32> { return (vec2<f32>(uv.x, 1.0 - uv.y) * g.res - 0.5 * g.res) / g.res.y; }
// Drueckt die Leuchtdichte weich unter den Deckel, der Farbton bleibt
fn fertig(c0: vec3<f32>, uv: vec2<f32>, grundhell: f32) -> vec4<f32> {
  let sv = uv - 0.5;
  var c = max(c0, vec3<f32>(0.0)) * g.staerke * grundhell * (1.0 - 0.7 * dot(sv, sv));
  let L = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
  c = c / (1.0 + L) * g.deckel * 0.98 + vec3<f32>(0.0008, 0.0008, 0.0009);
  return vec4<f32>(pow(min(c, vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)), 1.0);
}
fn rauchbild(uv: vec2<f32>, warm: vec3<f32>, grau: vec3<f32>) -> vec3<f32> {
  let lp = vec2<f32>(0.15, -0.62);
  let p = uv * 1.25 + vec2<f32>(0.0, -g.zeit * 0.03);
  let m = muster(p);
  let m2 = muster(p + normalize(lp - uv) * 0.03);
  let dicht = smoothstep(0.3, 0.88, m.f);
  let hell = clamp(0.45 + (m.f - m2.f) * 6.0, 0.0, 1.0);
  let licht = exp(-length((uv - lp) * vec2<f32>(0.6, 0.9)) * 1.5);
  var c = warm * 0.05 * licht * licht;
  c = c + mix(grau * 0.10, warm * (0.16 + 2.6 * licht), hell) * dicht * (0.35 + 0.65 * smoothstep(0.3, 0.8, m.rx));
  return c + warm * smoothstep(0.02, 0.0, abs(m.f - 0.62)) * dicht * licht;
}
@fragment fn fs_rauchrot(e: Aus) -> @location(0) vec4<f32> { return fertig(rauchbild(ort(e.uv), vec3<f32>(1.0, 0.030, 0.045), vec3<f32>(0.40, 0.050, 0.065)), e.uv, 1.0); }
@fragment fn fs_rauch(e: Aus) -> @location(0) vec4<f32> { return fertig(rauchbild(ort(e.uv), vec3<f32>(1.0, 0.46, 0.20), vec3<f32>(0.50, 0.42, 0.38)), e.uv, 0.71); }

// Blutrot: eine Wanne voll dicker, glaenzender Fluessigkeit, von oben gesehen
fn hoehe(p0: vec2<f32>) -> f32 {
  let z = g.zeit * 0.11;
  var p = p0;
  var h = 0.0;
  var a = 0.5;
  for (var i = 0; i < 4; i = i + 1) {
    let f = f32(i);
    p = p + 0.62 * sin(p.yx * vec2<f32>(1.05, 1.22) + z * vec2<f32>(1.0, -0.8) * (1.0 + f * 0.23) + vec2<f32>(f * 1.7, f * 2.9));
    h = h + a * sin(p.x * 1.15 + z * 0.9 + f) * cos(p.y * 1.05 - z * 0.7 + f * 1.3);
    p = mat2x2<f32>(0.80, 0.60, -0.60, 0.80) * p * 1.22;
    a = a * 0.60;
  }
  return h;
}
fn lampe(n: vec3<f32>, hv: vec3<f32>, ton: vec3<f32>, nass: f32) -> vec3<f32> {
  let k = max(dot(n, hv), 0.0001);
  return ton * (0.15 * pow(k, 10.0) + 0.95 * pow(k, 70.0)) + vec3<f32>(1.0, 0.42, 0.32) * nass * pow(k, 900.0);
}
@fragment fn fs_rot(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let p = uv * 5.4;
  let d = vec2<f32>(0.012, 0.0);
  let h = hoehe(p);
  let st = vec2<f32>(hoehe(p + d.xy) - h, hoehe(p + d.yx) - h) / d.x;
  let n = normalize(vec3<f32>(-st * 0.80, 1.0));
  let v = normalize(vec3<f32>(-uv * 0.35, 1.0));
  let hoch = smoothstep(-0.8, 0.8, h);
  let rand = pow(1.0 - max(dot(n, v), 0.0), 2.0);
  var c = mix(vec3<f32>(0.004, 0.0001, 0.0003), vec3<f32>(0.11, 0.0009, 0.0030), hoch * hoch);
  let ao = 0.12 + 0.88 * hoch;
  c = c + lampe(n, normalize(v + normalize(vec3<f32>(-0.75, 0.95, 0.62))), vec3<f32>(1.0, 0.030, 0.040), 6.0) * ao * 1.35;
  c = c + lampe(n, normalize(v + normalize(vec3<f32>(1.10, 0.35, 0.40))), vec3<f32>(1.0, 0.045, 0.030), 2.6) * ao * 0.62;
  c = c + lampe(n, normalize(v + normalize(vec3<f32>(0.15, -1.20, 0.34))), vec3<f32>(0.95, 0.008, 0.050), 1.4) * ao * 0.62;
  c = c + vec3<f32>(0.9, 0.010, 0.022) * rand * 0.22 * hoch;
  return fertig(c, e.uv, 0.65);
}

// Lava: dunkle Schollen, in den Fugen Glut, darueber Funken
fn h22(p: vec2<f32>) -> vec2<f32> { let n = h21(p); return vec2<f32>(n, h21(p + 137.0 + floor(n * 911.0))); }
fn hitzeton(x0: f32) -> vec3<f32> {
  let x = clamp(x0, 0.0, 1.6);
  return vec3<f32>(1.0, 0.26, 0.05) * smoothstep(0.0, 0.55, x) * 1.3 + vec3<f32>(0.0, 0.38, 0.12) * smoothstep(0.45, 1.05, x) + vec3<f32>(0.0, 0.12, 0.30) * smoothstep(0.95, 1.6, x);
}
fn schollen(p: vec2<f32>) -> vec3<f32> {
  let i = floor(p);
  let f = fract(p);
  var nr = vec2<f32>(0.0);
  var d1 = 8.0;
  var d2 = 8.0;
  for (var y = -1; y <= 1; y = y + 1) {
    for (var x = -1; x <= 1; x = x + 1) {
      let k = vec2<f32>(f32(x), f32(y));
      let r = k + 0.5 + 0.38 * sin(g.zeit * 0.12 + 6.2831 * h22(i + k)) - f;
      let d = dot(r, r);
      if (d < d1) { d2 = d1; d1 = d; nr = i + k; } else if (d < d2) { d2 = d; }
    }
  }
  return vec3<f32>(sqrt(d1), sqrt(d2) - sqrt(d1), h21(nr));
}
fn funken(uv: vec2<f32>, ton: vec3<f32>, tempo: f32, menge: f32) -> vec3<f32> {
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 3; i = i + 1) {
    let l = f32(i);
    let sc = 9.0 + l * 7.0;
    let q = uv * sc + vec2<f32>(sin(g.zeit * 0.3 + l) * 0.6, -g.zeit * tempo * (1.0 + l * 0.4) * sc * 0.08);
    let nr = floor(q);
    let h = h21(nr + l * 31.0);
    if (h > 1.0 - menge) {
      let d = length(fract(q) - 0.5 - (h22(nr + 7.0) - 0.5) * 0.7);
      c = c + ton * exp(-d * d * (700.0 - l * 220.0)) * (0.6 + 0.4 * sin(g.zeit * (1.5 + 2.0 * h) + h * 40.0)) * (1.4 - l * 0.35);
    }
  }
  return c;
}
@fragment fn fs_glut(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let rd = normalize(vec3<f32>(uv.x, uv.y - 0.62, 1.15));
  var c = vec3<f32>(0.04, 0.011, 0.005);
  if (rd.y < -0.02) {
    let w = -2.4 / rd.y;
    var p = vec2<f32>(rd.x, rd.z) * w * 0.42 + vec2<f32>(0.0, z * 0.045);
    p = p + 0.012 * vec2<f32>(sin(p.y * 9.0 + z * 2.2), cos(p.x * 8.0 - z * 1.8));
    let q = p + 0.32 * vec2<f32>(fbm(p * 1.2 + z * 0.03), fbm(p * 1.2 - z * 0.025 + 5.0));
    let vo = schollen(q * 1.5);
    let hitze = pow(clamp(fbm(q * 1.4 - vec2<f32>(z * 0.09, z * 0.04)) * 1.35, 0.0, 1.0), 2.6) * 1.5;
    let stein0 = vec3<f32>(0.022, 0.017, 0.016) * (0.35 + fbm(q * 7.0) * 0.5 + smoothstep(0.0, 0.25, vo.y) * 0.5) * 0.8;
    let stein = stein0 + hitzeton(hitze * 0.7) * exp(-vo.y * 9.0) * 0.06;
    var glut = hitzeton(hitze) * exp(-vo.y * 20.0) * 0.9 + hitzeton(min(1.6, hitze + 0.3)) * exp(-vo.y * 70.0) * 1.6 * smoothstep(0.05, 0.4, hitze);
    glut = glut + hitzeton(0.3) * 0.06 * smoothstep(0.9, 1.0, vo.z) * (0.5 + 0.5 * sin(z * 0.7 + vo.z * 30.0));
    c = mix(stein + glut, c, 1.0 - exp(-w * 0.07));
  }
  return fertig(c + funken(uv, vec3<f32>(1.0, 0.55, 0.2), 0.9, 0.06), e.uv, 0.38);
}

fn fbm2(p: vec2<f32>) -> f32 { return (vnoise(p) * 0.5 + vnoise(M2 * p) * 0.25 + vnoise(M2 * (M2 * p)) * 0.125) / 0.875; }
fn stern(s: vec2<f32>, ab: f32, eng: f32) -> vec2<f32> {
  let nr = floor(s);
  let z = h21(nr);
  let d = length(fract(s) - 0.5 - (h22(nr) - 0.5) * 0.6);
  return vec2<f32>(step(ab, z) * exp(-d * d * eng), z);
}

// Schwarzes Loch: die Strahlen laufen schrittweise vorbei und werden gebogen, darum sieht man die Scheibe auch
// ueber und unter dem Schatten
fn scheibe(q: vec2<f32>, r: f32, zeit: f32) -> f32 {
  let w = zeit * 2.6 / pow(r, 1.5);
  let p = mat2x2<f32>(cos(w), sin(w), -sin(w), cos(w)) * q;
  return fbm(p * 1.1 + 7.0) * 0.65 + fbm2(vec2<f32>(r * 3.6, dot(p, vec2<f32>(0.35)))) * 0.35;
}
@fragment fn fs_loch(e: Aus) -> @location(0) vec4<f32> {
  let uv = mat2x2<f32>(0.955, 0.296, -0.296, 0.955) * (ort(e.uv) - vec2<f32>(0.10, -0.02));
  let a = g.zeit * 0.012;
  let ro = 13.0 * vec3<f32>(cos(0.17) * sin(a), sin(0.17), -cos(0.17) * cos(a));
  let fw = normalize(-ro);
  let rt = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), fw));
  var v = normalize(fw * 1.35 + uv.x * rt + uv.y * cross(fw, rt));
  var p = ro;
  var c = vec3<f32>(0.0);
  let m = cross(p, v);
  let h2 = dot(m, m);
  var frei = 1.0;
  var drin = false;
  p = p + v * 4.0 * step(8.0, sqrt(h2) + 4.0);
  for (var i = 0; i < 84; i = i + 1) {
    let r = length(p);
    let dt = clamp(r * 0.11, 0.05, 1.1);
    v = v - 1.5 * h2 * p / (r * r * r * r * r) * dt;
    let q = p + v * dt;
    if (p.y * q.y < 0.0) {
      let d = mix(p, q, p.y / (p.y - q.y)).xz;
      let rr = length(d);
      if (rr > 2.3 && rr < 8.6) {
        // Zwei versetzte Durchlaeufe, damit sich das Muster nie endlos aufwickelt
        let u = g.zeit / 26.0;
        let f1 = fract(u);
        let n = mix(scheibe(d, rr, f1 * 26.0), scheibe(d + 3.0, rr, fract(u + 0.5) * 26.0), abs(f1 * 2.0 - 1.0));
        let dichte = smoothstep(2.3, 2.9, rr) * (1.0 - smoothstep(4.2, 8.6, rr)) * smoothstep(0.22, 0.72, n);
        let heiss = exp(-(rr - 2.3) * 0.62);
        let ton = mix(vec3<f32>(0.9, 0.035, 0.018), vec3<f32>(1.0, 0.40, 0.11), heiss) + vec3<f32>(0.0, 0.42, 0.34) * heiss * heiss;
        // Die zulaufende Seite ist heller
        let seite = 1.0 + 0.75 * dot(normalize(vec3<f32>(-d.y, 0.0, d.x)), normalize(-v));
        c = c + frei * ton * dichte * (0.35 + 3.6 * heiss) * seite * seite;
        frei = frei * (1.0 - 0.75 * dichte);
      }
    }
    p = q;
    if (r < 1.02) { drin = true; break; }
    if (r > 15.0 && dot(p, v) > 0.0) { break; }
  }
  if (!drin) {
    v = normalize(v);
    let o = vec2<f32>(atan2(v.x, v.z), v.y);
    let s0 = stern(o * 34.0, 0.93, 160.0);
    c = c + frei * vec3<f32>(1.0, 0.72, 0.58) * s0.x * (0.35 + 0.65 * fract(s0.y * 91.0));
    c = c + frei * vec3<f32>(0.30, 0.016, 0.020) * pow(fbm(o * 2.4), 3.0) * 0.7;
  }
  return fertig(c, e.uv, 0.47);
}

// Drachenhaut: spitze Schuppen in versetzten Reihen. Eine langsame Welle hebt sie an, in den Ritzen glueht es
@fragment fn fs_schuppen(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  var p = mat2x2<f32>(0.94, 0.34, -0.34, 0.94) * uv * 5.6;
  p = p + 0.42 * sin(p.yx * vec2<f32>(0.55, 0.70) + vec2<f32>(z * 0.05, 1.3 - z * 0.04)) + vec2<f32>(0.0, z * 0.02);
  var q = vec2<f32>(0.0);
  var nr = vec2<f32>(0.0);
  var ritze = 1.0;
  var rand = 0.0;
  let reihe = floor((p.y + 0.883) / 0.5);
  for (var k = 0; k < 4; k = k + 1) {
    let y = reihe - f32(k);
    let versatz = 0.5 * (y - 2.0 * floor(y * 0.5));
    let x = floor(p.x - versatz + 0.5);
    let o = p - vec2<f32>(x + versatz, y * 0.5);
    let d = max(length(o - vec2<f32>(0.35, 0.0)), length(o + vec2<f32>(0.35, 0.0))) - 0.95;
    if (d < 0.0) { q = o; nr = vec2<f32>(x + versatz, y); rand = -d; break; }
    ritze = min(ritze, d);
  }
  let welle = sin(nr.y * 0.42 + nr.x * 0.55 - z * 0.55 + h21(nr * 2.0 + 3.0) * 0.8);
  var n = normalize(vec3<f32>(q.x * 1.25 + 0.13 * q.x / (abs(q.x) + 0.07), q.y * 0.75 + 0.36 + 0.20 * welle, 0.9));
  let korn = (vec2<f32>(vnoise(p * vec2<f32>(26.0, 7.0)), vnoise(p * vec2<f32>(26.0, 7.0) + 40.0)) - 0.5) * 0.07;
  n = normalize(n + vec3<f32>(korn, 0.0));
  let v = normalize(vec3<f32>(-uv * 0.5, 1.0));
  let l1 = normalize(vec3<f32>(-0.7, 0.75, 0.75));
  let l2 = normalize(vec3<f32>(0.9, -0.5, 0.45));
  // Dunkler Saum statt Treppenstufen
  let schatten = (0.15 + 0.85 * smoothstep(0.0, 0.30, ritze)) * smoothstep(0.0, 0.035, rand);
  let kante = smoothstep(0.02, 0.05, rand) * (1.0 - smoothstep(0.05, 0.12, rand));
  let g1 = max(dot(n, normalize(l1 + v)), 0.0001);
  let g2 = max(dot(n, normalize(l2 + v)), 0.0001);
  let auf = max(dot(n, l1), 0.0);
  var c = vec3<f32>(0.016, 0.011, 0.012) * (0.4 + 0.8 * auf);
  c = c + (vec3<f32>(0.42, 0.10, 0.075) * pow(g1, 14.0) * 0.30 + vec3<f32>(1.0, 0.50, 0.36) * pow(g1, 70.0) * 0.30) * schatten;
  c = c + vec3<f32>(0.85, 0.020, 0.030) * pow(g2, 9.0) * 0.20 * schatten;
  c = c + vec3<f32>(0.55, 0.06, 0.04) * kante * (0.25 + 0.5 * auf) * schatten;
  let hitze = smoothstep(0.42, 0.80, fbm(nr * vec2<f32>(0.17, 0.10) + vec2<f32>(z * 0.035, -z * 0.05))) * (0.55 + 0.45 * welle);
  c = c + (vec3<f32>(1.0, 0.10, 0.02) * exp(-ritze * 11.0) * 1.7 + vec3<f32>(1.0, 0.42, 0.10) * exp(-ritze * 40.0) * 2.4) * hitze;
  return fertig(c, e.uv, 0.65);
}

// Nordlicht: Vorhaenge aus Licht ueber stillem Wasser
fn himmel(uv: vec2<f32>) -> vec3<f32> {
  let z = g.zeit * 0.10;
  let s0 = stern(uv * 30.0, 0.94, 240.0);
  var c = vec3<f32>(0.006, 0.003, 0.009) + vec3<f32>(0.9, 0.75, 0.8) * s0.x * 0.5 * (0.6 + 0.4 * sin(g.zeit * (0.6 + s0.y) + s0.y * 60.0));
  for (var i = 0; i < 4; i = i + 1) {
    let f = f32(i);
    let x = uv.x * (0.9 + f * 0.22) + f * 3.7;
    let falte = fbm2(vec2<f32>(x * 1.3 + z * 0.35, z * 0.5 + f)) - 0.5;
    let d = uv.y - (-0.16 + f * 0.085 + 0.30 * falte + 0.05 * sin(x * 2.2 + z * 1.3));
    let w = x + falte * 1.6;
    let strahl = 0.30 + 0.95 * pow(vnoise(vec2<f32>(w * 15.0, z * 1.2 + f * 9.0)), 2.0) + 0.5 * vnoise(vec2<f32>(w * 42.0 + z, f));
    let band = smoothstep(-0.012, 0.035, d) * exp(-d * (5.6 + f * 0.7)) * strahl * smoothstep(0.36, 0.70, fbm2(vec2<f32>(x * 0.9 - z * 0.4, f * 5.0 + z * 0.3)));
    let ton = mix(vec3<f32>(1.0, 0.035, 0.050), vec3<f32>(0.34, 0.020, 0.36), smoothstep(0.05, 0.50, d));
    c = c + (ton + vec3<f32>(0.25, 0.22, 0.12) * exp(-max(d, -0.02) * 38.0)) * band * (1.15 - f * 0.16);
  }
  return c;
}
fn ufer(x: f32) -> f32 { return -0.258 + 0.154 * pow(fbm(vec2<f32>(x * 1.7 + 4.0, 0.5)), 1.7); }
@fragment fn fs_nordlicht(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let wasser = -0.27;
  var c: vec3<f32>;
  if (uv.y > wasser) {
    c = mix(vec3<f32>(0.0015, 0.0008, 0.0014), himmel(uv), smoothstep(0.0, 0.004, uv.y - ufer(uv.x)));
  } else {
    let tief = wasser - uv.y;
    let k = 1.0 / (tief + 0.05);
    let w = vec2<f32>((vnoise(vec2<f32>(uv.x * k * 1.2, k * 3.0 + g.zeit * 0.35)) - 0.5) * 0.05, (vnoise(vec2<f32>(uv.x * k * 2.4, k * 8.0 - g.zeit * 0.7)) - 0.5) * 0.13) * (0.3 + tief * 3.0);
    let sp = vec2<f32>(uv.x, wasser + tief * 1.15) + w;
    c = himmel(sp) * smoothstep(-0.01, 0.02, sp.y - ufer(sp.x)) * (0.62 - tief * 0.5) * vec3<f32>(0.9, 0.8, 0.9);
  }
  return fertig(c, e.uv, 0.59);
}

// Fluessigmetall: sieben Tropfen, die sich verbinden und in sich selbst spiegeln
var<private> tropfen: array<vec4<f32>, 7>;
fn smin(a: f32, b: f32, k: f32) -> f32 {
  let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
  return mix(b, a, h) - k * h * (1.0 - h);
}
fn abstand(p: vec3<f32>) -> f32 {
  var d = 1000.0;
  for (var i = 0; i < 7; i = i + 1) { d = smin(d, length(p - tropfen[i].xyz) - tropfen[i].w, 0.95); }
  return d + 0.02 * sin(p.x * 4.0 + g.zeit * 1.3) * sin(p.y * 5.0 - g.zeit) * sin(p.z * 4.0 + g.zeit * 0.7);
}
fn normale(p: vec3<f32>) -> vec3<f32> {
  let h = vec2<f32>(0.003, 0.0);
  return normalize(vec3<f32>(abstand(p + h.xyy) - abstand(p - h.xyy), abstand(p + h.yxy) - abstand(p - h.yxy), abstand(p + h.yyx) - abstand(p - h.yyx)));
}
fn studio(d0: vec3<f32>) -> vec3<f32> {
  let a = g.zeit * 0.045;
  let d = vec3<f32>(cos(a) * d0.x + sin(a) * d0.z, d0.y, -sin(a) * d0.x + cos(a) * d0.z);
  var c = vec3<f32>(0.016, 0.012, 0.010) * (0.6 + 0.4 * d.y);
  c = c + vec3<f32>(1.0, 0.86, 0.70) * smoothstep(0.55, 0.85, d.y) * 1.5 * (0.8 + 0.2 * sin(d.x * 4.0));
  c = c + vec3<f32>(1.0, 0.36, 0.12) * (1.0 - smoothstep(0.0, 0.32, abs(d.y - 0.08))) * smoothstep(0.25, 0.85, -d.x) * 2.6;
  c = c + vec3<f32>(1.0, 0.62, 0.24) * (1.0 - smoothstep(0.0, 0.22, abs(d.y + 0.06))) * smoothstep(0.5, 0.92, d.x) * 1.5;
  c = c + vec3<f32>(1.0, 0.66, 0.40) * smoothstep(0.94, 1.0, sin(atan2(d.z, d.x) * 5.0 + 1.0)) * (1.0 - smoothstep(0.0, 0.45, abs(d.y - 0.05))) * 0.7;
  return c + vec3<f32>(0.09, 0.035, 0.018) * (1.0 - smoothstep(-0.7, 0.1, d.y));
}
fn schimmer(n: vec3<f32>, rd: vec3<f32>) -> vec3<f32> {
  let f0 = vec3<f32>(0.96, 0.74, 0.58);
  return f0 + (1.0 - f0) * pow(1.0 - clamp(dot(n, -rd), 0.0, 1.0), 5.0);
}
@fragment fn fs_metall(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  for (var i = 0; i < 7; i = i + 1) {
    let k = f32(i);
    let f = 1.0 + k * 0.13;
    tropfen[i] = vec4<f32>(sin(z * 0.22 * f + k * 1.7) * 2.9 + sin(z * 0.13 + k) * 0.4, cos(z * 0.25 * f + k * 2.3) * 1.45, sin(z * 0.2 * f + k * 4.1) * 1.1,
      0.66 + 0.24 * sin(k * 2.1 + z * 0.35) + select(0.0, 0.3, i == 0));
  }
  let ca = 0.35 * sin(z * 0.05);
  let ro = 9.6 * vec3<f32>(cos(0.10) * sin(ca), sin(0.10), -cos(0.10) * cos(ca));
  let fw = normalize(-ro);
  let rt = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), fw));
  let rd = normalize(fw * 1.75 + uv.x * rt + uv.y * cross(fw, rt));
  var c = vec3<f32>(0.9, 0.30, 0.10) * 0.035 * exp(-length(uv * vec2<f32>(0.6, 1.0)) * 2.0);
  let b = dot(ro, rd);
  let h0 = b * b - dot(ro, ro) + 24.01;
  if (h0 > 0.0) {
    let t1 = sqrt(h0) - b;
    // Auch knapp verfehlte Strahlen zaehlen anteilig, sonst gaebe es Treppchen am Rand
    var w0 = max(0.0, -b - sqrt(h0));
    var nah = 1.0;
    var beste = w0;
    let px = 0.8 / g.res.y;
    for (var i = 0; i < 72; i = i + 1) {
      let d = abstand(ro + rd * w0);
      let w = d / w0;
      if (w < nah) { nah = w; beste = w0; }
      if (w < px * 0.3) { break; }
      w0 = w0 + d * 0.92;
      if (w0 > t1) { break; }
    }
    let deckung = 1.0 - smoothstep(px * 0.3, px * 1.6, nah);
    if (deckung > 0.0) {
      let p = ro + rd * beste;
      let n = normale(p);
      let r = reflect(rd, n);
      let q = p + n * 0.02;
      var s0 = 0.06;
      var innen = false;
      for (var i = 0; i < 20; i = i + 1) {
        let d = abstand(q + r * s0);
        if (d < 0.01) { innen = true; break; }
        s0 = s0 + d;
        if (s0 > 6.0) { break; }
      }
      var bild = studio(r);
      if (innen) {
        let n2 = normale(q + r * s0);
        bild = studio(reflect(r, n2)) * schimmer(n2, r) * 0.85;
      }
      bild = bild * schimmer(n, rd) * (0.55 + 0.45 * clamp(abstand(p + n * 0.35) / 0.35, 0.0, 1.0));
      bild = bild + vec3<f32>(1.0, 0.42, 0.16) * pow(1.0 - clamp(dot(n, -rd), 0.0, 1.0), 3.0) * 0.14;
      c = mix(c, bild, deckung);
    }
  }
  return fertig(c, e.uv, 0.44);
}

// Glutflecken: zwei weiche Lichter, sonst nichts
@fragment fn fs_bisher(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit * 0.07;
  let a = length((uv - vec2<f32>(-0.55 + 0.12 * sin(z), -0.42)) * vec2<f32>(0.8, 1.1));
  let b = length((uv - vec2<f32>(0.62, 0.40 + 0.10 * cos(z * 0.8))) * vec2<f32>(0.9, 1.2));
  return fertig(vec3<f32>(1.0, 0.24, 0.06) * exp(-a * a * 4.5) * 0.55 + vec3<f32>(1.0, 0.10, 0.07) * exp(-b * b * 6.0) * 0.30, e.uv, 0.5);
}

fn dreh2(a: f32) -> mat2x2<f32> { return mat2x2<f32>(cos(a), sin(a), -sin(a), cos(a)); }

// Mond: Kugel im Streiflicht. Stereografisch abgebildet bleiben Krater auch am Rand rund auf der Kugel
fn krater(q: vec2<f32>, teil: f32, menge: f32, tiefe: f32) -> vec3<f32> {
  var b = vec3<f32>(0.0);
  let z = q * teil;
  let i = floor(z);
  for (var y = -1; y <= 1; y = y + 1) {
    for (var x = -1; x <= 1; x = x + 1) {
      let k = i + vec2<f32>(f32(x), f32(y));
      let c = k + floor(teil * 31.0);
      if (h21(c + 57.0) > menge) { continue; }
      let r = mix(0.09, 0.42, pow(h21(c + 211.0), 3.0));
      let o = z - (k + 0.18 + 0.64 * h22(c));
      let l = max(length(o), 0.0001);
      let d = l / r;
      if (d > 2.4) { continue; }
      // Napf mit flachem Boden, Wall und auslaufendem Auswurf
      let wall = exp(-(d - 1.0) * (d - 1.0) * 26.0);
      var st = -13.0 * (d - 1.0) * wall;
      if (d < 1.0) { st = st + 2.2 * d * smoothstep(0.30, 0.80, d); }
      b = b + vec3<f32>(st * o / l * tiefe, (wall * 0.55 - (1.0 - smoothstep(0.55, 0.95, d)) * 0.35) * (0.35 + r));
    }
  }
  return b;
}
@fragment fn fs_mond(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let m = vec2<f32>(0.34, 0.03);
  let R = 0.385;
  let o = (uv - m) / R;
  let r2 = dot(o, o);
  let px = 1.0 / (g.res.y * R);
  let l = normalize(vec3<f32>(-0.84, 0.36, 0.40));
  let s1 = stern(dreh2(0.6) * uv * 44.0 + 9.0, 0.90, 210.0);
  let s2 = stern(dreh2(1.0) * uv * 19.0 - 31.0, 0.93, 190.0);
  var c = vec3<f32>(0.012, 0.0016, 0.0030) * (0.6 + uv.y);
  c = c + vec3<f32>(1.0, 0.74, 0.62) * (s1.x * 0.35 + s2.x * 1.5) * (0.6 + 0.4 * sin(z * (0.4 + s1.y) + s2.y * 50.0));
  let nebel = fbm(uv * vec2<f32>(1.3, 2.2) + vec2<f32>(z * 0.006, 4.0));
  c = c + vec3<f32>(0.42, 0.020, 0.040) * pow(nebel, 3.2) * 0.85;
  if (r2 < 1.0 + 4.0 * px) {
    let n = vec3<f32>(o, sqrt(max(1.0 - r2, 0.0)));
    // Kaum merkliches Schwanken, wie es der echte Mond auch macht
    let k = normalize(n + vec3<f32>(0.05 * sin(z * 0.021), 0.04 * cos(z * 0.017), 0.0) * n.z);
    let q = k.xy / (1.0 + k.z) * 2.0;
    var b = krater(q, 1.45, 0.62, 0.50) + krater(q, 3.6, 0.70, 0.52) + krater(q, 8.0, 0.80, 0.50) + krater(q, 17.0, 0.75, 0.42);
    let f0 = fbm(q * 24.0);
    let korn = vec2<f32>(f0 - fbm(q * 24.0 + vec2<f32>(0.35, 0.0)), f0 - fbm(q * 24.0 + vec2<f32>(0.0, 0.35)));
    let huegel = vec2<f32>(fbm(q * 5.0) - fbm(q * 5.0 + vec2<f32>(0.12, 0.0)), fbm(q * 5.0) - fbm(q * 5.0 + vec2<f32>(0.0, 0.12)));
    let meer = smoothstep(0.46, 0.57, fbm(q * 1.05 + vec2<f32>(3.4, 8.1)) + 0.14 * (fbm(q * 5.0 + 7.0) - 0.5));
    b = b * vec3<f32>(vec2<f32>(1.0 - 0.70 * meer), 1.0 - 0.4 * meer);
    let nb = normalize(n - vec3<f32>(b.xy + korn * (1.5 - 0.9 * meer) + huegel * 1.5, 0.0) * 0.60);
    let tag = smoothstep(-0.05, 0.22, dot(n, l));
    let auf = pow(max(dot(nb, l), 0.0), 0.85) * tag;
    // Strahlenkranz um einen jungen Krater
    let sk = q - vec2<f32>(-0.46, -0.72);
    let sd = length(sk);
    let kranz = exp(-sd * 1.7) * pow(vnoise(vec2<f32>(atan2(sk.y, sk.x) * 5.0 + 20.0, 0.5)), 2.5) * smoothstep(0.04, 0.10, sd) + 0.7 * (1.0 - smoothstep(0.04, 0.075, sd));
    let weiss = mix(0.78, 0.15, meer * 0.92) * (0.62 + 0.75 * fbm(q * 8.0 + 2.0)) + b.z * 0.22 + kranz * 0.55;
    let ton = mix(vec3<f32>(1.0, 0.37, 0.21), vec3<f32>(1.0, 0.11, 0.09), meer * 0.75);
    var flaeche = ton * max(weiss, 0.02) * auf * 1.75;
    // Erdlicht auf der Nachtseite und ein feiner Saum
    flaeche = flaeche + vec3<f32>(0.16, 0.012, 0.022) * max(weiss, 0.02) * (0.30 + 0.70 * n.z) * 0.16;
    flaeche = flaeche + vec3<f32>(1.0, 0.20, 0.10) * pow(1.0 - n.z, 4.0) * 0.45 * smoothstep(-0.2, 0.7, dot(n, l));
    c = mix(c, flaeche, 1.0 - smoothstep(1.0 - 2.5 * px, 1.0 + 1.5 * px, sqrt(r2)));
  }
  // Hof und Wolken, die davor vorbeiziehen
  let aussen = max(sqrt(r2) - 1.0, 0.0);
  let zurs = 0.5 + 0.5 * dot(normalize(o), l.xy);
  c = c + vec3<f32>(1.0, 0.10, 0.07) * (exp(-aussen * 4.2) * 0.20 + exp(-aussen * 22.0) * 0.22) * (0.25 + 0.75 * zurs) * step(1.0, r2 + 3.0 * px);
  let wp = uv * vec2<f32>(1.05, 3.1) + vec2<f32>(z * 0.014, 0.0);
  let wv = fbm(wp + 1.7 * vec2<f32>(fbm(wp * 0.9 + 3.0), fbm(wp * 0.9 + 8.0 - z * 0.006)));
  let hoehe = smoothstep(0.10, -0.42, uv.y);
  let dicht = smoothstep(0.50, 0.82, wv + 0.22 * hoehe - 0.03) * (0.25 + 0.75 * hoehe);
  let nah = exp(-length((uv - m - vec2<f32>(-0.12, 0.02)) * vec2<f32>(0.8, 1.1)) * 2.2);
  let saum = smoothstep(0.42, 0.58, wv + 0.22 * hoehe) * (1.0 - smoothstep(0.58, 0.86, wv + 0.22 * hoehe));
  c = mix(c, vec3<f32>(1.0, 0.12, 0.08) * (0.010 + 0.42 * nah) * (0.20 + 1.1 * saum), dicht * 0.92);
  return fertig(c, e.uv, 0.34);
}

// Berge: Ketten im Dunst, dahinter eine tiefe Sonne
fn kamm(x: f32, saat: f32) -> f32 {
  var r = 0.0;
  var a = 0.56;
  var p = x;
  var w = 1.0;
  for (var i = 0; i < 6; i = i + 1) {
    let n = 1.0 - abs(2.0 * vnoise(vec2<f32>(p, saat + f32(i) * 5.0 + 0.5)) - 1.0);
    let q = n * n * w;
    w = clamp(q * 1.9, 0.0, 1.0);
    r = r + a * q;
    a = a * 0.47;
    p = p * 2.13 + 3.7;
  }
  return r;
}
// Tannen auf einer Kante: x in Baeumen, y Hoehe ueber dem Boden in Baumhoehen
fn tannen(x: f32, y: f32, weich: f32) -> f32 {
  if (y > 1.05) { return 0.0; }
  var m = 0.0;
  for (var r = 0; r < 2; r = r + 1) {
    let q = x * (1.0 + 0.7 * f32(r)) + f32(r) * 13.7;
    let i = floor(q);
    for (var k = -1; k <= 1; k = k + 1) {
      let w = h22(vec2<f32>(i + f32(k), 77.0 + f32(r)));
      let hoch = (0.34 + 0.66 * w.y * w.y) * (1.0 - 0.38 * f32(r));
      let v = y / hoch;
      if (v > 1.0) { continue; }
      let d = abs(q - i - f32(k) - 0.5 - (w.x - 0.5) * 0.8);
      // Nach oben schmaler, die Aeste stufen den Umriss
      let br = (0.05 + 0.46 * (1.0 - v)) * (0.62 + 0.38 * (1.0 - fract(v * 7.0 + w.x))) * hoch;
      m = max(m, smoothstep(-weich, weich, br - d));
    }
  }
  return m;
}
@fragment fn fs_berge(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let px = 1.0 / g.res.y;
  let so = vec2<f32>(0.26, 0.150);
  let sd = length(uv - so);
  let quer = exp(-pow(abs(uv.x - so.x) * 1.25, 1.4));
  let dunst = mix(vec3<f32>(0.30, 0.018, 0.045), vec3<f32>(1.0, 0.185, 0.085), quer);
  var c = vec3<f32>(0.0);
  var frei = 1.0;
  // Von vorn nach hinten: was verdeckt ist, wird gar nicht erst gerechnet
  for (var i = 0; i < 7; i = i + 1) {
    let f = f32(i) / 6.0;
    let x = uv.x * mix(0.80, 2.3, f) + f32(i) * 11.3 + z * mix(0.0050, 0.0010, f);
    var h = mix(-0.50, 0.030, pow(f, 0.70)) + mix(0.36, 0.150, f) * kamm(x, f32(i) * 41.0) * (0.70 + 0.6 * vnoise(vec2<f32>(x * 0.8, 3.0 + f32(i))));
    if (i == 0) { h = h - 0.03; }
    var d = h - uv.y;
    var baum = 0.0;
    if (i == 0) { baum = tannen(x * 26.0, -d / 0.098, px * 24.0); }
    if (i == 1) { baum = tannen(x * 52.0, -d / 0.044, px * 52.0); }
    if (d < -px && baum <= 0.0) { continue; }
    let deck = max(smoothstep(-px, px, d), baum);
    d = max(d, 0.0);
    let steil = kamm(x + 0.02, f32(i) * 41.0) - kamm(x - 0.02, f32(i) * 41.0);
    let nahsonne = exp(-abs(uv.x - so.x) * 2.4);
    var ton = dunst * mix(0.0022, 0.26, pow(f, 1.5));
    ton = ton * (1.0 + clamp(-steil * sign(uv.x - so.x) * 4.0, -0.5, 1.2) * exp(-d * 9.0) * smoothstep(0.1, 0.5, f));
    ton = ton + vec3<f32>(1.0, 0.26, 0.12) * exp(-d * 130.0) * nahsonne * (0.02 + 0.30 * f);
    // Nebel steht in den Taelern und zieht langsam
    let nb = fbm(vec2<f32>(uv.x * 2.0 + z * 0.016 * (1.3 - f) + f32(i) * 4.0, uv.y * 5.0 + f32(i) * 2.0));
    let nebel = smoothstep(0.05, 0.36, d + 0.26 * (nb - 0.48)) * mix(0.42, 0.92, f);
    ton = mix(ton, dunst * mix(0.11, 0.46, f), nebel);
    c = c + frei * deck * ton;
    frei = frei * (1.0 - deck);
    if (frei < 0.004) { break; }
  }
  if (frei > 0.004) {
    let hoch = clamp((uv.y - 0.02) * 1.75, 0.0, 1.0);
    var h = mix(dunst * 0.62, vec3<f32>(0.020, 0.0022, 0.0085), pow(hoch, 0.52));
    let band = fbm(vec2<f32>(uv.x * 0.9 + z * 0.006 + 0.5 * fbm(uv * 2.0), uv.y * 8.0 + 0.8 * fbm(uv * 1.7 + 4.0)));
    let wolke = smoothstep(0.44, 0.72, band);
    h = h * (0.75 + 0.35 * wolke) + vec3<f32>(1.0, 0.16, 0.09) * wolke * exp(-sd * 3.0) * 0.30;
    let scheibe = 1.0 - smoothstep(0.105 - px, 0.105 + px, sd);
    let rot = mix(vec3<f32>(1.0, 0.17, 0.07), vec3<f32>(1.0, 0.36, 0.15), smoothstep(-0.10, 0.09, uv.y - so.y));
    h = mix(h, rot * 3.6, scheibe * (1.0 - 0.62 * smoothstep(0.50, 0.66, band)));
    h = h + vec3<f32>(1.0, 0.15, 0.07) * (exp(-max(sd - 0.105, 0.0) * 7.0) * 0.42 + exp(-max(sd - 0.105, 0.0) * 40.0) * 0.5) * (1.0 - scheibe);
    let st = stern(dreh2(0.6) * uv * 38.0 + 4.0, 0.93, 220.0);
    h = h + vec3<f32>(1.0, 0.8, 0.7) * st.x * 0.55 * smoothstep(0.16, 0.45, uv.y);
    c = c + frei * h;
  }
  return fertig(c, e.uv, 0.50);
}

// Duenen bei tiefer Sonne: scharfe Kaemme, lange Schatten, feine Rippel
fn duene(p: vec2<f32>) -> f32 {
  let w = p + vec2<f32>(0.95 * sin(p.y * 0.33 + 1.0) + 0.22 * sin(p.y * 0.93), 0.8 * sin(p.x * 0.29 + 2.0));
  let a = sin(w.x * 0.47 + 0.9 * sin(w.y * 0.27 + 0.7) + 0.22 * w.y);
  let b = sin(w.x * 0.36 - w.y * 0.52 + 1.1 * sin(w.x * 0.27) + 2.2);
  let ka = 1.0 - sqrt(a * a + 0.0005);
  let kb = 1.0 - sqrt(b * b + 0.0100);
  return 1.30 * ka * ka * (0.72 + 0.28 * sin(w.y * 0.21 + 0.6)) + 0.30 * kb * kb;
}
@fragment fn fs_duenen(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let ro = vec3<f32>(3.2 + 1.5 * sin(z * 0.021), 2.35 + 0.10 * sin(z * 0.034), 1.0 + 1.1 * sin(z * 0.0147));
  let rd = normalize(vec3<f32>(uv.x, uv.y - 0.225, 1.18));
  let l = normalize(vec3<f32>(0.90, 0.225 + 0.035 * sin(z * 0.027), 0.36));
  let so = normalize(vec3<f32>(0.62, 0.085, 1.0));
  let sw = length(uv - vec2<f32>(0.60, 0.330)) * 0.80;
  let rand = mix(vec3<f32>(0.34, 0.022, 0.045), vec3<f32>(1.0, 0.200, 0.090), exp(-sw * 2.2)) * (0.16 + 0.50 * exp(-sw * 2.0));
  var c = mix(rand, vec3<f32>(0.020, 0.0022, 0.0080), pow(clamp(rd.y * 2.3 + 0.02, 0.0, 1.0), 0.50));
  let scheibe = 1.0 - smoothstep(0.050, 0.0525, sw);
  c = c + vec3<f32>(1.0, 0.13, 0.06) * exp(-max(sw - 0.051, 0.0) * 9.0) * 0.45 * (1.0 - scheibe);
  c = mix(c, mix(vec3<f32>(1.0, 0.15, 0.06), vec3<f32>(1.0, 0.34, 0.14), smoothstep(0.02, 0.16, rd.y)) * 3.4, scheibe);
  let s1 = stern(dreh2(0.6) * uv * 36.0 + 3.0, 0.92, 210.0);
  c = c + vec3<f32>(1.0, 0.8, 0.7) * s1.x * 0.9 * fract(s1.y * 91.0) * smoothstep(0.10, 0.36, rd.y);
  var t0 = 0.6;
  var t1 = 0.6;
  var trifft = false;
  if (rd.y < 0.04) {
    for (var i = 0; i < 80; i = i + 1) {
      let p = ro + rd * t0;
      let d = p.y - duene(p.xz);
      if (d < 0.0) { trifft = true; break; }
      t1 = t0;
      if (t0 > 46.0) { break; }
      t0 = t0 + max(d * 0.55, 0.006 + 0.007 * t0);
    }
  }
  if (trifft) {
    // Den Treffer zwischen den letzten beiden Schritten einkreisen, sonst sieht man Hoehenlinien
    for (var i = 0; i < 6; i = i + 1) {
      let tm = 0.5 * (t0 + t1);
      let pm = ro + rd * tm;
      if (pm.y < duene(pm.xz)) { t0 = tm; } else { t1 = tm; }
    }
    let p = ro + rd * t0;
    let h = 0.004 + 0.0035 * t0;
    let st = vec2<f32>(duene(p.xz + vec2<f32>(h, 0.0)) - duene(p.xz - vec2<f32>(h, 0.0)), duene(p.xz + vec2<f32>(0.0, h)) - duene(p.xz - vec2<f32>(0.0, h))) / (2.0 * h);
    // Rippel laufen quer zum Hang und verschwinden in der Ferne
    let rq = dot(p.xz, vec2<f32>(0.86, 0.5)) * 21.0 + 2.2 * vnoise(p.xz * 1.3) + st.x * 3.0;
    let rippel = cos(rq) * 0.16 * exp(-t0 * 0.23) * (0.35 + 0.65 * vnoise(p.xz * 0.8 + 4.0));
    let n = normalize(vec3<f32>(-st.x - rippel, 1.0, -st.y - rippel * 0.5));
    var licht = max(dot(n, l), 0.0);
    // Wandert der Strahl zur Sonne durch eine andere Duene?
    var frei = 1.0;
    var s0 = 0.12;
    for (var i = 0; i < 13; i = i + 1) {
      let q = p + l * s0;
      frei = min(frei, 8.0 * (q.y - duene(q.xz)) / s0);
      if (frei < 0.0 || s0 > 9.0) { break; }
      s0 = s0 * 1.42 + 0.05;
    }
    licht = licht * smoothstep(0.0, 1.0, frei);
    let korn = 0.90 + 0.20 * vnoise(p.xz * 70.0 / (1.0 + t0 * 0.5));
    var sand = vec3<f32>(1.0, 0.315, 0.135) * pow(licht, 1.35) * 1.55 * korn;
    sand = sand + vec3<f32>(0.40, 0.022, 0.050) * (0.020 + 0.060 * n.y);
    // Gegenlicht auf den Kaemmen
    sand = sand + vec3<f32>(1.0, 0.36, 0.17) * pow(max(dot(reflect(rd, n), so), 0.0), 9.0) * 0.55 * smoothstep(0.0, 1.0, frei);
    c = mix(rand * 0.95, sand, exp(-t0 * t0 * 0.0024));
  }
  return fertig(c, e.uv, 0.44);
}

// Galaxie: zwei Arme, Staubbahnen und ein heller Kern, alles dreht sich langsam als Ganzes
@fragment fn fs_galaxie(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let tief = fbm(uv * 1.6 + 5.0);
  var c = vec3<f32>(0.010, 0.0014, 0.0040) + vec3<f32>(0.34, 0.014, 0.060) * pow(tief, 4.0) * 0.9;
  let s1 = stern(dreh2(0.6) * uv * 58.0 + 20.0, 0.86, 230.0);
  let s2 = stern(dreh2(1.0) * uv * 21.0 - 11.0, 0.92, 260.0);
  c = c + vec3<f32>(1.0, 0.78, 0.68) * (s1.x * 0.55 * fract(s1.y * 91.0) + s2.x * 2.4 * fract(s2.y * 57.0));
  let m = dreh2(0.44) * (uv - vec2<f32>(0.08, 0.015)) * 1.02;
  let p = vec2<f32>(m.x, m.y / 0.46);
  let r = length(p);
  let q = dreh2(z * 0.014) * p;
  // Entlang der Spirale aufgewickelt: dort sind Staub und Sternwolken lang gezogen
  let k = 2.75 * log(r + 0.030);
  let a = dreh2(k) * q;
  let w = atan2(a.y, a.x);
  let n1 = fbm(a * 7.0 + 3.0);
  let n2 = fbm(q * 17.0 + a * 9.0);
  let phase = 2.0 * w + 1.5 * (n1 - 0.5);
  let arm = 0.5 + 0.5 * cos(phase);
  let schmal = pow(arm, 5.0);
  let neben = pow(0.5 + 0.5 * cos(phase * 1.0 + 2.6 + 2.2 * (n2 - 0.5)), 9.0) * 0.45;
  let hoehe = exp(-r * 3.1) * (1.0 - smoothstep(0.66, 1.02, r));
  let klumpen = pow(n2, 2.2) * 2.6;
  let farbe = mix(vec3<f32>(1.0, 0.36, 0.20), vec3<f32>(0.92, 0.050, 0.130), smoothstep(0.06, 0.40, r));
  var sch = farbe * hoehe * (0.10 + 0.22 * arm + (schmal + neben) * (0.35 + 2.3 * klumpen));
  // Dunkle Staubbahnen an der Innenkante der Arme
  let bahn = pow(0.5 + 0.5 * cos(phase + 0.95), 7.0) * smoothstep(0.34, 0.60, n1 * 0.5 + n2 * 0.6) * smoothstep(0.04, 0.13, r);
  sch = sch * (1.0 - 0.90 * bahn);
  // Junge Sterne in den Armen
  let k1 = stern(q * 74.0 + 40.0, 0.55, 90.0);
  let k2 = stern(q * 33.0 + 80.0, 0.80, 160.0);
  sch = sch + vec3<f32>(1.0, 0.58, 0.52) * (k1.x * 1.1 * fract(k1.y * 71.0) + k2.x * 3.6 * pow(fract(k2.y * 37.0), 2.0)) * hoehe * (0.10 + 2.2 * schmal) * (1.0 - bahn);
  // Der Kern ist rund, nicht flach
  let kr = length(m * vec2<f32>(1.0, 1.40));
  sch = sch + vec3<f32>(1.0, 0.50, 0.29) * (exp(-kr * 42.0) * 4.5 + exp(-kr * 13.0) * 0.85 * (1.0 - 0.7 * bahn)) + vec3<f32>(1.0, 0.13, 0.10) * exp(-kr * 5.0) * 0.12;
  return fertig(c + sch * 1.3, e.uv, 0.55);
}

// Stadt bei Nacht: Flug ueber ein Raster aus Haeusern. Von Zelle zu Zelle, darum bleibt es schnell
fn haus(c: vec2<f32>) -> f32 {
  let a = h21(c + 3.0);
  let kern = vnoise(c * 0.155 + 5.0);
  return 0.30 + 1.0 * a * a + 5.0 * pow(kern, 2.7) * (0.30 + 0.70 * h21(c + 19.0));
}
fn fenster(w: vec2<f32>, nr: vec2<f32>, fuss: f32) -> vec3<f32> {
  // Fenster von 0,07 mal 0,10; was kleiner als ein Punkt wird, geht in den Mittelwert ueber
  let q = w / vec2<f32>(0.070, 0.100);
  let k = floor(q);
  let f = abs(fract(q) - 0.5);
  let a = h21(k + nr * 7.0 + 0.5);
  let reihe = h21(vec2<f32>(k.y, nr.x * 3.0 + nr.y));
  let an = smoothstep(0.60, 0.66, a * 0.8 + 0.2 * reihe);
  let sch = (1.0 - smoothstep(0.30 - fuss * 6.0, 0.30 + fuss * 6.0, f.x)) * (1.0 - smoothstep(0.27 - fuss * 5.0, 0.27 + fuss * 5.0, f.y));
  let hell = 0.25 + 1.5 * pow(fract(a * 57.0), 3.0);
  let nah = an * sch * hell;
  let m = mix(nah, 0.095, smoothstep(0.020, 0.060, fuss));
  let ton = mix(vec3<f32>(1.0, 0.44, 0.19), vec3<f32>(1.0, 0.14, 0.13), step(0.72, fract(a * 23.0)));
  return ton * m;
}
@fragment fn fs_stadt(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  let ro = vec3<f32>(0.075 * z, 4.7, 0.115 * z);
  let blick = dreh2(0.52 + 0.05 * sin(z * 0.013));
  let v = normalize(vec3<f32>(uv.x, uv.y - 0.30, 1.25));
  let vh = blick * v.xz;
  let rd = vec3<f32>(vh.x, v.y, vh.y);
  let px = 1.0 / g.res.y / 1.25;
  let glut = exp(-pow(abs(uv.x - 0.15) * 1.0, 1.6));
  let dunst = mix(vec3<f32>(0.30, 0.016, 0.050), vec3<f32>(1.0, 0.130, 0.080), glut) * 0.30;
  let hoch = clamp((uv.y - 0.27) * 3.2, 0.0, 1.0);
  var c = mix(dunst, vec3<f32>(0.020, 0.0022, 0.0080), pow(hoch, 0.45));
  let wolke = fbm(vec2<f32>(uv.x * 1.6 + z * 0.006, uv.y * 7.0));
  c = c * (0.7 + 0.6 * smoothstep(0.35, 0.75, wolke));
  // Durch das Raster
  var zelle = floor(ro.xz);
  let inv = 1.0 / (abs(rd) + vec3<f32>(0.00001)) * sign(rd + vec3<f32>(0.000001));
  let schritt = sign(rd.xz);
  var naechst = (zelle + max(schritt, vec2<f32>(0.0)) - ro.xz) * inv.xz;
  let weite = abs(inv.xz);
  var t0 = 1e9;
  var flaeche = vec3<f32>(0.0);
  let boden = select(1e9, -ro.y * inv.y, rd.y < 0.0);
  for (var i = 0; i < 74; i = i + 1) {
    let ein = max(min(naechst.x, naechst.y) - max(weite.x, weite.y), 0.0);
    if (ein > min(boden, 60.0)) { break; }
    let h = haus(zelle);
    let luft = 0.13 + 0.09 * h22(zelle + 40.0);
    let lo = (vec3<f32>(zelle.x + luft.x, 0.0, zelle.y + luft.y) - ro) * inv;
    let hi = (vec3<f32>(zelle.x + 1.0 - luft.x, h, zelle.y + 1.0 - luft.y) - ro) * inv;
    let a = min(lo, hi);
    let b = max(lo, hi);
    let vor = max(max(a.x, a.y), a.z);
    let hin = min(min(b.x, b.y), b.z);
    if (vor < hin && vor > 0.05) {
      t0 = vor;
      let p = ro + rd * t0;
      let fuss = t0 * px;
      let schacht = exp(-p.y * 2.3);
      let nr = zelle + 0.5;
      if (a.y > a.x && a.y > a.z) {
        // Dach: dunkel, mit Kante und selten einem Warnlicht, das langsam atmet
        let r = abs(p.xz - zelle - 0.5) / (0.5 - luft);
        flaeche = vec3<f32>(0.010, 0.0014, 0.0032) + vec3<f32>(1.0, 0.16, 0.10) * smoothstep(0.86, 0.98, max(r.x, r.y)) * 0.030;
        let lampe = step(2.6, h) * exp(-dot(p.xz - zelle - 0.5, p.xz - zelle - 0.5) * 900.0);
        flaeche = flaeche + vec3<f32>(1.0, 0.05, 0.04) * lampe * (1.2 + 1.0 * sin(z * 0.7 + h21(zelle) * 40.0));
      } else {
        let seite = a.x > a.z;
        let w = vec2<f32>(select(p.x, p.z, seite), p.y);
        let hellseite = select(0.55, 1.0, seite);
        flaeche = vec3<f32>(0.016, 0.0020, 0.0050) * hellseite + fenster(w, nr, fuss) * (0.95 + 0.75 * hellseite) * smoothstep(h, h - 0.07, p.y);
        // Licht der Strasse steigt an den Waenden hoch
        flaeche = flaeche + vec3<f32>(1.0, 0.20, 0.09) * schacht * 0.42;
      }
      break;
    }
    if (naechst.x < naechst.y) { naechst.x = naechst.x + weite.x; zelle.x = zelle.x + schritt.x; } else { naechst.y = naechst.y + weite.y; zelle.y = zelle.y + schritt.y; }
  }
  if (t0 > 1e8 && boden < 60.0) {
    // Strasse mit fahrenden Lichtern
    t0 = boden;
    let p = ro + rd * boden;
    let f = fract(p.xz + 0.5) - 0.5;
    let fuss = boden * px;
    flaeche = vec3<f32>(1.0, 0.18, 0.08) * 0.26;
    for (var k = 0; k < 2; k = k + 1) {
      let quer = select(f.x, f.y, k == 1);
      let lang = select(p.z, p.x, k == 1);
      let str = select(floor(p.x + 0.5), floor(p.z + 0.5), k == 1);
      let ri = sign(quer + 0.00001);
      let q = lang * 1.6 - ri * z * (0.45 + 0.25 * h21(vec2<f32>(str, 5.0))) + h21(vec2<f32>(str, ri)) * 9.0;
      let an = step(0.42, h21(vec2<f32>(floor(q), str * 3.0 + ri)));
      let d = vec2<f32>((abs(quer) - 0.045) / 0.020, (fract(q) - 0.5) / 0.085);
      let ton = select(vec3<f32>(1.0, 0.07, 0.05), vec3<f32>(1.0, 0.62, 0.36), ri > 0.0);
      flaeche = flaeche + ton * an * exp(-dot(d, d) / (1.0 + fuss * 60.0)) * 1.5 / (1.0 + fuss * 40.0);
    }
  }
  if (t0 < 1e8) {
    let p = ro + rd * t0;
    let nebel = 1.0 - exp(-t0 * 0.016 - t0 * t0 * 0.0013);
    let leuchten = dunst * (0.70 + 0.9 * exp(-max(p.y, 0.0) * 0.9));
    c = mix(flaeche, leuchten, nebel);
  }
  return fertig(c, e.uv, 0.62);
}

// Regen am Fenster: unscharfe Lichter draussen, jeder Tropfen zeigt sie klein und kopfueber
fn lichter(p: vec2<f32>, weich: f32) -> vec3<f32> {
  var c = mix(vec3<f32>(0.060, 0.0050, 0.012), vec3<f32>(0.014, 0.0018, 0.0060), smoothstep(-0.35, 0.40, p.y));
  for (var i = 0; i < 3; i = i + 1) {
    let f = f32(i);
    let sc = 2.7 + f * 2.1;
    let q = p * sc + vec2<f32>(f * 7.3 + 3.0 + g.zeit * (0.010 - 0.008 * f), f * 3.1);
    let n = floor(q);
    for (var y = -1; y <= 1; y = y + 1) {
      for (var x = -1; x <= 1; x = x + 1) {
        let k = n + vec2<f32>(f32(x), f32(y));
        let a = h21(k + f * 29.0 + 5.0);
        // Unten die Strasse mit vielen Lichtern, oben wenige Fenster
        let hoch = (k.y + 0.5 - f * 3.1) / sc;
        if (a > 0.13 + 0.44 * smoothstep(0.30, -0.22, hoch)) { continue; }
        let h = h22(k + f * 17.0);
        let r = mix(0.045, 0.40, weich) * (0.72 + 0.5 * h.x);
        let d = length(q - k - 0.2 - 0.6 * h);
        let s = (1.0 - smoothstep(r * mix(0.45, 0.86, weich), r, d)) * (0.70 + 0.55 * smoothstep(0.45 * r, 0.95 * r, d));
        let w = fract(a * 83.0);
        var ton = vec3<f32>(1.0, 0.115, 0.070);
        if (w > 0.45) { ton = vec3<f32>(1.0, 0.36, 0.150); }
        if (w > 0.78) { ton = vec3<f32>(1.0, 0.68, 0.46); }
        if (w < 0.13) { ton = vec3<f32>(0.80, 0.070, 0.330); }
        c = c + ton * s * (0.10 + 0.34 * fract(a * 31.0)) * mix(5.0, 1.0, weich);
      }
    }
  }
  return c;
}
// Neigung der Oberflaeche (xy) und wie sehr der Punkt im Tropfen liegt (z)
fn perle(o: vec2<f32>, r: f32) -> vec3<f32> {
  if (r < 0.0005) { return vec3<f32>(0.0); }
  let d = length(o) / r;
  return vec3<f32>(o / r * (0.30 + 0.70 * d * d), 1.0) * (1.0 - smoothstep(0.84, 1.0, d));
}
fn stehend(uv: vec2<f32>, sc: f32, saat: f32, menge: f32) -> vec3<f32> {
  let q = uv * sc;
  let n = floor(q);
  let a = h21(n + saat * 1.7 + 9.0);
  if (a > menge) { return vec3<f32>(0.0); }
  let h = h22(n + saat);
  let leben = fract(g.zeit * 0.017 * (0.5 + h.x) + a * 13.0);
  let r = (0.10 + 0.30 * pow(h21(n + saat + 3.0), 2.0)) * smoothstep(0.0, 0.10, leben) * (1.0 - smoothstep(0.86, 1.0, leben));
  var o = q - n - 0.5 - (h - 0.5) * 0.36;
  o = o * vec2<f32>(1.0 + 0.10 * sin(o.y * 9.0 + a * 40.0), 0.88);
  return perle(o, r);
}
fn laufend(uv: vec2<f32>, sc: f32, saat: f32) -> vec4<f32> {
  let s = floor(uv.x * sc);
  let h = h22(vec2<f32>(s, saat));
  let T = g.zeit * (0.040 + 0.045 * h.x) + h.y * 10.0;
  let nr = h21(vec2<f32>(s + floor(T) * 31.0, saat + 4.0));
  // Er haelt an, sammelt sich und rutscht weiter
  let k = fract(T) * 7.0;
  let weg = (floor(k) + smoothstep(0.25, 1.0, fract(k))) / 7.0;
  let y = 0.60 - 1.40 * weg;
  let bahnx = 0.5 + (nr - 0.5) * 0.42 + 0.075 * sin(uv.y * 15.0 + nr * 20.0) + 0.04 * sin(uv.y * 37.0 + nr * 50.0);
  let o = vec2<f32>((fract(uv.x * sc) - bahnx) / sc, uv.y - y);
  let r = 0.0145 + 0.0085 * nr;
  let kopf = perle(vec2<f32>(o.x, o.y * select(1.0, 0.60, o.y > 0.0)), r);
  let ueber = step(0.0, o.y);
  let bahn = (1.0 - smoothstep(r * 0.45, r * 0.95, abs(o.x))) * ueber * exp(-o.y * 2.6);
  // Kleine Reste bleiben in der Bahn haengen
  let ry = uv.y * 40.0;
  let rh = h22(vec2<f32>(floor(ry), s + saat * 3.0));
  let rest = perle(vec2<f32>(o.x - (rh.x - 0.5) * r * 0.9, (fract(ry) - 0.5) / 40.0), r * 0.42 * rh.y * ueber * smoothstep(0.9, 0.2, o.y));
  let m = max(kopf, vec3<f32>(-9.0));
  return vec4<f32>(select(rest.xy, m.xy, m.z > 0.01), max(m.z, rest.z), bahn);
}
@fragment fn fs_regen(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let a = laufend(uv, 5.5, 1.0);
  let b = laufend(uv + vec2<f32>(0.09, 0.0), 8.5, 2.0);
  var bahn = max(a.w, b.w * 0.8);
  var n = vec3<f32>(0.0);
  let s1 = stehend(uv, 15.0, 5.0, 0.55);
  let s2 = stehend(dreh2(0.5) * uv + 0.37, 30.0, 6.0, 0.60);
  let s3 = stehend(dreh2(1.1) * uv + 0.71, 58.0, 7.0, 0.50);
  if (s3.z > 0.0) { n = s3; }
  if (s2.z > 0.0) { n = s2; }
  if (s1.z > 0.0) { n = s1; }
  n = n * (1.0 - smoothstep(0.05, 0.30, bahn));
  if (b.z > 0.0) { n = b.xyz; }
  if (a.z > 0.0) { n = a.xyz; }
  bahn = bahn * (1.0 - n.z);
  // Im Tropfen steht die Welt kopf und ist scharf, daneben liegt Beschlag auf der Scheibe
  let blick = mix(uv, vec2<f32>(uv.x * 0.4, uv.y * 0.25 - 0.06) - n.xy * vec2<f32>(0.46, 0.40), n.z);
  var c = lichter(blick, mix(mix(1.0, 0.72, bahn), 0.42, n.z));
  // Oben im Tropfen spiegelt sich die Strasse, unten der dunkle Himmel
  c = c * (1.0 + 0.9 * n.z) + vec3<f32>(1.0, 0.150, 0.095) * n.z * smoothstep(-0.35, 0.75, n.y) * 0.16;
  let beschlag = (1.0 - n.z) * (1.0 - 0.85 * bahn);
  c = c * (1.0 - 0.16 * beschlag) + vec3<f32>(0.075, 0.012, 0.018) * beschlag * (0.55 + 0.6 * fbm2(uv * 3.0));
  // Rand dunkel, oben ein kleiner Glanz
  c = c * (1.0 - 0.60 * n.z * smoothstep(0.62, 1.0, length(n.xy)));
  c = c + vec3<f32>(1.0, 0.55, 0.42) * n.z * exp(-dot(n.xy - vec2<f32>(-0.26, 0.34), n.xy - vec2<f32>(-0.26, 0.34)) * 60.0) * 0.55;
  return fertig(c, e.uv, 0.72);
}

// Quallen: durchscheinende Glocken, die pulsieren, mit Faeden und krausen Armen
fn qualle(p0: vec2<f32>, saat: f32, unscharf: f32) -> vec3<f32> {
  if (abs(p0.x) > 1.9 || p0.y > 1.5 || p0.y < -4.6) { return vec3<f32>(0.0); }
  let ph = fract(g.zeit * 0.135 + saat * 0.37);
  let puls = smoothstep(0.0, 0.20, ph) * (1.0 - smoothstep(0.20, 0.95, ph));
  let p = p0 / vec2<f32>(1.0 - 0.17 * puls, 1.0 + 0.13 * puls);
  let w = 0.020 + unscharf;
  var c = vec3<f32>(0.0);
  // Glocke: oben rund, unten zieht sie sich ein; der Saum ist gewellt
  let saum = -0.24 + 0.045 * cos(p.x * 21.0 + sin(g.zeit * 0.5 + saat) * 0.8) * (1.0 - 0.5 * abs(p.x)) + 0.13 * p.x * p.x;
  let r = length(vec2<f32>(p.x * (1.0 + 0.10 * smoothstep(0.1, -0.3, p.y)), max(p.y, 0.0) * 1.22 + min(p.y, 0.0) * 0.6));
  let innen = (1.0 - smoothstep(1.0 - w, 1.0 + w, r)) * smoothstep(saum - w, saum + w, p.y);
  let tiefe = sqrt(max(1.0 - r * r, 0.0));
  let haut = innen * (0.10 + 0.95 * pow(1.0 - tiefe, 2.2));
  let ripp = innen * pow(0.5 + 0.5 * cos(asin(clamp(p.x / sqrt(max(1.0 - pow(max(p.y, 0.0) * 1.22, 2.0), 0.03)), -1.0, 1.0)) * 18.0), 6.0) * (0.10 + 0.22 * smoothstep(0.5, -0.2, p.y));
  let kante = exp(-pow((p.y - saum) / (0.05 + unscharf), 2.0)) * (1.0 - smoothstep(0.96, 1.04, abs(p.x))) * 0.75;
  c = c + mix(vec3<f32>(1.0, 0.115, 0.110), vec3<f32>(1.0, 0.340, 0.250), haut) * (haut + ripp) + vec3<f32>(1.0, 0.30, 0.20) * kante;
  // Das Innere glueht: vier Blaetter und ein weicher Kern
  for (var i = 0; i < 4; i = i + 1) {
    let f = f32(i) - 1.5;
    let m = dreh2(f * 0.34) * (p - vec2<f32>(f * 0.235, 0.27 - 0.035 * f * f));
    let d = length(m * vec2<f32>(1.0, 0.52)) / (0.092 + unscharf * 0.5);
    c = c + vec3<f32>(1.0, 0.36, 0.22) * (exp(-d * d * 1.4) * 0.30 + exp(-pow((d - 0.95) * 4.2, 2.0)) * 0.20) * innen;
  }
  c = c + vec3<f32>(1.0, 0.10, 0.10) * exp(-dot(p - vec2<f32>(0.0, 0.20), p - vec2<f32>(0.0, 0.20)) * 4.5) * 0.24;
  let u = -(p.y - saum);
  if (u > 0.0) {
    // Feine Faeden am Saum
    for (var i = 0; i < 13; i = i + 1) {
      let f = f32(i) / 12.0;
      let h = h21(vec2<f32>(f32(i), saat));
      let x = mix(-0.92, 0.92, f) * (1.0 - 0.16 * min(u, 2.0)) + (0.05 + 0.10 * u) * sin(u * (2.2 + h) - g.zeit * (0.55 + 0.25 * h) + h * 6.0 + p0.x) + 0.10 * u * sin(g.zeit * 0.11 + saat);
      let d = abs(p.x - x);
      let b = 0.0085 + unscharf * 0.8;
      c = c + vec3<f32>(1.0, 0.20, 0.17) * exp(-d * d / (b * b)) * 0.42 * (0.010 / b + 0.12) * smoothstep(2.2 + 1.6 * h, 0.3, u) * smoothstep(0.0, 0.05, u);
    }
    // Vier krause Arme in der Mitte
    for (var i = 0; i < 4; i = i + 1) {
      let f = f32(i) - 1.5;
      let x = f * 0.17 * (1.0 + 0.25 * u) + 0.11 * u * sin(u * 1.5 - g.zeit * 0.42 + f * 1.3 + saat);
      let kr = vnoise(vec2<f32>(u * 9.0 - g.zeit * 0.35, f * 4.0 + saat));
      let br = (0.050 + 0.075 * kr) * smoothstep(2.9, 0.2, u) + unscharf * 0.6;
      let d = (p.x - x - (kr - 0.5) * 0.10) / br;
      c = c + vec3<f32>(1.0, 0.27, 0.21) * exp(-d * d) * (0.30 + 0.85 * smoothstep(0.55, 1.0, abs(d))) * (0.20 + 0.45 * kr) * smoothstep(2.9, 0.4, u);
    }
  }
  return c;
}
@fragment fn fs_quallen(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit;
  // Licht faellt schraeg von oben ins Wasser
  let oben = smoothstep(-0.55, 0.62, uv.y);
  let str = vec2<f32>(uv.x + (uv.y - 0.9) * 0.42, z * 0.030);
  let strahl = pow(vnoise(vec2<f32>(str.x * 5.0 / (1.6 - uv.y), str.y)) * 0.6 + vnoise(vec2<f32>(str.x * 12.0 / (1.6 - uv.y), str.y * 1.7 + 4.0)) * 0.4, 2.0);
  var c = mix(vec3<f32>(0.0050, 0.0008, 0.0022), vec3<f32>(0.230, 0.0130, 0.0420), oben * oben) * (0.35 + 1.5 * strahl * oben);
  let trueb = fbm(uv * vec2<f32>(1.6, 2.4) + vec2<f32>(z * 0.010, -z * 0.006));
  c = c + vec3<f32>(0.22, 0.010, 0.026) * pow(trueb, 3.0) * 0.8;
  // Von hinten nach vorn: weit weg klein und verschwommen
  for (var i = 0; i < 6; i = i + 1) {
    let f = f32(i);
    let h = h22(vec2<f32>(f, 3.0));
    let nah = f / 5.0;
    let gr = mix(0.045, 0.185, nah * nah);
    let ort0 = array<vec2<f32>, 6>(vec2<f32>(-0.62, 0.22), vec2<f32>(0.10, 0.30), vec2<f32>(0.74, -0.06), vec2<f32>(-0.18, 0.02), vec2<f32>(-0.60, -0.02), vec2<f32>(0.40, 0.13));
    let m = ort0[i] + vec2<f32>(0.050 * sin(z * 0.050 * (1.0 + h.x) + f * 2.0), 0.050 * sin(z * 0.067 * (1.0 + h.y) + f));
    let neig = 0.16 * sin(z * 0.041 + f * 1.7) + (h.x - 0.5) * 0.5;
    let q = qualle(dreh2(neig) * (uv - m) / gr, f + 1.0, mix(0.10, 0.0, smoothstep(0.0, 0.7, nah)));
    c = c * (1.0 - 0.30 * clamp(q.r, 0.0, 1.0)) + q * mix(0.13, 0.86, nah);
  }
  // Schwebeteilchen
  let s1 = stern(dreh2(0.4) * uv * 17.0 + vec2<f32>(z * 0.02, z * 0.05), 0.80, 330.0);
  let s2 = stern(dreh2(0.9) * uv * 34.0 + vec2<f32>(-z * 0.03, z * 0.06), 0.82, 200.0);
  c = c + vec3<f32>(1.0, 0.26, 0.20) * (s1.x * 0.30 * fract(s1.y * 71.0) + s2.x * 0.12) * (0.4 + 0.6 * oben);
  return fertig(c, e.uv, 0.62);
}

// Lichtwellen: viele feine Linien je Band; wo sie zusammenlaufen, wird es hell
@fragment fn fs_wellen(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit * 0.20;
  var c = vec3<f32>(0.016, 0.0018, 0.0050) * (1.2 - uv.y);
  c = c + vec3<f32>(0.40, 0.020, 0.050) * exp(-pow(abs(uv.y + 0.10 * sin(uv.x * 1.5 + z)) * 3.0, 2.0)) * 0.07;
  for (var b = 0; b < 3; b = b + 1) {
    let f = f32(b);
    let x = uv.x * (1.0 + 0.16 * f) + f * 1.9;
    let ton = mix(vec3<f32>(1.0, 0.105, 0.060), vec3<f32>(0.90, 0.060, 0.270), f * 0.5);
    for (var i = 0; i < 22; i = i + 1) {
      let s = f32(i) / 21.0;
      let p1 = x * 1.55 + z * (0.90 - 0.22 * f) + s * 1.10;
      let p2 = x * 0.62 - z * 0.45 + f * 2.1;
      let p3 = x * 2.90 - z * 0.80 + s * 2.40 + f;
      let hub = 0.215 * cos(p2);
      let y = hub * sin(p1) + 0.060 * sin(p3) + (f - 1.0) * 0.085;
      let st = hub * 1.55 * cos(p1) - 0.133 * sin(p2) * sin(p1) + 0.174 * cos(p3);
      let d = abs(uv.y - y) / sqrt(1.0 + st * st);
      let rand = 0.25 + 0.75 * pow(abs(2.0 * s - 1.0), 3.0);
      c = c + mix(ton, vec3<f32>(1.0, 0.46, 0.27), pow(s, 3.0) * 0.8) * (0.0016 / (d + 0.0010) * exp(-d * 16.0) + 0.016 * exp(-d * 24.0)) * rand * 0.46;
    }
  }
  return fertig(c, e.uv, 0.60);
}

// Klanglinien: eine Landschaft aus Linien; vordere verdecken die hinteren
fn klang(x: f32, r: f32) -> f32 {
  let q = vec2<f32>(x, r);
  let gross = vnoise(q * vec2<f32>(0.55, 0.30) + vec2<f32>(3.0, 0.0));
  let mittel = vnoise(q * vec2<f32>(1.7, 0.62) + vec2<f32>(9.0, 4.0));
  let fein = vnoise(q * vec2<f32>(5.3, 1.25) + vec2<f32>(1.0, 7.0));
  return pow(gross, 2.2) * (0.62 + 0.62 * mittel + 0.20 * fein) + 0.045 * mittel;
}
@fragment fn fs_linien(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let z = g.zeit * 0.16;
  let px = 1.0 / g.res.y;
  let hor = 0.17;
  let so = length((uv - vec2<f32>(0.16, hor + 0.03)) * vec2<f32>(1.0, 1.25));
  var c = vec3<f32>(0.016, 0.0018, 0.0060) + vec3<f32>(1.0, 0.075, 0.070) * (exp(-so * 4.2) * 0.30 + exp(-abs(uv.y - hor) * 13.0) * 0.045);
  let st = stern(dreh2(0.5) * uv * 40.0 + 4.0, 0.92, 220.0);
  c = c + vec3<f32>(1.0, 0.7, 0.62) * st.x * 0.6 * fract(st.y * 57.0) * smoothstep(hor + 0.05, 0.5, uv.y);
  // Von vorn nach hinten; die Reihen wandern auf den Betrachter zu
  let lauf = fract(z);
  let reihe = floor(z);
  for (var i = 0; i < 46; i = i + 1) {
    let k = f32(i) + 1.0 - lauf;
    let t0 = 1.00 + k * 0.23;
    let x = (uv.x - 0.05) * t0 * 1.9;
    let r = (reihe + f32(i)) * 0.55;
    let tal = 0.30 + 0.70 * smoothstep(0.10, 1.5, abs(x + 0.5 * sin(r * 0.21)));
    let y = hor + (-0.70 + 0.98 * klang(x + 20.0, r) * tal) / t0;
    let d = uv.y - y;
    if (d > 4.0 * px + 0.012) { continue; }
    let br = max(1.15 * px, 0.0021 / t0);
    let hoehe = clamp((y - hor + 0.70 / t0) * t0 * 1.5, 0.0, 1.0);
    let fern = exp(-k * 0.052) * smoothstep(0.0, 1.4, k);
    let ton = mix(vec3<f32>(0.75, 0.045, 0.090), vec3<f32>(1.0, 0.36, 0.20), hoehe);
    let steil = abs(klang(x + 20.03, r) - klang(x + 19.97, r)) / 0.06 * 1.9 * 0.98 * tal;
    let ab = abs(d) / sqrt(1.0 + steil * steil);
    if (d < 0.0) {
      // Unter der Linie ist der Hang: er verdeckt alles dahinter
      c = mix(c, vec3<f32>(0.010, 0.0012, 0.0036) + ton * exp(d * 26.0 * t0 * 0.6) * 0.040 * hoehe, 1.0);
      c = c + ton * (1.0 - smoothstep(br * 0.5, br * 1.6, ab)) * (0.10 + 1.0 * hoehe) * fern;
      break;
    }
    c = c + ton * (1.0 - smoothstep(br * 0.5, br * 1.6, ab)) * (0.10 + 1.0 * hoehe) * fern + ton * exp(-ab * 260.0) * 0.05 * hoehe * fern;
  }
  return fertig(c, e.uv, 0.72);
}

// ---------- Ruhige Hintergruende: Sie stehen still, bleiben dunkel und leuchten nicht ----------
fn weich(uv: vec2<f32>, m: vec2<f32>, r: f32) -> f32 {
  let d = (uv - m) / r;
  return exp(-dot(d, d));
}
// Glatte Flaeche, Licht wie von einem Fenster oben links
@fragment fn fs_anthrazit(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let licht = weich(uv, vec2<f32>(-0.55, 0.62), 0.95);
  return fertig(mix(vec3<f32>(0.0098, 0.0100, 0.0112), vec3<f32>(0.066, 0.067, 0.073), licht), e.uv, 1.0);
}
@fragment fn fs_verlauf(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let q = uv + 0.16 * vec2<f32>(sin(uv.y * 2.3 + 0.6), cos(uv.x * 1.9 + 0.3));
  var c = vec3<f32>(0.0110, 0.0068, 0.0078);
  c = c + vec3<f32>(0.150, 0.026, 0.022) * weich(q, vec2<f32>(-0.78, 0.42), 0.62);
  c = c + vec3<f32>(0.060, 0.014, 0.060) * weich(q, vec2<f32>(0.30, -0.50), 0.66);
  c = c + vec3<f32>(0.105, 0.046, 0.016) * weich(q, vec2<f32>(0.98, 0.46), 0.50);
  return fertig(c, e.uv, 1.0);
}
// Stoff in weiten Falten
fn falten(p: vec2<f32>) -> f32 {
  let w = p + vec2<f32>(0.62 * sin(p.y * 1.25 + 0.5), 0.40 * sin(p.x * 0.95 - 0.8));
  return 0.46 * sin(w.x * 2.3 + 1.5 * sin(w.y * 1.15 + 0.7)) + 0.25 * sin(w.x * 4.3 - w.y * 1.6 + 1.8 * sin(w.y * 0.9)) + 0.085 * sin(w.x * 9.7 + w.y * 2.4 + 1.2 * sin(w.y * 2.1));
}
@fragment fn fs_seide(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let p = mat2x2<f32>(0.86, 0.51, -0.51, 0.86) * uv * 1.55 + vec2<f32>(0.4, 0.2);
  let d = 0.004;
  let h = falten(p);
  let n = normalize(vec3<f32>(-(falten(p + vec2<f32>(d, 0.0)) - h) / d * 0.80, -(falten(p + vec2<f32>(0.0, d)) - h) / d * 0.80, 1.0));
  let l = max(dot(n, normalize(vec3<f32>(-0.55, 0.62, 0.60))), 0.0);
  let gegen = max(dot(n, normalize(vec3<f32>(0.80, -0.35, 0.45))), 0.0);
  let tiefe = 0.45 + 0.55 * smoothstep(-0.7, 0.6, h);
  let c = vec3<f32>(0.0060, 0.0028, 0.0034) + (vec3<f32>(0.120, 0.024, 0.023) * l * l + vec3<f32>(0.150, 0.066, 0.060) * pow(l, 18.0) + vec3<f32>(0.036, 0.008, 0.018) * gegen * gegen) * tiefe;
  return fertig(c, e.uv, 1.0);
}
// Wie Papier uebereinander: Jede Lage wirft einen weichen Schatten auf die dahinter
@fragment fn fs_schichten(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let px = 1.0 / g.res.y;
  var c = mix(vec3<f32>(0.066, 0.040, 0.040), vec3<f32>(0.092, 0.046, 0.043), e.uv.x);
  for (var i = 0; i < 5; i = i + 1) {
    let f = f32(i);
    let y = 0.33 - f * 0.175 + (0.115 - 0.010 * f) * sin(uv.x * (1.35 + 0.22 * f) + f * 2.15 + 0.4) + 0.030 * sin(uv.x * 3.1 - f * 1.7);
    let d = uv.y - y;
    c = c * (1.0 - 0.52 * exp(-max(d, 0.0) * 16.0));
    let ton = mix(vec3<f32>(0.056, 0.030, 0.030), vec3<f32>(0.0085, 0.0062, 0.0070), f / 4.0);
    let lage = ton * (1.0 + 0.38 * exp(min(d, 0.0) * 5.0)) + vec3<f32>(0.030, 0.016, 0.015) * exp(min(d, 0.0) * 150.0);
    c = mix(lage, c, smoothstep(-px, px, d));
  }
  return fertig(c, e.uv, 1.0);
}
// Ein Saum aus Licht hinter einer grossen dunklen Kugel
@fragment fn fs_horizont(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let r = length(uv - vec2<f32>(0.18, -2.62)) - 2.34;
  let seite = weich(vec2<f32>(uv.x, 0.0), vec2<f32>(0.34, 0.0), 0.72);
  let aussen = exp(-max(r, 0.0) * 5.2) * 0.075 + exp(-max(r, 0.0) * 30.0) * 0.20;
  var c = vec3<f32>(0.0060, 0.0052, 0.0066) + vec3<f32>(1.0, 0.33, 0.24) * aussen * seite;
  c = c + vec3<f32>(1.0, 0.80, 0.72) * exp(-abs(r) * 330.0) * 0.42 * seite;
  let kugel = vec3<f32>(0.0040, 0.0036, 0.0044) + vec3<f32>(0.30, 0.085, 0.062) * exp(min(r, 0.0) * 26.0) * 0.12 * seite;
  c = mix(kugel, c, smoothstep(-1.5 / g.res.y, 1.5 / g.res.y, r));
  return fertig(c, e.uv, 1.0);
}
@fragment fn fs_sterne(e: Aus) -> @location(0) vec4<f32> {
  let uv = ort(e.uv);
  let q = dreh2(0.62) * uv;
  let band = exp(-q.y * q.y * 9.0) * (0.35 + 0.65 * fbm(q * vec2<f32>(2.2, 4.6) + 3.0));
  var c = mix(vec3<f32>(0.0045, 0.0044, 0.0062), vec3<f32>(0.0150, 0.0125, 0.0165), e.uv.y) + vec3<f32>(0.040, 0.023, 0.026) * band;
  let a = stern(dreh2(0.41) * uv * 13.0, 0.88, 520.0);
  let b = stern(dreh2(0.93) * uv * 31.0, 0.80, 300.0);
  let f = stern(dreh2(1.3) * uv * 66.0, 0.60, 150.0);
  c = c + vec3<f32>(1.0, 0.93, 0.90) * (a.x * (0.25 + 0.55 * fract(a.y * 37.0)) + b.x * 0.20 * (0.4 + band) + f.x * 0.10 * (0.2 + 1.4 * band));
  return fertig(c, e.uv, 1.0);
}

// Eigenes Bild: fuellt die Flaeche, ohne es zu verzerren; der Ausschnitt wandert ganz langsam
@fragment fn fs_eigen(e: Aus) -> @location(0) vec4<f32> {
  let b = vec2<f32>(textureDimensions(t));
  let form = (g.res.x / g.res.y) / (b.x / b.y);
  let voll = vec2<f32>(min(form, 1.0), min(1.0 / form, 1.0));
  let teil = voll * (0.955 + 0.030 * cos(g.zeit * 0.045));
  let uv = 0.5 + (e.uv - 0.5) * teil + (1.0 - teil) * 0.42 * vec2<f32>(sin(g.zeit * 0.029), sin(g.zeit * 0.023 + 1.0));
  return fertig(textureSampleLevel(t, s, uv, 0.0).rgb, e.uv, 0.55);
}
