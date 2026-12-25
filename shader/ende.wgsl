// Letzter Schritt: Szene, Schein und feines Korn gegen Streifen in den dunklen Verlaeufen.
struct Ende { schein: f32, zeit: f32, deckkraft: f32, frei: f32 };
@group(0) @binding(0) var<uniform> e: Ende;
@group(0) @binding(1) var szene: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
@group(0) @binding(3) var schein: texture_2d<f32>;

struct Aus { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> Aus {
  var o: Aus;
  let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
  o.uv = vec2<f32>(p.x, 1.0 - p.y);
  return o;
}
fn korn(p: vec2<f32>) -> f32 { return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))); }

@fragment fn fs(v: Aus) -> @location(0) vec4<f32> {
  var c = textureSampleLevel(szene, s, v.uv, 0.0).rgb;
  let g = textureSampleLevel(schein, s, v.uv, 0.0).rgb * e.schein;
  // Helles brennt weich aus statt hart abzuschneiden: Leuchtendes wird im Kern heller, nicht flach
  let hell = max(max(c.r, c.g), c.b);
  if (hell > 1.0) { c = mix(c / hell, vec3<f32>(1.0), clamp((hell - 1.0) * 0.32, 0.0, 0.62)); }
  c = c + g * (1.0 - 0.6 * min(c, vec3<f32>(1.0)));
  let k = korn(v.pos.xy) + korn(v.pos.xy + 47.0) - 1.0;
  return vec4<f32>(clamp(c * e.deckkraft + k / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
