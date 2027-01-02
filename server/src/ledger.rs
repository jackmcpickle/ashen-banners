//! Who has an account, and how they have done. Someone proves that an email address is theirs with a code that is sent to
//! it, and gets a session for it. One row of `people` has all there is of a player: the address, which nobody else is
//! ever shown, the username, and what their matches came to. Codes and sessions are only kept as what they come to with a
//! key that never leaves this object.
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

/// What a session stands for. The name is empty until one is chosen.
#[derive(Serialize, Deserialize, Clone)]
pub struct Player {
    pub id: f64,
    pub name: String,
}

/// A question about a name, or the wish for it, with the session of whoever asks.
#[derive(Serialize, Deserialize)]
pub struct Naming {
    pub name: String,
    #[serde(default)]
    pub session: String,
}

/// How a match went for one person or a program of theirs, as `net.Result`.
#[derive(Serialize, Deserialize)]
pub struct Deeds {
    pub player: f64,
    pub agent: bool,
    pub won: bool,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    /// What their blows took from champions.
    pub damage: f64,
}

impl Deeds {
    /// Adds them to the row they belong to: a player's own, or the one of their agents.
    fn sum(&self) -> &'static str {
        if self.agent {
            "UPDATE agents SET played = played + 1, won = won + ?, kills = kills + ?, deaths = deaths + ?, assists = assists + ?, damage = damage + ? WHERE owner = ?"
        } else {
            "UPDATE people SET played = played + 1, won = won + ?, kills = kills + ?, deaths = deaths + ?, assists = assists + ?, damage = damage + ? WHERE id = ?"
        }
    }
}

/// What a room tells when a match is over. `id` tells it from all others, so that none counts twice.
#[derive(Serialize, Deserialize)]
pub struct Outcome {
    pub id: String,
    pub people: Vec<Deeds>,
}

/// A line of the leaderboard.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Leader {
    pub rank: f64,
    pub name: String,
    pub played: f64,
    pub won: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    /// For each match.
    pub damage: f64,
}

/// A question for the leaderboard: whose, and by what.
#[derive(Serialize, Deserialize, Default)]
pub struct Board {
    #[serde(default)]
    pub session: String,
    /// Agents, and not people.
    #[serde(default)]
    pub agents: bool,
    /// By damage for each match, and not by matches won.
    #[serde(default)]
    pub damage: bool,
}

impl Board {
    /// The line of everybody who is ranked, best first. Nothing in it comes from whoever asks.
    fn ranked(&self) -> String {
        let (from, name) = if self.agents {
            ("agents AS m JOIN people ON people.id = m.owner", "people.name || char(39) || 's agent'")
        } else {
            ("people AS m JOIN people ON people.id = m.id", "people.name")
        };
        let (order, least) = if self.damage { ("m.damage / m.played DESC, m.played DESC", ENOUGH) } else { ("m.won DESC, m.played ASC", 1) };
        format!(
            "SELECT RANK() OVER (ORDER BY {order}) AS rank, people.id AS id, {name} AS name, m.played AS played, m.won AS won, m.kills AS kills, m.deaths AS deaths, \
             m.assists AS assists, ROUND(m.damage / m.played) AS damage FROM {from} WHERE people.name IS NOT NULL AND m.played >= {least}"
        )
    }
}

/// Lines of the leaderboard that are shown.
const LEADERS: u32 = 10;
/// Matches before anyone is ranked by what they do in one, so that a single good one isn't enough.
const ENOUGH: u32 = 3;
/// Names looked up by one player in an hour. Typing one asks a few times.
const LOOKS: f64 = 600.0;

/// A username as it's shown, and as it's compared: what differs only in capitals, spaces or signs is the same name.
/// Or why it can't be one.
pub fn username(s: &str) -> std::result::Result<(String, String), &'static str> {
    let shown = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if !shown.bytes().all(|b| b.is_ascii_alphanumeric() || b" -_'".contains(&b)) {
        return Err("only letters, numbers, spaces and - _ ' can be in a name");
    }
    let key: String = shown.bytes().filter(u8::is_ascii_alphanumeric).map(|b| b.to_ascii_lowercase() as char).collect();
    if shown.len() > 16 || key.len() < 3 {
        return Err("a name has 3 to 16 letters");
    }
    // Nobody is to be taken for the game, a bot or an agent.
    let plain = key.trim_end_matches(|c: char| c.is_ascii_digit());
    if ["bot", "agent", "player", "human", "admin", "server", "moderator", "nobody", "anyone", "you"].contains(&plain) {
        return Err("that name is kept back");
    }
    Ok((shown, key))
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
        let from = EmailAddress::new("Temple of the Last Bell", &self.env.var("MAIL_FROM")?.to_string());
        let text = format!(
            "{code} is your code for Temple of the Last Bell.\n\nIt works for 10 minutes. If you didn't ask for it, you can ignore this email: nobody can sign in without the code.\n"
        );
        let html = format!(
            "<p>Your code for Temple of the Last Bell:</p><p style=\"font-size:28px;letter-spacing:4px\"><b>{code}</b></p><p>It works for 10 minutes. If you didn't ask for it, you can ignore this email: nobody can sign in without the code.</p>"
        );
        let mail = SendEmailBuilder::builder_with_email_address_and_str(&from, &email, &format!("{code} is your code for Temple of the Last Bell")).text(&text).html(&html).build();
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
        // Those who came before addresses were kept are known by what theirs comes to.
        self.run("UPDATE people SET email = ? WHERE who = ? AND email IS NULL", vec![email.clone().into(), who.clone().into()])?;
        self.run("INSERT OR IGNORE INTO people (who, email, since) VALUES (?, ?, ?)", vec![who.into(), email.clone().into(), t.into()])?;
        let id: Number = self.run("SELECT id AS v FROM people WHERE email = ?", vec![email.into()])?.one()?;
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
        let rows: Vec<Player> = self
            .run(
                "SELECT people.id AS id, COALESCE(people.name, '') AS name FROM sessions JOIN people ON people.id = sessions.player WHERE sessions.name = ? AND sessions.used >= ?",
                vec![name.clone().into(), (t - SESSION).into()],
            )?
            .to_array()?;
        let Some(player) = rows.first() else { return Ok(None) };
        self.run("UPDATE sessions SET used = ? WHERE name = ? AND used < ?", vec![t.into(), name.into(), (t - HOUR).into()])?;
        Ok(Some(player.clone()))
    }

    /// Whether another player has the name that compares as `key`.
    fn taken(&self, key: &str, by_other_than: f64) -> Result<bool> {
        let n: Number = self.run("SELECT COUNT(*) AS v FROM people WHERE name_key = ? AND id <> ?", vec![key.into(), by_other_than.into()])?.one()?;
        Ok(n.v > 0.0)
    }

    /// Tells whether a name is free, before anyone settles on it.
    fn look_up(&self, ask: &Naming) -> Result<Response> {
        let Some(me) = self.player(&ask.session)? else { return Ok(refused(401, "sign in first")) };
        if self.too_many(&format!("look {}", me.id), LOOKS, HOUR)? {
            return Ok(refused(429, "too many names. Try again in an hour"));
        }
        let (free, why) = match username(&ask.name) {
            Err(why) => (false, why),
            Ok((_, key)) if self.taken(&key, me.id)? => (false, "somebody has that name"),
            Ok(_) => (true, ""),
        };
        Response::from_json(&serde_json::json!({ "name": ask.name, "free": free, "why": why }))
    }

    fn take_name(&self, ask: &Naming) -> Result<Response> {
        let Some(me) = self.player(&ask.session)? else { return Ok(refused(401, "sign in first")) };
        let (name, key) = match username(&ask.name) {
            Ok(n) => n,
            Err(why) => return Ok(refused(400, why)),
        };
        if self.taken(&key, me.id)? {
            return Ok(refused(409, "somebody has that name"));
        }
        // The table itself refuses a second one, whatever happens above.
        self.run("UPDATE people SET name = ?, name_key = ? WHERE id = ?", vec![name.clone().into(), key.into(), me.id.into()])?;
        Response::from_json(&serde_json::json!({ "name": name }))
    }

    /// Adds a match to the rows of those who played it, once.
    fn add(&self, o: &Outcome) -> Result<Response> {
        let known: Number = self.run("SELECT COUNT(*) AS v FROM matches WHERE id = ?", vec![o.id.clone().into()])?.one()?;
        if known.v > 0.0 {
            return Response::empty();
        }
        self.run("INSERT INTO matches (id, at) VALUES (?, ?)", vec![o.id.clone().into(), now().into()])?;
        for d in &o.people {
            if d.agent {
                self.run("INSERT OR IGNORE INTO agents (owner) SELECT id FROM people WHERE id = ?", vec![d.player.into()])?;
            }
            self.run(
                d.sum(),
                vec![f64::from(u8::from(d.won)).into(), d.kills.into(), d.deaths.into(), d.assists.into(), d.damage.into(), d.player.into()],
            )?;
        }
        Response::empty()
    }

    /// The best of a board, and the one who asks, wherever they stand.
    fn leaders(&self, board: &Board) -> Result<Response> {
        let ranked = board.ranked();
        let best: Vec<Leader> = self.run(&format!("SELECT * FROM ({ranked}) ORDER BY rank, name LIMIT {LEADERS}"), vec![])?.to_array()?;
        let mine: Vec<Leader> = match self.player(&board.session)? {
            Some(me) => self.run(&format!("SELECT * FROM ({ranked}) WHERE id = ?"), vec![me.id.into()])?.to_array()?,
            None => vec![],
        };
        Response::from_json(&serde_json::json!({ "leaders": best, "you": mine }))
    }
}

/// Made when the ledger is opened, if they aren't there.
const TABLES: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS keep (k TEXT PRIMARY KEY, v TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS people (id INTEGER PRIMARY KEY AUTOINCREMENT, who TEXT NOT NULL UNIQUE, email TEXT UNIQUE, name TEXT, name_key TEXT UNIQUE, since REAL NOT NULL, \
     played REAL NOT NULL DEFAULT 0, won REAL NOT NULL DEFAULT 0, kills REAL NOT NULL DEFAULT 0, deaths REAL NOT NULL DEFAULT 0, assists REAL NOT NULL DEFAULT 0)",
    "CREATE INDEX IF NOT EXISTS best ON people (won DESC, played ASC)",
    "CREATE TABLE IF NOT EXISTS matches (id TEXT PRIMARY KEY, at REAL NOT NULL)",
    // The first accounts had a table without all this.
    "CREATE TABLE IF NOT EXISTS players (id INTEGER PRIMARY KEY AUTOINCREMENT, who TEXT NOT NULL UNIQUE, since REAL NOT NULL)",
    "INSERT OR IGNORE INTO people (id, who, since) SELECT id, who, since FROM players",
    "DROP TABLE players",
    "CREATE TABLE IF NOT EXISTS agents (owner INTEGER PRIMARY KEY, played REAL NOT NULL DEFAULT 0, won REAL NOT NULL DEFAULT 0, kills REAL NOT NULL DEFAULT 0, \
     deaths REAL NOT NULL DEFAULT 0, assists REAL NOT NULL DEFAULT 0, damage REAL NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS codes (who TEXT PRIMARY KEY, code TEXT NOT NULL, sent REAL NOT NULL, wrong REAL NOT NULL, hour REAL NOT NULL, times REAL NOT NULL)",
    "CREATE TABLE IF NOT EXISTS counts (what TEXT PRIMARY KEY, until REAL NOT NULL, n REAL NOT NULL)",
    "CREATE TABLE IF NOT EXISTS sessions (name TEXT PRIMARY KEY, player INTEGER NOT NULL, used REAL NOT NULL)",
];

impl DurableObject for Ledger {
    fn new(state: State, env: Env) -> Self {
        let sql = state.storage().sql();
        let made = (|| {
            for q in TABLES {
                sql.exec(q, None)?;
            }
            // And then one that didn't know of damage.
            let knows: Number = sql.exec("SELECT COUNT(*) AS v FROM pragma_table_info('people') WHERE name = 'damage'", None)?.one()?;
            if knows.v == 0.0 {
                sql.exec("ALTER TABLE people ADD COLUMN damage REAL NOT NULL DEFAULT 0", None)?;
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
            "/look" => self.look_up(&req.json().await?),
            "/name" => self.take_name(&req.json().await?),
            "/outcome" => self.add(&req.json().await?),
            "/leaders" => self.leaders(&req.json().await?),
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
    fn names_that_look_the_same_are_the_same() {
        assert_eq!(username("  Mad   T  "), Ok(("Mad T".into(), "madt".into())));
        for same in ["madt", "MAD-T", "m_a_d t", "Mad'T"] {
            assert_eq!(username(same).unwrap().1, "madt", "{same}");
        }
        assert_eq!(username("Crane 7").unwrap().1, "crane7");
        for bad in ["", "ab", "- - -", "a-b", "seventeen letters", "M\u{430}d T", "mad\u{200b}t", "<b>mad</b>", "Bot 4", "agent", "ADMIN", "Player 12"] {
            assert!(username(bad).is_err(), "{bad}");
        }
    }

    /// The tables of a new ledger, in SQLite as Cloudflare has it, with three players.
    fn ledger() -> rusqlite::Connection {
        let db = rusqlite::Connection::open_in_memory().unwrap();
        for q in TABLES {
            db.execute(q, []).unwrap();
        }
        db.execute("ALTER TABLE people ADD COLUMN damage REAL NOT NULL DEFAULT 0", []).unwrap();
        for (id, name) in [(1, Some("Mad T")), (2, Some("Old Reed")), (3, None)] {
            db.execute("INSERT INTO people (id, who, email, name, name_key, since) VALUES (?1, ?1, ?1 || '@example.com', ?2, ?2, 0)", (id, name)).unwrap();
            db.execute("INSERT INTO agents (owner) VALUES (?1)", [id]).unwrap();
        }
        db
    }

    fn play(db: &rusqlite::Connection, player: f64, agent: bool, won: bool, damage: f64) {
        let d = Deeds { player, agent, won, kills: 2.0, deaths: 1.0, assists: 0.0, damage };
        let n = db.execute(d.sum(), (f64::from(u8::from(d.won)), d.kills, d.deaths, d.assists, d.damage, d.player)).unwrap();
        assert_eq!(n, 1);
    }

    fn board(db: &rusqlite::Connection, agents: bool, damage: bool) -> Vec<(f64, String, f64, f64)> {
        let q = format!("SELECT rank, name, won, damage FROM ({}) ORDER BY rank, name", Board { agents, damage, ..Board::default() }.ranked());
        let mut q = db.prepare(&q).unwrap();
        q.query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(std::result::Result::unwrap).collect()
    }

    #[test]
    fn each_board_goes_by_its_own() {
        let db = ledger();
        for (won, damage) in [(true, 100.0), (true, 200.0), (false, 301.0)] {
            play(&db, 1.0, false, won, damage);
        }
        for (won, damage) in [(true, 900.0), (false, 800.0)] {
            play(&db, 2.0, false, won, damage);
        }
        play(&db, 3.0, false, true, 5000.0);
        // By wins, and nobody without a name. An agent's deeds are nobody else's.
        assert_eq!(board(&db, false, false), vec![(1.0, "Mad T".into(), 2.0, 200.0), (2.0, "Old Reed".into(), 1.0, 850.0)]);
        assert_eq!(board(&db, true, false), vec![]);
        // By damage only after three matches.
        assert_eq!(board(&db, false, true), vec![(1.0, "Mad T".into(), 2.0, 200.0)]);
        play(&db, 2.0, false, false, 700.0);
        assert_eq!(board(&db, false, true).iter().map(|l| (l.0, l.1.as_str(), l.3)).collect::<Vec<_>>(), vec![(1.0, "Old Reed", 800.0), (2.0, "Mad T", 200.0)]);
        play(&db, 2.0, true, true, 50.0);
        assert_eq!(board(&db, true, false), vec![(1.0, "Old Reed's agent".into(), 1.0, 50.0)]);
    }

    #[test]
    fn the_table_refuses_a_second_name() {
        let db = ledger();
        assert!(db.execute("UPDATE people SET name_key = 'Mad T' WHERE id = 2", []).is_err());
        // Any number can have none yet.
        db.execute("INSERT INTO people (id, who, since) VALUES (4, 'x', 0)", []).unwrap();
    }

    #[test]
    fn a_code_has_six_digits() {
        for _ in 0..50 {
            let c = new_code().unwrap();
            assert!(c.len() == 6 && c.bytes().all(|b| b.is_ascii_digit()));
        }
    }
}
