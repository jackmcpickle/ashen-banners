//! The keyboard and mouse, as the bits of `game/host.blood`.
use crate::abi::Input;

pub const ESC: u64 = 1 << 11;
pub const LEFT: u64 = 1 << 16;
pub const RIGHT: u64 = 1 << 17;

/// By where a key lies, so that W A S D is a cross on every layout.
pub fn bit(code: &str) -> u64 {
    match code {
        "KeyW" => 1,
        "KeyA" => 1 << 1,
        "KeyS" => 1 << 2,
        "KeyD" => 1 << 3,
        "KeyQ" => 1 << 4,
        "KeyE" => 1 << 5,
        "KeyR" => 1 << 6,
        "KeyT" => 1 << 7,
        "Space" => 1 << 8,
        "ShiftLeft" | "ShiftRight" => 1 << 9,
        "Tab" => 1 << 10,
        "Escape" => ESC,
        "Enter" | "NumpadEnter" => 1 << 12,
        "Backspace" => 1 << 18,
        "KeyB" => 1 << 19,
        "KeyF" => 1 << 20,
        "ArrowUp" => 1 << 21,
        "ArrowLeft" => 1 << 22,
        "ArrowDown" => 1 << 23,
        "ArrowRight" => 1 << 24,
        "Digit1" => 1 << 25,
        "Digit2" => 1 << 26,
        "Digit3" => 1 << 27,
        "Digit4" => 1 << 28,
        "Digit5" => 1 << 29,
        "Digit6" => 1 << 30,
        "KeyM" => 1 << 40,
        "KeyG" => 1 << 41,
        "KeyC" => 1 << 42,
        "KeyV" => 1 << 43,
        "KeyN" => 1 << 44,
        "KeyZ" => 1 << 45,
        "KeyX" => 1 << 46,
        _ => 0,
    }
}

#[derive(Default)]
pub struct Keys {
    state: Input,
    /// The game wants the pointer for looking around.
    pub want: bool,
}

impl Keys {
    pub fn press(&mut self, bit: u64) {
        self.state.pressed |= bit;
        self.state.down |= bit;
    }
    /// What a key writes, as the browser names it. Returns whether it can be part of a name.
    pub fn write(&mut self, key: &str) -> bool {
        let c = match key.as_bytes() {
            b"Backspace" => 8,
            &[c @ 32..=126] => c,
            _ => return false,
        };
        if let Some(at) = (0..64).step_by(8).find(|at| self.state.typed >> at & 255 == 0) {
            self.state.typed |= (c as u64) << at;
        }
        true
    }
    pub fn lift(&mut self, bit: u64) {
        self.state.down &= !bit;
    }
    /// The page lost the keyboard, and won't hear keys go up.
    pub fn lift_all(&mut self) {
        self.state.down = 0;
    }
    pub fn turn(&mut self, dx: f32, dy: f32) {
        self.state.mouse_dx += dx;
        self.state.mouse_dy += dy;
    }
    pub fn point(&mut self, x: f32, y: f32) {
        (self.state.mouse_x, self.state.mouse_y) = (x, y);
    }
    pub fn roll(&mut self, by: f32) {
        self.state.wheel += by;
    }
    /// Escape gives the pointer back before the page hears of the key, so the loss itself is the key.
    pub fn lost_pointer(&mut self) {
        if self.want {
            self.state.pressed |= ESC;
        }
    }
    /// One frame of input. What was pressed since the last one is told once.
    pub fn take(&mut self, dt: f64, width: f32, height: f32, full: bool) -> Input {
        let now = Input { dt, width, height, full: full.into(), ..self.state };
        (self.state.pressed, self.state.typed, self.state.wheel) = (0, 0, 0.);
        (self.state.mouse_dx, self.state.mouse_dy) = (0., 0.);
        now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_press_is_told_once_and_a_held_key_until_it_lifts() {
        let mut k = Keys::default();
        k.press(bit("KeyW"));
        k.turn(3., 0.);
        let a = k.take(0.016, 800., 600., false);
        assert_eq!((a.pressed, a.down, a.mouse_dx), (1, 1, 3.));
        let b = k.take(0.016, 800., 600., false);
        assert_eq!((b.pressed, b.down, b.mouse_dx), (0, 1, 0.));
        k.lift(bit("KeyW"));
        assert_eq!(k.take(0.016, 800., 600., false).down, 0);
    }

    #[test]
    fn letters_are_told_once_in_order_and_other_keys_write_nothing() {
        let mut k = Keys::default();
        for key in ["J", "o", "Shift", "é", "Backspace", "Enter", " "] {
            k.write(key);
        }
        assert_eq!(k.take(0.016, 800., 600., false).typed.to_le_bytes(), [b'J', b'o', 8, b' ', 0, 0, 0, 0]);
        for _ in 0..20 {
            k.write("a");
        }
        assert_eq!(k.take(0.016, 800., 600., false).typed, u64::from_le_bytes([b'a'; 8]));
        assert_eq!(k.take(0.016, 800., 600., false).typed, 0);
    }

    #[test]
    fn losing_the_pointer_in_play_is_escape_and_in_a_menu_nothing() {
        let mut k = Keys::default();
        k.lost_pointer();
        assert_eq!(k.take(0.016, 800., 600., false).pressed, 0);
        k.want = true;
        k.lost_pointer();
        assert_eq!(k.take(0.016, 800., 600., false).pressed, ESC);
    }
}
