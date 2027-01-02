//! The structs of `game/native/host.h`, byte for byte.
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Inst {
    pub rows: [[f32; 4]; 3],
    pub color: [f32; 4],
    pub misc: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
/// Passes: 0 solid, 1 water, 2 effects, 3 solid and fading, 4 bodies, 5 bodies fading.
pub struct Run {
    pub mesh: u32,
    pub level: u32,
    pub pass: u32,
    pub first: u32,
    pub count: u32,
    pub from: u32,
    pub take: u32,
    pub person: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Bone {
    pub rows: [[f32; 4]; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Body {
    pub color: [f32; 4],
    pub misc: [f32; 4],
    pub bone: u32,
    pub bones: u32,
    pub spare: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub view_proj: [f32; 16],
    pub light_vp: [f32; 16],
    pub light_far: [f32; 16],
    pub eye: [f32; 4],
    pub sun: [[f32; 4]; 5], // direction, colour, sky, ground, fog
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub fwd: [f32; 4], // w: how much fog of war there is
    pub screen: [f32; 4],
    pub weather: [f32; 4],
    pub lamps: [[f32; 32]; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
pub struct Input {
    pub dt: f64,
    pub down: u64,
    pub pressed: u64,
    pub typed: u64,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub wheel: f32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub width: f32,
    pub height: f32,
    pub quit: u32,
    pub full: u32,
    pub pad: u32,
}

pub const MESH_VERT: usize = 40;
pub const MODEL_VERT: usize = 32;
const _: () = assert!(size_of::<Inst>() == 80 && size_of::<Run>() == 32 && size_of::<Bone>() == 48);
const _: () = assert!(size_of::<Body>() == 48 && size_of::<Globals>() == 1392 && size_of::<Input>() == 72);

pub const PAINTED: usize = 0;
pub const TILTED: usize = 1;
