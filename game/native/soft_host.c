// A small software renderer behind the same interface as metal_host.m. It has no window: time
// advances 1/60 s per frame, and only a frame that has been asked for with ab_capture is drawn.
#include "host.h"
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef float float2 __attribute__((ext_vector_type(2)));
typedef float float3 __attribute__((ext_vector_type(3)));
typedef float float4 __attribute__((ext_vector_type(4)));
#define OV static inline __attribute__((overloadable, unused))
#define FN static inline __attribute__((overloadable, unused))
#define V2(a, b) ((float2){(a), (b)})
#define V3(a, b, c) ((float3){(a), (b), (c)})
OV float4 mk4(float a, float b, float c, float d) { return (float4){a, b, c, d}; }
OV float4 mk4(float3 a, float d) { return (float4){a.x, a.y, a.z, d}; }
#define V4(...) mk4(__VA_ARGS__)
OV float dot(float2 a, float2 b) { return a.x * b.x + a.y * b.y; }
OV float dot(float3 a, float3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
OV float dot(float4 a, float4 b) { return a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w; }
OV float length(float2 a) { return sqrtf(dot(a, a)); }
OV float length(float3 a) { return sqrtf(dot(a, a)); }
OV float3 normalize(float3 a) { return a / fmaxf(length(a), 1e-8f); }
OV float ab_floor(float a) { return floorf(a); }
OV float2 ab_floor(float2 a) { return V2(floorf(a.x), floorf(a.y)); }
OV float fract(float a) { return a - floorf(a); }
OV float3 fract(float3 a) { return V3(fract(a.x), fract(a.y), fract(a.z)); }
OV float mix(float a, float b, float t) { return a + (b - a) * t; }
OV float3 mix(float3 a, float3 b, float t) { return a + (b - a) * t; }
OV float clamp(float a, float l, float h) { return a < l ? l : a > h ? h : a; }
OV float3 clamp(float3 a, float l, float h) { return V3(clamp(a.x, l, h), clamp(a.y, l, h), clamp(a.z, l, h)); }
OV float smoothstep(float a, float b, float x) { float t = clamp((x - a) / (b - a), 0.0f, 1.0f); return t * t * (3 - 2 * t); }
OV float step(float e, float x) { return x < e ? 0.0f : 1.0f; }
#define floor ab_floor
#define max fmaxf
#define min fminf
#define pow powf
#define exp expf
#define sin sinf
#define atan2 atan2f
#define fabs fabsf
#define SHADE_SRC(...) __VA_ARGS__
#include "shade.inc"

enum { MESHES = 128, SS = 2, SHADOW = 2048 };
typedef struct { AbVert *v; uint32_t *ix; size_t nv, ni; } Mesh;
static Mesh meshes[MESHES];
static struct { uint32_t w, h, ch; uint8_t *d; } tex[4];
static uint32_t W, H;
static char shot[1024];

int32_t ab_open(uint32_t w, uint32_t h, uint32_t is_shot) {
    (void)is_shot;
    W = w; H = h;
    return 0;
}
void ab_mesh(uint32_t id, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (id >= MESHES) return;
    Mesh *m = &meshes[id];
    free(m->v); free(m->ix);
    m->v = malloc(nv * sizeof *v); m->ix = malloc(ni * sizeof *ix);
    memcpy(m->v, v, nv * sizeof *v); memcpy(m->ix, ix, ni * sizeof *ix);
    m->nv = nv; m->ni = ni;
}
void ab_texture(uint32_t s, uint32_t w, uint32_t h, uint32_t ch, const uint8_t *d, size_t n) {
    if (s >= 4) return;
    free(tex[s].d);
    tex[s].d = malloc(n); memcpy(tex[s].d, d, n);
    tex[s].w = w; tex[s].h = h; tex[s].ch = ch;
}
void ab_poll(AbInput *in) {
    memset(in, 0, sizeof *in);
    in->dt = 1.0 / 60.0;
    in->width = W; in->height = H;
}
void ab_grab(uint32_t on) { (void)on; }
int32_t ab_capture(const uint8_t *p, size_t n) {
    if (n >= sizeof shot) return -1;
    memcpy(shot, p, n); shot[n] = 0;
    return 0;
}

static float4 xf(const float *m, float3 p) {
    return V4(m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12], m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
              m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14], m[3] * p.x + m[7] * p.y + m[11] * p.z + m[15]);
}
static float3 v3(const float *f) { return V3(f[0], f[1], f[2]); }
static float4 v4(const float *f) { return V4(f[0], f[1], f[2], f[3]); }

typedef struct { float4 clip; float3 world, normal, color; float2 uv; float3 local; int kind; } Vtx;

static Vtx vertex(const AbVert *v, const AbInst *i, float time, bool solid) {
    Vtx o;
    float4 p = V4(v->pos[0], v->pos[1], v->pos[2], 1.0f);
    float4 a = v4(i->row0), b = v4(i->row1), c = v4(i->row2);
    o.world = V3(dot(a, p), dot(b, p), dot(c, p));
    float3 x = V3(a.x, b.x, c.x), y = V3(a.y, b.y, c.y), z = V3(a.z, b.z, c.z);
    o.normal = normalize(x * (v->normal[0] / fmaxf(dot(x, x), 1e-6f)) + y * (v->normal[1] / fmaxf(dot(y, y), 1e-6f)) + z * (v->normal[2] / fmaxf(dot(z, z), 1e-6f)));
    o.color = is_painted(v->mat) ? v3(v->color) : v3(v->color) * v3(i->color);
    o.uv = V2(v->pos[0], v->pos[1]);
    o.local = v3(v->pos) * V3(length(x), length(y), length(z));
    o.kind = surface_of(v->mat, i->misc[2], v3(v->color));
    if (solid) o.world += sway(o.kind, o.local, o.world, time);
    return o;
}

static float *zbuf, *shmap;
static float3 *cbuf;

static float shadow_at(const AbGlobals *g, float3 p, float3 n) {
    float4 l = xf(g->light_vp, p + n * 0.06f);
    float x = (l.x * 0.5f + 0.5f) * SHADOW, y = (0.5f - l.y * 0.5f) * SHADOW;
    if (x < 3 || y < 3 || x >= SHADOW - 3 || y >= SHADOW - 3 || l.z >= 1) return 1;
    // 3 by 3 taps, each blended between its four texels, as Metal's comparison sampler does.
    float s = 0, fx = fract(x - 0.5f), fy = fract(y - 0.5f);
    int xi = (int)(x - 0.5f), yi = (int)(y - 0.5f);
    for (int j = -1; j <= 2; j++) for (int i = -1; i <= 2; i++) {
        float kx = i == -1 ? 1 - fx : i == 2 ? fx : 1, ky = j == -1 ? 1 - fy : j == 2 ? fy : 1;
        if (l.z - 0.0010f <= shmap[(yi + j) * SHADOW + xi + i]) s += kx * ky;
    }
    return s / 9;
}

// Draws one clipped triangle. `mode`: 0 solid, 1 water, 2 effects, 3 shadow, 4 the depth of solids,
// which goes first so that only what shows is shaded.
static void raster(const AbGlobals *g, const AbInst *in, const Vtx *a, const Vtx *b, const Vtx *c, int mode) {
    int w = mode == 3 ? SHADOW : (int)W * SS, h = mode == 3 ? SHADOW : (int)H * SS;
    float *zb = mode == 3 ? shmap : zbuf;
    float ia = 1 / a->clip.w, ib = 1 / b->clip.w, ic = 1 / c->clip.w;
    float ax = (a->clip.x * ia * 0.5f + 0.5f) * w, ay = (0.5f - a->clip.y * ia * 0.5f) * h;
    float bx = (b->clip.x * ib * 0.5f + 0.5f) * w, by = (0.5f - b->clip.y * ib * 0.5f) * h;
    float cx = (c->clip.x * ic * 0.5f + 0.5f) * w, cy = (0.5f - c->clip.y * ic * 0.5f) * h;
    float area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (fabsf(area) < 1e-6f) return;
    // Solid meshes wind counter-clockwise seen from outside, which is clockwise with y down.
    if ((mode == 0 || mode == 4) && area > 0) return;
    int x0 = (int)fmaxf(0, floorf(fminf(ax, fminf(bx, cx)))), x1 = (int)fminf(w - 1, ceilf(fmaxf(ax, fmaxf(bx, cx))));
    int y0 = (int)fmaxf(0, floorf(fminf(ay, fminf(by, cy)))), y1 = (int)fminf(h - 1, ceilf(fmaxf(ay, fmaxf(by, cy))));
    Air air = {v3(g->eye), v3(g->sun), v3(g->sun_color), v3(g->sky), v3(g->ground), v4(g->fog), g->eye[3]};
    for (int y = y0; y <= y1; y++) for (int x = x0; x <= x1; x++) {
        float px = x + 0.5f, py = y + 0.5f;
        float u = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
        float v = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
        float t = 1 - u - v;
        if (u < 0 || v < 0 || t < 0) continue;
        float z = u * a->clip.z * ia + v * b->clip.z * ib + t * c->clip.z * ic;
        int k = y * w + x;
        if (z > zb[k] || z < 0) continue;
        if ((mode == 0 || mode == 4) && in->color[3] < 1 && in->color[3] < screen_door(V2(x / SS + 0.5f, y / SS + 0.5f))) continue;
        if (mode > 2) { zb[k] = z; continue; }
        float q = u * ia + v * ib + t * ic;
        float fa = u * ia / q, fb = v * ib / q, fc = t * ic / q;
        float3 wp = a->world * fa + b->world * fb + c->world * fc;
        if (mode == 2) {
            float4 r = shade_fx(a->uv * fa + b->uv * fb + c->uv * fc, v4(in->color), v4(in->misc), g->eye[3]);
            cbuf[k] = r.xyz + cbuf[k] * (1 - r.w);
        } else if (mode == 1) {
            float4 r = shade_water(wp, shadow_at(g, wp, V3(0, 1, 0)), air);
            cbuf[k] = mix(cbuf[k], r.xyz, r.w);
        } else {
            float3 n = normalize(a->normal * fa + b->normal * fb + c->normal * fc);
            float3 col = a->color * fa + b->color * fb + c->color * fc;
            cbuf[k] = shade_surface(a->kind, col, n, a->local * fa + b->local * fb + c->local * fc, wp, in->misc[0], in->misc[1], shadow_at(g, wp, n), air);
        }
    }
}

static Vtx lerp_v(const Vtx *a, const Vtx *b, float t) {
    Vtx o = *a;
    o.clip = a->clip + (b->clip - a->clip) * t; o.world = a->world + (b->world - a->world) * t;
    o.normal = a->normal + (b->normal - a->normal) * t; o.color = a->color + (b->color - a->color) * t;
    o.uv = a->uv + (b->uv - a->uv) * t; o.local = a->local + (b->local - a->local) * t;
    return o;
}

static void draw(const AbGlobals *g, const AbInst *in, const Mesh *m, int mode) {
    const float *vp = mode == 3 ? g->light_vp : g->view_proj;
    Vtx *vs = malloc(m->nv * sizeof *vs);
    for (size_t i = 0; i < m->nv; i++) { vs[i] = vertex(&m->v[i], in, g->eye[3], mode != 1 && mode != 2); vs[i].clip = xf(vp, vs[i].world); }
    for (size_t i = 0; i + 2 < m->ni; i += 3) {
        Vtx t[3] = {vs[m->ix[i]], vs[m->ix[i + 1]], vs[m->ix[i + 2]]}, o[4];
        const float near = 0.05f;
        int n = 0;
        for (int k = 0; k < 3; k++) {
            Vtx *p = &t[k], *q = &t[(k + 1) % 3];
            int pi = p->clip.w > near, qi = q->clip.w > near;
            if (pi) o[n++] = *p;
            if (pi != qi) o[n++] = lerp_v(p, q, (near - p->clip.w) / (q->clip.w - p->clip.w));
        }
        for (int k = 2; k < n; k++) raster(g, in, &o[0], &o[k - 1], &o[k], mode);
    }
    free(vs);
}

static float4 sample(uint32_t s, float2 uv) {
    if (!tex[s].d) return V4(0, 0, 0, 0);
    float x = uv.x * tex[s].w - 0.5f, y = uv.y * tex[s].h - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y);
    float4 r = V4(0, 0, 0, 0);
    for (int j = 0; j < 2; j++) for (int i = 0; i < 2; i++) {
        int cx = xi + i, cy = yi + j;
        cx = cx < 0 ? 0 : cx >= (int)tex[s].w ? (int)tex[s].w - 1 : cx;
        cy = cy < 0 ? 0 : cy >= (int)tex[s].h ? (int)tex[s].h - 1 : cy;
        float k = (i ? x - xi : 1 - x + xi) * (j ? y - yi : 1 - y + yi);
        const uint8_t *d = tex[s].d + ((size_t)cy * tex[s].w + cx) * tex[s].ch;
        r += (tex[s].ch == 1 ? V4(d[0], d[0], d[0], 255) : V4(d[0], d[1], d[2], d[3])) * (k / 255);
    }
    return r;
}

int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbQuad *q, size_t nq) {
    if (!shot[0]) return 0;
    int w = W * SS, h = H * SS;
    zbuf = malloc(sizeof(float) * w * h); cbuf = malloc(sizeof(float3) * w * h); shmap = malloc(sizeof(float) * SHADOW * SHADOW);
    for (int i = 0; i < w * h; i++) {
        zbuf[i] = 1;
        float t = (float)(i / w) / h;
        cbuf[i] = tonemap(mix(v3(g->sky) * 1.3f, v3(g->fog), clamp(t * 2.0f, 0.0f, 1.0f)));
    }
    for (int i = 0; i < SHADOW * SHADOW; i++) shmap[i] = 1;
    static const struct { uint32_t pass; int mode; } order[] = {{0, 3}, {3, 3}, {0, 4}, {3, 4}, {0, 0}, {3, 0}, {1, 1}, {2, 2}};
    for (size_t o = 0; o < sizeof order / sizeof *order; o++) for (size_t k = 0; k < nr; k++) {
        if (r[k].pass != order[o].pass || r[k].mesh >= MESHES || r[k].first + r[k].count > ni) continue;
        for (uint32_t i = 0; i < r[k].count; i++) draw(g, &inst[r[k].first + i], &meshes[r[k].mesh], order[o].mode);
    }
    float3 *out = malloc(sizeof(float3) * W * H);
    for (int y = 0; y < (int)H; y++) for (int x = 0; x < (int)W; x++) {
        float3 s = V3(0, 0, 0);
        for (int j = 0; j < SS; j++) for (int i = 0; i < SS; i++) s += cbuf[(y * SS + j) * w + x * SS + i];
        out[y * W + x] = s / (SS * SS);
    }
    for (size_t i = 0; i < nq; i++) {
        const AbQuad *a = &q[i];
        float qx = a->rect[0], qy = a->rect[1], qw = a->rect[2], qh = a->rect[3];
        for (int y = (int)fmaxf(0, floorf(qy)); y < (int)H && y < qy + qh; y++) for (int x = (int)fmaxf(0, floorf(qx)); x < (int)W && x < qx + qw; x++) {
            float2 px = V2(x + 0.5f - qx, y + 0.5f - qy);
            float2 uv = V2(mix(a->uv[0], a->uv[2], px.x / qw), mix(a->uv[1], a->uv[3], px.y / qh));
            float4 c = shade_quad(px, V2(qw, qh), v4(a->color), v4(a->misc), sample(a->misc[0] > 2.5f ? 1 : 0, uv));
            out[y * W + x] = mix(out[y * W + x], c.xyz, clamp(c.w, 0.0f, 1.0f));
        }
    }
    FILE *f = fopen(shot, "wb");
    int ok = f != NULL;
    if (f) {
        fprintf(f, "P6\n%u %u\n255\n", W, H);
        for (uint32_t i = 0; i < W * H; i++) {
            float3 c = clamp(out[i], 0.0f, 1.0f);
            // Shading works in linear light; the screen wants sRGB.
            uint8_t b[3] = {(uint8_t)(powf(c.x, 1 / 2.2f) * 255 + 0.5f), (uint8_t)(powf(c.y, 1 / 2.2f) * 255 + 0.5f), (uint8_t)(powf(c.z, 1 / 2.2f) * 255 + 0.5f)};
            fwrite(b, 1, 3, f);
        }
        ok = fclose(f) == 0;
    }
    free(zbuf); free(cbuf); free(shmap); free(out);
    shot[0] = 0;
    return ok ? 1 : -1;
}
