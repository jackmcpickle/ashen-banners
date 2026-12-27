// What both hosts do the same way on the CPU: leaving out what a view can't see, and random numbers.
#pragma once
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include "host.h"

typedef struct { float at[3], r; } AbBall;    // a ball round some triangles
typedef struct { float side[4][4]; } AbSides; // the left, right, bottom and top of a view, facing in
typedef struct { AbBall ball; uint32_t first, count; } AbPiece; // a run of a mesh's index list

// Casters smaller than this many metres across the middle stay out of the wide shadow map, whose
// texels are too coarse to show them.
#define AB_SMALL_CASTER 0.75f

enum { MESHES = 512, MODELS = 512, LEVELS = 4, SETS = 256, MIPS = 14 };

// Models below 128 are champions and troops, as are two of the stand-ins at the very end. The rest are scenery.
static inline bool ab_is_person(uint32_t model) { return model < 128 || model > 509; }

// Bytes in a set's picture of this kind, or 0 if the numbers make no sense.
static inline size_t ab_blocks(uint32_t kind, uint32_t w, uint32_t h, uint32_t levels) {
    if (kind > AB_OPEN || !w || !h || w % 4 || h % 4 || w > 8192 || h > 8192 || !levels || levels > MIPS || (levels > 1 && !((w > h ? w : h) >> (levels - 1)))) return 0;
    size_t n = 0;
    for (uint32_t k = 0; k < levels; k++) {
        size_t bw = (w >> k) + 3, bh = (h >> k) + 3;
        n += (bw < 4 ? 1 : bw / 4) * (bh < 4 ? 1 : bh / 4) * (kind == AB_NORMAL ? 16 : 8);
    }
    return n;
}

// Vertices of either kind start with their position, so these two take any, with the size of one.
static inline const float *ab_at(const void *v, size_t size, uint32_t i) { return (const float *)((const char *)v + size * i); }

static inline AbBall ab_ball(const void *v, size_t size, const uint32_t *ix, size_t ni) {
    float lo[3] = {INFINITY, INFINITY, INFINITY}, hi[3] = {-INFINITY, -INFINITY, -INFINITY};
    for (size_t i = 0; i < ni; i++) for (int k = 0; k < 3; k++) {
        lo[k] = fminf(lo[k], ab_at(v, size, ix[i])[k]);
        hi[k] = fmaxf(hi[k], ab_at(v, size, ix[i])[k]);
    }
    AbBall b = {{(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2}, 0};
    b.r = sqrtf((hi[0] - lo[0]) * (hi[0] - lo[0]) + (hi[1] - lo[1]) * (hi[1] - lo[1]) + (hi[2] - lo[2]) * (hi[2] - lo[2])) / 2;
    return b;
}

// The ball as an instance places it, with room for swaying in the wind.
static inline AbBall ab_placed(AbBall b, const float *row0, const float *row1, const float *row2) {
    const float *rows[3] = {row0, row1, row2};
    AbBall o;
    float most = 0;
    for (int k = 0; k < 3; k++) {
        o.at[k] = rows[k][0] * b.at[0] + rows[k][1] * b.at[1] + rows[k][2] * b.at[2] + rows[k][3];
        most = fmaxf(most, rows[0][k] * rows[0][k] + rows[1][k] * rows[1][k] + rows[2][k] * rows[2][k]);
    }
    o.r = b.r * sqrtf(most) + 0.2f;
    return o;
}

static inline AbSides ab_sides(const float m[16]) {
    AbSides s;
    for (int k = 0; k < 4; k++) {
        float *p = s.side[k], sign = k % 2 ? -1 : 1;
        for (int c = 0; c < 4; c++) p[c] = m[c * 4 + 3] + sign * m[c * 4 + k / 2];
        float l = fmaxf(sqrtf(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]), 1e-9f);
        for (int c = 0; c < 4; c++) p[c] /= l;
    }
    return s;
}

static inline bool ab_in_view(const AbSides *s, AbBall b) {
    for (int k = 0; k < 4; k++) if (s->side[k][0] * b.at[0] + s->side[k][1] * b.at[1] + s->side[k][2] * b.at[2] + s->side[k][3] < -b.r) return false;
    return true;
}

// Splits a big mesh, such as the ground, into pieces by where its triangles lie on the map, `out`
// receiving its index list in the new order. Returns how many pieces there are, at most `most`.
static inline size_t ab_pieces(const void *v, size_t size, const uint32_t *ix, size_t ni, uint32_t *out, AbPiece *pieces, size_t most) {
    AbBall all = ab_ball(v, size, ix, ni);
    size_t across = 1;
    while (ni > 30000 && all.r > 20 && (across + 1) * (across + 1) <= most) across++;
    uint32_t *cell = malloc((ni / 3 + 1) * sizeof *cell);
    if (!cell || across == 1) {
        free(cell);
        memcpy(out, ix, ni * sizeof *ix);
        pieces[0] = (AbPiece){all, 0, (uint32_t)ni};
        return 1;
    }
    for (size_t t = 0; t < ni / 3; t++) {
        const float *p = ab_at(v, size, ix[t * 3]);
        float x = (p[0] - all.at[0]) / (2 * all.r) + 0.5f, z = (p[2] - all.at[2]) / (2 * all.r) + 0.5f;
        cell[t] = (uint32_t)(fminf(fmaxf(z, 0), 0.9999f) * across) * (uint32_t)across + (uint32_t)(fminf(fmaxf(x, 0), 0.9999f) * across);
    }
    size_t made = 0, at = 0;
    for (uint32_t c = 0; c < across * across; c++) pieces[c] = (AbPiece){{{0, 0, 0}, 0}, 0, 0};
    for (size_t t = 0; t < ni / 3; t++) pieces[cell[t]].count += 3;
    for (uint32_t c = 0; c < across * across; c++) {
        pieces[c].first = (uint32_t)at;
        at += pieces[c].count;
        pieces[c].count = 0;
    }
    for (size_t t = 0; t < ni / 3; t++) {
        AbPiece *p = &pieces[cell[t]];
        memcpy(out + p->first + p->count, ix + t * 3, 3 * sizeof *ix);
        p->count += 3;
    }
    for (uint32_t c = 0; c < across * across; c++) if (pieces[c].count) {
        AbPiece p = pieces[c];
        p.ball = ab_ball(v, size, out + p.first, p.count);
        pieces[made++] = p;
    }
    free(cell);
    return made;
}

// Texels across the two shadow maps. shade.inc knows them too.
enum { SHADOW = 2048, WIDE_SHADOW = 4096 };

// Anything fainter than this is left out of the camera's view altogether, and only casts its shadow.
#define AB_FAINT 0.04f

enum { NEAR_SHADOW, FAR_SHADOW, CAMERA, VIEWS };
typedef struct { AbSides sides[VIEWS]; float eye[3], tall; } AbEyes;

static inline AbEyes ab_eyes(const AbGlobals *g) {
    AbEyes e = {{ab_sides(g->light_vp), ab_sides(g->light_far), ab_sides(g->view_proj)}, {g->eye[0], g->eye[1], g->eye[2]}, g->up[3]};
    return e;
}

// Can a view see an instance, given the ball round it? Small casters stay out of the wide shadow map.
static inline bool ab_seen(const AbEyes *e, int view, AbBall b) { return !(view == FAR_SHADOW && b.r < AB_SMALL_CASTER) && ab_in_view(&e->sides[view], b); }

// The level of detail of a model that a view needs for a body, or -1 for none. Shadows make do with
// one level less, and the wide map with the coarsest.
static inline int ab_level(const AbEyes *e, int view, AbBall ball, const float until[LEVELS], int levels, const AbBody *b, const AbBone *t) {
    AbBall at = ab_placed(ball, t->row0, t->row1, t->row2);
    float size = at.r;
    // A bent body reaches out of the ball round its first pose.
    if (b->bones > 1) at.r *= 1.5f;
    if (!levels || !ab_seen(e, view, at)) return -1;
    float d[3] = {at.at[0] - e->eye[0], at.at[1] - e->eye[1], at.at[2] - e->eye[2]};
    float share = size / (fmaxf(sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]), 0.1f) * e->tall);
    int k = view == FAR_SHADOW ? levels - 1 : view == NEAR_SHADOW ? 1 : 0;
    for (int j = 0; j < levels - 1 && share < until[j]; j++) if (k < j + 1 + (view == NEAR_SHADOW)) k = j + 1 + (view == NEAR_SHADOW);
    return k < levels ? k : levels - 1;
}

// What the lamps shed is worked out once for each cell of a grid that fills the view: across, down, and
// away from the eye, where cells grow with distance. shade_cell in shade.inc fills it.
enum { CELLS_X = 48, CELLS_Y = 30, CELLS_Z = 32 };

// The most pixels the scene is drawn with, a step at a time; anything larger is scaled up from that.
// The HUD is always drawn at full size. The first step is a whole 2560 by 1600 window.
enum { AB_STEPS = 5 };
static const double ab_most_pixels[AB_STEPS] = {4.2e6, 3.4e6, 2.7e6, 2.1e6, 1.6e6};

typedef struct { int step, frames, calm, patience; double sum; } AbPace;

// Call once a frame with the GPU's milliseconds for the last one. A second and a half too slow for 60
// frames a second steps down. Stepping up takes much longer, with room to spare, and longer again each
// time it turned out wrong, so the picture doesn't waver between two steps.
static inline void ab_keep_pace(AbPace *p, double ms) {
    p->sum += ms;
    if (++p->frames < 90) return;
    double mean = p->sum / p->frames;
    p->sum = 0;
    p->frames = 0;
    if (!p->patience) p->patience = 6;
    if (mean > 14.5) {
        if (p->step < AB_STEPS - 1) p->step++;
        if (p->patience < 100) p->patience *= 2;
        p->calm = 0;
    } else if (p->step > 0 && mean * ab_most_pixels[p->step - 1] / ab_most_pixels[p->step] < 11) {
        if (++p->calm >= p->patience) {
            p->step--;
            p->calm = 0;
        }
    } else p->calm = 0;
}

enum { GRAIN = 256 };

// A square of random bytes, the same on every machine. vnoise in shade.inc blends between them.
static inline void ab_grain(uint8_t out[GRAIN * GRAIN]) {
    uint32_t x = 2463534242u;
    for (int i = 0; i < GRAIN * GRAIN; i++) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        out[i] = (uint8_t)(x >> 11);
    }
}
