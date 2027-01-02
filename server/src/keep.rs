//! The room in Blood, a WebAssembly module of its own. `server/room.blood` says what each call does.
use js_sys::{Function, Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::prelude::*;
use worker::{Error, Result};

#[wasm_bindgen(module = "match.wasm")]
extern "C" {
    #[wasm_bindgen(thread_local_v2, js_name = default)]
    static MATCH: WebAssembly::Module;
}

pub enum Word {
    Text(String),
    Bytes(Vec<u8>),
}

pub struct Keep {
    exports: Object,
    memory: WebAssembly::Memory,
    desk: JsValue,
}

fn broken() -> Error {
    Error::RustError("the match module answered nonsense".into())
}

impl Keep {
    pub fn open() -> Result<Self> {
        let module = MATCH.with(|m| m.clone());
        let exports = WebAssembly::Instance::new(&module, &Object::new())?.exports();
        let memory = Reflect::get(&exports, &"memory".into())?.dyn_into().map_err(|_| broken())?;
        let mut keep = Keep { exports, memory, desk: JsValue::UNDEFINED };
        if Reflect::has(&keep.exports, &"__wasm_call_ctors".into())? {
            keep.call("__wasm_call_ctors", &[])?;
        }
        keep.desk = keep.call("room_open", &[])?;
        Ok(keep)
    }

    fn call(&self, name: &str, args: &[JsValue]) -> Result<JsValue> {
        let f: Function = Reflect::get(&self.exports, &name.into())?.dyn_into().map_err(|_| broken())?;
        Ok(f.apply(&JsValue::NULL, &args.iter().collect())?)
    }

    /// Lends the module some bytes for a call. They follow `before` as an address and a length.
    fn lend(&self, name: &str, before: &[JsValue], bytes: &[u8], after: &[JsValue]) -> Result<JsValue> {
        let size = JsValue::from(bytes.len().max(1) as u32);
        let at = self.call("blood_alloc", &[size.clone(), 16.into()])?;
        let start = at.as_f64().ok_or_else(broken)? as i64 as u32;
        if start == 0 {
            return Err(Error::RustError("the match has no memory left".into()));
        }
        Uint8Array::new_with_byte_offset_and_length(&self.memory.buffer(), start, bytes.len() as u32).copy_from(bytes);
        let mut args = vec![self.desk.clone()];
        args.extend_from_slice(before);
        args.push(at.clone());
        args.push((bytes.len() as u32).into());
        args.extend_from_slice(after);
        let done = self.call(name, &args);
        self.call("blood_free", &[at, size])?;
        done
    }

    /// Fetches what a call has put ready.
    fn fetch(&self, ready: &str) -> Result<Vec<u8>> {
        let n = self.call(ready, std::slice::from_ref(&self.desk))?.as_f64().ok_or_else(broken)? as u32;
        if n == 0 {
            return Ok(vec![]);
        }
        let size = JsValue::from(n);
        let at = self.call("blood_alloc", &[size.clone(), 16.into()])?;
        let start = at.as_f64().ok_or_else(broken)? as i64 as u32;
        if start == 0 {
            return Err(Error::RustError("the match has no memory left".into()));
        }
        self.call("room_read", &[self.desk.clone(), at.clone(), size.clone()])?;
        let out = Uint8Array::new_with_byte_offset_and_length(&self.memory.buffer(), start, n).to_vec();
        self.call("blood_free", &[at, size])?;
        Ok(out)
    }

    pub fn connect(&self, wire: u32, player: f64, name: &str) -> Result<()> {
        self.lend("room_connect", &[wire.into(), player.into()], name.as_bytes(), &[]).map(|_| ())
    }

    /// Whether the code of a program is good. Then the connection is for its seat.
    pub fn link(&self, wire: u32, code: &str) -> Result<bool> {
        Ok(self.lend("room_link", &[wire.into()], code.as_bytes(), &[])?.as_f64() == Some(1.0))
    }

    pub fn hang_up(&self, wire: u32, now: f64) -> Result<()> {
        self.call("room_hang_up", &[self.desk.clone(), wire.into(), now.into()]).map(|_| ())
    }

    pub fn hear(&self, wire: u32, line: &str, seed: f64, now: f64) -> Result<()> {
        self.lend("room_hear", &[wire.into()], line.as_bytes(), &[seed.into(), now.into()]).map(|_| ())
    }

    pub fn take(&self, wire: u32, bytes: &[u8]) -> Result<()> {
        self.lend("room_take", &[wire.into()], bytes, &[]).map(|_| ())
    }

    pub fn clock(&self, now: f64) -> Result<()> {
        self.call("room_clock", &[self.desk.clone(), now.into()]).map(|_| ())
    }

    /// 2 while a match is on, 1 while people are here or expected, and 0 when nobody is.
    pub fn state(&self) -> Result<u32> {
        Ok(self.call("room_state", std::slice::from_ref(&self.desk))?.as_f64().ok_or_else(broken)? as u32)
    }

    pub fn shown(&self) -> Result<serde_json::Value> {
        serde_json::from_slice(&self.fetch("room_shown")?).map_err(|_| broken())
    }

    /// What a match that has just ended came to, as JSON, if it counts.
    pub fn result(&self) -> Result<Option<String>> {
        let told = String::from_utf8(self.fetch("room_result")?).map_err(|_| broken())?;
        Ok((!told.is_empty()).then_some(told))
    }

    pub fn rules(&self) -> Result<String> {
        String::from_utf8(self.fetch("room_rules")?).map_err(|_| broken())
    }

    /// The letters that the room has written since the last time, each with its connection.
    pub fn mail(&self) -> Result<Vec<(u32, Word)>> {
        unpack(&self.fetch("room_mail")?).ok_or_else(broken)
    }
}

fn unpack(mut rest: &[u8]) -> Option<Vec<(u32, Word)>> {
    let mut out = vec![];
    while !rest.is_empty() {
        let to = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?);
        let kind = *rest.get(4)?;
        let size = u32::from_le_bytes(rest.get(5..9)?.try_into().ok()?) as usize;
        let body = rest.get(9..9 + size)?.to_vec();
        out.push((to, if kind == 0 { Word::Text(String::from_utf8(body).ok()?) } else { Word::Bytes(body) }));
        rest = &rest[9 + size..];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_taken_apart() {
        let mut b = vec![7, 0, 0, 0, 0, 2, 0, 0, 0, b'h', b'i'];
        b.extend([9, 0, 0, 0, 1, 1, 0, 0, 0, 255]);
        let got = unpack(&b).unwrap();
        assert!(matches!(&got[0], (7, Word::Text(t)) if t == "hi") && matches!(&got[1], (9, Word::Bytes(x)) if x == &[255]));
        assert!(unpack(&b[..b.len() - 1]).is_none() && unpack(&[]).unwrap().is_empty());
    }
}
