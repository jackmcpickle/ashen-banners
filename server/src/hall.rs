//! The list of all rooms. A room tells of itself every few seconds, and one that stops is forgotten. The list is kept in
//! a database, as an object that isn't asked for a few seconds loses its memory.
use crate::say::{refused, Entry};
use serde::Deserialize;
use worker::*;

/// Milliseconds after which a silent room is gone.
const SILENT: f64 = 45_000.0;
/// Rooms that are listed at most.
const MOST: f64 = 500.0;

#[durable_object]
pub struct Hall {
    state: State,
}

#[derive(Deserialize)]
struct Row {
    entry: String,
}
#[derive(Deserialize)]
struct Count {
    n: f64,
}

impl Hall {
    fn run(&self, q: &str, args: Vec<SqlStorageValue>) -> Result<SqlCursor> {
        self.state.storage().sql().exec(q, Some(args))
    }

    fn count(&self, q: &str, args: Vec<SqlStorageValue>) -> Result<f64> {
        Ok(self.run(q, args)?.one::<Count>()?.n)
    }
}

impl DurableObject for Hall {
    fn new(state: State, _env: Env) -> Self {
        let made = state.storage().sql().exec("CREATE TABLE IF NOT EXISTS rooms (id TEXT PRIMARY KEY, seen REAL NOT NULL, owner REAL NOT NULL, entry TEXT NOT NULL)", None);
        if let Err(e) = made {
            console_error!("the hall can't be opened: {e}");
        }
        Self { state }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let now = Date::now().as_millis() as f64;
        let path = req.path();
        let body = if req.method() == Method::Post { Some(req.json::<Entry>().await?) } else { None };
        self.run("DELETE FROM rooms WHERE seen < ?", vec![(now - SILENT).into()])?;
        match (req.method(), path.as_str(), body) {
            (Method::Get, "/rooms", _) => {
                let rows: Vec<Row> = self.run("SELECT entry FROM rooms", vec![])?.to_array()?;
                let mut list: Vec<Entry> = rows.iter().filter_map(|r| serde_json::from_str(&r.entry).ok()).collect();
                list.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
                Response::from_json(&serde_json::json!({ "rooms": list }))
            }
            (Method::Get, path, _) if path.starts_with("/owned/") => {
                let owner: f64 = path["/owned/".len()..].parse().unwrap_or(0.0);
                Response::from_json(&self.count("SELECT COUNT(*) AS n FROM rooms WHERE owner = ?", vec![owner.into()])?)
            }
            (Method::Post, "/room", Some(entry)) => {
                let owner = entry.owner.unwrap_or(0.0);
                // Nobody who reads the list needs to know whose a room is.
                let shown = serde_json::to_string(&Entry { owner: None, ..entry.clone() })?;
                let known = self.count("SELECT COUNT(*) AS n FROM rooms WHERE id = ?", vec![entry.id.clone().into()])? > 0.0;
                if known || self.count("SELECT COUNT(*) AS n FROM rooms", vec![])? < MOST {
                    self.run("INSERT OR REPLACE INTO rooms (id, seen, owner, entry) VALUES (?, ?, ?, ?)", vec![entry.id.into(), now.into(), owner.into(), shown.into()])?;
                }
                Response::empty()
            }
            (Method::Delete, path, _) => {
                self.run("DELETE FROM rooms WHERE id = ?", vec![path.trim_start_matches('/').into()])?;
                Response::empty()
            }
            _ => Ok(refused(404, "there is nothing here")),
        }
    }
}
