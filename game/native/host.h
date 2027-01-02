// The whole surface between Blood and the machine. metal_host.m implements it on macOS and
// soft_host.c implements it without a GPU, for tests and captures on any system.
#pragma once
#include <stddef.h>
#include <stdint.h>

typedef struct { float pos[3], normal[3], color[3], mat; } AbVert;           // 40 bytes
// Solids: color.w is opacity (below 1 leaves out pixels), misc is glow, flash,
// the surface guess, and the champion rim (1 jade, 2 cinder, 3 the player).
typedef struct { float row0[4], row1[4], row2[4], color[4], misc[4]; } AbInst; // 80 bytes
// Some instances or bodies, one after another, with the same triangles: `take` of the index list, after the first `from`.
// pass: 0 solid, 1 water, 2 effects, 3 solid and fading; 4 bodies, 5 bodies fading. For the last two `mesh` is a model,
// `level` its level of detail, and `first` and `count` pick from the list of bodies. `person`: a champion or a soldier, and
// not a place. scene/plan.blood works out what each view sees.
typedef struct { uint32_t mesh, level, pass, first, count, from, take, person; } AbRun;

// Models: smooth meshes with levels of detail, bent by bones. A rigid one has a single bone.
typedef struct {
    float pos[3];
    int8_t normal[4];     // -127 to 127; on a textured model the last is baked occlusion, 127 open
    uint8_t color[4];     // the square roots of linear red, green and blue; then baked occlusion, 255 open.
                          // On a textured model: u then v, two uint16 where 65535 is the model's span
    uint8_t surface[4];   // what it's made of, how far it takes the body's colour, gloss (128 usual), glow
    uint8_t bones[4], weights[4];  // counted from the body's first bone; weights add up to 255, and past the
                                   // first, one of 0 ends the list
} AbPoint;                                                                  // 32 bytes
typedef struct { float row0[4], row1[4], row2[4]; } AbBone;                 // from the model to the world, 48 bytes
typedef struct { float color[4], misc[4]; uint32_t bone, bones, spare[2]; } AbBody; // color and misc as in AbInst, 48 bytes
typedef struct { float rect[4], uv[4], color[4], misc[4]; } AbQuad;          // 64 bytes
typedef struct {
    float view_proj[16];                // column-major, clip z in 0..1
    float light_vp[16], light_far[16];  // shadow maps: sharp round the hero, and the whole battlefield
    float eye[4];                       // w: time in seconds
    float sun[4];                       // direction to the sun; w: shadow strength
    float sun_color[4], sky[4], ground[4];
    float fog[4];                       // w: density
    float right[4], up[4], fwd[4];      // camera axes; w: half the view's width and height at distance 1, then how much
                                        // fog of war there is, 0 for none
    float screen[4];                    // width, height in points; near and far planes
    float weather[4];                   // where the hero is: how much night, sunset, wet paving in view; then metres along the field
    float lamps[256];                   // 32 lights, brightest first: place and reach, then colour
} AbGlobals;
typedef struct {
    double dt;
    uint64_t down, pressed;             // key bits, see KEY_* in host.blood
    uint64_t typed;                     // letters since the last frame, the first one lowest; 8 is a backspace
    float mouse_dx, mouse_dy, wheel;
    float mouse_x, mouse_y;             // points from the top left
    float width, height;
    uint32_t quit;
    uint32_t full;                      // whether the window fills the screen, however it came to
} AbInput;

// game/abi_tests.blood checks the same sizes from the Blood side.
_Static_assert(sizeof(AbVert) == 40, "AbVert");
_Static_assert(sizeof(AbInst) == 80, "AbInst");
_Static_assert(sizeof(AbRun) == 32, "AbRun");
_Static_assert(sizeof(AbPoint) == 32, "AbPoint");
_Static_assert(sizeof(AbBone) == 48, "AbBone");
_Static_assert(sizeof(AbBody) == 48, "AbBody");
_Static_assert(sizeof(AbQuad) == 64, "AbQuad");
_Static_assert(sizeof(AbGlobals) == 1392, "AbGlobals");
_Static_assert(sizeof(AbInput) == 72, "AbInput");

// 0 on success; otherwise the reason has been printed: 1 no GPU, 2 shaders, 3 pipelines, 4 settings, 5 textures.
int32_t ab_open(uint32_t width, uint32_t height, uint32_t shot);
void ab_mesh(uint32_t id, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni);
// One level of detail of a model, finest first.
void ab_model(uint32_t id, uint32_t level, const AbPoint *v, size_t nv, const uint32_t *ix, size_t ni);
// One picture of a texture set, which any number of models can wear. `blocks` holds `levels` mipmaps,
// largest first, back to back. Sizes must be multiples of 4. A set needs a colour picture; without the
// others it's smooth and open.
enum { AB_COLOR, AB_NORMAL, AB_OPEN };  // BC1, sRGB; BC5, x along u and y along v, 0.5 is flat; BC4, 1 is open
int32_t ab_paint(uint32_t set, uint32_t kind, uint32_t w, uint32_t h, uint32_t levels, const uint8_t *blocks, size_t n);
// Dresses a model in a set. Texture coordinates run from 0 to `span` and repeat at each whole number.
void ab_dress(uint32_t model, uint32_t set, float span);
// Says that the vertices of a rigid textured model carry paint in the bytes that bones would use:
// bones[1..3] are a colour that multiplies the texture, stored as square roots, so 255s change nothing,
// and weights[1] is how mossy the place is. bones[0] stays 0 and weights[0] 255, which is what keeps
// every pass from reading the rest as bones.
void ab_painted(uint32_t model);
// Says that a dressed model is cut out by its colour picture: texels under half opaque are holes, in the
// shadow maps too. Both sides show, lit by the normals as they are, and it has no bumps. For cards of leaves.
void ab_cutout(uint32_t model);
// Slots: 0 the font, 1 the battlefield map, 2 the height of the ground (see bed_depth in shade.inc),
// 3 the paintings of the title, 4 where the player's side has sight (see veiled in shade.inc).
void ab_texture(uint32_t slot, uint32_t w, uint32_t h, uint32_t channels, const uint8_t *data, size_t n);
void ab_poll(AbInput *in);
void ab_grab(uint32_t on);
// Fills the screen, or goes back to a window. It takes a moment; AbInput.full says when.
void ab_full(uint32_t on);
// The still scenery, for the shadow map of the whole battlefield. Give all of it, seen or not, at the
// start and again when some of it falls, in the runs of `Plan.field`. The new map is drawn over several frames, then takes over.
void ab_scenery(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRun *r, size_t nr, const AbBody *b, size_t nb, const AbBone *t, size_t nt);
// Draws a picture. Runs before number `camera` are for the sharp shadow map, and the others for the camera.
// 0 drawn, 1 drawn and the capture saved, 2 nothing to draw on just now, -1 failed, or too many earlier frames did
int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRun *r, size_t nr, uint32_t camera, const AbQuad *q, size_t nq,
                   const AbBody *b, size_t nb, const AbBone *t, size_t nt);
int32_t ab_capture(const uint8_t *path, size_t n);
