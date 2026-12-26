// The Metal vertex and fragment functions around shade.inc. metal_host.m turns this into a string
// and compiles it at start-up, so no Xcode shader tools are needed. No # lines or quotes in here.
SHADE_SRC(
struct Vert { packed_float3 pos; packed_float3 normal; packed_float3 color; float mat; };
struct Inst { float4 row0, row1, row2, color, misc; };
struct Quad { float4 rect, uv, color, misc; };
struct Globals {
    float4x4 view_proj, light_vp;
    float4 eye, sun, sun_color, sky, ground, fog, right, up, screen;
};
struct Solid {
    float4 clip [[position]];
    float3 world;
    float3 normal;
    float3 color;
    float3 local;
    int kind [[flat]];
    float3 misc [[flat]];  // glow, flash, opacity
};
struct Fx {
    float4 clip [[position]];
    float2 uv;
    float4 color [[flat]];
    float4 misc [[flat]];
};
struct Flat {
    float4 clip [[position]];
    float2 px;
    float2 uv;
    float2 size [[flat]];
    float4 color [[flat]];
    float4 misc [[flat]];
};

static inline float3 place(Vert v, Inst i) {
    float4 p = float4(float3(v.pos), 1.0f);
    return float3(dot(i.row0, p), dot(i.row1, p), dot(i.row2, p));
}

// Where a vertex stands in its model, in metres.
static inline float3 local_of(Vert v, Inst i) {
    float3 x = float3(i.row0.x, i.row1.x, i.row2.x);
    float3 y = float3(i.row0.y, i.row1.y, i.row2.y);
    float3 z = float3(i.row0.z, i.row1.z, i.row2.z);
    return float3(v.pos) * float3(length(x), length(y), length(z));
}

static inline float3 stand(Vert v, Inst i, constant Globals &g) {
    float3 p = place(v, i);
    return p + sway(surface_of(v.mat, i.misc.z, float3(v.color)), local_of(v, i), p, g.eye.w);
}

static inline Air air_of(constant Globals &g) {
    Air a;
    a.eye = g.eye.xyz;
    a.sun = g.sun.xyz;
    a.sun_color = g.sun_color.xyz;
    a.sky = g.sky.xyz;
    a.ground = g.ground.xyz;
    a.fog = g.fog;
    a.time = g.eye.w;
    return a;
}

vertex float4 shadow_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
                       const device Inst *is [[buffer(1)]], constant Globals &g [[buffer(2)]]) {
    return g.light_vp * float4(stand(vs[id], is[n], g), 1.0f);
}

vertex Solid solid_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
                     const device Inst *is [[buffer(1)]], constant Globals &g [[buffer(2)]]) {
    Vert v = vs[id];
    Inst i = is[n];
    Solid o;
    o.world = stand(v, i, g);
    o.local = local_of(v, i);
    o.clip = g.view_proj * float4(o.world, 1.0f);
    float3 x = float3(i.row0.x, i.row1.x, i.row2.x);
    float3 y = float3(i.row0.y, i.row1.y, i.row2.y);
    float3 z = float3(i.row0.z, i.row1.z, i.row2.z);
    float3 k = float3(v.normal);
    o.normal = normalize(x * (k.x / max(dot(x, x), 1e-6f)) + y * (k.y / max(dot(y, y), 1e-6f)) + z * (k.z / max(dot(z, z), 1e-6f)));
    o.color = is_painted(v.mat) ? float3(v.color) : float3(v.color) * i.color.xyz;
    o.kind = surface_of(v.mat, i.misc.z, float3(v.color));
    o.misc = float3(i.misc.xy, i.color.w);
    return o;
}

static inline float shadow_at(float3 p, float3 n, constant Globals &g, depth2d<float> map) {
    constexpr sampler s(coord::normalized, filter::linear, address::clamp_to_edge, compare_func::less_equal);
    float4 l = g.light_vp * float4(p + n * 0.06f, 1.0f);
    float2 uv = float2(l.x * 0.5f + 0.5f, 0.5f - l.y * 0.5f);
    if (any(uv < 0.002f) || any(uv > 0.998f) || l.z >= 1.0f) { return 1.0f; }
    float sum = 0.0f;
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) { sum += map.sample_compare(s, uv + float2(i, j) / 2048.0f, l.z - 0.0010f); }
    }
    return sum / 9.0f;
}

static inline float4 lit(Solid v, constant Globals &g, depth2d<float> map) {
    float3 n = normalize(v.normal);
    float s = shadow_at(v.world, n, g, map);
    return float4(shade_surface(v.kind, v.color, n, v.local, v.world, v.misc.x, v.misc.y, s, air_of(g)), 1.0f);
}

fragment float4 solid_f(Solid v [[stage_in]], constant Globals &g [[buffer(2)]], depth2d<float> map [[texture(0)]]) { return lit(v, g, map); }

// On its own because a shader that can discard costs the GPU its hidden surface removal.
fragment float4 fade_f(Solid v [[stage_in]], constant Globals &g [[buffer(2)]], depth2d<float> map [[texture(0)]]) {
    if (v.misc.z < screen_door(v.clip.xy)) { discard_fragment(); }
    return lit(v, g, map);
}

fragment float4 water_f(Solid v [[stage_in]], constant Globals &g [[buffer(2)]], depth2d<float> map [[texture(0)]]) {
    float s = shadow_at(v.world, float3(0.0f, 1.0f, 0.0f), g, map);
    float4 c = shade_water(v.world, s, air_of(g));
    return float4(c.xyz * c.w, c.w);
}

vertex Fx fx_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
               const device Inst *is [[buffer(1)]], constant Globals &g [[buffer(2)]]) {
    Fx o;
    o.clip = g.view_proj * float4(place(vs[id], is[n]), 1.0f);
    o.uv = float3(vs[id].pos).xy;
    o.color = is[n].color;
    o.misc = is[n].misc;
    return o;
}

fragment float4 fx_f(Fx v [[stage_in]], constant Globals &g [[buffer(2)]]) { return shade_fx(v.uv, v.color, v.misc, g.eye.w); }

vertex Flat quad_v(uint id [[vertex_id]], uint n [[instance_id]], const device Quad *qs [[buffer(0)]], constant Globals &g [[buffer(2)]]) {
    Quad q = qs[n];
    float2 c = float2(id & 1, id >> 1);
    Flat o;
    o.px = c * q.rect.zw;
    o.size = q.rect.zw;
    o.uv = mix(q.uv.xy, q.uv.zw, c);
    float2 p = (q.rect.xy + o.px) / g.screen.xy;
    o.clip = float4(p.x * 2.0f - 1.0f, 1.0f - p.y * 2.0f, 0.0f, 1.0f);
    o.color = q.color;
    o.misc = q.misc;
    return o;
}

fragment float4 quad_f(Flat v [[stage_in]], texture2d<float> font [[texture(0)]], texture2d<float> chart [[texture(1)]]) {
    constexpr sampler s(coord::normalized, filter::linear, address::clamp_to_edge);
    float4 t = v.misc.x > 2.5f ? chart.sample(s, v.uv) : font.sample(s, v.uv);
    float4 c = shade_quad(v.px, v.size, v.color, v.misc, t);
    float a = saturate(c.w);
    return float4(c.xyz * a, a);
}

vertex float4 sky_v(uint id [[vertex_id]]) { return float4(id == 1 ? 3.0f : -1.0f, id == 2 ? 3.0f : -1.0f, 1.0f, 1.0f); }
fragment float4 sky_f(float4 p [[position]], constant Globals &g [[buffer(2)]], constant float &high [[buffer(3)]]) {
    float t = clamp(p.y / high * 2.0f, 0.0f, 1.0f);
    return float4(tonemap(mix(g.sky.xyz * 1.3f, g.fog.xyz, t)), 1.0f);
}
)
