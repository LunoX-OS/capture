// Blaetter und Blueten der Jahreszeiten: fallend in jahreszeit.wgsl, liegend in form.wgsl.
// `p` liegt im Kaestchen der Vorlage (42 hoch, Mitte 0, y nach unten), `k` ist die Breite einer weichen Kante darin.
// Heraus kommt die Farbe vormultipliziert. Farben und Umrisse nach dem Entwurf (WERTE.txt, baukasten.js).
fn ueber_laub(unten: vec4<f32>, oben: vec4<f32>) -> vec4<f32> { return oben + unten * (1.0 - oben.a); }
// Wo auf einer Kurve mit den Hoehen `y` ihrer vier Punkte liegt die Hoehe `ziel`? Die Kurve laeuft nur nach unten.
fn stelle(ziel: f32, y: vec4<f32>) -> f32 {
  var t = clamp((ziel - y.x) / (y.w - y.x), 0.0, 1.0);
  for (var i = 0; i < 5; i = i + 1) {
    let w = 1.0 - t;
    let f = y.x * w * w * w + 3.0 * y.y * w * w * t + 3.0 * y.z * w * t * t + y.w * t * t * t - ziel;
    let d = 3.0 * (w * w * (y.y - y.x) + 2.0 * w * t * (y.z - y.y) + t * t * (y.w - y.z));
    t = clamp(t - f / max(d, 6.0), 0.0, 1.0);
  }
  return t;
}
fn kante(d: f32, k: f32) -> f32 { return clamp(0.5 - d / k, 0.0, 1.0); }
fn laubfarbe(n: i32, seite: i32) -> vec3<f32> {
  var f = array<vec3<f32>, 10>(
    vec4<f32>(0.6196, 0.1059, 0.1686, 1.0000).rgb, vec4<f32>(0.7882, 0.2118, 0.2510, 1.0000).rgb, vec4<f32>(0.6902, 0.4784, 0.1176, 1.0000).rgb, vec4<f32>(0.8667, 0.6667, 0.2706, 1.0000).rgb, vec4<f32>(0.4784, 0.2314, 0.1333, 1.0000).rgb, vec4<f32>(0.6510, 0.3569, 0.2000, 1.0000).rgb, vec4<f32>(0.5490, 0.0863, 0.1490, 1.0000).rgb, vec4<f32>(0.8510, 0.6431, 0.2549, 1.0000).rgb, vec4<f32>(0.4353, 0.4157, 0.1412, 1.0000).rgb, vec4<f32>(0.6392, 0.6078, 0.2353, 1.0000).rgb);
  return f[(n % 5) * 2 + seite];
}
fn bluetenfarbe(n: i32, seite: i32) -> vec3<f32> {
  var f = array<vec3<f32>, 6>(vec4<f32>(0.9647, 0.7647, 0.8118, 1.0000).rgb, vec4<f32>(1.0000, 0.9020, 0.9255, 1.0000).rgb, vec4<f32>(0.9490, 0.6627, 0.7333, 1.0000).rgb, vec4<f32>(0.9843, 0.8275, 0.8667, 1.0000).rgb, vec4<f32>(0.9843, 0.8902, 0.9098, 1.0000).rgb, vec4<f32>(1.0000, 1.0000, 1.0000, 1.0000).rgb);
  return f[(n % 3) * 2 + seite];
}
fn laubblatt(p: vec2<f32>, n: i32, k: f32) -> vec4<f32> {
  var c = vec4<f32>(0.0);
  // Stiel
  let s = clamp((p.y - 18.0) / 12.5, 0.0, 1.0);
  let st = kante(abs(p.x + 0.75 - 4.75 * s * s) - mix(0.75, 1.1, s), k) * kante(17.0 - p.y, k) * kante(p.y - 30.5, k);
  c = vec4<f32>(laubfarbe(n, 0) * st, st);
  let t = stelle(p.y, vec4<f32>(-22.0, -11.0, 8.0, 20.0));
  let w = 1.0 - t;
  let breit = 45.0 * w * w * t + 51.0 * w * t * t;
  let hoch = kante(-22.0 - p.y, k) * kante(p.y - 20.0, k);
  // Zwei Haelften, dazwischen bleibt die Mittelrippe frei
  let li = kante(-p.x - breit, k) * kante(p.x + 12.0 * w * t, k) * hoch;
  let re = kante(p.x - breit, k) * kante(-p.x - 3.0 * w * t, k) * hoch;
  c = ueber_laub(c, vec4<f32>(laubfarbe(n, 0) * li, li));
  return ueber_laub(c, vec4<f32>(laubfarbe(n, 1) * re, re));
}
fn bluetenblatt(p: vec2<f32>, n: i32, k: f32) -> vec4<f32> {
  let t = stelle(p.y, vec4<f32>(-20.0, -20.0, 6.0, 20.0));
  let w = 1.0 - t;
  let breit = 3.0 * w * w * w + 45.0 * w * w * t + 57.0 * w * t * t;
  var a = kante(abs(p.x) - breit, k) * kante(-20.0 - p.y, k) * kante(p.y - 20.0, k);
  // Kerbe an der Spitze
  let s = clamp((p.x + 3.0) / 6.0, 0.0, 1.0);
  a = a * kante(-20.0 + 10.0 * s * (1.0 - s) - p.y, k);
  let f = mix(bluetenfarbe(n, 1), bluetenfarbe(n, 0), clamp((p.y + 22.0) / 42.0, 0.0, 1.0));
  return vec4<f32>(f * a, a);
}
// Ganze Bluete, `p` in Einheiten ihrer Groesse
fn bluete(p: vec2<f32>, k: f32) -> vec4<f32> {
  var c = vec4<f32>(0.0);
  for (var i = 0; i < 5; i = i + 1) {
    let w = f32(i) * 1.2566371;
    let q = vec2<f32>(p.x * cos(w) + p.y * sin(w), -p.x * sin(w) + p.y * cos(w)) + vec2<f32>(0.0, 0.3);
    c = ueber_laub(c, bluetenblatt(q * vec2<f32>(67.742, 84.677), i % 2, k * 67.742));
  }
  let m = kante(length(p) - 0.09, k);
  return ueber_laub(c, vec4<f32>(vec4<f32>(0.8510, 0.6431, 0.2549, 1.0000).rgb * m, m));
}
