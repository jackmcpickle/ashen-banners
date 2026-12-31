//! Which of a champion's hairs are worth drawing.

/// How much of the hair is drawn at a distance. Those left are drawn thicker, so that it covers as much.
pub fn share(distance: f32) -> f32 {
    (1.5 / distance.max(0.01)).powf(1.7).clamp(0.03, 1.)
}
/// The records in an order that makes the first few of them an even sample of all.
pub fn scattered(records: &[u8], stride: usize) -> Vec<u8> {
    let n = records.len() / stride;
    // The golden section of the count, moved up until it shares no factor with it.
    let common = |mut a: usize, mut b: usize| {
        while b > 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let mut step = (n as f64 * 0.618) as usize;
    while n > 1 && common(step.max(1), n) != 1 {
        step += 1;
    }
    let mut out = Vec::with_capacity(records.len());
    for i in 0..n {
        out.extend_from_slice(&records[i * step.max(1) % n * stride..][..stride]);
    }
    out
}

/// A long hair already has fourteen separately bent lengths. Away from the
/// portrait camera the bow within a length needs at most its midpoint.
pub fn segments(distance: f32, lengths: i32) -> i32 {
    if distance < 1.4 {
        4
    } else if lengths > 1 && distance > 3.2 {
        1
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scattering_keeps_every_hair_and_makes_any_head_of_it_even() {
        for n in [1_usize, 2, 60, 997, 4096] {
            let records: Vec<u8> = (0..n as u32).flat_map(u32::to_le_bytes).collect();
            let mixed: Vec<u32> = scattered(&records, 4)
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect();
            let mut sorted = mixed.clone();
            sorted.sort_unstable();
            assert!(sorted.iter().copied().eq(0..n as u32));
            if n > 900 {
                let early = mixed[..n / 10].iter().filter(|i| **i < n as u32 / 2);
                let half = early.count() as f32 / (n / 10) as f32;
                assert!((half - 0.5).abs() < 0.06);
            }
        }
    }

    #[test]
    fn hair_is_whole_up_close_and_sparse_across_the_bridge() {
        assert_eq!(segments(1., 14), 4);
        assert_eq!(segments(2., 14), 2);
        assert_eq!(segments(5., 14), 1);
        assert_eq!(segments(5., 1), 2);
        assert_eq!(share(1.), 1.);
        assert!(share(3.) < 0.35);
        assert!(share(12.) < 0.04);
    }
}
