//! The WebGL 2 host: the passes of `game/native/metal_host.m`, in the same order and with the same targets.
use crate::{abi::*, cull::*, shaders::Sources};
use glow::*;

const SHADOW: i32 = 2048;
const WIDE_SHADOW: i32 = 4096;
const CELLS: [i32; 3] = [48, 30, 32];
const SAMPLES: i32 = 4;
const GLOWS: usize = 8;
const FLIGHT: usize = 3;
/// Texels across the textures that hold instances: whole ones of 5, 4 and 3 texels fit.
const ROW: usize = 1020;
/// The most triangles a frame adds to the wide shadow map.
const STILL_TRIANGLES: u32 = 200_000;

/// Every sampler has a unit of its own, so most textures stay bound for good.
const UNITS: [&str; 19] = [
    "near_map", "far_map", "heights", "depths", "streaks", "grain", "paint", "bumps", "open_sky", "cells", "ways",
    "beneath", "bones", "source", "other", "glow", "rows", "veil", "",
];
const NEAR: u32 = 0;
const FAR: u32 = 1;
const HEIGHTS: u32 = 2;
const DEPTHS: u32 = 3;
const STREAKS: u32 = 4;
const GRAIN: u32 = 5;
const PAINT: u32 = 6;
const BUMPS: u32 = 7;
const OPEN: u32 = 8;
const LAMPS: u32 = 9;
const WAYS: u32 = 10;
const BENEATH: u32 = 11;
const BONES: u32 = 12;
const SOURCE: u32 = 13;
const OTHER: u32 = 14;
const GLOW: u32 = 15;
const ROWS: u32 = 16;
const VEIL: u32 = 17;
/// Where textures are made and filled, so that nothing bound for drawing is disturbed.
const WORK: u32 = 18;

const S3TC_SRGB: u32 = 0x8C4D;
const RGTC1: u32 = 0x8DBB;
const RGTC2: u32 = 0x8DBD;
const ANISOTROPY: u32 = 0x84FE;

struct Prog {
    id: Program,
    shaders: [Shader; 2],
    first: Option<UniformLocation>,
    size: Option<UniformLocation>,
    span: Option<UniformLocation>,
    wide: Option<UniformLocation>,
    layer: Option<UniformLocation>,
}

struct Mesh {
    vao: VertexArray,
    pieces: Vec<Piece>,
}

#[derive(Default)]
struct Model {
    levels: Vec<usize>,
    until: Vec<f32>,
    ball: Option<Ball>,
    set: Option<u32>,
    span: [f32; 2],
    cut: bool,
}

#[derive(Clone, Copy)]
struct Run {
    mesh: usize,
    model: Option<u32>,
    piece: usize,
    first: u32,
    count: u32,
    pass: u32,
}

/// What one frame draws: instances, bodies and bones, as textures of floats.
struct Room {
    insts: Rows,
    bodies: Rows,
    bones: Rows,
}

struct Rows {
    tex: Texture,
    tall: usize,
}

struct Target {
    fbo: Framebuffer,
    tex: Texture,
    w: i32,
    h: i32,
}

struct Targets {
    w: i32,
    h: i32,
    many: Framebuffer,
    buffers: [Renderbuffer; 2],
    resolve: Framebuffer,
    flat: Texture,
    scene: Target,
    beneath: Target,
    air: Target,
    half: Target,
    streaks: Target,
    down: Vec<Target>,
    up: Vec<Target>,
}

struct Programs {
    shadow: Prog,
    shadow_body: Prog,
    shadow_cut: Prog,
    solid: [Prog; 2],      // by whether it fades
    body: [[Prog; 2]; 2],  // by whether it's a person, then whether it fades
    dressed: [[Prog; 2]; 2],
    cut: [Prog; 2],
    sky: Prog,
    water: Prog,
    fx: [Prog; 3],
    cell: Prog,
    air: Prog,
    smooth: [Prog; 2],
    streaks: Prog,
    pick: Prog,
    shrink: Prog,
    spread: Prog,
    finish: [Prog; 2], // by whether a temple court is in view
    quad: Prog,
    show: Prog,
}

pub struct Host {
    g: Context,
    p: Programs,
    s3tc: bool,
    rgtc: bool,
    aniso: bool,
    meshes: Vec<Mesh>,
    plain: Vec<Option<usize>>,
    models: Vec<Model>,
    sets: Vec<[Option<Texture>; 3]>,
    smooth: Texture,
    open: Texture,
    slots: [Option<Texture>; 5],
    globals: Buffer,
    still_globals: Buffer,
    rooms: Vec<Room>,
    quads: Vec<Rows>,
    frame: usize,
    empty: VertexArray,
    near: Target,
    far: Target,
    far_next: Target,
    cells: [Texture; 2],
    cell_fbo: Framebuffer,
    out: Option<Target>,
    targets: Option<Targets>,
    pub pace: Pace,
    still: Room,
    still_runs: Vec<Run>,
    still_at: Option<(usize, u32)>,
    pub size: (i32, i32),
}

fn at<T: Default>(v: &mut Vec<T>, i: u32) -> &mut T {
    if v.len() <= i as usize {
        v.resize_with(i as usize + 1, T::default);
    }
    &mut v[i as usize]
}

/// Models below 128 are champions and troops, as are two stand-ins at the very end. The rest are scenery.
fn is_person(model: u32) -> bool {
    !(128..=509).contains(&model)
}

fn texture(g: &Context, kind: u32, filter: u32, wrap: u32) -> Texture {
    unsafe {
        let t = g.create_texture().unwrap();
        g.active_texture(TEXTURE0 + WORK);
        g.bind_texture(kind, Some(t));
        for (key, value) in [
            (TEXTURE_MIN_FILTER, filter), (TEXTURE_MAG_FILTER, filter), (TEXTURE_WRAP_S, wrap), (TEXTURE_WRAP_T, wrap),
            (TEXTURE_WRAP_R, wrap),
        ] {
            if key != TEXTURE_WRAP_R || kind == TEXTURE_3D {
                g.tex_parameter_i32(kind, key, value as i32);
            }
        }
        t
    }
}

fn picture(g: &Context, w: u32, h: u32, channels: u32, data: &[u8], wrap: u32) -> Texture {
    let t = texture(g, TEXTURE_2D, LINEAR, wrap);
    let (inner, outer) = if channels == 1 { (R8, RED) } else { (RGBA8, RGBA) };
    unsafe {
        g.pixel_store_i32(UNPACK_ALIGNMENT, 1);
        let data = PixelUnpackData::Slice(Some(data));
        g.tex_image_2d(TEXTURE_2D, 0, inner as i32, w as i32, h as i32, 0, outer, UNSIGNED_BYTE, data);
    }
    t
}

fn target(g: &Context, format: u32, w: i32, h: i32) -> Target {
    let depth = matches!(format, DEPTH_COMPONENT16 | DEPTH_COMPONENT32F);
    let t = texture(g, TEXTURE_2D, LINEAR, CLAMP_TO_EDGE);
    unsafe {
        g.tex_storage_2d(TEXTURE_2D, 1, format, w, h);
        if depth {
            g.tex_parameter_i32(TEXTURE_2D, TEXTURE_COMPARE_MODE, COMPARE_REF_TO_TEXTURE as i32);
            g.tex_parameter_i32(TEXTURE_2D, TEXTURE_COMPARE_FUNC, LEQUAL as i32);
        }
        let fbo = g.create_framebuffer().unwrap();
        g.bind_framebuffer(FRAMEBUFFER, Some(fbo));
        let slot = if depth { DEPTH_ATTACHMENT } else { COLOR_ATTACHMENT0 };
        g.framebuffer_texture_2d(FRAMEBUFFER, slot, TEXTURE_2D, Some(t), 0);
        if depth {
            g.draw_buffers(&[NONE]);
            g.read_buffer(NONE);
            g.clear_depth_f32(1.);
            g.clear(DEPTH_BUFFER_BIT);
        }
        Target { fbo, tex: t, w, h }
    }
}

fn drop_target(g: &Context, t: Target) {
    unsafe {
        g.delete_framebuffer(t.fbo);
        g.delete_texture(t.tex);
    }
}

impl Rows {
    fn new(g: &Context) -> Self {
        Self { tex: texture(g, TEXTURE_2D, NEAREST, CLAMP_TO_EDGE), tall: 0 }
    }
    /// Fills the texture, growing it when it's too small. `data` is made up to whole rows.
    fn fill(&mut self, g: &Context, data: &mut Vec<f32>) {
        data.resize(data.len().div_ceil(ROW * 4).max(1) * ROW * 4, 0.);
        let rows = data.len() / (ROW * 4);
        unsafe {
            g.active_texture(TEXTURE0 + WORK);
            g.bind_texture(TEXTURE_2D, Some(self.tex));
            g.pixel_store_i32(UNPACK_ALIGNMENT, 4);
            if rows > self.tall {
                self.tall = rows * 3 / 2 + 1;
                let none = PixelUnpackData::Slice(None);
                g.tex_image_2d(TEXTURE_2D, 0, RGBA32F as i32, ROW as i32, self.tall as i32, 0, RGBA, FLOAT, none);
            }
            let data = PixelUnpackData::Slice(Some(bytemuck::cast_slice(data)));
            g.tex_sub_image_2d(TEXTURE_2D, 0, 0, 0, ROW as i32, rows as i32, RGBA, FLOAT, data);
        }
    }
}

impl Room {
    fn new(g: &Context) -> Self {
        Self { insts: Rows::new(g), bodies: Rows::new(g), bones: Rows::new(g) }
    }
}

/// Starts compiling. Nothing waits until `Prog::ready`, so that a browser can build them side by side.
fn program(g: &Context, s: &Sources, v: &str, f: &str) -> Result<Prog, String> {
    unsafe {
        let id = g.create_program()?;
        let shaders = [(VERTEX_SHADER, s.vertex(v)), (FRAGMENT_SHADER, s.fragment(f))].map(|(kind, text)| {
            let shader = g.create_shader(kind).unwrap();
            g.shader_source(shader, &text);
            g.compile_shader(shader);
            g.attach_shader(id, shader);
            shader
        });
        g.link_program(id);
        Ok(Prog { id, shaders, first: None, size: None, span: None, wide: None, layer: None })
    }
}

impl Prog {
    fn ready(&mut self, g: &Context) -> Result<(), String> {
        unsafe {
            if !g.get_program_link_status(self.id) {
                let mut why = g.get_program_info_log(self.id);
                for s in self.shaders {
                    why += &g.get_shader_info_log(s);
                }
                return Err(why);
            }
            g.use_program(Some(self.id));
            for (unit, name) in UNITS.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
                if let Some(u) = g.get_uniform_location(self.id, name) {
                    g.uniform_1_i32(Some(&u), unit as i32);
                }
            }
            if let Some(block) = g.get_uniform_block_index(self.id, "Globals") {
                g.uniform_block_binding(self.id, block, 0);
            }
            let find = |name| g.get_uniform_location(self.id, name);
            self.first = find("first");
            self.size = find("size");
            self.span = find("span");
            self.wide = find("wide");
            self.layer = find("layer");
            Ok(())
        }
    }
}

impl Programs {
    fn new(g: &Context) -> Result<Self, String> {
        let s = Sources::new();
        let make = |v: &str, f: &str| program(g, &s, v, f);
        let fades = |v: &str, f: &str| Ok::<_, String>([make(v, f)?, make(v, &format!("{f} FADE"))?]);
        let screen = |f: &str| make("FULL", &format!("SCREEN {f}"));
        let mut p = Self {
            shadow: make("SHADOW SOLID", "SHADOW")?,
            shadow_body: make("SHADOW BODY", "SHADOW")?,
            shadow_cut: make("SHADOW BODY", "SHADOW CUT")?,
            solid: fades("SOLID", "SOLID")?,
            body: [fades("BODY", "SOLID PLACE")?, fades("BODY", "SOLID PERSON")?],
            dressed: [fades("BODY DRESSED", "SOLID PLACE DRESSED")?, fades("BODY DRESSED", "SOLID PERSON DRESSED")?],
            cut: fades("BODY DRESSED", "SOLID PLACE CUT")?,
            sky: make("FULL", "SKY")?,
            water: make("SOLID", "WATER")?,
            fx: [make("FX", "FX PLAIN")?, make("FX", "FX MAGIC")?, make("FX", "FX MARKS")?],
            cell: make("FULL", "CELL")?,
            air: screen("AIR_PASS")?,
            smooth: [screen("SMOOTH_X")?, screen("SMOOTH_Y")?],
            streaks: screen("STREAKS")?,
            pick: screen("PICK")?,
            shrink: screen("SHRINK")?,
            spread: screen("SPREAD")?,
            finish: [screen("FINAL")?, screen("COURT")?],
            quad: make("QUAD", "QUAD")?,
            show: screen("")?,
        };
        let Self { shadow, shadow_body, shadow_cut, solid, body, dressed, cut, sky, water, fx, cell, air, smooth, .. } = &mut p;
        let singles = [shadow, shadow_body, shadow_cut, sky, water, cell, air].into_iter();
        let pairs = body.iter_mut().chain(dressed).flatten().chain(solid).chain(cut).chain(fx).chain(smooth);
        singles.chain(pairs).try_for_each(|one| one.ready(g))?;
        let Self { streaks, pick, shrink, spread, finish, quad, show, .. } = &mut p;
        [streaks, pick, shrink, spread, quad, show].into_iter().chain(finish).try_for_each(|one| one.ready(g))?;
        Ok(p)
    }
}

/// The square of random bytes that vnoise blends between, the same on every machine.
fn grain() -> Vec<u8> {
    let mut x = 2463534242u32;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        (x >> 11) as u8
    };
    (0..256 * 256).map(|_| next()).collect()
}

/// Unpacks the blocks of one mipmap, for browsers that can't hand them to the GPU as they are.
fn unpack(kind: usize, w: usize, h: usize, blocks: &[u8]) -> Vec<u8> {
    let channels = [4, 2, 1][kind];
    let wide = w.div_ceil(4) * 4;
    let mut whole = vec![0; wide * h.div_ceil(4) * 4 * channels];
    for (i, b) in blocks.chunks_exact(if kind == TILTED { 16 } else { 8 }).enumerate() {
        let to = &mut whole[(i / (wide / 4) * 4 * wide + i % (wide / 4) * 4) * channels..];
        match kind {
            PAINTED => bcdec_rs::bc1(b, to, wide * 4),
            TILTED => bcdec_rs::bc5(b, to, wide * 2, false),
            _ => bcdec_rs::bc4(b, to, wide, false),
        }
    }
    whole.chunks_exact(wide * channels).take(h).flat_map(|r| &r[..w * channels]).copied().collect()
}

impl Host {
    pub fn new(g: Context) -> Result<Self, String> {
        unsafe {
            let p = Programs::new(&g)?;
            let has = |name: &str| g.supported_extensions().contains(name);
            let (s3tc, rgtc) = (has("WEBGL_compressed_texture_s3tc_srgb"), has("EXT_texture_compression_rgtc"));
            let aniso = has("EXT_texture_filter_anisotropic");
            let cells = [LAMPS, WAYS].map(|unit| {
                let t = texture(&g, TEXTURE_3D, LINEAR, CLAMP_TO_EDGE);
                g.tex_storage_3d(TEXTURE_3D, 1, RGBA16F, CELLS[0], CELLS[1], CELLS[2]);
                g.active_texture(TEXTURE0 + unit);
                g.bind_texture(TEXTURE_3D, Some(t));
                t
            });
            // Unit 17 held those two while they were made.
            g.active_texture(TEXTURE0 + WORK);
            g.bind_texture(TEXTURE_3D, None);
            let block = |slot| {
                let b = g.create_buffer().unwrap();
                g.bind_buffer(UNIFORM_BUFFER, Some(b));
                g.buffer_data_size(UNIFORM_BUFFER, size_of::<Globals>() as i32, DYNAMIC_DRAW);
                g.bind_buffer_base(UNIFORM_BUFFER, slot, Some(b));
                b
            };
            let noise = picture(&g, 256, 256, 1, &grain(), REPEAT);
            g.active_texture(TEXTURE0 + GRAIN);
            g.bind_texture(TEXTURE_2D, Some(noise));
            g.enable(CULL_FACE);
            g.front_face(CW); // pictures are drawn upside down
            Ok(Self {
                p,
                s3tc,
                rgtc,
                aniso,
                meshes: vec![],
                plain: vec![],
                models: vec![],
                sets: vec![],
                smooth: picture(&g, 1, 1, 4, &[128, 128, 255, 255], REPEAT),
                open: picture(&g, 1, 1, 1, &[255], REPEAT),
                slots: [None; 5],
                globals: block(0),
                still_globals: block(1),
                rooms: (0..FLIGHT).map(|_| Room::new(&g)).collect(),
                quads: (0..FLIGHT).map(|_| Rows::new(&g)).collect(),
                frame: 0,
                empty: g.create_vertex_array()?,
                near: target(&g, DEPTH_COMPONENT32F, SHADOW, SHADOW),
                far: target(&g, DEPTH_COMPONENT16, WIDE_SHADOW, WIDE_SHADOW),
                far_next: target(&g, DEPTH_COMPONENT16, WIDE_SHADOW, WIDE_SHADOW),
                cells,
                cell_fbo: g.create_framebuffer()?,
                out: None,
                targets: None,
                pace: Pace::new(),
                still: Room::new(&g),
                still_runs: vec![],
                still_at: None,
                size: (1, 1),
                g,
            })
        }
    }

    fn load_mesh(&mut self, v: &[u8], size: usize, mut ix: Vec<u32>) -> usize {
        let pieces = pieces(v, size, &mut ix);
        let g = &self.g;
        unsafe {
            let vao = g.create_vertex_array().unwrap();
            g.bind_vertex_array(Some(vao));
            for (kind, bytes) in [(ARRAY_BUFFER, v), (ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&ix))] {
                g.bind_buffer(kind, Some(g.create_buffer().unwrap()));
                g.buffer_data_u8_slice(kind, bytes, STATIC_DRAW);
            }
            let vert = [(3, FLOAT, false, 0), (3, FLOAT, false, 12), (3, FLOAT, false, 24), (1, FLOAT, false, 36)];
            let point = [
                (3, FLOAT, false, 0), (4, BYTE, false, 12), (4, UNSIGNED_BYTE, false, 16), (4, UNSIGNED_BYTE, false, 20),
                (4, UNSIGNED_BYTE, false, 24), (4, UNSIGNED_BYTE, false, 28), (2, UNSIGNED_SHORT, true, 16),
            ];
            for (slot, &(n, kind, whole, from)) in if size == MESH_VERT { &vert[..] } else { &point[..] }.iter().enumerate() {
                g.enable_vertex_attrib_array(slot as u32);
                g.vertex_attrib_pointer_f32(slot as u32, n, kind, whole, size as i32, from);
            }
            g.bind_vertex_array(None);
            self.meshes.push(Mesh { vao, pieces });
        }
        self.meshes.len() - 1
    }

    pub fn mesh(&mut self, id: u32, v: &[u8], ix: Vec<u32>) {
        if !ix.is_empty() {
            let made = self.load_mesh(v, MESH_VERT, ix);
            *at(&mut self.plain, id) = Some(made);
        }
    }

    pub fn model(&mut self, id: u32, level: u32, until: f32, v: &[u8], ix: Vec<u32>) {
        if ix.is_empty() || level as usize != at(&mut self.models, id).levels.len() {
            return;
        }
        let made = self.load_mesh(v, MODEL_VERT, ix);
        let ball = self.meshes[made].pieces.iter().map(|p| p.ball).max_by(|a, b| a.r.total_cmp(&b.r));
        let m = at(&mut self.models, id);
        m.ball = m.ball.or(ball);
        m.levels.push(made);
        m.until.push(until);
    }

    pub fn paint(&mut self, set: u32, kind: usize, w: u32, h: u32, levels: u32, mut blocks: &[u8]) -> i32 {
        let g = &self.g;
        let t = texture(g, TEXTURE_2D, LINEAR, REPEAT);
        let packed = if kind == PAINTED { self.s3tc } else { self.rgtc };
        unsafe {
            g.pixel_store_i32(UNPACK_ALIGNMENT, 1);
            for k in 0..levels {
                let (mw, mh) = ((w >> k).max(1), (h >> k).max(1));
                let n = (mw.div_ceil(4) * mh.div_ceil(4)) as usize * if kind == TILTED { 16 } else { 8 };
                let Some((level, rest)) = blocks.split_at_checked(n) else { return -1 };
                blocks = rest;
                let (k, mw, mh) = (k as i32, mw as i32, mh as i32);
                if packed {
                    let format = [S3TC_SRGB, RGTC2, RGTC1][kind];
                    g.compressed_tex_image_2d(TEXTURE_2D, k, format as i32, mw, mh, 0, n as i32, level);
                } else {
                    let (inner, outer) = [(SRGB8_ALPHA8, RGBA), (RG8, RG), (R8, RED)][kind];
                    let texels = unpack(kind, mw as usize, mh as usize, level);
                    let data = PixelUnpackData::Slice(Some(&texels));
                    g.tex_image_2d(TEXTURE_2D, k, inner as i32, mw, mh, 0, outer, UNSIGNED_BYTE, data);
                }
            }
            g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MAX_LEVEL, levels as i32 - 1);
            g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR_MIPMAP_LINEAR as i32);
            if self.aniso {
                g.tex_parameter_f32(TEXTURE_2D, ANISOTROPY, 4.);
            }
        }
        at(&mut self.sets, set)[kind] = Some(t);
        0
    }

    pub fn dress(&mut self, model: u32, set: u32, span: f32) {
        let m = at(&mut self.models, model);
        m.set = Some(set);
        m.span[0] = span;
    }
    pub fn painted(&mut self, model: u32) {
        at(&mut self.models, model).span[1] = 1.;
    }
    pub fn cutout(&mut self, model: u32) {
        at(&mut self.models, model).cut = true;
    }

    /// Slots: 0 the font, 1 the battlefield map, 2 the height of the ground, 3 the paintings of the title,
    /// 4 what the player's side sees.
    pub fn slot(&mut self, slot: u32, w: u32, h: u32, channels: u32, data: &[u8]) {
        let t = picture(&self.g, w, h, channels, data, CLAMP_TO_EDGE);
        if let Some(old) = self.slots[slot as usize].replace(t) {
            unsafe { self.g.delete_texture(old) }
        }
    }

    fn bind(&self, unit: u32, t: Texture) {
        unsafe {
            self.g.active_texture(TEXTURE0 + unit);
            self.g.bind_texture(TEXTURE_2D, Some(t));
        }
    }

    fn is_dressed(&self, m: &Model) -> bool {
        m.set.and_then(|s| self.sets.get(s as usize)).is_some_and(|s| s[PAINTED].is_some())
    }

    /// Culls everything for one view, adding its instances and bodies to `insts` and `bodies`.
    #[allow(clippy::too_many_arguments)]
    fn look(&self, view: View, eyes: &Eyes, insts: &mut Vec<f32>, bodies: &mut Vec<f32>, inst: &[Inst], ranges: &[Range], body: &[Body], bone: &[Bone]) -> Vec<Run> {
        let mut runs = vec![];
        for r in ranges {
            let pass = r.pass & !NO_SHADOW;
            if view != View::Camera && (pass != r.pass || pass == 1 || pass == 2) {
                continue;
            }
            let part = r.first as usize..(r.first + r.count) as usize;
            if pass < 4 {
                let Some(&Some(mesh)) = self.plain.get(r.mesh as usize) else { continue };
                let parts = &self.meshes[mesh].pieces;
                let first = (insts.len() / 20) as u32;
                for i in inst.get(part).unwrap_or_default() {
                    if view == View::Camera && pass != 2 && i.color[3] < FAINT {
                        continue; // a ribbon may start from nothing
                    }
                    if parts.len() == 1 && !eyes.seen(view, placed(parts[0].ball, &i.rows)) {
                        continue;
                    }
                    if parts.len() > 1 {
                        let own = (insts.len() / 20) as u32;
                        let kept = (0..parts.len()).filter(|&p| eyes.in_view(view, placed(parts[p].ball, &i.rows)));
                        runs.extend(kept.map(|piece| Run { mesh, model: None, piece, first: own, count: 1, pass }));
                    }
                    insts.extend_from_slice(bytemuck::cast_slice(std::slice::from_ref(i)));
                }
                let count = (insts.len() / 20) as u32 - first;
                if parts.len() == 1 && count > 0 {
                    runs.push(Run { mesh, model: None, piece: 0, first, count, pass });
                }
                continue;
            }
            let Some(m) = self.models.get(r.mesh as usize) else { continue };
            let Some(ball) = m.ball else { continue };
            let mut by_level = vec![vec![]; m.levels.len()];
            for b in body.get(part).unwrap_or_default() {
                if (view == View::Camera && b.color[3] < FAINT) || b.bones == 0 {
                    continue;
                }
                let Some(at) = bone.get(b.bone as usize) else { continue };
                if let Some(level) = eyes.level(view, ball, &m.until, b, at) {
                    by_level[level].push((b, at));
                }
            }
            for (level, all) in by_level.iter().enumerate() {
                let mesh = m.levels[level];
                let parts = &self.meshes[mesh].pieces;
                let first = (bodies.len() / 12) as u32;
                for (own, (b, at)) in all.iter().enumerate() {
                    if parts.len() > 1 {
                        let own = first + own as u32;
                        let kept = (0..parts.len()).filter(|&p| eyes.in_view(view, placed(parts[p].ball, &at.rows)));
                        runs.extend(kept.map(|piece| Run { mesh, model: Some(r.mesh), piece, first: own, count: 1, pass }));
                    }
                    bodies.extend(b.color);
                    bodies.extend(b.misc);
                    bodies.extend([b.bone as f32, b.bones as f32, 0., 0.]);
                }
                if parts.len() == 1 && !all.is_empty() {
                    runs.push(Run { mesh, model: Some(r.mesh), piece: 0, first, count: all.len() as u32, pass });
                }
            }
        }
        runs
    }

    fn start(&self, p: &Prog, size: [f32; 4]) {
        unsafe {
            self.g.use_program(Some(p.id));
            if p.size.is_some() {
                self.g.uniform_4_f32_slice(p.size.as_ref(), &size);
            }
        }
    }

    fn draw_run(&self, p: &Prog, r: &Run) {
        let mesh = &self.meshes[r.mesh];
        let piece = &mesh.pieces[r.piece];
        unsafe {
            self.g.uniform_1_i32(p.first.as_ref(), r.first as i32);
            self.g.bind_vertex_array(Some(mesh.vao));
            let from = piece.first as i32 * 4;
            self.g.draw_elements_instanced(TRIANGLES, piece.count as i32, UNSIGNED_INT, from, r.count as i32);
        }
    }

    fn wear(&self, p: &Prog, m: &Model) {
        let set = &self.sets[m.set.unwrap() as usize];
        self.bind(PAINT, set[PAINTED].unwrap());
        self.bind(BUMPS, set[TILTED].unwrap_or(self.smooth));
        self.bind(OPEN, set[2].unwrap_or(self.open));
        unsafe { self.g.uniform_2_f32(p.span.as_ref(), m.span[0], m.span[1]) }
    }

    /// Draws the runs of some passes whose model `is` wanted.
    fn draw_pass(&self, p: &Prog, runs: &[Run], passes: [u32; 2], is: impl Fn(&Model, u32) -> bool) {
        for r in runs.iter().filter(|r| passes.contains(&r.pass)) {
            if let Some(id) = r.model {
                let m = &self.models[id as usize];
                if !is(m, id) {
                    continue;
                }
                if p.span.is_some() && self.is_dressed(m) {
                    self.wear(p, m);
                }
            }
            self.draw_run(p, r);
        }
    }

    fn begin(&self, t: &Target) {
        unsafe {
            self.g.bind_framebuffer(FRAMEBUFFER, Some(t.fbo));
            self.g.viewport(0, 0, t.w, t.h);
        }
    }

    /// Fills `to` with one triangle, reading `from` first of all.
    fn fill(&self, p: &Prog, to: &Target, from: &Target) {
        self.begin(to);
        self.start(p, [to.w as f32, to.h as f32, from.w as f32, from.h as f32]);
        self.bind(SOURCE, from.tex);
        self.triangle();
    }
    fn triangle(&self) {
        unsafe {
            self.g.bind_vertex_array(Some(self.empty));
            self.g.draw_arrays(TRIANGLES, 0, 3);
        }
    }

    fn use_room(&self, r: &Room, bodies: bool) {
        self.bind(ROWS, if bodies { r.bodies.tex } else { r.insts.tex });
        self.bind(BONES, r.bones.tex);
    }

    pub fn scenery(&mut self, globals: &Globals, inst: &[Inst], ranges: &[Range], body: &[Body], bone: &[Bone]) {
        let (mut insts, mut bodies) = (vec![], vec![]);
        self.still_runs = self.look(View::Far, &Eyes::new(globals), &mut insts, &mut bodies, inst, ranges, body, bone);
        self.still.insts.fill(&self.g, &mut insts);
        self.still.bodies.fill(&self.g, &mut bodies);
        self.still.bones.fill(&self.g, &mut bytemuck::cast_slice(bone).to_vec());
        self.still_at = Some((0, 0));
        unsafe {
            self.g.bind_buffer(UNIFORM_BUFFER, Some(self.still_globals));
            self.g.buffer_sub_data_u8_slice(UNIFORM_BUFFER, 0, bytemuck::bytes_of(globals));
        }
    }

    /// Adds some of the still scenery to the next wide shadow map. Once that is whole it takes over.
    fn draw_wide(&mut self) {
        let Some((mut next, mut skip)) = self.still_at else { return };
        let g = &self.g;
        self.begin(&self.far_next);
        unsafe {
            if (next, skip) == (0, 0) {
                g.clear(DEPTH_BUFFER_BIT);
            }
            g.bind_buffer_base(UNIFORM_BUFFER, 0, Some(self.still_globals));
        }
        let mut left = STILL_TRIANGLES;
        while left > 0
            && let Some(&whole) = self.still_runs.get(next)
        {
            let mut r = whole;
            let each = (self.meshes[r.mesh].pieces[r.piece].count / 3).max(1);
            r.first += skip;
            r.count = (r.count - skip).min((left / each).max(1));
            skip += r.count;
            left = left.saturating_sub(each * r.count);
            if skip == whole.count {
                (next, skip) = (next + 1, 0);
            }
            let model = r.model.map(|m| &self.models[m as usize]);
            let cut = model.filter(|m| m.cut && self.is_dressed(m));
            let p = if cut.is_some() {
                &self.p.shadow_cut
            } else if model.is_some() {
                &self.p.shadow_body
            } else {
                &self.p.shadow
            };
            self.start(p, [0.; 4]);
            unsafe { g.uniform_1_i32(p.wide.as_ref(), 1) }
            self.use_room(&self.still, model.is_some());
            if let Some(m) = cut {
                self.wear(p, m);
            }
            self.draw_run(p, &r);
        }
        unsafe { g.bind_buffer_base(UNIFORM_BUFFER, 0, Some(self.globals)) }
        self.still_at = Some((next, skip));
        if next == self.still_runs.len() {
            self.still_at = None;
            std::mem::swap(&mut self.far, &mut self.far_next);
        }
    }

    fn draw_shadow(&self, room: &Room, runs: &[Run]) {
        self.begin(&self.near);
        unsafe { self.g.clear(DEPTH_BUFFER_BIT) }
        let cut = |m: &Model| m.cut && self.is_dressed(m);
        for (p, bodies, cuts) in
            [(&self.p.shadow, false, false), (&self.p.shadow_body, true, false), (&self.p.shadow_cut, true, true)]
        {
            self.start(p, [0.; 4]);
            unsafe { self.g.uniform_1_i32(p.wide.as_ref(), 0) }
            self.use_room(room, bodies);
            self.draw_pass(p, runs, if bodies { [4, 5] } else { [0, 3] }, |m, _| cut(m) == cuts);
        }
    }

    fn fill_cells(&self) {
        let g = &self.g;
        self.start(&self.p.cell, [0.; 4]);
        unsafe {
            g.bind_framebuffer(FRAMEBUFFER, Some(self.cell_fbo));
            g.viewport(0, 0, CELLS[0], CELLS[1]);
            for layer in 0..CELLS[2] {
                for (slot, t) in [COLOR_ATTACHMENT0, COLOR_ATTACHMENT1].into_iter().zip(self.cells) {
                    g.framebuffer_texture_layer(FRAMEBUFFER, slot, Some(t), 0, layer);
                }
                if layer == 0 {
                    g.draw_buffers(&[COLOR_ATTACHMENT0, COLOR_ATTACHMENT1]);
                }
                g.uniform_1_f32(self.p.cell.layer.as_ref(), layer as f32);
                self.triangle();
            }
        }
    }

    fn size_targets(&mut self, w: i32, h: i32) -> Result<(), String> {
        let fit = (self.pace.pixels() / (w as f64 * h as f64)).sqrt().min(1.);
        let (w, h) = (((w as f64 * fit) as i32).max(1), ((h as f64 * fit) as i32).max(1));
        let g = &self.g;
        if self.targets.as_ref().is_some_and(|t| t.w == w && t.h == h) {
            return Ok(());
        }
        unsafe {
            if let Some(t) = self.targets.take() {
                g.delete_framebuffer(t.many);
                g.delete_framebuffer(t.resolve);
                t.buffers.into_iter().for_each(|b| g.delete_renderbuffer(b));
                g.delete_texture(t.flat);
                let one = [t.scene, t.beneath, t.air, t.half, t.streaks];
                one.into_iter().chain(t.down).chain(t.up).for_each(|t| drop_target(g, t));
            }
            let many = g.create_framebuffer()?;
            g.bind_framebuffer(FRAMEBUFFER, Some(many));
            let buffer = |format, slot| {
                let b = g.create_renderbuffer().unwrap();
                g.bind_renderbuffer(RENDERBUFFER, Some(b));
                g.renderbuffer_storage_multisample(RENDERBUFFER, SAMPLES, format, w, h);
                g.framebuffer_renderbuffer(FRAMEBUFFER, slot, RENDERBUFFER, Some(b));
                b
            };
            let buffers = [buffer(R11F_G11F_B10F, COLOR_ATTACHMENT0), buffer(DEPTH_COMPONENT32F, DEPTH_ATTACHMENT)];
            if g.check_framebuffer_status(FRAMEBUFFER) != FRAMEBUFFER_COMPLETE {
                return Err(format!("no room for a picture of {w} by {h}"));
            }
            let scene = target(g, R11F_G11F_B10F, w, h);
            let flat = texture(g, TEXTURE_2D, NEAREST, CLAMP_TO_EDGE);
            g.tex_storage_2d(TEXTURE_2D, 1, DEPTH_COMPONENT32F, w, h);
            let resolve = g.create_framebuffer()?;
            g.bind_framebuffer(FRAMEBUFFER, Some(resolve));
            g.framebuffer_texture_2d(FRAMEBUFFER, COLOR_ATTACHMENT0, TEXTURE_2D, Some(scene.tex), 0);
            g.framebuffer_texture_2d(FRAMEBUFFER, DEPTH_ATTACHMENT, TEXTURE_2D, Some(flat), 0);
            // Occlusion and air are soft, so a third of a large picture's size is as good as half.
            let part = if h > 1000 { 3 } else { 2 };
            let soft = || target(g, RGBA16F, (w + part - 1) / part, (h + part - 1) / part);
            let (mut down, mut up) = (vec![], vec![]);
            let (mut gw, mut gh) = (w, h);
            while down.len() < GLOWS && (down.is_empty() || gh > 20) {
                let by = if down.is_empty() { 4 } else { 2 };
                (gw, gh) = ((gw + by - 1) / by, (gh + by - 1) / by);
                down.push(target(g, R11F_G11F_B10F, gw, gh));
                up.push(target(g, R11F_G11F_B10F, gw, gh));
            }
            let beneath = target(g, R11F_G11F_B10F, w, h);
            let (air, half, streaks) = (soft(), soft(), soft());
            self.targets = Some(Targets { w, h, many, buffers, resolve, flat, scene, beneath, air, half, streaks, down, up });
        }
        Ok(())
    }

    fn draw_scene(&self, t: &Targets, room: &Room, runs: &[Run]) {
        let g = &self.g;
        let size = [t.w as f32, t.h as f32, 1., 1.];
        unsafe {
            g.bind_framebuffer(FRAMEBUFFER, Some(t.many));
            g.viewport(0, 0, t.w, t.h);
            g.clear(DEPTH_BUFFER_BIT);
            g.enable(CULL_FACE);
            self.use_room(room, false);
            // Fading and cut edges are spread over the samples of a pixel by their alpha.
            let spread = |on| if on { g.enable(SAMPLE_ALPHA_TO_COVERAGE) } else { g.disable(SAMPLE_ALPHA_TO_COVERAGE) };
            for fade in 0..2 {
                spread(fade == 1);
                let p = &self.p.solid[fade];
                self.start(p, size);
                self.draw_pass(p, runs, [[0, 0], [3, 3]][fade], |_, _| true);
            }
            self.use_room(room, true);
            for fade in 0..2 {
                spread(fade == 1);
                let pass = [4 + fade as u32; 2];
                for person in 0..2 {
                    let who = |id| usize::from(is_person(id)) == person;
                    let p = &self.p.body[person][fade];
                    self.start(p, size);
                    self.draw_pass(p, runs, pass, |m, id| who(id) && !self.is_dressed(m));
                    let p = &self.p.dressed[person][fade];
                    self.start(p, size);
                    self.draw_pass(p, runs, pass, |m, id| who(id) && self.is_dressed(m) && !m.cut);
                }
            }
            g.disable(CULL_FACE);
            spread(true);
            for fade in 0..2 {
                let p = &self.p.cut[fade];
                self.start(p, size);
                self.draw_pass(p, runs, [4 + fade as u32; 2], |m, _| self.is_dressed(m) && m.cut);
            }
            spread(false);
            g.depth_mask(false);
            self.start(&self.p.sky, size); // at the far plane, so only where nothing stands
            self.triangle();
            g.depth_mask(true);
            g.bind_framebuffer(READ_FRAMEBUFFER, Some(t.many));
            g.bind_framebuffer(DRAW_FRAMEBUFFER, Some(t.resolve));
            for bits in [COLOR_BUFFER_BIT, DEPTH_BUFFER_BIT] {
                g.blit_framebuffer(0, 0, t.w, t.h, 0, 0, t.w, t.h, bits, NEAREST);
            }
            g.invalidate_framebuffer(READ_FRAMEBUFFER, &[COLOR_ATTACHMENT0, DEPTH_ATTACHMENT]);
        }
    }

    /// Water and effects, over the finished solids.
    fn draw_clear(&self, t: &Targets, room: &Room, runs: &[Run], shapes: &[f32]) {
        let g = &self.g;
        let size = [t.w as f32, t.h as f32, 1., 1.];
        unsafe {
            if runs.iter().any(|r| r.pass == 1) {
                g.bind_framebuffer(READ_FRAMEBUFFER, Some(t.scene.fbo));
                g.bind_framebuffer(DRAW_FRAMEBUFFER, Some(t.beneath.fbo));
                g.blit_framebuffer(0, 0, t.w, t.h, 0, 0, t.w, t.h, COLOR_BUFFER_BIT, NEAREST);
            }
            self.begin(&t.scene);
            self.use_room(room, false);
            self.bind(DEPTHS, t.flat);
            self.bind(BENEATH, t.beneath.tex);
            if let Some(heights) = self.slots[2] {
                self.bind(HEIGHTS, heights);
                self.start(&self.p.water, size);
                self.draw_pass(&self.p.water, runs, [1, 1], |_, _| true);
            }
            g.enable(BLEND);
            g.blend_func(ONE, ONE_MINUS_SRC_ALPHA);
            let mut last = None;
            for r in runs.iter().filter(|r| r.pass == 2) {
                // Each family has a range of its own, so its first effect speaks for all.
                let shape = shapes[r.first as usize * 20 + 16];
                let family = if shape < 8.5 { 0 } else if shape > 10.5 && shape < 19.5 { 2 } else { 1 };
                if last != Some(family) {
                    self.start(&self.p.fx[family], size);
                    last = Some(family);
                }
                self.draw_run(&self.p.fx[family], r);
            }
            g.disable(BLEND);
        }
    }

    fn draw_screen(&self, t: &Targets, globals: &Globals, out: &Target, quads: &Rows, nq: i32) {
        let court = globals.weather[2] > 0.;
        let scene = &t.scene;
        self.fill(&self.p.air, &t.air, scene);
        self.fill(&self.p.smooth[0], &t.half, &t.air);
        self.fill(&self.p.smooth[1], &t.air, &t.half);
        if court {
            self.fill(&self.p.streaks, &t.streaks, scene);
        }
        for k in 0..t.down.len() {
            let from = if k > 0 { &t.down[k - 1] } else { scene };
            self.fill(if k > 0 { &self.p.shrink } else { &self.p.pick }, &t.down[k], from);
        }
        for k in (0..t.down.len() - 1).rev() {
            self.bind(OTHER, t.down[k].tex);
            self.fill(&self.p.spread, &t.up[k], if k + 2 == t.down.len() { &t.down[k + 1] } else { &t.up[k + 1] });
        }
        self.begin(out);
        let p = &self.p.finish[usize::from(court)];
        self.start(p, [out.w as f32, out.h as f32, 2. * t.air.w as f32, 2. * t.air.h as f32]);
        self.bind(SOURCE, scene.tex);
        self.bind(OTHER, t.air.tex);
        self.bind(GLOW, if t.down.len() > 1 { t.up[0].tex } else { t.down[0].tex });
        self.bind(STREAKS, t.streaks.tex);
        self.triangle();
        self.draw_quads(quads, nq, 1);
    }

    fn draw_quads(&self, quads: &Rows, nq: i32, slot: usize) {
        let g = &self.g;
        if let (Some(font), Some(chart)) = (self.slots[0], self.slots[slot])
            && nq > 0
        {
            self.start(&self.p.quad, [0.; 4]);
            self.bind(SOURCE, font);
            self.bind(OTHER, chart);
            self.bind(ROWS, quads.tex);
            unsafe {
                g.enable(BLEND);
                g.blend_func(ONE, ONE_MINUS_SRC_ALPHA);
                g.bind_vertex_array(Some(self.empty));
                g.draw_arrays_instanced(TRIANGLE_STRIP, 0, 4, nq);
                g.disable(BLEND);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn present(&mut self, globals: &Globals, inst: &[Inst], ranges: &[Range], mut quads: Vec<f32>, body: &[Body], bone: &[Bone]) -> Result<(), String> {
        let (w, h) = self.size;
        self.size_targets(w, h)?;
        if self.out.as_ref().is_none_or(|t| t.w != w || t.h != h) {
            if let Some(old) = self.out.take() {
                drop_target(&self.g, old);
            }
            self.out = Some(target(&self.g, SRGB8_ALPHA8, w, h));
        }
        self.frame = (self.frame + 1) % FLIGHT;
        let eyes = Eyes::new(globals);
        let (mut insts, mut bodies) = (vec![], vec![]);
        let near = self.look(View::Near, &eyes, &mut insts, &mut bodies, inst, ranges, body, bone);
        let camera = self.look(View::Camera, &eyes, &mut insts, &mut bodies, inst, ranges, body, bone);
        let title = quads.get(12) == Some(&4.);
        let nq = quads.len() as i32 / 16;
        let g = &self.g;
        let room = &mut self.rooms[self.frame];
        room.insts.fill(g, &mut insts);
        room.bodies.fill(g, &mut bodies);
        room.bones.fill(g, &mut bytemuck::cast_slice(bone).to_vec());
        self.quads[self.frame].fill(g, &mut quads);
        unsafe {
            g.bind_buffer(UNIFORM_BUFFER, Some(self.globals));
            g.buffer_sub_data_u8_slice(UNIFORM_BUFFER, 0, bytemuck::bytes_of(globals));
            g.enable(DEPTH_TEST);
            g.depth_func(LEQUAL);
            g.disable(CULL_FACE);
        }
        if !title { self.draw_wide() }
        let g = &self.g;
        let Some(out) = &self.out else { return Ok(()) };
        if title {
            unsafe { g.disable(DEPTH_TEST) }
            self.begin(out);
            self.draw_quads(&self.quads[self.frame], nq, 3);
        } else {
            let room = &self.rooms[self.frame];
            let Some(t) = &self.targets else { return Ok(()) };
            self.draw_shadow(room, &near);
            unsafe { g.disable(DEPTH_TEST) }
            self.fill_cells();
            self.bind(NEAR, self.near.tex);
            self.bind(FAR, self.far.tex);
            self.bind(VEIL, self.slots[4].unwrap_or(self.open));
            unsafe { g.enable(DEPTH_TEST) }
            self.draw_scene(t, room, &camera);
            unsafe {
                g.disable(DEPTH_TEST);
                g.disable(CULL_FACE);
            }
            self.draw_clear(t, room, &camera, &insts);
            self.draw_screen(t, globals, out, &self.quads[self.frame], nq);
        }
        unsafe {
            g.bind_framebuffer(FRAMEBUFFER, None);
            g.viewport(0, 0, w, h);
        }
        self.start(&self.p.show, [w as f32, h as f32, w as f32, h as f32]);
        self.bind(SOURCE, out.tex);
        self.triangle();
        Ok(())
    }

    /// What WebGL has complained of since the last call.
    pub fn error(&self) -> Option<u32> {
        Some(unsafe { self.g.get_error() }).filter(|&e| e != NO_ERROR)
    }
}
