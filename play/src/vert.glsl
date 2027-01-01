// The vertex shaders, the counterpart of those in metal.inc. Instances, bodies, bones and quads come from textures,
// four numbers to a texel, since WebGL can't start a draw at a given instance.
//
// Every picture is drawn upside down, so that its first row is the top one as it is in Metal, and all of shade.inc
// works as it stands. The last pass turns the picture over.
uniform int first;
uniform sampler2D rows;
vec4 row(sampler2D t, int k) { return texelFetch(t, ivec2(k % 1020, k / 1020), 0); }
vec4 onto(vec4 p) { return vec4(p.x, -p.y, p.z * 2.0 - p.w, p.w); }

#if defined(SOLID) || defined(FX)
layout(location = 0) in vec3 pos;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 color;
layout(location = 3) in float mat;
struct Inst { vec4 row0, row1, row2, color, misc; };
Inst inst() {
    int k = (first + gl_InstanceID) * 5;
    return Inst(row(rows, k), row(rows, k + 1), row(rows, k + 2), row(rows, k + 3), row(rows, k + 4));
}
vec3 put(Inst i, vec3 at) {
    vec4 p = vec4(at, 1.0);
    return vec3(dot(i.row0, p), dot(i.row1, p), dot(i.row2, p));
}
#endif

#ifdef BODY
layout(location = 0) in vec3 pos;
layout(location = 1) in vec4 normal;
layout(location = 2) in vec4 color;
layout(location = 3) in vec4 surface;
layout(location = 4) in vec4 joints;
layout(location = 5) in vec4 weights;
layout(location = 6) in vec2 place;
uniform sampler2D bones;
uniform vec2 span;
struct Bone { vec4 row0, row1, row2; };
Bone bone(int k) { return Bone(row(bones, k * 3), row(bones, k * 3 + 1), row(bones, k * 3 + 2)); }
Bone bend(int from) {
    Bone a = bone(from + int(joints.x));
    if (weights.x > 254.5) { return a; }
    vec4 w = weights / 255.0;
    Bone o = Bone(a.row0 * w.x, a.row1 * w.x, a.row2 * w.x);
    for (int k = 1; k < 4 && weights[k] > 0.0; k++) {
        Bone c = bone(from + int(joints[k]));
        o.row0 += c.row0 * w[k];
        o.row1 += c.row1 * w[k];
        o.row2 += c.row2 * w[k];
    }
    return o;
}
vec3 stand(Bone b, out vec3 local) {
    vec4 p = vec4(pos, 1.0);
    vec3 at = vec3(dot(b.row0, p), dot(b.row1, p), dot(b.row2, p));
    local = pos * vec3(length(vec3(b.row0.x, b.row1.x, b.row2.x)), length(vec3(b.row0.y, b.row1.y, b.row2.y)), length(vec3(b.row0.z, b.row1.z, b.row2.z)));
    return at + sway(surface_of_point(int(surface.x)), local, at, G.eye.w);
}
#endif

#if defined(SOLID) || defined(BODY)
vec3 turned(vec4 row0, vec4 row1, vec4 row2, vec3 k) {
    vec3 x = vec3(row0.x, row1.x, row2.x);
    vec3 y = vec3(row0.y, row1.y, row2.y);
    vec3 z = vec3(row0.z, row1.z, row2.z);
    return normalize(x * (k.x / max(dot(x, x), 1e-6)) + y * (k.y / max(dot(y, y), 1e-6)) + z * (k.z / max(dot(z, z), 1e-6)));
}
#endif

#ifdef SOLID
vec3 local_of(Inst i) {
    return pos * vec3(length(vec3(i.row0.x, i.row1.x, i.row2.x)), length(vec3(i.row0.y, i.row1.y, i.row2.y)), length(vec3(i.row0.z, i.row1.z, i.row2.z)));
}
vec3 stand(Inst i) {
    vec3 p = put(i, pos);
    return p + sway(surface_of(mat, i.misc.z, color), local_of(i), p, G.eye.w);
}
#endif

#ifdef SHADOW
uniform bool wide;
out vec2 v_uv;
void main() {
#ifdef BODY
    vec3 local;
    vec3 p = stand(bend(int(row(rows, (first + gl_InstanceID) * 3 + 2).x)), local);
    v_uv = place * span.x;
#else
    vec3 p = stand(inst());
    v_uv = vec2(0.0);
#endif
    vec4 at = wide ? project(G.light_far[0], G.light_far[1], G.light_far[2], G.light_far[3], p) : project(G.light_vp[0], G.light_vp[1], G.light_vp[2], G.light_vp[3], p);
    // What stands before the map still casts, as Metal's depth clamp has it.
    at.z = clamp(at.z, 0.0, at.w);
    gl_Position = onto(at);
}
#elif defined(SOLID) || defined(BODY)
out vec3 v_world, v_normal, v_color, v_local, v_finish;
out vec2 v_uv;
out float v_moss;
flat out int v_kind;
flat out float v_opacity;
flat out vec3 v_misc;
void main() {
    v_uv = vec2(0.0);
    v_moss = 0.0;
#ifdef BODY
    int k = (first + gl_InstanceID) * 3;
    vec4 dye = row(rows, k);
    vec4 misc = row(rows, k + 1);
    Bone b = bend(int(row(rows, k + 2).x));
    v_world = stand(b, v_local);
    v_normal = turned(b.row0, b.row1, b.row2, normal.xyz);
    v_kind = surface_of_point(int(surface.x));
    v_finish = vec3(color.w / 255.0, surface.z / 256.0, surface.w / 255.0);
    float dyes = surface.y / 255.0;
#ifdef DRESSED
    v_uv = place * span.x;
    v_color = mix(vec3(1.0), dye.xyz, dyes);
    v_finish.x = max(normal.w, 0.0) / 127.0;
    if (span.y > 0.0) {
        v_color = dyed(joints.yzw / 255.0, dye.xyz, dyes);
        v_moss = weights.y / 255.0;
    }
#else
    v_color = dyed(color.xyz / 255.0, dye.xyz, dyes);
#endif
#else
    Inst i = inst();
    vec4 dye = i.color;
    vec4 misc = i.misc;
    v_world = stand(i);
    v_local = local_of(i);
    v_normal = turned(i.row0, i.row1, i.row2, normal);
    v_color = is_painted(mat) ? color : color * dye.xyz;
    v_kind = surface_of(mat, misc.z, color);
    v_finish = vec3(1.0, 0.5, 0.0);
#endif
    v_opacity = dye.w;
    v_misc = misc.xyw;
    gl_Position = onto(project(G.view_proj[0], G.view_proj[1], G.view_proj[2], G.view_proj[3], v_world));
}
#endif

#ifdef FX
out vec3 v_world;
out vec2 v_uv;
flat out vec3 v_spot;
flat out vec4 v_color, v_misc;
void main() {
    Inst i = inst();
    v_uv = pos.xy;
    v_world = is_ribbon(i.misc.x) ? ribbon_at(i.row0, i.row1, i.row2, v_uv) : put(i, pos);
    v_spot = vec3(i.row0.w, i.row1.w, i.row2.w);
    v_color = i.color;
    v_misc = i.misc;
    gl_Position = onto(project(G.view_proj[0], G.view_proj[1], G.view_proj[2], G.view_proj[3], v_world));
}
#endif

#ifdef QUAD
out vec2 v_px, v_uv;
flat out vec2 v_size;
flat out vec4 v_color, v_misc;
void main() {
    int k = gl_InstanceID * 4;
    vec4 rect = row(rows, k);
    vec4 uv = row(rows, k + 1);
    vec2 c = vec2(gl_VertexID & 1, gl_VertexID >> 1);
    v_px = c * rect.zw;
    v_size = rect.zw;
    v_uv = mix(uv.xy, uv.zw, c);
    v_color = row(rows, k + 2);
    v_misc = row(rows, k + 3);
    vec2 p = (rect.xy + v_px) / G.screen.xy;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
#endif

#ifdef FULL
void main() { gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 1.0, 1.0); }
#endif
