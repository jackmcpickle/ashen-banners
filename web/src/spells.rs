//! What the champions cast at the height of their loops, after their action sheets. Every shape follows from the
//! second of the loop and where the weapon is, so a stopped moment always looks the same.
use glam::Vec3;
use std::f32::consts::{PI, TAU};

/// Floats for each corner: place, normal or way, two coordinates, colour with opacity, kind and seed.
pub const STRIDE: usize = 14;
/// The kinds of surface that spells.frag draws.
#[derive(Clone, Copy)]
enum Kind {
    Spark = 0,
    Flame,
    Water,
    Bolt,
    Feather,
    Crystal,
    Storm,
    Pyre,
    Ghost,
    Quill,
}

/// Where a champion stands and what their spell hangs on.
pub struct Caster<'a> {
    pub id: usize,
    /// The middle of the feet.
    pub ground: Vec3,
    /// Where the four places are at a second of the loop.
    pub anchors: &'a dyn Fn(f32) -> [Vec3; 4],
}
/// The light of a spell: where it is, and its colour times its strength.
pub type Light = (Vec3, Vec3);

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
/// Chance in 0 to 1, always the same for the same numbers.
fn chance(n: u32, salt: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b) ^ 0x2545_f491;
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    ((x ^ (x >> 15)) >> 8) as f32 / 16_777_216.
}
/// Halfway between two blades where they pass closest.
fn crossing(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> Vec3 {
    let (u, v, w) = (b - a, d - c, a - c);
    let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
    let det = (uu * vv - uv * uv).max(1e-6);
    let s = ((uv * v.dot(w) - vv * u.dot(w)) / det).clamp(0., 1.);
    let t = ((uu * v.dot(w) - uv * u.dot(w)) / det).clamp(0., 1.);
    (a + u * s + c + v * t) * 0.5
}
/// The height of the paving.
fn deck(x: f32) -> f32 {
    0.06 + 0.51 * (1. + (x * PI / 10.6).cos())
}

pub struct Spells {
    pub corners: Vec<f32>,
    eye: Vec3,
}
impl Spells {
    /// All that is in the air at `t` seconds into the loop, seen from `eye`, and the light of each spell.
    pub fn cast(casters: &[Caster], t: f32, eye: Vec3) -> (Self, Vec<Light>) {
        let mut s = Self {
            corners: vec![],
            eye,
        };
        let lights = casters
            .iter()
            .map(|c| match c.id {
                0 => s.nine_bends(c, t),
                1 => s.thousand_feathers(c, t),
                2 => s.stonehide(c, t),
                3 => s.static_field(c, t),
                4 => s.fan_of_quills(c, t),
                _ => s.grave_lantern(c, t),
            })
            .collect();
        (s, lights)
    }
    fn corner(&mut self, p: Vec3, n: Vec3, uv: [f32; 2], c: [f32; 4], kind: Kind, seed: f32) {
        self.corners.extend(p.to_array());
        self.corners.extend(n.to_array());
        self.corners.extend(uv);
        self.corners.extend(c);
        self.corners.extend([kind as i32 as f32, seed]);
    }
    fn quad(
        &mut self,
        p: [Vec3; 4],
        n: Vec3,
        uv: [[f32; 2]; 4],
        c: [f32; 4],
        kind: Kind,
        seed: f32,
    ) {
        for i in [0, 1, 2, 2, 1, 3] {
            self.corner(p[i], n, uv[i], c, kind, seed);
        }
    }
    /// A round glow, or a streak when `way` has length.
    fn spark(&mut self, p: Vec3, way: Vec3, size: f32, c: [f32; 4], kind: Kind, seed: f32) {
        let look = (self.eye - p).normalize_or(Vec3::Z);
        let along = if way.length() > 1e-5 {
            way
        } else {
            Vec3::Y.cross(look).normalize_or(Vec3::X) * size
        };
        let side = along.cross(look).normalize_or(Vec3::Y) * size;
        self.quad(
            [
                p - along - side,
                p - along + side,
                p + along - side,
                p + along + side,
            ],
            look,
            [[-1., -1.], [-1., 1.], [1., -1.], [1., 1.]],
            c,
            kind,
            seed,
        );
    }
    /// A band through places with a half width and an opacity each, turned to the eye.
    fn ribbon(&mut self, path: &[(Vec3, f32, f32)], long: f32, c: [f32; 3], kind: Kind, seed: f32) {
        let n = path.len();
        let edge = |i: usize| {
            let way = path[(i + 1).min(n - 1)].0 - path[i.saturating_sub(1)].0;
            let side = way.cross(self.eye - path[i].0).normalize_or(Vec3::Y) * path[i].1;
            (
                path[i].0 - side,
                path[i].0 + side,
                way.normalize_or(Vec3::X),
            )
        };
        let edges: Vec<_> = (0..n).map(edge).collect();
        for i in 1..n {
            let (a, b) = (i - 1, i);
            let u = |i: usize| i as f32 / (n - 1) as f32 * long;
            let point = |s: &mut Self, i: usize, top: bool| {
                let (lo, hi, way) = edges[i];
                let v = if top { 1. } else { -1. };
                s.corner(
                    if top { hi } else { lo },
                    way,
                    [u(i), v],
                    [c[0], c[1], c[2], path[i].2],
                    kind,
                    seed,
                );
            };
            for (i, top) in [
                (a, false),
                (a, true),
                (b, false),
                (b, false),
                (a, true),
                (b, true),
            ] {
                point(self, i, top);
            }
        }
    }
    /// A disc that lies on the arch of the bridge.
    fn disc(&mut self, at: Vec3, r: f32, show: f32, kind: Kind, seed: f32) {
        const ROUND: usize = 40;
        let place = |ring: usize, i: usize| {
            let (sin, cos) = (i as f32 / ROUND as f32 * TAU).sin_cos();
            let k = ring as f32 / 4.;
            let (x, z) = (at.x + cos * k * r, at.z + sin * k * r);
            (Vec3::new(x, deck(x) + 0.012, z), [cos * k, sin * k])
        };
        for ring in 0..4 {
            for i in 0..ROUND {
                let q = [
                    place(ring, i),
                    place(ring, i + 1),
                    place(ring + 1, i),
                    place(ring + 1, i + 1),
                ];
                self.quad(
                    q.map(|q| q.0),
                    Vec3::Y,
                    q.map(|q| q.1),
                    [1., 1., 1., show],
                    kind,
                    seed,
                );
            }
        }
    }
    /// A feather that lies along `way` and shows its flat side to `face`.
    fn feather(
        &mut self,
        p: Vec3,
        way: Vec3,
        face: Vec3,
        [size, slim]: [f32; 2],
        c: [f32; 4],
        seed: f32,
    ) {
        let along = way.normalize_or(Vec3::X);
        let side = along.cross(face).normalize_or(Vec3::Y);
        let up = side.cross(along);
        // Bowed, in four pieces.
        let place = |i: usize, v: f32| {
            let u = i as f32 / 4.;
            p + along * size * (u - 0.5) * 2.
                + side * v * size * slim
                + up * size * 0.22 * (1. - (2. * u - 1.).powi(2))
                - up * v * v * size * 0.05
        };
        for i in 0..4 {
            let (a, b) = (i as f32 / 4., (i + 1) as f32 / 4.);
            self.quad(
                [
                    place(i, -1.),
                    place(i, 1.),
                    place(i + 1, -1.),
                    place(i + 1, 1.),
                ],
                up,
                [[a, -1.], [a, 1.], [b, -1.], [b, 1.]],
                c,
                Kind::Feather,
                seed,
            );
        }
    }
    /// A jagged line of light from `a` to `b` that leaps to a new shape several times a second.
    fn bolt(&mut self, a: Vec3, b: Vec3, wide: f32, c: [f32; 3], show: f32, seed: u32) {
        let n = 26;
        let way = b - a;
        let side = way.cross(Vec3::new(0.3, 1., 0.2)).normalize_or(Vec3::X);
        let up = side.cross(way).normalize_or(Vec3::Y);
        let path: Vec<_> = (0..=n)
            .map(|i| {
                let u = i as f32 / n as f32;
                let loose = way.length() * 0.085 * (u * PI).sin().max(0.).powf(0.6);
                // Long bends with a fine tremor on them.
                let bend = |salt| {
                    let (k, f) = (i / 5, (i % 5) as f32 / 5.);
                    let at = |k| chance(seed * 31 + k, salt);
                    at(k) + (at(k + 1) - at(k)) * f - 0.5
                };
                let jump = |salt| {
                    (bend(salt) * 1.7 + (chance(seed * 57 + i, salt + 40) - 0.5) * 0.75) * loose
                };
                let p = a + way * u + side * (jump(1) + 0.5 * jump(3)) + up * jump(2);
                (p, wide * 0.80 * (1. - 0.55 * u), show)
            })
            .collect();
        self.ribbon(&path, 1., c, Kind::Bolt, seed as f32);
        // A shorter fork leaves it partway.
        if way.length() > 0.5 && seed.is_multiple_of(2) {
            let k = 9 + (chance(seed, 9) * 9.) as usize;
            let from = path[k].0;
            let to = from
                + way * 0.28
                + (side * (chance(seed, 5) - 0.5) + up * (chance(seed, 6) - 0.5))
                    * way.length()
                    * 0.7;
            self.bolt(from, to, wide * 0.55, c, show * 0.8, seed * 7 + 1);
        }
    }
    fn crystal(&mut self, p: Vec3, axis: Vec3, long: f32, turn: f32, show: f32, seed: u32) {
        let side = axis.cross(Vec3::new(0.2, 0.1, 1.)).normalize_or(Vec3::X);
        let up = side.cross(axis);
        // Six uneven sides between two points, cut off askew.
        let ring = |k: usize, i: usize| {
            let a = turn + (i % 6) as f32 / 6. * TAU + 0.35 * chance(seed * 13 + (i % 6) as u32, 4);
            let r = long
                * [0.36, 0.46, 0.33][k]
                * (0.80 + 0.4 * chance(seed * 13 + (i % 6) as u32, k as u32 + 11));
            let h = long * [-0.42, 0.05, 0.52][k]
                + long * 0.16 * (chance(seed + (i % 6) as u32, k as u32 + 21) - 0.5);
            p + axis * h + (side * a.cos() + up * a.sin()) * r
        };
        let (foot, head) = (p - axis * long * 0.92, p + axis * long);
        // `whole` when all three sides are edges. Otherwise the one across from `a` lies within a facet.
        let mut face = |a: Vec3, b: Vec3, c: Vec3, whole: f32| {
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let n = if n.dot((a + b + c) / 3. - p) < 0. {
                -n
            } else {
                n
            };
            for (q, uv) in [(a, [1., 0.]), (b, [0., 1.]), (c, [0., 0.])] {
                self.corner(q, n, uv, [whole, 0., 0., show], Kind::Crystal, seed as f32);
            }
        };
        for i in 0..6 {
            face(foot, ring(0, i), ring(0, i + 1), 1.);
            face(ring(2, i), head, ring(2, i + 1), 1.);
            for k in 0..2 {
                face(ring(k, i), ring(k + 1, i), ring(k, i + 1), 0.);
                face(ring(k + 1, i + 1), ring(k, i + 1), ring(k + 1, i), 0.);
            }
        }
    }
    /// The path of a blade's point over the last third of a second.
    fn trail(&mut self, c: &Caster, which: usize, t: f32, wide: f32, colour: [f32; 3], kind: Kind) {
        const N: usize = 18;
        let points: Vec<Vec3> = (0..N)
            .map(|i| (c.anchors)((t - 0.36 * (1. - i as f32 / (N - 1) as f32)).max(0.))[which])
            .collect();
        let far: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
        let show = smooth(0.12, 0.7, far);
        if show > 0.01 {
            let path: Vec<_> = points
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let u = i as f32 / (N - 1) as f32;
                    (*p, wide * u.powf(0.7), show * u)
                })
                .collect();
            self.ribbon(&path, 2., colour, kind, which as f32);
        }
    }

    /// Wei Shan: three bends of the river wind about him while he raises and swings the glaive.
    fn nine_bends(&mut self, c: &Caster, t: f32) -> Light {
        let show = smooth(0.7, 1.7, t) * (1. - smooth(3.7, 4.7, t));
        self.trail(c, 0, t, 0.10, [0.30, 0.86, 1.], Kind::Water);
        if show > 0.01 {
            for k in 0..3 {
                let f = k as f32;
                let head = t * 2.3 + f * TAU / 3.;
                let path: Vec<_> = (0..46)
                    .map(|i| {
                        let u = i as f32 / 45.;
                        let a = head - u * 4.4;
                        let r = 1.02 + 0.13 * (a * 2. + f).sin() + 0.10 * f - 0.25 * (1. - show);
                        let high = 0.30 + 0.62 * f + 0.34 * (a + f * 2.).sin() * show + 0.16 * u;
                        let wide = (0.030 + 0.105 * (u * PI).sin())
                            * (0.75 + 0.35 * (u * 13. + t * 5.).sin());
                        (
                            c.ground + Vec3::new(a.cos() * r, high, a.sin() * r),
                            wide,
                            show * smooth(0., 0.05, u) * (1. - smooth(0.75, 1., u)),
                        )
                    })
                    .collect();
                self.ribbon(&path, 7., [0.16, 0.66, 0.94], Kind::Water, f);
                for i in 0..16 {
                    let n = k * 100 + i;
                    let life = (t * 0.9 + chance(n, 1)).fract();
                    let a = head - 4.4 * chance(n, 2) * life - 0.2;
                    let r = 1.06 + 0.10 * f + 0.45 * life * chance(n, 3);
                    let high = 0.34 + 0.62 * f + 0.34 * (a + f * 2.).sin() + 0.35 * life
                        - 0.7 * life * life;
                    self.spark(
                        c.ground + Vec3::new(a.cos() * r, high, a.sin() * r),
                        Vec3::ZERO,
                        0.006 + 0.012 * chance(n, 4),
                        [0.75, 0.95, 1., show * (1. - life)],
                        Kind::Spark,
                        1.,
                    );
                }
            }
        }
        (c.ground + Vec3::Y * 0.9, Vec3::new(0.10, 0.42, 0.62) * show)
    }
    /// Luo Qing: feathers burst from her crossed blades, crimson and white, with embers where the points have been.
    fn thousand_feathers(&mut self, c: &Caster, t: f32) -> Light {
        let show = smooth(2.0, 2.35, t) * (1. - smooth(3.8, 4.25, t));
        for i in 0..2 {
            self.trail(c, i, t, 0.055, [1., 0.33, 0.05], Kind::Flame);
        }
        let [a, b, guard_a, guard_b] = (c.anchors)(t);
        let ahead = if c.id.is_multiple_of(2) {
            Vec3::Z
        } else {
            -Vec3::Z
        };
        let middle = crossing(guard_a, a, guard_b, b);
        if show > 0.01 {
            for n in 0..190 {
                let pace = 0.75 + 0.6 * chance(n, 1);
                let turns = (t - 2.05) * pace + chance(n, 2);
                let life = turns.fract();
                // One that would have left before the blades crossed isn't there.
                if turns.floor() < 0. || (t - life / pace) < 2.0 {
                    continue;
                }
                // Out to both sides like wings, and never across her face.
                let left = chance(n, 9) < 0.5;
                let rise = (chance(n, 3) - 0.42) * 1.9;
                let angle = if left { PI - rise } else { rise };
                let way = (Vec3::X * angle.cos()
                    + Vec3::Y * angle.sin() * 0.72
                    + ahead * (0.05 + 0.30 * chance(n, 4)))
                .normalize();
                let far = 0.30 + 1.35 * (1. - (1. - life).powi(3));
                let p = middle + way * far - Vec3::Y * 0.30 * life * life;
                let fade = show * smooth(0., 0.06, life) * (1. - smooth(0.6, 1., life));
                if n % 4 == 0 {
                    let tone = 0.80 + 0.2 * chance(n, 6);
                    let spin = Vec3::new(chance(n, 7) - 0.5, 0.4, chance(n, 8) - 0.5);
                    self.feather(
                        p,
                        way + spin * life * 0.5,
                        (self.eye - p).normalize_or(Vec3::Y) + spin,
                        [0.085 + 0.055 * chance(n, 5), 0.17],
                        [tone, tone * 0.95, tone * 0.87, fade],
                        n as f32,
                    );
                } else {
                    self.feather(
                        p,
                        way,
                        (self.eye - p).normalize_or(Vec3::Y),
                        [0.070 + 0.060 * chance(n, 5), 0.125],
                        [1.5, 0.05, 0.045, fade],
                        n as f32,
                    );
                    self.spark(
                        p - way * 0.12,
                        way * (0.15 * (1. - life)),
                        0.008,
                        [1., 0.10, 0.05, fade * 0.8],
                        Kind::Spark,
                        0.,
                    );
                }
            }
            for (from, to) in [(a, guard_a), (b, guard_b)] {
                let edge: Vec<_> = (0..9)
                    .map(|i| {
                        // Brightest at the point, and gone before the guard.
                        let u = i as f32 / 8.;
                        (from.lerp(to, u), 0.030, show * 0.8 * (1. - u))
                    })
                    .collect();
                self.ribbon(&edge, 1.5, [1., 0.22, 0.12], Kind::Flame, 3.);
            }
        }
        (middle + ahead * 0.25, Vec3::new(0.34, 0.07, 0.035) * show)
    }
    /// Bao Tie: slabs of amber rise out of the bridge and turn slowly round him.
    fn stonehide(&mut self, c: &Caster, t: f32) -> Light {
        let show = smooth(1.2, 2.3, t) * (1. - smooth(4.0, 5.0, t));
        if show > 0.01 {
            let mut all: Vec<(f32, Vec3, Vec3, f32, f32, f32, u32)> = (0..34)
                .map(|n| {
                    let big = n < 11;
                    let a = n as f32 * 2.39996 + t * if big { 0.32 } else { 0.55 };
                    let high = if big {
                        [0.55, 1.30, 0.85, 1.95, 1.10, 0.45][n as usize % 6] + 0.1 * chance(n, 2)
                    } else {
                        0.15 + 2.35 * chance(n, 1)
                    };
                    let bulge = (1. - ((high - 1.15) / 1.75).powi(2)).max(0.2).sqrt();
                    let r = (1.22 + 0.22 * chance(n, 3)) * bulge;
                    let rise = smooth(0., 1., show * 1.5 - 0.5 * chance(n, 4));
                    let p = c.ground
                        + Vec3::new(
                            a.cos() * r,
                            high * rise - 0.5 * (1. - rise) + 0.03 * (t * 2. + n as f32).sin(),
                            a.sin() * r,
                        );
                    let lean = Vec3::new(chance(n, 5) - 0.5, 1.6, chance(n, 6) - 0.5).normalize();
                    let long = if big {
                        0.27 + 0.15 * chance(n, 7)
                    } else {
                        0.035 + 0.05 * chance(n, 7)
                    };
                    (
                        p.distance(self.eye),
                        p,
                        lean,
                        long * rise,
                        n as f32 + t * 0.2,
                        rise,
                        n,
                    )
                })
                .collect();
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, p, lean, long, turn, rise, n) in all {
                self.crystal(p, lean, long, turn, rise, n + 1);
            }
            for n in 0..40 {
                let life = (t * 0.45 + chance(n, 31)).fract();
                let a = chance(n, 32) * TAU + life;
                let r = 0.8 + 0.7 * chance(n, 33);
                self.spark(
                    c.ground + Vec3::new(a.cos() * r, life * 2.2, a.sin() * r),
                    Vec3::ZERO,
                    0.007 + 0.006 * chance(n, 34),
                    [1., 0.55, 0.12, show * (life * PI).sin()],
                    Kind::Spark,
                    0.,
                );
            }
        }
        (
            c.ground + Vec3::Y * 1.1,
            Vec3::new(0.50, 0.25, 0.045) * show,
        )
    }
    /// Shen Yu: a ringed field on the stone, and lightning that runs down the staff and out across it.
    fn static_field(&mut self, c: &Caster, t: f32) -> Light {
        let show = smooth(1.9, 2.4, t) * (1. - smooth(3.9, 4.4, t));
        if show <= 0.01 {
            return (c.ground, Vec3::ZERO);
        }
        let [bell, foot, ..] = (c.anchors)(t);
        let foot = Vec3::new(foot.x, deck(foot.x), foot.z);
        self.disc(foot, 1.55 * smooth(1.9, 2.5, t), show, Kind::Storm, 0.);
        let leap = (t * 15.) as u32;
        let violet = [0.45, 0.22, 1.];
        self.bolt(bell, foot, 0.035, violet, show, leap * 3 + 2);
        self.bolt(
            bell,
            foot,
            0.022,
            [0.55, 0.45, 1.],
            show * 0.8,
            leap * 5 + 1,
        );
        for n in 0..9 {
            let seed = leap.wrapping_add(n * 5) / 2 * 17 + n;
            let a = n as f32 / 9. * TAU + chance(seed, 1) * 0.6;
            let r = 0.75 + 0.80 * chance(seed, 2);
            let x = foot.x + a.cos() * r;
            let end = Vec3::new(x, deck(x) + 0.02, foot.z + a.sin() * r);
            // Every third one arcs up through the air instead.
            let from = if n % 3 == 0 {
                foot.lerp(bell, 0.45 + 0.5 * chance(seed, 3))
            } else {
                foot + Vec3::Y * 0.03
            };
            self.bolt(
                from,
                end,
                0.022,
                violet,
                show * (0.5 + 0.5 * chance(seed, 4)),
                seed,
            );
        }
        for p in [bell, foot + Vec3::Y * 0.05] {
            self.spark(
                p,
                Vec3::ZERO,
                0.30,
                [0.40, 0.22, 1., show * 0.55],
                Kind::Spark,
                0.,
            );
        }
        let flash = 0.65 + 0.5 * chance(leap, 8);
        (
            foot.lerp(bell, 0.35),
            Vec3::new(0.24, 0.14, 0.72) * show * flash,
        )
    }
    /// Han Lian: her one arrow is seven, drawn in green light. She looses them at 3.7 seconds. White feathers circle her.
    fn fan_of_quills(&mut self, c: &Caster, t: f32) -> Light {
        const LOOSE: f32 = 3.70;
        let drawn = smooth(1.75, 2.35, t);
        // The arrow leaves the string as it is loosed, so hold on to where it was.
        let [nock, point, ..] = (c.anchors)(t.min(LOOSE - 0.03));
        let gone = (t - LOOSE).max(0.);
        let show = drawn * (1. - smooth(0.10, 0.42, gone));
        let way = (point - nock).normalize_or(Vec3::X);
        let side = way.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = side.cross(way);
        if show > 0.01 {
            for n in 0..7 {
                let k = n as f32 - 3.;
                let spread = k * 0.085 * drawn;
                let d = (way + up * spread + side * spread * 0.45).normalize();
                let long = 0.78 + 0.10 * (3. - k.abs());
                let start = nock + d * (0.30 + gone * 13.);
                let path: Vec<_> = (0..9)
                    .map(|i| {
                        let u = i as f32 / 8.;
                        let head = if u > 0.80 {
                            0.034 * (1. - u) / 0.20 + 0.001
                        } else {
                            0.0075
                        };
                        (start + d * long * u, head + 0.005, show * (0.35 + 0.65 * u))
                    })
                    .collect();
                self.ribbon(&path, 1., [0.16, 1., 0.55], Kind::Quill, k);
                if gone > 0. {
                    let streak: Vec<_> = (0..5)
                        .map(|i| {
                            (
                                start - d * 2.2 * (1. - i as f32 / 4.),
                                0.02,
                                show * 0.5 * i as f32 / 4.,
                            )
                        })
                        .collect();
                    self.ribbon(&streak, 1., [0.16, 1., 0.55], Kind::Quill, 9.);
                }
            }
            self.spark(
                nock + way * 0.55,
                Vec3::ZERO,
                0.20,
                [0.12, 0.9, 0.5, show * 0.35],
                Kind::Spark,
                0.,
            );
        }
        let air = smooth(1.4, 2.4, t) * (1. - smooth(4.6, 5.5, t));
        if air > 0.01 {
            for n in 0..22 {
                let a = chance(n, 41) * TAU + t * (0.9 + 0.5 * chance(n, 42));
                let r = 0.80 + 0.55 * chance(n, 43);
                let high = 0.25 + 2.0 * chance(n, 44) + 0.12 * (t * 2. + n as f32).sin();
                let p = c.ground + Vec3::new(a.cos() * r, high, a.sin() * r);
                let going = Vec3::new(-a.sin(), 0.35 * (t * 3. + n as f32).cos(), a.cos());
                let tilt = Vec3::new(
                    (t * 2.1 + n as f32).sin(),
                    1.,
                    (t * 1.7 + n as f32 * 2.).cos(),
                );
                self.feather(
                    p,
                    going,
                    tilt,
                    [0.055 + 0.045 * chance(n, 45), 0.28],
                    [0.92, 0.89, 0.83, air],
                    n as f32,
                );
            }
        }
        (nock + way * 0.95, Vec3::new(0.035, 0.24, 0.135) * show)
    }
    /// Gu Moran: a burning ring, and the dead that climb out of it toward his open hand.
    fn grave_lantern(&mut self, c: &Caster, t: f32) -> Light {
        let show = smooth(1.7, 2.4, t) * (1. - smooth(3.9, 4.8, t));
        if show <= 0.01 {
            return (c.ground, Vec3::ZERO);
        }
        let [palm, ..] = (c.anchors)(t);
        let ahead = if c.id.is_multiple_of(2) {
            Vec3::Z
        } else {
            -Vec3::Z
        };
        let well = c.ground + ahead * 0.55;
        self.disc(well, 1.25 * smooth(1.6, 2.5, t), show, Kind::Pyre, 0.);
        for n in 0..6 {
            let f = n as f32;
            let life = (t * 0.42 + f / 6.).fract();
            let a = f * 2.2 + life * 3.6;
            let r = 0.62 * (1. - life).powf(0.7);
            let from = well + Vec3::new(a.cos() * r, 0., a.sin() * r);
            let hand = palm - Vec3::Y * 0.12;
            let p = Vec3::new(from.x, deck(from.x), from.z).lerp(hand, life * life * 0.96)
                + Vec3::Y * (0.30 * (life * PI).sin() + 0.10);
            let fade = show * smooth(0., 0.15, life) * (1. - smooth(0.78, 1., life));
            let size = 0.27 * (1. - 0.40 * life);
            let look = (self.eye - p).normalize_or(Vec3::Z);
            let lean = Vec3::Y + (hand - p).normalize_or(Vec3::Y) * 0.35;
            let side = lean.cross(look).normalize_or(Vec3::X) * size * 0.62;
            let up = lean.normalize() * size;
            self.quad(
                [p - up - side, p - up + side, p + up - side, p + up + side],
                look,
                [[-1., -1.], [1., -1.], [-1., 1.], [1., 1.]],
                [1., 0.42, 0.07, fade],
                Kind::Ghost,
                f,
            );
            // The smoke of each trails back to the ring.
            let tail: Vec<_> = (0..12)
                .map(|i| {
                    let u = i as f32 / 11.;
                    let sway = Vec3::new(
                        (u * 7. + t * 3. + f).sin(),
                        0.,
                        (u * 6. + t * 2.6 + f * 2.).cos(),
                    ) * 0.07
                        * (1. - u);
                    (
                        Vec3::new(from.x, deck(from.x) + 0.02, from.z).lerp(p - up * 0.25, u)
                            + sway,
                        // It narrows again into the robe and fades there.
                        0.012 + 0.10 * u * (1. - u),
                        fade * 1.5 * u * (1. - u).sqrt(),
                    )
                })
                .collect();
            self.ribbon(&tail, 2., [1., 0.36, 0.05], Kind::Flame, f + 5.);
        }
        for n in 0..70 {
            let life = (t * (0.5 + 0.4 * chance(n, 51)) + chance(n, 52)).fract();
            let a = chance(n, 53) * TAU + life * 1.4;
            let r = 1.2 * chance(n, 54).sqrt();
            let x = well.x + a.cos() * r;
            let p = Vec3::new(
                x,
                deck(x) + life * (0.7 + 0.9 * chance(n, 55)),
                well.z + a.sin() * r,
            );
            self.spark(
                p,
                Vec3::Y * 0.02,
                0.0045 + 0.005 * chance(n, 56),
                [1., 0.40, 0.06, show * (1. - life)],
                Kind::Spark,
                0.,
            );
        }
        (well + Vec3::Y * 0.45, Vec3::new(0.80, 0.27, 0.045) * show)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(t: f32) -> (Spells, Vec<Light>) {
        let still = |_: f32| {
            [
                Vec3::new(0.2, 2., 0.4),
                Vec3::new(1., 1.9, 0.4),
                Vec3::new(1.1, 2.3, 0.4),
                Vec3::new(0.1, 2.2, 0.5),
            ]
        };
        let casters: Vec<Caster> = (0..6)
            .map(|id| Caster {
                id,
                ground: Vec3::new((id / 2) as f32 * 5. - 5., 0.6, 1.5),
                anchors: &still,
            })
            .collect();
        Spells::cast(&casters, t, Vec3::new(0., 2., 5.))
    }

    #[test]
    fn everyone_casts_at_the_height_of_the_loop_and_no_one_where_it_repeats() {
        let (s, lights) = all(3.);
        assert!(lights.iter().all(|l| l.1.length() > 0.2));
        assert_eq!(s.corners.len() % (3 * STRIDE), 0);
        for t in [0., 0.3, 5.8, 5.999] {
            let (s, lights) = all(t);
            assert!(s.corners.is_empty());
            assert!(lights.iter().all(|l| l.1 == Vec3::ZERO));
        }
    }

    #[test]
    fn every_corner_is_finite_and_near_its_caster_all_through_the_loop() {
        for i in 0..240 {
            let (s, _) = all(i as f32 / 40.);
            for c in s.corners.as_chunks::<STRIDE>().0 {
                assert!(c.iter().all(|x| x.is_finite()));
                assert!((0. ..=1.).contains(&c[11]));
                assert!(c[1] > -1. && c[1] < 5.);
            }
        }
    }

    #[test]
    fn blades_cross_where_they_pass_closest() {
        let at = crossing(
            Vec3::new(-1., 1., 0.),
            Vec3::new(1., -1., 0.),
            Vec3::new(1., 1., 0.2),
            Vec3::new(-1., -1., 0.2),
        );
        assert!(at.distance(Vec3::new(0., 0., 0.1)) < 1e-5);
    }

    #[test]
    fn a_stopped_moment_always_looks_the_same() {
        assert_eq!(all(2.9).0.corners, all(2.9).0.corners);
    }
}
