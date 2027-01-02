// The macOS host: one window, one Metal device, and raw keyboard and mouse. Blood drives the loop
// and calls in; nothing here knows about the game. With `shot` set there's no window at all, and
// frames render to a texture that ab_capture saves as a PNG.
#import <AppKit/AppKit.h>
#import <ImageIO/ImageIO.h>
#import <IOKit/IOKitLib.h>
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <stdatomic.h>
#include <unistd.h>
#include "common.h"

enum { TEXTURES = 5, FLIGHT = 3, SAMPLES = 4, GLOWS = 8, PIECES = 256 };
_Static_assert(SAMPLES == 4, "thinned in metal.inc fades by quarters of a pixel");

#define SHADE_SRC(...) #__VA_ARGS__
static const char *shade_src =
#include "shade.inc"
#include "effects.inc"
;

// Metal leaves smoothstep undefined when the edges run high to low, and shade.inc uses that.
static const char *head_src =
    "#include <metal_stdlib>\n"
    "using namespace metal;\n"
    "#define FN static inline\n"
    "#define V2(a, b) float2(a, b)\n"
    "#define V3(a, b, c) float3(a, b, c)\n"
    "#define V4(...) float4(__VA_ARGS__)\n"
    "#define TABLE constant\n"
    "#define F2(a, b) float2(a, b)\n"
    "#define F4(a, b, c, d) float4(a, b, c, d)\n"
    "#define TEX texture2d<float>\n"
    "#define WORLD constant Globals &G, TEX grain\n"
    "#define AIR G, grain\n"
    "#define DEPTH depth2d<float>\n"
    "#define SHADOWS depth2d<float>\n"
    "#define CELLS texture3d<float>\n"
    "constexpr sampler blend_s(coord::normalized, filter::linear, address::clamp_to_edge);\n"
    "constexpr sampler exact_s(coord::normalized, filter::nearest, address::clamp_to_edge);\n"
    "constexpr sampler shadow_s(coord::normalized, filter::linear, address::clamp_to_edge, compare_func::less_equal);\n"
    "constexpr sampler grain_s(coord::normalized, filter::linear, address::repeat);\n"
    "#define grain_at(p, ...) grain.sample(grain_s, ((p) + 0.5f) / 256.0f, level(0.0f)).x\n"
    "static inline float4 tex(TEX t, float2 uv) { return t.sample(blend_s, uv, level(0.0f)); }\n"
    "static inline float4 cell_at(CELLS t, float3 at) { return t.sample(blend_s, at, level(0.0f)); }\n"
    "static inline float depth_at(DEPTH t, float2 uv) { return t.sample(exact_s, uv, level(0.0f)); }\n"
    "static inline float shadow_tap(SHADOWS t, float2 uv, float z) { return t.sample_compare(shadow_s, uv, z, level(0.0f)); }\n"
    "static inline float ramp(float a, float b, float x) {\n"
    "    float t = clamp((x - a) / (b - a), 0.0f, 1.0f);\n"
    "    return t * t * (3.0f - 2.0f * t);\n"
    "}\n"
    "#define smoothstep ramp\n";

// Water reads the pixel it's about to cover, which only Apple's own GPUs can do. Others, such as the
// one a virtual Mac offers, read a copy of the scene that's made just before.
static const char *beneath_src[2] = {
    "#define BENEATH float4 beneath [[color(0)]]\n"
    "#define BENEATH_AT(p) beneath\n",
    "#define BENEATH texture2d<float> beneath [[texture(11)]]\n"
    "#define BENEATH_AT(p) beneath.read(uint2(p))\n",
};
static BOOL plain;  // do without what only Apple's GPUs have: reading that pixel, and tile memory

static const char *main_src =
#include "metal.inc"
;

typedef struct { id<MTLBuffer> verts, index; AbBall ball; AbPiece *pieces; size_t count; } Mesh;

// What one view draws: runs of instances in its own part of the instance buffer, already culled.
typedef struct { __strong id<MTLTexture> pictures[3]; } Set;  // by AB_COLOR and so on
typedef struct { const Mesh *mesh; const struct Model *model; uint32_t piece, first, count, pass; } Run;
typedef struct { Run *runs; size_t count, room; } View;

static id<MTLDevice> device;
static id<MTLCommandQueue> queue;
static id<MTLRenderPipelineState> p_shadow, p_shadow_body, p_wide, p_wide_body, p_solid, p_fade, p_water, p_quad, p_sky;
static id<MTLRenderPipelineState> p_body[2], p_body_fade[2], p_dressed[2], p_dressed_fade[2];  // by PLACE or PERSON
static id<MTLRenderPipelineState> p_cut, p_cut_fade, p_shadow_cut, p_wide_cut;
static id<MTLRenderPipelineState> p_fx[3];  // plain effects, magic, and marks on the ground
static id<MTLComputePipelineState> p_cells;
static id<MTLRenderPipelineState> p_air, p_smooth_x, p_smooth_y, p_pick, p_shrink, p_spread, p_final, p_final_court, p_streaks;
static id<MTLDepthStencilState> d_write, d_read, d_off;
static id<MTLTexture> t_cells, t_ways, t_grain, t_near, t_far, t_far_next, t_color, t_depth, t_out, slots[TEXTURES];
static id<MTLTexture> t_scene, t_flat, t_air, t_half, t_streaks, t_beneath, glow_down[GLOWS], glow_up[GLOWS];  // t_flat: the depth of t_scene
static NSUInteger glows;
static AbPace pace;
static atomic_int refused;   // frames the GPU gave back with an error
enum { TOO_MANY = 30 };      // of those, before the game gives up
static _Atomic double took;  // milliseconds of GPU time for the last finished frame
static id<MTLBuffer> insts[FLIGHT], quads[FLIGHT], bodies[FLIGHT], bones[FLIGHT];
typedef struct Model { Mesh levels[LEVELS]; float until[LEVELS]; int count; uint32_t set; float span[2]; BOOL cut; } Model;  // set: one more than its number, or 0; span: see dressed_v

static Mesh meshes[MESHES];
static Model models[MODELS];
static Set sets[SETS];
static id<MTLTexture> smooth, open_all;  // stand in for pictures a set doesn't have
static View views[VIEWS];

// The still scenery, and how much of it the next wide shadow map holds so far.
static struct { AbGlobals globals; id<MTLBuffer> insts, bodies, bones; size_t next; uint32_t skip; BOOL drawing; } still;  // `skip` instances of run `next` are done
enum { STILL_TRIANGLES = 200000 };  // the most a frame adds to that map
static dispatch_semaphore_t flight;
static NSUInteger frame_no;
static NSWindow *window;
static CAMetalLayer *layer;
static AbInput state;
static CFTimeInterval last_time;
static uint32_t shot_mode, shot_w, shot_h, want_grab, grabbed;
static NSString *shot_path;

@interface AshenDelegate : NSObject <NSApplicationDelegate, NSWindowDelegate>
@end

static BOOL is_full(void) { return (window.styleMask & NSWindowStyleMaskFullScreen) != 0; }

static void set_grab(uint32_t on) {
    if (on == grabbed || shot_mode) return;
    grabbed = on;
    CGAssociateMouseAndMouseCursorPosition(!on);
    if (on) [NSCursor hide]; else [NSCursor unhide];
}

@implementation AshenDelegate
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    (void)sender;
    state.quit = 1;
    return NSTerminateCancel;
}
- (BOOL)windowShouldClose:(NSWindow *)sender {
    (void)sender;
    state.quit = 1;
    return NO;
}
- (void)applicationDidResignActive:(NSNotification *)note {
    (void)note;
    state.down = 0;
    set_grab(0);
}
- (void)applicationDidBecomeActive:(NSNotification *)note {
    (void)note;
    set_grab(want_grab);
}
@end

static AshenDelegate *delegate;

enum { DEPTH_ONLY, WIDE_DEPTH_ONLY, SCENE, SCENE_BLEND, SCENE_OVER, SCREEN, SCREEN_BLEND, AIR_PASS, GLOW_PASS };

// Says what went wrong and on which GPU, as that is the first thing anyone will ask.
static void complain(NSString *what, NSError *err) {
    NSMutableArray *family = [NSMutableArray new];
    for (int k = 1; k <= 9; k++) if ([device supportsFamily:(MTLGPUFamily)(MTLGPUFamilyApple1 + k - 1)]) [family addObject:[NSString stringWithFormat:@"Apple%d", k]];
    NSLog(@"Temple of the Last Bell: %@. GPU: %@, families %@, BC textures %@.%@%@", what, device ? device.name : @"none", family.count ? [family componentsJoinedByString:@" "] : @"none",
          device.supportsBCTextureCompression ? @"yes" : @"no", err ? @" " : @"", err ? err.localizedDescription : @"");
}

enum { PLACE, PERSON, EITHER, COURT, FAMILY };  // which shader to build; COURT is for the finished picture near a temple, and FAMILY on for effects

static id<MTLRenderPipelineState> pipeline(id<MTLLibrary> lib, NSString *v, NSString *f, int kind, int who) {
    MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new];
    d.vertexFunction = [lib newFunctionWithName:v];
    if (f) {
        MTLFunctionConstantValues *fixed = [MTLFunctionConstantValues new];
        BOOL person = who != PLACE, place = who != PERSON, court = who == COURT;
        [fixed setConstantValue:&person type:MTLDataTypeBool atIndex:0];
        [fixed setConstantValue:&place type:MTLDataTypeBool atIndex:1];
        [fixed setConstantValue:&court type:MTLDataTypeBool atIndex:2];
        int family = MAX(who - FAMILY, 0);
        [fixed setConstantValue:&family type:MTLDataTypeInt atIndex:3];
        d.fragmentFunction = [lib newFunctionWithName:f constantValues:fixed error:nil];
    }
    if (!d.vertexFunction || (f && !d.fragmentFunction)) {
        NSLog(@"Temple of the Last Bell: the shaders have no %@ or no %@", v, f);
        return nil;
    }
    MTLRenderPipelineColorAttachmentDescriptor *c = d.colorAttachments[0];
    if (kind <= SCENE) d.depthAttachmentPixelFormat = kind == WIDE_DEPTH_ONLY ? MTLPixelFormatDepth16Unorm : MTLPixelFormatDepth32Float;
    if (kind == SCENE) {
        d.rasterSampleCount = SAMPLES;
        d.alphaToCoverageEnabled = [f hasPrefix:@"cut_"];
        c.pixelFormat = MTLPixelFormatRG11B10Float;
    } else if (kind == AIR_PASS) c.pixelFormat = MTLPixelFormatRGBA16Float;
    else if (kind == GLOW_PASS || kind == SCENE_BLEND || kind == SCENE_OVER) c.pixelFormat = MTLPixelFormatRG11B10Float;
    else if (kind > WIDE_DEPTH_ONLY) c.pixelFormat = MTLPixelFormatBGRA8Unorm_sRGB;
    if (kind == SCENE_BLEND || kind == SCREEN_BLEND) {
        // Colours arrive premultiplied, so effects can add light with little cover.
        c.blendingEnabled = YES;
        c.sourceRGBBlendFactor = MTLBlendFactorOne;
        c.sourceAlphaBlendFactor = MTLBlendFactorOne;
        c.destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        c.destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
    }
    NSError *err = nil;
    id<MTLRenderPipelineState> p = [device newRenderPipelineStateWithDescriptor:d error:&err];
    if (!p) complain([NSString stringWithFormat:@"shader %@ with %@ can't run here", f, v], err);
    return p;
}

static id<MTLDepthStencilState> depth_state(MTLCompareFunction c, BOOL write) {
    MTLDepthStencilDescriptor *d = [MTLDepthStencilDescriptor new];
    d.depthCompareFunction = c;
    d.depthWriteEnabled = write;
    return [device newDepthStencilStateWithDescriptor:d];
}

static id<MTLTexture> target(MTLPixelFormat f, NSUInteger w, NSUInteger h, NSUInteger samples, MTLTextureUsage use) {
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:f width:w height:h mipmapped:NO];
    d.storageMode = MTLStorageModePrivate;
    d.usage = use;
    if (samples > 1) {
        // Only the resolved picture is kept, so on Apple's GPUs the samples never leave tile memory.
        if (!plain && [device supportsFamily:MTLGPUFamilyApple7]) d.storageMode = MTLStorageModeMemoryless;
        d.textureType = MTLTextureType2DMultisample;
        d.sampleCount = samples;
    }
    return [device newTextureWithDescriptor:d];
}

static id<MTLTexture> picture(uint32_t w, uint32_t h, uint32_t channels, const uint8_t *data) {
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:channels == 1 ? MTLPixelFormatR8Unorm : MTLPixelFormatRGBA8Unorm width:w height:h mipmapped:NO];
    d.usage = MTLTextureUsageShaderRead;
    id<MTLTexture> t = [device newTextureWithDescriptor:d];
    [t replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:data bytesPerRow:(NSUInteger)w * channels];
    return t;
}

static const MTLTextureUsage READ = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;

static void make_menu(void) {
    NSMenu *bar = [NSMenu new];
    NSMenuItem *app = [NSMenuItem new], *view = [NSMenuItem new];
    [bar addItem:app];
    [bar addItem:view];
    NSMenu *a = [NSMenu new];
    [a addItemWithTitle:@"Quit Temple of the Last Bell" action:@selector(terminate:) keyEquivalent:@"q"];
    app.submenu = a;
    NSMenu *v = [[NSMenu alloc] initWithTitle:@"View"];
    NSMenuItem *full = [v addItemWithTitle:@"Enter Full Screen" action:@selector(toggleFullScreen:) keyEquivalent:@"f"];
    full.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagControl;
    view.submenu = v;
    NSApp.mainMenu = bar;
}

static int grown;
static id<MTLBuffer> room(id<MTLBuffer> __strong *slot, size_t bytes) {
    if (!*slot || (*slot).length < bytes) {
        *slot = [device newBufferWithLength:MAX(bytes * 3 / 2, (size_t)65536) options:MTLResourceStorageModeShared];
        grown++;
    }
    return *slot;
}

// How many cores the GPU has, or 0 if macOS won't say.
static int gpu_cores(void) {
    int n = 0;
    io_service_t gpu = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("AGXAccelerator"));
    if (!gpu) return 0;
    CFTypeRef count = IORegistryEntryCreateCFProperty(gpu, CFSTR("gpu-core-count"), kCFAllocatorDefault, 0);
    if (count && CFGetTypeID(count) == CFNumberGetTypeID()) CFNumberGetValue(count, kCFNumberIntType, &n);
    if (count) CFRelease(count);
    IOObjectRelease(gpu);
    return n;
}

static id<MTLLibrary> compile(NSError **err) {
    return [device newLibraryWithSource:[NSString stringWithFormat:@"%s\n%s\n%s\n%s", head_src, beneath_src[plain], shade_src, main_src] options:nil error:err];
}

int32_t ab_open(uint32_t w, uint32_t h, uint32_t shot) {
    @autoreleasepool {
        shot_mode = shot;
        shot_w = w;
        shot_h = h;
        // The smallest chips start a step down, and unknown ones do too.
        pace.step = gpu_cores() > 8 ? 0 : 2;
        const char *step = shot ? getenv("ASHEN_STEP") : NULL;
        if (step) pace.step = MIN(MAX(atoi(step), 0), AB_STEPS - 1);
        const char *pixels = shot ? getenv("ASHEN_PIXELS") : NULL;
        if (pixels && (sscanf(pixels, "%ux%u", &shot_w, &shot_h) != 2 || !shot_w || !shot_h || shot_w > 8192 || shot_h > 8192)) {
            NSLog(@"Temple of the Last Bell: ASHEN_PIXELS should look like 2560x1600");
            return 4;
        }
        // Inside Temple of the Last Bell.app the assets sit in Resources.
        NSString *res = NSBundle.mainBundle.resourcePath;
        if (res && [NSFileManager.defaultManager fileExistsAtPath:[res stringByAppendingPathComponent:@"assets/font.r8"]]) chdir(res.fileSystemRepresentation);

        device = MTLCreateSystemDefaultDevice();
        if (!device) {
            complain(@"this Mac offers no Metal GPU", nil);
            return 1;
        }
        if (!device.supportsBCTextureCompression) {
            complain(@"this GPU can't read the game's compressed textures", nil);
            return 5;
        }
        queue = [device newCommandQueue];
        flight = dispatch_semaphore_create(FLIGHT);

        const char *fallback = getenv("ASHEN_FALLBACK");
        BOOL forced = fallback && atoi(fallback);
        plain = forced || ![device supportsFamily:MTLGPUFamilyApple1];
        NSError *err = nil;
        id<MTLLibrary> lib = compile(&err);
        if (!lib && !plain) {
            // It claims to be one of Apple's, but doesn't take their shaders.
            plain = YES;
            lib = compile(&err);
        }
        if (!lib) {
            complain(@"the shaders don't compile here", err);
            return 2;
        }
        p_shadow = pipeline(lib, @"shadow_v", nil, DEPTH_ONLY, EITHER);
        p_wide = pipeline(lib, @"shadow_v", nil, WIDE_DEPTH_ONLY, EITHER);
        p_wide_body = pipeline(lib, @"shadow_body_v", nil, WIDE_DEPTH_ONLY, EITHER);
        p_shadow_body = pipeline(lib, @"shadow_body_v", nil, DEPTH_ONLY, EITHER);
        for (int who = PLACE; who <= PERSON; who++) p_body[who] = pipeline(lib, @"body_v", @"solid_f", SCENE, who);
        for (int who = PLACE; who <= PERSON; who++) p_body_fade[who] = pipeline(lib, @"body_v", @"fade_f", SCENE, who);
        for (int who = PLACE; who <= PERSON; who++) p_dressed[who] = pipeline(lib, @"dressed_v", @"dressed_f", SCENE, who);
        for (int who = PLACE; who <= PERSON; who++) p_dressed_fade[who] = pipeline(lib, @"dressed_v", @"dressed_fade_f", SCENE, who);
        p_cut = pipeline(lib, @"dressed_v", @"cut_f", SCENE, PLACE);
        p_cut_fade = pipeline(lib, @"dressed_v", @"cut_fade_f", SCENE, PLACE);
        p_shadow_cut = pipeline(lib, @"shadow_cut_v", @"shadow_cut_f", DEPTH_ONLY, EITHER);
        p_wide_cut = pipeline(lib, @"shadow_cut_v", @"shadow_cut_f", WIDE_DEPTH_ONLY, EITHER);
        if (!p_cut || !p_cut_fade || !p_shadow_cut || !p_wide_cut) return 3;
        p_solid = pipeline(lib, @"solid_v", @"solid_f", SCENE, EITHER);
        p_fade = pipeline(lib, @"solid_v", @"fade_f", SCENE, EITHER);
        p_sky = pipeline(lib, @"full_v", @"sky_f", SCENE, EITHER);
        p_water = pipeline(lib, @"solid_v", @"water_f", SCENE_OVER, EITHER);
        if (!p_water && !plain) {
            plain = YES;
            id<MTLLibrary> other = compile(&err);
            if (other) p_water = pipeline(other, @"solid_v", @"water_f", SCENE_OVER, EITHER);
        }
        if (plain && !forced) complain(@"drawing without what only Apple's GPUs have", nil);
        for (int k = 0; k < 3; k++) if (!(p_fx[k] = pipeline(lib, @"fx_v", @"fx_f", SCENE_BLEND, FAMILY + k))) return 3;
        p_air = pipeline(lib, @"full_v", @"air_f", AIR_PASS, EITHER);
        p_smooth_x = pipeline(lib, @"full_v", @"smooth_x_f", AIR_PASS, EITHER);
        p_smooth_y = pipeline(lib, @"full_v", @"smooth_y_f", AIR_PASS, EITHER);
        p_pick = pipeline(lib, @"full_v", @"pick_f", GLOW_PASS, EITHER);
        p_shrink = pipeline(lib, @"full_v", @"shrink_f", GLOW_PASS, EITHER);
        p_spread = pipeline(lib, @"full_v", @"spread_f", GLOW_PASS, EITHER);
        p_final = pipeline(lib, @"full_v", @"final_f", SCREEN, EITHER);
        p_streaks = pipeline(lib, @"full_v", @"streaks_f", AIR_PASS, EITHER);
        p_final_court = pipeline(lib, @"full_v", @"final_f", SCREEN, COURT);
        p_quad = pipeline(lib, @"quad_v", @"quad_f", SCREEN_BLEND, EITHER);
        for (int who = PLACE; who <= PERSON; who++) if (!p_body[who] || !p_body_fade[who] || !p_dressed[who] || !p_dressed_fade[who]) return 3;
        if (!p_shadow || !p_shadow_body || !p_wide || !p_wide_body || !p_solid || !p_fade || !p_sky || !p_water || !p_air || !p_smooth_x || !p_smooth_y || !p_pick || !p_shrink || !p_spread || !p_final || !p_final_court || !p_streaks || !p_quad) return 3;
        d_write = depth_state(MTLCompareFunctionLessEqual, YES);
        d_read = depth_state(MTLCompareFunctionLessEqual, NO);
        d_off = depth_state(MTLCompareFunctionAlways, NO);
        uint8_t grain[GRAIN * GRAIN];
        ab_grain(grain);
        id<MTLFunction> cells = [lib newFunctionWithName:@"cells_k"];
        p_cells = cells ? [device newComputePipelineStateWithFunction:cells error:&err] : nil;
        if (!p_cells) {
            complain(@"the lamp grid can't be built here", err);
            return 3;
        }
        MTLTextureDescriptor *grid = [MTLTextureDescriptor new];
        grid.textureType = MTLTextureType3D;
        grid.pixelFormat = MTLPixelFormatRGBA16Float;
        grid.width = CELLS_X;
        grid.height = CELLS_Y;
        grid.depth = CELLS_Z;
        grid.storageMode = MTLStorageModePrivate;
        grid.usage = MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite;
        t_cells = [device newTextureWithDescriptor:grid];
        t_ways = [device newTextureWithDescriptor:grid];
        if (!t_cells || !t_ways) {
            complain(@"the lamp grid can't be built here", nil);
            return 3;
        }
        smooth = picture(1, 1, 4, (const uint8_t[]){128, 128, 255, 255});
        open_all = picture(1, 1, 1, (const uint8_t[]){255});
        t_grain = picture(GRAIN, GRAIN, 1, grain);
        t_near = target(MTLPixelFormatDepth32Float, SHADOW, SHADOW, 1, READ);
        t_far = target(MTLPixelFormatDepth16Unorm, WIDE_SHADOW, WIDE_SHADOW, 1, READ);
        t_far_next = target(MTLPixelFormatDepth16Unorm, WIDE_SHADOW, WIDE_SHADOW, 1, READ);
        // Room for a crowded fight from the start, so that no buffer has to grow in the middle of one.
        for (int k = 0; k < FLIGHT; k++) {
            room(&insts[k], 4000000);
            room(&bodies[k], 1000000);
            room(&bones[k], 1000000);
            room(&quads[k], 250000);
        }
        grown = 0;
        last_time = CACurrentMediaTime();
        if (shot) return 0;

        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        delegate = [AshenDelegate new];
        NSApp.delegate = delegate;
        make_menu();
        window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, w, h)
                                             styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable
                                               backing:NSBackingStoreBuffered
                                                 defer:NO];
        window.releasedWhenClosed = NO;
        window.title = @"Temple of the Last Bell";
        window.delegate = delegate;
        window.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
        window.contentMinSize = NSMakeSize(800, 450);
        window.acceptsMouseMovedEvents = YES;
        layer = [CAMetalLayer layer];
        layer.device = device;
        layer.pixelFormat = MTLPixelFormatBGRA8Unorm_sRGB;
        layer.framebufferOnly = YES;
        layer.displaySyncEnabled = YES;
        // Layer-hosting: the layer goes in before wantsLayer.
        window.contentView.layer = layer;
        window.contentView.wantsLayer = YES;
        [window center];
        [NSApp finishLaunching];
        [window makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
    }
    return 0;
}

static void load_mesh(Mesh *m, const void *v, size_t nv, size_t size, const uint32_t *ix, size_t ni) {
    id<MTLBuffer> index = [device newBufferWithLength:ni * sizeof *ix options:MTLResourceStorageModeShared];
    AbPiece *pieces = malloc(PIECES * sizeof *pieces);
    if (!index || !pieces) {
        free(pieces);
        return;
    }
    free(m->pieces);
    m->count = ab_pieces(v, size, ix, ni, index.contents, pieces, PIECES);
    m->pieces = pieces;
    m->index = index;
    m->ball = ab_ball(v, size, ix, ni);
    m->verts = [device newBufferWithBytes:v length:nv * size options:MTLResourceStorageModeShared];
}

void ab_mesh(uint32_t i, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (i < MESHES && nv && ni) load_mesh(&meshes[i], v, nv, sizeof *v, ix, ni);
}

void ab_model(uint32_t i, uint32_t level, float until, const AbPoint *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (i >= MODELS || level >= LEVELS || (int)level > models[i].count || !nv || !ni) return;
    load_mesh(&models[i].levels[level], v, nv, sizeof *v, ix, ni);
    models[i].until[level] = until;
    models[i].count = MAX(models[i].count, (int)level + 1);
}

void ab_texture(uint32_t slot, uint32_t w, uint32_t h, uint32_t channels, const uint8_t *data, size_t n) {
    if (slot >= TEXTURES || n < (size_t)w * h * channels) return;
    // A new texture each time: the old one may still be in use by a frame in flight.
    slots[slot] = picture(w, h, channels, data);
}

static uint64_t key_bit(unsigned short code) {
    switch (code) {
        case 13: return 1;        // W
        case 0: return 2;         // A
        case 1: return 4;         // S
        case 2: return 8;         // D
        case 126: return 1 << 21; // up
        case 123: return 1 << 22; // left
        case 125: return 1 << 23; // down
        case 124: return 1 << 24; // right
        case 12: return 16;       // Q
        case 14: return 32;       // E
        case 15: return 64;       // R
        case 17: return 128;      // T
        case 49: return 256;      // space
        case 48: return 1024;     // tab
        case 53: return 2048;     // escape
        case 36: case 76: return 4096;  // return, enter
        case 11: return 1 << 19;  // B
        case 3: return 1 << 20;   // F
        case 18: return 1 << 25;  // 1
        case 19: return 1 << 26;  // 2
        case 20: return 1 << 27;  // 3
        case 21: return 1 << 28;  // 4
        case 23: return 1 << 29;  // 5
        case 22: return 1 << 30;  // 6
        case 51: return 262144;   // backspace
        case 46: return 1ull << 40;  // M
        case 5: return 1ull << 41;   // G
        case 8: return 1ull << 42;   // C
        case 9: return 1ull << 43;   // V
        case 45: return 1ull << 44;  // N
        case 6: return 1ull << 45;   // Z
        case 7: return 1ull << 46;   // X
        default: return 0;
    }
}

static void press(uint64_t bit, BOOL on) {
    if (on) {
        state.pressed |= bit;
        state.down |= bit;
    } else state.down &= ~bit;
}

// What a key writes on this keyboard, where key_bit tells only where it lies.
static void type(NSEvent *e) {
    if (e.modifierFlags & NSEventModifierFlagControl) return;
    for (NSUInteger k = 0; k < e.characters.length; k++) {
        unichar c = e.keyCode == 51 ? 8 : [e.characters characterAtIndex:k];
        if (c != 8 && (c < 32 || c > 126)) continue;
        for (int at = 0; at < 64; at += 8) {
            if (state.typed >> at & 255) continue;
            state.typed |= (uint64_t)c << at;
            break;
        }
    }
}

void ab_poll(AbInput *out) {
    @autoreleasepool {
        state.pressed = state.typed = 0;
        state.mouse_dx = state.mouse_dy = state.wheel = 0;
        if (shot_mode) {
            state.dt = 1.0 / 60.0;
            state.width = shot_w;
            state.height = shot_h;
            *out = state;
            return;
        }
        for (;;) {
            NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:NSDate.distantPast inMode:NSDefaultRunLoopMode dequeue:YES];
            if (!e) break;
            BOOL inside = e.window == window && NSPointInRect(e.locationInWindow, window.contentView.frame);
            switch (e.type) {
                case NSEventTypeKeyDown:
                    if (e.modifierFlags & NSEventModifierFlagCommand) break;
                    if (!e.isARepeat) press(key_bit(e.keyCode), YES);
                    type(e);
                    continue;  // not passed on, or AppKit beeps
                case NSEventTypeKeyUp:
                    press(key_bit(e.keyCode), NO);
                    continue;
                case NSEventTypeFlagsChanged:
                    press(512, (e.modifierFlags & NSEventModifierFlagShift) != 0);
                    break;
                case NSEventTypeLeftMouseDown:
                    // Control-click is a right click, for trackpads.
                    if (inside || grabbed) press(e.modifierFlags & NSEventModifierFlagControl ? 131072 : 65536, YES);
                    if (grabbed) continue;
                    break;
                case NSEventTypeLeftMouseUp: press(65536 | 131072, NO); break;
                case NSEventTypeRightMouseDown:
                    if (inside || grabbed) press(131072, YES);
                    if (grabbed) continue;
                    break;
                case NSEventTypeRightMouseUp: press(131072, NO); break;
                case NSEventTypeMouseMoved:
                case NSEventTypeLeftMouseDragged:
                case NSEventTypeRightMouseDragged:
                    if (grabbed) {
                        state.mouse_dx += e.deltaX;
                        state.mouse_dy += e.deltaY;
                    }
                    break;
                case NSEventTypeScrollWheel: state.wheel += e.hasPreciseScrollingDeltas ? e.scrollingDeltaY * 0.05 : e.scrollingDeltaY; break;
                default: break;
            }
            [NSApp sendEvent:e];
        }
        NSSize size = window.contentView.bounds.size;
        NSPoint m = window.mouseLocationOutsideOfEventStream;
        state.width = size.width;
        state.height = size.height;
        state.mouse_x = m.x;
        state.mouse_y = size.height - m.y;
        state.full = is_full();
        CFTimeInterval now = CACurrentMediaTime();
        state.dt = now - last_time;
        last_time = now;
        *out = state;
    }
}

void ab_grab(uint32_t on) {
    want_grab = on;
    set_grab(on && NSApp.isActive);
}

void ab_full(uint32_t on) {
    if (!shot_mode && is_full() != (on != 0)) [window toggleFullScreen:nil];
}

int32_t ab_capture(const uint8_t *path, size_t n) {
    shot_path = [[NSString alloc] initWithBytes:path length:n encoding:NSUTF8StringEncoding];
    return shot_path ? 0 : -1;
}

static void add_run(View *v, Run r) {
    if (!r.count) return;
    if (v->count == v->room) {
        size_t more = v->room ? v->room * 2 : 512;
        Run *runs = realloc(v->runs, more * sizeof *runs);
        if (!runs) return;
        v->runs = runs;
        v->room = more;
    }
    v->runs[v->count++] = r;
}

int32_t ab_paint(uint32_t set, uint32_t kind, uint32_t w, uint32_t h, uint32_t levels, const uint8_t *blocks, size_t n) {
    size_t want = ab_blocks(kind, w, h, levels);
    if (set >= SETS || !want || n != want) {
        NSLog(@"Temple of the Last Bell: picture %u of set %u is damaged", kind, set);
        return -1;
    }
    static const MTLPixelFormat formats[] = {MTLPixelFormatBC1_RGBA_sRGB, MTLPixelFormatBC5_RGUnorm, MTLPixelFormatBC4_RUnorm};
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:formats[kind] width:w height:h mipmapped:NO];
    d.mipmapLevelCount = levels;
    d.usage = MTLTextureUsageShaderRead;
    id<MTLTexture> t = [device newTextureWithDescriptor:d];
    if (!t) return -1;
    for (uint32_t k = 0; k < levels; k++) {
        NSUInteger mw = MAX(w >> k, 1u), mh = MAX(h >> k, 1u), row = (mw + 3) / 4 * (kind == AB_NORMAL ? 16 : 8);
        [t replaceRegion:MTLRegionMake2D(0, 0, mw, mh) mipmapLevel:k withBytes:blocks bytesPerRow:row];
        blocks += row * ((mh + 3) / 4);
    }
    sets[set].pictures[kind] = t;
    return 0;
}

void ab_dress(uint32_t model, uint32_t set, float span) {
    if (model >= MODELS || set >= SETS) return;
    models[model].set = set + 1;
    models[model].span[0] = span;
}

void ab_cutout(uint32_t model) {
    if (model < MODELS) models[model].cut = YES;
}

void ab_painted(uint32_t model) {
    if (model < MODELS) models[model].span[1] = 1;
}

static BOOL is_dressed(const Model *m) { return m && m->set && sets[m->set - 1].pictures[AB_COLOR]; }
static BOOL is_cut(const Model *m) { return is_dressed(m) && m->cut; }

// Where a frame's instances and bodies go, once for each view that sees them.
typedef struct { AbInst *insts; AbBody *bodies; uint32_t inst, body; } Room;

static void look_at_range(int view, const AbEyes *eyes, Room *to, const AbInst *inst, AbRange r) {
    const Mesh *mesh = &meshes[r.mesh];
    View *v = &views[view];
    uint32_t first = to->inst;
    for (uint32_t i = r.first; i < r.first + r.count; i++) {
        const AbInst *in = &inst[i];
        if (view == CAMERA && r.pass != 2 && in->color[3] < AB_FAINT) continue;  // a ribbon may start from nothing
        if (mesh->count == 1 && !ab_seen(eyes, view, ab_placed(mesh->ball, in->row0, in->row1, in->row2))) continue;
        for (uint32_t p = 0; mesh->count > 1 && p < mesh->count; p++) {
            if (ab_in_view(&eyes->sides[view], ab_placed(mesh->pieces[p].ball, in->row0, in->row1, in->row2))) add_run(v, (Run){mesh, NULL, p, to->inst, 1, r.pass});
        }
        to->insts[to->inst++] = *in;
    }
    if (mesh->count == 1) add_run(v, (Run){mesh, NULL, 0, first, to->inst - first, r.pass});
}

static void look_at_bodies(int view, const AbEyes *eyes, Room *to, const AbBody *body, const AbBone *t, size_t nt, AbRange r) {
    const Model *m = &models[r.mesh];
    for (int level = 0; level < m->count; level++) {
        const Mesh *mesh = &m->levels[level];
        uint32_t first = to->body;
        for (uint32_t i = r.first; i < r.first + r.count; i++) {
            const AbBody *b = &body[i];
            if (view == CAMERA && b->color[3] < AB_FAINT) continue;
            if (!b->bones || (size_t)b->bone + b->bones > nt || ab_level(eyes, view, m->levels[0].ball, m->until, m->count, b, &t[b->bone]) != level) continue;
            for (uint32_t p = 0; mesh->count > 1 && p < mesh->count; p++) {
                const AbBone *at = &t[b->bone];
                if (ab_in_view(&eyes->sides[view], ab_placed(mesh->pieces[p].ball, at->row0, at->row1, at->row2))) add_run(&views[view], (Run){mesh, m, p, to->body, 1, r.pass});
            }
            to->bodies[to->body++] = *b;
        }
        if (mesh->count == 1) add_run(&views[view], (Run){mesh, m, 0, first, to->body - first, r.pass});
    }
}

static void draw_run(id<MTLRenderCommandEncoder> e, Run r) {
    const AbPiece *p = &r.mesh->pieces[r.piece];
    [e setVertexBuffer:r.mesh->verts offset:0 atIndex:0];
    [e setVertexBufferOffset:r.first * (r.pass >= 4 ? sizeof(AbBody) : sizeof(AbInst)) atIndex:1];
    [e drawIndexedPrimitives:MTLPrimitiveTypeTriangle indexCount:p->count indexType:MTLIndexTypeUInt32 indexBuffer:r.mesh->index indexBufferOffset:p->first * sizeof(uint32_t) instanceCount:r.count];
}

enum { ANY, WHOLE, BARE, DRESSED, CUT };

static BOOL is_wanted(const Model *m, int which) {
    switch (which) {
        case ANY: return YES;
        case CUT: return is_cut(m);
        case WHOLE: return !is_cut(m);
        case BARE: return !is_dressed(m);
        default: return is_dressed(m) && !is_cut(m);
    }
}

// Draws the runs of one pass that are wanted: any, or models that are whole or cut, bare or dressed, and
// then only the people or the places.
static void draw_pass(id<MTLRenderCommandEncoder> e, const View *v, uint32_t pass, int which, int who) {
    for (size_t k = 0; k < v->count; k++) {
        Run r = v->runs[k];
        if (r.pass != pass || !is_wanted(r.model, which) || (who != EITHER && ab_is_person((uint32_t)(r.model - models)) != (who == PERSON))) continue;
        if (which == DRESSED || which == CUT) {
            const Set *set = &sets[r.model->set - 1];
            [e setVertexBytes:r.model->span length:sizeof r.model->span atIndex:5];
            [e setFragmentTexture:set->pictures[AB_COLOR] atIndex:6];
            [e setFragmentTexture:set->pictures[AB_NORMAL] ?: smooth atIndex:7];
            [e setFragmentTexture:set->pictures[AB_OPEN] ?: open_all atIndex:8];
        }
        draw_run(e, r);
    }
}

static int32_t save_png(id<MTLBuffer> buf, NSUInteger w, NSUInteger h, NSUInteger stride) {
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef c = CGBitmapContextCreate(buf.contents, w, h, 8, stride, space, (CGBitmapInfo)kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little);
    CGImageRef img = c ? CGBitmapContextCreateImage(c) : NULL;
    NSURL *url = [NSURL fileURLWithPath:shot_path];
    CGImageDestinationRef d = CGImageDestinationCreateWithURL((__bridge CFURLRef)url, (__bridge CFStringRef)UTTypePNG.identifier, 1, NULL);
    BOOL ok = NO;
    if (d && img) {
        CGImageDestinationAddImage(d, img, NULL);
        ok = CGImageDestinationFinalize(d);
    }
    if (d) CFRelease(d);
    if (img) CGImageRelease(img);
    if (c) CGContextRelease(c);
    CGColorSpaceRelease(space);
    return ok ? 1 : -1;
}

static void size_targets(NSUInteger w, NSUInteger h) {
    double fit = MIN(1.0, sqrt(ab_most_pixels[pace.step] / ((double)w * h)));
    w = MAX(1, (NSUInteger)(w * fit));
    h = MAX(1, (NSUInteger)(h * fit));
    if (t_scene && t_scene.width == w && t_scene.height == h) return;
    t_color = target(MTLPixelFormatRG11B10Float, w, h, SAMPLES, MTLTextureUsageRenderTarget);
    t_depth = target(MTLPixelFormatDepth32Float, w, h, SAMPLES, MTLTextureUsageRenderTarget);
    t_scene = target(MTLPixelFormatRG11B10Float, w, h, 1, READ);
    t_flat = target(MTLPixelFormatDepth32Float, w, h, 1, READ);
    // Occlusion and air are soft, so a third of a large picture's size is as good as half.
    NSUInteger part = h > 1000 ? 3 : 2;
    t_air = target(MTLPixelFormatRGBA16Float, (w + part - 1) / part, (h + part - 1) / part, 1, READ);
    t_half = target(MTLPixelFormatRGBA16Float, t_air.width, t_air.height, 1, READ);
    t_beneath = plain ? target(MTLPixelFormatRG11B10Float, w, h, 1, MTLTextureUsageShaderRead) : nil;
    t_streaks = target(MTLPixelFormatRGBA16Float, t_air.width, t_air.height, 1, READ);
    for (glows = 0; glows < GLOWS && (glows == 0 || h > 20); glows++) {
        w = glows ? (w + 1) / 2 : (w + 3) / 4;
        h = glows ? (h + 1) / 2 : (h + 3) / 4;
        glow_down[glows] = target(MTLPixelFormatRG11B10Float, w, h, 1, READ);
        glow_up[glows] = target(MTLPixelFormatRG11B10Float, w, h, 1, READ);
    }
}

// Culls everything for one view, adding its runs to `views` and its instances to `to`.
static void look(int view, const AbEyes *eyes, Room *to, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    views[view].count = 0;
    for (size_t k = 0; k < nr; k++) {
        AbRange a = r[k];
        a.pass &= ~(uint32_t)AB_NO_SHADOW;
        if (view != CAMERA && (a.pass != r[k].pass || a.pass == 1 || a.pass == 2)) continue;
        size_t end = (size_t)a.first + a.count;
        if (a.pass < 4 && a.mesh < MESHES && end <= ni) look_at_range(view, eyes, to, inst, a);
        if (a.pass >= 4 && a.mesh < MODELS && end <= nb) look_at_bodies(view, eyes, to, b, t, nt, a);
    }
}

void ab_scenery(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    // New buffers each time: a frame in flight may still be reading the old ones.
    still.insts = still.bodies = still.bones = nil;
    still.globals = *g;
    Room to = {room(&still.insts, ni * sizeof *inst).contents, room(&still.bodies, nb * sizeof *b).contents, 0, 0};
    if (nt) memcpy(room(&still.bones, nt * sizeof *t).contents, t, nt * sizeof *t);
    AbEyes eyes = ab_eyes(g);
    look(FAR_SHADOW, &eyes, &to, inst, ni, r, nr, b, nb, t, nt);
    still.next = still.skip = 0;
    still.drawing = YES;
}

// Adds some of the still scenery to the next wide shadow map, or all that's left of it. Once the map
// is whole it takes over. Nothing in it moves, so the only change to see is what fell.
static void draw_wide(id<MTLCommandBuffer> cb, BOOL all) {
    if (!still.drawing) return;
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.depthAttachment.texture = t_far_next;
    d.depthAttachment.loadAction = still.next || still.skip ? MTLLoadActionLoad : MTLLoadActionClear;
    d.depthAttachment.storeAction = MTLStoreActionStore;
    d.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:d];
    uint32_t wide = 1;
    [e setDepthStencilState:d_write];
    [e setDepthClipMode:MTLDepthClipModeClamp];
    [e setVertexBytes:&still.globals length:sizeof still.globals atIndex:2];
    [e setVertexBytes:&wide length:sizeof wide atIndex:3];
    [e setVertexBuffer:still.bones offset:0 atIndex:4];
    const View *v = &views[FAR_SHADOW];
    for (size_t left = all ? SIZE_MAX : STILL_TRIANGLES; still.next < v->count && left;) {
        Run r = v->runs[still.next];
        BOOL body = r.pass >= 4;
        size_t each = MAX(r.mesh->pieces[r.piece].count / 3, 1u);
        r.first += still.skip;
        r.count -= still.skip;
        if (left / each < r.count) {
            r.count = MAX((uint32_t)(left / each), 1u);
            still.skip += r.count;
        } else still.skip = 0;
        if (!still.skip || still.skip == v->runs[still.next].count) {
            still.next++;
            still.skip = 0;
        }
        BOOL holes = body && is_cut(r.model);
        [e setRenderPipelineState:holes ? p_wide_cut : body ? p_wide_body : p_wide];
        if (holes) {
            [e setVertexBytes:r.model->span length:sizeof r.model->span atIndex:5];
            [e setFragmentTexture:sets[r.model->set - 1].pictures[AB_COLOR] atIndex:6];
        }
        [e setVertexBuffer:body ? still.bodies : still.insts offset:0 atIndex:1];
        draw_run(e, r);
        left -= MIN(left, each * r.count);
    }
    [e endEncoding];
    if (still.next < v->count) return;
    still.drawing = NO;
    id<MTLTexture> done = t_far_next;
    t_far_next = t_far;
    t_far = done;
}

static void draw_shadow(id<MTLCommandBuffer> cb, const AbGlobals *g, NSUInteger f) {
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.depthAttachment.texture = t_near;
    d.depthAttachment.loadAction = MTLLoadActionClear;
    d.depthAttachment.storeAction = MTLStoreActionStore;
    d.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:d];
    [e setRenderPipelineState:p_shadow];
    [e setDepthStencilState:d_write];
    [e setDepthClipMode:MTLDepthClipModeClamp];
    [e setVertexBuffer:insts[f] offset:0 atIndex:1];
    [e setVertexBytes:g length:sizeof *g atIndex:2];
    uint32_t wide = 0;
    [e setVertexBytes:&wide length:sizeof wide atIndex:3];
    draw_pass(e, &views[NEAR_SHADOW], 0, ANY, EITHER);
    draw_pass(e, &views[NEAR_SHADOW], 3, ANY, EITHER);
    [e setRenderPipelineState:p_shadow_body];
    [e setVertexBuffer:bodies[f] offset:0 atIndex:1];
    [e setVertexBuffer:bones[f] offset:0 atIndex:4];
    draw_pass(e, &views[NEAR_SHADOW], 4, WHOLE, EITHER);
    draw_pass(e, &views[NEAR_SHADOW], 5, WHOLE, EITHER);
    [e setRenderPipelineState:p_shadow_cut];
    draw_pass(e, &views[NEAR_SHADOW], 4, CUT, EITHER);
    draw_pass(e, &views[NEAR_SHADOW], 5, CUT, EITHER);
    [e endEncoding];
}

// Starts a pass that fills `to` with one triangle, reading `from` first of all.
static id<MTLRenderCommandEncoder> fill_screen(id<MTLCommandBuffer> cb, id<MTLRenderPipelineState> p, id<MTLTexture> to, id<MTLTexture> from, const AbGlobals *g) {
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.colorAttachments[0].texture = to;
    d.colorAttachments[0].loadAction = MTLLoadActionDontCare;
    d.colorAttachments[0].storeAction = MTLStoreActionStore;
    id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:d];
    float size[4] = {to.width, to.height, from.width, from.height};
    [e setRenderPipelineState:p];
    [e setFragmentBytes:g length:sizeof *g atIndex:2];
    [e setFragmentBytes:size length:sizeof size atIndex:3];
    [e setFragmentTexture:from atIndex:0];
    [e setFragmentTexture:t_grain atIndex:5];
    return e;
}
static void finish(id<MTLRenderCommandEncoder> e) {
    [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    [e endEncoding];
}

static void fill_cells(id<MTLCommandBuffer> cb, const AbGlobals *g) {
    id<MTLComputeCommandEncoder> e = [cb computeCommandEncoder];
    [e setComputePipelineState:p_cells];
    [e setBytes:g length:sizeof *g atIndex:2];
    [e setTexture:t_cells atIndex:0];
    [e setTexture:t_ways atIndex:1];
    [e setTexture:t_grain atIndex:5];
    _Static_assert(CELLS_X % 8 == 0 && CELLS_Y % 6 == 0 && CELLS_Z % 4 == 0, "whole groups of 8 by 6 by 4");
    MTLSize group = MTLSizeMake(8, 6, 4);
    // The same work either way; older families only take whole groups.
    if (plain) [e dispatchThreadgroups:MTLSizeMake(CELLS_X / 8, CELLS_Y / 6, CELLS_Z / 4) threadsPerThreadgroup:group];
    else [e dispatchThreads:MTLSizeMake(CELLS_X, CELLS_Y, CELLS_Z) threadsPerThreadgroup:group];
    [e endEncoding];
}

static void draw_scene(id<MTLCommandBuffer> cb, const AbGlobals *g, NSUInteger f) {
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.colorAttachments[0].texture = t_color;
    d.colorAttachments[0].resolveTexture = t_scene;
    d.colorAttachments[0].loadAction = MTLLoadActionDontCare;
    d.colorAttachments[0].storeAction = MTLStoreActionMultisampleResolve;
    d.depthAttachment.texture = t_depth;
    d.depthAttachment.resolveTexture = t_flat;
    d.depthAttachment.loadAction = MTLLoadActionClear;
    d.depthAttachment.storeAction = MTLStoreActionMultisampleResolve;
    d.depthAttachment.clearDepth = 1.0;
    id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:d];
    float size[4] = {t_scene.width, t_scene.height, 1, 1};
    [e setVertexBytes:g length:sizeof *g atIndex:2];
    [e setFragmentBytes:g length:sizeof *g atIndex:2];
    [e setFragmentBytes:size length:sizeof size atIndex:3];
    [e setVertexBuffer:insts[f] offset:0 atIndex:1];
    [e setFragmentTexture:t_near atIndex:0];
    [e setFragmentTexture:t_far atIndex:1];
    [e setFragmentTexture:t_grain atIndex:5];
    [e setFragmentTexture:t_cells atIndex:9];
    [e setFragmentTexture:t_ways atIndex:10];
    [e setFragmentTexture:slots[4] ?: open_all atIndex:12];
    [e setFrontFacingWinding:MTLWindingCounterClockwise];
    [e setCullMode:MTLCullModeBack];
    [e setDepthStencilState:d_write];
    [e setRenderPipelineState:p_solid];
    draw_pass(e, &views[CAMERA], 0, ANY, EITHER);
    [e setRenderPipelineState:p_fade];
    draw_pass(e, &views[CAMERA], 3, ANY, EITHER);
    [e setVertexBuffer:bodies[f] offset:0 atIndex:1];
    [e setVertexBuffer:bones[f] offset:0 atIndex:4];
    for (int who = PLACE; who <= PERSON; who++) {
        [e setRenderPipelineState:p_body[who]];
        draw_pass(e, &views[CAMERA], 4, BARE, who);
        [e setRenderPipelineState:p_dressed[who]];
        draw_pass(e, &views[CAMERA], 4, DRESSED, who);
        [e setRenderPipelineState:p_body_fade[who]];
        draw_pass(e, &views[CAMERA], 5, BARE, who);
        [e setRenderPipelineState:p_dressed_fade[who]];
        draw_pass(e, &views[CAMERA], 5, DRESSED, who);
    }
    [e setCullMode:MTLCullModeNone];
    [e setRenderPipelineState:p_cut];
    draw_pass(e, &views[CAMERA], 4, CUT, EITHER);
    [e setRenderPipelineState:p_cut_fade];
    draw_pass(e, &views[CAMERA], 5, CUT, EITHER);
    [e setDepthStencilState:d_read];
    [e setRenderPipelineState:p_sky];  // at the far plane, so only where nothing stands
    [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    [e endEncoding];
}

static void draw_clear(id<MTLCommandBuffer> cb, const AbGlobals *g, NSUInteger f) {
    if (plain) {
        id<MTLBlitCommandEncoder> copy = [cb blitCommandEncoder];
        [copy copyFromTexture:t_scene toTexture:t_beneath];
        [copy endEncoding];
    }
    MTLRenderPassDescriptor *d = [MTLRenderPassDescriptor renderPassDescriptor];
    d.colorAttachments[0].texture = t_scene;
    d.colorAttachments[0].loadAction = MTLLoadActionLoad;
    d.colorAttachments[0].storeAction = MTLStoreActionStore;
    id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:d];
    float size[4] = {t_scene.width, t_scene.height, 1, 1};
    [e setVertexBytes:g length:sizeof *g atIndex:2];
    [e setFragmentBytes:g length:sizeof *g atIndex:2];
    [e setFragmentBytes:size length:sizeof size atIndex:3];
    [e setVertexBuffer:insts[f] offset:0 atIndex:1];
    [e setFragmentTexture:t_near atIndex:0];
    [e setFragmentTexture:t_far atIndex:1];
    [e setFragmentTexture:slots[2] atIndex:2];
    [e setFragmentTexture:t_flat atIndex:3];
    [e setFragmentTexture:t_grain atIndex:5];
    [e setFragmentTexture:t_cells atIndex:9];
    [e setFragmentTexture:t_ways atIndex:10];
    [e setFragmentTexture:slots[4] ?: open_all atIndex:12];
    if (slots[2]) {
        [e setRenderPipelineState:p_water];
        if (plain) [e setFragmentTexture:t_beneath atIndex:11];
        draw_pass(e, &views[CAMERA], 1, ANY, EITHER);
    }
    // scene/frame.blood gives each family a range of its own, so its first effect speaks for all.
    const AbInst *all = insts[f].contents;
    for (size_t k = 0; k < views[CAMERA].count; k++) {
        Run r = views[CAMERA].runs[k];
        if (r.pass != 2) continue;
        float shape = all[r.first].misc[0];
        [e setRenderPipelineState:p_fx[shape < 8.5f ? 0 : shape > 10.5f && shape < 19.5f ? 2 : 1]];
        draw_run(e, r);
    }
    [e endEncoding];
}

// The screen passes, in the order soft_host.c runs them.
static void draw_air(id<MTLCommandBuffer> cb, const AbGlobals *g) {
    id<MTLRenderCommandEncoder> e = fill_screen(cb, p_air, t_air, t_flat, g);
    [e setFragmentTexture:t_far atIndex:1];
    finish(e);
    finish(fill_screen(cb, p_smooth_x, t_half, t_air, g));
    finish(fill_screen(cb, p_smooth_y, t_air, t_half, g));
    if (g->weather[2] > 0) finish(fill_screen(cb, p_streaks, t_streaks, t_flat, g));
}

static void draw_glow(id<MTLCommandBuffer> cb, const AbGlobals *g) {
    for (NSUInteger k = 0; k < glows; k++) finish(fill_screen(cb, k ? p_shrink : p_pick, glow_down[k], k ? glow_down[k - 1] : t_scene, g));
    for (NSUInteger k = glows - 1; k-- > 0;) {
        id<MTLRenderCommandEncoder> e = fill_screen(cb, p_spread, glow_up[k], k + 2 == glows ? glow_down[k + 1] : glow_up[k + 1], g);
        [e setFragmentTexture:glow_down[k] atIndex:1];
        finish(e);
    }
}

// The finished picture, with the HUD on top.
static void draw_quads(id<MTLRenderCommandEncoder> e, const AbGlobals *g, id<MTLBuffer> qb, size_t nq, int slot) {
    if (nq && slots[0] && slots[slot]) {
        [e setRenderPipelineState:p_quad];
        [e setVertexBytes:g length:sizeof *g atIndex:2];
        [e setVertexBuffer:qb offset:0 atIndex:0];
        [e setFragmentTexture:slots[0] atIndex:0];
        [e setFragmentTexture:slots[slot] atIndex:1];
        [e setFragmentTexture:slots[4] ?: open_all atIndex:2];
        [e drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4 instanceCount:nq];
    }
    [e endEncoding];
}

static void draw_final(id<MTLCommandBuffer> cb, const AbGlobals *g, id<MTLTexture> out, id<MTLBuffer> qb, size_t nq) {
    id<MTLRenderCommandEncoder> e = fill_screen(cb, g->weather[2] > 0 ? p_final_court : p_final, out, t_scene, g);
    float size[4] = {out.width, out.height, 2 * t_air.width, 2 * t_air.height};
    [e setFragmentBytes:size length:sizeof size atIndex:3];
    [e setFragmentTexture:t_air atIndex:1];
    [e setFragmentTexture:glows > 1 ? glow_up[0] : glow_down[0] atIndex:2];
    [e setFragmentTexture:t_flat atIndex:3];
    [e setFragmentTexture:t_streaks atIndex:4];
    [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    draw_quads(e, g, qb, nq, 1);
}

static int by_size(const void *a, const void *b) {
    double d = *(const double *)a - *(const double *)b;
    return (d > 0) - (d < 0);
}

static const char *const STAGES[] = {"sharp shadows", "wide shadows", "solids", "water and effects", "occlusion and air", "glow", "grade and HUD"};
enum { STAGE_COUNT = 7 };

// The middle of n timings of one stage, or of the whole frame when `stage` is STAGE_COUNT. `slow` receives
// what 19 of 20 stay within, and `worst` the longest.
static double time_stage(int n, int stage, double *slow, double *worst, void (^draw)(id<MTLCommandBuffer>, int)) {
    double ms[1000];
    for (int k = 0; k < n; k++)  {
        id<MTLCommandBuffer> cb = [queue commandBuffer];
        for (int s = 0; s < STAGE_COUNT; s++) if (stage == s || stage == STAGE_COUNT) draw(cb, s);
        [cb commit];
        [cb waitUntilCompleted];
        ms[k] = (cb.GPUEndTime - cb.GPUStartTime) * 1000;
    }
    qsort(ms, n, sizeof *ms, by_size);
    *slow = ms[n * 19 / 20];
    *worst = ms[n - 1];
    return ms[n / 2];
}

// Draws whole frames with a command buffer for each stage, and prints the slowest with where their
// time went. `apart` is time between our stages, when the GPU did something else or nothing.
static void show_slowest(int n, void (^draw)(id<MTLCommandBuffer>, int)) {
    enum { WARM = 10, SHOWN = 5 };
    double (*ms)[STAGE_COUNT + 2] = calloc(n, sizeof *ms);  // the stages, apart, the sum
    if (!ms) return;
    for (int k = -WARM; k < n; k++)  {
        NSMutableArray<id<MTLCommandBuffer>> *all = [NSMutableArray new];
        for (int s = 0; s < STAGE_COUNT; s++) {
            id<MTLCommandBuffer> cb = [queue commandBuffer];
            draw(cb, s);
            [cb commit];
            [all addObject:cb];
        }
        [all.lastObject waitUntilCompleted];
        if (k < 0) continue;
        for (int s = 0; s < STAGE_COUNT; s++) {
            ms[k][s] = (all[s].GPUEndTime - all[s].GPUStartTime) * 1000;
            if (s) ms[k][STAGE_COUNT] += MAX(all[s].GPUStartTime - all[s - 1].GPUEndTime, 0) * 1000;
        }
        ms[k][STAGE_COUNT + 1] = (all.lastObject.GPUEndTime - all[0].GPUStartTime) * 1000;
    }
    fprintf(stderr, "  slowest of %d frames, stage by stage as listed above, then apart, then the frame:\n", n);
    for (int shown = 0; shown < MIN(SHOWN, n); shown++) {
        int worst = 0;
        for (int k = 1; k < n; k++) if (ms[k][STAGE_COUNT + 1] > ms[worst][STAGE_COUNT + 1]) worst = k;
        fprintf(stderr, "   %4d:", worst);
        for (int s = 0; s < STAGE_COUNT + 2; s++) fprintf(stderr, " %5.2f", ms[worst][s]);
        fprintf(stderr, "\n");
        ms[worst][STAGE_COUNT + 1] = 0;
    }
    free(ms);
}

// ASHEN_TIME=n draws the captured frame n times more, one at a time, and prints what the GPU took:
// first whole, then stage by stage. Stages overlap in a whole frame, so they add up to more.
static void time_frames(int n, double looking, void (^draw)(id<MTLCommandBuffer>, int)) {
    n = MIN(n, 1000);
    if (n < 1) return;
    double slow, worst;
    fprintf(stderr, "first frames, gpu ms:");
    for (int k = 0; k < 5; k++) fprintf(stderr, " %.2f", time_stage(1, STAGE_COUNT, &slow, &worst, draw));
    fprintf(stderr, "\n");
    double middle = time_stage(n, STAGE_COUNT, &slow, &worst, draw);
    fprintf(stderr, "gpu ms: median %.2f, 95%% within %.2f, worst %.2f of %d frames at %ux%u on %s\n", middle, slow, worst, n, shot_w, shot_h, device.name.UTF8String);
    const char *stages = getenv("ASHEN_STAGES");
    if (stages && !atoi(stages)) return;
    for (int s = 0; s < STAGE_COUNT; s++) if (s != 1) fprintf(stderr, "  %-18s %.2f\n", STAGES[s], time_stage(n, s, &slow, &worst, draw));
    // The wide shadow map is redrawn only when some scenery falls, a part in each of the next frames.
    int parts = 0;
    double most = 0;
    for (int again = 0; again < 5; again++) {
        still.next = still.skip = 0;
        still.drawing = YES;
        for (parts = 0; still.drawing; parts++) {
            time_stage(1, 1, &slow, &worst, draw);
            most = MAX(most, worst);
        }
    }
    fprintf(stderr, "  %-18s none, or at most %.2f in each of %d frames after some fall\n", STAGES[1], most, parts);
    for (int v = 0; v < VIEWS; v++) {
        size_t tris = 0, things = 0;
        for (size_t k = 0; k < views[v].count; k++) {
            Run r = views[v].runs[k];
            tris += (size_t)r.mesh->pieces[r.piece].count / 3 * r.count;
            things += r.count;
        }
        fprintf(stderr, "  %s: %zu triangles in %zu instances and %zu draws\n", v == CAMERA ? "camera" : STAGES[v], tris, things, views[v].count);
    }
    show_slowest(n, draw);
    fprintf(stderr, "  cpu: culling and copying %.2f ms\n", looking);
}

// ASHEN_LOG=1 prints every live frame that came late, with what it was doing, and a line every ten
// seconds. `grew` counts buffers that had to be made larger.
static void log_frame(double cpu, int grew) {
    static double last, shown, worst, sum;
    static int frames, late;
    static long all;
    double now = CACurrentMediaTime() * 1000, gap = last ? now - last : 0, gpu = atomic_load(&took);
    last = now;
    all++;
    if (!shown) shown = now;
    if (!gap) return;
    frames++;
    sum += gap;
    worst = MAX(worst, gap);
    if (gap > 20) {
        late++;
        fprintf(stderr, "late: frame %ld after %.1f ms; host %.1f ms, last gpu frame %.1f ms, size step %d, %d buffers grew%s\n", all, gap, cpu, gpu, pace.step, grew, still.drawing ? ", redrawing the wide shadows" : "");
    }
    if (now - shown < 10000) return;
    fprintf(stderr, "%d frames, %.1f ms on average, worst %.1f, %d late; last gpu frame %.1f ms, size step %d\n", frames, sum / frames, worst, late, gpu, pace.step);
    shown = now;
    worst = sum = 0;
    frames = late = 0;
}

int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbQuad *q, size_t nq,
                   const AbBody *b, size_t nb, const AbBone *t, size_t nt) {
    @autoreleasepool {
        NSUInteger w = shot_w, h = shot_h;
        id<CAMetalDrawable> drawable = nil;
        if (!shot_mode) {
            CGFloat scale = window.backingScaleFactor;
            NSSize s = window.contentView.bounds.size;
            w = MAX(1, (NSUInteger)(s.width * scale));
            h = MAX(1, (NSUInteger)(s.height * scale));
            layer.contentsScale = scale;
            if (layer.drawableSize.width != w || layer.drawableSize.height != h) layer.drawableSize = CGSizeMake(w, h);
            if (!(window.occlusionState & NSWindowOcclusionStateVisible)) {
                usleep(16000);
                return 2;
            }
            drawable = [layer nextDrawable];
            if (!drawable) return 2;
        } else if (!t_out) t_out = target(MTLPixelFormatBGRA8Unorm_sRGB, w, h, 1, MTLTextureUsageRenderTarget);
        if (!shot_mode) ab_keep_pace(&pace, atomic_load(&took));
        size_targets(w, h);
        if (!t_color || !t_depth || !t_scene || !t_flat || !t_air || !t_half || !t_streaks || (plain && !t_beneath) || !glow_up[0]) {
            complain([NSString stringWithFormat:@"no room for a picture of %lu by %lu", w, h], nil);
            return -1;
        }
        dispatch_semaphore_wait(flight, DISPATCH_TIME_FOREVER);
        NSUInteger f = frame_no++ % FLIGHT;
        CFTimeInterval began = CACurrentMediaTime();
        id<MTLBuffer> qb = room(&quads[f], nq * sizeof *q);
        if (nq) memcpy(qb.contents, q, nq * sizeof *q);
        room(&bones[f], nt * sizeof *t);
        if (nt) memcpy(bones[f].contents, t, nt * sizeof *t);
        Room to = {room(&insts[f], ni * 2 * sizeof *inst).contents, room(&bodies[f], nb * 2 * sizeof *b).contents, 0, 0};
        AbEyes eyes = ab_eyes(g);
        look(NEAR_SHADOW, &eyes, &to, inst, ni, r, nr, b, nb, t, nt);
        look(CAMERA, &eyes, &to, inst, ni, r, nr, b, nb, t, nt);
        id<MTLTexture> out = shot_mode ? t_out : drawable.texture;
        double looking = (CACurrentMediaTime() - began) * 1000;
        void (^draw)(id<MTLCommandBuffer>, int) = ^(id<MTLCommandBuffer> cb, int stage) {
            switch (stage) {
                case 0: draw_shadow(cb, g, f); break;
                case 1: draw_wide(cb, NO); break;
                case 2:
                    fill_cells(cb, g);
                    draw_scene(cb, g, f);
                    break;
                case 3: draw_clear(cb, g, f); break;
                case 4: draw_air(cb, g); break;
                case 5: draw_glow(cb, g); break;
                default: draw_final(cb, g, out, qb, nq);
            }
        };
        if (shot_mode && still.drawing) {
            id<MTLCommandBuffer> first = [queue commandBuffer];
            draw_wide(first, YES);
            [first commit];
        }
        const char *again = shot_mode ? getenv("ASHEN_TIME") : NULL;
        if (again) time_frames(atoi(again), looking, draw);

        id<MTLCommandBuffer> cb = [queue commandBuffer];
        dispatch_semaphore_t done = flight;
        [cb addCompletedHandler:^(id<MTLCommandBuffer> ended) {
            atomic_store(&took, (ended.GPUEndTime - ended.GPUStartTime) * 1000);
            if (ended.error && !atomic_fetch_add(&refused, 1)) complain(@"the GPU refused a frame", ended.error);
            dispatch_semaphore_signal(done);
        }];
        if (nq && q[0].misc[0] == 4) {
            draw_quads(fill_screen(cb, p_quad, out, slots[3], g), g, qb, nq, 3);
        } else {
            for (int k = 0; k < STAGE_COUNT; k++) draw(cb, k);
        }
        id<MTLBuffer> back = nil;
        NSUInteger stride = (w * 4 + 255) & ~(NSUInteger)255;
        if (shot_mode && shot_path) {
            back = [device newBufferWithLength:stride * h options:MTLResourceStorageModeShared];
            id<MTLBlitCommandEncoder> blit = [cb blitCommandEncoder];
            [blit copyFromTexture:t_out sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0) sourceSize:MTLSizeMake(w, h, 1)
                      toBuffer:back destinationOffset:0 destinationBytesPerRow:stride destinationBytesPerImage:stride * h];
            [blit endEncoding];
        }
        if (drawable) [cb presentDrawable:drawable];
        [cb commit];
        if (drawable && getenv("ASHEN_LOG")) log_frame((CACurrentMediaTime() - began) * 1000, grown);
        grown = 0;
        if (!back) return atomic_load(&refused) < TOO_MANY ? 0 : -1;
        [cb waitUntilCompleted];
        if (cb.error) return -1;
        int32_t ok = save_png(back, w, h, stride);
        shot_path = nil;
        return ok;
    }
}
