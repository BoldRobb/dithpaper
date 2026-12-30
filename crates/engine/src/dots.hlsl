// Two passes. `light` runs once for each cell: it draws the scene or reads the picture, bends it, and lets the music pass
// over it. `dots` runs once for each pixel of the screen and decides which cells become dots.

cbuffer Now : register(b0) {
    float4 grid;    // cells across, cells down, pixels in a cell, height of the screen in cells of the picture
    float4 source;  // width, height, scene (0: a picture), soften
    float4 place;   // zoom, x, y, whole picture
    float4 tone;    // brightness, contrast, 1 / gamma, saturation
    float4 dot0;    // shape, pattern, spread, gap
    float4 paint;   // original colours, steps, number of colours, glow
    float4 extra;   // vignette, phase, seconds, invert
    float4 wave;    // amount, softness, 1 / speed in steps of the past, reach
    float4 origin;  // where from, x, y, part of a step gone by
    float4 pulse;   // bass, sparkle, zoom, letters
    float4 water;   // amount, scale, phase, 0
    float4 bars;    // edge, count, height, gap
    float4 bars2;   // strength, mirror, style, colour of its own
    float4 ring;    // of the equaliser: radius, x, y, turn
    float4 front;   // outline of the waves, how many peaks, how far they stick out, turn
    float4 crest;   // twist, thin line, waves for each beat, space between them
    float4 tint;    // colour of the waves, how much of it
    float4 barsInk; // colour of the equaliser; w: how much waves bend the picture
    float4 heard;   // bass, middle, treble, all
    float4 ink[8];
};
Texture2D pic : register(t0);
Texture2D<float> blue : register(t1);
Texture2D past : register(t2);
Texture2D<float> loud : register(t3);
Texture2D<float> glyphs : register(t4);
Texture2D cells : register(t5);
SamplerState smooth_ : register(s0);

static const float PI = 3.14159265;
static const float PAST = 256;
static const float BARS = 64;

float4 whole(uint id : SV_VertexID) : SV_Position {
    return float4(id == 2 ? 3 : -1, id == 1 ? 3 : -1, 0, 1);
}

// ---- noise ----

float hash(float2 p) {
    float3 q = frac(float3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}
float value(float2 p) {
    float2 i = floor(p), f = frac(p);
    f = f * f * f * (f * (f * 6 - 15) + 10);
    return lerp(lerp(hash(i), hash(i + float2(1, 0)), f.x), lerp(hash(i + float2(0, 1)), hash(i + 1), f.x), f.y);
}
static const float2x2 TURN = { 0.8, -0.6, 0.6, 0.8 };
float fbm(float2 p, int n) {
    float s = 0, a = 0.5, all = 0;
    for (int i = 0; i < n; i++) {
        s += a * value(p);
        all += a;
        a *= 0.5;
        p = mul(TURN, p) * 2.03 + 17.1;
    }
    return s / all;
}
// Slopes instead of heights at the corners: rounder than `value`, for what flows.
float2 lean(float2 p) {
    float a = hash(p) * 2 * PI;
    return float2(cos(a), sin(a));
}
float flow(float2 p) {
    float2 i = floor(p), f = frac(p);
    float2 u = f * f * f * (f * (f * 6 - 15) + 10);
    float a = dot(lean(i), f), b = dot(lean(i + float2(1, 0)), f - float2(1, 0));
    float c = dot(lean(i + float2(0, 1)), f - float2(0, 1)), d = dot(lean(i + 1), f - 1);
    return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y) * 0.75 + 0.5;
}
float flows(float2 p, int n) {
    float s = 0, a = 0.5, all = 0;
    for (int i = 0; i < n; i++) {
        s += a * flow(p);
        all += a;
        a *= 0.5;
        p = mul(TURN, p) * 2.03 + 17.1;
    }
    return s / all;
}
float ridge(float2 p, int n) {
    float s = 0, a = 0.5, all = 0;
    for (int i = 0; i < n; i++) {
        s += a * (1 - abs(value(p) * 2 - 1));
        all += a;
        a *= 0.5;
        p = mul(TURN, p) * 2.1 + 9.7;
    }
    return s / all;
}
float stars(float2 p, float size, float rare) {
    float2 q = p * size, i = floor(q), f = frac(q) - 0.5;
    float h = hash(i);
    float2 o = (float2(hash(i + 7.3), hash(i + 3.1)) - 0.5) * 0.6;
    return h > rare ? smoothstep(0.12, 0.0, length(f - o)) * (h - rare) / (1 - rare) : 0;
}

// ---- scenes: `p` has its origin in the middle and y runs from -1 below to 1 above ----

float haze(float2 p, float t) {
    float2 q = p * 0.55;
    float2 w = float2(fbm(q + t * 0.21, 3), fbm(q + 5.2 - t * 0.17, 3));
    float2 v = float2(fbm(q + w * 1.6 + t * 0.12, 3), fbm(q + w * 1.6 + 8.3, 3));
    float f = fbm(q + v * 1.8, 4);
    return smoothstep(0.28, 0.82, f) * 1.05;
}

float planet(float2 p, float t) {
    float sky = stars(p + t * 0.004, 26, 0.93) * 0.9 + stars(p + 9 + t * 0.007, 60, 0.95) * 0.5;
    float2 c = p - float2(0.0, 0.02);
    float a = -0.42;
    float2 q = float2(c.x * cos(a) - c.y * sin(a), c.x * sin(a) + c.y * cos(a));
    float R = 0.50, d = length(q);
    float3 sun = normalize(float3(-0.62, 0.42, 0.55));
    float body = 0;
    float in_ = step(d, R);
    float z = sqrt(max(R * R - d * d, 0)) / R;
    float3 n = float3(q / R, z);
    float3 n0 = float3(c / R, z);
    float bands = fbm(float2(n.y * 7 + fbm(float2(n.x * 2 + t * 0.5, n.y * 5), 3) * 0.8, t * 0.1), 4);
    body = saturate(dot(n0, sun)) * (0.55 + 0.6 * bands) + pow(1 - z, 4) * 0.10;
    // The ring lies in the plane of the equator, seen from a little above.
    float2 r2 = float2(q.x, q.y / 0.26);
    float r = length(r2);
    float ring = smoothstep(0.64, 0.67, r) * smoothstep(1.16, 1.12, r) * (0.35 + 0.65 * value(float2(r * 46, 3))) * (1 - 0.85 * smoothstep(0.012, 0.0, abs(r - 0.93)));
    float shade = smoothstep(-0.06, 0.10, abs(q.y + q.x * 0.35) - 0.02 + step(q.x, 0));
    ring *= lerp(0.25, 1, shade);
    float front = step(q.y, 0);
    float v = lerp(sky, body, in_);
    v = lerp(v, max(v, ring * 0.95), front > 0 ? smoothstep(0.62, 0.66, r) * step(r, 1.17) : (1 - in_));
    return v;
}

float hole(float2 p, float t) {
    float a = -0.16;
    p = float2(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a));
    float r = length(p), R = 0.30;
    float bend = 0.055 / max(r * r, 0.02);
    float sky = stars(p * (1 - bend) + t * 0.004, 30, 0.93) * smoothstep(0.35, 0.9, r);
    // The disc in front, and behind the hole its light bent over and under it.
    float x = p.x;
    float arc = abs(r - (R + 0.10));
    float halo = exp(-arc * arc * 260) * 0.95 + exp(-max(r - R, 0) * 9) * step(R, r) * 0.45;
    float turn = atan2(p.y, p.x);
    halo *= 0.70 + 0.45 * fbm(float2(turn * 2.2 + t * 1.2, r * 9), 4);
    float flat = exp(-pow(p.y / (0.012 + 0.045 * exp(-abs(x) * 1.1)), 2)) * smoothstep(1.7, 0.25, abs(x));
    float streak = 0.6 + 0.6 * fbm(float2(abs(x) * 9 - t * 2.2, p.y * 60), 3);
    float ring = exp(-pow((r - R * 1.03) / 0.008, 2)) * 0.9;
    float doppler = 1 + 0.45 * clamp(-x * 1.6, -1, 1);
    float v = sky + halo * doppler + ring;
    v *= smoothstep(R - 0.01, R + 0.008, r);
    return v + flat * streak * 1.2 * doppler;
}

float dunes(float2 p, float t) {
    float2 s = p - float2(0.72, 0.50);
    float v = 0.26 + 0.34 * smoothstep(1.0, 0.0, p.y);
    v = max(v, smoothstep(0.17, 0.155, length(s))) + exp(-length(s) * 3.0) * 0.28;
    for (int i = 0; i < 5; i++) {
        float k = i / 4.0;
        float x = p.x * lerp(1.25, 0.45, k) + i * 4.7 + t * 0.03 * (1 + i);
        float crest = lerp(0.14, -0.74, k) + (flows(float2(x, i * 1.7), 2) - 0.5) * lerp(0.7, 1.5, k);
        float d = crest - p.y;
        if (d > 0) {
            // The ridge winds down towards us; one side of it has the sun, the other lies in shadow.
            float wind = x + d * 1.1 + (flows(float2(x * 0.8, d * 1.5 + i * 3), 2) - 0.5) * 1.6;
            float side = frac(wind * 0.9);
            float lit = side < 0.62 ? lerp(0.42, 0.95, smoothstep(0, 0.62, side)) : lerp(0.10, 0.40, smoothstep(0.62, 1.0, side));
            float ripple = sin(d * lerp(130, 60, k) + flows(float2(x * 3, d * 5), 2) * 16);
            v = (lit + ripple * 0.07 * lit) * lerp(0.66, 1.0, k) * (0.45 + 0.55 * exp(-d * 1.3)) + 0.12 * smoothstep(0.02, 0.0, d);
        }
    }
    return v;
}

float sunset(float2 p, float t) {
    float horizon = -0.22;
    float v;
    if (p.y > horizon) {
        float2 c = p - float2(0, 0.22);
        float r = length(c);
        float up = (p.y - horizon) / 1.2;
        v = 0.44 * exp(-up * 1.9) + stars(p, 34, 0.94) * smoothstep(0.25, 0.8, p.y);
        float cut = step(0.5 + 0.44 * saturate((c.y + 0.42) / 0.8), frac(c.y * 11 - t * 0.5));
        float sun = smoothstep(0.445, 0.435, r) * (c.y > 0.12 ? 1 : 1 - cut) * (0.70 + 0.35 * saturate(c.y / 0.45 + 0.4));
        v = max(v, sun) + exp(-max(r - 0.44, 0) * 5) * 0.20;
        float far = horizon + 0.05 + 0.34 * pow(ridge(float2(p.x * 1.1 + 4, 0.5), 4), 2.2) * smoothstep(0.0, 1.1, abs(p.x) + 0.15);
        if (p.y < far) v = 0.05 + 0.16 * smoothstep(far - 0.03, far, p.y);
    } else {
        float z = 0.28 / (horizon - p.y + 0.012);
        float2 g = float2(p.x * z * 2.4, z * 2.2 + t * 1.1);
        float w = 0.035 * z + 0.03;
        float2 l = abs(frac(g) - 0.5);
        float net = max(smoothstep(0.5 - w, 0.5, l.x), smoothstep(0.5 - w, 0.5, l.y));
        v = net * (0.35 + 0.55 * exp(-(horizon - p.y) * 0.4)) * smoothstep(9, 2.0, z) + 0.30 * exp(-(horizon - p.y) * 9);
        v += 0.28 * exp(-p.x * p.x * 7) * exp(-(horizon - p.y) * 1.8);
    }
    return v;
}

float nebula(float2 p, float t) {
    float2 q = p * 0.9 + float2(t * 0.05, 2);
    float2 w = float2(fbm(q + 1.7, 4), fbm(q + 9.2 + t * 0.04, 4));
    float gas = fbm(q + w * 2.1, 6);
    float dark = ridge(q * 1.3 + w * 1.4, 5);
    float v = pow(smoothstep(0.38, 0.95, gas), 1.5) * 0.95 * smoothstep(0.98, 0.55, dark);
    return v + stars(p, 22, 0.92) + stars(p + 4, 55, 0.94) * 0.6;
}

float tunnel(float2 p, float t) {
    p += 0.16 * float2(sin(t * 0.5), cos(t * 0.37));
    float r = length(p), a = atan2(p.y, p.x) / PI;
    float z = 0.42 / max(r, 0.02) + t * 1.3;
    float twist = a * 6 + z * 0.35;
    float tiles = smoothstep(0.42, 0.5, abs(frac(z * 1.2) - 0.5)) + smoothstep(0.44, 0.5, abs(frac(twist) - 0.5));
    float plate = 0.18 + 0.55 * hash(floor(float2(z * 1.2 + 0.0, twist)));
    return max(plate * 0.8, saturate(tiles)) * smoothstep(0.03, 0.75, r) * 1.05;
}

float aurora(float2 p, float t) {
    float v = 0.16 + 0.14 * smoothstep(0.2, -0.7, p.y) + stars(p, 30, 0.94) * smoothstep(-0.2, 0.4, p.y) * 0.8;
    for (int i = 0; i < 3; i++) {
        float x = p.x * (0.8 + i * 0.25) + i * 2.3;
        float foot = -0.30 + i * 0.20 + 0.30 * (fbm(float2(x * 0.9 + t * 0.10, i * 4 + t * 0.05), 3) - 0.5) + 0.10 * sin(x * 2.1 + t * 0.3 + i);
        float d = p.y - foot;
        float rays = 0.35 + 0.95 * pow(fbm(float2(x * 7 + fbm(float2(x * 2, t * 0.2), 2) * 3, t * 0.25 + i), 3), 1.6);
        v += smoothstep(-0.035, 0.03, d) * exp(-max(d, 0) * (2.6 - i * 0.45)) * rays * (0.95 - i * 0.2);
    }
    float hill = -0.74 + 0.24 * (fbm(float2(p.x * 0.8 + 3, 1), 3) - 0.5);
    float s = p.x * 13;
    float tree = 0;
    for (int k = -1; k <= 1; k++) {
        float i = floor(s) + k;
        float h = 0.10 + 0.20 * hash(float2(i, 2));
        float dx = abs(s - i - 0.5 - (hash(float2(i, 5)) - 0.5) * 0.5);
        tree = max(tree, h * saturate(1 - dx / 0.85) * (0.8 + 0.2 * step(0.5, frac(p.y * 34))));
    }
    return p.y < hill + tree ? 0 : v;
}

float city(float2 p, float t) {
    float2 m = p - float2(0.55, 0.52);
    float v = 0.10 + 0.34 * smoothstep(0.9, -0.5, p.y) + stars(p, 32, 0.95) * smoothstep(0.1, 0.6, p.y);
    v = max(v, smoothstep(0.205, 0.195, length(m)) * (0.92 + 0.2 * fbm(m * 9, 3))) + exp(-length(m) * 4) * 0.16;
    for (int i = 0; i < 4; i++) {
        float k = i / 3.0;
        float wide = lerp(9, 3.6, k);
        float x = (p.x + t * 0.012 * (i + 1)) * wide + i * 17.3;
        float n = floor(x), f = frac(x);
        float tall = lerp(0.05, -0.62, k) + (hash(float2(n, i + 1)) - 0.35) * lerp(0.40, 0.75, k);
        tall += step(abs(f - 0.5), 0.12) * 0.07 * step(0.6, hash(float2(n, 9)));
        if (p.y < tall && f > 0.03) {
            float2 g = float2(f * lerp(6, 9, k), (tall - p.y) * lerp(34, 20, k));
            float2 c = floor(g), w = frac(g);
            float on = step(0.60, hash(c + n * 7.7 + i * 31)) * step(0.5, g.y);
            on *= 0.75 + 0.25 * sin(t * 2 * hash(c + 3) + hash(c) * 40);
            float pane = step(0.22, w.x) * step(w.x, 0.80) * step(0.25, w.y) * step(w.y, 0.75);
            v = lerp(0.16, 0.03, k) + pane * on * lerp(0.42, 0.95, k);
        }
    }
    return v;
}

float ocean(float2 p, float t) {
    float horizon = 0.12;
    float2 m = float2(-0.05, 0.56);
    if (p.y > horizon) {
        float r = length(p - m);
        float v = 0.08 + 0.26 * exp(-(p.y - horizon) * 3) + stars(p, 30, 0.94) * smoothstep(horizon + 0.05, 0.6, p.y);
        v += smoothstep(0.215, 0.20, r) * (0.82 + 0.22 * fbm((p - m) * 8, 3)) + exp(-r * 3.2) * 0.22;
        float cloud = smoothstep(0.52, 0.78, fbm(float2(p.x * 1.2 + t * 0.04, p.y * 5), 5));
        return lerp(v, 0.30 + 0.25 * exp(-r * 2), cloud * 0.65);
    }
    float down = horizon - p.y;
    float z = 1 / (down + 0.06);
    float2 q = float2(p.x * z * 1.1, z * 1.7);
    float h = flows(float2(q.x * 0.9, q.y + t * 0.35), 3) * 0.6 + flows(float2(q.x * 2.6 + t * 0.2, q.y * 2.4 - t * 0.25), 2) * 0.4;
    // Short bright lines where a wave leans towards the moon, close together at the horizon.
    float glint = smoothstep(0.50, 0.95, abs(frac(h * 5 + q.y * 0.55) - 0.5) * 2);
    float path = exp(-pow((p.x - m.x) / (0.13 + down * 0.42), 2));
    return 0.08 + glint * 0.26 * (0.4 + 0.6 * exp(-down)) + path * (glint * 0.85 + 0.12) + 0.18 * exp(-down * 14);
}

float bloom(float2 p, float t) {
    float v = 0.04 + 0.12 * fbm(p * 1.2 + t * 0.05, 4);
    float r0 = length(p);
    for (int i = 0; i < 6; i++) {
        float k = i / 5.0;
        float n = lerp(9, 5, k);
        float a = atan2(p.y, p.x) + i * 1.31 + sin(t * 0.25 + i) * 0.05;
        float R = lerp(0.88, 0.16, pow(k, 0.85));
        float s = a * n / (2 * PI);
        float f = abs(frac(s) - 0.5) * 2;
        float edge = R * (0.62 + 0.38 * sqrt(saturate(1 - f * f)));
        float d = edge - r0;
        if (d > 0) {
            float up = r0 / edge;
            float vein = 0.5 + 0.5 * sin(f * 26 + r0 * 8);
            float light = lerp(0.12, 0.92, pow(up, 1.8)) * lerp(0.72, 1.05, 0.5 + 0.5 * sin(a + 2.3));
            v = light * (0.90 + 0.10 * vein) * (0.62 + 0.38 * smoothstep(0, 0.5, 1 - f));
            v *= smoothstep(0, 0.012, d) * 0.55 + 0.45;
        }
    }
    float heart = smoothstep(0.10, 0.07, r0);
    return lerp(v, 0.55 + 0.45 * step(0.45, value(p * 70)), heart);
}

float eclipse(float2 p, float t) {
    float r = length(p), a = atan2(p.y, p.x), R = 0.42;
    float2 dir = p / max(r, 1e-3);
    float ray = fbm(dir * 2.6 + float2(t * 0.09, -t * 0.06), 4);
    float fine = fbm(dir * 11 + t * 0.05, 3);
    float out_ = max(r - R, 0);
    float v = exp(-out_ * lerp(7.5, 1.7, smoothstep(0.30, 0.75, ray))) * (0.62 + 0.55 * fine);
    v += exp(-out_ * 34) * 0.7;
    float2 bead = p - R * float2(cos(0.72), sin(0.72));
    v += exp(-dot(bead, bead) * 210) * 1.6;
    v *= smoothstep(R - 0.006, R + 0.006, r);
    return v + stars(p, 28, 0.95) * smoothstep(0.8, 1.3, r) * 0.7;
}

float smoke(float2 p, float t) {
    float2 q = p * 0.9 + float2(3, -t * 0.10);
    float2 u = q + (float2(flows(q + 3, 3), flows(q + 11 - t * 0.05, 3)) - 0.5) * 3.2;
    u += (float2(flows(u * 1.3 + 7, 3), flows(u * 1.3 + 19, 3)) - 0.5) * 1.5;
    // Threads where the ink folds over itself, on top of its cloud.
    float fold = pow(1 - abs(flows(u, 4) * 2 - 1), 5);
    float body = smoothstep(0.42, 0.72, flows(u * 0.7 + 31, 3));
    return body * 0.55 + fold * (0.25 + 0.75 * body) + 0.02;
}

float peaks(float2 p, float t) {
    float v = 0.92 - 0.52 * smoothstep(-0.2, 1.0, p.y);
    float2 s = p - float2(-0.62, 0.50);
    v = max(v, smoothstep(0.14, 0.13, length(s)));
    v -= stars(p, 40, 2);
    for (int i = 0; i < 6; i++) {
        float k = i / 5.0;
        float x = p.x * lerp(1.1, 0.75, k) + i * 5.3 + t * 0.015 * (i + 1);
        float crest = lerp(0.40, -0.72, k) + (ridge(float2(x, i * 2.1), 6) - 0.62) * lerp(0.95, 0.75, k);
        float d = crest - p.y;
        if (d > 0) {
            float mist = smoothstep(0.0, 0.62, d) * lerp(0.42, 0.25, k);
            float snow = i < 3 ? smoothstep(0.52, 0.60, ridge(float2(x * 5, p.y * 6 + x * 3), 4)) * smoothstep(0.24, 0.0, d) * 0.24 : 0;
            v = lerp(0.66, 0.03, pow(k, 0.75)) + mist * (0.55 + 0.6 * fbm(float2(x * 1.6 + t * 0.06, p.y * 5), 3)) + snow;
        }
    }
    return v;
}

// ---- scenes that bring their own colours ----

float3 ramp(float x, float3 a, float3 b, float3 c, float3 d) {
    x = saturate(x) * 3;
    float f = smoothstep(0, 1, frac(min(x, 2.9999)));
    return x < 1 ? lerp(a, b, f) : x < 2 ? lerp(b, c, f) : lerp(c, d, f);
}
float2 spin(float2 p, float a) {
    float s = sin(a), c = cos(a);
    return float2(p.x * c - p.y * s, p.x * s + p.y * c);
}
float blob(float2 p, float2 at, float tight) {
    p -= at;
    return exp(-dot(p, p) * tight);
}
// Distance to a pill that lies along x: `half_` is half of its straight part.
float pill(float2 p, float half_, float r) {
    p.x -= clamp(p.x, -half_, half_);
    return length(p) - r;
}
// The colours of light in a prism, 0 red to 1 violet, dark on both sides.
float3 prism(float x) {
    float3 c = saturate(1.6 - abs(x * 5.2 - float3(0.9, 2.3, 3.8)) * 0.95);
    c.r += saturate(1 - abs(x - 0.95) * 9) * 0.45;
    return c * smoothstep(-0.02, 0.10, x) * smoothstep(1.08, 0.92, x);
}

float3 mist(float2 p, float t) {
    float2 q = p + (float2(flows(p * 0.6 + t * 0.12, 2), flows(p * 0.6 + 7 - t * 0.10, 2)) - 0.5) * 1.5;
    float3 v = float3(0.02, 0.02, 0.09);
    v += float3(0.34, 0.12, 0.80) * blob(q, float2(-1.15, 0.45), 1.1);
    v += float3(0.95, 0.24, 0.52) * blob(q, float2(-0.15, -0.55), 1.7);
    v += float3(1.00, 0.55, 0.25) * blob(q, float2(0.45, -0.95), 2.6);
    v += float3(0.08, 0.34, 0.95) * blob(q, float2(1.05, 0.35), 1.2);
    v += float3(0.20, 0.80, 0.80) * blob(q, float2(1.75, 0.95), 2.0);
    return v;
}
float3 orbs(float2 p, float t) {
    const float S = 0.62;
    float2 g = p / S + float2(0.5, 0.5), i = floor(g), f = (frac(g) - 0.5) * 2;
    float d = length(f);
    float a = hash(i + 3.7) * 2 * PI + t * (hash(i) - 0.5) * 2.4;
    float x = dot(f, float2(cos(a), sin(a))) * 0.5 + 0.5;
    float3 c = ramp(x + (hash(i + 9.1) - 0.5) * 0.35, float3(0.20, 0.62, 0.62), float3(0.98, 0.30, 0.78), float3(1.0, 0.26, 0.12), float3(0.45, 0.06, 0.20));
    c *= 0.72 + 0.38 * smoothstep(1.0, 0.1, length(f - float2(-0.3, 0.35)));
    return lerp(float3(0.035, 0.03, 0.05), c, smoothstep(0.95, 0.91, d));
}
float3 spectrum(float2 p, float t) {
    p.y += 0.04 * sin(t * 0.7);
    float3 v = 0;
    // Each colour is bent a little differently, as in a lens.
    for (int i = 0; i < 3; i++) {
        float k = i - 1.0;
        float2 q = p + float2(k * 0.045, k * 0.028);
        float d = pill(q * float2(1, 1.25), 0.82 + 0.05 * sin(t * 0.5), 0.27);
        float body = smoothstep(0.10, -0.12, d);
        float side = saturate((q.x + 1.2) / 2.3);
        float3 fill = ramp(side, float3(0.36, 0.20, 0.85), float3(0.25, 0.62, 0.95), float3(0.60, 0.88, 0.96), float3(1.0, 0.95, 0.80));
        v[i] = body * fill[i] + exp(-max(d, 0) * 7) * 0.20 * fill[i];
    }
    v += float3(1.0, 0.75, 0.05) * exp(-pow((pill(p * float2(1, 1.25), 0.82, 0.27) - 0.015) / 0.05, 2)) * smoothstep(0.1, 1.1, p.x) * 0.8;
    v += float3(0.9, 0.12, 0.05) * exp(-pow((pill(p * float2(1, 1.25), 0.82, 0.27) - 0.085) / 0.06, 2)) * smoothstep(-0.4, 1.0, p.x) * smoothstep(0.35, -0.2, p.y) * 0.8;
    return v + float3(0.030, 0.028, 0.034);
}
float3 tubes(float2 p, float t) {
    const float S = 0.46;
    float3 v = float3(0.01, 0.01, 0.025);
    float2 at = floor(p / S);
    // Later rows stand in front of earlier ones.
    for (int y = 2; y >= -1; y--) {
        for (int x = -1; x <= 1; x++) {
            float2 id = at + float2(x, y);
            float2 c = (id + 0.5) * S;
            float2 q = p - c;
            float3 col = lerp(ramp(c.y * 0.45 + 0.55, float3(1.0, 0.62, 0.10), float3(1.0, 0.36, 0.42), float3(0.86, 0.38, 0.90), float3(0.46, 0.50, 1.0)), float3(0.12, 0.55, 0.45), 0.55 * smoothstep(0.9, 1.7, c.x));
            float R = S * 0.36, L = S * (0.62 + 0.22 * sin(t * 0.9 + id.x * 1.1 + id.y * 0.7));
            // The body goes down and away, and loses its light on the way.
            float along = clamp(-q.y, 0, L);
            float body = length(float2(q.x, q.y + along)) - R;
            if (body < 0) {
                float round_ = 1 - pow(abs(q.x) / R, 2);
                v = col * lerp(0.62, 0.02, along / L) * (0.35 + 0.65 * round_);
            }
            float d = length(q) - R;
            float rim = exp(-pow((d + 0.012) / 0.014, 2));
            float hollow = smoothstep(0, -0.01, d);
            v = lerp(v, col * lerp(0.95, 0.06, saturate((q.y + R) / (2 * R) * 1.25)), hollow);
            v += lerp(col, 1, 0.45) * rim * 0.75;
            v += col * exp(-max(d, 0) * 22) * 0.10 * (1 - hollow);
        }
    }
    return v;
}
float3 ribbons(float2 p, float t) {
    float y = abs(p.y);
    float bend = 0.55 * smoothstep(0.38, 0.95, y) + 0.10 * y * y;
    float x = p.x * 0.95 - bend * (p.y > 0 ? 1 : 1) + t * 0.10;
    float band = frac(x * 2.3);
    float n = floor(x * 2.3);
    float dark = smoothstep(0.35, 1.05, y);
    float3 c = ramp(band * 0.9 + 0.08 * sin(n), float3(0.02, 0.04, 0.16), float3(0.04, 0.22, 0.80), float3(0.20, 0.46, 1.0), float3(0.86, 0.72, 1.0));
    float3 low = ramp(band, float3(0.01, 0.01, 0.04), float3(0.02, 0.05, 0.18), float3(0.03, 0.16, 0.50), float3(0.05, 0.28, 0.85));
    return lerp(c, low, dark) * smoothstep(0, 0.04, band);
}
float3 ember(float2 p, float t) {
    float2 c = float2(0, -0.05 + 0.03 * sin(t * 0.6));
    float up = p.y - c.y;
    float3 sky = lerp(float3(0.01, 0.10, 0.42), float3(0.02, 0.24, 0.66), smoothstep(1.0, -1.0, p.y));
    // Crisp below, and lost in its own light above.
    float w = lerp(0.008, 0.62, smoothstep(-0.30, 0.65, up));
    float m = 1 - smoothstep(0.50 - w * 0.35, 0.50 + w, length(p - c));
    float3 fire = ramp(up * 0.92 + 0.42, float3(0.05, 0.012, 0.03), float3(0.62, 0.16, 0.05), float3(1.0, 0.56, 0.26), float3(0.96, 0.52, 0.66));
    return lerp(sky, fire, m);
}
float3 capsules(float2 p, float t) {
    float3 v = float3(0.008, 0.008, 0.014);
    for (int i = 0; i < 7; i++) {
        float2 q = p - float2(0.10 * sin(t * 0.7 + i * 0.8), 0.78 - i * 0.26);
        float d = pill(q, 0.62, 0.235);
        float3 tint = ramp(i / 6.0, float3(0.45, 0.78, 1.0), float3(0.66, 0.62, 1.0), float3(1.0, 0.60, 0.86), float3(1.0, 0.72, 0.52));
        float in_ = smoothstep(0.004, -0.004, d);
        v += tint * in_ * (0.05 + 0.40 * exp(-q.x * q.x * 5.5) * smoothstep(-0.24, 0.24, q.y));
        v += tint * exp(-pow(d / 0.007, 2)) * (0.22 + 0.45 * smoothstep(-0.2, 0.24, q.y));
    }
    return v;
}
float3 oil(float2 p, float t) {
    float2 q = p * 0.75 + float2(0, t * 0.03);
    float2 u = q + (float2(flows(q * 1.1 + 3, 3), flows(q * 1.1 + 13 - t * 0.06, 3)) - 0.5) * 3.0;
    u += (float2(flows(u * 1.4 + 5, 2), flows(u * 1.4 + 23, 2)) - 0.5) * 1.3;
    float n = flows(u, 3), m = flows(u * 1.6 + 40, 3);
    float3 c = 0.5 + 0.5 * cos(2 * PI * (n * 2.6 + float3(0.02, 0.36, 0.62)));
    c = lerp(c, c * float3(1.0, 0.45, 1.15), 0.55);
    float film = smoothstep(0.42, 0.66, m) * (0.55 + 0.55 * smoothstep(0.2, 0.9, abs(frac(n * 9) - 0.5) * 2));
    return c * film + float3(0.018, 0.012, 0.04);
}
float3 moons(float2 p, float t) {
    float3 v = float3(0.006, 0.006, 0.012);
    for (int i = 0; i < 2; i++) {
        float s = i == 0 ? 1 : -1;
        float2 q = (p - float2(0, 0.41 * s)) * s;
        q.x += 0.05 * sin(t * 0.6);
        float d = length(q) - 0.385;
        // Its light is dragged away to one side, blue first.
        for (int k = 0; k < 3; k++) {
            float2 o = q - float2(0, 0.035 * (k - 1));
            float away_ = max(o.x, 0);
            float edge = smoothstep(0.42 + away_ * 0.10, 0.10, length(float2(min(o.x, 0), o.y - 0.03)));
            v[k] += edge * step(0, q.y + 0.0) * exp(-away_ * lerp(2.9, 1.25, k * 0.5)) * float3(0.50, 0.48, 0.85)[k] * smoothstep(-0.36, 0.2, q.x);
        }
        float3 skin = ramp(q.x * 1.1 + 0.52 + q.y * 0.25, float3(0.32, 0.55, 0.95), float3(0.88, 0.93, 1.0), float3(1.0, 0.86, 0.74), float3(0.92, 0.50, 0.42));
        v = lerp(v, skin * (0.62 + 0.45 * smoothstep(0.38, -0.2, q.y)), smoothstep(0.006, -0.006, d));
    }
    return v;
}
float3 echo_(float2 p, float t) {
    float3 v = lerp(float3(0.05, 0.03, 0.015), float3(0.10, 0.02, 0.10), saturate(p.x * 0.3 + 0.5));
    for (int i = 0; i < 9; i++) {
        float k = i / 8.0;
        float x = -0.98 + i * 0.245 + 0.02 * sin(t * 1.3 - i * 0.7);
        float tall = lerp(0.30, 0.50, sin(k * PI)) * lerp(1.0, 0.62, k * k) * (0.92 + 0.10 * sin(t * 1.6 - i * 0.9));
        float wide = lerp(0.24, 0.028, pow(k, 0.7));
        float2 q = (p - float2(x, 0)) / float2(wide, tall);
        float d = length(q);
        float3 c = ramp(k * 1.05, float3(1.0, 0.42, 0.30), float3(1.0, 0.34, 0.70), float3(0.60, 0.36, 1.0), float3(0.18, 0.22, 0.95));
        float lit = smoothstep(1.06, 0.80, d) * (0.45 + 0.55 * smoothstep(-0.9, 0.9, q.x));
        v = lerp(v, c, lit * 0.92) + c * exp(-max(d - 1, 0) * 3.6) * 0.09;
    }
    return v;
}
float3 hoop(float2 p, float t) {
    float3 v = lerp(float3(0.05, 0.012, 0.03), float3(0.015, 0.01, 0.03), length(p) * 0.7);
    p = spin(p, 0.12 * sin(t * 0.4));
    for (int i = 0; i < 26; i++) {
        float k = i / 25.0;
        float2 q = (p - float2(0.05 * sin(t * 0.9 + k * 3), lerp(-0.36, 0.36, k))) / float2(0.72, 0.42);
        float d = abs(length(q) - 1) * 0.5;
        float3 c = ramp(k, float3(1.0, 0.86, 0.16), float3(1.0, 0.58, 0.06), float3(1.0, 0.26, 0.10), float3(0.86, 0.06, 0.16));
        v = lerp(v, c * (0.80 + 0.25 * q.y), smoothstep(0.036, 0.028, d));
    }
    return v;
}
float3 lamp(float2 p, float t) {
    float3 v = float3(0.045, 0.045, 0.062);
    for (int i = 0; i < 13; i++) {
        // Sheets of light, each a little wider and lower than the one before it.
        float k = i / 12.0;
        float top = 0.86, low = lerp(-0.34, -0.80, k);
        float y = saturate((top - p.y) / (top - low));
        float half_ = lerp(0.09, lerp(1.05, 0.52, k) + 0.03 * sin(t + k * 4), y);
        float in_ = smoothstep(half_ + 0.006, half_ - 0.006, abs(p.x)) * step(p.y, top) * step(low, p.y);
        float3 c = y < 0.5 ? ramp(y * 2, float3(0.80, 1.0, 1.0), float3(0.15, 0.55, 1.0), float3(0.20, 0.10, 0.62), float3(0.42, 0.10, 0.50))
                           : ramp(y * 2 - 1, float3(0.42, 0.10, 0.50), float3(0.95, 0.16, 0.22), float3(1.0, 0.62, 0.20), float3(1.0, 0.92, 0.62));
        v = lerp(v, c, in_ * lerp(0.34, 0.12, k));
    }
    return v + float3(1.0, 0.25, 0.12) * blob(p, float2(0, -0.62), 1.6) * 0.10;
}
float3 well(float2 p, float t) {
    float2 q = float2(p.x, (p.y + 0.18) * 2.1);
    float r = length(q);
    float drop = sin(r * 7.5 - t * 1.4) * exp(-r * 0.75);
    float fine = 0.5 + 0.5 * sin((r + drop * 0.10) * 95 + p.y * 22);
    float3 c = ramp(0.5 + drop * 0.62 + (p.y + 0.2) * 0.30, float3(1.0, 0.64, 0.80), float3(0.72, 0.42, 0.96), float3(0.24, 0.20, 0.90), float3(0.04, 0.03, 0.30));
    return c * lerp(0.42, 1.05, smoothstep(0.25, 0.75, fine)) * lerp(1, 0.35, smoothstep(0.9, 2.2, r));
}
float3 relief(float2 p, float t) {
    float2 q = p * 0.85 + 3;
    q += (float2(flows(q * 0.8 + t * 0.05, 2), flows(q * 0.8 + 9, 2)) - 0.5) * 1.3;
    float h = flows(q, 3);
    float l = abs(frac(h * 17 - t * 0.12) - 0.5) * 2;
    float3 c = ramp((h - 0.25) * 1.9, float3(0.05, 0.22, 0.30), float3(0.62, 0.06, 0.16), float3(1.0, 0.30, 0.34), float3(1.0, 0.80, 0.80));
    float keep = smoothstep(0.32, 0.55, flows(q * 0.6 + 20, 2));
    return float3(0.02, 0.035, 0.05) + c * smoothstep(0.62, 0.94, l) * lerp(0.16, 1.0, keep) + c * 0.10 * keep;
}
float3 prisms(float2 p, float t) {
    const float W = 0.60;
    float2 q = spin(p, 0.0);
    float n = floor(q.x / W + 0.5);
    q.x -= n * W;
    float shift = frac(n * 0.5) > 0.25 ? 0.80 : 0.0;
    q.y += shift + t * 0.05 * (frac(n * 0.5) > 0.25 ? 1 : -1);
    q.y -= round(q.y / 1.6) * 1.6;
    float d = pill(q.yx, 0.50, 0.275);
    float in_ = smoothstep(0.004, -0.004, d);
    float depth = saturate(-d / 0.275);
    float3 v = ramp(depth * 0.85 + 0.25 * sin(q.y * 2.4 + n), float3(0.10, 0.12, 0.75), float3(0.05, 0.05, 0.48), float3(0.02, 0.02, 0.18), float3(0.03, 0.02, 0.12)) * in_;
    float side = q.x * (frac(n * 0.5) > 0.25 ? 1 : -1);
    v += prism(saturate(depth * 2.5)) * in_ * smoothstep(-0.02, 0.26, side) * 0.85;
    v += float3(0.55, 0.60, 1.0) * exp(-pow(d / 0.010, 2)) * 0.35;
    return v + float3(0.006, 0.004, 0.02);
}
float3 aura(float2 p, float t) {
    float r = length(p * float2(0.86, 1)) + (flows(p * 1.1 + t * 0.10, 2) - 0.5) * 0.22;
    float3 v = ramp(r * 0.72, float3(1.0, 0.80, 0.42), float3(1.0, 0.30, 0.30), float3(0.62, 0.10, 0.62), float3(0.06, 0.06, 0.34));
    v = lerp(v, float3(0.02, 0.02, 0.09), smoothstep(1.15, 2.0, r));
    // A dark sun in the middle of it.
    float hole_ = smoothstep(0.24, 0.34, r);
    return lerp(float3(0.03, 0.01, 0.05), v, hole_);
}

float3 scene(int which, float2 p, float t) {
    [branch] switch (which) {
    case 1: return haze(p, t);
    case 2: return planet(p, t);
    case 3: return hole(p, t);
    case 4: return dunes(p, t);
    case 5: return sunset(p, t);
    case 6: return nebula(p, t);
    case 7: return tunnel(p, t);
    case 8: return aurora(p, t);
    case 9: return city(p, t);
    case 10: return ocean(p, t);
    case 11: return bloom(p, t);
    case 12: return eclipse(p, t);
    case 13: return smoke(p, t);
    case 15: return mist(p, t);
    case 16: return orbs(p, t);
    case 17: return spectrum(p, t);
    case 18: return tubes(p, t);
    case 19: return ribbons(p, t);
    case 20: return ember(p, t);
    case 21: return capsules(p, t);
    case 22: return oil(p, t);
    case 23: return moons(p, t);
    case 24: return echo_(p, t);
    case 25: return hoop(p, t);
    case 26: return lamp(p, t);
    case 27: return well(p, t);
    case 28: return relief(p, t);
    case 29: return prisms(p, t);
    case 30: return aura(p, t);
    default: return peaks(p, t);
    }
}

// ---- the music on its way over the picture ----

// How far a wave sticks out here, 0 to 1. There is one peak at each whole `u`.
float peak(int form, float u) {
    if (form == 2) return 0.5 + 0.5 * cos(u * 2 * PI);
    if (form == 4) {
        // As many as there are, and then the same again, so that a ring closes.
        float n = front.y * 2, i = floor(u * 2);
        return lerp(hash(float2(i - n * floor(i / n), 7)), hash(float2(i + 1 - n * floor((i + 1) / n), 7)), frac(u * 2));
    }
    return pow(abs(frac(u) * 2 - 1), form == 1 ? 1.7 : 1);
}
// How far a point is from where the waves set out, in heights of the screen, and which way they go. Where a peak is, they get
// farther in the same time.
float away(float2 p, float aspect, out float2 dir) {
    int from = (int)origin.x, form = (int)front.x;
    if (from > 0) {
        dir = from == 1 ? float2(1, 0) : from == 2 ? float2(-1, 0) : from == 3 ? float2(0, 1) : float2(0, -1);
        float d = (dot(p, dir) + (from < 3 ? aspect : 1)) * 0.5;
        if (form == 0) return d;
        float u = ((from < 3 ? p.y : p.x) * 0.5 + front.w + crest.x * d) * front.y * 0.5;
        return max(d - front.z * 0.3 * peak(form, u), 0);
    }
    float2 q = p - float2(origin.y * aspect, origin.z);
    float r = length(q) * 0.5;
    dir = q / max(r * 2, 1e-4);
    if (form == 0) return r;
    float u = (atan2(q.x, q.y) / (2 * PI) + front.w + crest.x * r * 0.5) * front.y;
    if (form == 3) return r * lerp(1, cos((frac(u) - 0.5) * 2 * PI / front.y), front.z);
    return r / (1 + front.z * 1.6 * peak(form, u));
}
float4 back(float steps) {
    return past.SampleLevel(smooth_, float2((steps + 0.5 + origin.w) / PAST, 0.5), 0) * step(steps, PAST - 1);
}
// How much the outline matters. A swell as long as the music is loud has none that could be seen, so one with peaks is thinner.
float edged() {
    return lerp(front.x > 0 ? 0.75 : 0, 1, crest.y);
}
// What was heard when the wave that is here now set out.
float4 passing(float d) {
    float s = d * wave.z, w = 0.5 + wave.y * 9, k = 1;
    float4 most = 0;
    for (int i = 0; i < (int)crest.z && s >= 0; i++) {
        float4 now = back(s), e = (now * 2 + back(s + w) + back(max(s - w, 0))) * 0.25;
        // A line is where it has just become louder.
        if (edged() > 0) e = lerp(e, saturate((now - back(s + 3 + wave.y * 5)) * 2), edged());
        most = max(most, e * k);
        k *= 0.8;
        s -= crest.w * wave.z;
    }
    return most;
}

float loudness(float k) {
    if (bars2.y > 0.5) k = abs(k * 2 - 1);
    return loud.SampleLevel(smooth_, float2((saturate(k) * (BARS - 1) + 0.5) / BARS, 0.5), 0) * bars.z;
}
float bar(float2 at) {
    // `at.x` runs along the edge, `at.y` away from it, both 0 to 1.
    if (at.y < 0) return 0;
    int style = (int)bars2.z;
    float n = bars.y;
    float x = at.x * n;
    float h = loudness(style == 2 || style == 3 ? at.x : (floor(x) + 0.5) / n);
    if (style == 3) {
        // Between its neighbours, so that a steep line has no holes.
        float a = loudness(at.x - 1.5 / grid.x), b = loudness(at.x + 1.5 / grid.x), thick = max(1.2 / grid.y, 0.004);
        return step(min(a, b) - thick, at.y) * step(at.y, max(a, b) + thick) * step(0.001, h);
    }
    float f = abs(frac(x) - 0.5) * 2 / max(1 - bars.w, 0.01), fade = lerp(1.0, 0.55, at.y / max(h, 1e-4));
    if (style == 1) return step(at.y, h * (1 - f)) * fade;
    if (style == 2) return step(at.y, h) * fade;
    if (style == 4) {
        float each = max(4 / grid.y, 0.022), i = floor(at.y / each);
        return step(f, 1) * step((i + 0.5) * each, h) * step(frac(at.y / each), 0.7);
    }
    return step(f, 1) * step(at.y, h) * fade;
}

float4 light(float4 at : SV_Position) : SV_Target {
    float2 uv = at.xy / grid.xy;
    float aspect = grid.x / grid.y;
    float2 p = float2((uv.x * 2 - 1) * aspect, 1 - uv.y * 2);
    float2 dir;
    float d = away(p, aspect, dir);
    float4 w = passing(d) * exp(-d * (1 - wave.w) * 2.2);
    float far = lerp(0.30, 1, smoothstep(0, 0.2, d));

    float2 q = p;
    if (water.x > 0) {
        // Without sound there is no swell, unless it may drift.
        float swell = water.x * 0.10 * (w.x * 0.9 + w.y * 0.4 + water.w);
        float len = lerp(16, 3, water.y);
        q += swell * float2(sin(p.y * len + water.z * 3.1 + sin(p.x * len * 0.6 + water.z)), cos(p.x * len * 0.9 - water.z * 2.6 + sin(p.y * len * 0.5 - water.z * 1.3)));
    }
    q -= dir * barsInk.w * far * (w.x * 0.75 + w.y * 0.35) * 0.22;
    float zoom = place.x * (1 + pulse.z * 0.22 * heard.x);
    float3 col;
    float v;
    if (source.z > 0.5) {
        q = (q - float2(place.y * aspect, place.z)) / zoom;
        col = scene((int)source.z, q, extra.y);
    } else {
        // Fill the screen or show all of the picture.
        float pa = source.x / max(source.y, 1);
        float2 size = (pa > aspect) == (place.w < 0.5) ? float2(pa, 1) : float2(aspect, aspect / pa);
        size *= zoom;
        float2 slack = abs(size - float2(aspect, 1));
        float2 c = float2(place.y, place.z) * (slack + (1 - step(1e-3, slack)) * 0.5);
        float2 s = (q - c) / size * float2(0.5, -0.5) + 0.5;
        // Read as coarse as a cell is, or fine lines would flicker.
        float lod = log2(max(source.y / (size.y * grid.y), 1)) + source.w * 5;
        float4 px = pic.SampleLevel(smooth_, s, lod);
        float2 in_ = step(0, s) * step(s, 1);
        float3 ground = extra.w > 0.5 ? 1 : 0;
        col = lerp(ground, px.rgb + ground * (1 - px.a), in_.x * in_.y);
    }
    if (extra.w > 0.5) col = 1 - saturate(col);
    col = pow(saturate((saturate(col) - 0.5) * tone.y + 0.5 + tone.x), tone.z);
    v = dot(col, float3(0.299, 0.587, 0.114));
    col = lerp(v, col, tone.w);

    float shine = 1;
    float before = v, own = 0, ownBar = 0;
    if (wave.x > 0) {
        float hit = w.x * 0.75 + w.y * 0.35;
        own = saturate(hit * 1.5 * far) * tint.w;
        // A crest makes room for more dots, and what follows it takes some away. Around an outline all of it becomes darker,
        // or nobody would see one on a light picture.
        float dip = back(d * wave.z + 9).x * exp(-d * (1 - wave.w) * 2.2) * (1 - edged());
        dip += saturate(heard.w * 1.6) * edged() * saturate(1 - hit * 2) * 2;
        v += wave.x * far * (hit * (0.16 + 0.24 * edged() + 0.62 * v) - dip * 0.20 * v);
    }
    v += pulse.x * heard.x * smoothstep(0.25, 0.9, v) * 0.55;
    if (pulse.y > 0) {
        float2 c = floor(at.xy);
        float when = floor(extra.z * 14 + hash(c) * 14);
        float r = hash(c + when * 1.7);
        // Fewer of them where it is dark, or a black sky would fill with snow.
        float some = pulse.y * w.z * 0.16 * lerp(0.25, 1, saturate(v * 4));
        v = r < some ? 1 : (r > 1 - some * 0.8 ? v * 0.2 : v);
    }
    float edge = length(uv - 0.5) * 1.414;
    v *= 1 - extra.x * smoothstep(0.35, 1.05, edge);
    shine = v / max(before, 0.02);
    col = before > 0.02 ? col * shine : v;
    col = lerp(col, tint.rgb * max(saturate(v), own * 0.6), own);

    if (bars2.x > 0) {
        int e = (int)bars.x;
        float b = 0;
        if (e == 0 || e == 4) b = bar(float2(uv.x, 1 - uv.y));
        if (e == 1 || e == 4) b = max(b, bar(float2(uv.x, uv.y)));
        if (e == 2) b = bar(float2(1 - uv.y, uv.x));
        if (e == 3) b = bar(float2(1 - uv.y, 1 - uv.x));
        if (e == 5) {
            float2 c = p - float2(ring.y * aspect, ring.z);
            b = bar(float2(frac(atan2(c.x, c.y) / (2 * PI) + 0.5 + ring.w), length(c) * 0.5 - ring.x));
        }
        float3 top = bars2.w > 0.5 ? barsInk.rgb : ink[max((int)paint.z - 1, 0)].rgb;
        col = lerp(col, top, b * bars2.x);
        ownBar = b * bars2.x * bars2.w;
        v = lerp(v, max(v, 0.55 + 0.45 * b), b > 0 ? bars2.x : 0);
    }
    // With a palette the colour comes from the light alone, so there is room to say what has one of its own.
    return float4(paint.x > 0.5 ? saturate(col) : float3(own, ownBar, 0), saturate(v));
}

// ---- dots ----

float bayer(uint2 c, int n) {
    // The bits of x ^ y and y, turned around and shuffled.
    uint v = 0, x = c.x ^ c.y, y = c.y;
    for (int i = 0; i < n; i++) v |= (((x >> i) & 1) << (2 * (n - 1 - i) + 1)) | (((y >> i) & 1) << (2 * (n - 1 - i)));
    return (v + 0.5) / (float)(1u << (2 * n));
}
static const float CLUSTER[16] = { 12, 5, 6, 13, 4, 0, 1, 7, 11, 3, 2, 8, 15, 10, 9, 14 };

float threshold(int2 c, int pattern) {
    if (pattern == 0) return bayer(c, 2);
    if (pattern == 1) return bayer(c, 1);
    if (pattern == 2) return bayer(c, 3);
    if (pattern == 3) return blue.Load(int3(c & 63, 0)) * 0.996 + 0.002;
    if (pattern == 4) return (CLUSTER[(c.y & 3) * 4 + (c.x & 3)] + 0.5) / 16;
    if (pattern == 5) return ((uint)(c.y & 3) + 0.5) / 4 * 0.94 + bayer(c, 1) * 0.06;
    return hash(c + 0.5) * 0.996 + 0.002;
}
// 1 inside of a dot, with a soft rim a pixel wide.
float inside(float2 f, int shape, float size) {
    float px = 2 / grid.z;
    float2 a = abs(f);
    float d = shape == 1 ? length(f) : shape == 2 ? a.x + a.y : shape == 3 ? max(min(a.x, a.y) * 3, max(a.x, a.y)) : max(a.x, a.y);
    if (grid.z < 3 || (shape == 0 && size >= 1)) return 1;
    return saturate((size - d) / px + 0.5);
}
float3 colour(float i) {
    return ink[clamp((int)i, 0, (int)paint.z - 1)].rgb;
}

// The colour of a dot, which may belong to a wave or to the equaliser.
float3 inked(float i, float4 cell, int2 c) {
    if (paint.x > 0.5 || i < 1) return colour(i);
    float t = bayer(c.yx + 1, 2);
    if (cell.g <= t && cell.r <= t) return colour(i);
    return lerp(colour(0), cell.g > t ? barsInk.rgb : tint.rgb, lerp(0.4, 1, i / (paint.z - 1)));
}

float4 dots(float4 at : SV_Position) : SV_Target {
    int2 c = (int2)floor(at.xy / grid.z);
    float2 f = frac(at.xy / grid.z) * 2 - 1;
    float4 cell = cells.Load(int3(c, 0));
    float n = paint.z - 1;
    float size = 1 - dot0.w;
    int shape = (int)dot0.x, pattern = (int)dot0.y;
    float3 ground = colour(0), out_;
    if (shape == 4) {
        float i = floor(saturate(cell.a) * (pulse.w - 0.001));
        float g = glyphs.SampleLevel(smooth_, float2((i + (f.x * 0.5 + 0.5)) / pulse.w, f.y * 0.5 + 0.5), 0);
        float3 on = paint.x > 0.5 ? cell.rgb / max(max(cell.r, max(cell.g, cell.b)), 0.05) * saturate(cell.a * 1.4 + 0.1) : inked(max(ceil(cell.a * n), 1), cell, c);
        out_ = lerp(ground, on, g);
    } else if (pattern == 7) {
        // Newspapers print dots of one colour in many sizes.
        float s = saturate(cell.a) * n, i = min(floor(s), n - 1);
        float3 lo = inked(i, cell, c), hi = inked(i + 1, cell, c);
        if (paint.x > 0.5) {
            lo = ground;
            hi = cell.rgb / max(cell.a, 0.05) * lerp(0.5, 1, cell.a);
            s = cell.a;
            i = 0;
        }
        out_ = lerp(lo, saturate(hi), inside(f, shape, sqrt(saturate(s - i)) * (shape == 1 || shape == 2 ? 1.28 : 1.02) * size) * step(0.004, s - i));
    } else {
        float t = lerp(0.5, threshold(c, pattern), dot0.z);
        if (paint.x > 0.5) {
            float k = paint.y - 1;
            // What is almost black is black, or a dark ground would be full of grey dots.
            out_ = floor(saturate((cell.rgb - 0.035) / 0.965) * k + t) / k;
        } else {
            out_ = inked(min(floor(saturate(cell.a) * n + t), n), cell, c);
        }
        out_ = lerp(ground, out_, inside(f, shape, size));
    }
    if (paint.w > 0) {
        float2 uv = at.xy / (grid.xy * grid.z);
        float3 g = 0;
        for (int m = 2; m < 6; m++) {
            float4 s = cells.SampleLevel(smooth_, uv, m);
            g += (paint.x > 0.5 ? s.rgb : colour(n)) * s.a * s.a;
        }
        out_ += g * paint.w * 0.16 * (1 - out_ * 0.6);
    }
    return float4(saturate(out_), 1);
}
