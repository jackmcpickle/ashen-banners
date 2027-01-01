//! Optional validation of a real export. Run after tools.ford.main with
//! cargo test --release -- --ignored --nocapture
use crate::{
    camera::{BODY_RADIUS, HAIR_RADIUS, middle},
    motion::Motion,
    spells::{Caster, STRIDE, Spells},
};
use glam::{Mat4, Vec3};

fn word(data: &mut &[u8]) -> usize {
    u32::from_le_bytes(data.split_off(..4).unwrap().try_into().unwrap()) as usize
}

fn scalar(data: &[u8], offset: usize) -> f32 {
    f32::from_le_bytes(data[offset..offset + 4].try_into().unwrap())
}

fn check_indices(data: &mut &[u8], vertices: usize, count: usize) {
    for _ in 0..count {
        let i = if vertices <= u16::MAX as usize {
            u16::from_le_bytes(data.split_off(..2).unwrap().try_into().unwrap()) as usize
        } else {
            word(data)
        };
        assert!(i < vertices);
    }
}

fn check_maps(data: &mut &[u8], pairs: usize) {
    for _ in 0..pairs {
        for block in [8, 16] {
            let side = word(data);
            let bytes = word(data);
            assert!(side.is_power_of_two());
            assert_eq!(bytes, side.div_ceil(4).pow(2) * block);
            *data = &data[bytes..];
        }
    }
}

#[test]
#[ignore = "requires build/ford.bin"]
fn exported_champions_and_creatures_fit_their_views() {
    let banks = std::fs::read("../build/bank.r8").unwrap();
    assert_eq!(banks.len(), 640 * 640);
    assert!(banks.contains(&0) && banks.contains(&255));
    let file = std::fs::read("../build/ford.bin").unwrap();
    let mut data = &file[..];
    let motions: [Motion; 6] = std::array::from_fn(|_| Motion::read(&mut data));
    let beasts: [Motion; crate::camera::BEASTS.len()] =
        std::array::from_fn(|_| Motion::read(&mut data));
    let mut spells = Spells::default();
    for (id, motion) in motions.iter().enumerate() {
        let anchors = std::array::from_fn::<_, 4, _>(|_| {
            let bone = word(&mut data);
            let point = Vec3::from_array(std::array::from_fn(|_| {
                f32::from_bits(word(&mut data) as u32)
            }));
            assert!(bone < 60 && point.is_finite());
            (bone, point)
        });
        let at = |t| anchors.map(|(bone, p)| motion.bone(t, bone).transform_point3(p));
        let ground = middle(id) - Vec3::Y * 1.105;
        let caster = [Caster {
            id,
            ground,
            anchors: &at,
        }];
        let mut reach = 0_f32;
        for frame in 0..360 {
            let [(source, light)] =
                spells.cast(&caster, frame as f32 / 60., middle(id) + Vec3::Z * 2.);
            assert!(source.is_finite() && light.is_finite());
            assert_eq!(spells.corners.len() % (3 * STRIDE), 0);
            for v in spells.corners.chunks_exact(STRIDE) {
                assert!(v.iter().all(|x| x.is_finite()) && (0. ..=1.).contains(&v[11]));
                reach = reach.max(Vec3::from_slice(v).distance(middle(id)));
            }
        }
        println!("champion {id}, spell reach {reach}");
        // Han’s arrows fly at 13 metres per second for up to 0.42 seconds.
        let expected = if id == 4 { 6.0..7.5 } else { 0.5..3.0 };
        assert!(expected.contains(&reach));
    }
    for (id, motion) in motions.iter().enumerate() {
        let mut reach = [0_f32; 2];
        let mut total = 0;
        // One mesh followed by the short and long hairs.
        for draw in 0..3 {
            assert_eq!(word(&mut data), if draw == 0 { id } else { id + 10 });
            let count = word(&mut data);
            let indices = word(&mut data);
            let vertices = data.split_off(..count * 64).unwrap();
            total += count;
            let hair = draw != 0;
            if hair {
                assert_eq!(count % indices, 0);
            } else {
                assert_eq!(indices % 3, 0);
                check_indices(&mut data, count, indices);
                check_maps(&mut data, if id == 5 { 4 } else { 1 });
            }
            for v in vertices.chunks_exact(64) {
                assert_eq!(v[60..].iter().map(|&b| b as u32).sum::<u32>(), 255);
                assert!(v[56..60].iter().all(|&bone| bone < 60));
                for i in (0..if hair { 52 } else { 56 }).step_by(4) {
                    assert!(scalar(v, i).is_finite());
                }
            }
            for frame in 0..360 {
                let pose = motion.sample(frame as f32 / 60.);
                let bones: [Mat4; 60] =
                    std::array::from_fn(|i| Mat4::from_cols_slice(&pose[i * 16..]));
                let centre = if hair {
                    bones[4].transform_point3(Vec3::Y * 1.8)
                } else {
                    middle(id)
                };
                for v in vertices.chunks_exact(64) {
                    let p = Vec3::new(scalar(v, 0), scalar(v, 4), scalar(v, 8));
                    let mut world = Vec3::ZERO;
                    for i in 0..4 {
                        if v[60 + i] != 0 {
                            world += bones[v[56 + i] as usize].transform_point3(p)
                                * (v[60 + i] as f32 / 255.);
                        }
                    }
                    assert!(world.is_finite());
                    // Allow for arch correction near the feet and flutter at the ends.
                    let margin = if hair {
                        scalar(v, 36).abs() * 1.5 + 0.065
                    } else if p.y < 0.5 {
                        0.24
                    } else {
                        0.06
                    };
                    let r = &mut reach[hair as usize];
                    *r = r.max(world.distance(centre) + margin);
                }
            }
        }
        println!("champion {id}, {total} vertices and hair lengths, body and hair reach {reach:?}");
        assert!(reach[0] <= BODY_RADIUS[id] && reach[1] <= HAIR_RADIUS[id]);
    }
    for (id, motion) in beasts.iter().enumerate() {
        assert_eq!(word(&mut data), 16 + id);
        assert!((motion.duration() - motions[0].duration()).abs() < 0.001);
        let count = word(&mut data);
        let indices = word(&mut data);
        assert!(count > 0 && indices > 0 && indices.is_multiple_of(3));
        let verts = data.split_off(..count * 32).unwrap();
        let rest = motion.jungle_pose(0.);
        let end = motion.jungle_pose(motion.duration() - 0.001);
        assert!(rest.iter().zip(end).all(|(a, b)| (a - b).abs() < 1e-4));
        let mut bottom = f32::INFINITY;
        let mut top = f32::NEG_INFINITY;
        for v in verts.chunks_exact(32) {
            // Signed normal, occlusion and the two unsigned texture coordinates.
            let normal = Vec3::from_array(std::array::from_fn(|i| v[12 + i] as i8 as f32 / 127.));
            assert!(
                (normal.length() - 1.).abs() < 0.02,
                "creature {id}: {normal:?}"
            );
            assert!(v[15] <= 127);
            assert!(v[24..28].iter().all(|&bone| bone < 60));
            assert_eq!(v[28..].iter().map(|&b| b as u32).sum::<u32>(), 255);
            assert!((0..12).step_by(4).all(|i| scalar(v, i).is_finite()));
            let p = Vec3::new(scalar(v, 0), scalar(v, 4), scalar(v, 8));
            let mut y = 0.;
            for i in 0..4 {
                let bone = Mat4::from_cols_slice(&rest[v[24 + i] as usize * 16..]);
                y += bone.transform_point3(p).y * (v[28 + i] as f32 / 255.);
            }
            bottom = bottom.min(y);
            top = top.max(y);
        }
        // The deck is at 1.065 m. Boss emergence must have finished by frame zero.
        println!("creature {id} spans {bottom} to {top}");
        assert!((0.75..1.3).contains(&bottom) && top > [2., 2.5, 3., 5., 4.][id]);
        for frame in 0..360 {
            let pose = motion.jungle_pose(frame as f32 / 60.);
            assert!(pose.iter().all(|v| v.is_finite()));
        }
        assert_ne!(motion.sample(0.), motion.sample(1.65));
        check_indices(&mut data, count, indices);
        check_maps(&mut data, 1);
    }
    let mut triangles = [0usize; 4];
    while !data.is_empty() {
        let material = word(&mut data);
        let vertices = word(&mut data);
        let count = word(&mut data);
        assert!((6..=9).contains(&material));
        assert!(vertices > 0 && count > 0 && count.is_multiple_of(3));
        triangles[material - 6] += count / 3;
        for v in data.split_off(..vertices * 56).unwrap().chunks_exact(56) {
            assert!((0..56).step_by(4).all(|i| scalar(v, i).is_finite()));
            let normal = Vec3::new(scalar(v, 12), scalar(v, 16), scalar(v, 20));
            assert!(
                normal.is_normalized(),
                "material {material}, normal {normal:?}"
            );
        }
        check_indices(&mut data, vertices, count);
    }
    assert!(triangles.iter().all(|n| *n > 0));
    println!("terrain triangles by material {triangles:?}");
}
