//! The page: fetches the game and its files, answers what the game asks of its host, and runs its frames.
use crate::{abi::*, draw::Host, online, phone};
use bytemuck::{Pod, Zeroable};
use glow::HasContext;
use js_sys::{Array, Function, Object, Reflect, Uint8Array, WebAssembly};
use std::{cell::{Cell, RefCell}, collections::VecDeque, rc::Rc};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, convert::FromWasmAbi};
use wasm_bindgen_futures::JsFuture;
use web_sys::*;

const FILES: &str = include_str!(concat!(env!("OUT_DIR"), "/files.txt"));
/// Where the browser keeps the player's name.
const NAME: &str = "ashen-banners-name";
const RATE: f32 = 48000.;
/// Frames of sound made at a time, and how many seconds are kept in hand.
const BLOCK: u32 = 1024;
const AHEAD: f64 = 0.10;

pub fn window() -> Window {
    web_sys::window().unwrap()
}
pub fn document() -> Document {
    window().document().unwrap()
}
pub fn text(e: &JsValue) -> String {
    e.as_string().or_else(|| Reflect::get(e, &"message".into()).ok()?.as_string()).unwrap_or_else(|| format!("{e:?}"))
}

/// Whether the browser can hold the pointer for the game.
fn holds_pointers() -> bool {
    Reflect::has(&document(), &"exitPointerLock".into()).unwrap_or(false)
}

/// Shows words over the picture, or takes them away.
fn say(what: &str) {
    let e = document().get_element_by_id("status").unwrap();
    e.set_text_content(Some(what));
    let _ = e.class_list().toggle_with_force("hidden", what.is_empty());
}

type Frame = RefCell<Option<Closure<dyn FnMut(f64)>>>;

pub struct Page {
    host: RefCell<Host>,
    /// The page in Blood, once it runs, and whether the game wants the pointer for looking around.
    handle: RefCell<JsValue>,
    want: Cell<bool>,
    pub canvas: HtmlCanvasElement,
    /// The game's exports, once it runs.
    game: RefCell<Option<Object>>,
    trouble: RefCell<Option<String>>,
}

impl Page {
    pub fn handle(&self) -> JsValue {
        self.handle.borrow().clone()
    }
    /// How large the picture is, in the measure of the mouse.
    pub fn size(&self) -> (i32, i32) {
        (self.canvas.client_width().max(1), self.canvas.client_height().max(1))
    }
    fn memory(&self) -> JsValue {
        let game = self.game.borrow();
        let memory: WebAssembly::Memory = Reflect::get(game.as_ref().unwrap(), &"memory".into()).unwrap().unchecked_into();
        memory.buffer()
    }
    fn bytes(&self, at: u32, n: u32) -> Uint8Array {
        Uint8Array::new_with_byte_offset_and_length(&self.memory(), at, n)
    }
    /// Copies a slice that the game passed: its address, then its length.
    fn read<T: Pod>(&self, args: &Array, k: u32) -> Vec<T> {
        let mut out = vec![T::zeroed(); num(args, k + 1) as usize];
        let to: &mut [u8] = bytemuck::cast_slice_mut(&mut out);
        if !to.is_empty() {
            self.bytes(num(args, k), to.len() as u32).copy_to(to);
        }
        out
    }
    pub fn call(&self, name: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
        let f: Function = Reflect::get(self.game.borrow().as_ref().unwrap(), &name.into())?.dyn_into()?;
        f.apply(&JsValue::NULL, &args.iter().collect())
    }

    /// Tells the game of something that the player did. True if the browser must leave it alone.
    fn act(&self, what: Act, code: &str, writes: &str, x: f32, y: f32) -> bool {
        let words = [code.as_bytes(), writes.as_bytes()].concat();
        let (n, more) = (code.len() as u32, writes.len() as u32);
        let told = self.room(n + more, |at, _| {
            self.bytes(at, n + more).copy_from(&words);
            let handle = self.handle.borrow().clone();
            self.call("play_act", &[handle, (what as u32).into(), at.into(), n.into(), (at + n).into(), more.into(), x.into(), y.into()])
        });
        told.is_ok_and(|taken| taken.is_truthy())
    }

    /// Some of the game's memory for as long as `f` takes, which gets its address and its length.
    fn room<T>(&self, n: u32, f: impl FnOnce(u32, JsValue) -> Result<T, JsValue>) -> Result<T, JsValue> {
        let size = JsValue::from(n.max(1));
        let at = self.call("blood_alloc", &[size.clone(), 16.into()])?;
        let place = at.as_f64().unwrap_or(0.) as i64 as u32;
        if place == 0 {
            return Err("there is no memory left".into());
        }
        let done = f(place, at.clone());
        self.call("blood_free", &[at, size])?;
        done
    }
    /// Lends the game some bytes for a call.
    pub fn lend(&self, what: &[u8], f: impl FnOnce(JsValue, JsValue) -> Result<JsValue, JsValue>) -> Result<(), JsValue> {
        let n = what.len() as u32;
        self.room(n, |place, at| {
            self.bytes(place, n).copy_from(what);
            f(at, n.into()).map(|_| ())
        })
    }
    /// Has a call of the game write `n` bytes, and returns them.
    pub fn borrow_out(&self, n: u32, f: impl FnOnce(JsValue, JsValue) -> Result<JsValue, JsValue>) -> Result<Vec<u8>, JsValue> {
        self.room(n, |place, at| {
            f(at, n.into())?;
            Ok(self.bytes(place, n).to_vec())
        })
    }

    fn globals(&self, args: &Array) -> Globals {
        let mut g = Globals::zeroed();
        self.bytes(num(args, 0), size_of::<Globals>() as u32).copy_to(bytemuck::bytes_of_mut(&mut g));
        g
    }

    /// Everything in game/native/host.h that the game calls. See there for the arguments.
    fn answer(&self, name: &str, a: &Array) -> i32 {
        let n = |k| num(a, k);
        let mut host = self.host.borrow_mut();
        match name {
            "ab_mesh" => {
                let v = self.verts(a, 1, MESH_VERT);
                host.mesh(n(0), &v, self.read(a, 3))
            }
            "ab_model" => {
                let v = self.verts(a, 2, MODEL_VERT);
                host.model(n(0), n(1), &v, self.read(a, 4))
            }
            "ab_paint" => return host.paint(n(0), n(1) as usize, n(2), n(3), n(4), &self.read::<u8>(a, 5)),
            "ab_dress" => host.dress(n(0), n(1), real(a, 2)),
            "ab_painted" => host.painted(n(0)),
            "ab_cutout" => host.cutout(n(0)),
            "ab_texture" => host.slot(n(0), n(1), n(2), n(3), &self.read::<u8>(a, 4)),
            "ab_grab" => {
                let on = n(0) != 0;
                self.want.set(on);
                // Phones have no pointer, and no words for it either.
                if !holds_pointers() {
                } else if on {
                    self.canvas.request_pointer_lock();
                } else {
                    document().exit_pointer_lock();
                }
            }
            "ab_full" if n(0) != 0 => {
                let _ = document().document_element().unwrap().request_fullscreen();
            }
            "ab_full" if document().fullscreen_element().is_some() => document().exit_fullscreen(),
            "ab_scenery" => host.scenery(&self.globals(a), &self.read(a, 1), self.read(a, 3), &self.read(a, 5), &self.read(a, 7)),
            "ab_present" => {
                let quads: Vec<[f32; 16]> = self.read(a, 6);
                let g = self.globals(a);
                let drawn = host.present(&g, &self.read(a, 1), &self.read(a, 3), n(5) as usize, quads.concat(), &self.read(a, 8), &self.read(a, 10));
                if let Err(e) = drawn {
                    *self.trouble.borrow_mut() = Some(e);
                    return -1;
                }
            }
            "ab_keep" => {
                // A browser may refuse, in a private window for one. Then the name lasts as long as the page.
                if let Ok(Some(s)) = window().local_storage() {
                    let _ = s.set_item(NAME, &String::from_utf8_lossy(&self.read::<u8>(a, 0)));
                }
            }
            "ab_keep_session" => online::keep(&String::from_utf8_lossy(&self.read::<u8>(a, 0))),
            _ => {}
        }
        0
    }
    /// Vertices as bytes, since a mesh keeps them as they are.
    fn verts(&self, a: &Array, k: u32, size: usize) -> Vec<u8> {
        self.bytes(num(a, k), num(a, k + 1) * size as u32).to_vec()
    }
}

fn real(args: &Array, k: u32) -> f32 {
    args.get(k).as_f64().unwrap() as f32
}
/// WebAssembly hands over a u32 as if it were signed.
fn num(args: &Array, k: u32) -> u32 {
    args.get(k).as_f64().unwrap() as i64 as u32
}

/// Adds a file to the pack that `play.open` reads.
fn pack(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    out.extend((name.len() as u32).to_le_bytes());
    out.extend(name.as_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
}

/// Lets the page do other things for a while.
async fn wait(ms: i32) -> Result<(), JsValue> {
    let pause = js_sys::Promise::new(&mut |done, _| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, ms);
    });
    JsFuture::from(pause).await.map(|_| ())
}

/// A file on its way, with where to ask for it again.
struct Asked(String, JsFuture);

fn ask(name: &str) -> Asked {
    let url = format!("{name}?{}", env!("GAME_STAMP"));
    let answer = JsFuture::from(window().fetch_with_str(&url));
    Asked(url, answer)
}

async fn arrived(answer: JsFuture) -> Result<Uint8Array, JsValue> {
    let r: Response = answer.await?.dyn_into()?;
    if !r.ok() {
        return Err(format!("{} gave {}", r.url(), r.status()).into());
    }
    Ok(Uint8Array::new(&JsFuture::from(r.array_buffer()?).await?))
}

/// Waits for a file, and asks again twice if the line drops.
async fn fetch(Asked(url, first): Asked) -> Result<Uint8Array, JsValue> {
    let mut got = arrived(first).await;
    for _ in 0..2 {
        if got.is_err() {
            wait(500).await?;
            got = arrived(window().fetch_with_str(&url).into()).await;
        }
    }
    got
}

async fn portrait(page: &Page, handle: JsValue, id: u32) -> Result<(), JsValue> {
    let data = fetch(ask(&format!("assets/portraits/{id}.abm"))).await?;
    let size = data.length();
    let at = page.call("blood_alloc", &[size.into(), 16.into()])?;
    let place = at.as_f64().unwrap() as i64 as u32;
    if place == 0 {
        return Err("No memory for a champion portrait".into());
    }
    page.bytes(place, size).set(&data, 0);
    let result = page.call("play_portrait", &[handle, id.into(), at.clone(), size.into()]);
    page.call("blood_free", &[at, size.into()])?;
    if result?.is_falsy() {
        return Err(format!("Could not load portrait {id}").into());
    }
    Ok(())
}

/// Fetches the game's files, packed the way `play.open` reads them.
async fn files() -> Result<Vec<u8>, JsValue> {
    let list: Vec<(usize, &str)> = FILES.lines().map(|l| l.split_once(' ').unwrap()).map(|(n, f)| (n.parse().unwrap(), f)).collect();
    let all: usize = list.iter().map(|f| f.0).sum();
    // A few at a time, taken in turn.
    let mut later = list.iter().map(|(_, f)| ask(f));
    let mut asked: VecDeque<Asked> = later.by_ref().take(5).collect();
    let mut out = Vec::with_capacity(all + list.len() * 64);
    for (_, name) in &list {
        say(&format!("Loading {} of {} MB", out.len() / 1_000_000, all / 1_000_000));
        asked.extend(later.next());
        let data = fetch(asked.pop_front().unwrap()).await?;
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(data.length().to_le_bytes());
        let from = out.len();
        out.resize(from + data.length() as usize, 0);
        data.copy_to(&mut out[from..]);
    }
    if let Ok(Some(name)) = window().local_storage().and_then(|s| s.map_or(Ok(None), |s| s.get_item(NAME))) {
        pack(&mut out, "name.txt", name.as_bytes());
    }
    if let Some(session) = online::kept() {
        pack(&mut out, "session.txt", session.as_bytes());
    }
    Ok(out)
}

pub fn on<E: FromWasmAbi + 'static>(target: &EventTarget, name: &str, f: impl FnMut(E) + 'static) {
    let f = Closure::<dyn FnMut(E)>::new(f);
    // Not passive, so that a wheel or a key can be kept from the browser.
    let options = Object::new();
    let _ = Reflect::set(&options, &"passive".into(), &false.into());
    let add: Function = Reflect::get(target, &"addEventListener".into()).unwrap().unchecked_into();
    add.call3(target, &name.into(), f.as_ref(), &options).unwrap();
    f.forget();
}

/// What the player does, as `act` in play/keys.blood numbers it.
#[derive(Clone, Copy)]
enum Act {
    KeyDown,
    KeyAgain,
    KeyUp,
    KeysLost,
    Click,
    RightClick,
    LetGo,
    Turn,
    Point,
    Wheel,
    PointerLost,
}

fn listen(page: &Rc<Page>) {
    let locked = || document().pointer_lock_element().is_some();
    let p = page.clone();
    on(&window(), "keydown", move |e: KeyboardEvent| {
        if e.meta_key() || e.ctrl_key() || e.alt_key() {
            return;
        }
        // A field of the page's own writes by itself. See `phone`.
        let own = e.target().is_some_and(|t| t.is_instance_of::<HtmlInputElement>());
        if own && !matches!(e.key().as_str(), "Enter" | "Escape" | "Tab") {
            return;
        }
        // Phones name the key and not where it lies.
        let (code, writes) = if own { (e.key(), String::new()) } else { (e.code(), e.key()) };
        if p.act(if e.repeat() { Act::KeyAgain } else { Act::KeyDown }, &code, &writes, 0., 0.) {
            e.prevent_default();
        }
    });
    let p = page.clone();
    on(&window(), "keyup", move |e: KeyboardEvent| {
        p.act(Act::KeyUp, &e.code(), "", 0., 0.);
        p.act(Act::KeyUp, &e.key(), "", 0., 0.);
    });
    // Safari only pastes outside of a text field for a page that says it takes it.
    on(&document(), "beforepaste", |e: Event| e.prevent_default());
    let p = page.clone();
    on(&document(), "paste", move |e: ClipboardEvent| {
        if e.target().is_some_and(|t| t.is_instance_of::<HtmlInputElement>()) {
            return;
        }
        let Some(text) = e.clipboard_data().and_then(|d| d.get_data("text/plain").ok()) else { return };
        let mut taken = false;
        let _ = p.lend(text.as_bytes(), |at, n| {
            let done = p.call("play_paste", &[p.handle.borrow().clone(), at, n])?;
            taken = done.is_truthy();
            Ok(done)
        });
        if taken {
            e.prevent_default();
        }
    });
    let tell = |what| {
        let p = page.clone();
        move || p.act(what, "", "", 0., 0.)
    };
    let (lost, let_go) = (tell(Act::KeysLost), tell(Act::LetGo));
    on(&window(), "blur", move |_: Event| {
        lost();
    });
    on(&window(), "mouseup", move |_: MouseEvent| {
        let_go();
    });
    let p = page.clone();
    on(&page.canvas, "mousedown", move |e: MouseEvent| {
        e.prevent_default();
        // A browser may refuse the pointer right after Escape. Then the next click only takes it back.
        if p.want.get() && !locked() && holds_pointers() {
            p.canvas.request_pointer_lock();
        } else if e.button() == 2 || e.ctrl_key() {
            p.act(Act::RightClick, "", "", 0., 0.);
        } else if e.button() == 0 {
            p.act(Act::Click, "", "", 0., 0.);
        }
    });
    let p = page.clone();
    on(&window(), "mousemove", move |e: MouseEvent| {
        if locked() {
            p.act(Act::Turn, "", "", e.movement_x() as f32, e.movement_y() as f32);
        } else {
            p.act(Act::Point, "", "", e.client_x() as f32, e.client_y() as f32);
        }
    });
    let p = page.clone();
    on(&page.canvas, "wheel", move |e: WheelEvent| {
        e.prevent_default();
        let notches = if e.delta_mode() == 0 { e.delta_y() / 100. } else { e.delta_y() / 3. };
        p.act(Act::Wheel, "", "", 0., -notches as f32);
    });
    on(&page.canvas, "contextmenu", |e: Event| e.prevent_default());
    let p = page.clone();
    on(&document(), "pointerlockchange", move |_: Event| {
        if p.want.get() && !locked() {
            p.act(Act::PointerLost, "", "", 0., 0.);
        }
    });
    on(&page.canvas, "webglcontextlost", |_: Event| say("The GPU stopped drawing. Reload the page to go on."));
}

/// Plays what the game mixes, a block after another. Browsers keep it silent until the first click or key.
struct Sound {
    ctx: AudioContext,
    until: f64,
    at: u32,
    owed: f64,
}

impl Sound {
    fn new(page: &Page) -> Option<Self> {
        let options = AudioContextOptions::new();
        options.set_sample_rate(RATE);
        let ctx = AudioContext::new_with_context_options(&options).ok()?;
        for name in ["keydown", "mousedown"] {
            let ctx = ctx.clone();
            on(&window(), name, move |_: Event| {
                if ctx.state() == AudioContextState::Suspended {
                    let _ = ctx.resume();
                }
            });
        }
        let at = page.call("blood_alloc", &[(BLOCK * 8).into(), 16.into()]).ok()?.as_f64()? as i64 as u32;
        (at != 0).then_some(Self { ctx, until: 0., at, owed: 0. })
    }
    fn block(&self, page: &Page, handle: &JsValue) -> Result<Vec<f32>, JsValue> {
        page.call("play_sound", &[handle.clone(), self.at.into(), (BLOCK * 2).into()])?;
        let mut lr = vec![0f32; BLOCK as usize * 2];
        page.bytes(self.at, BLOCK * 8).copy_to(bytemuck::cast_slice_mut(&mut lr));
        Ok(lr)
    }
    fn keep_up(&mut self, page: &Page, handle: &JsValue, dt: f64) -> Result<(), JsValue> {
        let long = BLOCK as f64 / RATE as f64;
        if self.ctx.state() != AudioContextState::Running {
            // Nobody is listening, but the band keeps time.
            self.owed = (self.owed + dt).min(0.2);
            while self.owed > long {
                self.owed -= long;
                self.block(page, handle)?;
            }
            return Ok(());
        }
        let now = self.ctx.current_time();
        if self.until < now {
            self.until = now + 0.03;
        }
        while self.until < now + AHEAD {
            let lr = self.block(page, handle)?;
            let buffer = self.ctx.create_buffer(2, BLOCK, RATE)?;
            for side in 0..2 {
                let one: Vec<f32> = lr.iter().skip(side).step_by(2).copied().collect();
                buffer.copy_to_channel(&one, side as i32)?;
            }
            let source = self.ctx.create_buffer_source()?;
            source.set_buffer(Some(&buffer));
            source.connect_with_audio_node(&self.ctx.destination())?;
            source.start_with_when(self.until)?;
            self.until += long;
        }
        Ok(())
    }
}

fn context(canvas: &HtmlCanvasElement) -> Result<glow::Context, JsValue> {
    let how = WebGlContextAttributes::new();
    how.set_alpha(false);
    how.set_antialias(false);
    how.set_depth(false);
    let ctx = canvas.get_context_with_context_options("webgl2", &how)?.ok_or("The game needs WebGL 2, which this browser doesn't offer.")?;
    let g = glow::Context::from_webgl2_context(ctx.dyn_into()?);
    // Asking for the list also turns the extensions on.
    if !g.supported_extensions().contains("EXT_color_buffer_float") {
        return Err("The game needs a GPU that can draw in floating point. Turn on hardware acceleration in the browser's settings.".into());
    }
    Ok(g)
}

fn random() -> u32 {
    (js_sys::Math::random() * u32::MAX as f64) as u32
}

pub async fn run() -> Result<(), JsValue> {
    let canvas: HtmlCanvasElement = document().get_element_by_id("view").unwrap().dyn_into()?;
    let g = context(&canvas)?;
    say("Loading");
    let game = ask("game.wasm");
    let files = files().await?;
    let game = fetch(game).await?;
    say("Raising the battlefield");
    // Lets the words appear before the work that holds the page up.
    wait(50).await?;
    let page = Rc::new(Page {
        host: Host::new(g).map_err(|e| JsValue::from(format!("The shaders don't compile here. {e}")))?.into(),
        handle: JsValue::UNDEFINED.into(),
        want: false.into(),
        canvas,
        game: None.into(),
        trouble: None.into(),
    });
    // The module names what it needs of the host. Each becomes a function that passes all its arguments on.
    let module = WebAssembly::Module::new(&game)?;
    let env = Object::new();
    for import in WebAssembly::Module::imports(&module) {
        let name = Reflect::get(&import, &"name".into())?.as_string().unwrap();
        let (p, key) = (page.clone(), JsValue::from(&name));
        let answer = Closure::<dyn Fn(JsValue, JsValue, Array) -> i32>::new(move |_, _, args: Array| p.answer(&name, &args));
        let handler = Object::new();
        Reflect::set(&handler, &"apply".into(), answer.as_ref())?;
        answer.forget();
        Reflect::set(&env, &key, &js_sys::Proxy::new(&Function::new_no_args(""), &handler))?;
    }
    let imports = Object::new();
    Reflect::set(&imports, &"env".into(), &env)?;
    let instance = WebAssembly::Instance::new(&module, &imports)?;
    *page.game.borrow_mut() = Some(instance.exports());
    page.call("__wasm_call_ctors", &[])?;

    let size = files.len() as u32;
    let at = page.call("blood_alloc", &[size.into(), 16.into()])?;
    let place = at.as_f64().unwrap() as i64 as u32;
    if place == 0 {
        return Err("There isn't enough memory for the game.".into());
    }
    page.bytes(place, size).copy_from(&files);
    drop(files);
    let query = window().location().search()?;
    let watch = query.strip_prefix("?watch=").and_then(|s| s.parse::<u32>().ok());
    let seed = watch.unwrap_or_else(random);
    let handle = page.call("play_open", &[at.clone(), size.into(), seed.into(), watch.is_some().into()])?;
    page.call("blood_free", &[at, size.into()])?;
    if handle.loose_eq(&0.into()) {
        return Err("One of the game's files is missing or damaged.".into());
    }
    *page.handle.borrow_mut() = handle.clone();
    listen(&page);
    phone::fingers(&page);
    let keyboard = phone::Keyboard::new(&page)?;
    let mut sound = Sound::new(&page);
    let line = online::Line::new(page.clone(), handle.clone());
    let mut last = 0.;
    let mut shown = 0u64;
    let mut requested = [false; 6];
    let next = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let again = next.clone();
    let next_frame = |f: &Frame| {
        window().request_animation_frame(f.borrow().as_ref().unwrap().as_ref().unchecked_ref()).unwrap();
    };
    *next.borrow_mut() = Some(Closure::new(move |ms: f64| {
        let dt = if last > 0. { (ms - last) / 1000. } else { 1. / 60. };
        last = ms;
        let (w, h) = page.size();
        let scale = window().device_pixel_ratio();
        let px = ((w as f64 * scale) as i32, (h as f64 * scale) as i32);
        {
            let mut host = page.host.borrow_mut();
            // A long gap is a page that was hidden, not a slow GPU.
            if dt < 0.5 {
                host.pace.keep(dt * 1000.);
            }
            if host.size != px {
                host.size = px;
                page.canvas.set_width(px.0 as u32);
                page.canvas.set_height(px.1 as u32);
            }
        }
        let full = document().fullscreen_element().is_some();
        let drawn = page.call("play_frame", &[handle.clone(), random().into(), dt.into(), w.into(), h.into(), full.into()]);
        keyboard.follow();
        if let Err(e) = line.carry() {
            console::error_1(&e);
        }
        let sounded = sound.as_mut().map_or(Ok(()), |s| s.keep_up(&page, &handle, dt));
        // Only fetch the chosen champion. Keep drawing the match mesh until the upload completes.
        if shown >= 3
            && let Ok(code) = &drawn
            && let Some(id) = (code.as_f64().unwrap_or_default() as usize).checked_sub(2)
            && let Some(sent) = requested.get_mut(id)
            && !*sent
        {
            *sent = true;
            let (p, h) = (page.clone(), handle.clone());
            wasm_bindgen_futures::spawn_local(async move {
                if let Err(e) = portrait(&p, h, id as u32).await {
                    console::warn_1(&e);
                }
            });
        }
        let ended = match (drawn.and_then(|d| sounded.map(|_| d)), page.trouble.borrow_mut().take()) {
            (_, Some(why)) => Some(why),
            (Err(e), _) => Some(text(&e)),
            (Ok(d), _) => d.is_falsy().then(|| "the picture failed".into()),
        };
        shown += 1;
        // Asking stalls the GPU, so only while the first pictures are drawn.
        let error = if shown <= 3 { page.host.borrow().error() } else { None };
        if let Some(why) = ended.or(error.map(|e| format!("WebGL error {e:#x}"))) {
            console::error_1(&format!("stopped: {why}").into());
            say(&format!("The game stopped: {why}. Reload the page to start again."));
            return;
        }
        if shown == 3 {
            say("");
            console::info_1(&"Temple of the Last Bell is ready".into());
        }
        next_frame(&again);
    }));
    next_frame(&next);
    Ok(())
}

pub fn start() {
    std::panic::set_hook(Box::new(|why| {
        console_error_panic_hook::hook(why);
        say(&format!("The game stopped: {why}. Reload the page to start again."));
    }));
    wasm_bindgen_futures::spawn_local(async {
        if let Err(e) = run().await {
            console::error_1(&e);
            say(&text(&e));
        }
    });
}
