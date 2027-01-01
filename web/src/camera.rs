use glam::Vec3;
use std::collections::HashSet;

pub(super) const BODY_RADIUS: [f32; 6] = [2.05, 1.8, 2., 1.85, 1.8, 1.85];
pub(super) const HAIR_RADIUS: [f32; 6] = [1.45, 1.55, 1., 1.45, 1.4, 1.];

pub(super) fn middle(id: usize) -> Vec3 {
    let x = (id / 2) as f32 * 5. - 5.;
    let deck = 0.045 + 0.51 * (1. + (x * std::f32::consts::PI / 10.6).cos());
    Vec3::new(
        x,
        deck + 1.12,
        if id.is_multiple_of(2) { -1.54 } else { 1.54 },
    )
}

/// Test a bounding sphere against the four sides and near plane of the camera.
/// Keep anything touching the view, even with its centre behind the eye.
pub(super) fn in_view(vp: glam::Mat4, centre: Vec3, radius: f32) -> bool {
    let w = vp.row(3);
    let x = vp.row(0);
    let y = vp.row(1);
    [w + x, w - x, w + y, w - y, w + vp.row(2)]
        .into_iter()
        .all(|plane| plane.dot(centre.extend(1.)) >= -radius * plane.truncate().length())
}

pub(super) const BEASTS: [&str; 5] = ["wolf", "bandit", "clay", "sleeper", "serpent"];
pub(super) struct Camera {
    pub(super) jungle: Option<usize>,
    x: f32,
    z: f32,
    pub(super) fov: f32,
    pub(super) yaw: f32,
    pub(super) pitch: f32,
    height: f32,
    phase: f32,
    /// The champion last looked at, whom the close and the full view are of.
    pub(super) hero: usize,
    pub(super) paused: bool,
    pub(super) gi: bool,
    pub(super) keys: HashSet<String>,
}
/// Where the bridge's pillars are along each rail, as in scene/ford.blood.
const PILLARS: [f32; 6] = [-10.45, -6.62, -2.45, 2.45, 6.62, 10.45];
impl Default for Camera {
    fn default() -> Self {
        Self {
            jungle: None,
            x: -4.62,
            z: -0.12,
            fov: 1.03,
            yaw: -0.25,
            pitch: -0.13,
            height: 1.57,
            phase: 0.,
            hero: 0,
            gi: true,
            paused: false,
            keys: HashSet::new(),
        }
    }
}
impl Camera {
    pub(super) fn enter(&mut self, cinder: bool) {
        *self = Self::default();
        self.focus(6);
        if cinder {
            self.x = -self.x;
            self.z = -self.z;
            self.yaw = -self.yaw;
            self.hero = 5;
        }
    }
    /// Steps in front of champion `hero`, `gap` metres from `target` and a little to one side, and looks at it.
    pub(super) fn frame(&mut self, hero: usize, target: Vec3, gap: f32, fov: f32) {
        self.hero = hero;
        let side = if hero.is_multiple_of(2) { 1. } else { -1. };
        // The full figure is seen from further round, clear of whoever stands across the bridge.
        // Luo Qing is seen from her other side, or Wei Shan's glaive would swing through the picture, and
        // Han Lian from the side away from her bow.
        let round = match hero {
            1 => -0.50,
            4 => -0.76,
            3 => -0.70,
            5 => 0.65,
            _ => 0.72,
        };
        self.x = target.x
            + side
                * gap
                * if gap > 2. {
                    round
                } else {
                    [0.14, 0.035, 0.12, 0.075, -0.075, 0.035][hero]
                };
        self.z = (target.z + side * gap).clamp(-2.87, 2.87);
        self.fov = fov;
        // A face is met at its own height, as in a portrait.
        self.height = 1.57;
        if gap < 1.5 {
            self.height += target.y + 0.015 - self.eye_height();
        }
        let to = target - Vec3::new(self.x, self.eye_height(), self.z);
        self.yaw = to.x.atan2(-to.z);
        self.pitch = to.y.atan2(to.x.hypot(to.z));
    }
    /// The beasts face down the bridge. Follow the moving skull for portraits.
    pub(super) fn study(&mut self, id: usize, face: Option<Vec3>, seconds: f32) {
        let (mut height, mut gap, portrait) = [
            (0.65, 1.7, 1.24),
            (1.02, 2.85, 1.08),
            (1.38, 3.9, 2.0),
            (2.72, 7.4, 3.24),
            (1.94, 5.8, 3.85),
        ][id];
        // Leave space in front of the wolf for the last step of the bite.
        let mut aim = if id == 0 { -0.36 } else { 0. };
        if id == 4 {
            // Leave space for the crest at full height and the head at the end of the dive.
            use crate::spells::smooth;
            let slam = smooth(0.72, 1.58, seconds) * (1. - smooth(2.48, 3.44, seconds));
            let land = smooth(1.80, 2.23, seconds);
            gap += slam * (2.5 - 1.4 * land);
            height += slam * (1.20 - 1.95 * land);
            aim = -1.95 * slam * land;
        }
        let target = face.unwrap_or(Vec3::new(aim, 1.065 + height, 0.));
        let distance = if face.is_some() { portrait } else { gap };
        self.x = target.x - distance;
        // Show the profile of a long muzzle and leave the wolf's tail in view.
        let side = match (id, face.is_some()) {
            (0, false) => 1.12,
            (0 | 4, true) => 0.82,
            (_, true) => 0.30,
            _ => 0.42,
        };
        self.z = (target.z + distance * side).clamp(-2.65, 2.65);
        self.fov = if face.is_some() { 0.54 } else { 1.04 };
        self.height = 1.57;
        if face.is_some() {
            self.height += target.y - self.eye_height();
        } else if id == 0 {
            self.height = 1.02;
        }
        let to = target - Vec3::new(self.x, self.eye_height(), self.z);
        self.yaw = to.x.atan2(-to.z);
        self.pitch = to.y.atan2(to.x.hypot(to.z));
    }
    /// Whether a key is walking or turning the visitor.
    pub(super) fn moving(&self) -> bool {
        self.keys.iter().any(|k| {
            k.starts_with("Arrow")
                || matches!(k.as_str(), "KeyC" | "KeyW" | "KeyA" | "KeyS" | "KeyD")
        })
    }
    fn eye_height(&self) -> f32 {
        self.height + 0.045 + 0.51 * (1. + (self.x * std::f32::consts::PI / 10.6).cos())
    }
    pub(super) fn focus(&mut self, i: usize) {
        self.jungle = None;
        self.height = 1.57;
        self.fov = 1.03;
        if i == 7 {
            self.x = 0.;
            self.z = -2.84;
            self.pitch = -0.135;
            self.yaw = -0.08;
            return;
        }
        if i == 6 {
            self.x = -8.4;
            self.z = 0.2;
            self.pitch = -0.035;
            self.yaw = 1.57;
            return;
        }
        self.hero = i;
        self.x = (i / 2) as f32 * 5. - 5.;
        self.z = 0.;
        self.yaw = if i.is_multiple_of(2) {
            0.
        } else {
            std::f32::consts::PI
        };
        self.pitch = -0.12;
    }
    pub(super) fn step(&mut self, dt: f32) -> (Vec3, Vec3) {
        let key = |k: &str| self.keys.contains(k) as i32 as f32;
        self.yaw += (key("ArrowRight") - key("ArrowLeft")) * dt * 1.65;
        self.pitch = (self.pitch + (key("ArrowUp") - key("ArrowDown")) * dt).clamp(-1.52, 1.52);
        let (s, c) = self.yaw.sin_cos();
        let forward = Vec3::new(s, 0., -c);
        let delta = (forward * (key("KeyW") - key("KeyS"))
            + Vec3::new(c, 0., s) * (key("KeyD") - key("KeyA")))
        .normalize_or_zero()
            * dt
            * (2.1 + key("ShiftLeft") * 1.8);
        let mut pos = Vec3::new(self.x, 0., self.z) + delta;
        if let Some(id) = self.jungle {
            let radius = [0.86, 0.67, 0.95, 1.45, 1.85][id];
            pos += pos.normalize_or_zero() * (radius - pos.length()).max(0.);
        } else {
            for x in [-5., 0., 5.] {
                for z in [-1.54, 1.54] {
                    let d = pos - Vec3::new(x, 0., z);
                    pos += d.normalize_or_zero() * (0.64 - d.length()).max(0.);
                }
            }
        }
        // The pillars stand proud of the rail.
        for x in PILLARS {
            for z in [-3.33, 3.33] {
                let d = pos - Vec3::new(x, 0., z);
                pos += d.normalize_or_zero() * (0.92 - d.length()).max(0.);
            }
        }
        self.x = pos.x.clamp(-9.8, 9.8);
        self.z = pos.z.clamp(-2.87, 2.87);
        self.phase += delta.length() * 5.;
        self.height += (1.57 - key("KeyC") * 0.58 - self.height) * (1. - (-dt * 9.).exp());

        let y = self.eye_height() + self.phase.sin() * 0.013;
        (
            Vec3::new(self.x, y, self.z),
            forward * self.pitch.cos() + Vec3::Y * self.pitch.sin(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_courts_enter_at_opposite_ends() {
        let mut cam = Camera::default();
        cam.enter(false);
        let (a, forward) = cam.step(0.);
        cam.enter(true);
        let (b, back) = cam.step(0.);
        assert!(a.x < -8. && b.x > 8. && forward.x > 0.99 && back.x < -0.99);
    }

    #[test]
    fn walking_out_of_a_paused_full_view_preserves_the_pause() {
        let mut cam = Camera {
            paused: true,
            ..Camera::default()
        };
        for hero in 0..6 {
            cam.frame(hero, middle(hero), 2.15, 1.08);
            assert!(!cam.moving());
            let (eye, _) = cam.step(0.);
            cam.keys.insert("KeyA".into());
            assert!(cam.moving());
            let (next, _) = cam.step(0.03);
            assert!(eye.distance(next) > 0.05);
            assert!(cam.paused);
            cam.keys.clear();
        }
    }

    #[test]
    fn culling_keeps_partial_silhouettes_and_rejects_those_behind_the_eye() {
        let vp = glam::Mat4::perspective_rh_gl(std::f32::consts::FRAC_PI_2, 1., 0.03, 240.);
        assert!(in_view(vp, Vec3::new(2.2, 0., -2.), 0.2));
        assert!(!in_view(vp, Vec3::new(2.4, 0., -2.), 0.2));
        assert!(!in_view(vp, Vec3::Z, 0.5));
        assert!(in_view(vp, Vec3::Z, 1.5));
    }
    #[test]
    fn portraits_look_straight_at_the_face_and_leaving_restores_the_lens() {
        let mut cam = Camera::default();
        let wide = cam.fov;
        for hero in 0..6 {
            let z = if hero % 2 == 0 { -1.44 } else { 1.44 };
            let face = Vec3::new((hero / 2) as f32 * 5. - 5., 2.6, z);
            cam.frame(hero, face, 0.98, 0.48);
            let (eye, look) = cam.step(0.);
            assert!((face - eye).normalize().dot(look) > 0.999);
            assert!(cam.fov < wide);
            // The step out of the champion's way leaves the camera where it was framed.
            assert!((eye.z - face.z).abs() > 0.9);
            cam.focus(hero);
            assert_eq!(cam.fov, wide);
            assert_eq!(cam.hero, hero);
        }
    }

    #[test]
    fn jungle_portraits_follow_the_skull_and_release_back_to_walking_height() {
        let mut cam = Camera::default();
        for id in 0..BEASTS.len() {
            cam.jungle = Some(id);
            cam.study(id, None, 2.1);
            let (eye, look) = cam.step(0.);
            assert!(eye.x < 0. && look.x > 0.6);
            let wide = cam.fov;
            for x in [-0.5, -1.] {
                let skull = Vec3::new(x, 1.9 + id as f32, 0.);
                cam.study(id, Some(skull), 0.);
                let (eye, look) = cam.step(0.);
                assert!((skull - eye).normalize().dot(look) > 0.999);
                assert!(cam.fov < wide);
            }
            cam.focus(2);
            assert!(cam.jungle.is_none());
            assert!((cam.step(0.).0.y - 2.635).abs() < 0.001);
        }
    }

    #[test]
    fn never_walks_into_a_pillar() {
        let mut cam = Camera::default();
        for x in PILLARS {
            for (yaw, z) in [(0., -3.33), (std::f32::consts::PI, 3.33)] {
                (cam.x, cam.z, cam.yaw) = (x.clamp(-9.7, 9.7), 0., yaw);
                cam.keys.insert("KeyW".into());
                for _ in 0..200 {
                    cam.step(0.016);
                }
                assert!((cam.x - x).hypot(cam.z - z) > 0.85);
            }
        }
    }

    #[test]
    fn stops_before_every_champion() {
        // View shortcuts preserve the current lighting comparison.
        let mut cam = Camera::default();
        cam.keys.insert("KeyW".into());
        for i in 0usize..6 {
            cam.gi = i.is_multiple_of(2);
            cam.focus(i);
            assert_eq!(cam.gi, i.is_multiple_of(2));
            for _ in 0..60 {
                cam.step(0.016);
            }
            assert!((cam.z.abs() - 0.9).abs() < 0.001);
            assert_eq!(cam.z < 0., i.is_multiple_of(2));
        }
    }

    #[test]
    fn crossing_the_arch_keeps_eye_height_and_stops_at_the_end() {
        let mut cam = Camera::default();
        cam.focus(6);
        cam.keys.insert("KeyW".into());
        let (start, _) = cam.step(0.);
        for _ in 0..80 {
            cam.step(0.05);
        }
        let (middle, _) = cam.step(0.);
        assert!((middle.y - 2.635).abs() < 0.02);
        assert!(middle.y > start.y + 0.8);
        for _ in 0..120 {
            cam.step(0.05);
        }
        assert_eq!(cam.x, 9.8);
    }
}
