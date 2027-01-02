//! One room: its connections, its clock and its password. What is said over them goes to Blood and back.
use crate::keep::{Keep, Word};
use crate::ledger::{Outcome, Player};
use crate::say::{clean, hash, refused, same, who, Entry, Hello, Open};
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::time::Duration;
use worker::*;

/// Connections to one room at most, and how long its messages can be.
const WIRES: usize = 32;
const TEXT: usize = 1000;
const BYTES: usize = 64;
/// Lines that wait while it's looked up who someone is.
const EARLY: usize = 20;
/// Messages in one second from one connection. A player sends about 40.
const CHATTER: u32 = 200;
/// Wrong passwords, after which the room is shut to everyone for a minute.
const GUESSES: u32 = 20;
const MINUTE: f64 = 60_000.0;
/// Milliseconds between two looks at the clock, in a match and at the table.
const STEP: u64 = 15;
const IDLE: u64 = 500;
/// Milliseconds between two words to the hall, and how long an opened room waits for its first guest.
const TELL: f64 = 15_000.0;
const WAIT: f64 = 60_000.0;

struct Wire {
    ws: WebSocket,
    /// Whether it has said hello and been let in.
    met: bool,
    /// What it said while it was looked up who it is. None before its hello.
    early: Option<Vec<String>>,
    second: f64,
    said: u32,
}

struct Inside {
    id: String,
    name: String,
    password: Option<[u8; 32]>,
    owner: f64,
    rules: String,
    keep: Keep,
    wires: HashMap<u32, Wire>,
    opened: f64,
    visited: bool,
    told: f64,
    wrong: (f64, u32),
    /// Something changed that the list should show.
    news: bool,
}

type Shared = Rc<RefCell<Option<Inside>>>;

#[durable_object]
pub struct Room {
    state: State,
    env: Env,
    inside: AssertUnwindSafe<Shared>,
}

fn now() -> f64 {
    Date::now().as_millis() as f64
}

/// A seed that JavaScript's numbers can hold.
fn seed() -> f64 {
    let mut b = [0u8; 8];
    let _ = getrandom::fill(&mut b);
    (u64::from_le_bytes(b) >> 11) as f64
}

impl Inside {
    /// Sends what the room has written.
    fn post(&mut self) -> Result<()> {
        for (to, word) in self.keep.mail()? {
            let Some(w) = self.wires.get(&to) else { continue };
            // One that is broken will be told of soon.
            let _ = match word {
                Word::Text(t) => w.ws.send_with_str(t),
                Word::Bytes(b) => w.ws.send_with_bytes(b),
            };
        }
        Ok(())
    }

    fn drop_wire(&mut self, n: u32) -> Result<()> {
        if self.wires.remove(&n).is_some_and(|w| w.met) {
            self.keep.hang_up(n, now())?;
            self.news = true;
        }
        Ok(())
    }

    /// Tells a connection why, and ends it.
    fn send_off(&mut self, n: u32, code: u16, why: &str) -> Result<()> {
        if let Some(w) = self.wires.get(&n) {
            let _ = w.ws.send_with_str(serde_json::json!({ "refused": why }).to_string());
            let _ = w.ws.close(Some(code), Some(why));
        }
        self.drop_wire(n)
    }

    /// Takes a hello, and returns it if it's still to be looked up whose it is.
    fn greet(&mut self, n: u32, text: &str) -> Result<Option<Hello>> {
        let Ok(hello) = serde_json::from_str::<Hello>(text) else {
            return self.send_off(n, 4000, "say hello first").map(|()| None);
        };
        if hello.rules != self.rules {
            return self.send_off(n, 4001, "another version of the game").map(|()| None);
        }
        let t = now();
        if t > self.wrong.0 + MINUTE {
            self.wrong = (t, 0);
        }
        // A program comes with the code of its seat, which is worth more than the password.
        let code = hello.key.strip_prefix("agent ");
        if (self.password.is_some() || code.is_some()) && self.wrong.1 >= GUESSES {
            return self.send_off(n, 4003, "too many wrong guesses, wait a minute").map(|()| None);
        }
        if let Some(code) = code {
            if !self.keep.link(n, code)? {
                self.wrong.1 += 1;
                return self.send_off(n, 4004, "no seat here has that code").map(|()| None);
            }
            if let Some(w) = self.wires.get_mut(&n) {
                w.met = true;
            }
            self.news = true;
            self.post()?;
            return Ok(None);
        }
        if let Some(p) = &self.password
            && !same(p, &hash(&hello.password))
        {
            self.wrong.1 += 1;
            return self.send_off(n, 4003, "the password is wrong").map(|()| None);
        }
        if let Some(w) = self.wires.get_mut(&n) {
            w.early = Some(vec![]);
        }
        Ok(Some(hello))
    }

    /// Lets someone in, unless they have hung up meanwhile, and does what they have said since their hello.
    fn admit(&mut self, n: u32, player: Option<Player>) -> Result<()> {
        let Some(player) = player else { return self.send_off(n, 4004, "sign in first") };
        if player.name.is_empty() {
            return self.send_off(n, 4005, "choose a username first");
        }
        let Some(w) = self.wires.get_mut(&n) else { return Ok(()) };
        w.met = true;
        let early = w.early.take().unwrap_or_default();
        (self.visited, self.news) = (true, true);
        self.keep.connect(n, player.id, &player.name)?;
        for line in early {
            self.keep.hear(n, &line, seed(), now())?;
        }
        self.post()
    }

    /// Takes a message. Returns a hello that is still to be looked up.
    fn listen(&mut self, n: u32, message: WebSocketIncomingMessage) -> Result<Option<Hello>> {
        let t = now();
        let Some(w) = self.wires.get_mut(&n) else { return Ok(None) };
        if t > w.second + 1000.0 {
            (w.second, w.said) = (t, 0);
        }
        w.said += 1;
        if w.said > CHATTER {
            return self.send_off(n, 4008, "too many messages").map(|()| None);
        }
        match message {
            WebSocketIncomingMessage::String(s) if s.len() > TEXT => self.send_off(n, 1009, "that's too long")?,
            WebSocketIncomingMessage::String(s) if w.met => {
                self.keep.hear(n, &s, seed(), t)?;
                self.news = true;
                self.post()?;
            }
            WebSocketIncomingMessage::String(s) => match &mut w.early {
                None => return self.greet(n, &s),
                Some(lines) if lines.len() < EARLY => lines.push(s),
                Some(_) => self.send_off(n, 4008, "too many messages")?,
            },
            WebSocketIncomingMessage::Binary(b) if w.met && b.len() <= BYTES => self.keep.take(n, &b)?,
            WebSocketIncomingMessage::Binary(_) => self.send_off(n, 4000, "say hello first")?,
        }
        Ok(None)
    }

    fn entry(&self) -> Result<Entry> {
        Ok(Entry { id: self.id.clone(), name: self.name.clone(), locked: self.password.is_some(), rules: self.rules.clone(), owner: Some(self.owner), now: self.keep.shown()? })
    }
}

/// What a look at the clock leads to.
enum Turn {
    /// Nobody is left in the room of this name.
    Close(String),
    /// On, after so many milliseconds, and perhaps with a word to the hall first, and one to the ledger.
    On(u64, Option<String>, Option<String>),
}

impl Inside {
    fn turn(&mut self) -> Result<Turn> {
        let t = now();
        self.keep.clock(t)?;
        self.post()?;
        let state = self.keep.state()?;
        if state == 0 && self.wires.is_empty() && (self.visited || t > self.opened + WAIT) {
            return Ok(Turn::Close(self.id.clone()));
        }
        let mut word = None;
        if self.news || t > self.told + TELL {
            (self.news, self.told) = (false, t);
            word = Some(serde_json::to_string(&self.entry()?)?);
        }
        let mut deeds = None;
        if let Some(people) = self.keep.result()? {
            let people = serde_json::from_str(&people)?;
            deeds = Some(serde_json::to_string(&Outcome { id: format!("{} {t}", self.id), people })?);
        }
        Ok(Turn::On(if state == 2 { STEP } else { IDLE }, word, deeds))
    }
}

async fn tell_hall(env: Env, req: Request) -> Result<()> {
    env.durable_object("HALL")?.get_by_name("hall")?.fetch_with_request(req).await.map(|_| ())
}

/// Has a match count. It's tried again for a while, as nobody else knows what it came to.
async fn tell_ledger(env: Env, body: String) {
    for wait in [0u64, 2, 10, 30] {
        Delay::from(Duration::from_secs(wait)).await;
        let sent = async {
            let say = Request::new_with_init("https://ledger/outcome", RequestInit::new().with_method(Method::Post).with_body(Some(body.as_str().into())))?;
            env.durable_object("LEDGER")?.get_by_name("ledger")?.fetch_with_request(say).await
        };
        match sent.await {
            Ok(r) if r.status_code() < 300 => return,
            Ok(r) => console_error!("a match wasn't counted: {}", r.status_code()),
            Err(e) => console_error!("a match wasn't counted: {e}"),
        }
    }
}

/// Keeps the room's time until nobody is left in it.
async fn run(inside: Shared, env: Env) -> Result<()> {
    loop {
        let turn = match inside.borrow_mut().as_mut() {
            Some(r) => r.turn()?,
            None => return Ok(()),
        };
        match turn {
            Turn::Close(id) => {
                inside.borrow_mut().take();
                return tell_hall(env, Request::new(&format!("https://hall/{id}"), Method::Delete)?).await;
            }
            Turn::On(pause, word, deeds) => {
                if let Some(body) = deeds {
                    wasm_bindgen_futures::spawn_local(tell_ledger(env.clone(), body));
                }
                if let Some(body) = word {
                    let say = Request::new_with_init("https://hall/room", RequestInit::new().with_method(Method::Post).with_body(Some(body.into())))?;
                    let env = env.clone();
                    // The match doesn't wait for the hall, which hears it again soon if this is lost.
                    wasm_bindgen_futures::spawn_local(async move {
                        if let Err(e) = tell_hall(env, say).await {
                            console_warn!("the hall wasn't told: {e}");
                        }
                    });
                }
                Delay::from(Duration::from_millis(pause)).await;
            }
        }
    }
}

impl Room {
    fn wire_of(&self, ws: &WebSocket) -> Option<u32> {
        self.state.get_tags(ws).first()?.parse().ok()
    }
}

impl DurableObject for Room {
    fn new(state: State, env: Env) -> Self {
        Self { state, env, inside: AssertUnwindSafe(Rc::new(RefCell::new(None))) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let path = req.path();
        if let Some(id) = path.strip_prefix("/open/") {
            let open: Open = req.json().await?;
            let name = clean(&open.name);
            if name.is_empty() || open.password.len() > 100 {
                return Ok(refused(400, "a room needs a name of up to 24 plain letters, and a password has up to 100"));
            }
            if self.inside.borrow().is_some() {
                return Ok(refused(409, "that room is open already"));
            }
            let keep = Keep::open()?;
            let t = now();
            let room = Inside {
                id: id.into(),
                name,
                owner: open.owner,
                password: (!open.password.is_empty()).then(|| hash(&open.password)),
                rules: keep.rules()?,
                keep,
                wires: HashMap::new(),
                opened: t,
                visited: false,
                told: 0.0,
                wrong: (0.0, 0),
                news: true,
            };
            *self.inside.borrow_mut() = Some(room);
            let (inside, env) = (self.inside.0.clone(), self.env.clone());
            wasm_bindgen_futures::spawn_local(async move {
                if let Err(e) = run(inside.clone(), env).await {
                    console_error!("a room has ended: {e}");
                    if let Some(r) = inside.borrow_mut().take() {
                        for w in r.wires.values() {
                            let _ = w.ws.close(Some(1011), Some("the room broke down"));
                        }
                    }
                }
            });
            return Response::from_json(&serde_json::json!({ "id": id }));
        }
        let mut held = self.inside.borrow_mut();
        let Some(r) = held.as_mut() else { return Ok(refused(404, "that room has closed")) };
        if r.wires.len() >= WIRES {
            return Ok(refused(503, "that room is full"));
        }
        let pair = WebSocketPair::new()?;
        let n = (1..).find(|n| !r.wires.contains_key(n)).unwrap_or(1);
        self.state.accept_websocket_with_tags(&pair.server, &[&n.to_string()]);
        r.wires.insert(n, Wire { ws: pair.server, met: false, early: None, second: now(), said: 0 });
        Response::from_websocket(pair.client)
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let Some(n) = self.wire_of(&ws) else { return Ok(()) };
        let hello = match self.inside.borrow_mut().as_mut() {
            Some(r) => r.listen(n, message)?,
            None => return ws.close(Some(1012), Some("the room has closed")),
        };
        let Some(hello) = hello else { return Ok(()) };
        // The room goes on while this is looked up.
        let player = who(&self.env, &hello.key, &hello.name).await?;
        match self.inside.borrow_mut().as_mut() {
            Some(r) => r.admit(n, player),
            None => Ok(()),
        }
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _clean: bool) -> Result<()> {
        if let (Some(n), Some(r)) = (self.wire_of(&ws), self.inside.borrow_mut().as_mut()) {
            r.drop_wire(n)?;
        }
        Ok(())
    }

    async fn websocket_error(&self, ws: WebSocket, _error: Error) -> Result<()> {
        if let (Some(n), Some(r)) = (self.wire_of(&ws), self.inside.borrow_mut().as_mut()) {
            r.drop_wire(n)?;
        }
        Ok(())
    }
}
