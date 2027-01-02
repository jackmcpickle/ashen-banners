<img src="docs/icon.png" width="128" alt="">

# Temple of the Last Bell

A third-person battlefield brawler on a three-lane map. You are one champion among hosts of marching
troops: cut through crowds with light and heavy chains, take the towers, and break the enemy's
Last Bell to win. Written in [Blood](https://github.com/anomalyco/blood), drawn with Metal.

![Shen Yu calls down Toll of Heaven at the bridge](docs/storm.jpg)

| | |
|---|---|
| ![Han Lian's Black Rain falls on the bridge](docs/rain.jpg) | ![Gu Moran's Pyre Walk burns through two armies](docs/pyre.jpg) |
| ![Bao Tie brings down Falling Mountain](docs/mountain.jpg) | ![The table, with a seat on each road for you, bots and agents](docs/champions.jpg) |
| ![The shop, open in the middle of a match](docs/shop.jpg) | ![The pause screen, with the controls, your skills and the settings](docs/pause.jpg) |

## Play

Play it [in a browser](https://jackmcpickle.github.io/ashen-banners/), with a keyboard and a mouse, or on a phone or tablet with your thumbs. It loads about 40 MB. You can also
[walk among the champions at Jade Ford](https://jackmcpickle.github.io/ashen-banners/ford/) (88 MB).

Download the disk image from [Releases](https://github.com/jackmcpickle/ashen-banners/releases), open it and drag the
game to Applications. It needs an Apple Silicon Mac with macOS 15 or later. The app isn't notarized, so the
first time macOS refuses to open it: allow it under System Settings > Privacy & Security > Open Anyway.

"Single player" opens a table with six tiles, one for each road and side. Sit where you like, or look on. Choose a champion for
yourself and for every bot, or leave any of them to chance. Any of the six can also have a program, beside you or against you:
[let an agent play](agent/README.md), or have an AI model [coach a script](agent/SCRIPTS.md).

### Bring your agent

An agent of yours can play beside you or against you. In single player press "My agent" on a tile of the table, and copy the command that
it shows: it gets the download and runs `./headless local`, which the game then finds on your computer. Nothing goes through a server.

It can also play in an online match. Press "My agent" on an empty tile of a room, then "Connect", which copies the last of these
lines. It needs macOS 15 or later, or Linux on a processor from about 2015 or later.

```sh
# a Mac with Apple silicon; on Linux, last-bell-agent-linux-x86_64.tar.gz
curl -fsSL https://github.com/jackmcpickle/ashen-banners/releases/latest/download/last-bell-agent-macos-arm64.tar.gz | tar -xz
cd last-bell-agent
./headless join ROOM-CODE
```

That starts a player that follows a script. `START.md` in the folder says how to coach it, practise, or connect a program of your own.

### Build it yourself

Needs an Apple Silicon Mac, macOS 15 or later, the Xcode Command Line Tools and Blood 0.0.30.

[mise](https://mise.jdx.dev) installs Blood and the lint tools at the versions in `mise.toml`, with the
checksums in `mise.lock`.

```sh
xcode-select --install     # once
mise trust && mise install # in the project folder
mise x -- sh tools/app.sh && open "build/Temple of the Last Bell.app"
```

Or `mise x -- blood pkg fetch` once, then `mise x -- blood run --release game.main`. In a shell with `mise activate`, `mise x --` is not
needed. `mise run verify` type-checks and lints. `mise run test` runs every test with optimizations and runtime guards.
Use `mise run test:dev` for the development build used in CI, or `blood test -k "test name"` for one case.
`mise x -- prek install` enables the git hooks, once per clone.

| Input | Does |
|---|---|
| W A S D, mouse, wheel | move, look, zoom |
| Left click | light attack; keep clicking to chain |
| Right click | heavy attack; each chain length ends in a different finisher |
| Shift / Space | guard / dash |
| Q, E, R | skills, R the quick one that is seldom long away; pressed during an attack, they cut in as soon as its blow lands |
| F | fury art, once the fury bar is full |
| 1, 2, 3, 4 | after a new level: raise Q, E, R or F by a rank |
| N | your champion and their talents; the match waits |
| X | use the item that has a key |
| T | the portal: then 1, 2 or 3 for the foremost tower of a road, or 4 or T again for home |
| C | call your side's champions to you, for 40 seconds; again sends them back |
| B | the shop: browse anywhere, trade at your fountain or while fallen |
| V | while fallen: pay to come back at once |
| Tab / Esc | scores / pause; Backspace there leaves the match |
| M | sound off and on; the pause screen sets music and effects, by key or by click |
| G | on the pause screen: show or hide what each kill earns you |
| F | on the pause screen: fill the screen, or go back to a window; ⌃⌘F does it at any time |

On a screen that is touched, hold the phone on its side. Your left thumb walks, wherever it lands on the left, in the same eight
directions as the keys. Drag anywhere else to look round. The buttons under your right thumb are the attacks, guard, dash and
skills, and a thumb that stays on Attack goes on striking. Shop, talents, portal, call, scores and pause are at the top right.

Click Jade Court or Cinder Host on the title screen, or press T to switch sides. "Single player" or Return opens the table, where
`<` and `>` change a tile's champion, and "Sit here" or 1 to 6 take a seat. Two champions that would be the same change places.
"Skills", or a click on a champion, opens the champion screen for that tile: point at a skill or press its key to see it cast, and
press Choose or Return to take them. On the table Return begins the match. Escape goes back.

N, or a click on your name, changes what you are called: it stays yours whichever champion you play. In the match every
player's name stands over their champion's, and a plate tells humans and agents from bots.

In a browser, Play online on the title, or O, leads to matches with other people. Sign in with a code that is sent to your email
address and choose a username that nobody has. Then go into a room or open one, with a password if you like. Six tiles stand for the six champions: sit down on one, seat your
own agents on others, which play by a plain script or [by your own program](agent/README.md#online), choose champions, and say that you're ready. Whoever opened the room begins the match, and bots play what is
still empty. Such a match never pauses. If your connection breaks, a bot plays for you until you are back. Matches
against other people count for the leaderboards, which go by wins and by damage, for players and for agents.

In the shop, point at things to read about them; click to choose and click again to trade. Arrows, 1 to 6
and Return do the same, and W A S D still walks. There are 22 items and six slots. Basics stack,
everything else is one to a champion, only one item with a key can be carried, and selling returns half.
Two basics make a crafted good, and two crafted goods make a great work: choose anything to see what goes
with it. Parts you carry count towards the price, and the result keeps all that they did. A great work can then be
tempered up to five times, for 1000 gold and 500 more each time: buy it again to add a fifth of its stats.

A portal takes three seconds to open, shows at both ends, and breaks if you move or a champion strikes you. It can be
cast once a minute. Beside each side lane lies a bright spring on either side of the river: step in, and you come out of
the one across the map. Buying your way back costs more with your level and with every minute, and can be done
once in three minutes. The woods can be walked through, a little slower than the roads and trails.

The whole map lies open to you, but for the champions and soldiers of the other side: they show only while one of your
champions, soldiers or towers sees them. All champions see equally far, and a shot into the fog still hits. Roads and trails lie
open, but cliffs, trees and big things such as statues and carts block the view, so a step behind one hides you, and hides them from you. Whoever slips away
stays in sight for a second, and whoever strikes your side shows themselves.

Every third level brings a talent. Each champion has three branches of five, taken from left to right, and the last of
a branch masters a skill. Level 30 brings enough for two whole branches. On the talent screen every talent has its own
key, Q to T, A to G and Z to B: press once to read about it, and again to take it.

Champions grow to level 30, and the start is hard: a whole wave will drive off a new champion, and the outer
towers stand behind a guard that wears off by the tenth minute. Beside each side lane lie five camps, the
easiest near your base and an elite near the river. The number over a beast is its level. One `!` means it is
above yours, and `!!` means leave it be, or bring a friend. Camps that come back later have grown.
The first three camps of a lane fill every minute and the last two every other minute, unless a beast stands in the
clearing. Lure them out in time and the next ones join them, up to three camps' worth.
Soldiers rise with the champions on both sides: every wave is as tough as their average level, and more march in it.

From the 40th minute both citadels crumble by themselves, faster for a side with fewer towers, and none lasts longer
than five minutes. If both would fall at once, the side with more champions felled wins.

Melee champions dash further than ranged ones and come out of it at a sprint. They start with one dash charge and hold one more
at levels 5, 10, 15 and 20. Ranged champions start without any, so their first comes at level 5. A charge takes 6 seconds to
come back, one after another, and the number beside the dash says how many are left. A tower burns a champion
harder with every shot in a row, so go in with your troops, and leave its reach when it takes aim at you.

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
| `net/` | a match between people far apart, and the table where they meet |
| `server/` | the game server for Cloudflare, which keeps rooms for such matches |
| `agent/` | lets a program play a champion: what it is shown, what it can answer, and the pipes to it |
| `headless/` | matches without graphics: bots for balance, and programs against each other |
| `scene/` | turns a match into meshes, animation, effects and HUD |
| `sound/` | makes every effect and all the music as samples, and decides what a match should sound like |
| `game/` | the program, and the native host in `game/native` (Metal on macOS, a software renderer for captures on Linux) |
| `tools/` | the sculptor of every model, the picture gate, contact sheets, the font baker, the icon, and build and test scripts |
| `assets/` | what the sculptor and the font baker made. The game only loads it |
| `docs/` | the pictures in this file: screenshots taken with `ASHEN_SHOT`, and the icon |

### Assets

The match and hero selection use the same Blender heads, clothing and weapons. The match bake tests combat poses and packs three levels of detail into one file per champion for both Mac and browser. Hero selection loads a separate close-up model.

Everything is made by the project's own code. After changing a sculpture, make its file again and commit it:

| Files | Made by |
|---|---|
| `assets/ford`, `pass`, `temple`, `tiles` | `blood run --release tools.sculpt.ford.main`, or `pass`, `temple` or `tiles` in place of `ford` |
| a champion, such as `wei.abm` | `blood run --release tools.sculpt.wei.main -- bake assets/wei.abm 1024`; the others are `luo`, `bao`, `shen`, `han` and `gu` |
| `assets/portraits` | Run `sh web/bake.sh ID` for each ID from 0 to 5, then `blood run --release tools.selection.main`. This keeps the close-up meshes and the 1024-pixel textures and smaller mipmaps. |
| `spear`, `archer`, `captain` | `blood run --release tools.sculpt.troop.main -- bake spear assets/spear.abm` |
| `wolf`, `bandit`, `clay`, `serpent` | `blood run --release tools.sculpt.beast.main -- bake wolf assets/wolf.abm` |
| `sleeper.abm` | `blood run --release tools.sculpt.sleeper.main -- bake assets/sleeper.abm` |
| `font.r8`, `font.txt` | `blood run --release tools.font.main -- assets`, after changing a font or the character set |
| `icon.icns` | `blood run --release tools.icon.main -- assets/icon.icns`. The README's `docs/icon.png` is its 256 pixel picture |

A champion takes some minutes. `tools/sculpt/README.md` tells how to sculpt one.

## Releases

Every merge to `main` runs all the checks, then `tools/release.sh`. Commits since the last tag decide the
version: `feat` raises the minor number, `fix` the patch number, and a breaking change the major one (the
minor one before 1.0). Other types release nothing. A release adds to `CHANGELOG.md`, tags the commit and
publishes the disk image and the [agent downloads](#bring-your-agent) for macOS and Linux. `mise run dmg` builds an image without releasing it, and `sh tools/agent.sh` the agent download for the computer it runs on.

## Tests

| Run | Checks |
|---|---|
| `blood test` | rules, map, maths, meshes, whole frames, and the struct layouts shared with C |
| `sh tools/bots.sh 10` | 40 bot matches: no stalemates, a fair map, and a fast enough step |
| `blood run --release headless.main -- replay < match.txt` | a recorded match of programs ends as it did before |
| `sh tools/golden.sh "$PWD/build/ashen" "$PWD/shots"`, then `blood run tools.golden.main -- shots` | six pictures against `tests/golden`. Build first with `blood build game.main -o build/ashen` |
| `sh tools/fallback.sh "$PWD/build/ashen" shots/river` | the river drawn as Apple's GPUs do and as others must: the two must match |
| `sh tools/timing.sh NEW [OLD]` | GPU time of six fixed views at two sizes, one build against another. It says when the Mac is too busy to trust |
| `ASHEN_SMOKE=20 build/ashen` | a live window that plays itself |
| `blood run --release tools.listen.main -- OUTDIR` | writes every sound, each piece of music and a whole bot match to WAV, and prints their levels |

The `mac` workflow runs the tests, the bots, the pictures, the river and the window on every pull request and again before a release.

The references come from the software renderer on Linux, so that Metal is never compared with itself. When a change of
look is meant, `sh tools/refs.sh build/refs --write` takes them again in a throwaway container and replaces
`tests/golden`. It needs Docker. Without `--write` it only takes the pictures.

`ASHEN_SHOT=file` draws one frame offscreen and exits. With it, `ASHEN_SCREEN` picks a screen, `ASHEN_AT` a moment of the
match, `ASHEN_HERO` and `ASHEN_SIDE` who you are, and `ASHEN_X`, `ASHEN_Y`, `ASHEN_YAW` and `ASHEN_DIST` the view.
`app/main.blood` lists them all.

### The diary

The game writes your last five matches to one text file, `ashen-banners-matches.txt` in the temporary folder: every
order you gave and when, what befell each champion, and how all six stood every half minute. On a Mac, open it with
`open -t "$TMPDIR/ashen-banners-matches.txt"`. `ASHEN_DIARY=file` puts it somewhere else.

Fonts: Barlow Condensed and Marcellus SC, both under the SIL Open Font License (`assets/OFL-*.txt`).
