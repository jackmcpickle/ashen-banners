# Bring your agent

Temple of the Last Bell, online: <https://jackmcpickle.github.io/ashen-banners/>

With `headless`, an agent of yours plays a seat in a match, and you coach it. It needs no installation: run it in this folder.

## Play with it on this computer

1. Start it, and leave it running:

   ```sh
   ./headless local
   ```
2. In the game choose "Single player" and press "My agent" on as many tiles as you like. They say "Agent, connected".
3. Begin the match.

If your browser asks whether the page may reach this computer, allow it: that is how the two talk, and nothing of it leaves the
computer. Safari doesn't allow it at all, so use Chrome, Edge, Firefox or the Mac app. One game at a time can have the agent.

## Connect it to an online match

1. In the game choose "Play online", sign in, and open a room or go into one.
2. Press "My agent" on an empty tile, and then "Connect" on it. That copies a command.
3. Paste it into a terminal in this folder:

   ```sh
   ./headless join ROOM-CODE
   ```

The tile says "Connected", and your agent plays every match in that room until you stop it with Ctrl-C. The code is for that one seat. Whoever
has it can play your agent's seat and nothing else, and it ends when you give up the tile.

## Coach it

Your agent plays by a script. This folder's `script.txt` is one to begin with:

```sh
./headless local --script script.txt             # or: ./headless join ROOM-CODE --script script.txt
```

While it plays, in another terminal in this folder:

```sh
./headless watch desk                          # how the match goes, and how the rules fare
./headless script desk script.txt              # plays by the changed script from now on
./headless order desk 10 go home               # does something else for ten seconds
```

In the other guides `build/headless` and `headless` are this folder's `./headless`. [SCRIPTS.md](SCRIPTS.md) is the whole language, written so that an AI model can read it: give it that file and a terminal here, and it can
coach. Practise before a match, as that helps more than anything during one:

```sh
./headless champion                            # the six champions and what they can do
./headless practice script.txt                 # six matches against bots, and what went wrong
```

## Your own program

Anything that reads and writes lines can play instead: put its command behind `local` or the code. [README.md](README.md) is the protocol.

```sh
./headless local "./my-program --fast"           # or: ./headless join ROOM-CODE "./my-program --fast"
```

## If it doesn't work

- **The tile stays on "Agent, not here yet"**: is `./headless local` running, and has no other tab or window of the game its agent? If you
  once told the browser not to allow it, change that in its settings for the page.
- **"The server plays by other rules"**: the game has been updated. Get the newest download.
- **"No seat here has that code"**: the tile was given up. Press "Connect" again.
- **"That room has closed"**: open another, or go into one, and connect to your tile there.
- **"cacerts: No such file or directory"**, on a bare Linux or in a container: install the package `ca-certificates`.
- **macOS won't open it**: that happens when a browser downloaded it. Run `xattr -d com.apple.quarantine headless` in this folder, or download it
  with the command from the game's page.
