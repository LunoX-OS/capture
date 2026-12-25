cbuffer Werte : register(b0) {
    float4 blick;   // Stueck des Clips im ganzen Bild
    float4 art;     // 0: unscharfer Grund, xy: Streckung dafuer, z: Stufe der Unschaerfe, w: Seitenverhaeltnis des Clips
    float4 zahl;    // x: Anzahl der verdeckten Stellen
    float4 decke[8];
};
Texture2D bild : register(t0);
SamplerState weich : register(s0);
struct Punkt { float4 p : SV_Position; float2 u : TEXCOORD0; };

Punkt ecken(uint i : SV_VertexID) {
    Punkt o;
    o.u = float2((i << 1) & 2, i & 2);
    o.p = float4(o.u * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}
// Zuerst wird verdeckt, erst danach verkleinert oder unscharf gemacht: So schimmert nirgends etwas durch
float4 verdecken(Punkt i) : SV_Target {
    float3 c = bild.SampleLevel(weich, i.u, 0).rgb;
    for (int k = 0; k < (int)zahl.x; k++) {
        float4 d = decke[k];
        if (all(i.u >= d.xy) && all(i.u < d.xy + d.zw)) {
            float s = frac((i.u.x * art.w + i.u.y) * 22.0);
            c = lerp(float3(0.085, 0.080, 0.090), float3(0.125, 0.118, 0.130), smoothstep(0.46, 0.50, s) * (1 - smoothstep(0.96, 1.0, s)));
        }
    }
    return float4(c, 1);
}
float4 formen(Punkt i) : SV_Target {
    float2 u = i.u * blick.zw + blick.xy;
    float2 dx = ddx(u), dy = ddy(u);
    if (all(u >= 0) && all(u <= 1)) return float4(bild.SampleGrad(weich, u, dx, dy).rgb, 1);
    float2 m = (i.u - 0.5) * art.xy + 0.5;
    float g, h;
    bild.GetDimensions(g, h);
    float2 schritt = exp2(art.z) / float2(g, h) * 0.9;
    float3 c = 0;
    float n = 0;
    for (int y = -3; y <= 3; y++) for (int x = -3; x <= 3; x++) {
        float w = exp(-(x * x + y * y) * 0.20);
        c += bild.SampleLevel(weich, m + float2(x, y) * schritt, art.z).rgb * w;
        n += w;
    }
    c /= n;
    // Dunkler und etwas ruhiger, damit das Bild davor vorn bleibt
    float l = dot(c, float3(0.2126, 0.7152, 0.0722));
    return float4(lerp(l.xxx, c, 0.9) * 0.52, 1);
}
