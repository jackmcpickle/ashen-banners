# Ashen Banners

A third-person battlefield brawler on a three-lane map. You are one champion among hosts of marching
troops: cut through crowds with light and heavy chains, take the towers, and break the enemy's
Last Bell to win. Written in [Blood](https://github.com/anomalyco/blood), drawn with Metal.

## Play

Download the disk image from [Releases](https://github.com/jackmcpickle/ashen-banners/releases), open it and drag the
game to Applications. It needs an Apple Silicon Mac with macOS 15 or later. The app isn't notarized, so the
first time macOS refuses to open it: allow it under System Settings > Privacy & Security > Open Anyway.

### Build it yourself

Needs an Apple Silicon Mac, macOS 15 or later, the Xcode Command Line Tools and Blood 0.0.23.

[mise](https://mise.jdx.dev) installs Blood and the lint tools at the versions in `mise.toml`, with the
checksums in `mise.lock`.

```sh
xcode-select --install     # once
mise trust && mise install # in the project folder
mise x -- sh tools/app.sh && open "build/Ashen Banners.app"
```

Or `mise x -- blood pkg fetch` once, then `mise x -- blood run --release game.main`. In a shell with `mise activate`, `mise x --` is not
needed. `mise run verify` type-checks and lints; `mise run test` runs the tests.
`mise x -- prek install` enables the git hooks, once per clone.

| Input | Does |
|---|---|
| W A S D, mouse, wheel | move, look, zoom |
| Left click | light attack; keep clicking to chain |
| Right click | heavy attack; each chain length ends in a different finisher |
| Shift / Space | guard / dash |
| Q, E | skills |
| R | fury art, once the fury bar is full |
| F | use the item that has a key |
| B | the shop: browse anywhere, trade at your fountain or while fallen |
| Tab / Esc | scores / pause |
| M | sound off and on; the pause screen sets music and effects |

In the shop, point at things to read about them; click to choose and click again to trade. Arrows, 1 to 6
and Return do the same, and W A S D still walks. There are twenty items and six slots. Basics stack,
everything else is one to a champion, only one item with a key can be carried, and selling returns half.

## Champions

| | Fights with | Fury art |
|---|---|---|
| Wei Shan, the River Warden | tide glaive | Nine Bends |
| Luo Qing, the Twin Swallow | paired sabres | Thousand Feathers |
| Bao Tie, the Iron Ox | siege maul | Falling Mountain |
| Shen Yu, the Storm Reader | bell staff | Toll of Heaven |
| Han Lian, the Crane's Eye | great bow | Black Rain |
| Gu Moran, the Ash Oracle | lantern scythe | Pyre Walk |

<details><summary>Secrets of the map (spoilers)</summary>

- Cracked walls hide the Moonwells. Hit them.
- A path through a thicket leads to the Drowned Passage, which crosses under the river.
- Break both seals and the Tomb of the Sleeper opens.
- Something lives in the Serpent's Pool.

</details>

## Layout

| Folder | What |
|---|---|
| `sim/` | the game itself: map, pathing, damage, AI. Pure and deterministic; same seed, same match |
| `headless/` | bot matches without graphics, for balance |
| `scene/` | turns a match into meshes, animation, effects and HUD |
| `sound/` | makes every effect and all the music as samples, and decides what a match should sound like |
| `game/` | the program, and the native host in `game/native` (Metal on macOS, a software renderer for captures on Linux) |
| `tools/` | the picture gate, contact sheets, the font baker, and build and test scripts |

## Releases

Every merge to `main` runs all the checks, then `tools/release.sh`. Commits since the last tag decide the
version: `feat` raises the minor number, `fix` the patch number, and a breaking change the major one (the
minor one before 1.0). Other types release nothing. A release adds to `CHANGELOG.md`, tags the commit and
publishes the disk image. `mise run dmg` builds an image without releasing it.

## Tests

| Run | Checks |
|---|---|
| `blood test` | rules, map, maths, meshes, whole frames, and the struct layouts shared with C |
| `sh tools/bots.sh 10` | 40 bot matches: no stalemates, a fair map, and a fast enough step |
| `sh tools/golden.sh "$PWD/build/ashen" "$PWD/shots"`, then `blood run tools.golden.main -- shots` | six pictures against `tests/golden`. Build first with `blood build game.main -o build/ashen` |
| `sh tools/timing.sh NEW [OLD]` | GPU time of six fixed views at two sizes, one build against another. It says when the Mac is too busy to trust |
| `ASHEN_SMOKE=20 build/ashen` | a live window that plays itself |
| `blood run --release tools.listen.main -- OUTDIR` | writes every sound, each piece of music and a whole bot match to WAV, and prints their levels |

The `mac` workflow runs all of them on every pull request and again before a release. When a change of look is meant, regenerate the
references with the Linux software renderer: take the pictures there with `sh tools/golden.sh BINARY DIR ppm`,
then `blood run tools.refs.main -- DIR`.

`game/main.blood` lists the other capture settings. Fonts: Barlow Condensed and Marcellus SC, both
under the SIL Open Font License (`assets/OFL-*.txt`). After changing a font or the
character set, rebake with `blood run --release tools.font.main -- assets`.
