// Effects with a body: ribbons, waves, drops, froth and whirlpools. Shared by both hosts like
// shade.inc, whose rules hold here too, and compiled right after it. scene/water.blood fills them in.
//
// Shapes 20 to 29 are ribbons, whose instance is not a transform but two ends to join: row0.xyz and
// row1.xyz are the middle of each end, and (row0.w, row1.w, row2.w) and row2.xyz the way from the middle
// to the upper edge at each. Ends shared by neighbours make one bent band. Their misc holds the shape,
// how far along each end lies in metres, and the second end's opacity; the first end's is the colour's.
SHADE_SRC(

FN bool is_ribbon(float shape) { return shape > 19.5f && shape < 29.5f; }
FN float3 ribbon_at(float4 row0, float4 row1, float4 row2, float2 uv) {
    float t = uv.x * 0.5f + 0.5f;
    return mix(row0.xyz, row1.xyz, t) + mix(V3(row0.w, row1.w, row2.w), row2.xyz, t) * uv.y;
}

// What lights drops and foam: the sky and the sun, as they light the river, and the magic in it.
FN float3 magic_light(WORLD) { return G.sky.xyz * 0.8f + V3(0.75f, 1.0f, 1.15f) * (brightness(G.sun_color.xyz) * 0.20f) + V3(0.08f, 0.24f, 0.34f); }

// Colour laid over the scene as thickly as `cover` says, premultiplied.
FN float4 laid(float3 c, float a, float cover) {
    float k = clamp(a, 0.0f, 1.0f);
    return V4(c * k, k * cover);
}

// A band of water that runs along itself, `u` metres from its start and `v` from -1 to 1 across.
FN float4 water_band(float u, float v, float alpha, WORLD) {
    float t = G.eye.w;
    float slow = vnoise(V2(u * 0.9f - t * 4.0f, v * 1.6f + 3.0f), AIR);
    float fast = vnoise(V2(u * 2.1f - t * 9.0f, v * 4.5f), AIR);
    float edge = fabs(v) + (slow - 0.5f) * 0.55f;
    float body = smoothstep(1.0f, 0.72f, edge);
    float strand = smoothstep(0.52f, 0.80f, slow * 0.45f + fast * 0.55f);
    float lace = smoothstep(0.50f, 0.85f, edge + (fast - 0.5f) * 0.5f);
    float white = clamp(strand * 0.55f + lace * 0.75f, 0.0f, 1.0f);
    float3 c = mix(V3(0.02f, 0.36f, 0.72f), V3(0.80f, 0.96f, 1.0f), white) * magic_light(AIR) * 1.5f;
    return laid(c, body * (0.50f + 0.48f * white) * alpha, 0.85f);
}

// A standing wave, `h` up its curling face from 0 at the foot to 1 at the lip, which is rounded foam.
FN float4 water_sheet(float u, float h, float alpha, WORLD) {
    float t = G.eye.w;
    // The lip swells and dips in soft lobes, and froth eats into it.
    float lobe = vnoise(V2(u * 0.9f, t * 1.6f), AIR);
    float froth = vnoise(V2(u * 3.2f + h * 1.5f, h * 4.0f - t * 2.6f), AIR) * 0.6f + vnoise(V2(u * 7.5f, h * 9.0f - t * 4.0f), AIR) * 0.4f;
    float top = 0.80f + 0.20f * lobe;
    float body = smoothstep(top, top - 0.22f, h + (froth - 0.5f) * 0.20f) * smoothstep(0.0f, 0.08f, h);
    // Streaks drawn up the face, leaning back along the way it came.
    float run = vnoise(V2(u * 3.4f + h * 1.8f, h * 1.6f - t * 3.0f), AIR);
    float lip = smoothstep(top - 0.52f, top - 0.16f, h + (froth - 0.5f) * 0.35f);
    float white = clamp(lip * (0.70f + 0.45f * froth) + smoothstep(0.56f, 0.80f, run) * 0.45f + smoothstep(0.20f, 0.04f, h + (froth - 0.5f) * 0.12f) * 0.6f, 0.0f, 1.0f);
    float3 c = mix(V3(0.02f, 0.34f, 0.64f), V3(0.86f, 0.97f, 1.0f), white) * magic_light(AIR) * (1.25f + 0.3f * lip * froth);
    return laid(c, body * (0.50f + 0.46f * white) * alpha, 0.88f);
}

// Water turning on the ground out to exactly `radius`. `q` is the place in metres from the middle.
FN float4 whirlpool(float2 q, float radius, float age, float alpha, WORLD) {
    float t = G.eye.w;
    float r = length(q) / radius;
    if (r > 1.0f || alpha <= 0.0f) { return V4(0.0f, 0.0f, 0.0f, 0.0f); }
    float wind = log2(r + 0.025f) * 3.1f + t * 5.0f;
    float c = cos(wind);
    float s = sin(wind);
    float2 turned = V2(q.x * c - q.y * s, q.x * s + q.y * c);
    // Four arms, by squaring twice: the cosine and sine of four times the angle.
    float2 e = turned / max(r * radius, 0.001f);
    float2 two = V2(e.x * e.x - e.y * e.y, 2.0f * e.x * e.y);
    float2 four = V2(two.x * two.x - two.y * two.y, 2.0f * two.x * two.y);
    float arm = four.y * 0.5f + 0.5f;
    // Toward the middle each arm splits into finer threads.
    float fine = four.x * four.y + 0.5f;
    float n = vnoise(turned * (2.1f + 1.6f * smoothstep(0.5f, 0.1f, r)), AIR);
    float crest = smoothstep(0.62f, 0.92f, mix(arm, fine, smoothstep(0.50f, 0.16f, r) * 0.75f) * 0.62f + n * 0.55f);
    float rim = smoothstep(0.93f, 0.975f, r) * smoothstep(1.0f, 0.985f, r);
    float heart = smoothstep(0.20f, 0.02f, r) * 0.6f;
    float white = clamp(crest * 0.8f + rim * (0.5f + 0.5f * n) + heart, 0.0f, 1.0f);
    float shade = (0.08f + 0.15f * arm * n) * smoothstep(1.0f, 0.90f, r);
    float3 k = mix(V3(0.01f, 0.30f, 0.58f), V3(0.55f, 0.90f, 1.0f), white) * magic_light(AIR) * 1.3f;
    float fade = smoothstep(0.0f, 0.12f, age) * smoothstep(1.0f, 0.62f, age);
    return laid(k, (shade * 1.5f + white * 0.44f) * fade * alpha, 0.75f);
}

// Marks are painted on the ground, whatever its shape, and never on those who stand there. Their misc
// holds the shape, age, a number of their own, and the radius. They cover rather than add, so any number of
// them together are no brighter than one.
FN bool is_mark(float shape) { return shape > 10.5f && shape < 19.5f; }

// How much of a mark the place that shows here takes: `p` is that place, and `spot` the mark's middle.
FN float takes_mark(DEPTH d, float2 uv, float3 p, float3 spot, WORLD) {
    float up = p.y - spot.y;
    if (up > 1.1f || up < -2.6f) { return 0.0f; }
    // Bodies are upright, and what's flat on top of them is high.
    float2 step_by = 1.5f / G.screen.xy;
    float2 right = uv + V2(step_by.x, 0.0f);
    float2 down = uv + V2(0.0f, step_by.y);
    float3 a = G.eye.xyz + view_ray(right, AIR) * view_depth(d, right, AIR) - p;
    float3 b = G.eye.xyz + view_ray(down, AIR) * view_depth(d, down, AIR) - p;
    float3 n = cross(b, a);
    return smoothstep(0.62f, 0.80f, n.y / max(length(n), 1e-9f)) * smoothstep(1.1f, 0.7f, up);
}

// The edge of a danger, clear, with its inside faint. `r` is 1 at the edge, and `wide` metres its line.
FN float edge_line(float r, float radius, float wide) {
    float in = (1.0f - r) * radius;
    return smoothstep(0.0f, 0.05f, in) * smoothstep(wide, wide * 0.55f, in);
}

// A dark line inside a bright one, which holds it on snow and pale stone.
FN float inner_shadow(float in, float wide) { return smoothstep(wide * 0.6f, wide * 1.1f, in) * smoothstep(wide * 2.6f, wide * 1.2f, in); }

// A zone: a double line, dashes that turn inside it, and a faint tint.
FN float4 mark_zone(float2 q, float r, float radius, float3 color, float alpha, WORLD) {
    float ang = atan2(q.y, q.x);
    float in = (1.0f - r) * radius;
    float line = edge_line(r, radius, 0.20f);
    float dash = smoothstep(0.30f, 0.36f, in) * smoothstep(0.62f, 0.56f, in) * step(0.45f, fract(ang * 5.0929582f + G.eye.w * 0.5f));
    float under = inner_shadow(in, 0.16f) * (1.0f - line);
    float a = max(line * 0.92f, max(dash * 0.55f, under * 0.42f)) + 0.10f * step(r, 1.0f) * (1.0f - max(line, dash));
    return laid(color * mix(0.55f, 0.95f, line) * (1.0f - 0.92f * under), a * alpha, 1.0f);
}

// A ring that runs outward along the ground and thins.
FN float4 mark_wave(float r, float radius, float3 color, float age, float alpha) {
    float in = (1.0f - r) * radius;
    float a = edge_line(r, radius, 0.28f) + 0.35f * smoothstep(1.3f, 0.0f, in) * step(r, 1.0f);
    return laid(color * 0.95f, a * (1.0f - age) * alpha, 1.0f);
}

// Ground that burns: a ring of fire at the edge, embers in cracks, and a molten swirl round the middle.
FN float4 mark_fire(float2 q, float r, float radius, float seed, float alpha, WORLD) {
    float t = G.eye.w;
    float in = (1.0f - r) * radius;
    float lick = vnoise(q * 2.2f + V2(t * 0.5f, seed * 7.0f - t * 0.8f), AIR) * 0.6f + vnoise(q * 5.5f - V2(t * 1.1f, t * 0.3f), AIR) * 0.4f;
    float rim = smoothstep(0.0f, 0.05f, in) * smoothstep(0.55f, 0.10f, in + (lick - 0.5f) * 0.5f);
    float swirl = log2(r * radius + 0.3f) * 1.7f - t * 0.9f;
    float2 turned = V2(q.x * cos(swirl) - q.y * sin(swirl), q.x * sin(swirl) + q.y * cos(swirl));
    float vein = 1.0f - fabs(vnoise(turned * 1.7f + seed * 3.0f, AIR) * 2.0f - 1.0f);
    float heart = smoothstep(2.3f, 0.5f, r * radius);
    float crack = smoothstep(0.86f - 0.42f * heart, 0.98f, vein) * mix(0.35f, 1.0f, heart) + smoothstep(0.75f, 0.10f, r * radius + (lick - 0.5f) * 0.6f);
    float hot = clamp(max(rim * (0.55f + 0.6f * lick), crack), 0.0f, 1.0f);
    // Red at its coolest, then orange, then yellow, over scorched ground.
    float3 c = mix(V3(0.10f, 0.015f, 0.004f), V3(1.25f, 0.30f, 0.03f), smoothstep(0.05f, 0.55f, hot));
    c = mix(c, V3(2.1f, 1.15f, 0.30f), smoothstep(0.60f, 1.0f, hot));
    float scorch = 0.14f + 0.62f * heart + 0.42f * inner_shadow(in, 0.42f);
    return laid(c, max(hot, scorch * step(r, 1.0f)) * alpha, 1.0f);
}

// Heat as a colour: scorched, red, orange, yellow, and white only at its very core.
FN float3 heat(float k) {
    float3 c = mix(V3(0.10f, 0.012f, 0.004f), V3(1.10f, 0.20f, 0.02f), smoothstep(0.0f, 0.42f, k));
    c = mix(c, V3(1.80f, 0.72f, 0.08f), smoothstep(0.35f, 0.72f, k));
    return mix(c, V3(2.30f, 1.70f, 0.75f), smoothstep(0.74f, 1.0f, k));
}

// Ground charged with lightning: a clear ring, thinner rings and curls inside it, and sparks that run out.
FN float4 mark_storm(float2 q, float r, float radius, float3 color, float seed, float alpha, WORLD) {
    float t = G.eye.w;
    float in = (1.0f - r) * radius;
    float beat = floor(t * 12.0f);
    float jag = (vnoise(q * 2.2f + V2(beat * 3.1f, seed * 11.0f), AIR) - 0.5f) * 0.32f;
    float line = edge_line(r, radius, 0.17f);
    float m = r * radius + jag;
    float rings = 0.0f;
    for (int k = 1; k < 4; k++) { rings = max(rings, smoothstep(0.085f, 0.025f, fabs(m - radius * (0.20f + 0.22f * (float)k)))); }
    float curl = fabs(vnoise(q * 0.95f + V2(seed * 7.0f, t * 0.25f), AIR) - 0.5f);
    float veins = smoothstep(0.034f, 0.008f, curl) * smoothstep(0.35f, 0.62f, vnoise(q * 0.7f + V2(0.0f, beat * 0.7f), AIR));
    float heart = smoothstep(1.1f, 0.1f, r * radius);
    float hot = clamp(max(line, max(rings * 0.80f, veins)) + heart * 0.5f, 0.0f, 1.0f);
    float under = inner_shadow(in, 0.15f) * (1.0f - line);
    float glow = smoothstep(0.20f, 0.0f, curl) * 0.10f;
    float3 c = mix(color * 0.40f, mix(color * 1.5f, V3(1.6f, 1.4f, 2.1f), smoothstep(0.90f, 1.0f, hot) * 0.7f), hot);
    return laid(c * (1.0f - 0.85f * under * (1.0f - hot)), max(max(hot * 0.95f, under * 0.40f), 0.10f * step(r, 1.0f) + glow) * alpha, 1.0f);
}

// Lightning in a band: a jagged line that jumps many times a second, with twigs that leave it.
FN float4 bolt_band(float u, float v, float3 color, float alpha, WORLD) {
    float beat = floor(G.eye.w * 20.0f) * 5.7f;
    float mid = (vnoise(V2(u * 1.5f, beat), AIR) - 0.5f) * 1.00f + (vnoise(V2(u * 5.0f, beat + 9.0f), AIR) - 0.5f) * 0.42f;
    float off = fabs(v - mid);
    // A twig starts wherever its own noise crosses the bolt, and wanders off to one side.
    float side = vnoise(V2(u * 0.9f, beat + 31.0f), AIR) > 0.5f ? 1.0f : -1.0f;
    float part = fract(u * 0.8f);
    float twig = fabs(v - mid - side * part * 0.75f - (vnoise(V2(u * 6.0f, beat + 17.0f), AIR) - 0.5f) * 0.30f) + part * 0.05f;
    float core = smoothstep(0.115f, 0.035f, off) + smoothstep(0.075f, 0.022f, twig) * smoothstep(1.0f, 0.5f, part) * 0.75f;
    float halo = exp(-off * 5.0f) * 0.95f + exp(-twig * 9.0f) * 0.45f * (1.0f - part);
    float edge = smoothstep(1.0f, 0.75f, fabs(v));
    float a = clamp(core + halo * 0.62f, 0.0f, 1.0f) * edge * alpha;
    return laid(mix(color * 1.5f, V3(2.1f, 2.0f, 2.5f), smoothstep(0.55f, 1.0f, core)), a, 0.85f);
}

// Wind made visible: a few soft pale lines in a band.
FN float4 wind_band(float u, float v, float3 color, float alpha, WORLD) {
    float slow = vnoise(V2(u * 0.7f - G.eye.w * 2.0f, v * 1.5f), AIR);
    float lines = vnoise(V2(u * 0.5f - G.eye.w * 1.5f, v * 5.0f + slow), AIR);
    float a = smoothstep(1.0f, 0.2f, fabs(v)) * smoothstep(0.38f, 0.66f, lines) * (0.55f + 0.45f * slow);
    return laid(color * magic_light(AIR) * 1.15f, a * alpha, 0.80f);
}

// Ground split by a blow: jagged cracks out from the middle, molten at first, then cooling to black.
FN float4 mark_cracks(float2 q, float r, float radius, float age, float seed, float alpha, WORLD) {
    float m = r * radius;
    float front = radius * smoothstep(-0.02f, 0.16f, age);
    if (m > front) { return V4(0.0f, 0.0f, 0.0f, 0.0f); }
    float turn = atan2(q.y, q.x) * 0.15915494f + 0.5f;
    float best = 9.0f;
    for (int k = 0; k < 2; k++) {
        // Nine great cracks, and between them finer ones that start further out.
        float n = k == 0 ? 9.0f : 21.0f;
        float jag = (vnoise(V2(m * 1.3f, seed * 9.0f + (float)k * 5.0f), AIR) - 0.5f) * 0.9f;
        float at = turn * n + jag;
        float cell = floor(at);
        float mine = hash21(V2(cell - n * floor(cell / n), seed * 31.0f + (float)k));
        float bend = (vnoise(V2(m * 2.6f, mine * 40.0f), AIR) - 0.5f) * 0.75f;
        float off = fabs(at - cell - 0.5f + bend) / n * 6.2831853f * max(m, 0.15f);
        float ends = radius * (k == 0 ? 0.72f + 0.28f * mine : 0.45f + 0.50f * mine);
        float wide = (k == 0 ? 0.15f : 0.06f) * smoothstep(ends, ends * 0.35f, m) + 0.004f;
        off = off / wide + (m > ends ? 9.0f : 0.0f) + (k == 1 && m < radius * 0.22f ? 9.0f : 0.0f);
        best = min(best, off);
    }
    float hot = smoothstep(1.35f, 0.25f, age) * smoothstep(1.25f, 0.35f, best) * (0.75f + 0.5f * vnoise(q * 2.0f + G.eye.w, AIR));
    float dark = smoothstep(2.4f, 1.0f, best);
    float rim = edge_line(r, radius, 0.16f) * smoothstep(0.9f, 0.2f, age);
    float3 c = mix(V3(0.030f, 0.022f, 0.016f), heat(min(hot, 1.0f)), clamp(hot * 1.4f, 0.0f, 1.0f));
    c = mix(c, V3(1.25f, 0.62f, 0.14f), rim * (1.0f - hot));
    float glow = smoothstep(5.0f, 1.0f, best) * smoothstep(0.55f, 0.0f, age) * 0.35f;
    c = mix(V3(1.0f, 0.38f, 0.05f), c, clamp(max(dark, rim) * 1.2f, 0.0f, 1.0f));
    return laid(c, max(max(dark * 0.88f, rim * 0.8f), glow) * alpha, 1.0f);
}

// Red silk: a soft body with bright threads, frayed at its edges.
FN float4 silk_band(float u, float v, float3 color, float alpha, WORLD) {
    float t = G.eye.w;
    float slow = vnoise(V2(u * 1.1f - t * 2.0f, v * 1.3f), AIR);
    float fine = vnoise(V2(u * 2.0f - t * 3.5f, v * 6.0f + slow * 2.0f), AIR);
    float edge = fabs(v) + (slow - 0.5f) * 0.7f;
    float body = smoothstep(1.0f, 0.35f, edge);
    float strand = smoothstep(0.58f, 0.86f, fine);
    float3 c = mix(color * 0.50f, color * 1.6f + V3(0.25f, 0.08f, 0.06f), strand);
    return laid(c, body * (0.66f + 0.32f * strand) * alpha, 0.92f);
}

// A tongue of fire that runs along itself and is eaten away as it fades.
FN float4 flame_band(float u, float v, float alpha, WORLD) {
    float t = G.eye.w;
    float slow = vnoise(V2(u * 1.2f - t * 3.2f, v * 1.2f + 4.0f), AIR);
    float fast = vnoise(V2(u * 3.0f - t * 7.0f, v * 3.0f), AIR);
    float n = slow * 0.6f + fast * 0.4f;
    float core = 1.0f - fabs(v + (slow - 0.5f) * 0.6f);
    float k = core * 0.95f + (n - 0.5f) * 0.9f - (1.0f - clamp(alpha, 0.0f, 1.0f)) * 0.85f;
    return laid(heat(clamp(k * 0.98f, 0.0f, 1.0f)), smoothstep(0.04f, 0.26f, k) * min(alpha * 3.0f, 1.0f), 0.90f);
}

// A streak left by speed: a clean bright line with a coloured edge.
FN float4 speed_band(float u, float v, float3 color, float alpha, WORLD) {
    float n = vnoise(V2(u * 0.8f, v * 2.0f + 7.0f), AIR);
    float line = smoothstep(1.0f, 0.15f, fabs(v)) * (0.55f + 0.7f * n);
    float core = smoothstep(0.45f, 0.0f, fabs(v)) * smoothstep(0.35f, 0.9f, alpha);
    return laid(mix(color * 1.3f, V3(1.7f, 1.35f, 1.15f), core * 0.75f), line * alpha, 0.85f);
}

// One arrow of the Black Rain, `k` from 0 at the end of its trail to 1 at its point: black, with an edge of
// violet fire, and `trail` of the same smoking off behind it.
FN float4 dark_arrow(float k, float v, float seed, float trail, float alpha, WORLD) {
    // The arrow is the last two fifths; the rest is trail.
    float a = (k - 0.60f) / 0.40f;
    float side = fabs(v);
    float shaft = step(0.0f, a) * (0.10f + 0.30f * smoothstep(0.30f, 0.22f, a) * smoothstep(0.0f, 0.08f, a));
    float head = step(0.76f, a) * 0.62f * (1.0f - a) / 0.24f;
    float wide = max(shaft * step(a, 0.80f), head);
    float body = smoothstep(wide + 0.05f, wide - 0.05f, side) * step(0.01f, wide);
    float flame = vnoise(V2(k * 9.0f - G.eye.w * 7.0f, seed * 17.0f + v * 1.5f), AIR);
    float rim = exp(-max(side - wide, 0.0f) * 5.5f) * smoothstep(-0.10f, 0.05f, a) * smoothstep(1.02f, 0.96f, a);
    float tail = smoothstep(0.0f, 0.60f, k) * smoothstep(0.66f, 0.56f, k) * smoothstep(0.75f, 0.0f, side + (flame - 0.5f) * 0.7f) * trail;
    float glow = clamp(max(rim * (0.55f + 0.5f * flame), tail * (0.45f + 0.6f * flame)), 0.0f, 1.0f) * smoothstep(1.0f, 0.7f, side);
    float3 c = mix(V3(0.85f, 0.32f, 2.10f), V3(0.020f, 0.012f, 0.035f), body);
    return laid(c, max(body, glow * 0.85f) * alpha, 0.95f);
}

// A feather flying point first along uv.x.
FN float4 quill(float2 uv, float3 color, float age, float alpha) {
    float x = uv.x * 0.5f + 0.5f;
    float wide = smoothstep(0.0f, 0.30f, x) * smoothstep(1.0f, 0.55f, x);
    float vane = smoothstep(wide, wide - 0.22f, fabs(uv.y)) * step(0.01f, wide);
    float shaft = smoothstep(0.14f, 0.05f, fabs(uv.y)) * smoothstep(0.0f, 0.04f, x);
    float barb = 0.80f + 0.20f * sin((x * 1.0f - fabs(uv.y) * 0.22f) * 70.0f);
    float3 c = mix(color * barb * 1.15f, color * 0.6f + 0.55f, shaft * 0.7f);
    return laid(c, max(vane, shaft * 0.8f) * smoothstep(1.0f, 0.75f, age) * alpha, 0.95f);
}

// A spirit of fire: head, shoulders and a tail that wavers away. `uv.y` 1 is above its head.
FN float4 spirit(float2 uv, float3 color, float age, float seed, float alpha, WORLD) {
    float t = G.eye.w;
    float low = clamp((0.55f - uv.y) / 1.5f, 0.0f, 1.0f);
    float x = uv.x + sin(uv.y * 3.6f + t * 2.6f + seed * 20.0f) * 0.34f * low * low;
    float head = smoothstep(0.21f, 0.13f, length(V2(x, (uv.y - 0.66f) * 0.82f)));
    float wide = uv.y > 0.46f ? 0.0f : mix(0.40f, 0.04f, pow(low, 0.75f)) * smoothstep(0.46f, 0.24f, uv.y);
    float body = smoothstep(wide + 0.05f, wide - 0.05f, fabs(x)) * step(0.01f, wide) * smoothstep(-1.0f, -0.55f, uv.y);
    float neck = smoothstep(0.10f, 0.05f, fabs(x)) * smoothstep(0.36f, 0.42f, uv.y) * smoothstep(0.60f, 0.50f, uv.y);
    // One arm reaches up toward the flame.
    float2 h = V2(x - 0.24f - (uv.y - 0.25f) * 0.55f, uv.y - 0.42f);
    float arm = smoothstep(0.075f, 0.030f, fabs(h.x)) * smoothstep(0.34f, 0.24f, fabs(h.y));
    float shape = max(max(head, arm), max(body, neck));
    float silk = vnoise(V2(x * 5.0f + seed * 9.0f, uv.y * 2.2f - t * 1.6f), AIR);
    float edge = shape * (1.0f - shape) * 4.0f;
    float a = shape * (0.62f + 0.35f * silk) + edge * 0.4f;
    a = a * smoothstep(0.0f, 0.18f, age) * smoothstep(1.0f, 0.60f, age);
    return laid(mix(color, V3(2.2f, 1.35f, 0.45f), clamp(head * 0.45f + silk * 0.35f - edge * 0.5f, 0.0f, 1.0f)), a * alpha, 0.90f);
}

// `at` is the place on the screen, `spot` the middle of the effect, and `behind` the place the scene shows here.
// `plain`, `magic` and `marks` say which kinds it may be: those of shade_fx, those with a body, and those
// on the ground. Metal builds a shader for each, so that mist needn't carry the weight of fire.
FN bool is_magic(float shape) { return shape > 8.5f && !is_mark(shape); }
FN float4 shade_effect(bool plain, bool magic, bool marks, DEPTH d, float2 at, float2 uv, float4 color, float4 misc, float gap, float3 spot, float3 behind, WORLD) {
    int kind = (int)(misc.x + 0.5f);
    if (plain && kind < 9) { return shade_fx(uv, color, misc, gap, AIR); }
    float t = uv.x * 0.5f + 0.5f;
    if (magic && kind == 20) { return water_band(mix(misc.y, misc.z, t), uv.y, mix(color.w, misc.w, t) * smoothstep(0.0f, 0.25f, gap), AIR); }
    if (magic && kind == 21) { return water_sheet(mix(misc.y, misc.z, t), mix(color.x, color.y, uv.y * 0.5f + 0.5f), mix(color.w, misc.w, t) * smoothstep(0.0f, 0.20f, gap), AIR); }
    if (marks && is_mark(misc.x)) {
        float2 q = V2(behind.x - spot.x, behind.z - spot.z);
        float off = length(q) / misc.w;
        if (off > 1.0f) { return V4(0.0f, 0.0f, 0.0f, 0.0f); }
        float a = color.w * takes_mark(d, at, behind, spot, AIR);
        if (a <= 0.0f) { return V4(0.0f, 0.0f, 0.0f, 0.0f); }
        if (kind == 11) { return whirlpool(q, misc.w, misc.y, a, AIR); }
        if (kind == 12) { return mark_zone(q, off, misc.w, color.xyz, a, AIR); }
        if (kind == 13) { return mark_wave(off, misc.w, color.xyz, misc.y, a); }
        if (kind == 16) { return mark_storm(q, off, misc.w, color.xyz, misc.z, a, AIR); }
        if (kind == 15) { return mark_cracks(q, off, misc.w, misc.y, misc.z, a, AIR); }
        return mark_fire(q, off, misc.w, misc.z, a, AIR);
    }
    if (!magic) { return V4(0.0f, 0.0f, 0.0f, 0.0f); }
    if (kind == 27) { return dark_arrow(mix(misc.y, misc.z, t), uv.y, color.y, color.x, misc.w, AIR); }
    if (kind > 21 && kind < 27) {
        float u = mix(misc.y, misc.z, t);
        float a = mix(color.w, misc.w, t) * smoothstep(0.0f, 0.25f, gap);
        if (kind == 22) { return silk_band(u, uv.y, color.xyz, a, AIR); }
        if (kind == 23) { return flame_band(u, uv.y, a, AIR); }
        if (kind == 25) { return bolt_band(u, uv.y, color.xyz, a, AIR); }
        if (kind == 26) { return wind_band(u, uv.y, color.xyz, a, AIR); }
        return speed_band(u, uv.y, color.xyz, a, AIR);
    }
    if (kind == 31) { return quill(uv, color.xyz, misc.y, color.w); }
    if (kind == 30) { return spirit(uv, color.xyz, misc.y, misc.z, color.w * smoothstep(0.0f, 0.3f, gap), AIR); }
    float r = length(uv);
    if (kind == 9) {
        // A drop: dark in the middle, bright at the rim, with a glint.
        float a = smoothstep(1.0f, 0.75f, r) * smoothstep(1.0f, 0.75f, misc.y);
        float glint = smoothstep(0.45f, 0.10f, length(uv - V2(-0.30f, 0.35f)));
        return laid(color.xyz * magic_light(AIR) * (0.75f + 0.8f * r * r + 1.8f * glint), a * color.w, 0.85f);
    }
    if (kind == 10) {
        // Froth, eaten away as it ages.
        float n = vnoise(uv * 2.4f + V2(misc.z * 17.0f, misc.y * 0.8f), AIR) * 0.6f + vnoise(uv * 6.0f + V2(misc.z * 31.0f, 0.0f), AIR) * 0.4f;
        float a = smoothstep(0.0f, 0.22f, n - 0.18f - r * r * 0.45f - misc.y * 0.36f) * smoothstep(0.0f, 0.35f, gap);
        return laid(color.xyz * magic_light(AIR) * (0.80f + 0.45f * (uv.y * 0.5f + 0.5f)), a * color.w * smoothstep(1.0f, 0.7f, misc.y), 0.9f);
    }
    return V4(0.0f, 0.0f, 0.0f, 0.0f);
}

)
