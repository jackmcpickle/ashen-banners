// The whole surface between Blood and the machine. metal_host.m implements it on macOS and
// soft_host.c implements it without a GPU, for tests and captures on any system.
#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct { float pos[3], normal[3], color[3], mat; } AbVert;           // 40 bytes
// Solids: color.w is opacity (below 1 leaves out pixels), misc is glow, flash,
// the surface guess, and the champion rim (1 jade, 2 cinder, 3 the player).
typedef struct { float row0[4], row1[4], row2[4], color[4], misc[4]; } AbInst; // 80 bytes
typedef struct { uint32_t mesh, first, count, pass; } AbRange;               // pass: 0 solid, 1 water, 2 effects, 3 solid and fading
typedef struct { float rect[4], uv[4], color[4], misc[4]; } AbQuad;          // 64 bytes
typedef struct {
    float view_proj[16];                // column-major, clip z in 0..1
    float light_vp[16], light_far[16];  // shadow maps: sharp round the hero, and wide
    float eye[4];                       // w: time in seconds
    float sun[4];                       // direction to the sun; w: shadow strength
    float sun_color[4], sky[4], ground[4];
    float fog[4];                       // w: density
    float right[4], up[4], fwd[4];      // camera axes; w: half the view's width and height at distance 1
    float screen[4];                    // width, height in points; near and far planes
    float lamps[48];                    // 6 lights, brightest first: place and reach, then colour
} AbGlobals;
typedef struct {
    double dt;
    uint64_t down, pressed;             // key bits, see KEY_* in host.blood
    float mouse_dx, mouse_dy, wheel;
    float mouse_x, mouse_y;             // points from the top left
    float width, height;
    uint32_t quit;
} AbInput;

// game/abi_tests.blood checks the same sizes from the Blood side.
_Static_assert(sizeof(AbVert) == 40, "AbVert");
_Static_assert(sizeof(AbInst) == 80, "AbInst");
_Static_assert(sizeof(AbRange) == 16, "AbRange");
_Static_assert(sizeof(AbQuad) == 64, "AbQuad");
_Static_assert(sizeof(AbGlobals) == 544, "AbGlobals");
_Static_assert(sizeof(AbInput) == 56, "AbInput");

int32_t ab_open(uint32_t width, uint32_t height, uint32_t shot);
void ab_mesh(uint32_t id, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni);
// Slots: 0 the font, 1 the battlefield map, 2 the height of the ground (see bed_depth in shade.inc).
void ab_texture(uint32_t slot, uint32_t w, uint32_t h, uint32_t channels, const uint8_t *data, size_t n);
void ab_poll(AbInput *in);
void ab_grab(uint32_t on);
// 0 drawn, 1 drawn and the capture saved, 2 nothing to draw on just now, -1 failed
int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbQuad *q, size_t nq);
int32_t ab_capture(const uint8_t *path, size_t n);
