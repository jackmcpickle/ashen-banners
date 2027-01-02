//! Who has an account. Someone proves that an email address is theirs with a code that is sent to it, and gets a
//! session for it. Addresses aren't kept, only what they come to with a key that never leaves this object.
use crate::say::{hash, refused, same};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use worker::email::{EmailAddress, SendEmailBuilder};
use worker::*;

const SECOND: f64 = 1000.0;
const MINUTE: f64 = 60.0 * SECOND;
const HOUR: f64 = 60.0 * MINUTE;
const DAY: f64 = 24.0 * HOUR;
/// How long a code is good for, and how many wrong ones are let pass.
const CODE: f64 = 10.0 * MINUTE;
const TRIES: f64 = 5.0;
/// How long a session lasts after it was used last.
const SESSION: f64 = 90.0 * DAY;
/// Codes for one address: one a minute, and so many an hour. Then for one place, and for everyone in a day, because
/// other senders share the account's quota.
const AGAIN: f64 = MINUTE;
const AN_HOUR: f64 = 5.0;
const FROM_ONE_PLACE: f64 = 20.0;
const A_DAY: f64 = 300.0;
/// Codes that one place may try in an hour.
const GUESSES: f64 = 50.0;

#[derive(Serialize, Deserialize)]
pub struct Wish {
    pub email: String,
    /// Where it came from, which only the Worker can tell.
    #[serde(default)]
    pub place: String,
}

#[derive(Serialize, Deserialize)]
pub struct Proof {
    pub email: String,
    pub code: String,
    #[serde(default)]
    pub place: String,
}

/// What a session stands for.
#[derive(Serialize, Deserialize)]
pub struct Player {
    pub id: f64,
}

#[durable_object]
pub struct Ledger {
    state: State,
    env: Env,
}

fn now() -> f64 {
    Date::now().as_millis() as f64
}

/// An address as it is compared: without the spaces and capitals that people add. None if it can't be one.
pub fn plain_email(s: &str) -> Option<String> {
    let s = s.trim().to_lowercase();
    let (who, place) = s.rsplit_once('@')?;
    let fine = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic() && !b"<>()[]\\,;:\"@".contains(&b));
    let host = place.contains('.') && place.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    (s.len() <= 254 && who.len() <= 64 && fine(who) && host).then_some(s)
}

/// Six digits, each as likely as the others.
fn new_code() -> Result<String> {
    loop {
        let mut b = [0u8; 4];
        getrandom::fill(&mut b).map_err(|_| Error::RustError("no randomness".into()))?;
        let n = u32::from_le_bytes(b);
        if n < u32::MAX - u32::MAX % 1_000_000 {
            return Ok(format!("{:06}", n % 1_000_000));
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_hex() -> Result<String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|_| Error::RustError("no randomness".into()))?;
    Ok(hex(&b))
}

#[derive(Deserialize)]
struct Text {
    v: String,
}
#[derive(Deserialize)]
struct Number {
    v: f64,
}
#[derive(Deserialize)]
struct Sent {
    code: String,
    sent: f64,
    wrong: f64,
    hour: f64,
    times: f64,
}

impl Ledger {
    fn run(&self, q: &str, args: Vec<SqlStorageValue>) -> Result<SqlCursor> {
        self.state.storage().sql().exec(q, Some(args))
    }

    /// What something comes to with this object's key.
    fn seal(&self, what: &str) -> Result<String> {
        let rows: Vec<Text> = self.run("SELECT v FROM keep WHERE k = 'key'", vec![])?.to_array()?;
        let key = rows.first().map(|r| r.v.clone()).ok_or_else(|| Error::RustError("the ledger has no key".into()))?;
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).map_err(|e| Error::RustError(e.to_string()))?;
        mac.update(what.as_bytes());
        Ok(hex(&mac.finalize().into_bytes()))
    }

    /// Counts something up, and tells whether there have been too many. This is kept too, as an object that isn't asked
    /// for a few seconds loses its memory.
    fn too_many(&self, what: &str, most: f64, span: f64) -> Result<bool> {
        let t = now();
        self.run("DELETE FROM counts WHERE until < ?", vec![t.into()])?;
        self.run("INSERT INTO counts (what, until, n) VALUES (?, ?, 1) ON CONFLICT (what) DO UPDATE SET n = n + 1", vec![self.seal(what)?.into(), (t + span).into()])?;
        let n: Number = self.run("SELECT n AS v FROM counts WHERE what = ?", vec![self.seal(what)?.into()])?.one()?;
        Ok(n.v > most)
    }

    async fn send_code(&self, wish: Wish) -> Result<Response> {
        let Some(email) = plain_email(&wish.email) else {
            return Ok(refused(400, "that isn't an email address"));
        };
        let t = now();
        let who = self.seal(&email)?;
        let was: Vec<Sent> = self.run("SELECT code, sent, wrong, hour, times FROM codes WHERE who = ?", vec![who.clone().into()])?.to_array()?;
        let (mut hour, mut times) = was.first().map_or((t, 0.0), |s| (s.hour, s.times));
        if t > hour + HOUR {
            (hour, times) = (t, 0.0);
        }
        if was.first().is_some_and(|s| t < s.sent + AGAIN) {
            return Ok(refused(429, "a code was just sent. Wait a minute for another"));
        }
        if times >= AN_HOUR || self.too_many(&format!("mail {}", wish.place), FROM_ONE_PLACE, HOUR)? {
            return Ok(refused(429, "too many codes. Try again in an hour"));
        }
        if self.too_many("mail", A_DAY, DAY)? {
            return Ok(refused(503, "no more codes can be sent today"));
        }
        let code = new_code()?;
        self.run(
            "INSERT OR REPLACE INTO codes (who, code, sent, wrong, hour, times) VALUES (?, ?, ?, 0, ?, ?)",
            vec![who.clone().into(), self.seal(&format!("{who} {code}"))?.into(), t.into(), hour.into(), (times + 1.0).into()],
        )?;
        let from = EmailAddress::new("Ashen Banners", &self.env.var("MAIL_FROM")?.to_string());
        let text = format!(
            "{code} is your code for Ashen Banners.\n\nIt works for 10 minutes. If you didn't ask for it, you can ignore this email: nobody can sign in without the code.\n"
        );
        let html = format!(
            "<p>Your code for Ashen Banners:</p><p style=\"font-size:28px;letter-spacing:4px\"><b>{code}</b></p><p>It works for 10 minutes. If you didn't ask for it, you can ignore this email: nobody can sign in without the code.</p>"
        );
        let mail = SendEmailBuilder::builder_with_email_address_and_str(&from, &email, &format!("{code} is your code for Ashen Banners")).text(&text).html(&html).build();
        if let Err(e) = self.env.send_email("EMAIL")?.send_with_builder(&mail).await {
            // Without the address, which is in nobody's logs.
            console_error!("a code couldn't be sent: {}", String::from(js_sys::Object::from(e).to_string()).replace(&email, "..."));
            self.run("UPDATE codes SET sent = 0 WHERE who = ?", vec![who.into()])?;
            return Ok(refused(502, "the email couldn't be sent. Is the address right?"));
        }
        Response::from_json(&serde_json::json!({ "sent": true }))
    }

    fn sign_in(&self, proof: Proof) -> Result<Response> {
        let wrong = || Ok(refused(401, "that code is wrong or too old"));
        let Some(email) = plain_email(&proof.email) else { return wrong() };
        if self.too_many(&format!("try {}", proof.place), GUESSES, HOUR)? {
            return Ok(refused(429, "too many tries. Try again in an hour"));
        }
        let t = now();
        let who = self.seal(&email)?;
        let was: Vec<Sent> = self.run("SELECT code, sent, wrong, hour, times FROM codes WHERE who = ?", vec![who.clone().into()])?.to_array()?;
        let Some(sent) = was.first() else { return wrong() };
        if sent.code.is_empty() || t > sent.sent + CODE || sent.wrong >= TRIES {
            return wrong();
        }
        if !same(&hash(&sent.code), &hash(&self.seal(&format!("{who} {}", proof.code.trim()))?)) {
            self.run("UPDATE codes SET wrong = wrong + 1 WHERE who = ?", vec![who.into()])?;
            return wrong();
        }
        // It's good once. What was counted for the address stays.
        self.run("UPDATE codes SET code = '' WHERE who = ?", vec![who.clone().into()])?;
        self.run("INSERT OR IGNORE INTO players (who, since) VALUES (?, ?)", vec![who.clone().into(), t.into()])?;
        let id: Number = self.run("SELECT id AS v FROM players WHERE who = ?", vec![who.into()])?.one()?;
        let session = random_hex()?;
        self.run("DELETE FROM sessions WHERE used < ?", vec![(t - SESSION).into()])?;
        self.run("INSERT INTO sessions (name, player, used) VALUES (?, ?, ?)", vec![self.seal(&session)?.into(), id.v.into(), t.into()])?;
        Response::from_json(&serde_json::json!({ "session": session }))
    }

    fn player(&self, session: &str) -> Result<Option<Player>> {
        if session.len() != 64 {
            return Ok(None);
        }
        let t = now();
        let name = self.seal(session)?;
        let rows: Vec<Number> = self.run("SELECT player AS v FROM sessions WHERE name = ? AND used >= ?", vec![name.clone().into(), (t - SESSION).into()])?.to_array()?;
        let Some(row) = rows.first() else { return Ok(None) };
        self.run("UPDATE sessions SET used = ? WHERE name = ? AND used < ?", vec![t.into(), name.into(), (t - HOUR).into()])?;
        Ok(Some(Player { id: row.v }))
    }
}

impl DurableObject for Ledger {
    fn new(state: State, env: Env) -> Self {
        let sql = state.storage().sql();
        let made = (|| {
            for q in [
                "CREATE TABLE IF NOT EXISTS keep (k TEXT PRIMARY KEY, v TEXT NOT NULL)",
                "CREATE TABLE IF NOT EXISTS players (id INTEGER PRIMARY KEY AUTOINCREMENT, who TEXT NOT NULL UNIQUE, since REAL NOT NULL)",
                "CREATE TABLE IF NOT EXISTS codes (who TEXT PRIMARY KEY, code TEXT NOT NULL, sent REAL NOT NULL, wrong REAL NOT NULL, hour REAL NOT NULL, times REAL NOT NULL)",
                "CREATE TABLE IF NOT EXISTS counts (what TEXT PRIMARY KEY, until REAL NOT NULL, n REAL NOT NULL)",
                "CREATE TABLE IF NOT EXISTS sessions (name TEXT PRIMARY KEY, player INTEGER NOT NULL, used REAL NOT NULL)",
            ] {
                sql.exec(q, None)?;
            }
            sql.exec("INSERT OR IGNORE INTO keep (k, v) VALUES ('key', ?)", Some(vec![random_hex()?.into()]))?;
            Ok::<(), Error>(())
        })();
        if let Err(e) = made {
            console_error!("the ledger can't be opened: {e}");
        }
        Self { state, env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        match req.path().as_str() {
            "/code" => {
                let wish = req.json().await?;
                self.send_code(wish).await
            }
            "/sign-in" => {
                let proof = req.json().await?;
                self.sign_in(proof)
            }
            "/who" => match self.player(&req.text().await?)? {
                Some(p) => Response::from_json(&p),
                None => Ok(refused(401, "sign in first")),
            },
            "/sign-out" => {
                let name = self.seal(&req.text().await?)?;
                self.run("DELETE FROM sessions WHERE name = ?", vec![name.into()])?;
                Response::from_json(&serde_json::json!({ "out": true }))
            }
            _ => Ok(refused(404, "there is nothing here")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_told_from_something_else() {
        assert_eq!(plain_email("  Mad.T+game@Example.COM ").as_deref(), Some("mad.t+game@example.com"));
        for bad in ["", "mad", "@example.com", "mad@", "mad@example", "mad@exa mple.com", "a@b@example.com", "mad\n@example.com", "<mad>@example.com", "mad@.com", "mad@example.com, old@example.com"] {
            assert_eq!(plain_email(bad), None, "{bad}");
        }
        assert_eq!(plain_email(&format!("{}@example.com", "x".repeat(65))), None);
    }

    #[test]
    fn a_code_has_six_digits() {
        for _ in 0..50 {
            let c = new_code().unwrap();
            assert!(c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()));
        }
    }
}
