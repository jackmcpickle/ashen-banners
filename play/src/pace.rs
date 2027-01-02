//! How many pixels the scene is drawn with.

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

    #[test]
    fn late_frames_draw_fewer_pixels_until_it_is_calm() {
        let mut p = Pace::new();
        (0..90).for_each(|_| p.keep(33.));
        assert_eq!(p.step, 3);
        (0..90 * 12).for_each(|_| p.keep(16.7));
        assert_eq!(p.step, 2);
    }
}
