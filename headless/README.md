# Play Han Lian from the command line

For two independent players, see the [local arena and duel protocol](../tools/arena/README.md).

Han Lian takes the middle road for Jade. The other five champions use the usual bots.
The pilot follows the lane, keeps bow range, calls allies and retreats when wounded.
It chooses orders ten times per game second. The game still resolves every hit, cooldown and purchase.

Run these commands in the project root after `mise trust && mise install` and `mise x -- blood pkg fetch`.

| Command | What happens |
| --- | --- |
| `sh tools/han.sh live 5` | Open the WebGL game and follow the pilot in real time. |
| `sh tools/han.sh auto 5` | Run without graphics. Print JSON every game minute and at the finish, up to 45 minutes. |
| `sh tools/han.sh agent 5` | Start a match that waits for orders on stdin. |
| `sh tools/han.sh watch` | Read snapshots from stdin and draw a terminal map. |

Seeds are unsigned 32-bit integers. Omit the seed for 5. A seed fixes the lineup and starting state.
The original six-bot benchmark still runs with `mise x -- blood run --release headless.main -- 1 5`.

## Watch

For `live`, follow the [browser build instructions](../play/README.md) first. The build also uses
`cpio` and a WebAssembly linker (`wasm-ld`). If the browser doesn't open, visit
<http://localhost:8128/>. The game starts muted. Press Esc to pause or leave, or Tab for the scoreboard.
Close the tab and press Ctrl-C in the serving terminal to stop. A regular web build still opens on the
champion screen. Add `?han=5` to its URL to start a spectator match.

The browser runs its own autonomous simulation. To watch the **actual agent session**, pipe its
responses to the terminal map. Each reply redraws the map. Use a terminal at least 70 columns wide
and 37 rows tall.

```sh
sh tools/han.sh agent 5 | sh tools/han.sh watch
```

Type `state`, then `auto 1200`, then `step 6 112 112 walk`. The map puts Jade at the bottom left.
For an agent that needs the JSON too, use Bash process substitution to keep stdout available.

```bash
sh tools/han.sh agent 5 | tee >(sh tools/han.sh watch >&2)
```

## Connect an agent

Spawn `sh tools/han.sh agent 5` once with stdin and stdout piped. Build messages go to stderr.
Send one command per line with single spaces and flush. Read one JSON line before deciding what
to do next. There is no initial greeting. Time stands still between requests. No network service
or API key is needed. Save the command lines to replay with the same build and seed.

```sh
printf 'state\nstep 6 112 112 walk\nauto 600\nquit\n' | sh tools/han.sh agent 5 |
  mise x -- jq -c '{tick, winner, level, kills, deaths, hero: [.units[] | select(.kind == "self")]}'
```

| Command | Effect |
| --- | --- |
| `state` | Inspect without advancing. |
| `auto TICKS` | Hand control to the pilot for this many ticks. |
| `step TICKS X Y ACTION` | Aim toward a world point and apply one action. |
| `quit` or EOF | Exit without a farewell. |

There are 60 ticks per second. Choose 1–3600 ticks and integer coordinates from 0 to 224.
`walk` and `dash` move in the chosen direction for the full interval, even past the point.
`guard` holds. Other choices are `wait`, `light`, `heavy`, `call`, `item` and skills
`1` (Q), `2` (E), `3` (F) and `4` (R). Presses fire on the first tick only.
The usual shop and skill choices run automatically at the start of a manual step.

Responses contain `tick`, `winner` (empty, `jade` or `cinder`), `level`, `kills`, `deaths`,
`gold`, `fury`, `respawn` in seconds and `units`. Each unit has `kind`, `ally`, `x`, `y`,
`hp` and `max_hp`. The list covers surviving towers and citadels and champions and troops
within 28 units of Han Lian (the fountain while fallen). Look for `kind == "self"` while alive.
Stop when `winner` is nonempty. Invalid requests return an `error` field without advancing.

### Decide when to use an ability

Each snapshot includes assists, remaining dash cooldown in seconds (`dash`), skill `cooldowns`
in seconds and skill `ranks`. Both arrays use action order 1–4 (Q, E, F, R). The fury art
also requires 100 fury. The `inventory` array contains equipped item IDs in slot order,
omitting empty slots. Cooldowns alone cannot tell you whether a stagger or another action
will delay a press.

### Replay and compare matches

```sh
mkdir -p build
printf 'state\nauto 600\nstep 6 112 112 walk\nquit\n' > build/orders.txt
sh tools/han.sh replay build/orders.txt 5 | sh tools/han.sh watch
sh tools/han.sh batch 1 2 3 4 5 6 42 > build/results.jsonl
mise x -- jq -s 'group_by(.winner) | map({winner: .[0].winner, games: length})' build/results.jsonl
```

Replay reads the same commands as agent mode from a file, in order and without delays.
Save commands, not JSON responses. Use the original seed and revision to reproduce a run.
Batch builds once and emits one final record per supplied seed, including duplicate seeds.
It omits the unit list and adds `seed` and `capped`. A capped run reached 45 minutes without a winner.

Run `sh tools/test-han.sh` for an end-to-end check of pipes, replay, malformed requests,
the terminal renderer, seed validation and repeatability across two complete pilot runs.
