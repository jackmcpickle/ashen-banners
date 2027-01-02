# Temple of the Last Bell

It was called Ashen Banners until v0.20. The repository, the bundle identifier, the `ASHEN_` settings, the agents' `ashen-banners`
protocol and the folder of the saved name keep that, so that links, permissions, programs and names still work.

A game written in Blood, drawn with Metal. `blood guide` prints the language's core laws.

## Setup

```sh
mise trust && mise install
mise x -- blood pkg fetch   # the locked dependencies
mise x -- prek install   # git hooks, once per clone
```

`mise.toml` pins Blood and every tool. In a shell without `mise activate`, prefix commands with `mise x --`.

## Verify

- `blood test`: the inner loop. A full uncached run takes one to three minutes, by how busy the Mac is.
- `mise run verify`: type-check, strict lint, workflow, shell, spelling and secret checks. Run it and `mise run test` before finishing.

Lint is strict: `blood lint` exits 0 while printing advice, so use `mise run lint:blood`, which fails on any advice or dead code. Fix findings in the source. `blood-lint.json` allows only `large_copy_struct`, because the code relies on snapshot copies, and lists `sim.Rng` as move-only, because a copied stream would repeat itself.

## Where code goes

| Folder | What |
|---|---|
| `sim/` | game rules: map, pathing, damage, AI |
| `scene/` | a match turned into meshes, animation, effects and HUD |
| `sound/` | effects, instruments, score and mixer, and which events play what |
| `game/` | the game itself, for the Mac and the browser; native hosts in `game/native` |
| `app/` | the program around it: windows, captures and programs that play along |
| `play/` | the game as a web page: its Blood entry point, and a WebGL host in Rust |
| `web/` | the Jade Ford scene, a page of its own: its rules in Blood, and a WebGL host in Rust |
| `net/` | a match between people far apart: the lobby's table, the match that decides, and every player's copy of it. `net/README.md` is how it works |
| `server/` | the game server: a room in Blood, kept in a Durable Object by a Worker in Rust. `server/README.md` has its protocol |
| `agent/` | programs that play: sights, answers and pipes, and the scripts they can play by. `agent/README.md` is their protocol, `agent/SCRIPTS.md` the script language |
| `headless/` | matches without graphics: bots, and programs against each other; practice for scripts, and the commands to coach one |
| `tools/` | picture gate, contact sheets, font baker, sound check; `tools/sculpt` makes every model, and `tools/blender` the heads that the browser demo wears |
| `assets/` | what those tools made; the game only loads it |

Every player but the bots goes through `sim.Pad`, and programs through `sim.Hands` too, which gives them a person's reactions. A program is shown only what the screen shows: a new sign on the HUD or the map belongs in `agent/sight.blood` as well. `game/play.blood` knows seats, not processes: `app/main.blood` carries the lines, as a network host would. `game/online.blood` knows what to say to the game server, and `play/` carries it. Nothing that goes by `Screen` may hold up a match that others are in.

`sim/` is pure and deterministic (same seed, same match, on every platform) and its package keeps `caps: []`, as `net/`, `scene/` and `sound/` do. Clocks, files, environment and FFI belong in `game/`.

## Running the game

- `ASHEN_SHOT=file` draws one frame offscreen and exits. Use it to look at a change.
- `ASHEN_SMOKE=secs` opens a real window on the user's screen and plays itself.

`app/main.blood` documents the other capture settings.

`sh play/run.sh` serves the game to a browser. A change to the Metal host usually needs its twin in `play/src`: see `play/README.md`.

The game keeps the player's last five matches in `$TMPDIR/ashen-banners-matches.txt` (`game/diary.blood`). Read it when they ask about a match they played.

A change that isn't meant to be seen should leave captures of the same view identical byte for byte. For one that is, renew `tests/golden` with `sh tools/refs.sh build/refs --write`, never from Metal's own pictures.

## Models

Never edit a file in `assets/` by hand. Change its sculpture in `tools/sculpt` and bake it again: the README has a command for each file, and `tools/sculpt/README.md` the method. A new asset folder needs a line in `tools/app.sh`, or the packed app lacks it.

## Sound

`blood run --release tools.listen.main -- OUTDIR` renders every effect, each piece of music and a whole bot match to WAV and prints their levels. Don't play them aloud unasked. A new event gets its cue in `sound/director.blood`, a new cue its row and recipe in `sound/cues.blood`. `ASHEN_MUTE=1` starts the game silent; captures always are.

## Languages

Blood first. Rust where Blood can't do the job. Swift only if macOS requires it. No TypeScript or JavaScript, and no Python outside `tools/blender`, where Blender allows nothing else.

## Commits

[Conventional commits](https://www.conventionalcommits.org), for commit messages and pull request titles.

Every merge to `main` publishes a release and puts the website (`play/`, with `web/` in its `ford` folder) on GitHub Pages. `feat`, `fix` and breaking changes set the version and become the player-facing changelog; a merge without any gets a patch version. Use them only for changes a player can notice; use `build`, `ci`, `refactor` and the like for the rest. Never edit `CHANGELOG.md`, tag or bump a version by hand.
