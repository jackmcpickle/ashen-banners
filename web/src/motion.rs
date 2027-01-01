use glam::{Mat3, Mat4, Quat, Vec3};

const BONES: usize = 60;
/// A bow limb stretches its string and an arrow off the string has no size, so a joint carries scale.
struct Joint {
    rotation: Quat,
    position: Vec3,
    scale: Vec3,
}
pub struct Motion {
    frames: Vec<[Joint; BONES]>,
    dt: f32,
}

impl Motion {
    pub fn read(data: &mut &[u8]) -> Self {
        let mut word = || {
            let (head, tail) = data.split_at(4);
            *data = tail;
            head.try_into().unwrap()
        };
        let count = u32::from_le_bytes(word());
        let dt = f32::from_le_bytes(word());
        let mut column = || Vec3::from_array(std::array::from_fn(|_| f32::from_le_bytes(word())));
        let frames = (0..count)
            .map(|_| {
                std::array::from_fn(|_| {
                    let basis = Mat3::from_cols(column(), column(), column());
                    let scale = Vec3::new(
                        basis.x_axis.length(),
                        basis.y_axis.length(),
                        basis.z_axis.length(),
                    );
                    let rotation = if scale.min_element() > 1e-4 {
                        let turn = Mat3::from_cols(
                            basis.x_axis / scale.x,
                            basis.y_axis / scale.y,
                            basis.z_axis / scale.z,
                        );
                        Quat::from_mat3(&turn).normalize()
                    } else {
                        Quat::IDENTITY
                    };
                    Joint {
                        rotation,
                        position: column(),
                        scale,
                    }
                })
            })
            .collect();
        Self { frames, dt }
    }
    pub fn duration(&self) -> f32 {
        self.frames.len() as f32 * self.dt
    }
    pub fn sample(&self, seconds: f32) -> [f32; BONES * 16] {
        let mut palette = [0.; BONES * 16];
        for (bone, out) in palette.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            *out = self.bone(seconds, bone).to_cols_array();
        }
        palette
    }
    /// Settle back into the first idle pose before the six-second loop repeats.
    pub fn jungle_pose(&self, seconds: f32) -> [f32; BONES * 16] {
        let t = crate::spells::smooth(self.duration() - 0.65, self.duration() - self.dt, seconds);
        if t == 0. {
            return self.sample(seconds);
        }
        let mut pose = [0.; BONES * 16];
        for (bone, out) in pose.as_chunks_mut::<16>().0.iter_mut().enumerate() {
            let (scale, rotation, position) =
                self.bone(seconds, bone).to_scale_rotation_translation();
            let first = &self.frames[0][bone];
            *out = Mat4::from_scale_rotation_translation(
                scale.lerp(first.scale, t),
                rotation.slerp(first.rotation, t),
                position.lerp(first.position, t),
            )
            .to_cols_array();
        }
        pose
    }
    /// How a bone has moved from the first pose at a second of the loop.
    pub fn bone(&self, seconds: f32, bone: usize) -> Mat4 {
        let phase = seconds / self.dt;
        let i = phase as usize % self.frames.len();
        let j = (i + 1) % self.frames.len();
        let (a, b) = (&self.frames[i][bone], &self.frames[j][bone]);
        // Nothing slides between shown and hidden. It changes on the frame.
        let same = a.scale.min_element() < 1e-4 || b.scale.min_element() < 1e-4;
        let (b, t) = if same { (a, 0.) } else { (b, phase.fract()) };
        Mat4::from_scale_rotation_translation(
            a.scale.lerp(b.scale, t),
            a.rotation.slerp(b.rotation, t),
            a.position.lerp(b.position, t),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_interval_preserves_rigid_lengths_and_returns_to_start() {
        let mut bytes = 2_u32.to_le_bytes().to_vec();
        bytes.extend(0.5_f32.to_le_bytes());
        for m in [
            Mat4::IDENTITY,
            Mat4::from_rotation_translation(Quat::from_rotation_y(1.5), Vec3::X),
        ] {
            for _ in 0..BONES {
                for col in m.to_cols_array_2d() {
                    for x in &col[..3] {
                        bytes.extend(x.to_le_bytes());
                    }
                }
            }
        }
        bytes.push(77);
        let mut data = &bytes[..];
        let motion = Motion::read(&mut data);
        assert_eq!(data, [77]);
        let halfway = motion.sample(0.75);
        let last = Mat4::from_cols_slice(&halfway[16 * (BONES - 1)..]);
        assert!((last.determinant() - 1.).abs() < 1e-5);
        assert_eq!(last.w_axis.x, 0.5);
        assert_eq!(motion.sample(0.), motion.sample(motion.duration()));
    }

    #[test]
    fn a_hidden_joint_stays_finite_and_a_stretched_one_keeps_its_length() {
        let mut bytes = 2_u32.to_le_bytes().to_vec();
        bytes.extend(0.5_f32.to_le_bytes());
        for m in [
            Mat4::from_scale(Vec3::ZERO),
            Mat4::from_scale(Vec3::new(1.4, 1., 1.)),
        ] {
            for _ in 0..BONES {
                for col in m.to_cols_array_2d() {
                    for x in &col[..3] {
                        bytes.extend(x.to_le_bytes());
                    }
                }
            }
        }
        let motion = Motion::read(&mut &bytes[..]);
        assert!(motion.sample(0.25).iter().all(|x| x.is_finite()));
        assert_eq!(motion.sample(0.25)[0], 0.);
        assert!((motion.sample(0.5)[0] - 1.4).abs() < 1e-5);
    }
}
