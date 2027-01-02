//! The visit itself is Blood, compiled to a WebAssembly module of its own. This calls it: see `web/page.blood`.
use bytemuck::{Pod, Zeroable};
use js_sys::{Array, Function, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::{JsCast, JsValue};

pub const HEROES: usize = 6;
pub const BEASTS: usize = 5;
/// Numbers in the joints of one figure.
pub const POSE: usize = 60 * 16;
/// Numbers for each corner of a spell, and the most in the air at once.
pub const STRIDE: usize = 14;
const AIR: usize = 300_000;

pub type Lens = [f32; 16];

/// One frame, field for field as in `web/visit.blood`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Shot {
    pub view: Lens,
    pub back: Lens,
    pub mirror: Lens,
    pub eye: [f32; 3],
    pub seconds: f32,
    pub lamp: [f32; 3],
    pub exposure: f32,
    pub places: [f32; HEROES * 3],
    pub glows: [f32; HEROES * 3],
    pub share: [f32; HEROES],
    pub thick: [f32; HEROES],
    pub short: [u32; HEROES],
    pub long: [u32; HEROES],
    pub open: f32,
    pub bank: f32,
    pub bounce: f32,
    pub bodies: u32,
    pub hairs: u32,
    pub tiles: u32,
    pub beast: u32,
    pub moved: u32,
    pub reflect: u32,
    pub scale: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Lights {
    pub sun: Lens,
    pub back: Lens,
    pub heroes: [Lens; HEROES],
    pub beasts: [Lens; BEASTS],
}

// web/visit_tests.blood checks the same sizes.
const _: () = assert!(size_of::<Shot>() == 504 && size_of::<Lights>() == 832);

/// What a visitor does, as `act` in web/page.blood numbers it.
#[derive(Clone, Copy)]
pub enum Act {
    KeyDown,
    KeyUp,
    KeysLost,
    Turn,
    EnterJade,
    EnterCinder,
    OpenDen,
    Study,
    HideGuide,
}

pub const MENU: u32 = 1;
pub const GUIDE: u32 = 2;
pub const CINDER: u32 = 4;

/// Bytes set aside in the module's memory.
#[derive(Clone, Copy)]
struct Place {
    at: u32,
    bytes: u32,
}

pub struct Ford {
    module: Object,
    visit: JsValue,
    /// Room for whatever one call takes or gives.
    desk: Place,
}

impl Ford {
    /// `address` is the end of the page's own.
    pub fn open(address: &str) -> Result<Self, JsValue> {
        let module = WebAssembly::Module::new(&Uint8Array::from(
            &include_bytes!("../../build/ford.wasm")[..],
        ))?;
        let module = WebAssembly::Instance::new(&module, &Object::new())?.exports();
        let mut ford = Self {
            module,
            visit: JsValue::NULL,
            desk: Place { at: 0, bytes: 0 },
        };
        ford.call("__wasm_call_ctors", &[])?;
        ford.desk = ford.room(AIR * 4)?;
        let loops = &include_bytes!("../../build/loops.bin")[..];
        let files = ford.room(loops.len() + address.len())?;
        ford.view(files)
            .copy_from(&[loops, address.as_bytes()].concat());
        let (n, more) = (loops.len() as u32, address.len() as u32);
        ford.visit = ford.call(
            "ford_open",
            &[
                files.at.into(),
                n.into(),
                (files.at + n).into(),
                more.into(),
            ],
        )?;
        ford.call("blood_free", &[files.at.into(), files.bytes.into()])?;
        Ok(ford)
    }

    fn room(&self, bytes: usize) -> Result<Place, JsValue> {
        // WebAssembly hands over a u32 as if it were signed.
        let at = self
            .call("blood_alloc", &[(bytes as u32).into(), 16.into()])?
            .as_f64()
            .unwrap_or(0.) as i64 as u32;
        if at == 0 {
            Err("There isn't enough memory for the scene.".into())
        } else {
            Ok(Place {
                at,
                bytes: bytes as u32,
            })
        }
    }
    fn view(&self, p: Place) -> Uint8Array {
        let memory: WebAssembly::Memory = Reflect::get(&self.module, &"memory".into())
            .unwrap()
            .unchecked_into();
        Uint8Array::new_with_byte_offset_and_length(&memory.buffer(), p.at, p.bytes)
    }
    fn call(&self, name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
        let f: Function = Reflect::get(&self.module, &name.into())?.dyn_into()?;
        f.apply(&JsValue::NULL, &args.iter().collect::<Array>())
    }
    /// A call that can't fail. If it traps, the page stops with the reason in the console.
    fn ask(&self, name: &str, args: &[JsValue]) -> u32 {
        let mut all = vec![self.visit.clone()];
        all.extend_from_slice(args);
        let got = self
            .call(name, &all)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        got.as_f64()
            .map_or(got.is_truthy().into(), |x| x as i64 as u32)
    }
    fn put<T: Pod>(&self, data: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        self.view(Place {
            bytes: bytes.len() as u32,
            ..self.desk
        })
        .copy_from(bytes);
    }
    fn get<T: Pod>(&self, out: &mut [T]) {
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(out);
        self.view(Place {
            bytes: bytes.len() as u32,
            ..self.desk
        })
        .copy_to(bytes);
    }

    pub fn lights(&self) -> Lights {
        let mut out = Lights::zeroed();
        self.call("ford_lights", &[self.desk.at.into()]).unwrap();
        self.get(std::slice::from_mut(&mut out));
        out
    }
    pub fn scenery(&self, balls: &[[f32; 4]]) {
        self.put(balls);
        self.ask(
            "ford_scenery",
            &[self.desk.at.into(), (balls.len() as u32 * 4).into()],
        );
    }
    /// Which of `n` parts of the scenery a view has in it.
    pub fn seen(&self, view: &Lens, n: usize) -> Vec<u8> {
        let mut out = vec![0; n];
        self.put(view);
        let to = self.desk.at + size_of::<Lens>() as u32;
        self.ask(
            "ford_seen",
            &[self.desk.at.into(), 16.into(), to.into(), (n as u32).into()],
        );
        self.view(Place {
            at: to,
            bytes: n as u32,
        })
        .copy_to(&mut out);
        out
    }
    /// Tells of something that the visitor did. True if the browser must leave the key alone.
    pub fn act(&self, what: Act, word: &str, x: f32, y: f32) -> bool {
        self.put(word.as_bytes());
        let n = word.len() as u32;
        self.ask(
            "ford_act",
            &[
                (what as u32).into(),
                self.desk.at.into(),
                n.into(),
                x.into(),
                y.into(),
            ],
        ) != 0
    }
    pub fn panels(&self) -> u32 {
        self.ask("ford_panels", &[])
    }
    /// Moves on to the browser's time. None behind the title.
    pub fn frame(&self, ms: f64, aspect: f32) -> Option<Shot> {
        if self.ask(
            "ford_frame",
            &[ms.into(), aspect.into(), self.desk.at.into()],
        ) == 0
        {
            return None;
        }
        let mut shot = Shot::zeroed();
        self.get(std::slice::from_mut(&mut shot));
        Some(shot)
    }
    pub fn pose(&self, figure: usize, out: &mut [f32; POSE]) {
        self.ask(
            "ford_pose",
            &[
                (figure as u32).into(),
                self.desk.at.into(),
                (POSE as u32).into(),
            ],
        );
        self.get(&mut out[..]);
    }
    /// The corners of the last frame's spells.
    pub fn air(&self, out: &mut Vec<f32>) {
        let n = self.ask("ford_air", &[self.desk.at.into(), (AIR as u32).into()]);
        out.resize(n as usize, 0.);
        self.get(&mut out[..]);
    }
}
