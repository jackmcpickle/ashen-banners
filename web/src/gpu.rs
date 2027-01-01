use crate::spells::{Caster, Light, STRIDE, Spells};
use glam::{Mat4, Vec3};
use glow::*;
/// Materials 0 to 5 are the champions and this many more is their loose hair.
const FIBRES: i32 = 10;
const JUNGLE: i32 = 16;
pub const HEROES: usize = 6;
const HEAD: usize = 4;
/// The scenery is exported in world space. Enclose each draw once when it
/// arrives, before uploading it to the GPU.
fn bounds(vertices: &[u8], stride: usize) -> (Vec3, f32) {
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = -low;
    for v in vertices.chunks_exact(stride) {
        let p = Vec3::from_array(std::array::from_fn(|i| {
            f32::from_le_bytes(v[i * 4..i * 4 + 4].try_into().unwrap())
        }));
        low = low.min(p);
        high = high.max(p);
    }
    ((low + high) * 0.5, low.distance(high) * 0.5)
}

pub struct Draw {
    scenery: Option<(Vec3, f32)>,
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
pub enum Pass {
    Static,
    Reflection(Mat4),
    Moving(usize),
    Lit(Mat4),
    /// Every champion's hair, as seen from a place.
    Hair(Vec3, Mat4),
}
pub struct Stage {
    pub jungle: Option<usize>,
    pub motion: Vec<crate::motion::Motion>,
    /// The bones of each champion at the moment shown.
    pub poses: Vec<[f32; 960]>,
    /// The lantern's middle before anything moves.
    lamp: Vec3,
    /// What each champion's spell hangs on: a bone, and a place of the first pose.
    anchors: Vec<[(usize, Vec3); 4]>,
    draws: Vec<Draw>,
    maps: Vec<Texture>,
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
/// The mean place of the vertices that give light: their gloss is past 1.
fn glowing_middle(vertices: &[u8], stride: usize) -> Vec3 {
    let float = |v: &[u8], at: usize| f32::from_le_bytes(v[at..at + 4].try_into().unwrap());
    let (mut sum, mut n) = (Vec3::ZERO, 0.);
    for v in vertices.chunks_exact(stride) {
        if float(v, 52) > 1. {
            sum += Vec3::new(float(v, 0), float(v, 4), float(v, 8));
            n += 1.;
        }
    }
    sum / f32::max(n, 1.)
}
/// One record for each length of hair. The vertex shader makes each a ribbon of two to five rows.
fn hair(g: &Context, data: &mut &[u8], material: i32, strands: i32, lengths: i32) -> Draw {
    const STRIDE: i32 = 64;
    unsafe {
        let vao = g.create_vertex_array().unwrap();
        g.bind_vertex_array(Some(vao));
        let buffer = g.create_buffer().unwrap();
        g.bind_buffer(ARRAY_BUFFER, Some(buffer));
        let bytes = take(data, (strands * STRIDE) as usize);
        g.buffer_data_u8_slice(
            ARRAY_BUFFER,
            &crate::hair::scattered(bytes, (STRIDE * lengths) as usize),
            STATIC_DRAW,
        );
        for (slot, n, kind, unit, offset) in [
            (0, 3, FLOAT, false, 0),
            (1, 3, FLOAT, false, 12),
            (3, 3, FLOAT, false, 24),
            (7, 4, FLOAT, false, 36),
            (8, 4, UNSIGNED_BYTE, true, 52),
            (5, 4, UNSIGNED_BYTE, false, 56),
            (6, 4, UNSIGNED_BYTE, true, 60),
        ] {
            g.enable_vertex_attrib_array(slot);
            g.vertex_attrib_pointer_f32(slot, n, kind, unit, STRIDE, offset);
            g.vertex_attrib_divisor(slot, 1);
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
    pub fn load(g: &Context) -> Self {
        unsafe {
            let mut data = &include_bytes!("../../build/ford.bin")[..];
            let motion: Vec<_> = (0..HEROES + crate::camera::BEASTS.len())
                .map(|_| crate::motion::Motion::read(&mut data))
                .collect();
            let anchors = (0..HEROES)
                .map(|_| {
                    std::array::from_fn(|_| {
                        let bone = word(&mut data) as usize;
                        let at = std::array::from_fn(|_| f32::from_bits(word(&mut data) as u32));
                        (bone, Vec3::from_array(at))
                    })
                })
                .collect();
            let mut lamp = Vec3::ZERO;
            let mut maps = vec![];
            let mut draws = vec![];
            while !data.is_empty() {
                let material = word(&mut data);
                let vertices = word(&mut data);
                let stride = match material {
                    JUNGLE.. => 32,
                    0..6 => 64,
                    _ => 56,
                };
                let count = word(&mut data);
                let scenery = (6..FIBRES)
                    .contains(&material)
                    .then(|| bounds(&data[..(vertices * stride) as usize], stride as usize));
                if material == 5 {
                    lamp = glowing_middle(&data[..(vertices * stride) as usize], stride as usize);
                }
                if (FIBRES..JUNGLE).contains(&material) {
                    draws.push(hair(g, &mut data, material, vertices, count));
                    continue;
                }
                let vao = g.create_vertex_array().unwrap();
                g.bind_vertex_array(Some(vao));
                let (index_type, width) = if vertices <= u16::MAX as i32 {
                    (UNSIGNED_SHORT, 2)
                } else {
                    (UNSIGNED_INT, 4)
                };
                for (target, n) in [
                    (ARRAY_BUFFER, vertices * stride),
                    (ELEMENT_ARRAY_BUFFER, count * width),
                ] {
                    let buffer = g.create_buffer().unwrap();
                    g.bind_buffer(target, Some(buffer));
                    g.buffer_data_u8_slice(target, take(&mut data, n as usize), STATIC_DRAW);
                }
                let attribute = |slot, n, ty, normalized, offset| {
                    g.enable_vertex_attrib_array(slot);
                    g.vertex_attrib_pointer_f32(slot, n, ty, normalized, stride, offset);
                };
                attribute(0, 3, FLOAT, false, 0);
                if material >= JUNGLE {
                    // scene.Point stores occlusion in the fourth normal byte and UVs
                    // in the colour field. Finish, dye, gloss and glow share slot 3.
                    attribute(1, 4, BYTE, true, 12);
                    attribute(2, 2, UNSIGNED_SHORT, true, 16);
                    attribute(3, 4, UNSIGNED_BYTE, false, 20);
                } else {
                    attribute(1, 3, FLOAT, false, 12);
                    attribute(2, 2, FLOAT, false, 24);
                    attribute(3, 3, FLOAT, false, 32);
                    attribute(4, 3, FLOAT, false, 44);
                }
                if scenery.is_none() {
                    attribute(5, 4, UNSIGNED_BYTE, false, stride - 8);
                    attribute(6, 4, UNSIGNED_BYTE, true, stride - 4);
                }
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
            let poses = motion.iter().map(|m| m.sample(0.)).collect();
            Self {
                jungle: None,
                maps,
                draws,
                motion,
                poses,
                lamp,
                anchors,
            }
        }
    }
    /// Everything cast at `t` seconds into the loop, as `eye` sees it.
    pub fn spells(
        &self,
        spells: &mut Spells,
        t: f32,
        eye: Vec3,
        focus: Option<usize>,
    ) -> [Light; HEROES] {
        if self.jungle.is_some() {
            spells.corners.clear();
            return [(Vec3::ZERO, Vec3::ZERO); HEROES];
        }
        let places = std::array::from_fn::<_, HEROES, _>(|id| {
            move |t: f32| {
                self.anchors[id]
                    .map(|(bone, at)| self.motion[id].bone(t, bone).transform_point3(at))
            }
        });
        let caster = |id: usize| Caster {
            id,
            ground: crate::camera::middle(id) - Vec3::Y * 1.105,
            anchors: &places[id],
        };
        if let Some(id) = focus {
            // Keep the opposite champion's projectiles out of a close study.
            let mut lights = [(Vec3::ZERO, Vec3::ZERO); HEROES];
            lights[id] = spells.cast(&[caster(id)], t, eye)[0];
            lights
        } else {
            spells.cast(&std::array::from_fn(caster), t, eye)
        }
    }
    /// Where a champion's face is now.
    pub fn face(&self, id: usize) -> Vec3 {
        /// The same table as in lit.frag, moved forward to the bridge of the nose.
        const AT: [[f32; 3]; HEROES] = [
            [0.10, 1.765, 0.],
            [0.10, 1.760, 0.],
            [0.17, 1.800, 0.],
            [0.10, 1.795, 0.],
            [0.10, 1.765, 0.],
            [0.10, 1.782, 0.],
        ];
        self.carried(id, HEAD, Vec3::from(AT[id]))
    }
    /// Where a bone has taken a place of the first pose.
    fn carried(&self, id: usize, bone: usize, at: Vec3) -> Vec3 {
        Mat4::from_cols_slice(&self.poses[id][bone * 16..][..16]).transform_point3(at)
    }
    pub fn crown(&self, id: usize) -> Vec3 {
        self.carried(id, HEAD, Vec3::new(0., 1.8, 0.))
    }
    /// The middle of Gu Moran's lantern.
    pub fn lamp(&self) -> Vec3 {
        const LANTERN: usize = 53;
        if self.jungle.is_some() {
            return Vec3::splat(-100.);
        }
        self.carried(5, LANTERN, self.lamp)
    }
    pub fn beast_face(&self, id: usize) -> Vec3 {
        let (bone, x, y) = [
            (4, 0.98, 0.82),
            (4, 0.11, 1.76),
            (4, 0.15, 1.85),
            (4, 0.14, 1.81),
            (26, 19.26, 0.19),
        ][id];
        self.carried(HEROES + id, bone, Vec3::new(x, y, 0.))
    }
    pub fn render(&self, g: &Context, p: Program, pass: Pass) {
        unsafe {
            let loc = g.get_uniform_location(p, "material");
            let bones = g.get_uniform_location(p, "bones[0]");
            let thick = g.get_uniform_location(p, "thick");
            let mut previous = None;
            for d in &self.draws {
                let beast = (d.material >= JUNGLE).then(|| (d.material - JUNGLE) as usize);
                if beast.is_some() && beast != self.jungle
                    || self.jungle.is_some() && d.hero().is_some()
                {
                    continue;
                }
                if match pass {
                    Pass::Static => d.scenery.is_none(),
                    Pass::Reflection(vp) => d
                        .scenery
                        .is_none_or(|(at, r)| !crate::camera::in_view(vp, at, r)),
                    Pass::Moving(id) => {
                        if self.jungle.is_some() {
                            beast.is_none() || id != 0
                        } else {
                            d.material != id as i32
                        }
                    }
                    Pass::Lit(vp) => {
                        d.strands > 0
                            || d.scenery
                                .is_some_and(|(at, r)| !crate::camera::in_view(vp, at, r))
                            || d.hero().is_some_and(|id| {
                                !crate::camera::in_view(
                                    vp,
                                    crate::camera::middle(id),
                                    crate::camera::BODY_RADIUS[id],
                                )
                            })
                    }
                    Pass::Hair(_, vp) => {
                        d.strands == 0
                            || d.hero().is_some_and(|id| {
                                !crate::camera::in_view(
                                    vp,
                                    self.crown(id),
                                    crate::camera::HAIR_RADIUS[id],
                                )
                            })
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
                if let (Pass::Hair(eye, _), Some(id)) = (&pass, d.hero()) {
                    let distance = eye.distance(self.crown(id));
                    let share = crate::hair::share(distance);
                    let segments = crate::hair::segments(distance, d.lengths);
                    g.uniform_1_f32(
                        g.get_uniform_location(p, "segmentStep").as_ref(),
                        1. / segments as f32,
                    );
                    g.uniform_1_f32(thick.as_ref(), share.powf(-0.6));
                    // Whole hairs only.
                    let n = ((d.strands / d.lengths) as f32 * share) as i32 * d.lengths;
                    g.draw_arrays_instanced(TRIANGLE_STRIP, 0, 2 * (segments + 1), n);
                } else {
                    // As in the game, the backs of a champion's surfaces are left out: what is hidden was cut away, so that
                    // some cloth has only its outside left.
                    let worn = matches!(pass, Pass::Lit(_)) && d.scenery.is_none();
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
            // WebAssembly is little endian. The f32 slice has no padding and the upload
            // copies it before the next frame can reuse the allocation.
            let bytes = std::slice::from_raw_parts(
                corners.as_ptr().cast::<u8>(),
                std::mem::size_of_val(corners),
            );
            g.buffer_data_u8_slice(ARRAY_BUFFER, bytes, STREAM_DRAW);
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
pub fn matrix(g: &Context, p: Program, key: &str, m: Mat4) {
    unsafe {
        g.uniform_matrix_4_f32_slice(
            g.get_uniform_location(p, key).as_ref(),
            false,
            &m.to_cols_array(),
        );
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
