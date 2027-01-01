//! The list of all rooms. A room tells of itself every few seconds, and one that stops is forgotten.
use crate::say::{refused, Entry};
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::AssertUnwindSafe;
use worker::*;

/// Milliseconds after which a silent room is gone.
const SILENT: u64 = 45_000;
/// Rooms that are listed at most.
const MOST: usize = 500;

#[durable_object]
pub struct Hall {
    rooms: AssertUnwindSafe<RefCell<HashMap<String, (u64, Entry)>>>,
}

impl DurableObject for Hall {
    fn new(_state: State, _env: Env) -> Self {
        Self { rooms: AssertUnwindSafe(RefCell::new(HashMap::new())) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let now = Date::now().as_millis();
        match (req.method(), req.path().as_str()) {
            (Method::Get, "/rooms") => {
                let mut rooms = self.rooms.borrow_mut();
                rooms.retain(|_, (seen, _)| now < *seen + SILENT);
                let mut list: Vec<Entry> = rooms.values().map(|(_, e)| e.clone()).collect();
                list.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
                Response::from_json(&serde_json::json!({ "rooms": list }))
            }
            (Method::Post, "/room") => {
                let entry: Entry = req.json().await?;
                let mut rooms = self.rooms.borrow_mut();
                rooms.retain(|_, (seen, _)| now < *seen + SILENT);
                if rooms.len() < MOST || rooms.contains_key(&entry.id) {
                    rooms.insert(entry.id.clone(), (now, entry));
                }
                Response::empty()
            }
            (Method::Delete, path) => {
                self.rooms.borrow_mut().remove(path.trim_start_matches('/'));
                Response::empty()
            }
            _ => Ok(refused(404, "there is nothing here")),
        }
    }
}
