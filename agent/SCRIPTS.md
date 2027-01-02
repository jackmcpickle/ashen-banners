# Play by script

An AI model takes seconds to think, and a match doesn't wait. So it plays as a coach: a **script** holds the controller, ten
answers a second, and the coach watches, thinks and sends a better script whenever it has one. The script has the same
[eyes, controller and hands](README.md#fair-play) as any other program.

```text
coach ── script, order ──> desk (a folder) ──> pilot ── answers ──> match
      <── watch ──────────                 <──       <── sights ──
```

## Try it

For a match in the window, build the command as below. To practise, for single player and to play online the [download](../README.md#bring-your-agent) is
enough: its `./headless` is what this page calls `build/headless` or `headless`.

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

To coach in single player, run `./headless local --script my-script.txt` and press "My agent" on a tile of the table.

To coach in an online match, press "Connect" on your agent's tile and run what it copies. That connects the pilot, with the folder `desk` as its
desk, and `watch`, `script` and `order` work on that as always. A `champion` line in the script counts if the champion is still free.

```sh
./headless join ROOM-CODE --script my-script.txt
./headless watch desk
```

## Coach

1. **Pick a champion**, and write the script for that one. `headless champion` presents all six with their skills and talents, and
   `headless champion "Han Lian"` one of them with what the shop sells. Put `champion Han Lian` at the top of the script and the pilot asks for them when a match begins.
2. **Practise.** `headless practice my-script.txt` plays six matches against bots as that champion, and tells for every rule
   how much of the time it had, how often the champion fell while doing it, and why it was passed over. A script that names
   nobody plays as each champion in turn, and the result says how each of them did: a way to find the one that suits it.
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
every seat that has none yet. `headless pilot DESK FILE` starts with a certain one. Without any, a plain script plays, and three that
share out the work (`TEAM` in `script.blood`) when programs have the whole side.

Three scripts can play as a team, each with its own coach or all with one: `headless match "$pilot" bot --all --live`.

## Write a script

```text
champion Han Lian, Shen Yu
name Old Reed
buy Whetstone Charm, Quilted Coat, 6
learn 3, 1, 4
retreat 45%
odds 160%

when enemy front 2 < 15%: play road 2      # our gate is in danger
when health < 60% and enemy champion count 16 >= 2: go home
otherwise: play                            # as a practised player would
```

**Start from `play`.** It does all that the game's own bots know: it fights, backs off, farms, hunts in the woods, besieges towers,
takes portals and goes shopping, with the eyes and hands of any other program. Ten times a second is too fast for you and not for it.
So leave the fighting to it, and write rules above it for what you see and it doesn't: which road matters now, whom to avoid, when to
defend, what to buy. A rule that is wrong costs more than one that is missing, so practise with and without it.

Ten times a second the **first rule that holds and can be done** is done. A rule whose skill isn't ready, or that is about someone
who isn't there, is passed over, so there is no need to ask for either. `until` keeps a rule going until those conditions hold, though any rule above
it still goes first.
`#` starts a comment.

`retreat` and `odds` are how careful `play` is: under what part of its health it leaves a champion, and how much stronger the others
nearby may be before it does, once it is hurt. 45% and 160% if you don't say.

`champion` is whom the script is for. Name more than one, the dearest first, in case someone else has chosen them already. Without it
you play whoever you are dealt. It counts when a match begins, so a script sent later doesn't change who you are.

`name` is what other players see. `learn` is what to learn first, as in [an answer](README.md#an-answer). `buy` is the shopping list,
by name or number, in order: the champion's usual one if there is none. Both are done by themselves, without a rule, but the shop is
at the fountain, and only a rule takes the champion there.

The list saves for its first item and buys the parts of it on the way, as soon as there is gold for one. In a new list, what is
carried already counts as bought. Only one item with a key can be carried, so a second is skipped. An item such as Widow's Moon,
named twice, is tempered: 1000 gold or more makes the one you have stronger. Once the list is done, spare gold does that by itself. When
there is no room for what comes next, the cheapest thing is sold.

### Conditions

Join them with `and`. Put `not` before one to turn it round. For "or", write two rules.

| Condition | Is about |
|---|---|
| `health < 30%`, `fury >= 100`, `gold`, `level`, `kills`, `deaths`, `time > 2:30` | you, with `<` `<=` `>` `>=` `=` |
| `q ready`, also `e` `r` `f` `dash` `item` `portal` `buyback` | a key that would work now. A dash needs a charge, and ranged champions have none before level 5 |
| `home`, `alive`, `aimed` | being at the fountain, being alive, a tower or citadel aiming at you |
| `WHO near 8` | someone within 8 metres |
| `WHO distance > 12`, `WHO life < 40%`, `WHO level > 5` | the nearest of them |
| `WHO count 14 >= 3` | how many of them are within 14 metres |
| `WHO attacking` | the nearest is in the middle of a blow or a skill |
| `front > 60%`, `enemy front 2 < 20%` | how far the foremost soldiers that your side sees are on your road, or on road 1 to 3, wherever you are: 0% is your gate and 100% theirs |

`WHO` is `enemy` or `ally`, and then `champion`, `soldier`, `tower`, `citadel`, `building`, or nothing for anyone; or `beast` or `boss`. After `enemy` and `ally`
a champion's name does too, as in `enemy Luo Qing near 14`.
`enemy` alone leaves out towers that can't be hurt yet. `open` before it means only those that can be hurt, and `weakest` the one with
the least life within 14 metres. Instead of metres, `reach` is how far a blow goes and `q range` how far a skill does.

Instead of a number there can be another value, as in `enemy champion life < health` or `enemy champion level > level`, and after
`gold` an item: `gold >= Widow's Moon` holds when you can pay for it with the parts you carry.

Champions and buildings are there within 50 metres and everyone else within 32, as on the screen, and an enemy only while your side
[sees them](README.md#the-fog): `not enemy near 25` may also mean that they stand behind a tree. What is asked about someone who
isn't there never holds, except that they are far away. So `ally citadel life < 70%` says nothing from the other end of the map:
`enemy front 2 < 15%` warns you from anywhere, as your towers see who comes.

### Actions

Separate them with commas. A rule goes or looks one way, and has one press.

| Action | Does |
|---|---|
| `play`, `play road 2` | all that a practised player would do, on your road or another. It stands alone in a rule |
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
- Gold does nothing until it's spent. `play` goes shopping by itself. Without it, `when gold >= Widow's Moon and not enemy near 25
  and portal ready until home: portal home` does, and `when home and health > 95%: portal road` comes back.
- Three scripts that share out the work beat three of the same. `TEAM` in `script.blood` won 138 of 192 matches against bots, where the
  plain script in all three seats wins about one in six. All of them use `play`. The middle one goes wherever `enemy front` says that a
  road is in danger, as it has the shortest way, and the two beside it stay and earn. After 22 minutes those two come to the middle.
  Two teams that never went together won only 24 and 15 of 64.
- `headless practice TOP MIDDLE BOTTOM` plays three together, and `--against TOP MIDDLE BOTTOM` three others instead of the bots. What
  beats bots doesn't always beat another team.
- A steady hand does better than a busy one. So far no coach has turned a match that the same scripts would have lost by themselves, and
  the one who gave 261 orders in a match lost it. Most of the work is done before the match, in practice.
- Six or even 24 matches are soon won by luck. Try what looks good again with another `--seed`.
- Three champions on one road share what they learn there, and fall behind three who keep a road each. So go together late, not early.
- Some woods are too thick to enter, and nobody can tell them from the others. Whoever walks into them goes round after half a second.
- A script that is changed for what just happened suits that moment. Practise it again before you start the next match with it.
- `watch` and `practice` count what a rule was doing when the champion fell. Start there.
- Whom you play matters more than how careful you are. The plain script, `STARTER` in `script.blood`, is `play` and nothing else.
  From one seat, with and against bots, it won this many of 96 matches as each champion: Shen Yu 60, Han Lian 52, Bao Tie 50, Wei Shan
  37, Gu Moran 29 and Luo Qing 13. Other values of `retreat` and `odds` changed how often they fell, and hardly how often they won.
