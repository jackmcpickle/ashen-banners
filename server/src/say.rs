//! What is said in JSON, and who may say it.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use worker::{Env, Response, ResponseBuilder};

/// A wish for a new room.
#[derive(Serialize, Deserialize)]
pub struct Open {
    pub name: String,
    #[serde(default)]
    pub password: String,
}

/// The first thing that anyone says to a room.
#[derive(Deserialize)]
pub struct Hello {
    /// What they are called.
    pub name: String,
    /// Tells a player who is back from a new one. Nobody else is shown it.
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

/// The number of a player. It fits the whole numbers of JavaScript, and is never 0.
pub fn number(key: &str) -> f64 {
    let h = hash(key);
    let n = u64::from_le_bytes(h[..8].try_into().expect("eight bytes")) >> 11;
    n.max(1) as f64
}

/// Who someone is. Until there are accounts only a server that allows guests lets anyone in, and that is for trying
/// things out.
pub fn who(env: &Env, hello: &Hello) -> Result<f64, &'static str> {
    let guests = env.var("GUESTS").map(|v| v.to_string() == "yes").unwrap_or(false);
    if !guests {
        return Err("sign in first");
    }
    if hello.key.len() < 8 || hello.key.len() > 200 {
        return Err("a key has 8 to 200 letters");
    }
    Ok(number(&hello.key))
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
        assert!(number("x") >= 1.0 && number("x") <= 9_007_199_254_740_991.0);
    }

    #[test]
    fn hashes_are_compared_whole() {
        let (a, mut b) = (hash("secret"), hash("secret"));
        assert!(same(&a, &b));
        b[31] ^= 1;
        assert!(!same(&a, &b));
    }
}
