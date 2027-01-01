//! Leaving out what a view can't see: `game/native/common.h` in Rust.
use crate::abi::*;

#[derive(Clone, Copy)]
pub struct Ball {
    at: [f32; 3],
    pub r: f32,
}

/// A run of a mesh's index list.
#[derive(Clone, Copy)]
pub struct Piece {
    pub ball: Ball,
    pub first: u32,
    pub count: u32,
}

const MOST_PIECES: usize = 256;
const SMALL_CASTER: f32 = 0.75;
/// Anything fainter only casts its shadow.
pub const FAINT: f32 = 0.04;

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Near,
    Far,
    Camera,
}

fn at(v: &[u8], size: usize, i: u32) -> [f32; 3] {
    let k = i as usize * size;
    [0, 4, 8].map(|o| f32::from_le_bytes(v[k + o..k + o + 4].try_into().unwrap()))
}

fn ball(v: &[u8], size: usize, ix: &[u32]) -> Ball {
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for &i in ix {
        let p = at(v, size, i);
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    let wide: f32 = (0..3).map(|k| (hi[k] - lo[k]).powi(2)).sum();
    Ball { at: [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.), r: wide.sqrt() / 2. }
}

/// Splits a big mesh, such as the ground, by where its triangles lie, putting `ix` in the new order.
pub fn pieces(v: &[u8], size: usize, ix: &mut Vec<u32>) -> Vec<Piece> {
    let all = ball(v, size, ix);
    let mut across = 1;
    while ix.len() > 30000 && all.r > 20. && (across + 1) * (across + 1) <= MOST_PIECES {
        across += 1;
    }
    if across == 1 {
        return vec![Piece { ball: all, first: 0, count: ix.len() as u32 }];
    }
    let mut cells = vec![vec![]; across * across];
    for t in ix.as_chunks::<3>().0 {
        let p = at(v, size, t[0]);
        let cell = |k: usize| (((p[k] - all.at[k]) / (2. * all.r) + 0.5).clamp(0., 0.9999) * across as f32) as usize;
        cells[cell(2) * across + cell(0)].extend(t);
    }
    ix.clear();
    let mut out = vec![];
    for c in cells.iter().filter(|c| !c.is_empty()) {
        out.push(Piece { ball: ball(v, size, c), first: ix.len() as u32, count: c.len() as u32 });
        ix.extend(c);
    }
    out
}

/// The ball as an instance places it, with room for swaying in the wind.
pub fn placed(b: Ball, rows: &[[f32; 4]; 3]) -> Ball {
    let most = (0..3).map(|k| rows.iter().map(|r| r[k] * r[k]).sum::<f32>()).fold(0., f32::max);
    Ball { at: rows.map(|r| r[0] * b.at[0] + r[1] * b.at[1] + r[2] * b.at[2] + r[3]), r: b.r * most.sqrt() + 0.2 }
}

pub struct Eyes {
    sides: [[[f32; 4]; 4]; 3],
    eye: [f32; 3],
    tall: f32,
}

fn sides(m: &[f32; 16]) -> [[f32; 4]; 4] {
    std::array::from_fn(|k| {
        let sign = if k % 2 == 1 { -1. } else { 1. };
        let p: [f32; 4] = std::array::from_fn(|c| m[c * 4 + 3] + sign * m[c * 4 + k / 2]);
        let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt().max(1e-9);
        p.map(|x| x / l)
    })
}

impl Eyes {
    pub fn new(g: &Globals) -> Self {
        let eye = [g.eye[0], g.eye[1], g.eye[2]];
        Self { sides: [sides(&g.light_vp), sides(&g.light_far), sides(&g.view_proj)], eye, tall: g.up[3] }
    }
    pub fn in_view(&self, view: View, b: Ball) -> bool {
        self.sides[view as usize].iter().all(|s| s[0] * b.at[0] + s[1] * b.at[1] + s[2] * b.at[2] + s[3] >= -b.r)
    }
    /// Small casters stay out of the wide shadow map.
    pub fn seen(&self, view: View, b: Ball) -> bool {
        !(view == View::Far && b.r < SMALL_CASTER) && self.in_view(view, b)
    }
    /// The level of detail that a view needs for a body. Shadows make do with one less, and the wide map with the
    /// coarsest.
    pub fn level(&self, view: View, ball: Ball, until: &[f32], b: &Body, t: &Bone) -> Option<usize> {
        let mut at = placed(ball, &t.rows);
        let size = at.r;
        // A bent body reaches out of the ball round its first pose.
        if b.bones > 1 {
            at.r *= 1.5;
        }
        let levels = until.len();
        if levels == 0 || !self.seen(view, at) {
            return None;
        }
        let far: f32 = (0..3).map(|k| (at.at[k] - self.eye[k]).powi(2)).sum();
        let share = size / (far.sqrt().max(0.1) * self.tall);
        let less = usize::from(view == View::Near);
        let mut k = if view == View::Far { levels - 1 } else { less };
        for (j, &until) in until[..levels - 1].iter().enumerate() {
            if share >= until {
                break;
            }
            k = k.max(j + 1 + less);
        }
        Some(k.min(levels - 1))
    }
}

/// The most pixels the scene is drawn with, a step at a time; anything larger is scaled up. The HUD is always
/// drawn at full size.
const MOST_PIXELS: [f64; 5] = [4.2e6, 3.4e6, 2.7e6, 2.1e6, 1.6e6];

/// A page can't ask how long the GPU took, so this goes by frames that came late.
pub struct Pace {
    step: usize,
    frames: u32,
    late: u32,
    calm: u32,
    patience: u32,
}

impl Pace {
    pub fn new() -> Self {
        Self { step: 2, frames: 0, late: 0, calm: 0, patience: 6 }
    }
    pub fn pixels(&self) -> f64 {
        MOST_PIXELS[self.step]
    }
    /// Steps down after a second and a half with many late frames, and up again only after a long calm.
    pub fn keep(&mut self, ms: f64) {
        self.frames += 1;
        self.late += u32::from(ms > 20.);
        if self.frames < 90 {
            return;
        }
        if self.late > 30 {
            self.step = (self.step + 1).min(MOST_PIXELS.len() - 1);
            self.patience = (self.patience * 2).min(100);
            self.calm = 0;
        } else if self.late > 2 {
            self.calm = 0;
        } else if self.step > 0 {
            self.calm += 1;
            if self.calm >= self.patience {
                self.step -= 1;
                self.calm = 0;
            }
        }
        self.frames = 0;
        self.late = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: [[f32; 4]; 3] = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.]];

    fn eyes() -> Eyes {
        let mut g: Globals = bytemuck::Zeroable::zeroed();
        // Everything within 10 metres of the middle.
        for m in [&mut g.view_proj, &mut g.light_vp, &mut g.light_far] {
            (m[0], m[5], m[10], m[15]) = (0.1, 0.1, 0.1, 1.);
        }
        g.up[3] = 0.5;
        Eyes::new(&g)
    }

    #[test]
    fn a_view_keeps_what_reaches_into_it() {
        let e = eyes();
        assert!(e.seen(View::Camera, Ball { at: [10.9, 0., 0.], r: 1. }));
        assert!(!e.seen(View::Camera, Ball { at: [11.1, 0., 0.], r: 1. }));
        assert!(!e.seen(View::Far, Ball { at: [0.; 3], r: 0.5 }));
    }

    #[test]
    fn far_bodies_get_coarser_levels() {
        let e = eyes();
        let body = Body { bones: 1, ..bytemuck::Zeroable::zeroed() };
        let level = |view, x: f32| {
            let mut rows = HERE;
            rows[0][3] = x;
            e.level(view, Ball { at: [0.; 3], r: 0.8 }, &[1., 0.3, 0.], &body, &Bone { rows })
        };
        assert_eq!(level(View::Camera, 1.), Some(0));
        assert_eq!(level(View::Camera, 4.), Some(1));
        assert_eq!(level(View::Camera, 9.), Some(2));
        assert_eq!(level(View::Near, 1.), Some(1));
        assert_eq!(level(View::Far, 1.), Some(2));
        assert_eq!(level(View::Camera, 40.), None);
    }

    #[test]
    fn splitting_a_mesh_keeps_every_triangle() {
        let (mut v, mut ix) = (vec![], vec![]);
        for k in 0..12000u32 {
            for c in 0..3 {
                let p = [(k % 120) as f32 + c as f32 * 0.1, 0., (k / 120) as f32];
                v.extend(p.iter().flat_map(|x| x.to_le_bytes()));
                ix.push(k * 3 + c);
            }
        }
        let mut split = ix.clone();
        let parts = pieces(&v, 12, &mut split);
        assert!(parts.len() > 50 && parts.len() <= MOST_PIECES);
        assert_eq!(parts.iter().map(|p| p.count as usize).sum::<usize>(), ix.len());
        split.sort();
        assert_eq!(split, ix);
    }

    #[test]
    fn late_frames_draw_fewer_pixels_until_it_is_calm() {
        let mut p = Pace::new();
        (0..90).for_each(|_| p.keep(33.));
        assert_eq!(p.step, 3);
        (0..90 * 12).for_each(|_| p.keep(16.7));
        assert_eq!(p.step, 2);
    }
}
