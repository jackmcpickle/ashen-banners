// Shading shared by both hosts: Metal compiles this text at start-up and soft_host.c compiles it
// as C. So: no preprocessor lines, no C++-only syntax, vectors built with V2/V3/V4 only.
// A TABLE is a constant array, whose rows are F2 or F4.
// Each host also defines WORLD (a parameter: the globals), AIR (passing them on) and G (reading them);
// the texture kinds TEX, DEPTH, SHADOWS and CELLS; tex, depth_at, shadow_tap and cell_at, which
// sample them; and grain_at, which reads the table of random numbers that ab_grain in common.h fills.
SHADE_SRC(

// What a whole picture shares. The same bytes as AbGlobals in host.h.
typedef struct {
    float4 view_proj[4], light_vp[4], light_far[4];
    float4 eye, sun, sun_color, sky, ground, fog, right, up, fwd, screen, weather;
    float4 lamps[64];
} Globals;

FN float2 fract2(float2 p) { return p - floor(p); }

FN float hash21(float2 p) {
    float3 q = fract(V3(p.x, p.y, p.x) * 0.1031f);
    q = q + dot(q, V3(q.y, q.z, q.x) + 33.33f);
    return fract((q.x + q.y) * q.z);
}

FN float vnoise(float2 p, WORLD) {
    float2 i = floor(p);
    float2 f = p - i;
    return grain_at(i + f * f * (3.0f - 2.0f * f), AIR);
}

FN float vnoise3(float3 p, WORLD) {
    float k = floor(p.y);
    float t = p.y - k;
    float2 q = V2(p.x + k * 17.3f, p.z - k * 9.7f);
    return mix(vnoise(q, AIR), vnoise(q + V2(17.3f, -9.7f), AIR), t * t * (3.0f - 2.0f * t));
}

// The order of a pixel in a 4 by 4 screen-door pattern, in 0..1.
FN float bayer2(float2 p) {
    float2 a = floor(p);
    return fract(a.x * 0.5f + a.y * a.y * 0.75f);
}
FN float screen_door(float2 px) { return bayer2(px * 0.5f) * 0.25f + bayer2(px) + 0.03125f; }

// What a vertex is made of. Its mat value is the surface, plus 20 when its colour is painted rather
// than tinted by the instance: 1 glow, 3 cloth, 4 skin, 5 metal, 6 stone, 7 wood, 8 leaf, 9 ground,
// 10 flag, 11 plain, 12 roof, 13 falling water, 14 hair, 15 path: earth or stone that snow never lies on. The older 0 (tinted) and 2 (painted) name no surface, so the guess that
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

// The colour of a model's vertex, which was stored as square roots, `amount` of it dyed by its body.
FN float3 dyed(float3 stored, float3 dye, float amount) { return stored * stored * mix(V3(1.0f, 1.0f, 1.0f), dye, amount); }
// Moss takes hold where it's painted, thinnest on the brightest texels, which stand proud.
FN float3 mossy(float3 c, float moss) {
    float grip = clamp(moss * 1.6f - dot(c, V3(0.2126f, 0.7152f, 0.0722f)) * 0.8f, 0.0f, 1.0f);
    return mix(c, V3(0.105f, 0.150f, 0.028f) * (0.6f + 0.35f * dot(c, V3(1.0f, 1.0f, 1.0f))), grip);
}
// The colour of a cut-out texel, whose holes are black and darken its edges when blended.
FN float3 leaf_color(float4 t) { return t.xyz / max(t.w, 0.35f); }
// The same on a far crown, which has no holes: deeper leaves in the shade show between the front ones.
FN float3 crown_color(float4 t) { return mix(V3(0.34f, 0.40f, 0.36f), leaf_color(t), clamp(t.w, 0.0f, 1.0f)); }
FN int surface_of_point(int m) { return m >= 20 ? m - 20 : (m == 0 || m == 2 ? 11 : m); }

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
    float wrap, gloss, shine, mirror, through, sheen;
} Look;

FN float brightness(float3 c) { return dot(c, V3(0.2126f, 0.7152f, 0.0722f)); }

// How light plays on each surface: wrap, gloss, shine, mirror, and in the second row through and sheen.
TABLE float4 LOOKS[16] = {
    F4(0.22f, 28.0f, 0.10f, 0.0f), F4(0.22f, 28.0f, 0.10f, 0.0f), F4(0.22f, 28.0f, 0.10f, 0.0f), F4(0.35f, 28.0f, 0.02f, 0.0f),
    F4(0.62f, 11.0f, 0.07f, 0.0f), F4(0.08f, 72.0f, 2.2f, 0.85f), F4(0.22f, 28.0f, 0.05f, 0.0f), F4(0.22f, 22.0f, 0.14f, 0.0f),
    F4(0.40f, 28.0f, 0.03f, 0.0f), F4(0.22f, 28.0f, 0.03f, 0.0f), F4(0.35f, 28.0f, 0.02f, 0.0f), F4(0.22f, 28.0f, 0.10f, 0.0f),
    F4(0.22f, 40.0f, 0.35f, 0.12f), F4(0.6f, 28.0f, 0.05f, 0.0f), F4(0.30f, 38.0f, 0.0f, 0.0f), F4(0.22f, 28.0f, 0.03f, 0.0f)
};
TABLE float2 SHEENS[16] = {
    F2(0.0f, 0.25f), F2(0.0f, 0.25f), F2(0.0f, 0.25f), F2(0.0f, 0.60f), F2(0.0f, 0.25f), F2(0.0f, 0.25f), F2(0.0f, 0.25f), F2(0.0f, 0.25f),
    F2(0.55f, 0.15f), F2(0.0f, 0.10f), F2(0.45f, 0.60f), F2(0.0f, 0.25f), F2(0.0f, 0.25f), F2(0.3f, 0.25f), F2(0.0f, 0.45f), F2(0.0f, 0.10f)
};
FN Look look_of(int kind) {
    int i = kind & 15;
    Look k;
    k.wrap = LOOKS[i].x;
    k.gloss = LOOKS[i].y;
    k.shine = LOOKS[i].z;
    k.mirror = LOOKS[i].w;
    k.through = SHEENS[i].x;
    k.sheen = SHEENS[i].y;
    return k;
}

// Colour with the detail of its surface. It comes from the place in the model (`q`), so that it doesn't
// swim when a body moves, and fades with distance (`near` runs from 1 to 0) before it can shimmer.
FN float3 detail_of(int kind, float3 albedo, float3 n, float3 q, float3 p, float near, bool person, bool place, WORLD) {
    float3 c = albedo;
    if (near <= 0.0f && kind < 9) { return c; }
    if (kind == 3 || kind == 10) {
        float weave = sin(q.y * 190.0f) * sin((q.x + q.z) * 190.0f) * clamp(near * 3.0f - 2.0f, 0.0f, 1.0f);
        c = albedo * (0.90f + 0.20f * vnoise3(q * 5.0f, AIR) + 0.10f * weave);
    }
    else if (kind == 5) {
        c = albedo * (0.86f + 0.24f * vnoise3(q * 9.0f, AIR));
    }
    else if (place && kind == 6) {
        float mottle = vnoise3(q * 1.7f, AIR) * 0.6f + vnoise3(q * 6.5f, AIR) * 0.4f;
        float pit = smoothstep(0.62f, 0.80f, vnoise3(q * 14.0f, AIR)) * near;
        c = albedo * (0.72f + 0.56f * mottle - 0.16f * pit);
    }
    else if (kind == 7) {
        float fibre = vnoise(V2((q.x + q.z) * 22.0f, q.y * 1.6f), AIR) * near + 0.5f * (1.0f - near);
        c = albedo * (0.80f + 0.40f * fibre);
    }
    else if (place && kind == 8) {
        // Clumps of leaves: light tips over dark gaps.
        float big = vnoise3(q * 2.1f, AIR);
        float small = vnoise3(q * V3(6.0f, 9.0f, 6.0f) + p * 0.7f, AIR);
        float clump = big * 0.45f + small * 0.55f * near + 0.275f * (1.0f - near);
        c = albedo * (0.74f + 0.52f * smoothstep(0.15f, 0.85f, clump));
        c = c * mix(V3(0.92f, 1.0f, 1.06f), V3(1.14f, 1.04f, 0.78f), clump);
    }
    else if (place && (kind == 9 || kind == 15)) {
        float steep = smoothstep(0.86f, 0.62f, n.y);
        float2 g = V2(p.x, p.z);
        float broad = vnoise(g * 0.45f, AIR);
        float fine = vnoise(g * 3.1f, AIR) * 0.55f + 0.225f;
        if (near > 0.0f) { fine = fine + (vnoise(g * 11.0f, AIR) - 0.5f) * 0.45f * near; }
        // Grass grows in tufts; bare earth is even, with the odd pebble.
        float green = smoothstep(1.00f, 1.25f, albedo.y / max(albedo.x, 0.001f));
        float tuft = smoothstep(0.30f, 0.75f, fine);
        float3 grass = albedo * (0.68f + 0.50f * tuft + 0.24f * broad) * mix(V3(0.90f, 1.0f, 1.0f), V3(1.14f, 1.05f, 0.82f), tuft * broad);
        float pebble = 0.0f;
        if (near > 0.0f && green < 1.0f) { pebble = smoothstep(0.76f, 0.86f, vnoise(g * 6.3f + 40.0f, AIR)) * near; }
        float3 earth = albedo * (0.86f + 0.18f * broad + 0.16f * fine + 0.22f * pebble);
        c = mix(earth, grass, green);
        if (steep <= 0.0f) { return c; }
        // Cliffs show beds of rock, warped a little, with dark seams between them.
        float bend = vnoise3(p * 0.35f, AIR) * 2.2f + vnoise3(p * 1.3f, AIR) * 0.5f;
        float bed = p.y * 1.15f + bend;
        float layer = hash21(V2(floor(bed), 7.0f));
        float seam = smoothstep(0.0f, 0.12f, fract(bed)) * smoothstep(1.0f, 0.93f, fract(bed));
        float chips = vnoise3(p * V3(2.6f, 1.1f, 2.6f), AIR);
        float3 rock = albedo * (0.62f + 0.42f * layer + 0.36f * chips) * mix(0.82f, 1.0f, seam);
        c = mix(c, rock, steep);
    }
    else if (place && kind == 12) {
        // Courses run round the roof by height, and ribs run up it.
        float side = dot(p, normalize(V3(n.z, 0.0f, 0.0f - n.x) + V3(0.0001f, 0.0f, 0.0f)));
        float course = fract(q.y * 5.5f);
        float rib = fabs(fract(side * 2.6f) - 0.5f) * 2.0f;
        float tile = mix(0.80f, 0.62f + 0.34f * smoothstep(0.0f, 0.35f, course) + 0.22f * smoothstep(0.1f, 0.9f, rib), near);
        c = albedo * tile * (0.92f + 0.22f * vnoise3(q * 1.9f, AIR));
    }
    else if (person && kind == 14) {
        float lock = vnoise(V2((q.x + q.z) * 60.0f, q.y * 5.0f), AIR);
        c = albedo * (0.72f + 0.56f * lock);
    }
    else if (place && kind == 13) {
        // Threads of water racing down from the lip, breaking to white at the foot (local y 0).
        float side = q.x + q.z;
        float t = G.eye.w;
        float strand = vnoise(V2(side * 2.6f, q.y * 0.22f + t * 1.5f), AIR) * 0.55f + vnoise(V2(side * 7.0f, q.y * 0.45f + t * 2.6f), AIR) * 0.45f;
        float foot = smoothstep(2.6f, 0.0f, q.y + vnoise(V2(side * 1.5f, t * 0.9f), AIR) * 1.2f);
        c = mix(albedo * V3(0.45f, 0.68f, 0.78f), V3(0.92f, 0.96f, 1.0f), clamp(smoothstep(0.30f, 0.72f, strand) + foot, 0.0f, 1.0f));
    }
    return c;
}

FN float4 project(float4 a, float4 b, float4 c, float4 d, float3 p) { return a * p.x + b * p.y + c * p.z + d; }

// Bends brights over gently, mostly by brightness so that strong colours keep their hue.
FN float shoulder(float x) { return (x * (2.51f * x + 0.03f)) / (x * (2.43f * x + 0.59f) + 0.14f); }
FN float3 tonemap(float3 c) {
    float l = max(brightness(c), 0.0001f);
    float3 hue = c * (shoulder(l) / l);
    float3 film = V3(shoulder(c.x), shoulder(c.y), shoulder(c.z));
    return clamp(mix(film, hue, 0.35f), 0.0f, 1.0f);
}

// Turns a normal by a normal map's tilt. The map's directions come from how the place and the
// texture coordinate change across the triangle, so meshes needn't store any.
FN float3 tilted(float3 n, float2 tilt, float3 dp1, float3 dp2, float2 duv1, float2 duv2) {
    float3 a = cross(dp2, n);
    float3 b = cross(n, dp1);
    float hand = dot(cross(dp1, dp2), n) < 0.0f ? -1.0f : 1.0f;
    float3 t = (a * duv1.x + b * duv2.x) * hand;
    float3 u = (a * duv1.y + b * duv2.y) * hand;
    float size = max(dot(t, t), dot(u, u));
    if (size < 1e-20f) { return n; }
    size = 1.0f / sqrt(size);
    return normalize(t * (size * tilt.x) + u * (size * tilt.y) + n * sqrt(max(1.0f - dot(tilt, tilt), 0.04f)));
}

FN float3 view_ray(float2 uv, WORLD) {
    return G.fwd.xyz + G.right.xyz * ((uv.x * 2.0f - 1.0f) * G.right.w) + G.up.xyz * ((1.0f - uv.y * 2.0f) * G.up.w);
}

// How cold a place is: 0 on Jade's side and on both banks, rising evenly to 1 before the gates of the Iron
// Pass. A copy of `cold_at` in scene/terrain.blood, whose numbers these are.
FN float cold_at(float3 p, WORLD) { return clamp(((p.x - p.z - G.weather.w) * 0.7071f - 7.0f) / 88.0f, 0.0f, 1.0f); }

// What the weather does to a place, whoever looks: x is frost and then snow, by how cold it is, with a ragged
// edge, and y is wet, in the temple's court. The court of the Iron Pass is dry and swept, with snow left along its
// edges. scene/fortress.blood has the middles of both.
FN float2 ground_cover(float3 p, WORLD) {
    float a = length(V2(p.x - 22.0f, p.z + 22.0f));
    float b = length(V2(p.x - (G.weather.w - 22.0f), p.z + (G.weather.w - 22.0f)));
    float cold = cold_at(p, AIR);
    if (cold > 0.0f) { cold = clamp(cold + (vnoise(V2(p.x, p.z) * 0.12f, AIR) - 0.5f) * 0.24f * smoothstep(0.0f, 0.12f, cold), 0.0f, 1.0f); }
    return V2(cold * smoothstep(11.5f, 18.5f, b), smoothstep(19.0f, 15.0f, a));
}

// Haze, which the far ground fades into and the foot of the sky is made of.
FN float3 haze_color(float3 v, WORLD) {
    float toward = max(dot(v, G.sun.xyz), 0.0f);
    return G.fog.xyz + G.sun_color.xyz * (0.10f * toward * toward + 0.16f * pow(toward, 12.0f));
}

FN float3 sky_color(float3 v, float detail, WORLD) {
    float high = max(v.y, 0.0f);
    float3 haze = haze_color(v, AIR);
    float night = G.weather.x;
    float3 c = mix(haze, G.sky.xyz * V3(0.62f, 0.86f, 1.18f) * (1.0f - 0.50f * night), 1.0f - exp(-high * 4.2f));
    float toward = max(dot(v, G.sun.xyz), 0.0f);
    // The sun hands over to a moon in the same place, so shadows never swing.
    c = c + G.sun_color.xyz * ((smoothstep(0.9990f, 0.9996f, toward) * 5.0f + pow(toward, 220.0f) * 0.7f) * (1.0f - night));
    if (night > 0.0f && detail > 0.5f) {
        float2 dot_at = V2(v.x, v.z) * (90.0f / (high + 0.6f));
        float star = hash21(floor(dot_at));
        float2 from = fract2(dot_at) - 0.5f;
        c = c + V3(0.55f, 0.65f, 0.90f) * (smoothstep(0.988f, 1.0f, star) * smoothstep(0.22f, 0.0f, length(from)) * smoothstep(0.05f, 0.30f, high) * night);
        float disc = smoothstep(0.99845f, 0.99865f, toward);
        float seas = vnoise(V2(v.x, v.y) * 70.0f, AIR) * 0.6f + vnoise(V2(v.x, v.y) * 160.0f, AIR) * 0.4f;
        c = mix(c, V3(1.25f, 1.45f, 1.75f) * (0.55f + 0.75f * seas), disc * night);
    }
    c = c + G.sun_color.xyz * (pow(toward, 90.0f) * 0.35f * night);
    // Broad flat-bottomed clouds, thinning toward the horizon.
    float2 at = V2(v.x, v.z) * (1.0f / (high + 0.16f)) + V2(G.eye.w * 0.004f, 0.0f);
    float puff = vnoise(at * 1.5f, AIR) * 0.55f + vnoise(at * 3.4f + 9.0f, AIR) * 0.28f;
    if (detail > 0.5f) { puff = puff + vnoise(at * 8.0f + 3.0f, AIR) * 0.12f + vnoise(at * 17.0f, AIR) * 0.05f; } else { puff = puff + 0.085f; }
    float cloud = smoothstep(0.50f, 0.66f, puff) * smoothstep(0.02f, 0.16f, high);
    float3 lit = (G.sky.xyz * 1.2f + G.sun_color.xyz * (0.20f + 0.35f * pow(toward, 6.0f))) * (1.0f - 0.68f * night);
    c = mix(c, mix(lit, (G.sky.xyz * 1.15f + haze * 0.3f) * (1.0f - 0.60f * night), smoothstep(0.62f, 0.85f, puff)), cloud * (0.85f - 0.35f * night));
    if (detail < 0.5f) { return c; }
    // Two far ranges of hills, each closer to the haze than the last.
    float2 way = V2(v.x, v.z) * (1.0f / max(length(V2(v.x, v.z)), 0.001f));
    float back = 0.035f + 0.13f * vnoise(way * 5.0f + 20.0f, AIR) + 0.035f * vnoise(way * 19.0f, AIR);
    float front = 0.010f + 0.085f * vnoise(way * 7.0f + 50.0f, AIR) + 0.030f * vnoise(way * 31.0f, AIR);
    float3 hill = G.sky.xyz * V3(0.46f, 0.56f, 0.66f);
    c = mix(c, mix(hill, haze, 0.66f), smoothstep(back + 0.002f, back - 0.002f, v.y));
    c = mix(c, mix(hill, haze, 0.42f), smoothstep(front + 0.002f, front - 0.002f, v.y));
    return mix(c, haze, smoothstep(0.03f, -0.03f, v.y));
}

FN float fog_at(float3 p, WORLD) {
    float low = exp(-max(p.y, 0.0f) * 0.12f);
    return 1.0f - exp(-max(length(p - G.eye.xyz) - 6.0f, 0.0f) * G.fog.w * (0.35f + 0.85f * low));
}
FN float3 add_fog(float3 c, float3 p, WORLD) { return mix(c, haze_color(normalize(p - G.eye.xyz), AIR), fog_at(p, AIR)); }

// 5 by 5 texels under a tent, in nine taps that the sampler blends (after Castano). `size` is the map's.
FN float shadow_soft(SHADOWS map, float size, float2 uv, float z) {
    float2 at = uv * size;
    float2 base = floor(at + 0.5f);
    float2 st = at + 0.5f - base;
    base = (base - 0.5f) / size;
    float3 wx = V3(4.0f - 3.0f * st.x, 7.0f, 1.0f + 3.0f * st.x);
    float3 wy = V3(4.0f - 3.0f * st.y, 7.0f, 1.0f + 3.0f * st.y);
    float3 ox = V3((3.0f - 2.0f * st.x) / wx.x - 2.0f, (3.0f + st.x) / 7.0f, st.x / wx.z + 2.0f) / size;
    float3 oy = V3((3.0f - 2.0f * st.y) / wy.x - 2.0f, (3.0f + st.y) / 7.0f, st.y / wy.z + 2.0f) / size;
    float a = wx.x * shadow_tap(map, base + V2(ox.x, oy.x), z) + wx.y * shadow_tap(map, base + V2(ox.y, oy.x), z) + wx.z * shadow_tap(map, base + V2(ox.z, oy.x), z);
    float b = wx.x * shadow_tap(map, base + V2(ox.x, oy.y), z) + wx.y * shadow_tap(map, base + V2(ox.y, oy.y), z) + wx.z * shadow_tap(map, base + V2(ox.z, oy.y), z);
    float c = wx.x * shadow_tap(map, base + V2(ox.x, oy.z), z) + wx.y * shadow_tap(map, base + V2(ox.y, oy.z), z) + wx.z * shadow_tap(map, base + V2(ox.z, oy.z), z);
    return (a * wy.x + b * wy.y + c * wy.z) / 144.0f;
}

// The same for 3 by 3 texels, in four taps.
FN float shadow_quick(SHADOWS map, float size, float2 uv, float z) {
    float2 at = uv * size;
    float2 base = floor(at + 0.5f);
    float2 st = at + 0.5f - base;
    base = (base - 0.5f) / size;
    float2 wx = V2(3.0f - 2.0f * st.x, 1.0f + 2.0f * st.x);
    float2 wy = V2(3.0f - 2.0f * st.y, 1.0f + 2.0f * st.y);
    float2 ox = V2((2.0f - st.x) / wx.x - 1.0f, st.x / wx.y + 1.0f) / size;
    float2 oy = V2((2.0f - st.y) / wy.x - 1.0f, st.y / wy.y + 1.0f) / size;
    float a = wx.x * shadow_tap(map, base + V2(ox.x, oy.x), z) + wx.y * shadow_tap(map, base + V2(ox.y, oy.x), z);
    float b = wx.x * shadow_tap(map, base + V2(ox.x, oy.y), z) + wx.y * shadow_tap(map, base + V2(ox.y, oy.y), z);
    return (a * wy.x + b * wy.y) / 16.0f;
}

FN bool is_close(float3 p, WORLD) { return dot(p - G.eye.xyz, p - G.eye.xyz) < 256.0f; }

// Does the sun matter to a surface that faces away from it? Only if light comes through.
FN bool meets_sun(int kind, float3 n, WORLD) { return dot(n, G.sun.xyz) > -0.1f || kind == 8 || kind == 10 || kind == 13; }

// Sunlight reaching `p`: a sharp map round the hero, which hands over to a wide one that holds the
// still scenery of the whole battlefield.
// `fine` asks for the softer, dearer filter.
FN float sun_at(SHADOWS near_map, SHADOWS far_map, float3 p, float3 n, bool fine, WORLD) {
    float slope = 1.3f - clamp(dot(n, G.sun.xyz), 0.0f, 1.0f);
    float3 a = project(G.light_vp[0], G.light_vp[1], G.light_vp[2], G.light_vp[3], p + n * (0.075f * slope)).xyz;
    float w = smoothstep(0.86f, 0.97f, max(fabs(a.x), fabs(a.y)));
    float s = 1.0f;
    float2 at = V2(a.x * 0.5f + 0.5f, 0.5f - a.y * 0.5f);
    if (w < 1.0f) {
        s = shadow_quick(near_map, 2048.0f, at, a.z - 0.0003f);
        // Only the edges of shadows need the rest of the taps.
        if (fine && s > 0.0f && s < 1.0f) { s = shadow_soft(near_map, 2048.0f, at, a.z - 0.0003f); }
    }
    if (w > 0.0f) {
        float3 b = project(G.light_far[0], G.light_far[1], G.light_far[2], G.light_far[3], p + n * (0.16f * slope)).xyz;
        float edge = smoothstep(0.90f, 0.98f, max(fabs(b.x), fabs(b.y)));
        float f = edge < 1.0f ? shadow_quick(far_map, 4096.0f, V2(b.x * 0.5f + 0.5f, 0.5f - b.y * 0.5f), b.z - 0.0004f) : 1.0f;
        s = mix(s, mix(f, 1.0f, edge), w);
    }
    return s;
}

// All the light that lamps shed on a cell of the grid: its colour, and the way it comes from, which is
// shorter than 1 where lamps shine from several sides.
typedef struct { float4 light, way; } Cell;

// `at` is the middle of the cell, 0 to 1 each way.
FN Cell shade_cell(float3 at, WORLD) {
    Cell c;
    c.light = V4(0.0f, 0.0f, 0.0f, 0.0f);
    c.way = V4(0.0f, 0.0f, 0.0f, 0.0f);
    float all = 0.0001f;
    float3 p = G.eye.xyz + view_ray(V2(at.x, at.y), AIR) * exp2(at.z * 7.0f);
    for (int k = 0; k < 32; k++) {
        float4 lamp = G.lamps[k * 2];
        if (lamp.w <= 0.0f) { break; }
        float3 d = lamp.xyz - p;
        // Lamps smaller than a cell would flicker as cells pass over them.
        float reach = max(lamp.w, 2.2f);
        float far = dot(d, d) / (reach * reach);
        if (far >= 1.0f) { continue; }
        float3 col = G.lamps[k * 2 + 1].xyz * ((1.0f - far) * (1.0f - far) / (1.0f + far * 6.0f) * (lamp.w / reach));
        float power = brightness(col);
        c.light = c.light + V4(col, 0.0f);
        c.way = c.way + V4(normalize(d) * power, 0.0f);
        all = all + power;
    }
    c.way = c.way / all;
    // Together they may tint pale stone and faces, but not bleach them.
    float most = max(c.light.x, max(c.light.y, c.light.z));
    c.light = c.light / (1.0f + 0.55f * max(most - 0.9f, 0.0f));
    return c;
}

// What the lamps do at a place: the light they shed, and their reflections.
typedef struct { float3 light, shine; } Glow;

// Reads the grid. Looping over lamps in every pixel cost a millisecond, even with only one in reach.
// `look` is the view turned about the normal, for reflections, and a gloss of 0 is for what has none.
// Without `aimed` the light falls the same on every side, which is cheaper and will do for scenery.
FN Glow lamp_light(CELLS light, CELLS ways, float3 p, float3 n, float3 look, float gloss, bool aimed, WORLD) {
    float3 to = p - G.eye.xyz;
    float z = max(dot(to, G.fwd.xyz), 0.01f);
    float3 at = V3(dot(to, G.right.xyz) / (z * G.right.w) * 0.5f + 0.5f, 0.5f - dot(to, G.up.xyz) / (z * G.up.w) * 0.5f, log2(max(z, 1.0f)) / 7.0f);
    float3 col = cell_at(light, at).xyz;
    Glow g;
    g.light = col * 0.66f;
    g.shine = V3(0.0f, 0.0f, 0.0f);
    if (!aimed) { return g; }
    float3 way = cell_at(ways, at).xyz;
    g.light = col * (0.35f + 0.65f * clamp(dot(n, way), 0.0f, 1.0f));
    float sure = length(way);
    if (gloss > 0.0f && sure > 0.01f) { g.shine = col * (pow(max(dot(look, way) / sure, 0.0f), gloss) * sure); }
    return g;
}

// Colour in linear light, with no upper limit.
// `finish` is baked occlusion, gloss (0.5 is usual) and glow. A picture that covers a model holds its
// detail already, so `bare` is 0 for those and 1 for the rest. `person` and `place` say which it may be;
// Metal builds a shader for each, without what the other needs, as even idle branches cost time.
FN float3 shade_surface(int kind, float3 albedo, float3 n, float3 q, float3 p, float3 misc, float3 finish, float bare, bool person, bool place, float shadow, CELLS cells, CELLS ways, WORLD) {
    float far = length(G.eye.xyz - p);
    float3 v = (G.eye.xyz - p) / max(far, 0.001f);
    float3 sun = G.sun.xyz;
    float fog = fog_at(p, AIR);
    if (bare > 0.5f) { albedo = detail_of(kind, albedo, n, q, p, smoothstep(38.0f, 10.0f, far), person, place, AIR); }
    Look k = look_of(kind);
    // Snow lies on what faces up, and rain on what's flat. Not on bodies, flags or falling water.
    float2 cover = !place || kind == 3 || kind == 4 || kind == 5 || kind == 14 || kind == 10 || kind == 13 || kind == 15 || kind == 1 || misc.z > 0.5f ? V2(0.0f, 0.0f) : ground_cover(p, AIR);
    float wet = 0.0f;
    float3 mirror_n = n;
    if (cover.x > 0.0f) {
        float drift = vnoise(V2(p.x, p.z) * 0.32f, AIR) * 0.65f + vnoise(V2(p.x, p.z) * 1.7f, AIR) * 0.35f;
        // The edge is torn at the size of a foot and of a finger, so that grass and dirt show through.
        float torn = (vnoise(V2(p.x, p.z) * 3.3f, AIR) - 0.5f) * 0.30f + (vnoise(V2(p.x, p.z) * 10.0f, AIR) - 0.5f) * 0.18f;
        // Trodden brown earth stays mostly bare.
        float trodden = kind == 9 ? smoothstep(1.08f, 1.25f, albedo.x / max(albedo.y, 0.001f)) : 0.0f;
        // Before any snow lies, frost pales the leaves and the green canes of bamboo, and dusts the grass.
        if (kind == 8 || (kind == 7 && albedo.y > albedo.x)) {
            // Red maples keep their red under it.
            float rime = (albedo.x > albedo.y * 2.5f ? 0.3f : 1.0f) * smoothstep(0.0f, 0.36f, cover.x) * (0.50f + 0.45f * smoothstep(0.35f, 0.65f, drift + torn));
            albedo = mix(albedo, V3(0.60f, 0.74f, 0.82f) * (0.06f + 1.35f * brightness(albedo)), rime);
            k.through = k.through * (1.0f - 0.6f * rime);
        }
        else if (kind == 9) { albedo = mix(albedo, V3(0.34f, 0.39f, 0.42f), smoothstep(0.02f, 0.30f, cover.x) * smoothstep(0.44f, 0.66f, drift + torn) * (0.42f - 0.34f * trodden)); }
        float need = kind == 9 ? 0.36f + trodden * 0.36f : (kind == 6 ? 0.28f : 0.18f);
        need = need + (1.0f - smoothstep(0.10f, 0.92f, cover.x)) * 0.56f + (1.0f - smoothstep(0.50f, 0.80f, n.y)) * 0.8f;
        float lie = smoothstep(need, need + 0.06f, drift + torn) * finish.x;
        // Peaks beyond the field are steep, and carry snow on their shoulders and down their gullies.
        if (kind == 6 && p.y > 14.0f) {
            float rough = vnoise3(p * 0.11f, AIR);
            lie = max(lie, smoothstep(0.25f, 0.75f, cover.x) * smoothstep(14.0f, 46.0f, p.y + (rough - 0.5f) * 30.0f) * smoothstep(0.08f, 0.20f, n.y + (rough - 0.5f) * 0.45f));
        }
        albedo = mix(albedo, V3(0.56f, 0.61f, 0.70f) * (0.86f + 0.20f * drift), lie);
        k.shine = mix(k.shine, 0.12f, lie);
        k.mirror = k.mirror * (1.0f - lie);
        k.wrap = mix(k.wrap, 0.40f, lie);
    }
    if (cover.y > 0.0f) {
        float pool = vnoise(V2(p.x, p.z) * 0.55f, AIR) * 0.6f + vnoise(V2(p.x, p.z) * 2.3f, AIR) * 0.4f;
        wet = cover.y * smoothstep(0.70f, 0.95f, n.y) * mix(0.45f, 1.0f, smoothstep(0.40f, 0.62f, pool));
        albedo = albedo * (1.0f - 0.55f * wet);
        // Damp stone scatters what it mirrors; pools are nearly still.
        float2 ruffle = V2(vnoise(V2(p.x, p.z) * 6.0f, AIR), vnoise(V2(p.x, p.z) * 6.0f + 31.0f, AIR)) - 0.5f;
        mirror_n = normalize(mix(n, V3(0.0f, 1.0f, 0.0f), 0.6f) + V3(ruffle.x, 0.0f, ruffle.y) * mix(0.22f, 0.05f, wet));
    }
    k.gloss = k.gloss * exp((finish.y - 0.5f) * 2.8f);
    k.shine = k.shine * finish.y * 2.0f;
    k.mirror = min(k.mirror * (0.5f + finish.y), 1.0f);
    if (person && kind == 4) {
        // Blood shows more in some places than others.
        albedo = albedo * mix(V3(0.93f, 1.00f, 1.05f), V3(1.09f, 0.96f, 0.91f), vnoise3(q * 8.0f, AIR) * 0.6f + vnoise3(q * 23.0f, AIR) * 0.4f);
    }
    float ndl = dot(n, sun);
    float wrap = clamp((ndl + k.wrap) / (1.0f + k.wrap), 0.0f, 1.0f);
    float lit = wrap * mix(1.0f, shadow, clamp(ndl * 6.0f + 0.6f, 0.0f, 1.0f));
    float3 light = G.sun_color.xyz * lit;
    // Skin lets a little red through where the light turns away.
    if (person && kind == 4) { light = light * mix(V3(1.25f, 0.85f, 0.75f), V3(1.0f, 1.0f, 1.0f), clamp(ndl * 2.0f, 0.0f, 1.0f)); }
    // Shade is lit by the sky above, by sunny ground below, and a little from the sun's side.
    float3 amb = mix(G.ground.xyz, G.sky.xyz, n.y * 0.5f + 0.5f) + G.sun_color.xyz * (0.035f * (1.0f + dot(n, V3(sun.x, 0.0f, sun.z))));
    amb = amb * finish.x;
    float3 look = mirror_n * (2.0f * dot(mirror_n, v)) - v;
    bool polished = k.mirror > 0.3f;
    Glow glow = lamp_light(cells, ways, p, n, look, wet > 0.0f ? 40.0f : (polished ? k.gloss * 0.8f : 0.0f), person || polished || wet > 0.0f, AIR);
    float3 body = albedo * (1.0f - 0.8f * k.mirror);
    float3 shade = body * amb;
    float3 c = shade + body * (light + glow.light);
    // Leaves and flags glow when the sun is behind them.
    float behind = pow(max(0.0f - dot(v, sun), 0.0f), 3.0f);
    c = c + albedo * V3(1.15f, 1.05f, 0.55f) * G.sun_color.xyz * (k.through * clamp(0.15f - ndl, 0.0f, 1.0f) * mix(0.35f, 1.0f, behind) * shadow);
    // Rounding can take it past 1, and a power of less than nothing is a black hole that the glow spreads.
    float nv = clamp(dot(n, v), 0.0f, 1.0f);
    float spec = pow(max(dot(n, normalize(sun + v)), 0.0f), k.gloss) * lit;
    c = c + mix(V3(1.0f, 1.0f, 1.0f), albedo * 1.8f, k.mirror) * G.sun_color.xyz * (spec * k.shine);
    if (person && kind == 14) {
        // Light runs across hair in two bands, a clear one and a deeper one in the hair's own colour.
        float3 strand = normalize(V3(0.0f, 1.0f, 0.0f) - n * n.y + V3(0.0001f, 0.0f, 0.0f));
        float3 h = normalize(sun + v);
        float a = dot(normalize(strand + n * 0.10f), h);
        float b = dot(normalize(strand - n * 0.16f), h);
        float bright = pow(max(1.0f - a * a, 0.0f), 60.0f);
        float deep = pow(max(1.0f - b * b, 0.0f), 16.0f);
        c = c + (G.sun_color.xyz * lit + G.sky.xyz * 0.5f + glow.light * 0.3f) * (V3(0.05f, 0.05f, 0.05f) * bright + albedo * 0.7f * deep);
    }
    if (person && kind == 4) {
        // Skin glows a little where light grazes it, and warms in its creases.
        c = c + albedo * V3(0.55f, 0.20f, 0.12f) * amb * (1.0f - finish.x) + albedo * V3(1.0f, 0.55f, 0.42f) * (pow(1.0f - nv, 3.0f) * 0.35f) * (light + amb);
    }
    float3 r = n * (2.0f * dot(n, v)) - v;
    if (k.mirror > 0.0f) {
        // Metal is mostly what it mirrors: dark ground, a bright band of haze along the horizon, warm toward
        // the sun, and open sky. Carved hollows mirror little.
        // A flat blade would mirror one thing all over, so the band leans a little along it.
        float lean = r.y + 0.04f + (vnoise3(q * V3(3.0f, 2.2f, 3.0f), AIR) - 0.5f) * 0.55f;
        float toward = max(dot(r, sun), 0.0f);
        float3 horizon = G.fog.xyz * 1.5f + G.sun_color.xyz * (0.10f + 0.55f * toward * toward * toward);
        float3 seen = mix(horizon, lean < 0.0f ? G.ground.xyz * 0.40f : G.sky.xyz * 1.25f, smoothstep(0.02f, 0.38f, fabs(lean)));
        float edge = pow(1.0f - nv, 5.0f);
        c = c + mix(albedo * 1.55f, V3(1.0f, 1.0f, 1.0f), edge * 0.6f) * seen * (k.mirror * finish.x * finish.x);
    }
    c = c + mix(G.sky.xyz, albedo * 2.0f * brightness(G.sky.xyz + light * 0.4f), kind == 3 ? 0.6f : 0.0f) * (pow(1.0f - nv, 3.0f) * k.sheen * 0.7f * finish.x);
    if (wet > 0.01f) {
        float fres = 0.06f + 0.60f * pow(1.0f - clamp(dot(mirror_n, v), 0.0f, 1.0f), 4.0f);
        float3 seen = mix(haze_color(look, AIR), G.sky.xyz * V3(0.8f, 0.95f, 1.15f), smoothstep(0.0f, 0.5f, look.y));
        seen = seen + G.sun_color.xyz * (pow(max(dot(look, sun), 0.0f), 90.0f) * 5.0f * shadow) + glow.shine;
        c = mix(c, seen, wet * fres * finish.x) + glow.shine * (0.05f * wet);
    }
    c = c + (albedo * 0.75f + 0.25f) * glow.shine * (k.mirror * 2.4f * finish.x);
    // Champions carry an edge of light in their side's colour, and never sink into the shade.
    int side = (int)(misc.z + 0.5f);
    if (person && side > 0) {
        float3 edge = side == 1 ? V3(0.25f, 1.0f, 0.70f) : (side == 2 ? V3(1.0f, 0.30f, 0.12f) : V3(1.0f, 0.80f, 0.42f));
        // Broad and soft, on the side away from the sun. Close up the model speaks for itself, so it fades.
        float away = 0.25f + 0.75f * smoothstep(0.55f, -0.45f, ndl);
        // On skin it would draw a pale line along the jaw, so there it only starts further off.
        float seen_from = kind == 4 ? 0.70f * smoothstep(6.5f, 12.0f, far) : 0.08f + 0.62f * smoothstep(3.5f, 12.0f, far);
        float take = kind == 14 ? 0.3f : 1.0f;
        c = c + albedo * V3(0.12f, 0.12f, 0.14f) + edge * (pow(1.0f - nv, 1.9f) * away * seen_from * take * finish.x);
    }
    if (kind == 1) { c = albedo * 2.6f; }
    c = c + albedo * (misc.x + finish.z * 4.0f);
    // A blow lights a body up in its own colours, so that you still see whose it is.
    c = c + (albedo * 1.5f + V3(0.10f, 0.085f, 0.06f)) * clamp(misc.y, 0.0f, 1.0f);
    return mix(c, haze_color(V3(0.0f, 0.0f, 0.0f) - v, AIR), fog);
}

// Bright lines that ripples focus on the bed.
FN float caustics(float2 q, WORLD) {
    float t = G.eye.w;
    float2 bend = V2(vnoise(q * 0.9f + V2(t * 0.35f, 0.0f), AIR), vnoise(q * 0.9f + V2(7.0f, t * 0.30f), AIR)) * 1.3f;
    float a = fabs(vnoise(q * 2.3f + bend + V2(0.0f, t * 0.25f), AIR) - 0.5f);
    float b = fabs(vnoise(q * 3.1f - bend + V2(t * 0.22f, 5.0f), AIR) - 0.5f);
    return smoothstep(0.11f, 0.0f, a) * 0.7f + smoothstep(0.10f, 0.0f, b) * 0.5f;
}

// Lays the river over what has been drawn there: `under` is that colour, and
// `bed` the place in the world it shows. `depth` is how far the river bed lies below `p`.
FN float3 shade_water(float3 p, float3 under, float3 bed, float depth, float shadow, CELLS cells, CELLS ways, WORLD) {
    float t = G.eye.w;
    float2 q = V2(p.x, p.z);
    float2 a = q * 0.55f + V2(t * 0.30f, t * 0.24f);
    float2 b = q * 1.35f + V2(t * -0.20f, t * 0.42f);
    float e = 0.15f;
    float h0 = vnoise(a, AIR) + 0.45f * vnoise(b, AIR);
    float hx = vnoise(a + V2(e, 0.0f), AIR) + 0.45f * vnoise(b + V2(e, 0.0f), AIR);
    float hz = vnoise(a + V2(0.0f, e), AIR) + 0.45f * vnoise(b + V2(0.0f, e), AIR);
    float3 n = normalize(V3((h0 - hx) * 0.9f, 1.0f, (h0 - hz) * 0.9f));
    float3 v = normalize(G.eye.xyz - p);
    float fres = 0.03f + 0.62f * pow(1.0f - clamp(dot(n, v), 0.0f, 1.0f), 4.0f);
    // Red goes first, then the rest: pale turquoise in the shallows, teal past knee height.
    float below = clamp(p.y - bed.y, 0.0f, 3.0f);
    float path = below * mix(1.0f, 1.0f / max(v.y, 0.25f), 0.5f);
    float3 clear = V3(exp(path * -2.3f), exp(path * -0.62f), exp(path * -0.70f));
    float3 r = n * (2.0f * dot(n, v)) - v;
    Glow glow = lamp_light(cells, ways, p, n, r, 60.0f, true, AIR);
    float3 light = G.sky.xyz * 0.9f + G.sun_color.xyz * (0.38f * shadow) + glow.light;
    float murk = 1.0f - exp(-path * path * 2.2f - path * 0.25f);
    float shine = shadow * smoothstep(0.03f, 0.25f, below) * exp(-below * 1.2f) * smoothstep(45.0f, 25.0f, length(G.eye.xyz - p));
    if (shine > 0.02f) { shine = shine * caustics(V2(bed.x, bed.z), AIR); }
    float3 c = under * clear * (1.0f + shine * 1.1f) * (1.0f - 0.7f * murk) + mix(V3(0.050f, 0.290f, 0.260f), V3(0.012f, 0.155f, 0.185f), clamp(below * 1.3f, 0.0f, 1.0f)) * light * murk;
    c = mix(c, sky_color(normalize(V3(r.x, max(r.y, 0.02f), r.z)), 0.0f, AIR), fres);
    float s = pow(max(dot(n, normalize(G.sun.xyz + v)), 0.0f), 260.0f);
    c = c + G.sun_color.xyz * (s * 3.0f * shadow) + glow.shine * 0.5f;
    // Foam laps at the shore in bands, rings whatever stands in the water, and flecks the crests.
    // Open, level water has none, and needn't work any out.
    float edge = min(depth, below);
    float foam = 0.0f;
    if (edge < 0.23f || h0 > 1.13f) {
        float ragged = vnoise(q * 2.6f + V2(t * 0.25f, t * -0.2f), AIR);
        float lace = vnoise(q * 7.0f + V2(t * -0.3f, t * 0.35f), AIR);
        float lap = 0.5f + 0.5f * sin(edge * 34.0f + t * 1.5f + ragged * 5.0f);
        float shore = smoothstep(0.20f, 0.02f, edge + ragged * 0.07f - 0.02f) * (0.30f + 0.70f * lap) * smoothstep(0.15f, 0.55f, lace + 0.25f * lap);
        foam = clamp(shore + smoothstep(1.13f, 1.27f, h0) * 0.40f * smoothstep(0.30f, 0.65f, lace), 0.0f, 1.0f);
        c = mix(c, light * 0.66f, foam * 0.85f);
    }
    float fog = fog_at(p, AIR);
    c = mix(c, haze_color(V3(0.0f, 0.0f, 0.0f) - v, AIR), fog);
    // The bed already has its fog, so far water fades back in only as much as it hides.
    float cover = smoothstep(0.0f, 0.04f, edge);
    return mix(under, c, cover);
}

// The bed's height from slot 2, which scene/frame.blood packs as -1.5 to 1.5 m, two samples a metre.
FN float bed_depth(TEX heights, float3 p, WORLD) {
    float h = tex(heights, V2(p.x * 2.0f + 0.5f, p.z * -2.0f + 0.5f) / (G.weather.w * 2.0f + 1.0f)).x * 3.0f - 1.5f;
    return p.y - h;
}

FN float ring_band(float r, float at, float w) { return smoothstep(w, 0.0f, fabs(r - at)); }

// Effects return premultiplied colour, so a small alpha means light is added rather than covering.
// `gap` is how far the scene lies behind the effect, in metres.
FN float4 shade_fx(float2 uv, float4 color, float4 misc, float gap, WORLD) {
    float time = G.eye.w;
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
        float body = smoothstep(0.70f, 0.94f, r) * smoothstep(1.0f, 0.95f, r);
        a = body * trail * (1.0f - age) * 1.5f;
    }
    else if (kind == 3) { a = max(0.0f, 1.0f - fabs(uv.y)) * max(0.0f, 1.0f - uv.x * uv.x) * (1.0f - age); a = a * a * 1.6f; }
    else if (kind == 4) {
        float n = vnoise(uv * 2.2f + V2(misc.z * 17.0f, age * 1.5f), AIR);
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
        float x = uv.x + (vnoise(V2(uv.y * 5.0f, misc.z * 9.0f + floor(time * 24.0f)), AIR) - 0.5f) * 0.9f;
        a = (exp(-fabs(x) * 16.0f) * 1.8f + exp(-fabs(x) * 4.0f) * 0.35f) * (1.0f - age) * smoothstep(1.0f, 0.9f, fabs(uv.y));
    }
    else if (kind == 7) { a = ring_band(r, 0.86f, 0.10f) * 0.9f + 0.10f * step(r, 0.86f) * (1.0f - age); }
    else { a = smoothstep(1.0f, 0.2f, r) * 0.45f; cover = 1.0f; }
    // Glows and dust melt into what they touch.
    if (kind == 0 || kind == 4) { a = a * smoothstep(0.0f, 0.55f, gap); }
    a = clamp(a * color.w, 0.0f, 1.0f);
    return V4(color.xyz * (a * mix(1.35f, 0.9f, cover)), a * mix(0.12f, 1.0f, cover));
}

// The fog of war hides only people. The land shows at all times, and is just a little dimmer where the player's
// side has nobody to see, with a soft edge that wavers: nothing that could be taken for the reach of a weapon. Slot 4 holds what it sees, 1 in sight, its first row in the south. This is how much of the fog lies at `p`.
FN float veil_at(TEX veil, float3 p, WORLD) {
    if (G.fwd.w <= 0.0f) { return 0.0f; }
    float2 at = V2(p.x, 0.0f - p.z);
    float t = G.eye.w;
    float2 stray = V2(vnoise(at * 0.40f + V2(t * 0.13f, 0.0f), AIR), vnoise(at * 0.40f + V2(31.0f, t * 0.11f), AIR)) - 0.5f;
    float seen = tex(veil, (at + stray * 2.6f) / G.weather.w).x;
    // The land beyond the field belongs to nobody.
    float past = max(max(0.0f - at.x, at.x - G.weather.w), max(0.0f - at.y, at.y - G.weather.w));
    return G.fwd.w * (1.0f - smoothstep(0.12f, 0.88f, seen)) * (1.0f - smoothstep(0.0f, 26.0f, past)) * (1.0f - 0.45f * fog_at(p, AIR));
}
// Night is dark enough already, so there it takes less.
FN float3 veil_tint(WORLD) { return mix(V3(0.76f, 0.79f, 0.84f), V3(0.82f, 0.84f, 0.88f), G.weather.x); }
FN float3 veiled(float3 c, float veil, WORLD) {
    if (veil <= 0.0f) { return c; }
    float l = brightness(c);
    return mix(c, mix(V3(l, l, l), c, 0.90f) * veil_tint(AIR), veil);
}
// What shows through water has its fog already, and the water brings it again.
FN float3 unveiled(float3 c, float veil, WORLD) { return veil <= 0.0f ? c : c / mix(V3(1.0f, 1.0f, 1.0f), veil_tint(AIR), veil); }

// ---- Screen passes, at half size unless they say otherwise. ----

FN float view_depth(DEPTH d, float2 uv, WORLD) { return G.screen.z * G.screen.w / (G.screen.w - depth_at(d, uv) * (G.screen.w - G.screen.z)); }

// x: how open the place is to ambient light; y: sunlit air in front of it; z: its distance.
FN float4 shade_air(DEPTH d, SHADOWS far_map, float2 uv, float2 px, float2 pixel, WORLD) {
    float z = view_depth(d, uv, AIR);
    float3 ray = view_ray(uv, AIR);
    float3 p = ray * z;
    float2 cell = floor(px);
    float dice = fract(52.9829189f * fract(dot(cell, V2(0.06711056f, 0.00583715f))));
    float open = 1.0f;
    if (z < 90.0f) {
        // The surface's direction, from whichever neighbours lie on the same surface.
        float2 ex = V2(pixel.x, 0.0f);
        float2 ey = V2(0.0f, pixel.y);
        float zl = view_depth(d, uv - ex, AIR);
        float zr = view_depth(d, uv + ex, AIR);
        float zu = view_depth(d, uv - ey, AIR);
        float zd = view_depth(d, uv + ey, AIR);
        float3 dx = fabs(zr - z) < fabs(z - zl) ? view_ray(uv + ex, AIR) * zr - p : p - view_ray(uv - ex, AIR) * zl;
        float3 dy = fabs(zd - z) < fabs(z - zu) ? view_ray(uv + ey, AIR) * zd - p : p - view_ray(uv - ey, AIR) * zu;
        float3 n = cross(dy, dx);
        n = n / max(length(n), 1e-9f);
        float reach = 1.1f;
        float2 size = V2(reach / (G.right.w * z), reach / (G.up.w * z)) * 0.5f;
        size = size * min(1.0f, 0.12f / max(size.y, 0.0001f));
        float sum = 0.0f;
        for (int k = 0; k < 8; k++) {
            float r = ((float)k + 0.5f) / 8.0f;
            float a = ((float)k * 2.3999632f) + dice * 6.2831853f;
            float2 at = uv + V2(cos(a), sin(a)) * size * r;
            float3 w = view_ray(at, AIR) * view_depth(d, at, AIR) - p;
            float far = dot(w, w);
            float fall = max(1.0f - far / (reach * reach), 0.0f);
            sum = sum + fall * max(dot(w, n) / sqrt(far + 0.0001f) - 0.12f - 0.0015f * z, 0.0f);
        }
        open = clamp(1.0f - sum * (2.6f / 8.0f), 0.0f, 1.0f);
        open = mix(open, 1.0f, smoothstep(60.0f, 90.0f, z));
    }
    // March toward the surface through the shadow map: air in the sun shines, air in shade doesn't.
    float len = length(ray);
    float reach = min(z * len, 60.0f);
    float shine = 0.0f;
    for (int k = 0; k < 7; k++) {
        float3 at = G.eye.xyz + ray * (((float)k + dice) / 7.0f * reach / len);
        float3 b = project(G.light_far[0], G.light_far[1], G.light_far[2], G.light_far[3], at).xyz;
        shine = shine + shadow_tap(far_map, V2(b.x * 0.5f + 0.5f, 0.5f - b.y * 0.5f), b.z - 0.0004f) * exp(-max(at.y, 0.0f) * 0.10f);
    }
    return V4(open, shine / 7.0f * (1.0f - exp(-reach * 0.022f)), z, 1.0f);
}

// Evens out the dice of shade_air along `step_by`, without mixing near and far.
FN float4 shade_smooth(TEX t, float2 uv, float2 step_by) {
    float4 c = tex(t, uv);
    float2 sum = V2(c.x, c.y);
    float all = 1.0f;
    for (int k = -3; k <= 3; k++) {
        if (k == 0) { continue; }
        float4 s = tex(t, uv + step_by * (float)k);
        float w = max(1.0f - fabs(s.z - c.z) / (0.04f * c.z + 0.05f), 0.0f) * (1.0f - fabs((float)k) * 0.18f);
        sum = sum + V2(s.x, s.y) * w;
        all = all + w;
    }
    return V4(sum.x / all, sum.y / all, c.z, 1.0f);
}

// Halves a picture, or quarters it the first time, when only what outshines the scene goes on.
FN float4 shade_shrink(TEX t, float2 uv, float2 pixel, float first) {
    float3 a = tex(t, uv + V2(-1.0f, -1.0f) * pixel).xyz;
    float3 b = tex(t, uv + V2(1.0f, -1.0f) * pixel).xyz;
    float3 c = tex(t, uv + V2(-1.0f, 1.0f) * pixel).xyz;
    float3 d = tex(t, uv + V2(1.0f, 1.0f) * pixel).xyz;
    if (first > 0.5f) {
        // Weighting by darkness stops single bright pixels from flickering.
        float wa = 1.0f / (1.0f + brightness(a));
        float wb = 1.0f / (1.0f + brightness(b));
        float wc = 1.0f / (1.0f + brightness(c));
        float wd = 1.0f / (1.0f + brightness(d));
        float3 m = (a * wa + b * wb + c * wc + d * wd) / (wa + wb + wc + wd);
        float l = max(m.x, max(m.y, m.z));
        return V4(m * (smoothstep(0.9f, 2.2f, l) * min(1.0f, 6.0f / max(l, 0.001f))), 1.0f);
    }
    return V4((a + b + c + d) * 0.25f, 1.0f);
}

// Doubles the smaller glow `low` and lays it over its own size.
FN float4 shade_spread(TEX low, TEX own, float2 uv, float2 pixel) {
    float3 s = tex(low, uv).xyz * 0.25f;
    s = s + (tex(low, uv + V2(pixel.x, 0.0f)).xyz + tex(low, uv - V2(pixel.x, 0.0f)).xyz + tex(low, uv + V2(0.0f, pixel.y)).xyz + tex(low, uv - V2(0.0f, pixel.y)).xyz) * 0.125f;
    s = s + (tex(low, uv + pixel).xyz + tex(low, uv - pixel).xyz + tex(low, uv + V2(pixel.x, -pixel.y)).xyz + tex(low, uv + V2(-pixel.x, pixel.y)).xyz) * 0.0625f;
    return V4(tex(own, uv).xyz + s * 0.85f, 1.0f);
}

// How far a light's mirror image is smeared on wet stone: `ratio` is the slope down to the eye over the
// slope up to the light, 1 where a still pool would show it. Streaks run long toward the eye.
FN float smeared(float ratio) {
    float e = log2(max(ratio, 0.01f));
    return exp(-e * e * 0.38f);
}

// Where wet slabs lie askew, which breaks what they mirror.
FN float2 slab_at(float2 q) { return floor(V2(q.x * 0.9f + q.y * 0.35f, q.y * 0.9f - q.x * 0.35f)); }

// The streaks that lanterns draw on the wet paving of a temple court, and in w the moon's, worked out
// on the size of `shade_air` as if nothing stood on the paving.
FN float4 court_streaks(DEPTH d, float2 uv, WORLD) {
    float4 none = V4(0.0f, 0.0f, 0.0f, 0.0f);
    float3 ray = view_ray(uv, AIR);
    if (ray.y > -0.001f) { return none; }
    float3 p = G.eye.xyz + ray * ((0.14f - G.eye.y) / ray.y);
    if (ground_cover(p, AIR).y <= 0.0f || G.eye.y < 0.2f) { return none; }
    float2 q = V2(p.x, p.z);
    float askew = hash21(slab_at(q) + 11.0f) - 0.5f + (vnoise(q * 5.0f, AIR) - 0.5f) * 0.8f;
    float2 way = q - V2(G.eye.x, G.eye.z);
    float off = max(length(way), 0.01f);
    way = way / off;
    float slope = (G.eye.y - p.y) / off;
    float3 sum = V3(0.0f, 0.0f, 0.0f);
    for (int k = 0; k < 32; k++) {
        float4 lamp = G.lamps[k * 2];
        if (lamp.w <= 0.0f) { break; }
        float2 to = V2(lamp.x, lamp.z) - q;
        float along = to.x * way.x + to.y * way.y;
        float up = lamp.y - p.y;
        if (along < 0.2f || along > 34.0f || up < 0.3f) { continue; }
        float aside = (to.x * way.y - to.y * way.x + askew * along * 0.10f) / (0.26f + 0.060f * along);
        if (fabs(aside) > 1.9f) { continue; }
        float s = exp(-aside * aside) * smeared(slope * along / up) * smoothstep(34.0f, 14.0f, along);
        // Whatever stands between the paving and the lamp dims the streak.
        for (int j = 1; j < 4; j++) {
            float3 at = mix(p, lamp.xyz, ((float)j - 0.5f * askew) * 0.17f) - G.eye.xyz;
            float far = dot(at, G.fwd.xyz);
            float2 seen = V2(dot(at, G.right.xyz) / (far * G.right.w) * 0.5f + 0.5f, 0.5f - dot(at, G.up.xyz) / (far * G.up.w) * 0.5f);
            if (far < 0.5f || seen.x < 0.0f || seen.x > 1.0f || seen.y < 0.0f || seen.y > 1.0f) { continue; }
            float gap = far - view_depth(d, seen, AIR);
            s = s * (1.0f - smoothstep(0.4f, 1.6f, gap) * smoothstep(8.0f, 6.0f, gap));
        }
        sum = sum + G.lamps[k * 2 + 1].xyz * s;
    }
    float2 moon = V2(G.sun.x, G.sun.z);
    float level = length(moon);
    float gleam = 0.0f;
    if (moon.x * way.x + moon.y * way.y > 0.0f) {
        float aside = ((moon.x * way.y - moon.y * way.x) / level + askew * 0.12f) / 0.15f;
        gleam = exp(-aside * aside) * smeared(slope * level / G.sun.y) * G.weather.x;
    }
    return V4(sum, gleam);
}

// Lays the streaks on whatever wet paving shows, broken by dry patches. `c` is the paving's colour.
FN float3 court_shine(TEX streaks, DEPTH d, float2 uv, float z, float3 c, WORLD) {
    float3 none = V3(0.0f, 0.0f, 0.0f);
    float3 p = G.eye.xyz + view_ray(uv, AIR) * z;
    float wet = ground_cover(p, AIR).y * G.weather.z;
    if (wet <= 0.0f || p.y > 0.6f || p.y < -0.2f) { return none; }
    float4 streak = tex(streaks, uv);
    // Moonlight streaks only where the moon reaches.
    float3 sum = streak.xyz + G.sun_color.xyz * (0.85f * streak.w * smoothstep(0.06f, 0.20f, brightness(c)));
    if (brightness(sum) < 0.004f) { return none; }
    // Only what lies flat: feet and lantern posts stay dry.
    float2 step_by = 1.5f / G.screen.xy;
    float2 right = uv + V2(step_by.x, 0.0f);
    float2 down = uv + V2(0.0f, step_by.y);
    float3 a = G.eye.xyz + view_ray(right, AIR) * view_depth(d, right, AIR) - p;
    float3 b = G.eye.xyz + view_ray(down, AIR) * view_depth(d, down, AIR) - p;
    float3 n = cross(b, a);
    if (n.y < 0.85f * length(n)) { return none; }
    float2 q = V2(p.x, p.z);
    float broken = (0.35f + 0.65f * hash21(slab_at(q) + 47.0f)) * smoothstep(0.28f, 0.60f, vnoise(q * 1.3f, AIR) * 0.6f + vnoise(q * 6.5f, AIR) * 0.4f);
    float slope = (G.eye.y - p.y) / max(length(q - V2(G.eye.x, G.eye.z)), 0.01f);
    float glance = 0.30f + 0.70f * pow(1.0f - clamp(slope, 0.0f, 1.0f), 2.0f);
    return sum * (1.25f * wet * broken * glance);
}

// Full size: puts the passes together, then exposes and grades. The result is linear, 0 to 1.
// `pixel` is half a pixel of `air`, and `court` is set when a temple's paving may be in view.
FN float3 shade_final(TEX scene, TEX air, TEX glow, TEX streaks, DEPTH d, float2 uv, float2 pixel, bool court, WORLD) {
    float3 c = tex(scene, uv).xyz;
    float z = view_depth(d, uv, AIR);
    // Of the four pixels of air round this one, trust those at the same distance.
    float2 sum = V2(0.0f, 0.0f);
    float all = 0.0f;
    for (int k = 0; k < 4; k++) {
        float2 o = V2(k == 0 || k == 2 ? -1.0f : 1.0f, k < 2 ? -1.0f : 1.0f);
        float4 s = tex(air, uv + o * pixel);
        float w = 1.0f / (0.02f + fabs(s.z - z) / z);
        sum = sum + V2(s.x, s.y) * w;
        all = all + w;
    }
    sum = sum / all;
    // Corners lose the sky's light and not the sun's, and haze lies in front of them.
    float sunny = smoothstep(0.05f, 0.45f, brightness(c) / max(brightness(G.sun_color.xyz), 0.01f));
    float bare = exp(-max(z - 6.0f, 0.0f) * G.fog.w);
    float3 r = c * (1.0f - (1.0f - sum.x) * mix(1.0f, 0.25f, sunny) * bare);
    if (court) { r = r + court_shine(streaks, d, uv, z, c, AIR); }
    float toward = max(dot(normalize(view_ray(uv, AIR)), G.sun.xyz), 0.0f);
    r = r + G.sun_color.xyz * (sum.y * (0.012f + 0.16f * pow(toward, 4.0f)));
    r = r + tex(glow, uv).xyz * 0.24f;
    float3 k = tonemap(r * 0.86f);
    // Cool, slightly lifted darks against warm lights.
    float l = brightness(k);
    k = mix(V3(l, l, l), k, 1.08f);
    k = k + V3(0.0035f, 0.0055f, 0.0105f) * (1.0f - l) * (1.0f - l);
    k = k * mix(V3(0.95f, 0.99f, 1.07f), V3(1.04f, 1.0f, 0.94f), smoothstep(0.02f, 0.45f, l));
    float2 off = uv - 0.5f;
    k = k * (1.0f - 0.42f * smoothstep(0.18f, 0.62f, dot(off, off)));
    return clamp(k, 0.0f, 1.0f);
}

// `s` is the sampled texture: the font's distance field, the battlefield map, a faction painting, or the fog of war.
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
    if (kind == 4) {
        float veil = smoothstep(0.22f, 0.65f, px.x / size.x);
        float foot = smoothstep(0.79f, 1.0f, px.y / size.y);
        float light = (0.045f + 0.955f * veil) * (1.0f - 0.78f * foot);
        return V4(s.xyz * s.xyz * light + color.xyz * (1.0f - light), color.w);
    }
    if (kind == 3) { return V4(s.xyz * color.xyz, color.w); }
    if (kind == 5) { return V4(color.xyz, color.w * (1.0f - smoothstep(0.12f, 0.88f, s.x))); }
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
    float most = min(size.x, size.y) * 0.5f;
    float rad = clamp(misc.y, 0.0f, most);
    float2 d = V2(fabs(c.x), fabs(c.y)) - size * 0.5f + rad;
    float2 o = V2(max(d.x, 0.0f), max(d.y, 0.0f));
    float dist = length(o) + min(max(d.x, d.y), 0.0f) - rad;
    // Below zero a circle is taken out of each corner instead, as on the signs of the temple.
    if (misc.y < 0.0f) { dist = max(dist, min(0.0f - misc.y, most) - length(d)); }
    float a = clamp(0.5f - dist, 0.0f, 1.0f);
    if (misc.z > 0.0f) { a = a * clamp(dist + misc.z + 0.5f, 0.0f, 1.0f); }
    float3 k = color.xyz * (1.0f + misc.w * (0.5f - px.y / max(size.y, 1.0f)));
    return V4(k, a * color.w);
}

)
