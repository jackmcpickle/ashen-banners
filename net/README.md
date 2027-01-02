# A match between people far apart

One `Match` decides. It has the real state of the game, runs by its own clock and waits for nobody. Every player runs the same
match after it, from the orders of each step, because the rules give the same result on every platform. So nothing but controllers
and orders has to travel: about 1.4 kB a second to each player and 0.6 kB back.

| File | What |
|---|---|
| `table.blood` | the lobby: six tiles for people, their programs and bots, and who is ready |
| `match.blood` | the match that decides, and who may hold which controller |
| `guest.blood` | a player's copy of it |
| `wire.blood` | the bytes of a controller and of a step |
| `room.blood` | a room: the table, the match, and the letters to everyone |
| `line.blood`, `rig.blood` | lines as bad as you like, and a whole match over them, for tests |

Nothing here opens a socket or reads a clock: whoever does that carries the bytes.

## Who is right

- **Hits, last hits and gold** are what the match says. A player's copy may guess otherwise for a moment, and is put right.
- **A slow player** slows nobody down. After half a second without a word their champion stands still, and after ten a bot plays
  until they are back. They then get the steps they missed.
- **Programs** get `sim.Hands` in the match itself, so that nobody can give theirs quicker ones. An answer counts from the sight
  it answers, so up to 250 ms of ping costs a program nothing.
- **What can't be told** is whether a person lets a program hold their controller. And as every copy is the whole match, a changed
  game could show its player the hidden places that the other side has found.
- **The fog of war** is no different: each copy plays the whole match and only draws less of it, so a changed game could lift it.

## Playing ahead

What a player sees isn't the match as it was told, but a little later: as much as a word takes to get there and back. That is the
moment in which what they press will count. An arrow that is under way is drawn where it will be by then, so one that is dodged on the
screen is dodged in the match. The price is that what others do is seen late: at 150 ms of ping an arrow first shows some metres
from the bow.

`headless lag` measures it. Of 24 arrows, this many are dodged by someone who takes 250 ms to react and then dashes aside:

| Ping | As told: 12 m | 15 m | 18 m | 21 m | Ahead: 12 m | 15 m | 18 m | 21 m |
|---|---|---|---|---|---|---|---|---|
| 0 ms | 0 | 24 | 24 | 24 | 24 | 24 | 24 | 24 |
| 50 ms | 0 | 12 | 21 | 21 | 24 | 24 | 24 | 24 |
| 100 ms | 0 | 0 | 24 | 24 | 24 | 24 | 24 | 24 |
| 150 ms | 0 | 0 | 6 | 21 | 24 | 24 | 24 | 24 |
| 200 ms | 0 | 0 | 0 | 24 | 14 | 24 | 24 | 24 |
| 300 ms | 0 | 0 | 0 | 0 | 0 | 14 | 24 | 24 |

From 9 m nobody has the time, whatever their ping.

## Versions

Everyone needs the same rules to the last bit. The match sends a check every five seconds, and a copy that doesn't agree says so
(`Guest.lost`).
