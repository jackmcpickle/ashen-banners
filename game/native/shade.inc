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

FN float3 tonemap(float3 c) {
    c = c * 1.05f;
    float3 r = (c * (2.51f * c + 0.03f)) / (c * (2.43f * c + 0.59f) + 0.14f);
    return clamp(r, 0.0f, 1.0f);
}

FN float3 add_fog(float3 c, float3 p, float3 eye, float3 sun, float3 sun_color, float4 fog) {
    float3 d = p - eye;
    float l = length(d);
    float3 v = d / max(l, 0.001f);
    float low = exp(-max(p.y, 0.0f) * 0.10f);
    float f = 1.0f - exp(-l * fog.w * (0.45f + 0.75f * low));
    float glow = pow(max(dot(v, sun), 0.0f), 8.0f);
    return mix(c, fog.xyz + sun_color * glow * 0.28f, f);
}

FN float3 shade_surface(float3 albedo, float3 n, float3 p, float3 eye, float mat, float glow, float flash, float shadow,
                        float3 sun, float3 sun_color, float3 sky, float3 ground, float4 fog) {
    float3 v = normalize(eye - p);
    float grain = vnoise(V2(p.x, p.z) * 2.3f + p.y * 1.7f) * 0.6f + vnoise(V2(p.x, p.z) * 9.0f + p.y * 5.0f) * 0.4f;
    float3 base = albedo * (0.86f + 0.28f * grain);
    float ndl = dot(n, sun);
    float wrap = clamp((ndl + 0.22f) / 1.22f, 0.0f, 1.0f);
    float lit = wrap * mix(1.0f, shadow, clamp(ndl * 6.0f + 0.6f, 0.0f, 1.0f));
    float3 amb = mix(ground, sky, n.y * 0.5f + 0.5f);
    float3 c = base * (sun_color * lit + amb);
    float3 h = normalize(sun + v);
    float spec = pow(max(dot(n, h), 0.0f), 36.0f) * lit;
    c = c + sun_color * spec * 0.16f;
    float rim = pow(1.0f - max(dot(n, v), 0.0f), 3.5f);
    c = c + sky * rim * 0.35f;
    float self = (mat > 0.5f && mat < 1.5f) ? 1.0f : 0.0f;
    c = mix(c, albedo * 2.1f, self);
    c = c + albedo * glow;
    c = mix(c, V3(1.9f, 1.7f, 1.4f), clamp(flash, 0.0f, 1.0f) * 0.65f);
    return tonemap(add_fog(c, p, eye, sun, sun_color, fog));
}

FN float4 shade_water(float3 p, float3 eye, float time, float shadow, float3 sun, float3 sun_color, float3 sky, float4 fog) {
    float2 q = V2(p.x, p.z);
    float2 a = q * 0.55f + V2(time * 0.35f, time * -0.22f);
    float2 b = q * 1.35f + V2(time * -0.45f, time * 0.40f);
    float e = 0.15f;
    float h0 = vnoise(a) + 0.45f * vnoise(b);
    float hx = vnoise(a + V2(e, 0.0f)) + 0.45f * vnoise(b + V2(e, 0.0f));
    float hz = vnoise(a + V2(0.0f, e)) + 0.45f * vnoise(b + V2(0.0f, e));
    float3 n = normalize(V3((h0 - hx) * 1.6f, 1.0f, (h0 - hz) * 1.6f));
    float3 v = normalize(eye - p);
    float fres = 0.05f + 0.75f * pow(1.0f - max(dot(n, v), 0.0f), 4.0f);
    float3 deep = V3(0.020f, 0.115f, 0.125f) * (0.7f + 0.6f * shadow);
    float3 c = mix(deep, sky * 1.35f, fres);
    float s = pow(max(dot(n, normalize(sun + v)), 0.0f), 160.0f);
    c = c + sun_color * s * 1.6f * shadow;
    float foam = smoothstep(1.02f, 1.22f, h0);
    c = c + V3(0.35f, 0.42f, 0.40f) * foam * (0.3f + 0.5f * shadow);
    return V4(tonemap(add_fog(c, p, eye, sun, sun_color, fog)), 0.80f + 0.18f * fres);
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
