//! What a phone needs: fingers on the picture, and its own keyboard. That only comes for a real text field, and the game draws
//! its own, so an unseen one lies over the one that has the keys.
use crate::page::{Page, document, on, window};
use std::{cell::Cell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::*;

/// What `play_field` writes: four numbers, a length and up to this many letters.
const ROOM: u32 = 20 + 128;

const DOWN: u32 = 0;
const MOVES: u32 = 1;
const UP: u32 = 2;
const HERE: u32 = 3;

/// Tells the game of every finger. One that it has no use for becomes a click, as browsers have it.
pub fn fingers(page: &Rc<Page>) {
    let tell = |p: &Page, what: u32, id: i32, x: f32, y: f32| {
        let (w, h) = p.size();
        p.call("play_finger", &[p.handle(), what.into(), id.into(), x.into(), y.into(), w.into(), h.into()]).is_ok_and(|taken| taken.is_truthy())
    };
    for (name, what) in [("touchstart", DOWN), ("touchmove", MOVES), ("touchend", UP), ("touchcancel", UP)] {
        let p = page.clone();
        on(&page.canvas, name, move |e: TouchEvent| {
            let all = e.changed_touches();
            let mut taken = false;
            for t in (0..all.length()).filter_map(|n| all.item(n)) {
                taken |= tell(&p, what, t.identifier(), t.client_x() as f32, t.client_y() as f32);
            }
            if taken {
                e.prevent_default();
            }
        });
    }
    if window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|m| m.matches()) {
        tell(page, HERE, 0, 0., 0.);
    }
}

pub struct Keyboard {
    page: Rc<Page>,
    input: HtmlInputElement,
    /// The number of the field that it stands for, or 0.
    id: Cell<u32>,
}

struct Field {
    id: u32,
    at: [f32; 4],
    text: String,
}

impl Keyboard {
    pub fn new(page: &Rc<Page>) -> Result<Rc<Self>, JsValue> {
        let input: HtmlInputElement = document().create_element("input")?.dyn_into()?;
        input.set_id("field");
        for (what, how) in [("type", "text"), ("autocorrect", "off"), ("autocapitalize", "none"), ("spellcheck", "false"), ("enterkeyhint", "go"), ("aria-label", "The field on the screen"), ("tabindex", "-1")] {
            input.set_attribute(what, how)?;
        }
        document().body().ok_or("a page has a body")?.append_child(&input)?;
        let it = Rc::new(Self { page: page.clone(), input, id: 0.into() });

        // Only a finger needs it. A browser lets the keyboard come for a moment after a tap, so it can't wait for a frame.
        let finger = Rc::new(Cell::new(false));
        let f = finger.clone();
        on(&window(), "pointerdown", move |e: PointerEvent| f.set(e.pointer_type() == "touch"));
        let k = it.clone();
        on(&window(), "click", move |e: MouseEvent| {
            if !finger.get() {
                return;
            }
            if let Some(field) = k.field(e.client_x() as f32, e.client_y() as f32) {
                // One that was put away while it had the focus only comes back for a field that gets it anew.
                let _ = k.input.blur();
                k.show(&field);
                let _ = k.input.focus();
            }
        });
        // The whole text, as phones also correct, paste and fill in, and name no keys for it.
        let k = it.clone();
        on(&it.input, "input", move |_: Event| {
            let id = k.id.get();
            let _ = k.page.lend(k.input.value().as_bytes(), |at, n| k.page.call("play_fill", &[k.page.handle(), id.into(), at, n]));
        });
        let k = it.clone();
        on(&it.input, "blur", move |_: Event| {
            k.id.set(0);
            // Phones move the page to keep the field in sight, and not all of them move it back.
            window().scroll_to_with_x_and_y(0., 0.);
        });
        Ok(it)
    }

    fn field(&self, x: f32, y: f32) -> Option<Field> {
        let (w, h) = self.page.size();
        let mut id = 0;
        let out = self.page.borrow_out(ROOM, |at, n| {
            id = self.page.call("play_field", &[self.page.handle(), x.into(), y.into(), w.into(), h.into(), at, n])?.as_f64().unwrap_or(0.) as u32;
            Ok(JsValue::UNDEFINED)
        });
        let out = out.ok().filter(|_| id > 0)?;
        let word = |k: usize| <[u8; 4]>::try_from(&out[k * 4..k * 4 + 4]).unwrap();
        let text = out.get(20..20 + u32::from_le_bytes(word(4)) as usize)?;
        Some(Field { id, at: [0, 1, 2, 3].map(|k| f32::from_le_bytes(word(k))), text: String::from_utf8_lossy(text).into_owned() })
    }

    fn show(&self, f: &Field) {
        if self.id.replace(f.id) != f.id {
            let (keys, fills) = match f.id {
                1 => ("email", "email"),
                2 => ("numeric", "one-time-code"),
                _ => ("text", "off"),
            };
            let _ = self.input.set_attribute("inputmode", keys);
            let _ = self.input.set_attribute("autocomplete", fills);
        }
        let [x, y, w, h] = f.at;
        let _ = self.input.set_attribute("style", &format!("left:{x}px;top:{y}px;width:{w}px;height:{h}px"));
        // Setting what it already has would move the caret.
        if self.input.value() != f.text {
            self.input.set_value(&f.text);
        }
    }

    /// After each frame: follows the game to another field, or puts the keyboard away when there is none.
    pub fn follow(&self) {
        if self.id.get() == 0 {
            return;
        }
        match self.field(-1., -1.) {
            Some(f) => self.show(&f),
            None => {
                let _ = self.input.blur();
            }
        }
    }
}
