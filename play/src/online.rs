//! Carries what the game says to the server and back. What any of it means is decided in `game/online.blood`, and
//! `play/page.blood` says how it's packed.
use crate::page::{Page, on, text, window};
use js_sys::{ArrayBuffer, Uint8Array};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::*;

const SERVER: &str = "https://ashen.mcpickle.com.au";
/// Where the browser keeps what proves who the player is.
const SESSION: &str = "ashen-banners-session";

const ANSWER: u32 = 0;
const JOINED: u32 = 1;
const TOLD: u32 = 2;
const STEPS: u32 = 3;
const HUNG: u32 = 4;
const NEAR: u32 = 5;
const NEAR_SAID: u32 = 6;
const NEAR_GONE: u32 = 7;

/// Where `headless local` waits, on the player's own computer.
const LOCAL: &str = "ws://127.0.0.1:8177";

/// Only a page on the same computer can be told to use another server, as `server/run.sh` starts one. A link must never
/// be able to send a session elsewhere.
fn server() -> String {
    let at = window().location();
    let here = at.hostname().is_ok_and(|h| h == "localhost" || h == "127.0.0.1");
    let asked = at.search().ok().and_then(|q| q.strip_prefix("?server=").map(str::to_string));
    match asked {
        Some(s) if here => s,
        _ => SERVER.into(),
    }
}

fn store() -> Option<Storage> {
    window().local_storage().ok()?
}

pub fn kept() -> Option<String> {
    store()?.get_item(SESSION).ok()?
}

pub fn keep(session: &str) {
    if let Some(s) = store() {
        // A browser may refuse, in a private window for one. Then it lasts as long as the page.
        let _ = if session.is_empty() { s.remove_item(SESSION) } else { s.set_item(SESSION, session) };
    }
}

#[derive(Clone)]
pub struct Line {
    page: Rc<Page>,
    game: JsValue,
    server: Rc<str>,
    /// The connection to a room, and a number that tells it from those before it.
    room: Rc<RefCell<(u32, Option<WebSocket>)>>,
    /// And the one to a program on this computer.
    near: Rc<RefCell<Option<WebSocket>>>,
}

impl Line {
    pub fn new(page: Rc<Page>, game: JsValue) -> Self {
        Self { page, game, server: server().into(), room: Default::default(), near: Default::default() }
    }

    /// `call` is the number of the call that is answered, and `status` how.
    fn heard(&self, kind: u32, call: u32, status: u32, what: &[u8]) {
        let told = self.page.lend(what, |at, n| self.page.call("play_heard", &[self.game.clone(), kind.into(), call.into(), status.into(), at, n]));
        if let Err(e) = told {
            console::error_1(&e);
        }
    }

    /// Sends what the game has written since the last frame.
    pub fn carry(&self) -> Result<(), JsValue> {
        let n = self.page.call("play_mail", std::slice::from_ref(&self.game))?.as_f64().unwrap_or(0.) as i64 as u32;
        if n == 0 {
            return Ok(());
        }
        let mail = self.page.borrow_out(n, |at, n| self.page.call("play_fetch", &[self.game.clone(), at, n]))?;
        for (kind, what) in posts(&mail) {
            match kind {
                0 => self.ask(String::from_utf8_lossy(what).into_owned()),
                1 => self.join(&String::from_utf8_lossy(what))?,
                4 => self.hang(),
                5 => {
                    // A browser allows this for a moment after a click. What it says is on the screen as well.
                    let _ = window().navigator().clipboard().write_text(&String::from_utf8_lossy(what));
                }
                6 => self.call_near(),
                7 => {
                    if let Some(ws) = self.near.borrow().as_ref().filter(|w| w.ready_state() == WebSocket::OPEN) {
                        ws.send_with_str(&String::from_utf8_lossy(what))?;
                    }
                }
                8 => {
                    if let Some(ws) = self.near.take() {
                        let _ = ws.close();
                    }
                }
                _ => {
                    let room = self.room.borrow();
                    let Some(ws) = room.1.as_ref().filter(|w| w.ready_state() == WebSocket::OPEN) else { continue };
                    if kind == 2 { ws.send_with_str(&String::from_utf8_lossy(what))? } else { ws.send_with_u8_array(what)? }
                }
            }
        }
        Ok(())
    }

    /// Makes a call and brings the answer. One that never arrives has the status 0.
    fn ask(&self, call: String) {
        let line = self.clone();
        spawn_local(async move {
            let (n, call) = call.split_once('\n').unwrap_or_default();
            let (status, body) = line.answer(call).await.unwrap_or_default();
            line.heard(ANSWER, n.parse().unwrap_or(0), status, body.as_bytes());
        });
    }

    async fn answer(&self, call: &str) -> Result<(u32, String), JsValue> {
        let mut parts = call.splitn(3, '\n');
        let (what, session, body) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        let (method, path) = what.split_once(' ').ok_or("a call has a method and a path")?;
        let init = RequestInit::new();
        init.set_method(method);
        init.set_signal(Some(&AbortSignal::timeout_with_u32(10_000)));
        if method == "POST" {
            init.set_body(&body.into());
        }
        let request = Request::new_with_str_and_init(&format!("{}{path}", self.server), &init)?;
        if !session.is_empty() {
            request.headers().set("authorization", &format!("Bearer {session}"))?;
        }
        let r: Response = JsFuture::from(window().fetch_with_request(&request)).await?.dyn_into()?;
        let said = JsFuture::from(r.text()?).await?.as_string().unwrap_or_default();
        Ok((r.status().into(), said))
    }

    /// Calls the program on this computer. The browser may ask the player first, and some never allow it.
    fn call_near(&self) {
        let Ok(ws) = WebSocket::new(LOCAL) else { return self.heard(NEAR_GONE, 0, 0, &[]) };
        let line = self.clone();
        on(&ws, "open", move |_: Event| line.heard(NEAR, 0, 0, &[]));
        let line = self.clone();
        on(&ws, "message", move |e: MessageEvent| {
            line.heard(NEAR_SAID, 0, 0, e.data().as_string().unwrap_or_default().as_bytes());
        });
        let line = self.clone();
        on(&ws, "close", move |_: CloseEvent| line.heard(NEAR_GONE, 0, 0, &[]));
        *self.near.borrow_mut() = Some(ws);
    }

    fn hang(&self) {
        let mut room = self.room.borrow_mut();
        room.0 += 1;
        if let Some(ws) = room.1.take() {
            let _ = ws.close();
        }
    }

    fn join(&self, id: &str) -> Result<(), JsValue> {
        self.hang();
        let ws = WebSocket::new(&format!("{}/api/rooms/{id}/play", self.server.replacen("http", "ws", 1)))?;
        ws.set_binary_type(BinaryType::Arraybuffer);
        let n = self.room.borrow().0;
        self.room.borrow_mut().1 = Some(ws.clone());
        // What an old connection still has to say is for nobody.
        let current = move |l: &Self| l.room.borrow().0 == n;
        let line = self.clone();
        on(&ws, "open", move |_: Event| {
            if current(&line) {
                line.heard(JOINED, 0, 0, &[]);
            }
        });
        let line = self.clone();
        on(&ws, "message", move |e: MessageEvent| {
            if !current(&line) {
                return;
            }
            match e.data().dyn_into::<ArrayBuffer>() {
                Ok(b) => line.heard(STEPS, 0, 0, &Uint8Array::new(&b).to_vec()),
                Err(t) => line.heard(TOLD, 0, 0, text(&t).as_bytes()),
            }
        });
        let line = self.clone();
        on(&ws, "close", move |e: CloseEvent| {
            if current(&line) {
                line.room.borrow_mut().1 = None;
                line.heard(HUNG, 0, 0, why(e.code(), &e.reason()).as_bytes());
            }
        });
        Ok(())
    }
}

/// Why a room ended a connection, in its own words, or nothing if the line just broke.
fn why(code: u16, reason: &str) -> String {
    if (4000..5000).contains(&code) || code == 1009 || code == 1011 || code == 1012 { reason.into() } else { String::new() }
}

/// Takes apart what `play_mail` has packed.
fn posts(mut rest: &[u8]) -> Vec<(u8, &[u8])> {
    let mut out = vec![];
    while let Some((head, tail)) = rest.split_first_chunk::<5>() {
        let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
        let Some((what, left)) = tail.split_at_checked(n) else { break };
        out.push((head[0], what));
        rest = left;
    }
    out
}
