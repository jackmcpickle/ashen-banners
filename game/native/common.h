// What both hosts do the same way on the CPU.
#pragma once
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include "host.h"

enum { MESHES = 512, MODELS = 512, LEVELS = 4, SETS = 256, MIPS = 14 };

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

// Texels across the two shadow maps. shade.inc knows them too.
enum { SHADOW = 2048, WIDE_SHADOW = 4096 };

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
