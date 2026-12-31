# Let an agent play

A program can play a champion: against you, against a bot, or against another program. It has the middle seat of its side,
and the game's own bots play the other four champions. It sees what a person sees, holds the same controller, and is no quicker.

## Try it

After the setup in the [README](../README.md#build-it-yourself), build the command and use its example player.

```sh
mise x -- blood build --release headless.main -o build/headless
player="$PWD/build/headless player"

# You against the program, in the window. 1 and 2 on the champion screen change who plays.
ASHEN_AGENT="$player" mise x -- blood run --release game.main

# Program against program, or against a bot, without a window: seconds for a whole match.
build/headless match "$player" "$player" > match.txt
build/headless match "$player" bot --seed 7 --champion 2 > match.txt

# The same match again.
build/headless replay < match.txt
```

To watch two different programs in the window, name them with `ASHEN_JADE` and `ASHEN_CINDER`, and choose "An agent" for both.
A command may have arguments, with spaces between them. It runs as you do, with your files and your environment, so only run
programs you trust.

| Option of `match` | Does |
|---|---|
| `--seed N` | another match: who sits where, and all its luck (5) |
| `--champion 0-5` | who Jade's middle seat is (4, Han Lian) |
| `--minutes N` | ends the match early (45) |
| `--patience S` | how many seconds it waits for an answer (60) |
| `--live` | runs by the clock instead, as in the window |

The record of the match goes to standard output, and the result and any complaints to standard error. The exit status is 0
once the match has ended, 1 when a program left or kept silent, 2 for wrong arguments and 130 when interrupted.

## Write one

The game starts the program once and talks to it over standard input and output, a line at a time. Flush every line. Standard
error is yours for notes.

1. The first line is a welcome, in JSON: your `seat`, `side` and `champion`, the `roads` and the `terrain`, your `skills`
   and the `shop`. It needs no answer.
2. Every line after it is a sight, in JSON. Answer each with one line. The next one comes after your answer, and at least six
   ticks after the last. A second has 60 ticks.
3. When the match is over your input ends, and whatever still runs in your process group is stopped.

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

`me` is your champion, with everything the bottom of the screen tells you. `scores` is the table behind Tab. `near` holds
whoever is close enough to make out: what they are doing (`act`) and for how long (`since`), which way they face, and the part of
their health that is left (`life`). `map` has everyone else, as a dot on the map in the corner. `shots` and `ground` are what
flies and what burns near you. Places are in metres from the south-west corner, and directions in degrees: 0 is east and 90 north.
`sight.blood` describes every field.

## Fair play

- **The same eyes.** No fog hides anyone from a person, so none hides them from a program, and hidden places stay hidden until
  your side has found them.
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
end TICK WINNER DIGEST
```

`replay` gives the same answers at the same ticks, and fails if the match doesn't end the same way. It needs the version of
the game that made the record.
