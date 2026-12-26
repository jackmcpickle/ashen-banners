// The macOS host: one window, one Metal device, and raw keyboard and mouse. Blood drives the loop
// and calls in; nothing here knows about the game. With `shot` set there's no window at all, and
// frames render to a texture that ab_capture saves as a PNG.
#import <AppKit/AppKit.h>
#import <ImageIO/ImageIO.h>
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#include <unistd.h>
#include "host.h"

enum { MESHES = 64, TEXTURES = 4, FLIGHT = 3, SHADOW = 2048, SAMPLES = 4 };

#define SHADE_SRC(...) #__VA_ARGS__
static const char *shade_src =
#include "shade.inc"
;

// Metal leaves smoothstep undefined when the edges run high to low, and shade.inc uses that.
static const char *head_src =
    "#include <metal_stdlib>\n"
    "using namespace metal;\n"
    "#define FN static inline\n"
    "#define V2(a, b) float2(a, b)\n"
    "#define V3(a, b, c) float3(a, b, c)\n"
    "#define V4(...) float4(__VA_ARGS__)\n"
    "static inline float ramp(float a, float b, float x) {\n"
    "    float t = clamp((x - a) / (b - a), 0.0f, 1.0f);\n"
    "    return t * t * (3.0f - 2.0f * t);\n"
    "}\n"
    "#define smoothstep ramp\n";

static const char *main_src =
#include "metal.inc"
;

typedef struct { id<MTLBuffer> verts, index; NSUInteger count; } Mesh;

static id<MTLDevice> device;
static id<MTLCommandQueue> queue;
static id<MTLRenderPipelineState> p_shadow, p_solid, p_water, p_fx, p_quad, p_sky;
static id<MTLDepthStencilState> d_write, d_read, d_off;
static id<MTLTexture> t_shadow, t_color, t_depth, t_out, slots[TEXTURES];
static id<MTLBuffer> insts[FLIGHT], quads[FLIGHT];
static Mesh meshes[MESHES];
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

static id<MTLRenderPipelineState> pipeline(id<MTLLibrary> lib, NSString *v, NSString *f, BOOL blend, BOOL depth_only) {
    MTLRenderPipelineDescriptor *d = [MTLRenderPipelineDescriptor new];
    d.vertexFunction = [lib newFunctionWithName:v];
    if (f) d.fragmentFunction = [lib newFunctionWithName:f];
    d.depthAttachmentPixelFormat = MTLPixelFormatDepth32Float;
    if (!depth_only) {
        d.rasterSampleCount = SAMPLES;
        d.colorAttachments[0].pixelFormat = MTLPixelFormatBGRA8Unorm_sRGB;
        if (blend) {
            // Colours arrive premultiplied, so effects can add light with little cover.
            d.colorAttachments[0].blendingEnabled = YES;
            d.colorAttachments[0].sourceRGBBlendFactor = MTLBlendFactorOne;
            d.colorAttachments[0].sourceAlphaBlendFactor = MTLBlendFactorOne;
            d.colorAttachments[0].destinationRGBBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
            d.colorAttachments[0].destinationAlphaBlendFactor = MTLBlendFactorOneMinusSourceAlpha;
        }
    }
    NSError *err = nil;
    id<MTLRenderPipelineState> p = [device newRenderPipelineStateWithDescriptor:d error:&err];
    if (!p) NSLog(@"Ashen Banners: pipeline %@/%@ failed: %@", v, f, err);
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
        d.textureType = MTLTextureType2DMultisample;
        d.sampleCount = samples;
    }
    return [device newTextureWithDescriptor:d];
}

static void make_menu(void) {
    NSMenu *bar = [NSMenu new];
    NSMenuItem *app = [NSMenuItem new], *view = [NSMenuItem new];
    [bar addItem:app];
    [bar addItem:view];
    NSMenu *a = [NSMenu new];
    [a addItemWithTitle:@"Quit Ashen Banners" action:@selector(terminate:) keyEquivalent:@"q"];
    app.submenu = a;
    NSMenu *v = [[NSMenu alloc] initWithTitle:@"View"];
    NSMenuItem *full = [v addItemWithTitle:@"Enter Full Screen" action:@selector(toggleFullScreen:) keyEquivalent:@"f"];
    full.keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagControl;
    view.submenu = v;
    NSApp.mainMenu = bar;
}

int32_t ab_open(uint32_t w, uint32_t h, uint32_t shot) {
    @autoreleasepool {
        shot_mode = shot;
        shot_w = w;
        shot_h = h;
        // Inside Ashen Banners.app the assets sit in Resources.
        NSString *res = NSBundle.mainBundle.resourcePath;
        if (res && [NSFileManager.defaultManager fileExistsAtPath:[res stringByAppendingPathComponent:@"assets/font.r8"]]) chdir(res.fileSystemRepresentation);

        device = MTLCreateSystemDefaultDevice();
        if (!device) return 1;
        queue = [device newCommandQueue];
        flight = dispatch_semaphore_create(FLIGHT);

        NSString *src = [NSString stringWithFormat:@"%s\n%s\n%s", head_src, shade_src, main_src];
        NSError *err = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:src options:nil error:&err];
        if (!lib) {
            NSLog(@"Ashen Banners: shaders failed: %@", err);
            return 2;
        }
        p_shadow = pipeline(lib, @"shadow_v", nil, NO, YES);
        p_solid = pipeline(lib, @"solid_v", @"solid_f", NO, NO);
        p_water = pipeline(lib, @"solid_v", @"water_f", YES, NO);
        p_fx = pipeline(lib, @"fx_v", @"fx_f", YES, NO);
        p_quad = pipeline(lib, @"quad_v", @"quad_f", YES, NO);
        p_sky = pipeline(lib, @"sky_v", @"sky_f", NO, NO);
        if (!p_shadow || !p_solid || !p_water || !p_fx || !p_quad || !p_sky) return 3;
        d_write = depth_state(MTLCompareFunctionLessEqual, YES);
        d_read = depth_state(MTLCompareFunctionLessEqual, NO);
        d_off = depth_state(MTLCompareFunctionAlways, NO);
        t_shadow = target(MTLPixelFormatDepth32Float, SHADOW, SHADOW, 1, MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead);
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
        window.title = @"Ashen Banners";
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

void ab_mesh(uint32_t i, const AbVert *v, size_t nv, const uint32_t *ix, size_t ni) {
    if (i >= MESHES || !nv || !ni) return;
    meshes[i].verts = [device newBufferWithBytes:v length:nv * sizeof *v options:MTLResourceStorageModeShared];
    meshes[i].index = [device newBufferWithBytes:ix length:ni * sizeof *ix options:MTLResourceStorageModeShared];
    meshes[i].count = ni;
}

void ab_texture(uint32_t slot, uint32_t w, uint32_t h, uint32_t channels, const uint8_t *data, size_t n) {
    if (slot >= TEXTURES || n < (size_t)w * h * channels) return;
    // A new texture each time: the old one may still be in use by a frame in flight.
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:channels == 1 ? MTLPixelFormatR8Unorm : MTLPixelFormatRGBA8Unorm width:w height:h mipmapped:NO];
    d.usage = MTLTextureUsageShaderRead;
    id<MTLTexture> t = [device newTextureWithDescriptor:d];
    [t replaceRegion:MTLRegionMake2D(0, 0, w, h) mipmapLevel:0 withBytes:data bytesPerRow:(NSUInteger)w * channels];
    slots[slot] = t;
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
        default: return 0;
    }
}

static void press(uint64_t bit, BOOL on) {
    if (on) {
        state.pressed |= bit;
        state.down |= bit;
    } else state.down &= ~bit;
}

void ab_poll(AbInput *out) {
    @autoreleasepool {
        state.pressed = 0;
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

int32_t ab_capture(const uint8_t *path, size_t n) {
    shot_path = [[NSString alloc] initWithBytes:path length:n encoding:NSUTF8StringEncoding];
    return shot_path ? 0 : -1;
}

static id<MTLBuffer> fill(id<MTLBuffer> __strong *slot, const void *data, size_t bytes) {
    if (!*slot || (*slot).length < bytes) *slot = [device newBufferWithLength:MAX(bytes * 3 / 2, (size_t)65536) options:MTLResourceStorageModeShared];
    if (bytes) memcpy((*slot).contents, data, bytes);
    return *slot;
}

static void draw_pass(id<MTLRenderCommandEncoder> e, uint32_t pass, const AbRange *r, size_t nr) {
    for (size_t k = 0; k < nr; k++) {
        if (r[k].pass != pass || r[k].mesh >= MESHES || !meshes[r[k].mesh].count || !r[k].count) continue;
        Mesh m = meshes[r[k].mesh];
        [e setVertexBuffer:m.verts offset:0 atIndex:0];
        [e setVertexBufferOffset:r[k].first * sizeof(AbInst) atIndex:1];
        [e drawIndexedPrimitives:MTLPrimitiveTypeTriangle indexCount:m.count indexType:MTLIndexTypeUInt32 indexBuffer:m.index indexBufferOffset:0 instanceCount:r[k].count];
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

int32_t ab_present(const AbGlobals *g, const AbInst *inst, size_t ni, const AbRange *r, size_t nr, const AbQuad *q, size_t nq) {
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
        }
        if (!t_color || t_color.width != w || t_color.height != h) {
            t_color = target(MTLPixelFormatBGRA8Unorm_sRGB, w, h, SAMPLES, MTLTextureUsageRenderTarget);
            t_depth = target(MTLPixelFormatDepth32Float, w, h, SAMPLES, MTLTextureUsageRenderTarget);
            if (shot_mode) t_out = target(MTLPixelFormatBGRA8Unorm_sRGB, w, h, 1, MTLTextureUsageRenderTarget);
        }
        dispatch_semaphore_wait(flight, DISPATCH_TIME_FOREVER);
        NSUInteger f = frame_no++ % FLIGHT;
        id<MTLBuffer> ib = fill(&insts[f], inst, ni * sizeof *inst);
        id<MTLBuffer> qb = fill(&quads[f], q, nq * sizeof *q);
        id<MTLCommandBuffer> cb = [queue commandBuffer];
        dispatch_semaphore_t done = flight;
        [cb addCompletedHandler:^(id<MTLCommandBuffer> b) {
            (void)b;
            dispatch_semaphore_signal(done);
        }];

        MTLRenderPassDescriptor *sp = [MTLRenderPassDescriptor renderPassDescriptor];
        sp.depthAttachment.texture = t_shadow;
        sp.depthAttachment.loadAction = MTLLoadActionClear;
        sp.depthAttachment.storeAction = MTLStoreActionStore;
        sp.depthAttachment.clearDepth = 1.0;
        id<MTLRenderCommandEncoder> e = [cb renderCommandEncoderWithDescriptor:sp];
        [e setRenderPipelineState:p_shadow];
        [e setDepthStencilState:d_write];
        [e setDepthClipMode:MTLDepthClipModeClamp];
        [e setVertexBuffer:ib offset:0 atIndex:1];
        [e setVertexBytes:g length:sizeof *g atIndex:2];
        draw_pass(e, 0, r, nr);
        [e endEncoding];

        MTLRenderPassDescriptor *mp = [MTLRenderPassDescriptor renderPassDescriptor];
        mp.colorAttachments[0].texture = t_color;
        mp.colorAttachments[0].resolveTexture = shot_mode ? t_out : drawable.texture;
        mp.colorAttachments[0].loadAction = MTLLoadActionDontCare;
        mp.colorAttachments[0].storeAction = MTLStoreActionMultisampleResolve;
        mp.depthAttachment.texture = t_depth;
        mp.depthAttachment.loadAction = MTLLoadActionClear;
        mp.depthAttachment.storeAction = MTLStoreActionDontCare;
        mp.depthAttachment.clearDepth = 1.0;
        e = [cb renderCommandEncoderWithDescriptor:mp];
        [e setVertexBytes:g length:sizeof *g atIndex:2];
        [e setFragmentBytes:g length:sizeof *g atIndex:2];
        float high = h;
        [e setFragmentBytes:&high length:sizeof high atIndex:3];
        [e setRenderPipelineState:p_sky];
        [e setDepthStencilState:d_off];
        [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];

        [e setVertexBuffer:ib offset:0 atIndex:1];
        [e setFragmentTexture:t_shadow atIndex:0];
        [e setFrontFacingWinding:MTLWindingCounterClockwise];
        [e setCullMode:MTLCullModeBack];
        [e setDepthStencilState:d_write];
        [e setRenderPipelineState:p_solid];
        draw_pass(e, 0, r, nr);
        [e setCullMode:MTLCullModeNone];
        [e setDepthStencilState:d_read];
        [e setRenderPipelineState:p_water];
        draw_pass(e, 1, r, nr);
        [e setRenderPipelineState:p_fx];
        draw_pass(e, 2, r, nr);
        if (nq && slots[0] && slots[1]) {
            [e setRenderPipelineState:p_quad];
            [e setDepthStencilState:d_off];
            [e setVertexBuffer:qb offset:0 atIndex:0];
            [e setFragmentTexture:slots[0] atIndex:0];
            [e setFragmentTexture:slots[1] atIndex:1];
            [e drawPrimitives:MTLPrimitiveTypeTriangleStrip vertexStart:0 vertexCount:4 instanceCount:nq];
        }
        [e endEncoding];

        id<MTLBuffer> back = nil;
        NSUInteger stride = (w * 4 + 255) & ~(NSUInteger)255;
        if (shot_mode && shot_path) {
            back = [device newBufferWithLength:stride * h options:MTLResourceStorageModeShared];
            id<MTLBlitCommandEncoder> b = [cb blitCommandEncoder];
            [b copyFromTexture:t_out sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0) sourceSize:MTLSizeMake(w, h, 1)
                      toBuffer:back destinationOffset:0 destinationBytesPerRow:stride destinationBytesPerImage:stride * h];
            [b endEncoding];
        }
        if (drawable) [cb presentDrawable:drawable];
        [cb commit];
        if (!back) return 0;
        [cb waitUntilCompleted];
        if (cb.error) {
            NSLog(@"Ashen Banners: the GPU refused the frame: %@", cb.error);
            return -1;
        }
        int32_t ok = save_png(back, w, h, stride);
        shot_path = nil;
        return ok;
    }
}
