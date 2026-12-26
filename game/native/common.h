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

static inline AbBall ab_ball(const AbVert *v, const uint32_t *ix, size_t ni) {
    float lo[3] = {INFINITY, INFINITY, INFINITY}, hi[3] = {-INFINITY, -INFINITY, -INFINITY};
    for (size_t i = 0; i < ni; i++) for (int k = 0; k < 3; k++) {
        lo[k] = fminf(lo[k], v[ix[i]].pos[k]);
        hi[k] = fmaxf(hi[k], v[ix[i]].pos[k]);
    }
    AbBall b = {{(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2}, 0};
    b.r = sqrtf((hi[0] - lo[0]) * (hi[0] - lo[0]) + (hi[1] - lo[1]) * (hi[1] - lo[1]) + (hi[2] - lo[2]) * (hi[2] - lo[2])) / 2;
    return b;
}

// The ball as an instance places it, with room for swaying in the wind.
static inline AbBall ab_placed(AbBall b, const AbInst *i) {
    const float *rows[3] = {i->row0, i->row1, i->row2};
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
static inline size_t ab_pieces(const AbVert *v, const uint32_t *ix, size_t ni, uint32_t *out, AbPiece *pieces, size_t most) {
    AbBall all = ab_ball(v, ix, ni);
    size_t across = 1;
    while (ni > 30000 && (across + 1) * (across + 1) <= most) across++;
    uint32_t *cell = malloc((ni / 3 + 1) * sizeof *cell);
    if (!cell || across == 1) {
        free(cell);
        memcpy(out, ix, ni * sizeof *ix);
        pieces[0] = (AbPiece){all, 0, (uint32_t)ni};
        return 1;
    }
    for (size_t t = 0; t < ni / 3; t++) {
        const float *p = v[ix[t * 3]].pos;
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
        p.ball = ab_ball(v, out + p.first, p.count);
        pieces[made++] = p;
    }
    free(cell);
    return made;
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
