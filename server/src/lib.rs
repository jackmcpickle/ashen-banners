//! The game server on Cloudflare. A `Room` is a Durable Object that holds one table and its match, and the `Hall` is
//! the one that lists them. What happens in a room is decided in Blood: see `net/room.blood`.
mod hall;
mod keep;
mod ledger;
mod room;
mod say;

use ledger::{Board, Naming, Proof, Wish};
use say::{refused, who, Open};
use worker::*;

/// Letters that can't be mistaken for each other, for the address of a room.
const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

fn new_id() -> Result<String> {
    let mut bytes = [0u8; 10];
    getrandom::fill(&mut bytes).map_err(|_| Error::RustError("no randomness".into()))?;
    Ok(bytes.iter().map(|b| LETTERS[(b % 32) as usize] as char).collect())
}

fn is_id(s: &str) -> bool {
    s.len() == 10 && s.bytes().all(|b| LETTERS.contains(&b))
}

fn open_to_all(mut r: Response) -> Result<Response> {
    let h = r.headers_mut();
    h.set("access-control-allow-origin", "*")?;
    h.set("access-control-allow-headers", "authorization, content-type")?;
    h.set("cache-control", "no-store")?;
    Ok(r)
}

/// Rooms that one player can have open.
const ROOMS: f64 = 2.0;

/// The session that a request comes with.
fn session(req: &Request) -> Result<String> {
    Ok(req.headers().get("authorization")?.and_then(|h| h.strip_prefix("Bearer ").map(str::to_string)).unwrap_or_default())
}

async fn ask_ledger(env: &Env, what: &str, body: String) -> Result<Response> {
    let ask = Request::new_with_init(&format!("https://ledger/{what}"), RequestInit::new().with_method(Method::Post).with_body(Some(body.into())))?;
    open_to_all(env.durable_object("LEDGER")?.get_by_name("ledger")?.fetch_with_request(ask).await?.cloned()?)
}

#[event(fetch)]
async fn fetch(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let path = req.path();
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match (req.method(), parts.as_slice()) {
        (Method::Options, _) => open_to_all(Response::empty()?),
        (Method::Get, ["api", "rooms"]) => {
            let hall = env.durable_object("HALL")?.get_by_name("hall")?;
            open_to_all(hall.fetch_with_str("https://hall/rooms").await?.cloned()?)
        }
        (Method::Post, ["api", "code" | "sign-in"]) => {
            let place = req.headers().get("cf-connecting-ip")?.unwrap_or_else(|| "here".into());
            let text = req.text().await?;
            if text.len() > 1000 {
                return open_to_all(refused(400, "that's too long"));
            }
            let body = if parts[1] == "code" {
                serde_json::from_str::<Wish>(&text).and_then(|w| serde_json::to_string(&Wish { place, ..w }))
            } else {
                serde_json::from_str::<Proof>(&text).and_then(|p| serde_json::to_string(&Proof { place, ..p }))
            };
            match body {
                Ok(b) => ask_ledger(&env, parts[1], b).await,
                Err(_) => open_to_all(refused(400, "an email address is missing, or a code")),
            }
        }
        (Method::Get, ["api", "me"]) => ask_ledger(&env, "who", session(&req)?).await,
        (Method::Get, ["api", "leaders"]) => {
            let url = req.url()?;
            let asked = |what: &str| url.query_pairs().any(|(k, v)| (k == "who" || k == "by") && v == what);
            let board = Board { session: session(&req)?, agents: asked("agents"), damage: asked("damage") };
            ask_ledger(&env, "leaders", serde_json::to_string(&board)?).await
        }
        (Method::Post, ["api", "look" | "name"]) => {
            let text = req.text().await?;
            match serde_json::from_str::<Naming>(&text) {
                Ok(n) if n.name.len() <= 100 => {
                    let body = serde_json::to_string(&Naming { session: session(&req)?, ..n })?;
                    ask_ledger(&env, parts[1], body).await
                }
                _ => open_to_all(refused(400, "a name is missing")),
            }
        }
        (Method::Post, ["api", "sign-out"]) => ask_ledger(&env, "sign-out", session(&req)?).await,
        (Method::Post, ["api", "rooms"]) => {
            let Some(owner) = who(&env, &session(&req)?, "guest").await? else {
                return open_to_all(refused(401, "sign in first"));
            };
            let hall = env.durable_object("HALL")?.get_by_name("hall")?;
            let open: f64 = hall.fetch_with_str(&format!("https://hall/owned/{}", owner.id)).await?.json().await?;
            if open >= ROOMS {
                return open_to_all(refused(429, "you have two rooms open already"));
            }
            let text = req.text().await?;
            if text.len() > 1000 {
                return open_to_all(refused(400, "that's too long"));
            }
            let Ok(open) = serde_json::from_str::<Open>(&text) else {
                return open_to_all(refused(400, "a room needs a name"));
            };
            let open = Open { owner: owner.id, ..open };
            let id = new_id()?;
            let room = env.durable_object("ROOM")?.get_by_name(&id)?;
            let ask = Request::new_with_init(
                &format!("https://room/open/{id}"),
                RequestInit::new().with_method(Method::Post).with_body(Some(serde_json::to_string(&open)?.into())),
            )?;
            open_to_all(room.fetch_with_request(ask).await?.cloned()?)
        }
        (Method::Get, ["api", "rooms", id, "play"]) if is_id(id) => {
            if req.headers().get("upgrade")?.as_deref() != Some("websocket") {
                return open_to_all(refused(426, "this is for a WebSocket"));
            }
            env.durable_object("ROOM")?.get_by_name(id)?.fetch_with_request(req).await
        }
        _ => open_to_all(refused(404, "there is nothing here")),
    }
}
