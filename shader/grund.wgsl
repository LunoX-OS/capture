// Hintergrund mit Plasma-Licht und die Weichzeichner. Alles liegt hinter dem Glas und wird vom Glas gebrochen.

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

// ---------- Rauch und Plasma zusammen (jedes Bild) ----------
fn fleck(uv: vec2<f32>, mitte: vec2<f32>, r: f32) -> f32 {
  let d = length(uv - mitte) / r;
  return exp(-d * d * 2.6);
}
fn schirm(a: vec3<f32>, b: vec3<f32>) -> vec3<f32> { return 1.0 - (1.0 - min(a, vec3<f32>(1.0))) * (1.0 - min(b, vec3<f32>(1.0))); }

@fragment fn fs_grund(e: Aus) -> @location(0) vec4<f32> {
  let neu = textureSampleLevel(t, s, e.uv, 0.0).rgb;
  var c = neu * (1.0 - g.bunt);
  var bunt = neu * g.bunt;
  if (g.wechsel < 1.0) {
    let alt = textureSampleLevel(t2, s, e.uv, 0.0).rgb;
    c = mix(alt * (1.0 - g.bunt_alt), c, g.wechsel);
    bunt = mix(alt * g.bunt_alt, bunt, g.wechsel);
  }
  let seite = g.res.y / g.res.x;
  let uv = vec2<f32>(e.uv.x, e.uv.y * seite);
  let z = g.zeit;
  // Das Licht liegt nicht starr da, es fliesst: die Koordinaten wabern
  let wab = vec2<f32>(vnoise(uv * 2.6 + vec2<f32>(z * 0.050, -z * 0.036)), vnoise(uv * 2.6 + vec2<f32>(7.1 - z * 0.041, 3.3 + z * 0.047))) - 0.5;
  let q = uv + wab * 0.34;
  let a = vec2<f32>(0.22 + 0.10 * sin(z * 0.185), (0.80 + 0.08 * cos(z * 0.150)) * seite);
  let b = vec2<f32>(0.82 + 0.09 * cos(z * 0.153), (0.16 + 0.10 * sin(z * 0.128)) * seite);
  var pl = vec3<f32>(1.0, 0.416, 0.173) * fleck(q, a, 0.40) * 0.62;
  pl = pl + vec3<f32>(1.0, 0.330, 0.190) * fleck(q, b, 0.32) * 0.34;
  // Faeden im Plasma: helle duenne Linien, die im Glas sichtbar brechen
  let n = vnoise(q * vec2<f32>(3.1, 5.3) + vec2<f32>(z * 0.06, z * 0.02)) * 0.62 + vnoise(q * vec2<f32>(6.4, 10.8) - vec2<f32>(z * 0.05, z * 0.03)) * 0.38;
  let faden = pow(1.0 - min(abs(n - 0.5) * 7.0, 1.0), 7.0);
  pl = pl + (vec3<f32>(1.0, 0.50, 0.20) * fleck(q, a, 0.46) + vec3<f32>(1.0, 0.36, 0.20) * fleck(q, b, 0.40)) * faden * 0.55 * g.faden;
  c = schirm(c, pl * g.plasma);
  // Zeigerlicht
  let m = vec2<f32>(g.licht.x, g.licht.y * seite);
  c = schirm(c, vec3<f32>(1.0, 0.63, 0.31) * fleck(uv, m, 300.0 / g.punkte) * 0.34 * g.licht_an);
  c = schirm(drehen(c, g.farbton), bunt);
  // Hell: dieselbe Zeichnung, aber der Rauch faerbt ein helles Blatt, statt im Dunkeln zu leuchten
  if (g.hell > 0.0) {
    let l = max(c.r, max(c.g, c.b));
    let ton = mix(vec3<f32>(1.0), c / max(l, 0.0001), 0.62);
    let blatt = mix(vec3<f32>(0.965, 0.955, 0.948), vec3<f32>(0.905, 0.890, 0.882), e.uv.y);
    c = mix(c, mix(blatt, ton * 0.98, clamp(l * 0.85, 0.0, 0.58)), g.hell);
  }
  return vec4<f32>(c, 1.0);
}

// Grund des Looks „Polarlicht“: steht still, Farben und Masse aus WERTE.txt (1600 x 900). Das Licht oben rechts liegt vorn
@fragment fn fs_polar(e: Aus) -> @location(0) vec4<f32> {
  let p = e.uv * vec2<f32>(1600.0, 900.0);
  let rechts = clamp(1.0 - length((p - vec2<f32>(1330.0, -120.0)) / vec2<f32>(1200.0, 700.0)), 0.0, 1.0);
  let links = clamp(1.0 - length((p - vec2<f32>(260.0, 1010.0)) / vec2<f32>(1000.0, 680.0)), 0.0, 1.0);
  let d = mix(mix(vec4<f32>(0.0118, 0.1059, 0.1294, 1.0000).rgb, vec4<f32>(0.0000, 0.1922, 0.2353, 1.0000).rgb, links), vec4<f32>(0.0000, 0.2471, 0.3020, 1.0000).rgb, rechts);
  let h = mix(mix(vec4<f32>(0.8078, 0.8941, 0.9216, 1.0000).rgb, vec4<f32>(0.7255, 0.8510, 0.8902, 1.0000).rgb, links), vec4<f32>(0.9569, 0.9882, 0.9961, 1.0000).rgb, rechts);
  return vec4<f32>(ton3(mix(d, h, g.hell), g.ton.xyz), 1.0);
}

// Deckung 0: So steht am Ende in der Szene, wie viel die Oberflaeche verdeckt
@fragment fn fs_kopie(e: Aus) -> @location(0) vec4<f32> { return vec4<f32>(textureSampleLevel(t, s, e.uv, 0.0).rgb, 0.0); }

// ---------- Weichzeichner: verkleinern (13 Stellen) und vergroessern (Zelt) ----------
@fragment fn fs_klein(e: Aus) -> @location(0) vec4<f32> {
  let d = 1.0 / vec2<f32>(textureDimensions(t));
  var c = textureSampleLevel(t, s, e.uv, 0.0).rgb * 0.125;
  c = c + (textureSampleLevel(t, s, e.uv + d * vec2<f32>(-1.0, -1.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(1.0, -1.0), 0.0).rgb
    + textureSampleLevel(t, s, e.uv + d * vec2<f32>(-1.0, 1.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(1.0, 1.0), 0.0).rgb) * 0.125;
  c = c + (textureSampleLevel(t, s, e.uv + d * vec2<f32>(-2.0, 0.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(2.0, 0.0), 0.0).rgb
    + textureSampleLevel(t, s, e.uv + d * vec2<f32>(0.0, -2.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(0.0, 2.0), 0.0).rgb) * 0.0625;
  c = c + (textureSampleLevel(t, s, e.uv + d * vec2<f32>(-2.0, -2.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(2.0, -2.0), 0.0).rgb
    + textureSampleLevel(t, s, e.uv + d * vec2<f32>(-2.0, 2.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(2.0, 2.0), 0.0).rgb) * 0.03125;
  return vec4<f32>(c, 1.0);
}
// Erste Stufe des Leuchtens: nur was heller als Weiss ist, wird zu Schein
@fragment fn fs_hell(e: Aus) -> @location(0) vec4<f32> {
  let d = 1.0 / vec2<f32>(textureDimensions(t));
  var c = vec3<f32>(0.0);
  for (var i = 0; i < 4; i = i + 1) {
    let o = vec2<f32>(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
    let x = textureSampleLevel(t, s, e.uv + d * o, 0.0).rgb;
    c = c + min(max(x - 1.0, vec3<f32>(0.0)), vec3<f32>(6.0));
  }
  return vec4<f32>(c * 0.25, 1.0);
}
@fragment fn fs_gross(e: Aus) -> @location(0) vec4<f32> {
  let d = 1.0 / vec2<f32>(textureDimensions(t));
  var c = textureSampleLevel(t, s, e.uv, 0.0).rgb * 0.25;
  c = c + (textureSampleLevel(t, s, e.uv + d * vec2<f32>(-1.0, 0.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(1.0, 0.0), 0.0).rgb
    + textureSampleLevel(t, s, e.uv + d * vec2<f32>(0.0, -1.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(0.0, 1.0), 0.0).rgb) * 0.125;
  c = c + (textureSampleLevel(t, s, e.uv + d * vec2<f32>(-1.0, -1.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(1.0, -1.0), 0.0).rgb
    + textureSampleLevel(t, s, e.uv + d * vec2<f32>(-1.0, 1.0), 0.0).rgb + textureSampleLevel(t, s, e.uv + d * vec2<f32>(1.0, 1.0), 0.0).rgb) * 0.0625;
  return vec4<f32>(c, 1.0);
}
