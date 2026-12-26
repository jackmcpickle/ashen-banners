// Shading shared by both hosts: Metal compiles this text at start-up and soft_host.c compiles it
// as C. So: no preprocessor lines, no C++-only syntax, vectors built with V2/V3/V4 only.
SHADE_SRC(

FN float hash21(float2 p) {
    float3 q = fract(V3(p.x, p.y, p.x) * 0.1031f);
    q = q + dot(q, V3(q.y, q.z, q.x) + 33.33f);
    return fract((q.x + q.y) * q.z);
}

FN float vnoise(float2 p) {
    float2 i = floor(p);
    float2 f = p - i;
    float2 u = f * f * (3.0f - 2.0f * f);
    float a = hash21(i);
    float b = hash21(i + V2(1.0f, 0.0f));
    float c = hash21(i + V2(0.0f, 1.0f));
    float d = hash21(i + V2(1.0f, 1.0f));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

FN float vnoise3(float3 p) {
    float k = floor(p.y);
    float t = p.y - k;
    float2 q = V2(p.x + k * 17.3f, p.z - k * 9.7f);
    return mix(vnoise(q), vnoise(q + V2(17.3f, -9.7f)), t * t * (3.0f - 2.0f * t));
}

// The order of a pixel in a 4 by 4 screen-door pattern, in 0..1.
FN float bayer2(float2 p) {
    float2 a = floor(p);
    return fract(a.x * 0.5f + a.y * a.y * 0.75f);
}
FN float screen_door(float2 px) { return bayer2(px * 0.5f) * 0.25f + bayer2(px) + 0.03125f; }

// What a vertex is made of. Its mat value is the surface, plus 20 when its colour is painted rather
// than tinted by the instance: 1 glow, 3 cloth, 4 skin, 5 metal, 6 stone, 7 wood, 8 leaf, 9 ground,
// 10 flag, 11 plain, 12 roof. The older 0 (tinted) and 2 (painted) name no surface, so the guess that
// scene/frame.blood makes for the whole mesh stands in; 0 is no guess.
FN bool is_painted(float mat) { return mat > 19.5f || (mat > 1.5f && mat < 2.5f); }
FN int surface_of(float mat, float guess, float3 color) {
    int m = (int)(mat + 0.5f);
    int g = (int)(guess + 0.5f);
    if (m >= 20) { return m - 20; }
    if (m != 0 && m != 2) { return m; }
    if (g == 0) { return 11; }
    if (m == 0) { return g; }
    // Painted parts of plants and banners are trunks and poles; red and brown paint is timber.
    bool timber = color.x > color.z * 2.0f && color.y < 0.2f;
    if (g == 8 || g == 10 || (timber && (g == 5 || g == 6 || g == 12))) { return 7; }
    return g == 12 ? 6 : g;
}

// Wind. `q` is the place in the model, in metres from its root, and `p` the place in the world.
FN float3 sway(int kind, float3 q, float3 p, float time) {
    if (kind == 8) {
        float a = sin(time * 1.3f + p.x * 0.35f + p.z * 0.28f) + 0.4f * sin(time * 3.1f + p.x * 1.3f - p.z * 0.9f);
        return V3(a, 0.0f, a * 0.6f) * (0.016f * clamp(q.y, 0.0f, 6.0f));
    }
    if (kind == 10) {
        float a = sin(time * 3.4f + p.y * 2.1f + (p.x + p.z) * 1.7f);
        return V3(a, 0.0f, a) * 0.045f;
    }
    return V3(0.0f, 0.0f, 0.0f);
}

typedef struct {
    float3 albedo;
    float wrap, gloss, shine, mirror, through, sheen;
} Look;

FN float brightness(float3 c) { return dot(c, V3(0.2126f, 0.7152f, 0.0722f)); }

// Detail comes from the place in the model (`q`), so that it doesn't swim when a body moves, and
// fades with distance (`near` runs from 1 to 0) before it can shimmer.
FN Look look_of(int kind, float3 albedo, float3 n, float3 q, float3 p, float near) {
    Look k;
    k.albedo = albedo;
    k.wrap = 0.22f;
    k.gloss = 28.0f;
    k.shine = 0.10f;
    k.mirror = 0.0f;
    k.through = 0.0f;
    k.sheen = 0.25f;
    if (kind == 3 || kind == 10) {
        float weave = sin(q.y * 190.0f) * sin((q.x + q.z) * 190.0f) * clamp(near * 3.0f - 2.0f, 0.0f, 1.0f);
        k.albedo = albedo * (0.90f + 0.20f * vnoise3(q * 5.0f) + 0.10f * weave);
        k.wrap = 0.35f;
        k.shine = 0.02f;
        k.sheen = 0.60f;
        k.through = kind == 10 ? 0.45f : 0.0f;
    }
    else if (kind == 4) {
        k.wrap = 0.45f;
        k.gloss = 14.0f;
        k.shine = 0.08f;
    }
    else if (kind == 5) {
        k.albedo = albedo * (0.86f + 0.24f * vnoise3(q * 9.0f));
        k.wrap = 0.08f;
        k.gloss = 60.0f;
        k.shine = 1.4f;
        k.mirror = 0.75f;
    }
    else if (kind == 6) {
        float mottle = vnoise3(q * 1.7f) * 0.6f + vnoise3(q * 6.5f) * 0.4f;
        float pit = smoothstep(0.62f, 0.80f, vnoise3(q * 14.0f)) * near;
        k.albedo = albedo * (0.72f + 0.56f * mottle - 0.16f * pit);
        k.shine = 0.05f;
    }
    else if (kind == 7) {
        float grain = vnoise(V2((q.x + q.z) * 22.0f, q.y * 1.6f)) * near + 0.5f * (1.0f - near);
        k.albedo = albedo * (0.80f + 0.40f * grain);
        k.gloss = 22.0f;
        k.shine = 0.14f;
    }
    else if (kind == 8) {
        // Clumps of leaves: light tips over dark gaps.
        float big = vnoise3(q * 2.1f);
        float small = vnoise3(q * 7.5f + p * 0.7f);
        float clump = big * 0.45f + small * 0.55f * near + 0.275f * (1.0f - near);
        k.albedo = albedo * (0.55f + 0.90f * smoothstep(0.20f, 0.80f, clump));
        k.albedo = k.albedo * mix(V3(0.92f, 1.0f, 1.06f), V3(1.14f, 1.04f, 0.78f), clump);
        k.wrap = 0.40f;
        k.shine = 0.03f;
        k.through = 0.55f;
        k.sheen = 0.15f;
    }
    else if (kind == 9) {
        float steep = smoothstep(0.86f, 0.62f, n.y);
        float2 g = V2(p.x, p.z);
        float broad = vnoise(g * 0.45f);
        float fine = vnoise(g * 3.1f) * 0.55f + vnoise(g * 11.0f) * 0.45f * near + 0.225f * (1.0f - near);
        // Grass grows in tufts; bare earth is even, with the odd pebble.
        float green = smoothstep(1.00f, 1.25f, albedo.y / max(albedo.x, 0.001f));
        float tuft = smoothstep(0.30f, 0.75f, fine);
        float3 grass = albedo * (0.68f + 0.50f * tuft + 0.24f * broad) * mix(V3(0.90f, 1.0f, 1.0f), V3(1.14f, 1.05f, 0.82f), tuft * broad);
        float pebble = smoothstep(0.76f, 0.86f, vnoise(g * 6.3f + 40.0f)) * near;
        float3 earth = albedo * (0.86f + 0.18f * broad + 0.16f * fine + 0.22f * pebble);
        // Cliffs show beds of rock, warped a little, with dark seams between them.
        float bend = vnoise3(p * 0.35f) * 2.2f + vnoise3(p * 1.3f) * 0.5f;
        float bed = p.y * 1.15f + bend;
        float layer = hash21(V2(floor(bed), 7.0f));
        float seam = smoothstep(0.0f, 0.12f, fract(bed)) * smoothstep(1.0f, 0.93f, fract(bed));
        float chips = vnoise3(p * V3(2.6f, 1.1f, 2.6f));
        float3 rock = albedo * (0.66f + 0.34f * layer + 0.36f * chips) * mix(0.62f, 1.0f, seam);
        k.albedo = mix(mix(earth, grass, green), rock, steep);
        k.shine = 0.03f;
        k.sheen = 0.10f;
    }
    else if (kind == 12) {
        // Courses run round the roof by height, and ribs run up it.
        float side = dot(p, normalize(V3(n.z, 0.0f, 0.0f - n.x) + V3(0.0001f, 0.0f, 0.0f)));
        float course = fract(q.y * 5.5f);
        float rib = fabs(fract(side * 2.6f) - 0.5f) * 2.0f;
        float tile = mix(0.80f, 0.62f + 0.34f * smoothstep(0.0f, 0.35f, course) + 0.22f * smoothstep(0.1f, 0.9f, rib), near);
        k.albedo = albedo * tile * (0.92f + 0.22f * vnoise3(q * 1.9f));
        k.gloss = 40.0f;
        k.shine = 0.35f;
        k.mirror = 0.12f;
    }
    return k;
}

// The light a whole picture shares.
typedef struct {
    float3 eye, sun, sun_color, sky, ground;
    float4 fog;
    float time;
} Air;

FN float3 tonemap(float3 c) {
    c = c * 1.05f;
    float3 r = (c * (2.51f * c + 0.03f)) / (c * (2.43f * c + 0.59f) + 0.14f);
    return clamp(r, 0.0f, 1.0f);
}

FN float3 add_fog(float3 c, float3 p, Air air) {
    float3 d = p - air.eye;
    float l = length(d);
    float3 v = d / max(l, 0.001f);
    float low = exp(-max(p.y, 0.0f) * 0.10f);
    float f = 1.0f - exp(-l * air.fog.w * (0.45f + 0.75f * low));
    float glow = pow(max(dot(v, air.sun), 0.0f), 8.0f);
    return mix(c, air.fog.xyz + air.sun_color * glow * 0.28f, f);
}

FN float3 shade_surface(int kind, float3 albedo, float3 n, float3 q, float3 p, float glow, float flash, float shadow, Air air) {
    float far = length(air.eye - p);
    float3 v = (air.eye - p) / max(far, 0.001f);
    Look k = look_of(kind, albedo, n, q, p, smoothstep(55.0f, 12.0f, far));
    float ndl = dot(n, air.sun);
    float wrap = clamp((ndl + k.wrap) / (1.0f + k.wrap), 0.0f, 1.0f);
    float lit = wrap * mix(1.0f, shadow, clamp(ndl * 6.0f + 0.6f, 0.0f, 1.0f));
    float3 amb = mix(air.ground, air.sky, n.y * 0.5f + 0.5f);
    float3 light = air.sun_color * lit;
    // Skin lets a little red through where the light turns away.
    if (kind == 4) { light = light * mix(V3(1.25f, 0.85f, 0.75f), V3(1.0f, 1.0f, 1.0f), clamp(ndl * 2.0f, 0.0f, 1.0f)); }
    float3 c = k.albedo * (light + amb) * (1.0f - 0.6f * k.mirror);
    // Leaves and flags glow when the sun is behind them.
    c = c + k.albedo * V3(1.15f, 1.05f, 0.55f) * air.sun_color * (k.through * clamp(0.0f - ndl + 0.15f, 0.0f, 1.0f) * mix(0.35f, 1.0f, pow(max(0.0f - dot(v, air.sun), 0.0f), 3.0f)) * shadow);
    float nv = max(dot(n, v), 0.0f);
    float spec = pow(max(dot(n, normalize(air.sun + v)), 0.0f), k.gloss) * lit;
    c = c + mix(V3(1.0f, 1.0f, 1.0f), albedo * 1.8f, k.mirror) * air.sun_color * (spec * k.shine);
    float3 r = n * (2.0f * dot(n, v)) - v;
    c = c + albedo * mix(air.ground * 1.5f, air.sky * 3.0f, smoothstep(-0.25f, 0.45f, r.y)) * k.mirror;
    c = c + air.sky * (pow(1.0f - nv, 3.5f) * k.sheen);
    if (kind == 1) { c = albedo * 2.1f; }
    c = c + albedo * glow;
    c = mix(c, V3(1.9f, 1.7f, 1.4f), clamp(flash, 0.0f, 1.0f) * 0.65f);
    return tonemap(add_fog(c, p, air));
}

FN float4 shade_water(float3 p, float shadow, Air air) {
    float2 q = V2(p.x, p.z);
    float2 a = q * 0.55f + V2(air.time * 0.35f, air.time * -0.22f);
    float2 b = q * 1.35f + V2(air.time * -0.45f, air.time * 0.40f);
    float e = 0.15f;
    float h0 = vnoise(a) + 0.45f * vnoise(b);
    float hx = vnoise(a + V2(e, 0.0f)) + 0.45f * vnoise(b + V2(e, 0.0f));
    float hz = vnoise(a + V2(0.0f, e)) + 0.45f * vnoise(b + V2(0.0f, e));
    float3 n = normalize(V3((h0 - hx) * 1.6f, 1.0f, (h0 - hz) * 1.6f));
    float3 v = normalize(air.eye - p);
    float fres = 0.05f + 0.75f * pow(1.0f - max(dot(n, v), 0.0f), 4.0f);
    float3 deep = V3(0.020f, 0.115f, 0.125f) * (0.7f + 0.6f * shadow);
    float3 c = mix(deep, air.sky * 1.35f, fres);
    float s = pow(max(dot(n, normalize(air.sun + v)), 0.0f), 160.0f);
    c = c + air.sun_color * s * 1.6f * shadow;
    float foam = smoothstep(1.02f, 1.22f, h0);
    c = c + V3(0.35f, 0.42f, 0.40f) * foam * (0.3f + 0.5f * shadow);
    return V4(tonemap(add_fog(c, p, air)), 0.80f + 0.18f * fres);
}

FN float ring_band(float r, float at, float w) { return smoothstep(w, 0.0f, fabs(r - at)); }

// Effects return premultiplied colour, so a small alpha means light is added rather than covering.
FN float4 shade_fx(float2 uv, float4 color, float4 misc, float time) {
    int kind = (int)(misc.x + 0.5f);
    float age = misc.y;
    float r = length(uv);
    float ang = atan2(uv.y, uv.x);
    float a = 0.0f;
    float cover = 0.0f;
    if (kind == 0) { a = pow(max(1.0f - r, 0.0f), 2.2f); }
    else if (kind == 1) { a = ring_band(r, 0.90f, 0.16f) * (1.0f - age) + max(0.0f, 1.0f - r) * 0.25f * (1.0f - age); }
    else if (kind == 2) {
        float span = misc.z;
        float head = mix(-span, span, clamp(age * 2.2f, 0.0f, 1.0f)) * misc.w;
        float back = (head - ang) * misc.w;
        float trail = (back >= 0.0f && fabs(ang) < span + 0.05f) ? exp(-back * 1.1f) : 0.0f;
        float body = smoothstep(0.45f, 0.92f, r) * smoothstep(1.0f, 0.94f, r);
        a = body * trail * (1.0f - age) * 1.5f;
    }
    else if (kind == 3) { a = max(0.0f, 1.0f - fabs(uv.y)) * max(0.0f, 1.0f - uv.x * uv.x) * (1.0f - age); a = a * a * 1.6f; }
    else if (kind == 4) {
        float n = vnoise(uv * 2.2f + V2(misc.z * 17.0f, age * 1.5f));
        a = smoothstep(1.0f, 0.15f, r + n * 0.55f) * (1.0f - age) * 0.75f;
        cover = 1.0f;
    }
    else if (kind == 5) {
        float spin = ang + time * 0.5f;
        float t1 = ring_band(r, 0.95f, 0.035f) + ring_band(r, 0.72f, 0.02f);
        float t2 = step(0.72f, r) * step(r, 0.95f) * smoothstep(0.80f, 0.95f, fabs(sin(spin * 6.0f))) * 0.6f;
        float t3 = ring_band(fract(r * 2.0f - time * 0.7f), 0.5f, 0.4f) * 0.10f * step(r, 0.95f);
        a = (t1 + t2 + t3 + 0.10f * step(r, 0.95f)) * misc.y;
    }
    else if (kind == 6) {
        float x = uv.x + (vnoise(V2(uv.y * 5.0f, misc.z * 9.0f + floor(time * 24.0f))) - 0.5f) * 0.9f;
        a = (exp(-fabs(x) * 16.0f) * 1.8f + exp(-fabs(x) * 4.0f) * 0.35f) * (1.0f - age) * smoothstep(1.0f, 0.9f, fabs(uv.y));
    }
    else if (kind == 7) { a = ring_band(r, 0.86f, 0.10f) * 0.9f + 0.10f * step(r, 0.86f); }
    else { a = smoothstep(1.0f, 0.2f, r) * 0.45f; cover = 1.0f; }
    a = clamp(a * color.w, 0.0f, 1.0f);
    return V4(color.xyz * a, a * mix(0.12f, 1.0f, cover));
}

// `s` is the sampled texture: the font's distance field, or the battlefield map.
FN float4 shade_quad(float2 px, float2 size, float4 color, float4 misc, float4 s) {
    int kind = (int)(misc.x + 0.5f);
    float2 c = px - size * 0.5f;
    if (kind == 1) {
        float w = 0.5f / max(misc.y, 0.5f);
        float a = smoothstep(0.5f - w, 0.5f + w, s.x);
        float o = smoothstep(0.5f - w - misc.z, 0.5f + w - misc.z, s.x) * misc.w;
        float t = max(a, o);
        return V4(color.xyz * (a / max(t, 0.001f)), t * color.w);
    }
    if (kind == 3) { return V4(s.xyz * color.xyz, color.w); }
    if (kind == 2) {
        float r = length(c) / (size.x * 0.5f);
        float edge = 2.0f / size.x;
        float disc = smoothstep(1.0f, 1.0f - edge * 1.5f, r);
        float turn = atan2(c.x, -c.y) / 6.2831853f;
        turn = turn < 0.0f ? turn + 1.0f : turn;
        float inner = misc.z;
        float ring = disc * smoothstep(inner - edge, inner + edge, r);
        float on = turn <= misc.y ? 1.0f : 0.0f;
        return V4(color.xyz, color.w * ring * on);
    }
    float rad = min(misc.y, min(size.x, size.y) * 0.5f);
    float2 d = V2(fabs(c.x), fabs(c.y)) - size * 0.5f + rad;
    float2 o = V2(max(d.x, 0.0f), max(d.y, 0.0f));
    float dist = length(o) + min(max(d.x, d.y), 0.0f) - rad;
    float a = clamp(0.5f - dist, 0.0f, 1.0f);
    if (misc.z > 0.0f) { a = a * clamp(dist + misc.z + 0.5f, 0.0f, 1.0f); }
    float3 k = color.xyz * (1.0f + misc.w * (0.5f - px.y / max(size.y, 1.0f)));
    return V4(k, a * color.w);
}

)
