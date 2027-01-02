// The Metal vertex and fragment functions around shade.inc. metal_host.m turns this into a string
// and compiles it at start-up, so no Xcode shader tools are needed. No # lines or quotes in here.
SHADE_SRC(
struct Vert { packed_float3 pos; packed_float3 normal; packed_float3 color; float mat; };
struct Inst { float4 row0, row1, row2, color, misc; };
struct Point { packed_float3 pos; char4 normal; uchar4 color, surface, bones, weights; };
struct Bone { float4 row0, row1, row2; };
struct Body { float4 color, misc; uint bone, bones; uint2 spare; };
struct Quad { float4 rect, uv, color, misc; };
struct Solid {
    float4 clip [[position]];
    float3 world;
    float3 normal;
    float3 color;
    float3 local;
    int kind [[flat]];
    float opacity [[flat]];
    float3 misc [[flat]];  // glow, flash, champion rim
    float3 finish;         // baked occlusion, gloss, glow
    float2 uv;
    float moss;
};
struct Fx {
    float4 clip [[position]];
    float3 world;
    float3 spot [[flat]];  // the middle of the effect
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

static inline float3 stand(Vert v, Inst i, constant Globals &G) {
    float3 p = place(v, i);
    return p + sway(surface_of(v.mat, i.misc.z, float3(v.color)), local_of(v, i), p, G.eye.w);
}

static inline float4 seen(constant float4 *m, float3 p) { return project(m[0], m[1], m[2], m[3], p); }

// A bone for one vertex: up to four of its body's, blended.
static inline Bone bend(Point v, Body b, const device Bone *bones) {
    Bone a = bones[b.bone + v.bones.x];
    if (v.weights.x == 255) { return a; }
    float4 w = float4(v.weights) / 255.0f;
    Bone o = { a.row0 * w.x, a.row1 * w.x, a.row2 * w.x };
    for (int k = 1; k < 4 && v.weights[k] > 0; k++) {
        Bone c = bones[b.bone + v.bones[k]];
        o.row0 += c.row0 * w[k];
        o.row1 += c.row1 * w[k];
        o.row2 += c.row2 * w[k];
    }
    return o;
}

// The world place of a model's vertex. `local` receives its place in the model, in metres.
static inline float3 stand(Point v, Bone b, constant Globals &G, thread float3 &local) {
    float4 p = float4(float3(v.pos), 1.0f);
    float3 at = float3(dot(b.row0, p), dot(b.row1, p), dot(b.row2, p));
    local = p.xyz * float3(length(float3(b.row0.x, b.row1.x, b.row2.x)), length(float3(b.row0.y, b.row1.y, b.row2.y)), length(float3(b.row0.z, b.row1.z, b.row2.z)));
    return at + sway(surface_of_point(v.surface.x), local, at, G.eye.w);
}

vertex float4 shadow_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
                       const device Inst *is [[buffer(1)]], constant Globals &G [[buffer(2)]], constant uint &wide [[buffer(3)]]) {
    float3 p = stand(vs[id], is[n], G);
    return wide ? seen(G.light_far, p) : seen(G.light_vp, p);
}

vertex float4 shadow_body_v(uint id [[vertex_id]], uint n [[instance_id]], const device Point *vs [[buffer(0)]], const device Body *is [[buffer(1)]],
                            constant Globals &G [[buffer(2)]], constant uint &wide [[buffer(3)]], const device Bone *bones [[buffer(4)]]) {
    float3 local;
    float3 p = stand(vs[id], bend(vs[id], is[n], bones), G, local);
    return wide ? seen(G.light_far, p) : seen(G.light_vp, p);
}

static inline Solid body(Point v, Body i, const device Bone *bones, constant Globals &G) {
    Bone b = bend(v, i, bones);
    Solid o;
    o.world = stand(v, b, G, o.local);
    o.clip = seen(G.view_proj, o.world);
    float3 k = float3(v.normal.xyz);
    float3 x = float3(b.row0.x, b.row1.x, b.row2.x);
    float3 y = float3(b.row0.y, b.row1.y, b.row2.y);
    float3 z = float3(b.row0.z, b.row1.z, b.row2.z);
    o.normal = normalize(x * (k.x / max(dot(x, x), 1e-6f)) + y * (k.y / max(dot(y, y), 1e-6f)) + z * (k.z / max(dot(z, z), 1e-6f)));
    o.color = dyed(float3(v.color.xyz) / 255.0f, i.color.xyz, float(v.surface.y) / 255.0f);
    o.kind = surface_of_point(v.surface.x);
    o.opacity = i.color.w;
    o.misc = i.misc.xyw;
    o.finish = float3(float(v.color.w) / 255.0f, float(v.surface.z) / 256.0f, float(v.surface.w) / 255.0f);
    o.uv = float2(0.0f);
    o.moss = 0.0f;
    return o;
}

vertex Solid body_v(uint id [[vertex_id]], uint n [[instance_id]], const device Point *vs [[buffer(0)]], const device Body *is [[buffer(1)]],
                    constant Globals &G [[buffer(2)]], const device Bone *bones [[buffer(4)]]) {
    return body(vs[id], is[n], bones, G);
}

// A textured model: `span` stretches the texture coordinate, its second number is above 0 if the
// vertices are painted (see ab_painted), and the colour is only the dye and the paint.
vertex Solid dressed_v(uint id [[vertex_id]], uint n [[instance_id]], const device Point *vs [[buffer(0)]], const device Body *is [[buffer(1)]],
                       constant Globals &G [[buffer(2)]], const device Bone *bones [[buffer(4)]], constant float2 &span [[buffer(5)]]) {
    Point v = vs[id];
    Body i = is[n];
    Solid o = body(v, i, bones, G);
    o.uv = float2(as_type<ushort2>(v.color)) / 65535.0f * span.x;
    o.color = mix(float3(1.0f), i.color.xyz, float(v.surface.y) / 255.0f);
    o.finish.x = float(max(v.normal.w, char(0))) / 127.0f;
    if (span.y > 0.0f) {
        o.color = dyed(float3(v.bones.yzw) / 255.0f, i.color.xyz, float(v.surface.y) / 255.0f);
        o.moss = float(v.weights.y) / 255.0f;
    }
    return o;
}

vertex Solid solid_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
                     const device Inst *is [[buffer(1)]], constant Globals &G [[buffer(2)]]) {
    Vert v = vs[id];
    Inst i = is[n];
    Solid o;
    o.world = stand(v, i, G);
    o.local = local_of(v, i);
    o.clip = seen(G.view_proj, o.world);
    float3 x = float3(i.row0.x, i.row1.x, i.row2.x);
    float3 y = float3(i.row0.y, i.row1.y, i.row2.y);
    float3 z = float3(i.row0.z, i.row1.z, i.row2.z);
    float3 k = float3(v.normal);
    o.normal = normalize(x * (k.x / max(dot(x, x), 1e-6f)) + y * (k.y / max(dot(y, y), 1e-6f)) + z * (k.z / max(dot(z, z), 1e-6f)));
    o.color = is_painted(v.mat) ? float3(v.color) : float3(v.color) * i.color.xyz;
    o.kind = surface_of(v.mat, i.misc.z, float3(v.color));
    o.opacity = i.color.w;
    o.misc = i.misc.xyw;
    o.finish = float3(1.0f, 0.5f, 0.0f);
    o.uv = float2(0.0f);
    o.moss = 0.0f;
    return o;
}

// Set when a pipeline is built. See shade_surface.
constant bool FOR_PERSON [[function_constant(0)]];
constant bool FOR_PLACE [[function_constant(1)]];

// Bodies come and go as a whole, so the fog of war lies on everything else.
static inline float3 fogged(Solid v, TEX veil, WORLD, float3 c) { return FOR_PLACE && v.misc.z < 0.5f ? veiled(c, veil_at(veil, v.world, AIR), AIR) : c; }

static inline float3 lit(Solid v, SHADOWS near_map, SHADOWS far_map, CELLS cells, CELLS ways, TEX veil, WORLD) {
    float3 n = normalize(v.normal);
    return fogged(v, veil, AIR, shade_surface(v.kind, v.color, n, v.local, v.world, v.misc, v.finish, 1.0f, FOR_PERSON, FOR_PLACE, meets_sun(v.kind, n, AIR) ? sun_at(near_map, far_map, v.world, n, is_close(v.world, AIR), AIR) : 1.0f, cells, ways, AIR));
}

fragment float4 solid_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]]) { return float4(lit(v, a, b, cells, ways, veil, AIR), 1.0f); }

// Fading by the samples of a pixel: a quarter of it at a time, and the screen door only settles what lies between two
// quarters, so that its pattern is four times fainter.
struct Thin { float4 color [[color(0)]]; uint mask [[sample_mask]]; };
static inline uint thinned(Solid v) {
    int on = int(v.opacity * 4.0f + 1.0f - screen_door(v.clip.xy));
    if (on <= 0) { discard_fragment(); }
    return on >= 4 ? 15u : (1u << uint(on)) - 1u;
}

// On its own because a shader that can discard costs the GPU its hidden surface removal.
fragment Thin fade_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]]) {
    uint mask = thinned(v);
    return { float4(lit(v, a, b, cells, ways, veil, AIR), 1.0f), mask };
}


static inline float3 dressed(Solid v, SHADOWS near_map, SHADOWS far_map, CELLS cells, CELLS ways, TEX paint, TEX bumps, TEX open, TEX veil, WORLD) {
    constexpr sampler s(coord::normalized, filter::linear, mip_filter::linear, address::repeat, max_anisotropy(4));
    float3 n = normalize(v.normal);
    float2 tilt = bumps.sample(s, v.uv).xy * 2.0f - 1.0f;
    float3 bent = tilted(n, tilt, dfdx(v.world), dfdy(v.world), dfdx(v.uv), dfdy(v.uv));
    v.finish.x *= open.sample(s, v.uv).x;
    float4 t = paint.sample(s, v.uv);
    // Snow lies on the leaves of a far crown and not between them.
    if (v.kind == 8) { v.finish.x *= 0.45f + 0.55f * t.w; }
    return fogged(v, veil, AIR, shade_surface(v.kind, mossy(v.color * (v.kind == 8 ? crown_color(t) : t.xyz), v.moss), bent, v.local, v.world, v.misc, v.finish, 0.0f, FOR_PERSON, FOR_PLACE, meets_sun(v.kind, n, AIR) ? sun_at(near_map, far_map, v.world, n, is_close(v.world, AIR), AIR) : 1.0f, cells, ways, AIR));
}

fragment float4 dressed_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]],
                          TEX paint [[texture(6)]], TEX bumps [[texture(7)]], TEX open [[texture(8)]]) { return float4(dressed(v, a, b, cells, ways, paint, bumps, open, veil, AIR), 1.0f); }

fragment Thin dressed_fade_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]],
                               TEX paint [[texture(6)]], TEX bumps [[texture(7)]], TEX open [[texture(8)]]) {
    uint mask = thinned(v);
    return { float4(dressed(v, a, b, cells, ways, paint, bumps, open, veil, AIR), 1.0f), mask };
}

// Cut-outs. In the shadow maps a hole is a hole; on screen the edge is spread over the samples of a pixel.
struct Hole { float4 clip [[position]]; float2 uv; };
vertex Hole shadow_cut_v(uint id [[vertex_id]], uint n [[instance_id]], const device Point *vs [[buffer(0)]], const device Body *is [[buffer(1)]],
                         constant Globals &G [[buffer(2)]], constant uint &wide [[buffer(3)]], const device Bone *bones [[buffer(4)]], constant float2 &span [[buffer(5)]]) {
    float3 local;
    float3 p = stand(vs[id], bend(vs[id], is[n], bones), G, local);
    Hole o;
    o.clip = wide ? seen(G.light_far, p) : seen(G.light_vp, p);
    o.uv = float2(as_type<ushort2>(vs[id].color)) / 65535.0f * span.x;
    return o;
}
fragment void shadow_cut_f(Hole v [[stage_in]], TEX paint [[texture(6)]]) {
    constexpr sampler s(coord::normalized, filter::linear, mip_filter::linear, address::repeat);
    if (paint.sample(s, v.uv).w < 0.5f) { discard_fragment(); }
}

static inline float4 cut(Solid v, SHADOWS near_map, SHADOWS far_map, CELLS cells, CELLS ways, TEX paint, TEX veil, WORLD) {
    constexpr sampler s(coord::normalized, filter::linear, mip_filter::linear, address::repeat, max_anisotropy(4));
    float4 t = paint.sample(s, v.uv);
    float a = saturate((t.w - 0.5f) / max(fwidth(t.w), 0.001f) + 0.5f);
    if (a < 0.1f) { discard_fragment(); }
    float3 n = normalize(v.normal);
    return float4(fogged(v, veil, AIR, shade_surface(v.kind, mossy(v.color * leaf_color(t), v.moss), n, v.local, v.world, v.misc, v.finish, 0.0f, false, true, sun_at(near_map, far_map, v.world, n, is_close(v.world, AIR), AIR), cells, ways, AIR)), a);
}
fragment float4 cut_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]],
                      TEX paint [[texture(6)]]) { return cut(v, a, b, cells, ways, paint, veil, AIR); }
// Its edges are spread over the samples by its alpha already, so its fading goes the same way.
fragment float4 cut_fade_f(Solid v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX veil [[texture(12)]],
                           TEX paint [[texture(6)]]) {
    float show = v.opacity + (0.5f - screen_door(v.clip.xy)) * 0.25f * saturate(4.0f * (1.0f - v.opacity));
    if (show <= 0.0f) { discard_fragment(); }
    float4 c = cut(v, a, b, cells, ways, paint, veil, AIR);
    return float4(c.xyz, c.w * saturate(show));
}

// Water and effects go over the finished solids, so they can see how far behind them those lie, and
// compare depths themselves. `size` starts with the width and height of the scene. BENEATH is the colour
// under the water: metal_host.m defines it as the pixel itself, or a copy where a GPU can't read that.
fragment float4 water_f(Solid v [[stage_in]], BENEATH, constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], CELLS cells [[texture(9)]], CELLS ways [[texture(10)]], constant float4 &size [[buffer(3)]],
                        SHADOWS a [[texture(0)]], SHADOWS b [[texture(1)]], TEX heights [[texture(2)]], DEPTH d [[texture(3)]], TEX veil [[texture(12)]]) {
    float2 uv = v.clip.xy / size.xy;
    float z = view_depth(d, uv, AIR);
    float4 under = BENEATH_AT(v.clip.xy);
    if (dot(v.world - G.eye.xyz, G.fwd.xyz) > z) { return under; }
    float s = sun_at(a, b, v.world, float3(0.0f, 1.0f, 0.0f), false, AIR);
    float fog = veil_at(veil, v.world, AIR);
    return float4(veiled(shade_water(v.world, unveiled(under.xyz, fog, AIR), G.eye.xyz + view_ray(uv, AIR) * z, bed_depth(heights, v.world, AIR), s, cells, ways, AIR), fog, AIR), 1.0f);
}

vertex Fx fx_v(uint id [[vertex_id]], uint n [[instance_id]], const device Vert *vs [[buffer(0)]],
               const device Inst *is [[buffer(1)]], constant Globals &G [[buffer(2)]]) {
    Fx o;
    Inst i = is[n];
    o.uv = float3(vs[id].pos).xy;
    o.world = is_ribbon(i.misc.x) ? ribbon_at(i.row0, i.row1, i.row2, o.uv) : place(vs[id], i);
    o.spot = float3(i.row0.w, i.row1.w, i.row2.w);
    o.clip = seen(G.view_proj, o.world);
    o.color = is[n].color;
    o.misc = is[n].misc;
    return o;
}

// Which of the three families of effects a pipeline is for: 0 plain, 1 magic, 2 marks.
constant int FOR_FAMILY [[function_constant(3)]];

fragment float4 fx_f(Fx v [[stage_in]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], constant float4 &size [[buffer(3)]], DEPTH d [[texture(3)]]) {
    float2 uv = v.clip.xy / size.xy;
    float z = view_depth(d, uv, AIR);
    float gap = z - dot(v.world - G.eye.xyz, G.fwd.xyz);
    // Marks lie on the ground, even where that rises through their square.
    if (gap < 0.0f && !is_mark(v.misc.x)) { return float4(0.0f); }
    return shade_effect(FOR_FAMILY == 0, FOR_FAMILY == 1, FOR_FAMILY == 2, d, uv, v.uv, v.color, v.misc, gap, v.spot, G.eye.xyz + view_ray(uv, AIR) * z, AIR);
}

vertex Flat quad_v(uint id [[vertex_id]], uint n [[instance_id]], const device Quad *qs [[buffer(0)]], constant Globals &G [[buffer(2)]]) {
    Quad q = qs[n];
    float2 c = float2(id & 1, id >> 1);
    Flat o;
    o.px = c * q.rect.zw;
    o.size = q.rect.zw;
    o.uv = mix(q.uv.xy, q.uv.zw, c);
    float2 p = (q.rect.xy + o.px) / G.screen.xy;
    o.clip = float4(p.x * 2.0f - 1.0f, 1.0f - p.y * 2.0f, 0.0f, 1.0f);
    o.color = q.color;
    o.misc = q.misc;
    return o;
}

fragment float4 quad_f(Flat v [[stage_in]], texture2d<float> font [[texture(0)]], texture2d<float> chart [[texture(1)]], texture2d<float> veil [[texture(2)]]) {
    constexpr sampler s(coord::normalized, filter::linear, address::clamp_to_edge);
    float4 t = v.misc.x > 4.5f ? veil.sample(s, v.uv) : v.misc.x > 2.5f ? chart.sample(s, v.uv) : font.sample(s, v.uv);
    float4 c = shade_quad(v.px, v.size, v.color, v.misc, t);
    float a = saturate(c.w);
    return float4(c.xyz * a, a);
}

// Fills the grid of lamp light.
kernel void cells_k(uint3 id [[thread_position_in_grid]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]],
                    texture3d<float, access::write> light [[texture(0)]], texture3d<float, access::write> ways [[texture(1)]]) {
    Cell c = shade_cell((float3(id) + 0.5f) / float3(light.get_width(), light.get_height(), light.get_depth()), AIR);
    light.write(c.light, id);
    ways.write(c.way, id);
}

vertex float4 full_v(uint id [[vertex_id]]) { return float4(id == 1 ? 3.0f : -1.0f, id == 2 ? 3.0f : -1.0f, 1.0f, 1.0f); }

constant bool FOR_COURT [[function_constant(2)]];

// `size` holds the width and height of the target in pixels, then of the picture it reads.
fragment float4 sky_f(float4 p [[position]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], constant float4 &size [[buffer(3)]]) {
    return float4(sky_color(normalize(view_ray(p.xy / size.xy, AIR)), 1.0f, AIR), 0.0f);
}
fragment float4 air_f(float4 p [[position]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], constant float4 &size [[buffer(3)]], DEPTH d [[texture(0)]], SHADOWS far_map [[texture(1)]]) {
    return shade_air(d, far_map, p.xy / size.xy - 0.5f / size.zw, p.xy, 1.0f / size.zw, AIR);
}
fragment float4 streaks_f(float4 p [[position]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], constant float4 &size [[buffer(3)]], DEPTH d [[texture(0)]]) { return court_streaks(d, p.xy / size.xy, AIR); }
fragment float4 smooth_x_f(float4 p [[position]], constant float4 &size [[buffer(3)]], TEX t [[texture(0)]]) { return shade_smooth(t, p.xy / size.xy, float2(1.0f / size.x, 0.0f)); }
fragment float4 smooth_y_f(float4 p [[position]], constant float4 &size [[buffer(3)]], TEX t [[texture(0)]]) { return shade_smooth(t, p.xy / size.xy, float2(0.0f, 1.0f / size.y)); }
fragment float4 pick_f(float4 p [[position]], constant float4 &size [[buffer(3)]], TEX t [[texture(0)]]) { return shade_shrink(t, p.xy / size.xy, 1.0f / size.zw, 1.0f); }
fragment float4 shrink_f(float4 p [[position]], constant float4 &size [[buffer(3)]], TEX t [[texture(0)]]) { return shade_shrink(t, p.xy / size.xy, 1.0f / size.zw, 0.0f); }
fragment float4 spread_f(float4 p [[position]], constant float4 &size [[buffer(3)]], TEX low [[texture(0)]], TEX own [[texture(1)]]) { return shade_spread(low, own, p.xy / size.xy, 1.0f / size.zw); }
fragment float4 final_f(float4 p [[position]], constant Globals &G [[buffer(2)]], TEX grain [[texture(5)]], constant float4 &size [[buffer(3)]], TEX scene [[texture(0)]], TEX air [[texture(1)]], TEX glow [[texture(2)]], DEPTH d [[texture(3)]], TEX streaks [[texture(4)]]) {
    return float4(shade_final(scene, air, glow, streaks, d, p.xy / size.xy, 1.0f / size.zw, FOR_COURT, AIR), 1.0f);
}
)
