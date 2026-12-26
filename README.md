# Ashen Banners

A third-person battlefield brawler on a three-lane map. You are one champion among hosts of marching
troops: cut through crowds with light and heavy chains, take the towers, and bring down the enemy
citadel. Written in [Blood](https://github.com/anomalyco/blood), drawn with Metal.

## Play

Needs an Apple Silicon Mac, macOS 15 or later, the Xcode Command Line Tools and Blood 0.0.23.

```sh
xcode-select --install     # once
curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh && sh install.sh --version 0.0.23
sh tools/app.sh && open "build/Ashen Banners.app"
```

Or, from the project folder, `blood run --release game.main`.

| Input | Does |
|---|---|
| W A S D, mouse, wheel | move, look, zoom |
| Left click | light attack; keep clicking to chain |
| Right click | heavy attack; each chain length ends in a different finisher |
| Shift / Space | guard / dash |
| Q, E | skills |
| R | fury art, once the fury bar is full |
| 1 2 3 | forge Edge, Plate or Spirit at your fountain |
| Tab / Esc | scores / pause |

## Champions

| | Fights with | Fury art |
|---|---|---|
| Wei Shan, the River Warden | tide glaive | Nine Bends |
| Luo Qing, the Twin Swallow | twin sabres | Thousand Feathers |
| Bao Tie, the Iron Ox | siege maul | Falling Mountain |
| Shen Yu, the Storm Reader | staff | Toll of Heaven |
| Han Lian, the Crane's Eye | bow | Black Rain |
| Gu Moran, the Ash Oracle | scythe | Pyre Walk |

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
| `game/` | the program, and the native host in `game/native` (Metal on macOS, a software renderer for captures on Linux) |

```sh
blood check && blood test sim
blood build --release headless.main -o build/headless && ./build/headless 40 1   # 40 bot matches
ASHEN_SHOT=shot.png ASHEN_AT=640 blood run --release game.main                   # one picture, no window
```

`game/main.blood` lists the other capture settings. Fonts: Barlow Condensed and Marcellus SC, both
under the SIL Open Font License (`assets/OFL-*.txt`).
