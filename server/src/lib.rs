//! The game server on Cloudflare. A `Room` is a Durable Object that holds one table and its match, and the `Hall` is
//! the one that lists them. What happens in a room is decided in Blood: see `net/room.blood`.
mod hall;
mod keep;
mod room;
mod say;

use say::{refused, Open};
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
    h.set("access-control-allow-headers", "content-type")?;
    h.set("cache-control", "no-store")?;
    Ok(r)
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
        (Method::Post, ["api", "rooms"]) => {
            let text = req.text().await?;
            if text.len() > 1000 {
                return open_to_all(refused(400, "that's too long"));
            }
            let Ok(open) = serde_json::from_str::<Open>(&text) else {
                return open_to_all(refused(400, "a room needs a name"));
            };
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
