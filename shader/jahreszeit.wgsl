// Was in der Jahreszeit faellt: Flocken, Bluetenblaetter, Gluehwuermchen, Laub. Liegt ueber dem fertigen Bild, aber nur dort, wo
// die Oberflaeche durchscheint. So muss fuer die Bewegung nichts anderes neu gezeichnet werden. laub.wgsl steht davor.
struct Zeit {
  groesse: vec2<f32>,   // Pixel
  ppp: f32,
  zeit: f32,
  art: f32,             // 1 Winter, 2 Fruehling, 3 Sommer, 4 Herbst
  hell: f32,
  hinter: f32,          // so stark scheint es durch die Kacheln
  zahl: f32,            // wie viele Kacheln
  kacheln: array<vec4<f32>, 48>,  // Mitte und halbe Groesse in Punkten
  schrift: array<vec4<f32>, 2>,   // ebenso, was frei auf dem Grund steht
};
@group(0) @binding(0) var<uniform> u: Zeit;
@group(0) @binding(1) var szene: texture_2d<f32>;
const RUND: f32 = 18.0;

struct V {
  @builtin(position) pos: vec4<f32>,
  @location(0) rel: vec2<f32>,
  @location(1) pkt: vec2<f32>,
  @location(2) @interpolate(flat) wert: vec4<f32>,  // Radius, Deckung, Nummer der Farbe, Groesse
};
fn wuerfel(i: u32, n: u32) -> f32 {
  var q = i * 747796405u + n * 2891336453u + 77u;
  q = ((q >> ((q >> 28u) + 4u)) ^ q) * 277803737u;
  return f32(((q >> 22u) ^ q) >> 8u) / 16777216.0;
}
fn um(y: f32, rand: f32, hoch: f32) -> f32 { let l = hoch + 2.0 * rand; return y - floor(y / l) * l - rand; }

@vertex fn vs(@builtin(vertex_index) e: u32, @builtin(instance_index) i: u32) -> V {
  let feld = u.groesse / u.ppp;
  let t = u.zeit;
  let g = wuerfel(i, 1u);
  let p = wuerfel(i, 2u) * 6.2831853;
  let q = wuerfel(i, 3u);
  var m = vec2<f32>(wuerfel(i, 4u) * (feld.x + 60.0) - 30.0, wuerfel(i, 5u) * (feld.y + 60.0) - 30.0);
  var gr = 0.0;
  var dreh = 0.0;
  var halb = 0.0;
  var deckung = 1.0;
  if (u.art < 1.5) {
    gr = 1.1 + g * g * 4.2;
    m = vec2<f32>(m.x + sin(t * 0.25 + p) * (10.0 + 14.0 * q), um(m.y + t * (9.0 + g * 17.0), 20.0, feld.y));
    deckung = mix(0.85, 0.95, u.hell) * select(0.9, 0.5, gr > 3.6);
    halb = gr + 1.0;
  } else if (u.art < 2.5) {
    gr = 9.0 + g * 9.0;
    m = vec2<f32>(um(m.x + t * (5.0 + 6.0 * q), 30.0, feld.x), um(m.y + t * (9.0 + g * 9.0), 30.0, feld.y) + sin(t * 0.4 + p) * 10.0);
    dreh = p + t * 0.12 + sin(t * 0.5 + p) * 0.7;
    deckung = 0.92;
    halb = gr * 0.62;
  } else if (u.art < 3.5) {
    m = m + vec2<f32>(sin(t * 0.13 + p) * 70.0, sin(t * 0.17 + p * 2.0) * 46.0);
    let an = 0.5 + 0.5 * sin(t * 0.7 + p * 3.0);
    gr = mix(9.0 + g * 9.0, 8.0 + g * 7.0, u.hell);
    deckung = mix(0.25 + 0.75 * an * an, 0.75, u.hell);
    dreh = sin(t * 0.3 + p) * 0.35 * u.hell;
    halb = gr * mix(1.0, 1.35, u.hell);
  } else {
    gr = 17.0 + g * 15.0;
    m = vec2<f32>(m.x + sin(t * 0.32 + p) * 38.0, um(m.y + t * (11.0 + g * 10.0), 40.0, feld.y));
    dreh = p + sin(t * 0.4 + p) * 0.9 + t * 0.06;
    deckung = 0.95;
    halb = gr * 0.78;
  }
  var o: V;
  let ecke = vec2<f32>(f32(e & 1u) * 2.0 - 1.0, f32(e >> 1u) * 2.0 - 1.0) * halb;
  o.pkt = m + ecke;
  o.rel = vec2<f32>(ecke.x * cos(dreh) + ecke.y * sin(dreh), -ecke.x * sin(dreh) + ecke.y * cos(dreh));
  let n = o.pkt * u.ppp / u.groesse;
  o.pos = vec4<f32>(n.x * 2.0 - 1.0, 1.0 - n.y * 2.0, 0.0, 1.0);
  o.wert = vec4<f32>(gr, deckung, floor(wuerfel(i, 6u) * 5.0), halb);
  return o;
}

fn strich(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
  let h = clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0);
  return length(p - a - (b - a) * h);
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
  let gr = v.wert.x;
  let nr = i32(v.wert.z);
  let aa = 1.0 / u.ppp;
  let l = length(v.rel);
  var c = vec4<f32>(0.0);
  if (u.art < 1.5) {
    let x = l / gr;
    let s = select(0.65, 0.35, gr > 3.6);
    let a = select(0.85 * clamp((1.0 - x) / (1.0 - s), 0.0, 1.0), mix(1.0, 0.85, x / s), x < s);
    c = vec4<f32>(a);
  } else if (u.art < 2.5) {
    c = bluetenblatt(v.rel * vec2<f32>(1.0, 1.25) * 42.0 / gr, nr, aa * 42.0 / gr);
  } else if (u.art < 3.5) {
    let x = l / gr;
    // Dunkel: ein Gluehwuermchen. Hell: der Schirm einer Pusteblume
    var a = mix(1.0, 0.9, x / 0.16);
    if (x > 0.16) { a = mix(0.9, 0.24, clamp((x - 0.16) / 0.24, 0.0, 1.0)); }
    if (x > 0.4) { a = 0.24 * clamp((1.0 - x) / 0.6, 0.0, 1.0); }
    let f = mix(vec4<f32>(1.0000, 0.9647, 0.7843, 1.0000).rgb, mix(vec4<f32>(1.0000, 0.8941, 0.5098, 1.0000).rgb, vec4<f32>(0.9412, 0.7843, 0.3529, 1.0000).rgb, clamp((x - 0.16) / 0.24, 0.0, 1.0)), clamp(x / 0.16, 0.0, 1.0));
    c = vec4<f32>(f * a, a) * (1.0 - u.hell);
    if (u.hell > 0.0) {
      var d = strich(v.rel, vec2<f32>(0.0), vec2<f32>(0.0, gr));
      for (var i = -3; i <= 3; i = i + 1) { let w = f32(i) * 0.33; d = min(d, strich(v.rel, vec2<f32>(0.0), vec2<f32>(sin(w), -cos(w)) * gr * 0.8)); }
      let b = clamp((0.4 - d) * u.ppp + 0.5, 0.0, 1.0) * 0.75;
      let k = clamp((1.0 - length((v.rel - vec2<f32>(0.0, gr)) / vec2<f32>(1.2, 2.6))) * 1.2 * u.ppp + 0.5, 0.0, 1.0);
      c = c + ueber_laub(vec4<f32>(vec4<f32>(0.4706, 0.3922, 0.2353, 1.0000).rgb * b, b), vec4<f32>(vec4<f32>(0.4784, 0.3529, 0.1804, 1.0000).rgb * k, k)) * u.hell;
    }
  } else {
    c = laubblatt(v.rel * 42.0 / gr, nr, aa * 42.0 / gr);
  }
  // Hinter Kacheln schwach, hinter Schrift und Knoepfen gar nicht. Schatten neben den Kacheln decken nicht
  let da = textureLoad(szene, vec2<i32>(v.pos.xy), 0).a;
  var innen = 0.0;
  for (var i = 0; i < i32(u.zahl); i = i + 1) {
    let k = u.kacheln[i];
    let q = abs(v.pkt - k.xy) - k.zw + RUND;
    innen = max(innen, clamp(0.5 - (min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - RUND) * u.ppp, 0.0, 1.0));
  }
  // Freie Schrift ist zu duenn, um etwas zu verdecken: Rundherum wird es sanft so schwach wie hinter den Kacheln
  var frei = 1.0;
  for (var i = 0; i < 2; i = i + 1) {
    let s = u.schrift[i];
    frei = min(frei, mix(u.hinter, 1.0, smoothstep(2.0, 16.0, length(max(abs(v.pkt - s.xy) - s.zw, vec2<f32>(0.0))))));
  }
  return c * v.wert.y * frei * mix(1.0 - smoothstep(0.5, 0.95, da), u.hinter * (1.0 - da), innen);
}
