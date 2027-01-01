# Local agent arena

Two independent players take the middle seats of **one** three-on-three game. Jade gets Han Lian.
Cinder gets the opposing champion dealt by the seed. Four normal bots fill the outer lanes.
A player can be a terminal user or a local executable. You can also use the Blood engine
directly from your own backend.

## Try it

Follow the [CLI setup](../../headless/README.md) and install Rust with Cargo for the process runner.
Run from the repo root on macOS or Linux (including WSL). The example uses the pinned jq.

```sh
player=./tools/arena/advance.sh
sh tools/arena.sh "$player" "$player" 5 30 > match.txt
sh tools/arena.sh human "$player" 5 30 > my-match.txt
```

The arguments are Jade, Cinder, seed (default 5) and ticks per decision (default 30).
At 60 ticks per second, 30 ticks give each player half a game second. The clock waits
while players decide. Longer turns make for fewer decisions and can change the winner.

As a human, type `112 112 walk` to head toward the middle, then aim at an enemy with
`X Y light` or `X Y 1`. Type `quit` to end the session early. See the
[action list](../../headless/README.md#connect-an-agent) for all 12 actions.
The human seat is text based. The browser spectator mode runs its own game.

## Write a player

Start from [advance.sh](advance.sh), a simple baseline that advances and attacks.
The runner launches each executable once, without shell expansion or extra arguments.
Run only trusted local programs. Players inherit your environment and permissions.
The runner stops each player’s process group when the match ends or is interrupted.
Keep workers in that group so the runner can stop them too.

1. Read one line of JSON from stdin. It contains your [CLI observation](../../headless/README.md),
   including `side`, `champion`, current `tick` and requested turn length `ticks`.
   Coordinates are absolute for both sides. The unit marked `self` is your champion
   and `ally` is relative to your side.
2. Write exactly one line of the form `TICK X Y ACTION` and flush stdout. For example,
   at tick zero send `0 112 112 walk`. While fallen, send the current tick followed by
   `0 0 wait`. Keep replies below 128 bytes and send diagnostics to stderr.
3. Repeat for each observation. The runner ends both processes when the match ends.

Both programs receive observations from the same tick before the referee applies either
order. They share a 30-second deadline per turn. Set `ASHEN_TIMEOUT` to change it in
whole seconds. The human prompt is outside that deadline. Invalid, late or missing replies
abort the run with a nonzero exit code. Only accepted turns go to stdout. The seed,
champions and final result go to stderr. Keep the seed and game revision with the transcript.

## Connect your own backend

Run `sh tools/han.sh duel 5` once per match. No Rust runner is needed for this mode.
Write one command per line, then read one JSON reply. There is no greeting.

```text
state
turn 0 30 112 112 walk 112 112 walk
turn 30 6 112 112 guard 112 112 light
quit
```

A turn contains the current tick, duration (1–3600 ticks), Jade's order and Cinder's order.
Send each player only its own object from the response, collect both orders and submit one
turn. Both are validated before either player spends gold or the clock advances. An
`error` response leaves the match unchanged. The backend can correct and resubmit that turn.
Successful replies contain `jade`, `cinder` and `done`. Stop at `done`. An empty winner
at that point means a draw at 162,000 ticks. EOF and `quit` exit without a reply.

Replay a recorded game from the same seed and inspect the result or watch Jade's terminal map.

```sh
sh tools/han.sh duel 5 < match.txt | tail -1 | mise x -- jq '{done, tick: .jade.tick, winner: .jade.winner}'
sh tools/han.sh duel 5 < match.txt | mise x -- jq -c --unbuffered '.jade' | sh tools/han.sh watch
```

Run `sh tools/test-arena.sh` to exercise a complete match, replay, human input, stale replies
and a timeout. Run `cargo test --locked --manifest-path tools/arena/Cargo.toml` for the
parser and `mise run test` for simulator tests.
