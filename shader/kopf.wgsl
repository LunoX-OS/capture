// Gemeinsamer Kopf fuer grund.wgsl (Durchgaenge, jedes Bild) und bilder.wgsl (die Hintergruende, 30-mal je Sekunde).

struct Grund {
  res: vec2<f32>,      // Zielgroesse in Pixeln
  zeit: f32,
  deckel: f32,         // hoechste Leuchtdichte des Rauchs
  staerke: f32,
  plasma: f32,         // 0..1
  licht: vec2<f32>,    // Zeigerlicht, 0..1
  licht_an: f32,
  punkte: f32,         // Breite in Punkten
  hell: f32,           // 0 dunkel, 1 hell
  farbton: f32,        // Drehung der warmen Farben, 0..1
  faden: f32,          // Anteil der Plasma-Faeden: Bilder mit klarem Motiv bekommen weniger
  wechsel: f32,        // 0 noch der vorige Hintergrund, 1 nur noch der neue
  bunt: f32,           // 1: eigenes Bild in seinen eigenen Farben
  bunt_alt: f32,
  ton: vec4<f32>,      // Look auf dem Grund von „Polarlicht“, siehe ton.wgsl
};
@group(0) @binding(0) var<uniform> g: Grund;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
@group(0) @binding(3) var t2: texture_2d<f32>;

struct Aus { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Aus {
  var o: Aus;
  let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
  o.uv = vec2<f32>(p.x, 1.0 - p.y);
  return o;
}

fn h21(p0: vec2<f32>) -> f32 {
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
fn vnoise(p: vec2<f32>) -> f32 {
  let i = floor(p);
  var f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(h21(i), h21(i + vec2<f32>(1.0, 0.0)), f.x), mix(h21(i + vec2<f32>(0.0, 1.0)), h21(i + vec2<f32>(1.0, 1.0)), f.x), f.y);
}
const M2 = mat2x2<f32>(1.6, 1.2, -1.2, 1.6);
fn fbm(p0: vec2<f32>) -> f32 {
  var p = p0;
  var r = 0.0;
  var a = 0.5;
  for (var i = 0; i < 4; i = i + 1) { r = r + a * vnoise(p); p = M2 * p; a = a * 0.5; }
  return r * 1.033;
}
