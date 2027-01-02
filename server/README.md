# The game server

Keeps rooms in which people far apart play one match. It runs on Cloudflare: a Worker in Rust, with a Durable Object for every room
and one for the list of them. What happens in a room is decided in Blood, by [`net/`](../net/README.md), as a WebAssembly module
beside the Worker's own.

| File | What |
|---|---|
| `room.blood` | what the Worker calls of `net.Room` |
| `src/lib.rs` | the addresses |
| `src/room.rs` | a room's connections, clock and password |
| `src/hall.rs` | the list of rooms |
| `src/keep.rs` | the calls into Blood |
| `src/ledger.rs` | accounts: codes, sessions and limits, in a Durable Object with a database |
| `src/say.rs` | what is said in JSON, and who may say it |

```sh
sh server/run.sh          # on localhost:8130. Emails aren't sent but written to its output
sh server/check.sh        # signs in, plays, and fails unless the players' matches stay the same as its own
build/headless visit ws://127.0.0.1:8130/api/rooms/ID/play 60 PASSWORD
```

`sh server/run.sh deploy` puts it at `ashen.mcpickle.com.au`. It ends the rooms that are open.

## Accounts

Someone gives an email address, gets a code of six digits and signs in with it. There is no password and nothing to register: the
first code makes the account. Before the first match they choose a username, which everyone else knows them by.

One row of the table `people` has all there is of a player: the email address, the username, and what their matches came to. Their agents' matches are in a row of `agents`.

- The address is only used to sign in. No call and no screen ever shows it to anybody else.
- No two usernames are the same, and what differs only in capitals, spaces or signs counts as the same: "Mad T" and "mad-t". The table
  itself refuses a second one. Names that could pass for a bot, an agent or the game are kept back.
- Codes and sessions are kept as an HMAC, with a key that never leaves the database.
- A code is good once, for 10 minutes and 5 wrong tries. One address gets one a minute and 5 an hour, one place 20 an hour, and
  everyone together 300 a day, as the sender's quota is shared.
- A session lasts until 90 days after it was last used.

`GUESTS` is a word with which test players get in without an account, with a key such as `guest WORD Mad T`. `run.sh` sets it to
`local`. On the internet it's a secret, or missing, and then nobody gets in that way.

`game/online.blood` is the player's side of this, and `play/src/online.rs` carries it in a browser. The Mac app doesn't offer it yet.

## The leaderboard

There are four: players by matches won, players by damage a match, and the same two for agents.

- **Wins** go first by matches won, and among equals by fewer played.
- **Damage** is what someone's blows took from champions of the other side, for each match. Burning and thorns don't count. It takes
  three matches to be ranked, so that a single good one isn't enough.
- **Agents** have one line for each player, as "Mad T's agent", for all that they ever seated.

A match counts once it's won, also for those who left early. For a person it counts if there was another person on the other side, and for
an agent if there was anything of another player's, a person or an agent: nobody climbs by beating bots or what is their own. What a
match came to is known from the server's own copy of it.

## Protocol

| Call | Does |
|---|---|
| `POST /api/code` | `{"email": "..."}`: sends a code |
| `POST /api/sign-in` | `{"email": "...", "code": "..."}`: answers with a `session` |
| `GET /api/me` | the `name` of whoever the session belongs to, empty until they have one |
| `POST /api/look` | `{"name": "..."}`: whether a username is `free`, and if not, `why` |
| `POST /api/name` | takes it, or answers 409 if somebody was quicker |
| `GET /api/leaders?who=people&by=wins` | the ten best, and `you`. Or `who=agents`, or `by=damage` |
| `POST /api/sign-out` | ends the session that it comes with |
| `GET /api/rooms` | the rooms: `id`, `name`, whether it is `locked`, its `rules`, and `now`: host, people, agents, free tiles, whether they play |
| `POST /api/rooms` | opens one: `{"name": "...", "password": "..."}`. The password may be left out. Answers with its `id`. Needs a session, and one player has at most two |
| `GET /api/rooms/ID/play` | a WebSocket to it |

A session goes in the header `authorization: Bearer SESSION`. What is refused is answered with `{"refused": "why"}`.

A room closes once nobody is in it, or a minute after it was opened if nobody came.

Over the WebSocket, text is JSON or a command, and bytes are the match.

1. First say hello: `{"key": "...", "password": "...", "rules": "..."}`. `key` is the
   session, or `agent CODE` for a program. `rules` is what `net.rules()` says: who plays by others is sent off.
2. The room sends `{"table": ...}` whenever something changes. Say `sit 1`, `agent 0 NAME`, `champion 1 Shen Yu`, `clear 1`, `bot 2`, `ready`,
   `wait` or, as the host, `start`. What can't be done is answered with `{"refused": "why"}`.
3. `{"deal": ...}` begins the match. From then on the bytes are `Match.letter`, for `Guest.hear`, and what `Guest.steer` returns goes
   back. Programs answer with `pack_said`.
4. `{"won": "jade"}` ends it, and a few seconds later everyone is back at the table.

Whoever comes back during a match gets the deal and all steps so far.

Every tile of a program has a `code`, which the table shows to its owner alone. A connection with it is for that seat and nothing else.
It is told `{"seat": 0}`, then only deals, steps and `won`, and `{"gone": "why"}` when the tile isn't its any more. At the table it may say
`name WORDS` and `champion NAME, NAME`. While it's there nobody else holds that seat's controller, and its owner's side does again once it's
gone. `headless join` is such a program's other end.

## Limits

32 connections to a room, 200 messages a second from each, 1000 letters or 64 bytes a message. After 20 wrong passwords in a minute
a room lets nobody new in until it's over. Passwords are only kept in memory, as a hash. So are the rooms: a new version of the server ends them.
