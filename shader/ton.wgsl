// Die Looks auf dem Grund von „Polarlicht“: aus Petrol und Mint wird ihr eigener Ton. Rot und alles andere bleibt.
// `TON` kommt aus palette.rs, dort steht dieselbe Rechnung fuer die Schrift. `w`: wie viel von Lunox, Morgenrot, Nachtblau.
fn bunt3(h: f32, s: f32, v: f32) -> vec3<f32> {
  let f = fract(h / 360.0 + 1.0);
  let k = clamp(abs(fract(vec3<f32>(f, f + 0.6666667, f + 0.3333333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
  return v * mix(vec3<f32>(1.0), k, s);
}
fn ton3(c: vec3<f32>, w: vec3<f32>) -> vec3<f32> {
  let v = max(c.r, max(c.g, c.b));
  let d = v - min(c.r, min(c.g, c.b));
  if (w.x + w.y + w.z <= 0.001 || d < 0.00001) { return c; }
  var t = (c.r - c.g) / d + 4.0;
  if (v == c.r) { t = (c.g - c.b) / d; } else if (v == c.g) { t = (c.b - c.r) / d + 2.0; }
  let h = fract(t / 6.0 + 1.0) * 360.0;
  let an = smoothstep(128.0, 142.0, h) * (1.0 - smoothstep(232.0, 246.0, h));
  if (an <= 0.0) { return c; }
  let licht = smoothstep(0.42, 0.72, v);
  var o = c;
  for (var i = 0; i < 3; i = i + 1) {
    if (w[i] <= 0.0) { continue; }
    let g = TON[i * 2];
    let m = TON[i * 2 + 1];
    let x = mix(bunt3(g.x, min(d / v * g.y, 1.0), v * g.z), bunt3(m.x, min(d / v * m.y, 1.0), min(v * m.z, max(v, 1.0))), licht);
    o = o + (x - c) * w[i] * an;
  }
  return max(o, vec3<f32>(0.0));
}
