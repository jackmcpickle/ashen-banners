use crate::ford::{BEASTS, Ford, HEROES, Lens, POSE, STRIDE, Shot};
use glow::*;
/// How each kind of vertex is packed: for each column its slot, numbers, type, whether they stand for 0 to 1, and bytes.
/// `tools/ford_pack.blood` writes them.
type Columns = &'static [(u32, i32, u32, bool, i32)];
const CHAMPION: Columns = &[
    (0, 3, FLOAT, false, 12),
    (1, 3, BYTE, true, 4),
    (2, 2, UNSIGNED_SHORT, true, 4),
    (3, 3, HALF_FLOAT, false, 8),
    (4, 3, HALF_FLOAT, false, 8),
    (5, 4, UNSIGNED_BYTE, false, 4),
    (6, 4, UNSIGNED_BYTE, true, 4),
];
const SCENERY: Columns = &[
    (0, 3, FLOAT, false, 12),
    (1, 3, SHORT, true, 8),
    (2, 2, FLOAT, false, 8),
    (3, 3, HALF_FLOAT, false, 8),
    (4, 3, HALF_FLOAT, false, 8),
];
/// Occlusion is in the normal's fourth byte. Finish, dye, gloss and glow share slot 3.
const CREATURE: Columns = &[
    (0, 3, FLOAT, false, 12),
    (1, 4, BYTE, true, 4),
    (2, 2, UNSIGNED_SHORT, true, 4),
    (3, 4, UNSIGNED_BYTE, false, 4),
    (5, 4, UNSIGNED_BYTE, false, 4),
    (6, 4, UNSIGNED_BYTE, true, 4),
];
const STRAND: Columns = &[
    (0, 3, FLOAT, false, 12),
    (1, 3, BYTE, true, 4),
    (3, 3, SHORT, true, 8),
    (7, 4, HALF_FLOAT, false, 8),
    (8, 4, UNSIGNED_BYTE, true, 4),
    (5, 4, UNSIGNED_BYTE, false, 4),
    (6, 4, UNSIGNED_BYTE, true, 4),
];
/// Uploads `n` vertices, a column after another.
fn vertices(g: &Context, data: &mut &[u8], n: i32, columns: Columns) {
    unsafe {
        let buffer = g.create_buffer().unwrap();
        g.bind_buffer(ARRAY_BUFFER, Some(buffer));
        let bytes: i32 = columns.iter().map(|c| c.4).sum();
        g.buffer_data_u8_slice(ARRAY_BUFFER, take(data, (n * bytes) as usize), STATIC_DRAW);
        let mut from = 0;
        for &(slot, count, kind, unit, bytes) in columns {
            g.enable_vertex_attrib_array(slot);
            g.vertex_attrib_pointer_f32(slot, count, kind, unit, bytes, from);
            from += n * bytes;
        }
    }
}
/// Materials 0 to 5 are the champions and this many more is their loose hair.
const FIBRES: i32 = 10;
const JUNGLE: i32 = 16;
pub struct Draw {
    /// Its place in the list of scenery, if it is no figure's.
    scenery: Option<usize>,
    vao: VertexArray,
    count: i32,
    index_type: u32,
    material: i32,
    /// How many ribbons, where this is hair, and how many of them make one hair.
    strands: i32,
    lengths: i32,
}
impl Draw {
    /// Which champion this belongs to.
    fn hero(&self) -> Option<usize> {
        (self.material < 6 || self.strands > 0).then_some((self.material % FIBRES) as usize)
    }
}
pub enum Pass<'a> {
    Static,
    /// The scenery that a view has in it.
    Reflection(&'a [u8]),
    Moving(usize),
    Lit(&'a Shot, &'a [u8]),
    /// Every champion's hair.
    Hair(&'a Shot),
}
pub struct Stage {
    /// The creature on the bridge, in place of the champions.
    pub beast: Option<usize>,
    /// The joints of each champion, then of each creature, at the moment shown.
    poses: Vec<[f32; POSE]>,
    draws: Vec<Draw>,
    maps: Vec<Texture>,
    /// How many parts the scenery has.
    parts: usize,
}
fn take<'a>(data: &mut &'a [u8], n: usize) -> &'a [u8] {
    let (head, tail) = data.split_at(n);
    *data = tail;
    head
}
fn word(data: &mut &[u8]) -> i32 {
    i32::from_le_bytes(take(data, 4).try_into().unwrap())
}

pub fn bind(g: &Context, slot: u32, t: Texture) {
    unsafe {
        g.active_texture(TEXTURE0 + slot);
        g.bind_texture(TEXTURE_2D, Some(t));
    }
}
fn map(g: &Context, data: &mut &[u8], normal: bool) -> Texture {
    unsafe {
        let size = word(data) as usize;
        let len = word(data) as usize;
        let src = take(data, len);
        let (channels, format, internal) = if normal {
            (2, RG, RG8)
        } else {
            (4, RGBA, SRGB8_ALPHA8)
        };
        let mut pixels = vec![0; size * size * channels];
        let stride = size * channels;
        let block = if normal { 16 } else { 8 };
        for (i, bc) in src.chunks_exact(block).take(size * size / 16).enumerate() {
            let dst = &mut pixels[(i / (size / 4) * stride + i % (size / 4) * channels) * 4..];
            if normal {
                bcdec_rs::bc5(bc, dst, stride, false)
            } else {
                bcdec_rs::bc1(bc, dst, stride)
            }
        }
        let tex = g.create_texture().unwrap();
        bind(g, 0, tex);
        g.tex_image_2d(
            TEXTURE_2D,
            0,
            internal as i32,
            size as i32,
            size as i32,
            0,
            format,
            UNSIGNED_BYTE,
            PixelUnpackData::Slice(Some(&pixels)),
        );
        g.generate_mipmap(TEXTURE_2D);
        tex
    }
}
/// One record for each length of hair. The vertex shader makes each a ribbon of two to five rows.
fn hair(g: &Context, data: &mut &[u8], material: i32, strands: i32, lengths: i32) -> Draw {
    unsafe {
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        vertices(g, data, strands, STRAND);
        for c in STRAND {
            g.vertex_attrib_divisor(c.0, 1);
        }
        Draw {
            scenery: None,
            vao,
            count: 0,
            index_type: UNSIGNED_INT,
            material,
            strands,
            lengths,
        }
    }
}
impl Stage {
    pub fn load(g: &Context, ford: &Ford) -> Self {
        unsafe {
            let mut data = &include_bytes!("../../build/ford.bin")[..];
            let mut balls = vec![];
            let mut maps = vec![];
            let mut draws = vec![];
            while !data.is_empty() {
                let material = word(&mut data);
                let points = word(&mut data);
                let count = word(&mut data);
                let scenery = (6..FIBRES).contains(&material).then(|| {
                    balls.push(std::array::from_fn(|_| {
                        f32::from_bits(word(&mut data) as u32)
                    }));
                    balls.len() - 1
                });
                if (FIBRES..JUNGLE).contains(&material) {
                    draws.push(hair(g, &mut data, material, points, count));
                    continue;
                }
                let vao = g.create_vertex_array().unwrap();
                g.bind_vertex_array(Some(vao));
                let (index_type, width) = if points <= u16::MAX as i32 {
                    (UNSIGNED_SHORT, 2)
                } else {
                    (UNSIGNED_INT, 4)
                };
                let columns = match material {
                    JUNGLE.. => CREATURE,
                    0..6 => CHAMPION,
                    _ => SCENERY,
                };
                vertices(g, &mut data, points, columns);
                let buffer = g.create_buffer().unwrap();
                g.bind_buffer(ELEMENT_ARRAY_BUFFER, Some(buffer));
                let indices = take(&mut data, (count * width) as usize);
                g.buffer_data_u8_slice(ELEMENT_ARRAY_BUFFER, indices, STATIC_DRAW);
                draws.push(Draw {
                    scenery,
                    vao,
                    count,
                    index_type,
                    material,
                    strands: 0,
                    lengths: 1,
                });
                if scenery.is_none() {
                    for _ in 0..if material == 5 { 4 } else { 1 } {
                        maps.push(map(g, &mut data, false));
                        maps.push(map(g, &mut data, true));
                    }
                }
            }
            g.bind_vertex_array(None);
            // Group the river kit by material. Keep the original order
            // among the blended strands after all opaque surfaces.
            draws.sort_by_key(|draw| draw.material.min(FIBRES));
            ford.scenery(&balls);
            Self {
                beast: None,
                poses: vec![[0.; POSE]; HEROES + BEASTS],
                draws,
                maps,
                parts: balls.len(),
            }
        }
    }
    /// Which parts of the scenery a view has in it.
    pub fn seen(&self, ford: &Ford, view: &Lens) -> Vec<u8> {
        ford.seen(view, self.parts)
    }
    /// Everyone on the bridge moves to where they are in the last frame.
    pub fn pose(&mut self, ford: &Ford) {
        for id in self.beast.map_or(0..HEROES, |i| HEROES + i..HEROES + i + 1) {
            ford.pose(id, &mut self.poses[id]);
        }
    }
    pub fn render(&self, g: &Context, p: Program, pass: Pass) {
        unsafe {
            let loc = g.get_uniform_location(p, "material");
            let bones = g.get_uniform_location(p, "bones[0]");
            let thick = g.get_uniform_location(p, "thick");
            let mut previous = None;
            for d in &self.draws {
                let beast = (d.material >= JUNGLE).then(|| (d.material - JUNGLE) as usize);
                if beast.is_some() && beast != self.beast
                    || self.beast.is_some() && d.hero().is_some()
                {
                    continue;
                }
                if match pass {
                    Pass::Static => d.scenery.is_none(),
                    Pass::Reflection(seen) => d.scenery.is_none_or(|i| seen[i] == 0),
                    Pass::Moving(id) => {
                        if self.beast.is_some() {
                            beast.is_none() || id != 0
                        } else {
                            d.material != id as i32
                        }
                    }
                    Pass::Lit(shot, seen) => {
                        d.strands > 0
                            || d.scenery.is_some_and(|i| seen[i] == 0)
                            || d.hero().is_some_and(|id| shot.bodies >> id & 1 == 0)
                    }
                    Pass::Hair(shot) => {
                        d.strands == 0 || d.hero().is_some_and(|id| shot.hairs >> id & 1 == 0)
                    }
                } {
                    continue;
                }
                if let Some(id) = beast.map(|i| HEROES + i).or_else(|| d.hero()) {
                    g.uniform_matrix_4_f32_slice(bones.as_ref(), false, &self.poses[id]);
                }
                if previous != Some(d.material) {
                    if d.strands == 0 && !matches!(pass, Pass::Moving(_)) {
                        // The kit and the rocks share one stone.
                        let atlas = beast.map_or(d.material.min(8), |i| 9 + i as i32);
                        for i in 0..2 {
                            bind(g, i, self.maps[(atlas * 2 + i as i32) as usize]);
                        }
                    }
                    g.uniform_1_i32(loc.as_ref(), d.material);
                    previous = Some(d.material);
                }
                if d.strands > 0 {
                    g.enable(BLEND);
                    g.blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
                    g.depth_mask(false);
                }
                g.bind_vertex_array(Some(d.vao));
                if let (Pass::Hair(shot), Some(id)) = (&pass, d.hero()) {
                    let bends = if d.lengths > 1 { shot.long } else { shot.short }[id] as i32;
                    g.uniform_1_f32(
                        g.get_uniform_location(p, "segmentStep").as_ref(),
                        1. / bends as f32,
                    );
                    g.uniform_1_f32(thick.as_ref(), shot.thick[id]);
                    // Whole hairs only.
                    let n = ((d.strands / d.lengths) as f32 * shot.share[id]) as i32 * d.lengths;
                    g.draw_arrays_instanced(TRIANGLE_STRIP, 0, 2 * (bends + 1), n);
                } else {
                    // As in the game, the backs of a champion's surfaces are left out: what is hidden was cut away, so that
                    // some cloth has only its outside left.
                    let worn = matches!(pass, Pass::Lit(..)) && d.scenery.is_none();
                    if worn {
                        g.enable(CULL_FACE);
                    }
                    g.draw_elements(TRIANGLES, d.count, d.index_type, 0);
                    if worn {
                        g.disable(CULL_FACE);
                    }
                }
                if d.strands > 0 {
                    g.disable(BLEND);
                    g.depth_mask(true);
                }
            }
            g.bind_vertex_array(None);
        }
    }
}
/// The buffer that each frame's spells are written into.
pub struct Air {
    vao: VertexArray,
    buffer: Buffer,
}
impl Air {
    pub fn new(g: &Context) -> Self {
        unsafe {
            let vao = g.create_vertex_array().unwrap();
            let buffer = g.create_buffer().unwrap();
            g.bind_vertex_array(Some(vao));
            g.bind_buffer(ARRAY_BUFFER, Some(buffer));
            for (slot, n, at) in [(0, 3, 0), (1, 3, 3), (2, 2, 6), (3, 4, 8), (4, 2, 12)] {
                g.enable_vertex_attrib_array(slot);
                g.vertex_attrib_pointer_f32(slot, n, FLOAT, false, STRIDE as i32 * 4, at * 4);
            }
            g.bind_vertex_array(None);
            Self { vao, buffer }
        }
    }
    /// Draws over what is there, hidden by what stands before it. The colours carry their own cover.
    pub fn draw(&self, g: &Context, corners: &[f32]) {
        if corners.is_empty() {
            return;
        }
        unsafe {
            g.bind_buffer(ARRAY_BUFFER, Some(self.buffer));
            // The upload copies it before the next frame can reuse the allocation.
            g.buffer_data_u8_slice(ARRAY_BUFFER, bytemuck::cast_slice(corners), STREAM_DRAW);
            g.bind_vertex_array(Some(self.vao));
            g.enable(BLEND);
            g.blend_func(ONE, ONE_MINUS_SRC_ALPHA);
            g.depth_mask(false);
            g.draw_arrays(TRIANGLES, 0, (corners.len() / STRIDE) as i32);
            g.depth_mask(true);
            g.disable(BLEND);
            g.bind_vertex_array(None);
        }
    }
}
pub fn program(g: &Context, v: &str, f: &str) -> Program {
    unsafe {
        let p = g.create_program().unwrap();
        for (kind, src) in [(VERTEX_SHADER, v), (FRAGMENT_SHADER, f)] {
            let s = g.create_shader(kind).unwrap();
            g.shader_source(s, src);
            g.compile_shader(s);
            assert!(
                g.get_shader_compile_status(s),
                "{}",
                g.get_shader_info_log(s)
            );
            g.attach_shader(p, s);
            g.delete_shader(s);
        }
        g.link_program(p);
        assert!(
            g.get_program_link_status(p),
            "{}",
            g.get_program_info_log(p)
        );
        g.use_program(Some(p));
        for (i, key) in [
            "paint",
            "bumps",
            "sunDepth",
            "flux",
            "face",
            "bounce",
            "hdr",
            "depth",
            "movingDepth",
            "riverMirror",
            "bankDistance",
        ]
        .iter()
        .enumerate()
        {
            g.uniform_1_i32(g.get_uniform_location(p, key).as_ref(), i as i32);
        }
        p
    }
}
pub fn matrix(g: &Context, p: Program, key: &str, m: &Lens) {
    unsafe {
        g.uniform_matrix_4_f32_slice(g.get_uniform_location(p, key).as_ref(), false, m);
    }
}
pub enum Surface {
    Sun,
    Depth,
    Hdr,
    /// The visitor's view: floating point and four samples a pixel.
    Screen,
}
/// The multisampled buffers a picture is drawn into before it is resolved.
struct Samples {
    f: Framebuffer,
    color: Renderbuffer,
    depth: Renderbuffer,
}
pub struct Target {
    f: Framebuffer,
    samples: Option<Samples>,
    pub color: Option<Texture>,
    pub depth: Texture,
    pub normal: Option<Texture>,
    w: i32,
    h: i32,
}
impl Target {
    pub fn new(g: &Context, w: i32, h: i32, surface: Surface) -> Self {
        let sun = matches!(surface, Surface::Sun);
        unsafe {
            let f = g.create_framebuffer().unwrap();
            g.bind_framebuffer(FRAMEBUFFER, Some(f));
            let attach = |slot, format| {
                let t = g.create_texture().unwrap();
                bind(g, 0, t);
                g.tex_storage_2d(TEXTURE_2D, 1, format, w, h);
                for param in [TEXTURE_MAG_FILTER, TEXTURE_MIN_FILTER] {
                    g.tex_parameter_i32(
                        TEXTURE_2D,
                        param,
                        if sun || (slot == DEPTH_ATTACHMENT && !matches!(surface, Surface::Depth)) {
                            NEAREST
                        } else {
                            LINEAR
                        } as i32,
                    );
                }
                for param in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
                    g.tex_parameter_i32(TEXTURE_2D, param, CLAMP_TO_EDGE as i32);
                }
                g.framebuffer_texture_2d(FRAMEBUFFER, slot, TEXTURE_2D, Some(t), 0);
                t
            };
            let color = if matches!(surface, Surface::Depth) {
                g.draw_buffers(&[NONE]);
                g.read_buffer(NONE);
                None
            } else {
                Some(attach(COLOR_ATTACHMENT0, RGBA16F))
            };
            let depth = attach(DEPTH_ATTACHMENT, DEPTH_COMPONENT24);
            if matches!(surface, Surface::Depth) {
                g.tex_parameter_i32(
                    TEXTURE_2D,
                    TEXTURE_COMPARE_MODE,
                    COMPARE_REF_TO_TEXTURE as i32,
                );
            }
            let normal = sun.then(|| attach(COLOR_ATTACHMENT1, RGBA8));
            if sun {
                g.draw_buffers(&[COLOR_ATTACHMENT0, COLOR_ATTACHMENT1]);
            }
            assert_eq!(
                g.check_framebuffer_status(FRAMEBUFFER),
                FRAMEBUFFER_COMPLETE
            );
            let samples = matches!(surface, Surface::Screen).then(|| {
                let f = g.create_framebuffer().unwrap();
                g.bind_framebuffer(FRAMEBUFFER, Some(f));
                let attach = |slot, format| {
                    let b = g.create_renderbuffer().unwrap();
                    g.bind_renderbuffer(RENDERBUFFER, Some(b));
                    g.renderbuffer_storage_multisample(RENDERBUFFER, 4, format, w, h);
                    g.framebuffer_renderbuffer(FRAMEBUFFER, slot, RENDERBUFFER, Some(b));
                    b
                };
                let color = attach(COLOR_ATTACHMENT0, RGBA16F);
                let depth = attach(DEPTH_ATTACHMENT, DEPTH_COMPONENT24);
                assert_eq!(
                    g.check_framebuffer_status(FRAMEBUFFER),
                    FRAMEBUFFER_COMPLETE
                );
                Samples { f, color, depth }
            });
            Self {
                f,
                samples,
                color,
                depth,
                normal,
                w,
                h,
            }
        }
    }
    pub fn begin(&self, g: &Context) {
        unsafe {
            let f = self.samples.as_ref().map_or(self.f, |s| s.f);
            g.bind_framebuffer(FRAMEBUFFER, Some(f));
            g.viewport(0, 0, self.w, self.h);
            g.clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT);
        }
    }
    /// Averages the samples into the textures that the lens reads.
    pub fn resolve(&self, g: &Context) {
        let Some(s) = &self.samples else { return };
        unsafe {
            g.bind_framebuffer(READ_FRAMEBUFFER, Some(s.f));
            g.bind_framebuffer(DRAW_FRAMEBUFFER, Some(self.f));
            for part in [COLOR_BUFFER_BIT, DEPTH_BUFFER_BIT] {
                g.blit_framebuffer(0, 0, self.w, self.h, 0, 0, self.w, self.h, part, NEAREST);
            }
        }
    }
    /// Clears one tile of a target and draws into it. The others keep what they hold.
    pub fn tile(&self, g: &Context, i: i32, size: i32) {
        let across = self.w / size;
        let (x, y) = (i % across * size, i / across * size);
        unsafe {
            g.bind_framebuffer(FRAMEBUFFER, Some(self.f));
            g.viewport(x, y, size, size);
            g.enable(SCISSOR_TEST);
            g.scissor(x, y, size, size);
            g.clear(DEPTH_BUFFER_BIT);
            g.disable(SCISSOR_TEST);
        }
    }
    pub fn delete(self, g: &Context) {
        unsafe {
            g.delete_framebuffer(self.f);
            if let Some(s) = self.samples {
                g.delete_framebuffer(s.f);
                g.delete_renderbuffer(s.color);
                g.delete_renderbuffer(s.depth);
            }
            if let Some(t) = self.color {
                g.delete_texture(t);
            }
            g.delete_texture(self.depth);
            if let Some(t) = self.normal {
                g.delete_texture(t);
            }
        }
    }
}

/// Distance to the intersection of the rocks and the river, baked by Blood.
pub fn banks(g: &Context) {
    let pixels: &[u8; 640 * 640] = include_bytes!("../../build/bank.r8");
    unsafe {
        let tex = g.create_texture().unwrap();
        bind(g, 10, tex);
        g.tex_image_2d(
            TEXTURE_2D,
            0,
            R8 as i32,
            640,
            640,
            0,
            RED,
            UNSIGNED_BYTE,
            PixelUnpackData::Slice(Some(pixels)),
        );
        for axis in [TEXTURE_WRAP_S, TEXTURE_WRAP_T] {
            g.tex_parameter_i32(TEXTURE_2D, axis, CLAMP_TO_EDGE as i32);
        }
        g.tex_parameter_i32(TEXTURE_2D, TEXTURE_MIN_FILTER, LINEAR as i32);
    }
}
