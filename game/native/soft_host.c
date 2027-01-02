// A small software renderer behind the same interface as metal_host.m. It has no window: time
// advances 1/60 s per frame, and only a frame that has been asked for with ab_capture is drawn.
#include "common.h"
#include <stdio.h>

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
#define TABLE static const
#define F2(a, b) {(a), (b)}
#define F4(a, b, c, d) {(a), (b), (c), (d)}
OV float dot(float2 a, float2 b) { return a.x * b.x + a.y * b.y; }
OV float dot(float3 a, float3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
OV float dot(float4 a, float4 b) { return a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w; }
OV float length(float2 a) { return sqrtf(dot(a, a)); }
OV float length(float3 a) { return sqrtf(dot(a, a)); }
OV float3 cross(float3 a, float3 b) { return V3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x); }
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
#define cos cosf
#define sqrt sqrtf
#define log2 log2f
#define exp2 exp2f

// A picture of colours or of depths, and what shade.inc needs to read one.
typedef struct { int w, h; float4 *c; float *z; } Pic;
#define TEX const Pic *
#define DEPTH const Pic *
#define SHADOWS const Pic *
#define CELLS const float4 *
#define WORLD const Globals *world
#define AIR world
#define G (*world)
static int within(int v, int n) { return v < 0 ? 0 : v >= n ? n - 1 : v; }
static float4 tex(TEX t, float2 uv) {
    float x = uv.x * t->w - 0.5f, y = uv.y * t->h - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y);
    float fx = x - xi, fy = y - yi;
    const float4 *a = t->c + (size_t)within(yi, t->h) * t->w, *b = t->c + (size_t)within(yi + 1, t->h) * t->w;
    int l = within(xi, t->w), r = within(xi + 1, t->w);
    return (a[l] * (1 - fx) + a[r] * fx) * (1 - fy) + (b[l] * (1 - fx) + b[r] * fx) * fy;
}
static float4 cell_at(CELLS t, float3 at) {
    float x = at.x * CELLS_X - 0.5f, y = at.y * CELLS_Y - 0.5f, z = at.z * CELLS_Z - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y), zi = (int)floorf(z);
    float4 sum = V4(0, 0, 0, 0);
    for (int k = 0; k < 8; k++) {
        int i = k & 1, j = k >> 1 & 1, l = k >> 2;
        float w = (i ? x - xi : 1 - x + xi) * (j ? y - yi : 1 - y + yi) * (l ? z - zi : 1 - z + zi);
        sum += t[(within(zi + l, CELLS_Z) * CELLS_Y + within(yi + j, CELLS_Y)) * CELLS_X + within(xi + i, CELLS_X)] * w;
    }
    return sum;
}
static float depth_at(DEPTH t, float2 uv) { return t->z[(size_t)within((int)floorf(uv.y * t->h), t->h) * t->w + within((int)floorf(uv.x * t->w), t->w)]; }
// Compares four texels and blends the answers, as Metal's comparison sampler does.
static float shadow_tap(SHADOWS t, float2 uv, float z) {
    float x = uv.x * t->w - 0.5f, y = uv.y * t->h - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y);
    float fx = x - xi, fy = y - yi;
    const float *a = t->z + (size_t)within(yi, t->h) * t->w, *b = t->z + (size_t)within(yi + 1, t->h) * t->w;
    int l = within(xi, t->w), r = within(xi + 1, t->w);
    return ((z <= a[l]) * (1 - fx) + (z <= a[r]) * fx) * (1 - fy) + ((z <= b[l]) * (1 - fx) + (z <= b[r]) * fx) * fy;
}

static uint8_t grain[GRAIN * GRAIN];
static float grain_read(float2 p) {
    int xi = (int)floorf(p.x), yi = (int)floorf(p.y);
    float fx = p.x - xi, fy = p.y - yi;
    const uint8_t *a = grain + (yi & (GRAIN - 1)) * GRAIN, *b = grain + ((yi + 1) & (GRAIN - 1)) * GRAIN;
    int l = xi & (GRAIN - 1), r = (xi + 1) & (GRAIN - 1);
    return ((a[l] * (1 - fx) + a[r] * fx) * (1 - fy) + (b[l] * (1 - fx) + b[r] * fx) * fy) / 255;
}
#define grain_at(p, ...) ((void)(__VA_ARGS__), grain_read(p))

#define SHADE_SRC(...) __VA_ARGS__
#include "shade.inc"
#include "effects.inc"

enum { SS = 2, GLOWS = 8 };
// A mesh holds vertices of one kind or the other.
typedef struct { AbVert *v; AbPoint *p; uint32_t *ix; size_t nv, ni; AbBall ball; } Mesh;
typedef struct { Mesh levels[LEVELS]; float until[LEVELS]; int count; uint32_t set; float span; bool painted, cut; } Model;  // set: one more than its number, or 0
typedef struct { Pic mips[MIPS]; int count; } Picture;
static Mesh meshes[MESHES];
static Model models[MODELS];
static Picture sets[SETS][3];
static struct { uint32_t w, h, ch; uint8_t *d; } tex_u8[5];
_Static_assert(sizeof(Globals) == sizeof(AbGlobals), "Globals in shade.inc");
static uint32_t W, H;
static char shot[1024];

int32_t ab_open(uint32_t w, uint32_t h, uint32_t is_shot) {
    (void)is_shot;
    W = w; H = h;
    ab_grain(grain);
    return 0;
}
void ab_mesh(uint32_t id, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (id >= MESHES) return;
    Mesh *m = &meshes[id];
    free(m->v); free(m->ix);
    m->v = malloc(nv * sizeof *v); m->ix = malloc(ni * sizeof *ix);
    memcpy(m->v, v, nv * sizeof *v); memcpy(m->ix, ix, ni * sizeof *ix);
    m->nv = nv; m->ni = ni; m->ball = ab_ball(v, sizeof *v, ix, ni);
}
void ab_model(uint32_t id, uint32_t level, float until, const AbPoint *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (id >= MODELS || level >= LEVELS || (int)level > models[id].count || !nv || !ni) return;
    Mesh *m = &models[id].levels[level];
    free(m->p); free(m->ix);
    m->p = malloc(nv * sizeof *v); m->ix = malloc(ni * sizeof *ix);
    memcpy(m->p, v, nv * sizeof *v); memcpy(m->ix, ix, ni * sizeof *ix);
    m->nv = nv; m->ni = ni; m->ball = ab_ball(v, sizeof *v, ix, ni);
    models[id].until[level] = until;
    if (models[id].count <= (int)level) models[id].count = (int)level + 1;
}
// One channel of a BC4 block, or half of a BC5 one.
static void unpack_channel(const uint8_t *b, float out[16]) {
    float p[8] = {b[0], b[1]};
    for (int i = 2; i < 8; i++) p[i] = b[0] > b[1] ? (p[0] * (8 - i) + p[1] * (i - 1)) / 7 : i == 6 ? 0 : i == 7 ? 255 : (p[0] * (6 - i) + p[1] * (i - 1)) / 5;
    uint64_t bits = 0;
    for (int i = 0; i < 6; i++) bits |= (uint64_t)b[2 + i] << (8 * i);
    for (int i = 0; i < 16; i++) out[i] = p[bits >> (3 * i) & 7] / 255;
}
static float3 unpack_565(unsigned c) { return V3((c >> 11) / 31.0f, (c >> 5 & 63) / 63.0f, (c & 31) / 31.0f); }
static float to_linear(float c) { return c <= 0.04045f ? c / 12.92f : powf((c + 0.055f) / 1.055f, 2.4f); }

static uint8_t to_screen(float c) { return (uint8_t)((c <= 0.0031308f ? c * 12.92f : 1.055f * powf(c, 1 / 2.4f) - 0.055f) * 255 + 0.5f); }

// The 16 texels of a block, in linear light if it holds colour.
static void unpack(uint32_t kind, const uint8_t *b, float4 out[16]) {
    if (kind == AB_COLOR) {
        unsigned c0 = b[0] | b[1] << 8, c1 = b[2] | b[3] << 8;
        float3 p[4] = {unpack_565(c0), unpack_565(c1)};
        p[2] = c0 > c1 ? (p[0] * 2 + p[1]) / 3 : (p[0] + p[1]) / 2;
        p[3] = c0 > c1 ? (p[0] + p[1] * 2) / 3 : V3(0, 0, 0);
        for (int i = 0; i < 16; i++) {
            int at = b[4 + i / 4] >> (2 * (i % 4)) & 3;
            float3 c = p[at];
            // With its two colours in rising order, a block's last code is a hole.
            out[i] = V4(to_linear(c.x), to_linear(c.y), to_linear(c.z), c0 <= c1 && at == 3 ? 0 : 1);
        }
        return;
    }
    float x[16], y[16] = {0};
    unpack_channel(b, x);
    if (kind == AB_NORMAL) unpack_channel(b + 8, y);
    for (int i = 0; i < 16; i++) out[i] = V4(x[i], y[i], 0, 1);
}

int32_t ab_paint(uint32_t set, uint32_t kind, uint32_t w, uint32_t h, uint32_t levels, const uint8_t *blocks, size_t n) {
    size_t want = ab_blocks(kind, w, h, levels);
    if (set >= SETS || !want || n != want) return -1;
    Picture *p = &sets[set][kind];
    for (int k = 0; k < p->count; k++) free(p->mips[k].c);
    p->count = (int)levels;
    for (uint32_t k = 0; k < levels; k++) {
        int mw = w >> k ? (int)(w >> k) : 1, mh = h >> k ? (int)(h >> k) : 1;
        Pic m = {mw, mh, malloc(sizeof(float4) * mw * mh), NULL};
        for (int by = 0; by < mh; by += 4) for (int bx = 0; bx < mw; bx += 4) {
            float4 t[16];
            unpack(kind, blocks, t);
            blocks += kind == AB_NORMAL ? 16 : 8;
            for (int i = 0; i < 16; i++) if (bx + i % 4 < mw && by + i / 4 < mh) m.c[(size_t)(by + i / 4) * mw + bx + i % 4] = t[i];
        }
        p->mips[k] = m;
    }
    return 0;
}
void ab_dress(uint32_t model, uint32_t set, float span) {
    if (model >= MODELS || set >= SETS) return;
    models[model].set = set + 1;
    models[model].span = span;
}
void ab_cutout(uint32_t model) {
    if (model < MODELS) models[model].cut = true;
}
void ab_painted(uint32_t model) {
    if (model < MODELS) models[model].painted = true;
}

static float4 repeated(const Pic *t, float2 uv) {
    float x = fract(uv.x) * t->w - 0.5f, y = fract(uv.y) * t->h - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y);
    float fx = x - xi, fy = y - yi;
    const float4 *a = t->c + (size_t)((yi + t->h) % t->h) * t->w, *b = t->c + (size_t)((yi + 1) % t->h) * t->w;
    int l = (xi + t->w) % t->w, r = (xi + 1) % t->w;
    return (a[l] * (1 - fx) + a[r] * fx) * (1 - fy) + (b[l] * (1 - fx) + b[r] * fx) * fy;
}
// Blends between mipmaps, with up to four taps along the longer way across the pixel, as Metal does.
static float4 painted(const Picture *p, float2 uv, float2 dx, float2 dy, float4 otherwise) {
    if (!p->count) return otherwise;
    float2 size = V2(p->mips[0].w, p->mips[0].h);
    float lx = length(dx * size), ly = length(dy * size);
    float2 way = lx > ly ? dx : dy;
    float most = fmaxf(lx, ly), least = fminf(lx, ly);
    int taps = (int)ceilf(fminf(most / fmaxf(least, most / 4 + 1e-6f), 4));
    taps = taps < 1 ? 1 : taps;
    float level = clamp(log2f(fmaxf(most / taps, 1e-6f)), 0, p->count - 1);
    int k = (int)level, next = k + 1 < p->count ? k + 1 : k;
    float4 sum = V4(0, 0, 0, 0);
    for (int i = 0; i < taps; i++) {
        float2 at = uv + way * ((i + 0.5f) / taps - 0.5f);
        sum += repeated(&p->mips[k], at) * (1 - (level - k)) + repeated(&p->mips[next], at) * (level - k);
    }
    return sum / taps;
}

void ab_texture(uint32_t s, uint32_t w, uint32_t h, uint32_t ch, const uint8_t *d, size_t n) {
    if (s >= 5) return;
    free(tex_u8[s].d);
    tex_u8[s].d = malloc(n); memcpy(tex_u8[s].d, d, n);
    tex_u8[s].w = w; tex_u8[s].h = h; tex_u8[s].ch = ch;
}
void ab_poll(AbInput *in) {
    memset(in, 0, sizeof *in);
    in->dt = 1.0 / 60.0;
    in->width = W; in->height = H;
}
void ab_grab(uint32_t on) { (void)on; }
void ab_full(uint32_t on) { (void)on; }
int32_t ab_capture(const uint8_t *p, size_t n) {
    if (n >= sizeof shot) return -1;
    memcpy(shot, p, n); shot[n] = 0;
    return 0;
}

static float4 xf(const float4 *m, float3 p) { return project(m[0], m[1], m[2], m[3], p); }
static float3 v3(const float *f) { return V3(f[0], f[1], f[2]); }
static float4 v4(const float *f) { return V4(f[0], f[1], f[2], f[3]); }

typedef struct { float4 clip; float3 world, normal, color; float2 uv; float3 local, finish; float moss; int kind; } Vtx;

// Places a vertex and its normal by the rows of a transform.
static Vtx placed(const float *pos, float3 normal, float4 a, float4 b, float4 c) {
    Vtx o;
    float4 p = V4(pos[0], pos[1], pos[2], 1.0f);
    float3 x = V3(a.x, b.x, c.x), y = V3(a.y, b.y, c.y), z = V3(a.z, b.z, c.z);
    o.world = V3(dot(a, p), dot(b, p), dot(c, p));
    o.normal = normalize(x * (normal.x / fmaxf(dot(x, x), 1e-6f)) + y * (normal.y / fmaxf(dot(y, y), 1e-6f)) + z * (normal.z / fmaxf(dot(z, z), 1e-6f)));
    o.local = p.xyz * V3(length(x), length(y), length(z));
    o.uv = p.xy;
    o.moss = 0;
    return o;
}

// `span` is above 0 for a textured model.
static Vtx point(const AbPoint *v, const AbBody *body, const AbBone *t, float span, bool paint, float time) {
    float4 a = V4(0, 0, 0, 0), b = a, c = a;
    for (int k = 0; k < 4 && (!k || (v->weights[0] < 255 && v->weights[k])); k++) {
        const AbBone *at = &t[body->bone + v->bones[k]];
        float w = v->weights[k] / 255.0f;
        a += v4(at->row0) * w; b += v4(at->row1) * w; c += v4(at->row2) * w;
    }
    Vtx o = placed(v->pos, V3(v->normal[0], v->normal[1], v->normal[2]), a, b, c);
    o.color = dyed(V3(v->color[0], v->color[1], v->color[2]) / 255.0f, v3(body->color), v->surface[1] / 255.0f);
    o.finish = V3(v->color[3] / 255.0f, v->surface[2] / 256.0f, v->surface[3] / 255.0f);
    if (span > 0) {
        o.uv = V2(v->color[0] | v->color[1] << 8, v->color[2] | v->color[3] << 8) / 65535.0f * span;
        o.color = mix(V3(1, 1, 1), v3(body->color), v->surface[1] / 255.0f);
        o.finish.x = fmaxf(v->normal[3], 0) / 127.0f;
        if (paint) {
            o.color = dyed(V3(v->bones[1], v->bones[2], v->bones[3]) / 255.0f, v3(body->color), v->surface[1] / 255.0f);
            o.moss = v->weights[1] / 255.0f;
        }
    }
    o.kind = surface_of_point(v->surface[0]);
    o.world += sway(o.kind, o.local, o.world, time);
    return o;
}

static Vtx vertex(const AbVert *v, const AbInst *i, float time, bool solid) {
    Vtx o = placed(v->pos, v3(v->normal), v4(i->row0), v4(i->row1), v4(i->row2));
    o.color = is_painted(v->mat) ? v3(v->color) : v3(v->color) * v3(i->color);
    o.finish = V3(1, 0.5f, 0);
    o.kind = surface_of(v->mat, i->misc[2], v3(v->color));
    if (solid) o.world += sway(o.kind, o.local, o.world, time);
    return o;
}

// A corner of an effect. Its middle goes in `local`.
static Vtx effect_corner(const AbVert *v, const AbInst *i) {
    Vtx o = placed(v->pos, v3(v->normal), v4(i->row0), v4(i->row1), v4(i->row2));
    if (is_ribbon(i->misc[0])) o.world = ribbon_at(v4(i->row0), v4(i->row1), v4(i->row2), o.uv);
    o.local = V3(i->row0[3], i->row1[3], i->row2[3]);
    o.color = o.finish = V3(0, 0, 0);
    o.kind = 0;
    return o;
}

static float4 cells[CELLS_X * CELLS_Y * CELLS_Z], ways[CELLS_X * CELLS_Y * CELLS_Z];
static Pic scene, near_map, far_map, bed, veil;  // the scene at SS times the size, colour and depth

// Draws one clipped triangle. `mode`: 0 solid, 1 water, 2 effects, 3 shadow, 4 the depth of solids,
// which goes first so that only what shows is shaded, 5 the wide shadow.
static void raster(WORLD, const float *color, const float *misc, const Model *model, const Picture *set, const Vtx *a, const Vtx *b, const Vtx *c, int mode) {
    const Pic *to = mode == 3 ? &near_map : mode == 5 ? &far_map : &scene;
    int w = to->w, h = to->h;
    float *zb = to->z;
    float ia = 1 / a->clip.w, ib = 1 / b->clip.w, ic = 1 / c->clip.w;
    float ax = (a->clip.x * ia * 0.5f + 0.5f) * w, ay = (0.5f - a->clip.y * ia * 0.5f) * h;
    float bx = (b->clip.x * ib * 0.5f + 0.5f) * w, by = (0.5f - b->clip.y * ib * 0.5f) * h;
    float cx = (c->clip.x * ic * 0.5f + 0.5f) * w, cy = (0.5f - c->clip.y * ic * 0.5f) * h;
    float area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (fabsf(area) < 1e-6f) return;
    // Solid meshes wind counter-clockwise seen from outside, which is clockwise with y down.
    bool holes = set && model->cut;
    if ((mode == 0 || mode == 4) && area > 0 && !holes) return;
    int x0 = (int)fmaxf(0, floorf(fminf(ax, fminf(bx, cx)))), x1 = (int)fminf(w - 1, ceilf(fmaxf(ax, fmaxf(bx, cx))));
    int y0 = (int)fmaxf(0, floorf(fminf(ay, fminf(by, cy)))), y1 = (int)fminf(h - 1, ceilf(fmaxf(ay, fmaxf(by, cy))));
    for (int y = y0; y <= y1; y++) for (int x = x0; x <= x1; x++) {
        float px = x + 0.5f, py = y + 0.5f;
        float u = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
        float v = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
        float t = 1 - u - v;
        if (u < 0 || v < 0 || t < 0) continue;
        float z = u * a->clip.z * ia + v * b->clip.z * ib + t * c->clip.z * ic;
        int k = y * w + x;
        bool painted_on = mode == 2 && is_mark(misc[0]);  // see fx_f in metal.inc
        if ((z > zb[k] && !painted_on) || z < 0) continue;
        if ((mode == 0 || mode == 4) && color[3] < 1 && color[3] < screen_door(V2(x / SS + 0.5f, y / SS + 0.5f))) continue;
        if (mode > 2 && !holes) { zb[k] = z; continue; }
        float q = u * ia + v * ib + t * ic;
        float fa = u * ia / q, fb = v * ib / q, fc = t * ic / q;
        float2 uv = a->uv * fa + b->uv * fb + c->uv * fc, step[2] = {V2(0, 0), V2(0, 0)};
        // How the texture coordinate changes to the next whole pixel, which on screen is SS samples away.
        if (set) for (int i = 0, one = mode == 3 || mode == 5 ? 1 : SS; i < 2; i++) {
            float ex = px + (i ? 0 : one), ey = py + (i ? one : 0);
            float eu = ((bx - ex) * (cy - ey) - (by - ey) * (cx - ex)) / area * ia, ev = ((cx - ex) * (ay - ey) - (cy - ey) * (ax - ex)) / area * ib;
            float et = (1 - eu / ia - ev / ib) * ic, eq = eu + ev + et;
            step[i] = (a->uv * eu + b->uv * ev + c->uv * et) / eq - uv;
        }
        float4 paint = set ? painted(&set[AB_COLOR], uv, step[0], step[1], V4(1, 1, 1, 1)) : V4(1, 1, 1, 1);
        if (holes && paint.w < 0.5f) continue;
        if (mode > 2) { zb[k] = z; continue; }
        float3 wp = a->world * fa + b->world * fb + c->world * fc;
        float behind = G.screen.z * G.screen.w / (G.screen.w - scene.z[k] * (G.screen.w - G.screen.z));
        if (mode == 2) {
            float4 r = shade_effect(true, true, true, &scene, V2(px / w, py / h), a->uv * fa + b->uv * fb + c->uv * fc, v4(color), v4(misc), behind - dot(wp - G.eye.xyz, G.fwd.xyz), a->local,
                                    G.eye.xyz + view_ray(V2(px / w, py / h), AIR) * behind, AIR);
            scene.c[k] = V4(r.xyz, 0) + scene.c[k] * (1 - r.w);
        } else if (mode == 1) {
            float3 bed_at = G.eye.xyz + view_ray(V2(px / w, py / h), AIR) * behind;
            float fog = veil_at(&veil, wp, AIR);
            scene.c[k] = V4(veiled(shade_water(wp, unveiled(scene.c[k].xyz, fog, AIR), bed_at, bed_depth(&bed, wp, AIR), sun_at(&near_map, &far_map, wp, V3(0, 1, 0), false, AIR), cells, ways, AIR), fog, AIR), 1);
        } else {
            float3 n = normalize(a->normal * fa + b->normal * fb + c->normal * fc);
            float3 col = a->color * fa + b->color * fb + c->color * fc, bent = n, finish = a->finish * fa + b->finish * fb + c->finish * fc;
            if (holes) col = mossy(col * leaf_color(paint), a->moss * fa + b->moss * fb + c->moss * fc);
            else if (set) {
                float4 tilt = painted(&set[AB_NORMAL], uv, step[0], step[1], V4(0.5f, 0.5f, 0, 1));
                bent = tilted(n, tilt.xy * 2 - 1, b->world - a->world, c->world - a->world, b->uv - a->uv, c->uv - a->uv);
                col = mossy(col * (a->kind == 8 ? crown_color(paint) : paint.xyz), a->moss * fa + b->moss * fb + c->moss * fc);
                finish.x *= painted(&set[AB_OPEN], uv, step[0], step[1], V4(1, 1, 1, 1)).x;
                if (a->kind == 8) finish.x *= 0.45f + 0.55f * paint.w;
            }
            bool place = !model || !ab_is_person((uint32_t)(model - models));
            float3 shaded = shade_surface(a->kind, col, bent, a->local * fa + b->local * fb + c->local * fc, wp, V3(misc[0], misc[1], misc[3]), finish, set ? 0 : 1, !model || ab_is_person((uint32_t)(model - models)), place, meets_sun(a->kind, n, AIR) ? sun_at(&near_map, &far_map, wp, n, is_close(wp, AIR), AIR) : 1, cells, ways, AIR);
            // Bodies come and go as a whole, so the fog of war lies on everything else.
            scene.c[k] = V4(place && misc[3] < 0.5f ? veiled(shaded, veil_at(&veil, wp, AIR), AIR) : shaded, 1);
        }
    }
}

static Vtx lerp_v(const Vtx *a, const Vtx *b, float t) {
    Vtx o = *a;
    o.clip = a->clip + (b->clip - a->clip) * t; o.world = a->world + (b->world - a->world) * t;
    o.normal = a->normal + (b->normal - a->normal) * t; o.color = a->color + (b->color - a->color) * t;
    o.uv = a->uv + (b->uv - a->uv) * t; o.local = a->local + (b->local - a->local) * t;
    o.finish = a->finish + (b->finish - a->finish) * t; o.moss = a->moss + (b->moss - a->moss) * t;
    return o;
}

// Draws a mesh for an instance, or one of a model for a body.
static void draw(WORLD, const AbInst *in, const AbBody *body, const AbBone *t, const Model *model, const Mesh *m, int mode) {
    const Picture *set = model && model->set && sets[model->set - 1][AB_COLOR].count ? sets[model->set - 1] : NULL;
    const float4 *vp = mode == 3 ? G.light_vp : mode == 5 ? G.light_far : G.view_proj;
    Vtx *vs = malloc(m->nv * sizeof *vs);
    for (size_t i = 0; i < m->nv; i++) { vs[i] = body ? point(&m->p[i], body, t, set ? model->span : 0, set && model->painted, G.eye.w) : mode == 2 ? effect_corner(&m->v[i], in) : vertex(&m->v[i], in, G.eye.w, mode != 1); vs[i].clip = xf(vp, vs[i].world); }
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
        for (int k = 2; k < n; k++) raster(AIR, body ? body->color : in->color, body ? body->misc : in->misc, model, set, &o[0], &o[k - 1], &o[k], mode);
    }
    free(vs);
}

static float4 sample(uint32_t s, float2 uv) {
    if (!tex_u8[s].d) return V4(0, 0, 0, 0);
    float x = uv.x * tex_u8[s].w - 0.5f, y = uv.y * tex_u8[s].h - 0.5f;
    int xi = (int)floorf(x), yi = (int)floorf(y);
    float4 r = V4(0, 0, 0, 0);
    for (int j = 0; j < 2; j++) for (int i = 0; i < 2; i++) {
        int cx = xi + i, cy = yi + j;
        cx = cx < 0 ? 0 : cx >= (int)tex_u8[s].w ? (int)tex_u8[s].w - 1 : cx;
        cy = cy < 0 ? 0 : cy >= (int)tex_u8[s].h ? (int)tex_u8[s].h - 1 : cy;
        float k = (i ? x - xi : 1 - x + xi) * (j ? y - yi : 1 - y + yi);
        const uint8_t *d = tex_u8[s].d + ((size_t)cy * tex_u8[s].w + cx) * tex_u8[s].ch;
        r += (tex_u8[s].ch == 1 ? V4(d[0], d[0], d[0], 255) : V4(d[0], d[1], d[2], d[3])) * (k / 255);
    }
    return r;
}

static Pic blank(int w, int h, bool color, bool depth) {
    Pic p = {w, h, color ? calloc((size_t)w * h, sizeof(float4)) : NULL, depth ? malloc(sizeof(float) * w * h) : NULL};
    for (int i = 0; depth && i < w * h; i++) p.z[i] = 1;
    return p;
}
// What slot `s` holds, for shading to read.
static Pic one_channel(uint32_t s) {
    Pic p = blank(tex_u8[s].w ? tex_u8[s].w : 1, tex_u8[s].h ? tex_u8[s].h : 1, true, false);
    for (size_t i = 0; tex_u8[s].d && i < (size_t)p.w * p.h; i++) p.c[i] = V4(tex_u8[s].d[i], 0, 0, 255) / 255;
    return p;
}
static void drop(Pic *p) { free(p->c); free(p->z); }

// Runs EXPR for every pixel of a new W by H picture named NAME; `uv` is the pixel's place in 0..1.
#define PASS(NAME, PW, PH, EXPR) \
    Pic NAME = blank(PW, PH, true, false); \
    for (int y = 0; y < NAME.h; y++) for (int x = 0; x < NAME.w; x++) { \
        float2 px = V2(x + 0.5f, y + 0.5f), uv = px / V2(NAME.w, NAME.h); \
        (void)px; \
        NAME.c[(size_t)y * NAME.w + x] = EXPR; \
    }

// The screen passes, in the order metal_host.m runs them. Returns the finished picture without the HUD.
static float3 *finish(WORLD) {
    Pic full = blank(W, H, true, true);
    for (int y = 0; y < full.h; y++) for (int x = 0; x < full.w; x++) {
        float4 s = V4(0, 0, 0, 0);
        for (int j = 0; j < SS; j++) for (int i = 0; i < SS; i++) s += scene.c[(size_t)(y * SS + j) * scene.w + x * SS + i];
        full.c[(size_t)y * W + x] = s / (SS * SS);
        full.z[(size_t)y * W + x] = scene.z[(size_t)y * SS * scene.w + x * SS];
    }
    float2 one = 1 / V2(W, H);
    int hw = ((int)W + 1) / 2, hh = ((int)H + 1) / 2;
    PASS(raw, hw, hh, shade_air(&full, &far_map, uv - 0.5f * one, px, one, AIR))
    PASS(half, hw, hh, shade_smooth(&raw, uv, V2(1.0f / hw, 0)))
    PASS(air, hw, hh, shade_smooth(&half, uv, V2(0, 1.0f / hh)))
    PASS(streaks, hw, hh, G.weather.z > 0 ? court_streaks(&full, uv, AIR) : V4(0, 0, 0, 0))
    Pic glow[GLOWS];
    int n = 0;
    for (const Pic *from = &full; n < GLOWS && (n == 0 || from->h > 20); from = &glow[n++]) {
        PASS(small, n ? (from->w + 1) / 2 : (from->w + 3) / 4, n ? (from->h + 1) / 2 : (from->h + 3) / 4, shade_shrink(from, uv, 1 / V2(from->w, from->h), n == 0))
        glow[n] = small;
    }
    for (int i = n - 2; i >= 0; i--) {
        PASS(wide, glow[i].w, glow[i].h, shade_spread(&glow[i + 1], &glow[i], uv, 1 / V2(glow[i + 1].w, glow[i + 1].h)))
        drop(&glow[i]);
        glow[i] = wide;
    }
    float3 *out = malloc(sizeof(float3) * W * H);
    for (uint32_t y = 0; y < H; y++) for (uint32_t x = 0; x < W; x++) out[y * W + x] = shade_final(&full, &air, &glow[0], &streaks, &full, V2(x + 0.5f, y + 0.5f) * one, 0.5f / V2(hw, hh), G.weather.z > 0, AIR);
    for (int i = 0; i < n; i++) drop(&glow[i]);
    drop(&full); drop(&raw); drop(&half); drop(&air); drop(&streaks);
    return out;
}

// Draws every range of one pass, leaving out what its view can't see.
static void draw_ranges(WORLD, const AbEyes *eyes, uint32_t pass, int mode, const AbInst *inst, size_t ni, const AbRange *r, size_t nr,
                        const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    int view = mode == 3 ? NEAR_SHADOW : mode == 5 ? FAR_SHADOW : CAMERA;
    for (size_t k = 0; k < nr; k++) {
        if ((r[k].pass & ~(uint32_t)AB_NO_SHADOW) != pass || (view != CAMERA && r[k].pass & AB_NO_SHADOW)) continue;
        size_t end = (size_t)r[k].first + r[k].count;
        if (pass >= 4) {
            if (r[k].mesh >= MODELS || end > nb) continue;
            const Model *m = &models[r[k].mesh];
            for (size_t i = r[k].first; i < end; i++) {
                if (view == CAMERA && b[i].color[3] < AB_FAINT) continue;
                if (!b[i].bones || (size_t)b[i].bone + b[i].bones > nt) continue;
                int level = ab_level(eyes, view, m->levels[0].ball, m->until, m->count, &b[i], &t[b[i].bone]);
                if (level >= 0) draw(AIR, NULL, &b[i], t, m, &m->levels[level], mode);
            }
            continue;
        }
        if (r[k].mesh >= MESHES || end > ni) continue;
        const Mesh *m = &meshes[r[k].mesh];
        for (size_t i = r[k].first; i < end; i++) {
            if (view == CAMERA && pass != 2 && inst[i].color[3] < AB_FAINT) continue;  // a ribbon may start from nothing
            if (ab_seen(eyes, view, ab_placed(m->ball, inst[i].row0, inst[i].row1, inst[i].row2))) draw(AIR, &inst[i], NULL, NULL, NULL, m, mode);
        }
    }
}

void ab_scenery(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    Globals globals;
    WORLD = &globals;
    memcpy(&globals, g, sizeof globals);
    const AbEyes eyes = ab_eyes(g);
    drop(&far_map);
    far_map = blank(WIDE_SHADOW, WIDE_SHADOW, false, true);
    static const uint32_t passes[] = {0, 3, 4, 5};
    for (int i = 0; i < 4; i++) draw_ranges(AIR, &eyes, passes[i], 5, inst, ni, r, nr, b, nb, t, nt);
}

int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbQuad *q, size_t nq,
                   const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    if (!shot[0]) return 0;
    Globals globals;
    WORLD = &globals;
    memcpy(&globals, g, sizeof globals);
    const AbEyes eyes = ab_eyes(g);
    for (int i = 0; i < CELLS_X * CELLS_Y * CELLS_Z; i++) {
        Cell c = shade_cell(V3((i % CELLS_X + 0.5f) / CELLS_X, (i / CELLS_X % CELLS_Y + 0.5f) / CELLS_Y, (i / (CELLS_X * CELLS_Y) + 0.5f) / CELLS_Z), AIR);
        cells[i] = c.light;
        ways[i] = c.way;
    }
    scene = blank(W * SS, H * SS, true, true);
    near_map = blank(SHADOW, SHADOW, false, true);
    if (!far_map.z) far_map = blank(WIDE_SHADOW, WIDE_SHADOW, false, true);
    bed = one_channel(2);
    veil = one_channel(4);
    static const struct { uint32_t pass; int mode; } order[] = {
        {0, 3}, {3, 3}, {4, 3}, {5, 3}, {0, 4}, {3, 4}, {4, 4}, {5, 4}, {0, 0}, {3, 0}, {4, 0}, {5, 0}, {1, 1}, {2, 2}};
    for (size_t o = 0; o < sizeof order / sizeof *order; o++) {
        // The sky fills what the solids left open, before water and effects go over it.
        if (order[o].mode == 1) for (int k = 0; k < scene.w * scene.h; k++) if (scene.z[k] >= 1) {
            float2 uv = V2(k % scene.w + 0.5f, k / scene.w + 0.5f) / V2(scene.w, scene.h);
            scene.c[k] = V4(sky_color(normalize(view_ray(uv, AIR)), 1, AIR), 0);
        }
        draw_ranges(AIR, &eyes, order[o].pass, order[o].mode, inst, ni, r, nr, b, nb, t, nt);
    }
    float3 *out = finish(AIR);
    for (size_t i = 0; i < nq; i++) {
        const AbQuad *a = &q[i];
        float qx = a->rect[0], qy = a->rect[1], qw = a->rect[2], qh = a->rect[3];
        for (int y = (int)fmaxf(0, floorf(qy)); y < (int)H && y < qy + qh; y++) for (int x = (int)fmaxf(0, floorf(qx)); x < (int)W && x < qx + qw; x++) {
            float2 px = V2(x + 0.5f - qx, y + 0.5f - qy);
            float2 uv = V2(mix(a->uv[0], a->uv[2], px.x / qw), mix(a->uv[1], a->uv[3], px.y / qh));
            float4 c = shade_quad(px, V2(qw, qh), v4(a->color), v4(a->misc), sample(a->misc[0] == 5 ? 4 : a->misc[0] == 4 ? 3 : a->misc[0] > 2.5f ? 1 : 0, uv));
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
            uint8_t b[3] = {to_screen(c.x), to_screen(c.y), to_screen(c.z)};
            fwrite(b, 1, 3, f);
        }
        ok = fclose(f) == 0;
    }
    drop(&scene); drop(&near_map); drop(&bed); drop(&veil); free(out);
    shot[0] = 0;
    return ok ? 1 : -1;
}
