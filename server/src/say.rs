//! What is said in JSON, and who may say it.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::ledger::Player;
use worker::{Env, Method, Request, RequestInit, Response, ResponseBuilder, Result};

/// A wish for a new room.
#[derive(Serialize, Deserialize)]
pub struct Open {
    pub name: String,
    #[serde(default)]
    pub password: String,
    /// Who opens it, which the Worker finds out.
    #[serde(default)]
    pub owner: f64,
}

/// The first thing that anyone says to a room.
#[derive(Deserialize)]
pub struct Hello {
    /// What a test player is called. Everyone else has their username.
    #[serde(default)]
    pub name: String,
    /// Their session. Nobody else is shown it.
    pub key: String,
    #[serde(default)]
    pub password: String,
    /// The rules they play by, as `net.rules` names them.
    pub rules: String,
}

/// A room in the list.
#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub locked: bool,
    pub rules: String,
    /// Who opened it. Only the hall is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<f64>,
    /// `RoomShown` of `net/room.blood`.
    pub now: serde_json::Value,
}

pub fn refused(status: u16, why: &str) -> Response {
    let body = serde_json::json!({ "refused": why }).to_string();
    let plain = |b: ResponseBuilder| b.with_status(status);
    plain(ResponseBuilder::new())
        .with_header("content-type", "application/json")
        .and_then(|b| b.ok(body))
        .unwrap_or_else(|_| Response::builder().with_status(status).empty())
}

/// Letters that a room's name is written with, without spaces at its ends or two together.
pub fn clean(name: &str) -> String {
    let plain: String = name.chars().map(|c| if c.is_ascii_graphic() { c } else { ' ' }).collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    words.join(" ").chars().take(24).collect::<String>().trim_end().into()
}

pub fn hash(text: &str) -> [u8; 32] {
    Sha256::digest(text.as_bytes()).into()
}

/// Whether two hashes are the same, in a time that tells nothing about where they differ.
pub fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// The number of a guest. It fits the whole numbers of JavaScript.
pub fn number(key: &str) -> f64 {
    let h = hash(key);
    let n = u64::from_le_bytes(h[..8].try_into().expect("eight bytes")) >> 11;
    (n | 1 << 52) as f64
}

/// Who a key belongs to, or nobody. Test players are called what they say.
pub async fn who(env: &Env, key: &str, said: &str) -> Result<Option<Player>> {
    if let Some(p) = account(env, key).await? {
        return Ok(Some(p));
    }
    let word = env.var("GUESTS").map(|v| v.to_string()).unwrap_or_default();
    Ok(is_guest(key, &word).then(|| Player { id: number(key), name: said.into() }))
}

// A server can have a word, `GUESTS`, with which test players get in without an account: "guest", the word and any name.
// Their numbers begin where those of accounts never get to.
fn is_guest(key: &str, word: &str) -> bool {
    let mut parts = key.splitn(3, ' ');
    let (guest, theirs, name) = (parts.next(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
    !word.is_empty() && guest == Some("guest") && !name.is_empty() && key.len() <= 200 && same(&hash(theirs), &hash(word))
}

/// Who a session belongs to, or nobody.
async fn account(env: &Env, session: &str) -> Result<Option<Player>> {
    if session.len() != 64 {
        return Ok(None);
    }
    let ask = Request::new_with_init("https://ledger/who", RequestInit::new().with_method(Method::Post).with_body(Some(session.into())))?;
    let mut answer = env.durable_object("LEDGER")?.get_by_name("ledger")?.fetch_with_request(ask).await?;
    if answer.status_code() != 200 {
        return Ok(None);
    }
    Ok(Some(answer.json().await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_plain() {
        assert_eq!(clean("  Mad\u{1}  T's   room "), "Mad T's room");
        assert_eq!(clean("\u{202e}évil"), "vil");
        assert_eq!(clean(&"x".repeat(60)).len(), 24);
        assert_eq!(clean(" \n "), "");
    }

    #[test]
    fn a_player_has_one_number() {
        assert_eq!(number("a key of mine"), number("a key of mine"));
        assert_ne!(number("a key of mine"), number("a key of yours"));
        assert!(number("x") >= 4_503_599_627_370_496.0 && number("x") <= 9_007_199_254_740_991.0);
    }

    #[test]
    fn guests_need_the_word() {
        assert!(is_guest("guest pear Mad T", "pear"));
        for (key, word) in [("guest pear", "pear"), ("guest plum Mad T", "pear"), ("guest  Mad T", ""), ("pear Mad T", "pear"), ("", "pear")] {
            assert!(!is_guest(key, word), "{key}");
        }
    }

    #[test]
    fn hashes_are_compared_whole() {
        let (a, mut b) = (hash("secret"), hash("secret"));
        assert!(same(&a, &b));
        b[31] ^= 1;
        assert!(!same(&a, &b));
    }
}
