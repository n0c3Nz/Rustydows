// Fondos de Rustydows. Cada escena se compila por separado con ESCENA = 1..9.
cbuffer P : register(b0) { float2 res; float t; float amt; float4 c[5]; float lum; float seed; float2 hueco; };
// c[0] cielo, c[1] horizonte, c[2] lejos, c[3] cerca, c[4] luz
float4 vs(uint i : SV_VertexID) : SV_Position { return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1); }

float h1(float n) { return frac(sin(n * 127.1 + 11.7) * 43758.5453); }
float h2(float2 p) { p = frac(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return frac(p.x * p.y); }
float2 h22(float2 p) { float n = h2(p); return float2(n, h2(p + n + 17.3)); }
float n1(float x) { float i = floor(x), f = frac(x); f = f * f * f * (f * (f * 6 - 15) + 10); return lerp(h1(i), h1(i + 1), f); }
float n2(float2 p) { float2 i = floor(p), f = frac(p); f = f * f * (3 - 2 * f); return lerp(lerp(h2(i), h2(i + float2(1, 0)), f.x), lerp(h2(i + float2(0, 1)), h2(i + 1), f.x), f.y); }
float fbm1(float x, int o) { float s = 0, a = 0.5; for (int k = 0; k < o; k++) { s += a * n1(x); x = x * 2.03 + 7.1; a *= 0.5; } return s; }
float fbm2(float2 p, int o) { float s = 0, a = 0.5; for (int k = 0; k < o; k++) { s += a * n2(p); p = mul(p, float2x2(1.6, 1.2, -1.2, 1.6)) + 3.7; a *= 0.5; } return s; }

float3 cielo(float2 u, float hz) { return lerp(c[0].rgb, c[1].rgb, pow(saturate(u.y / hz), 1.25)); }
float3 sol(float3 k, float2 u, float asp, float2 s, float r) {
    float d = length(float2((u.x - s.x) * asp, u.y - s.y)), e = 1.2 / res.y;
    k += c[4].rgb * (0.30 * exp(-d * 5.5) + 0.14 * exp(-d * 1.7)) * (1 - k * 0.6);
    return lerp(k, lerp(c[4].rgb, 1, 0.25), smoothstep(r + e, r - e, d) * 0.96);
}
// Una sierra por capas. Devuelve el color; `y` puede venir reflejada.
float3 sierra(float3 k, float X, float y, float base, float alto, int capas) {
    float e = 1.3 / res.y;
    for (int i = 0; i < capas; i++) {
        float f = (i + 0.5) / capas;
        float x = X * lerp(1.15, 0.62, f) + 13.7 * i + seed + t * lerp(0.003, 0.016, f);
        // Lejos, cumbres afiladas; cerca, lomas suaves
        float a = 1 - abs(2 * n1(x * 1.7) - 1), b = 1 - abs(2 * n1(x * 3.9 + 5.3) - 1);
        float pico = a * 0.56 + b * 0.24 + fbm1(x * 8.3, 3) * 0.20;
        float loma = n1(x * 1.3) * 0.75 + n1(x * 3.1) * 0.25;
        float g = lerp(pico * pico * 1.25, loma, smoothstep(0.45, 1.0, f));
        float r = lerp(base, 0.93, pow(f, 1.15)) - g * alto * lerp(1.0, 0.70, f) * (0.55 + amt * 0.9);
        float3 m = lerp(c[2].rgb, c[3].rgb, pow(f, 0.85));
        m = lerp(m, c[1].rgb, (1 - f) * 0.42);
        // Niebla al pie de cada sierra
        float n = smoothstep(r, r + 0.24, y) * (1 - f * 0.75) * (0.62 + 0.30 * n2(float2(X * 1.6 + t * 0.03 + i, y * 7)));
        m = lerp(m, c[1].rgb, n * 0.72);
        m += (c[4].rgb - m) * 0.10 * (1 - f) * smoothstep(0.03, 0.0, y - r);
        k = lerp(k, m, smoothstep(-e, e, y - r));
    }
    return k;
}
float3 estrellas(float3 k, float2 q, float cuanto) {
    for (int l = 0; l < 2; l++) {
        float2 g = q * (l ? 34 : 19), i = floor(g), o = h22(i + l * 31), d = frac(g) - 0.15 - o * 0.7;
        float b = step(1 - cuanto * 0.42, h2(i + 7.7)) * (0.45 + 0.55 * sin(t * (0.5 + o.x * 1.6) + o.y * 40));
        k += c[4].rgb * b * smoothstep(l ? 0.055 : 0.045, 0, length(d)) * (l ? 0.45 : 0.85);
    }
    return k;
}

float4 ps(float4 pos : SV_Position) : SV_Target {
    float2 u = pos.xy / res; float asp = res.x / res.y, X = u.x * asp, e = 1.3 / res.y; float3 k = 0;
#if ESCENA == 1 // Montañas
    k = sol(cielo(u, 0.50), u, asp, float2(0.68, 0.29), 0.060);
    float nb = smoothstep(0.52, 0.80, fbm2(float2(X * 0.9 + t * 0.012, u.y * 5.5), 4)) * smoothstep(0.62, 0.15, u.y);
    k = lerp(k, lerp(c[1].rgb, c[4].rgb, 0.35), nb * 0.35);
    k = sierra(k, X, u.y, 0.57, 0.36, 6);
#elif ESCENA == 2 // Lago
    float hz = 0.62, y = u.y; bool agua = y > hz; float prof = saturate((y - hz) / (1 - hz)); float2 v = u;
    if (agua) { float o = (n2(float2(X * 5 + t * 0.10, y * 70 / (0.35 + prof) + t * 0.35)) - 0.5); y = 2 * hz - y + o * 0.035 * prof; v = float2(u.x + o * 0.012 * prof, y); }
    k = sol(cielo(v, 0.62), v, asp, float2(0.36, 0.28), 0.050);
    for (int i = 0; i < 4; i++) {
        float f = (i + 0.5) / 4, x = X * lerp(1.0, 0.7, f) + i * 9.1 + seed + t * 0.003 * (1 + i);
        float g = (1 - abs(2 * n1(x * 1.5) - 1)) * 0.62 + (1 - abs(2 * n1(x * 3.7) - 1)) * 0.24 + fbm1(x * 9, 3) * 0.14;
        float r = hz + 0.005 - g * lerp(0.30, 0.085, f) * (0.5 + amt);
        float3 m = lerp(lerp(c[2].rgb, c[3].rgb, f), c[1].rgb, (1 - f) * 0.38);
        m = lerp(m, c[1].rgb, smoothstep(hz - 0.13, hz, y) * (1 - f) * 0.65);
        k = lerp(k, m, smoothstep(-e, e, y - r));
    }
    if (agua) {
        k = lerp(k, c[0].rgb * 0.75, 0.16 + 0.40 * prof);
        float br = n2(float2(X * 9, u.y * 190 / (0.4 + prof) - t * 0.9));
        k += c[4].rgb * smoothstep(0.80, 1.0, br) * exp(-abs(u.x - 0.36) * asp * (9 - 4 * prof)) * 0.55;
    }
    k = lerp(k, c[1].rgb, exp(-abs(u.y - hz) * 60) * 0.35);
#elif ESCENA == 3 // Dunas
    k = sol(cielo(u, 0.55), u, asp, float2(0.27, 0.27), 0.075);
    for (int i = 0; i < 6; i++) {
        float f = (i + 0.5) / 6, x = X * lerp(1.5, 0.55, f) + i * 5.3 + seed + t * lerp(0.004, 0.014, f);
        float a = sin(x * 2.1) * 0.55 + sin(x * 3.7 + 1.3) * 0.28 + (n1(x * 1.3) - 0.5) * 0.9;
        float a2 = sin((x + 0.02) * 2.1) * 0.55 + sin((x + 0.02) * 3.7 + 1.3) * 0.28 + (n1((x + 0.02) * 1.3) - 0.5) * 0.9;
        float r = lerp(0.50, 0.92, pow(f, 1.2)) - a * lerp(0.030, 0.085, f) * (0.5 + amt), dl = (a2 - a) / 0.02;
        float s = saturate(0.5 + dl * 0.24), p = saturate((u.y - r) / lerp(0.16, 0.42, f));
        float3 cl = lerp(lerp(c[2].rgb, c[4].rgb, 0.30), c[1].rgb, (1 - f) * 0.30), so = lerp(lerp(c[2].rgb, c[3].rgb, 0.35 + 0.5 * f), c[1].rgb, (1 - f) * 0.30);
        float3 m = lerp(lerp(so, cl, smoothstep(0.25, 0.75, s)), so, p * 0.85);
        m *= 1 + 0.022 * sin((u.y - r) * lerp(700, 260, f) + sin(x * 7) * 2.5) * (1 - p) * f;
        k = lerp(k, m, smoothstep(-e, e, u.y - r));
    }
#elif ESCENA == 4 // Aurora
    k = estrellas(cielo(u, 0.95), float2(X, u.y), 0.35 + amt * 0.4);
    float3 au = 0;
    for (int i = 0; i < 3; i++) {
        float x = X * (0.8 + i * 0.25) + i * 3.1 + seed, w = fbm1(x * 1.1 + t * 0.035 * (i + 1), 3) + 0.10 * sin(x * 2.3 - t * 0.12);
        float b = 0.60 - i * 0.09 - w * 0.36, d = b - u.y;
        float ray = 0.60 + 0.40 * n1(x * 26 + t * 0.35 + w * 9) * n1(x * 7 - t * 0.2);
        float v = smoothstep(-0.012, 0.03, d) * exp(-max(d, 0) * (7.5 - i)) * ray;
        au += lerp(c[4].rgb, c[2].rgb, saturate(d * 3.6 + i * 0.16)) * v * (0.85 - i * 0.18);
    }
    k += au * (0.35 + amt * 0.9);
    for (int j = 0; j < 2; j++) { float x = X * (1.1 - j * 0.35) + j * 7 + seed + t * 0.002, r = 0.80 + j * 0.08 - ((1 - abs(2 * n1(x * 1.8) - 1)) * 0.14 + fbm1(x * 7, 3) * 0.07); k = lerp(k, lerp(c[3].rgb, c[1].rgb, j ? 0.0 : 0.22), smoothstep(-e, e, u.y - r)); }
#elif ESCENA == 5 // Seda
    float2 p = float2(X, u.y) * (0.75 + amt * 0.6) + seed; float T = t * 0.05;
    float2 q = float2(n2(p * 1.1 + T), n2(p * 1.1 - T + 5.2)), w = p + (q - 0.5) * 1.7;
    float f = n2(w * 1.15 + float2(T * 0.7, -T * 0.4)), pl = sin((w.x * 1.7 + w.y * 2.6 + f * 3.2) * 2.1);
    k = lerp(c[0].rgb, c[1].rgb, smoothstep(0.10, 0.90, f));
    k = lerp(k, c[2].rgb, smoothstep(0.35, 0.95, q.x) * 0.85);
    k = lerp(k, c[3].rgb, smoothstep(0.45, 0.95, q.y) * 0.75);
    k *= 0.86 + 0.18 * pl; k += c[4].rgb * pow(saturate(pl), 9) * 0.17;
#elif ESCENA == 6 // Relieve
    k = lerp(c[0].rgb, c[1].rgb, smoothstep(0, 1.1, u.y * 0.7 + u.x * 0.3));
    float2 p = float2(X, u.y) * 1.25 + seed; float T = t * 0.018;
    float h = fbm2(p + float2(T, T * 0.6), 3) + 0.16 * sin(p.x * 1.6 + T * 3) + 0.10 * n2(p * 0.7 - T);
    float v = h * lerp(10, 26, amt), g = max(fwidth(v), 1e-4), a = abs(frac(v) - 0.5), l = smoothstep(1.35, 0.35, (0.5 - a) / g);
    float gr = step(frac(floor(v + 0.5) / 5 + 0.01), 0.1);
    k = lerp(k, lerp(c[3].rgb, c[2].rgb, saturate(h * 1.3 - 0.1)), smoothstep(0.30, 0.95, h) * 0.45);
    k = lerp(k, lerp(c[2].rgb, c[4].rgb, saturate(h * 1.6 - 0.45)), l * (0.32 + 0.38 * gr));
#elif ESCENA == 7 // Constelación
    k = lerp(c[0].rgb, c[1].rgb, smoothstep(0, 1, u.y));
    k += c[3].rgb * 0.45 * fbm2(float2(X, u.y) * 1.3 + t * 0.01, 3);
    for (int l = 0; l < 2; l++) {
        float z = lerp(4.5, 9, amt) * (l ? 1.0 : 1.7), px = z / res.y; float2 g = float2(X, u.y) * z + seed + float2(t * 0.02 * (1 + l), l * 9), id = floor(g), f = frac(g), pt[9]; float s = 0; int n = 0;
        for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) { float2 o = float2(x, y), a = h22(id + o); pt[n++] = o + 0.5 + 0.38 * sin(t * (0.10 + a * 0.16) + a * 6.283) - f; }
        for (int i = 0; i < 9; i++) {
            float2 a = pt[4], b = pt[i] - a; float L = length(b), m = saturate(dot(-a, b) / max(dot(b, b), 1e-5));
            s += smoothstep(1.9 * px, 0.3 * px, length(-a - b * m)) * smoothstep(1.25, 0.55, L) * 0.42;
            s += smoothstep(3.0 * px, 1.6 * px, length(pt[i])) + exp(-length(pt[i]) * 13) * 0.16;
        }
        for (int j = 0; j < 4; j++) { float2 a = pt[j == 0 ? 1 : j == 1 ? 5 : j == 2 ? 7 : 3], b = pt[j == 0 ? 5 : j == 1 ? 7 : j == 2 ? 3 : 1] - a; float L = length(b), m = saturate(dot(-a, b) / max(dot(b, b), 1e-5)); s += smoothstep(1.9 * px, 0.3 * px, length(-a - b * m)) * smoothstep(1.25, 0.55, L) * 0.42; }
        k = lerp(k, l ? c[4].rgb : c[2].rgb, saturate(s) * (l ? 0.85 : 0.40));
    }
#elif ESCENA == 8 // Hilos
    k = lerp(c[0].rgb, c[1].rgb, smoothstep(0, 1.15, u.y * 0.8 + u.x * 0.2));
    int N = 14 + (int)(amt * 30);
    for (int i = 0; i < N; i++) {
        float f = (i + 0.5) / N, a = X * 1.55 + t * 0.11 + f * 2.4, en = 0.13 + 0.17 * n1(X * 0.8 - t * 0.05 + 3);
        float y = 0.54 + (f - 0.5) * 0.62 * (0.62 + 0.38 * sin(X * 1.1 - t * 0.07 + 1.0)) + en * (sin(a) * 0.62 + sin(a * 1.9 - t * 0.09 + f * 3) * 0.38);
        float dy = en * 1.55 * (cos(a) * 0.62 + cos(a * 1.9 - t * 0.09 + f * 3) * 0.72), d = abs(u.y - y) / sqrt(1 + dy * dy);
        float3 m = f < 0.5 ? lerp(c[2].rgb, c[4].rgb, f * 2) : lerp(c[4].rgb, c[3].rgb, f * 2 - 1);
        k = lerp(k, m, smoothstep(1.7 / res.y, 0.3 / res.y, d) * (0.38 + 0.50 * sin(f * 3.14159))); k += m * exp(-d * 60) * 0.030;
    }
#elif ESCENA == 9 // Bosque
    k = sol(cielo(u, 0.72), u, asp, float2(0.58, 0.30), 0.070);
    for (int i = 0; i < 5; i++) {
        float f = (i + 0.5) / 5, x = X * lerp(1.3, 0.75, f) + i * 11.3 + seed + t * lerp(0.002, 0.011, f), sue = lerp(0.60, 1.0, f) - (n1(x * 1.2) - 0.5) * 0.16;
        float an = lerp(0.020, 0.052, f) / (0.6 + amt * 0.8), top = sue;
        for (int o = -1; o <= 1; o++) for (int s = 0; s < 2; s++) {
            float xx = x + s * an * 0.5, id = floor(xx / an) + o, r = h1(id + s * 57 + i * 13), cx = (id + 0.5 + (r - 0.5) * 0.5) * an, al = lerp(0.085, 0.24, f) * (0.55 + 0.75 * h1(id * 1.7 + s * 9));
            float dx = abs(xx - cx) * lerp(4.6, 3.6, r), di = 0.010 * lerp(0.5, 1.4, f);
            float h = al - dx; h -= (frac(h / (al * 0.17)) - 0.5) * di * step(0, h);
            top = min(top, sue - max(h, 0));
        }
        float3 m = lerp(lerp(c[2].rgb, c[3].rgb, pow(f, 0.9)), c[1].rgb, (1 - f) * 0.45);
        m = lerp(m, c[1].rgb, smoothstep(top, sue + 0.10, u.y) * (1 - f) * 0.75 * (0.7 + 0.3 * n2(float2(X * 2 + t * 0.04, u.y * 6 + i))));
        k = lerp(k, m, smoothstep(-e, e, u.y - top));
    }
    for (int l = 0; l < 14; l++) { float a = h1(l + 3.3), b = h1(l + 9.1); float2 p = float2((a + 0.05 * sin(t * 0.17 * (0.5 + b) + l)) * asp, 0.62 + 0.32 * b + 0.035 * sin(t * 0.23 + l * 2.1)); float d = length(float2(X, u.y) - p); k += c[4].rgb * (exp(-d * 260) * 0.9 + exp(-d * 55) * 0.13) * pow(saturate(0.5 + 0.5 * sin(t * (0.5 + a) + l * 1.9)), 2); }
#endif
    k = saturate(k) * lum;
    // Tramado: sin escalones en los degradados
    return float4(k + (h2(pos.xy + frac(t) * 61) - 0.5) / 180, 1);
}
