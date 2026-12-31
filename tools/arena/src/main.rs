//! Supervise local players over pipes. The Blood process owns the clock and all game rules.
use serde_json::Value;
use std::os::unix::process::CommandExt;
use std::{
    env,
    error::Error,
    io::{self, BufRead, BufReader, Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

// Keep each wrapper and its workers in a separate process group. The signal handler
// runs on a normal thread, so it can also clean up while stdin is blocked at a prompt.
static CHILDREN: std::sync::Mutex<Vec<Child>> = std::sync::Mutex::new(Vec::new());

fn stop(mut child: Child) {
    use nix::{
        sys::signal::{killpg, Signal},
        unistd::Pid,
    };
    // The leader has not been reaped yet, so its group ID cannot have been reused.
    let _ = killpg(Pid::from_raw(child.id() as i32), Signal::SIGKILL);
    let _ = child.kill();
    let _ = child.wait();
}

struct Peer {
    pid: u32,
    send: SyncSender<String>,
    replies: Receiver<io::Result<String>>,
}

// Keep blocking reads and writes off the referee thread. Even a player that never
// reads its input must not prevent a timeout or leave the game running on exit.
impl Peer {
    fn start(cmd: &mut Command, limit: u64) -> Result<Self> {
        let mut children = CHILDREN.lock().unwrap();
        let mut child = cmd
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child.stdin.take().unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let pid = child.id();
        children.push(child);
        drop(children);
        let (send, requests) = mpsc::sync_channel::<String>(1);
        let (answers, replies) = mpsc::sync_channel(1);
        thread::spawn(move || {
            for request in requests {
                let mut exchange = || -> io::Result<String> {
                    writeln!(input, "{request}")?;
                    let mut line = String::new();
                    output.by_ref().take(limit).read_line(&mut line)?;
                    if !line.ends_with('\n') {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "missing or oversized reply",
                        ));
                    }
                    Ok(line.trim().to_owned())
                };
                if answers.send(exchange()).is_err() {
                    break;
                }
            }
        });
        Ok(Self { pid, send, replies })
    }

    fn receive(&self, deadline: Instant) -> Result<String> {
        Ok(self
            .replies
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))??)
    }

    fn round(&self, line: &str) -> Result<Value> {
        self.send.send(line.to_owned())?;
        let reply = self.receive(Instant::now() + Duration::from_secs(30))?;
        let state: Value = serde_json::from_str(&reply)?;
        if let Some(error) = state.get("error") {
            return Err(error.to_string().into());
        }
        Ok(state)
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        let mut children = CHILDREN.lock().unwrap();
        if let Some(i) = children.iter().position(|child| child.id() == self.pid) {
            stop(children.swap_remove(i));
        }
    }
}

fn player(name: &str) -> Result<Option<Peer>> {
    if name == "human" {
        return Ok(None);
    }
    Ok(Some(Peer::start(&mut Command::new(name), 128)?))
}

fn human(view: &Value) -> Result<String> {
    eprintln!(
        "{} {} tick {} | gold {} | cooldowns {}",
        view["side"], view["champion"], view["tick"], view["gold"], view["cooldowns"]
    );
    for u in view["units"].as_array().unwrap() {
        if u["kind"] == "self" || u["ally"] == false {
            eprintln!(
                "{} ({:.0}, {:.0}) HP {:.0}",
                u["kind"],
                u["x"].as_f64().unwrap(),
                u["y"].as_f64().unwrap(),
                u["hp"].as_f64().unwrap()
            );
        }
    }
    eprintln!("Enter X Y ACTION or quit");
    loop {
        let mut line = String::new();
        if io::stdin().read_line(&mut line)? == 0 || line.trim() == "quit" {
            return Err("player left".into());
        }
        if let Ok(order) = parse(&line) {
            return Ok(order);
        }
        eprintln!(
            "Use 0–224 for X and Y, then walk, wait, guard, light, heavy, dash, call, item or 1–4"
        );
    }
}

fn parse(line: &str) -> Result<String> {
    let fields: Vec<_> = line.split_ascii_whitespace().collect();
    let [x, y, action] = fields.as_slice() else {
        return Err("expected X Y ACTION".into());
    };
    let (x, y) = (x.parse::<u8>()?, y.parse::<u8>()?);
    if x > 224
        || y > 224
        || !matches!(
            *action,
            "walk"
                | "wait"
                | "guard"
                | "light"
                | "heavy"
                | "dash"
                | "call"
                | "item"
                | "1"
                | "2"
                | "3"
                | "4"
        )
    {
        return Err("invalid coordinates or action".into());
    }
    Ok(format!("{x} {y} {action}"))
}

fn main() -> Result<()> {
    ctrlc::set_handler(|| {
        for child in CHILDREN.lock().unwrap().drain(..) {
            stop(child);
        }
        std::process::exit(130);
    })?;
    let args: Vec<_> = env::args().collect();
    let [_, engine, jade, cinder, seed, ticks] = args.as_slice() else {
        return Err("expected ENGINE JADE CINDER SEED TICKS".into());
    };
    let seed = seed.parse::<u32>()?;
    let ticks = ticks.parse::<u32>()?;
    if !(1..=3600).contains(&ticks) {
        return Err("ticks must be 1–3600".into());
    }
    let timeout = Duration::from_secs(
        env::var("ASHEN_TIMEOUT")
            .unwrap_or_else(|_| "30".into())
            .parse::<u16>()?
            .into(),
    );
    let game = Peer::start(
        Command::new(engine).arg("duel").arg(seed.to_string()),
        1_048_576,
    )?;
    let players = [("jade", player(jade)?), ("cinder", player(cinder)?)];
    let mut state = game.round("state")?;
    eprintln!(
        "Seed {seed} | Jade {} vs Cinder {}",
        state["jade"]["champion"], state["cinder"]["champion"]
    );
    while state["done"] == false {
        let tick = &state["jade"]["tick"];
        let mut orders = [String::new(), String::new()];
        for (i, (side, peer)) in players.iter().enumerate() {
            if peer.is_none() {
                orders[i] = human(&state[side])?;
            }
        }
        let deadline = Instant::now() + timeout;
        for (side, peer) in &players {
            if let Some(p) = peer {
                let mut view = state[side].clone();
                view["ticks"] = ticks.into();
                p.send.send(view.to_string())?;
            }
        }
        for (i, (side, peer)) in players.iter().enumerate() {
            if let Some(p) = peer {
                orders[i] = p
                    .receive(deadline)
                    .and_then(|line| parse_reply(&line, tick))
                    .map_err(|e| format!("{side} at tick {tick}: {e}"))?;
            }
        }
        let turn = format!("turn {tick} {ticks} {} {}", orders[0], orders[1]);
        state = game.round(&turn)?;
        writeln!(io::stdout(), "{turn}")?;
    }
    let result = state["jade"]["winner"].as_str().unwrap();
    eprintln!(
        "Tick {} | {}",
        state["jade"]["tick"],
        if result.is_empty() { "draw" } else { result }
    );
    Ok(())
}

fn parse_reply(line: &str, tick: &Value) -> Result<String> {
    let (at, order) = line.split_once(' ').ok_or("expected TICK X Y ACTION")?;
    if Some(at.parse::<u64>()?) != tick.as_u64() {
        return Err("stale tick".into());
    }
    parse(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_stale_extra_and_out_of_range_input() {
        let tick = Value::from(6);
        for input in [
            "0 112 112 walk",
            "6 225 0 walk",
            "6 0 0 wait quit",
            "6 0 0 spell",
            "",
        ] {
            assert!(parse_reply(input, &tick).is_err());
        }
        assert_eq!(parse_reply("6 0 224 4", &tick).unwrap(), "0 224 4");
    }
}
