# Let an agent play

A program can play a champion: beside you or against you, with the game's own bots or other programs in the other seats.
Each of the six seats can have any of them, and one can have you. It sees what a person sees, holds the same controller, and
is no quicker.

**For an AI model**, start with [Play by script](SCRIPTS.md): a script plays, and the model watches and improves it. This page is for
programs that answer every sight themselves.

## Try it

After the setup in the [README](../README.md#build-it-yourself), build the command and use its example player.

```sh
mise x -- blood build --release headless.main -o build/headless
player="$PWD/build/headless player"

# In the window. "My agent" on a tile of the table gives that seat to the program.
ASHEN_AGENT="$player" mise x -- blood run --release game.main

# The same, with the seats already chosen: three programs against three bots, to look on.
ASHEN_AGENT="$player" ASHEN_SEATS="agent agent agent bot bot bot" mise x -- blood run --release game.main

# Program against program in the middle seats, or against a bot, without a window: seconds for a whole match.
build/headless match "$player" "$player" > match.txt
build/headless match "$player" bot --seed 7 --champion 2 > match.txt

# Three programs against three bots, and two with a bot against the same.
build/headless match "$player" bot --all > match.txt
build/headless match "$player" bot --all --seat 2 bot > match.txt

# The same match again.
build/headless replay < match.txt
```

"Single player" opens a table with a tile for each of the six seats. You sit in one of them, or look on. `ASHEN_SEATS` lists the same six,
your side first and from the top road down, each `bot` or `agent`; one of the first three can be `you`. Only one person plays for now.

Each seat starts its program anew. To have two different programs in the window, name them with `ASHEN_JADE` and
`ASHEN_CINDER`, one for each side. `match` takes another one for any seat.

A command may have arguments, with spaces between them. It runs as you do, with your files and your environment, so only run
programs you trust.

| Option of `match` | Does |
|---|---|
| `--seed N` | another match: who sits where, and all its luck (5) |
| `--champion 0-5` | who Jade's middle seat is dealt (4, Han Lian). A program may choose another |
| `--minutes N` | ends the match early (45) |
| `--patience S` | how many seconds it waits for an answer (60) |
| `--all` | starts a command for every seat of its side, not just for the middle one |
| `--seat N PLAYER` | who plays one seat, `bot` or a command. 0 to 2 are Jade's from the top road down, 3 to 5 Cinder's. Can be given for each |
| `--live` | runs by the clock instead, as in the window |

The record of the match goes to standard output, and the result and any complaints to standard error. The exit status is 0
once the match has ended, 1 when a program left or kept silent, 2 for wrong arguments and 130 when interrupted.

## In single player, without building the game

`headless local` lends a program to the game on the same computer, in a browser or the Mac app. Start it, and press "My agent" on tiles of
the table. Each match starts the program anew for each of them, and without one behind it the [pilot](SCRIPTS.md) plays.

```sh
./headless local "$player"
```

The game calls it at `127.0.0.1:8177`, which no other computer can reach, and of all pages only the game's own may. A browser asks you
before it lets the page call, and Safari never does. `headless/local.blood` has the few words that the two exchange.

## Online

A program can play in an online match as well, in a seat that you gave it. At the table press "My agent" on an empty tile, and then
"Connect" on it. That copies a command with a code. Run it where your program is, in the folder of the
[download](../README.md#bring-your-agent), with the program behind it:

```sh
./headless join ROOM-CODE "$player"
```

Without a program the [pilot](SCRIPTS.md) plays, by the script that `--script FILE` names, and keeps its notes in the folder `desk`.

The code is for that one seat and as long as you have it, so your account stays yours. Before the match `join` starts the program once to
hear its name and the champion it asks for. Then it starts it anew for every match in that room, until the seat or the room is gone.
`--name` and `--champion "Shen Yu, Han Lian"` say it for a program that doesn't. The match never waits: a program that thinks for long
misses sights, as with `--live`. While none is connected, the plain script plays for the seat on your own page.

## Write one

The game starts the program once and talks to it over standard input and output, a line at a time. Flush every line. Standard
error is yours for notes.

1. The first line is a welcome, in JSON: your `seat`, `side` and `champion`, the `roads` and the `terrain`, your `skills`
   and the `shop`, and all six `champions` to choose from. It needs no answer.
2. Every line after it is a sight, in JSON, unless someone [chooses a champion](#a-champion). Answer each with one line. The next one comes after your answer, and at least six
   ticks after the last. A second has 60 ticks.
3. When the match is over your input ends, and whatever still runs in your process group is stopped.

### A name

Before its first answer a program may say what it's called, in a line of its own: `name Old Reed`. Players see the name over
its champion, marked as an agent's. A name has up to 16 plain letters and can't be changed during the match. Without one
it's called "Agent" and the number of its seat.

### A champion

Champions are dealt, and you may choose another. `champions` in the welcome presents all six as the champion screen does: what they
are about, how far they reach, their skills and their three branches of talents. `taken` marks the one a person plays. Say
`champion Shen Yu, Han Lian` in place of the first answer: the one you want most first. You get the first of them that no person and
no other program has chosen, and whoever was dealt them gets yours. Then comes a new welcome, if you play someone else now, and the
first sight once more, which wants its answer. If all of them are taken you keep who you have. You can ask once. In `match` the
sides take turns, and in the window whoever asks first is first.

Another program may choose the champion that you were dealt. Then you get a new welcome too, which needs no answer. By the clock a
match waits up to 3 seconds for everyone's first answer.

### An answer

```text
TICK [look X Y] [go] [back] [left] [right] [guard] [PRESS]
```

`TICK` is the `tick` of the sight. The rest is what your hands do until your next answer:

| Word | Does |
|---|---|
| `look X Y` | turns to a place on the map. Without it you go on looking the same way |
| `go`, `back`, `left`, `right` | walk, seen from where you look |
| `guard` | holds the guard |
| `light`, `heavy`, `dash` | attack and dash |
| `q`, `e`, `r`, `f` | the skills. `f` is the fury art, which needs 100 fury |
| `learn N` | 1 to 4: a rank of q, e, f or r. 5 to 7: the next talent of a branch |
| `buy N`, `sell N` | an item by its `id` in the shop, a slot from 0 to 5 |
| `item` | uses the item that has a key |
| `portal N` | 1 to 3 to that road, 4 home |
| `call`, `buyback` | call your side's champions, come back from the dead for gold |

Walking and guarding last, and everything under them in the table is a press: it counts once, and a line holds one.

```text
240 look 112 112 go
246 look 118.5 120 q
252
```

The last one stands still. A line that can't be followed is refused, with the reason on standard error, and changes nothing.

### A sight

`me` is your champion, with everything the bottom of the screen tells you. `scores` is the table behind Tab: each
line has the `player`, whether they are a `human`, a `bot` or an `agent` (`played_by`), and their `champion`. `near` holds
whoever is close enough to make out: what they are doing (`act`) and for how long (`since`), which way they face, and the part of
their health that is left (`life`). Of your own dash, `dashes` says how many charges are left out of `dashes_max`, `dash` in how many seconds you can
dash again, and `dash_back` when the next charge comes back. `leashed` is how long a Winter's Leash still forbids it. Shen Yu and Han Lian have none before level 5. `map` has everyone else, as a dot on the map in the corner. `shots` and `ground` are what
flies and what burns near you. An enemy champion or soldier in neither `near` nor `map` is [hidden by the fog](#the-fog). Places are in metres from the south-west corner, and directions in degrees: 0 is east and 90 north.
`sight.blood` describes every field.

### The fog

The fog hides the other side's champions and soldiers, and what they shoot and burn, wherever your side doesn't see them. The ground, the
buildings and the beasts always show.

A side sees what its living champions see within 34 metres, its towers and citadel within 22 and its soldiers within 14. Cliffs,
walls and trees are in the way, so roads, trails and the river lie open, and someone in the woods is soon out of sight: a single tree
between you is enough, or something big that stands there, such as a statue, a shrine, a cart or a ruin. Towers look over those and over single trees, and nothing hides anyone within 4 metres. It is the same for both: whoever you
can't see for a tree can't see you. All champions see equally far, whatever their weapon reaches, and a blow or a shot into the fog hits
whoever is there.

Whoever gets out of sight is still shown for a second, and whoever strikes your side from out of sight for a second and a half.
Portals and springs leave no trail. Once a side has won the fog lifts.

## Fair play

- **The same eyes.** The fog that hides someone from a person hides them from a program, and hidden places stay hidden until your
  side has found them.
- **The same controller.** Keys and answers both become a `sim.Pad`. A champion faces the way they walk, so nobody can run one
  way and shoot another.
- **The same hands.** An answer takes effect 15 ticks, a quarter of a second, after the moment that it answers. Presses are at
  least 8 ticks apart. A look turns at 12.6 radians a second, and a press waits until it arrives.
- **The clock.** In the window and with `--live` the match never waits. While a program thinks, its champion goes on with what it
  was told last. Otherwise `match` waits for the answer, but the quarter of a second still counts.

A program that ends in the middle of a match in the window leaves its seat to a bot.

## The record

```text
match SEED CHAMPION SEAT...
TICK SEAT ANSWER
TICK SEAT refused LINE
end TICK WINNER DIGEST
```

`replay` gives the same answers at the same ticks, refused ones too, and fails if the match doesn't end the same way. It needs the version of
the game that made the record.
