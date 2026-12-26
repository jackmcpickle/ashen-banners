# Ashen Banners

A game written in Blood, drawn with Metal. `blood guide` prints the language's core laws.

## Setup

```sh
mise trust && mise install
mise x -- blood pkg fetch   # the one locked dependency
mise x -- prek install   # git hooks, once per clone
```

`mise.toml` pins Blood and every tool. In a shell without `mise activate`, prefix commands with `mise x --`.

## Verify

- `blood test`: the inner loop. A full uncached run takes about 45 seconds.
- `mise run verify`: type-check, strict lint, workflow, shell, spelling and secret checks. Run it and `mise run test` before finishing.

Lint is strict: `blood lint` exits 0 while printing advice, so use `mise run lint:blood`, which fails on any advice or dead code. Fix findings in the source. `blood-lint.json` allows only `large_copy_struct`, because the code relies on snapshot copies, and lists `sim.Rng` as move-only, because a copied stream would repeat itself.

## Where code goes

| Folder | What |
|---|---|
| `sim/` | game rules: map, pathing, damage, AI |
| `scene/` | a match turned into meshes, animation, effects and HUD |
| `game/` | the program; native hosts in `game/native` |
| `headless/` | bot matches without graphics |
| `tools/` | picture gate, contact sheets and font baker |

`sim/` is pure and deterministic (same seed, same match) and its package keeps `caps: []`, as `scene/` does. Clocks, files, environment and FFI belong in `game/`.

## Running the game

- `ASHEN_SHOT=file` draws one frame offscreen and exits. Use it to look at a change.
- `ASHEN_SMOKE=secs` opens a real window on the user's screen and plays itself.

`game/main.blood` documents the other capture settings.

## Languages

Blood first. Rust where Blood can't do the job. Swift only if macOS requires it. No Python, TypeScript or JavaScript.

## Commits

[Conventional commits](https://www.conventionalcommits.org), for commit messages and pull request titles.

A merge to `main` that holds a `feat`, `fix` or breaking change publishes a release, and those commits become the player-facing changelog. Use them only for changes a player can notice; use `build`, `ci`, `refactor` and the like for the rest. Never edit `CHANGELOG.md`, tag or bump a version by hand.
