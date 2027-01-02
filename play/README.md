# Temple of the Last Bell in a browser

The whole game on a web page, with WebGL 2. The match, the scene and the sound are the same Blood as on a Mac, compiled to a WebAssembly module. This folder holds what surrounds it:

| File | What |
|---|---|
| `page.blood` | what the page calls: load, one frame, a block of sound |
| `keys.blood` | what the page tells of the keyboard and mouse. `game/browsed.blood` makes the game's input of it |
| `src/page.rs` | fetches the files, answers the calls of `game/native/host.h`, runs the frames and plays the sound |
| `src/online.rs` | carries what the game says to the server and back: see `game/online.blood` |
| `src/draw.rs` | the passes of `game/native/metal_host.m` in WebGL |
| `src/shaders.rs` | the shaders' text. `tools/glsl.blood` turns `shade.inc` and `effects.inc` into GLSL, so that both hosts share their shading |
| `src/vert.glsl`, `src/frag.glsl` | the counterpart of `metal.inc` |
| `src/pace.rs` | how many pixels to draw, by which frames come late |

After the normal Blood setup, install Rust via rustup and run

```sh
rustup target add wasm32-unknown-unknown
sh play/run.sh
```

Then open [localhost:8128](http://localhost:8128/). Add `?watch=5` to the address to look on at match 5 between bots. `mise run site` builds this page and the [Jade Ford scene](../web/README.md) into `build/site`, as they are published on GitHub Pages.

What each view sees, and at which level of detail, is decided in `scene/plan.blood` for every host. A change to `metal_host.m`, `metal.inc` or `host.h` usually needs its twin here. Changes to `shade.inc` and `effects.inc` carry over by themselves, as long as they keep to what C, Metal and GLSL share.

## With others

"Play online" on the title leads to the rooms of the [game server](../server/README.md). A page that is served from this computer can use a server
of its own: run `sh server/run.sh`, and add `?server=http://127.0.0.1:8130` to the address. The codes for signing in are in that server's output.
A page from anywhere else ignores this, so that no link can send a session to somebody else's server.

`blood test game tools.glsl` checks the input and the shader text, and `cargo test` in this folder the pace. `sh tools/opens.sh play/dist "Temple of the Last Bell is ready"` opens a built page in Chrome and fails if a shader doesn't compile.

## What differs from the Mac

- Browsers take Escape for themselves while the game holds the pointer, so losing the pointer pauses the match.
- A page can't time the GPU. The picture's resolution follows frames that come late.
- There is no diary of the last matches.
