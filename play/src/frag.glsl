// The fragment shaders, the counterpart of those in metal.inc. A picture's first row is its top one: see vert.glsl.
// `size` holds the width and height of the target in pixels, then of the picture it reads.
uniform vec4 size;
uniform sampler2DShadow near_map, far_map;
uniform sampler3D cells, ways;
uniform sampler2D heights, depths, streaks, paint, bumps, open_sky, beneath, source, other, glow, veil;
#ifndef CELL
layout(location = 0) out vec4 o_color;
#endif

#if defined(SOLID) || defined(WATER)
in vec3 v_world, v_normal, v_color, v_local, v_finish;
in vec2 v_uv;
in float v_moss;
flat in int v_kind;
flat in float v_opacity;
flat in vec3 v_misc;
#endif

#ifdef SOLID
#ifdef PLACE
const bool FOR_PERSON = false;
#else
const bool FOR_PERSON = true;
#endif
#ifdef PERSON
const bool FOR_PLACE = false;
#else
const bool FOR_PLACE = true;
#endif
vec3 lit(vec3 color, vec3 n, vec3 bent, vec3 finish, float bare) {
    float sun = meets_sun(v_kind, n, AIR) ? sun_at(near_map, far_map, v_world, n, is_close(v_world, AIR), AIR) : 1.0;
    vec3 c = shade_surface(v_kind, color, bent, v_local, v_world, v_misc, finish, bare, FOR_PERSON, FOR_PLACE, sun, cells, ways, AIR);
    // Bodies come and go as a whole, so the fog of war lies on everything else.
    return FOR_PLACE && v_misc.z < 0.5 ? veiled(c, veil_at(veil, v_world, AIR), AIR) : c;
}
void main() {
    // How much of the pixel is covered becomes how many of its samples are.
    float alpha = 1.0;
#if defined(FADE) && !defined(CUT)
    int on = int(v_opacity * 4.0 + 1.0 - screen_door(gl_FragCoord.xy));
    if (on <= 0) { discard; }
    alpha = float(min(on, 4)) * 0.25;
#endif
    vec3 n = normalize(v_normal);
#if defined(CUT)
    vec4 t = texture(paint, v_uv);
    float a = clamp((t.w - 0.5) / max(fwidth(t.w), 0.001) + 0.5, 0.0, 1.0);
#ifdef FADE
    a *= clamp(v_opacity + (0.5 - screen_door(gl_FragCoord.xy)) * 0.25 * clamp(4.0 * (1.0 - v_opacity), 0.0, 1.0), 0.0, 1.0);
    if (a <= 0.0) { discard; }
#else
    if (a < 0.1) { discard; }
#endif
    alpha = a;
    vec3 c = lit(mossy(v_color * leaf_color(t), v_moss), n, n, v_finish, 0.0);
#elif defined(DRESSED)
    vec2 tilt = texture(bumps, v_uv).xy * 2.0 - 1.0;
    vec3 bent = tilted(n, tilt, dFdx(v_world), dFdy(v_world), dFdx(v_uv), dFdy(v_uv));
    vec3 finish = v_finish;
    finish.x *= texture(open_sky, v_uv).x;
    vec4 t = texture(paint, v_uv);
    // Snow lies on the leaves of a far crown and not between them.
    if (v_kind == 8) { finish.x *= 0.45 + 0.55 * t.w; }
    vec3 c = lit(mossy(v_color * (v_kind == 8 ? crown_color(t) : t.xyz), v_moss), n, bent, finish, 0.0);
#else
    vec3 c = lit(v_color, n, n, v_finish, 1.0);
#endif
    o_color = vec4(c, alpha);
}
#endif

#ifdef SHADOW
in vec2 v_uv;
void main() {
#ifdef CUT
    if (texture(paint, v_uv).w < 0.5) { discard; }
#endif
}
#endif

#ifdef WATER
void main() {
    vec2 uv = gl_FragCoord.xy / size.xy;
    float z = view_depth(depths, uv, AIR);
    vec4 under = texelFetch(beneath, ivec2(gl_FragCoord.xy), 0);
    o_color = under;
    if (dot(v_world - G.eye.xyz, G.fwd.xyz) > z) { return; }
    float s = sun_at(near_map, far_map, v_world, vec3(0.0, 1.0, 0.0), false, AIR);
    float fog = veil_at(veil, v_world, AIR);
    o_color = vec4(veiled(shade_water(v_world, unveiled(under.xyz, fog, AIR), G.eye.xyz + view_ray(uv, AIR) * z, bed_depth(heights, v_world, AIR), s, cells, ways, AIR), fog, AIR), 1.0);
}
#endif

#ifdef FX
in vec3 v_world;
in vec2 v_uv;
flat in vec3 v_spot;
flat in vec4 v_color, v_misc;
#ifdef PLAIN
const int FAMILY = 0;
#elif defined(MAGIC)
const int FAMILY = 1;
#else
const int FAMILY = 2;
#endif
void main() {
    vec2 uv = gl_FragCoord.xy / size.xy;
    float z = view_depth(depths, uv, AIR);
    float gap = z - dot(v_world - G.eye.xyz, G.fwd.xyz);
    // Marks lie on the ground, even where that rises through their square.
    o_color = vec4(0.0);
    if (gap < 0.0 && !is_mark(v_misc.x)) { return; }
    o_color = shade_effect(FAMILY == 0, FAMILY == 1, FAMILY == 2, depths, uv, v_uv, v_color, v_misc, gap, v_spot, G.eye.xyz + view_ray(uv, AIR) * z, AIR);
}
#endif

#ifdef QUAD
in vec2 v_px, v_uv;
flat in vec2 v_size;
flat in vec4 v_color, v_misc;
void main() {
    vec4 font = texture(source, v_uv);
    vec4 chart = texture(other, v_uv);
    vec4 fog = texture(veil, v_uv);
    vec4 c = shade_quad(v_px, v_size, v_color, v_misc, v_misc.x > 4.5 ? fog : v_misc.x > 2.5 ? chart : font);
    float a = clamp(c.w, 0.0, 1.0);
    o_color = vec4(c.xyz * a, a);
}
#endif

#ifdef CELL
// One layer of the grid of lamp light at a time.
uniform float layer;
layout(location = 0) out vec4 o_light;
layout(location = 1) out vec4 o_way;
void main() {
    Cell c = shade_cell(vec3(gl_FragCoord.xy, layer + 0.5) / vec3(48.0, 30.0, 32.0), AIR);
    o_light = c.light;
    o_way = c.way;
}
#endif

#ifdef SKY
void main() { o_color = vec4(sky_color(normalize(view_ray(gl_FragCoord.xy / size.xy, AIR)), 1.0, AIR), 1.0); }
#endif
#ifdef SCREEN
void main() {
    vec2 uv = gl_FragCoord.xy / size.xy;
    vec2 px = 1.0 / size.zw;
#if defined(AIR_PASS)
    o_color = shade_air(depths, far_map, uv - 0.5 * px, gl_FragCoord.xy, px, AIR);
#elif defined(STREAKS)
    o_color = court_streaks(depths, uv, AIR);
#elif defined(SMOOTH_X)
    o_color = shade_smooth(source, uv, vec2(1.0 / size.x, 0.0));
#elif defined(SMOOTH_Y)
    o_color = shade_smooth(source, uv, vec2(0.0, 1.0 / size.y));
#elif defined(PICK)
    o_color = shade_shrink(source, uv, px, 1.0);
#elif defined(SHRINK)
    o_color = shade_shrink(source, uv, px, 0.0);
#elif defined(SPREAD)
    o_color = shade_spread(source, other, uv, px);
#elif defined(COURT)
    o_color = vec4(shade_final(source, other, glow, streaks, depths, uv, px, true, AIR), 1.0);
#elif defined(FINAL)
    o_color = vec4(shade_final(source, other, glow, streaks, depths, uv, px, false, AIR), 1.0);
#else
    // The finished picture, the right way up. The canvas holds sRGB, which the picture is read out of.
    vec3 c = texelFetch(source, ivec2(gl_FragCoord.x, size.y - gl_FragCoord.y), 0).xyz;
    o_color = vec4(mix(c * 12.92, 1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)), 1.0);
#endif
}
#endif
