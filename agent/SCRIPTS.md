# Play by script

An AI model takes seconds to think, and a match doesn't wait. So it plays as a coach: a **script** holds the controller, ten
answers a second, and the coach watches, thinks and sends a better script whenever it has one. The script has the same
[eyes, controller and hands](README.md#fair-play) as any other program.

```text
coach ── script, order ──> desk (a folder) ──> pilot ── answers ──> match
      <── watch ──────────                 <──       <── sights ──
```

## Try it

```sh
mise x -- blood build --release headless.main -o build/headless
desk="$PWD/build/desk"

# A match in the window with the pilot in a seat. Or: build/headless match "$PWD/build/headless pilot $desk" bot --live
ASHEN_AGENT="$PWD/build/headless pilot $desk" ASHEN_SEATS="bot agent bot bot bot bot" mise x -- blood run --release game.main

# Meanwhile, in another terminal:
build/headless watch "$desk"
build/headless script "$desk" my-script.txt
build/headless order "$desk" 10 go home
```

Without `--live`, `match` goes as fast as it can, too fast to coach. The path of the desk can't have spaces in it.

## Coach

1. **Know the champion.** `headless champion "Han Lian"` tells how far blows and skills reach, and what the shop sells.
2. **Practise.** `headless practice my-script.txt` plays six matches against bots in seconds, and tells for every rule
   how much of the time it had, how often the champion fell while doing it, and why it was passed over. `--champion 4 --seat 1`
   plays as the one you will have.
3. **Watch.** `headless watch DESK` tells how things stand, how the rules fare and what has happened. It can also wait:

   | Option | Does |
   |---|---|
   | `--until "health < 40%"` | waits until the conditions hold, in the words of a script. More than one: whichever comes first |
   | `--news` | waits until something happens |
   | `--wait 30` | but never longer than this many seconds. Alone, it waits that long |
   | `--since 12` | tells only the news after number 12. The last line says what to use next time |
   | `--seat 2` | which seat, when the desk has several |

4. **Send a better script.** `headless script DESK FILE` takes effect in a tenth of a second, as often as you like. `-` reads it
   from standard input. A script with mistakes is refused with all of them, and the old one plays on.
5. **Or an order**, for what can't wait: `headless order DESK SECONDS ACTIONS` goes before all rules for that long, and
   `headless order DESK stop` ends it.

Each seat has a folder of its own in the desk, and keeps its script for the next match. A `script.txt` in the desk itself is for
every seat that has none yet. `headless pilot DESK FILE` starts with a certain one. Without any, a plain script plays.

Three scripts can play as a team, each with its own coach or all with one: `headless match "$pilot" bot --all --live`.

## Write a script

```text
name Old Reed
buy Whetstone Charm, Quilted Coat, 6
learn 3, 1, 4

when health < 50% until health > 90%: go home
when enemy tower near 16 and ally soldier count 14 < 3: go home
when enemy champion near 8: face enemy champion, q
when enemy near reach: face enemy, strike
otherwise: go front      # with the soldiers
```

Ten times a second the **first rule that holds and can be done** is done. A rule whose skill isn't ready, or that is about someone
who isn't there, is passed over, so there is no need to ask for either. `until` keeps a rule going until those conditions hold, though any rule above
it still goes first.
`#` starts a comment.

`name` is what other players see. `learn` is what to learn first, as in [an answer](README.md#an-answer). `buy` is the shopping list,
by name or number, in order: the champion's usual one if there is none. Both are done by themselves, without a rule, but the shop is
at the fountain, and only a rule takes the champion there.

The list saves for its first item and buys the parts of it on the way, as soon as there is gold for one. In a new list, what is
carried already counts as bought. Only one item with a key can be carried, so a second is skipped. An item such as Widow's Moon,
named twice, is tempered: 1000 gold or more makes the one you have stronger.

### Conditions

Join them with `and`. Put `not` before one to turn it round. For "or", write two rules.

| Condition | Is about |
|---|---|
| `health < 30%`, `fury >= 100`, `gold`, `level`, `kills`, `deaths`, `time > 2:30` | you, with `<` `<=` `>` `>=` `=` |
| `q ready`, also `e` `r` `f` `dash` `item` `portal` `buyback` | a key that would work now |
| `home`, `alive` | being at the fountain, being alive |
| `WHO near 8` | someone within 8 metres |
| `WHO distance > 12`, `WHO life < 40%`, `WHO level > 5` | the nearest of them |
| `WHO count 14 >= 3` | how many of them are within 14 metres |
| `WHO attacking` | the nearest is in the middle of a blow or a skill |
| `front > 60%`, `enemy front 2 < 20%` | how far the foremost soldiers are on your road, or on road 1 to 3, wherever you are: 0% is your gate and 100% theirs |

`WHO` is `enemy` or `ally`, and then `champion`, `soldier`, `tower`, `citadel`, `building`, or nothing for anyone; or `beast` or `boss`.
`enemy` alone leaves out towers that can't be hurt yet. `open` before it means only those that can be hurt, and `weakest` the one with
the least life within 14 metres. Instead of metres, `reach` is how far a blow goes and `q range` how far a skill does.

Instead of a number there can be another value, as in `enemy champion life < health` or `enemy champion level > level`, and after
`gold` an item: `gold >= Widow's Moon` holds when you can pay for it with the parts you carry.

Champions and buildings are there within 50 metres and everyone else within 32, as on the screen. What is asked about someone who
isn't there never holds, except that they are far away. So `ally citadel life < 70%` says nothing from the other end of the map:
`enemy front 2 < 15%` warns you from anywhere.

### Actions

Separate them with commas. A rule goes or looks one way, and has one press.

| Action | Does |
|---|---|
| `go road`, `go road 1` | along your road, or road 1 to 3 from the top, towards their citadel |
| `go front`, `go front 3` | to the foremost of your soldiers there |
| `go home` | to the fountain |
| `go to 112 112.5`, `go WHO`, `flee WHO` | to a place, to someone, away from someone |
| `face WHO`, `face 10 20`, `left`, `right`, `back`, `guard`, `stay` | looks, steps, guards, stands |
| `light`, `heavy`, `strike` | blows. `strike` is three light ones and a heavy one |
| `q`, `e`, `r`, `f`, `dash`, `item`, `call`, `buyback` | the keys |
| `portal home`, `portal road`, `portal 1` | and stands still until it opens |
| `buy NAME`, `sell 0`, `learn 1` | beside the lists |

## Good to know

- A champion who walks into a fight at half health rarely walks out. Scripts that go home early fall far less.
- A tower takes most of a champion's health in a few seconds. Go near one only with soldiers in front, and leave early.
- A portal takes 3 seconds to open, during which you must stand still, and 60 until the next. Don't open one where a tower reaches.
- Gold does nothing until it's spent. `when gold >= Widow's Moon and not enemy near 25 and portal ready until home: portal home`
  goes shopping, and `when home and health > 95%: portal road` comes back.
- Some woods are too thick to enter, and nobody can tell them from the others. Whoever walks into them goes round after half a second.
- A script that is changed for what just happened suits that moment. Practise it again before you start the next match with it.
- `watch` and `practice` count what a rule was doing when the champion fell. Start there.
- The plain script, `STARTER` in `script.blood`, isn't good: it stays alive but hardly ever wins against bots.
