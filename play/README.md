# Temple of the Last Bell in a browser

The whole game on a web page, with WebGL 2. The match, the scene and the sound are the same Blood as on a Mac, compiled to a WebAssembly module. This folder holds what surrounds it:

| File | What |
|---|---|
| `page.blood` | what the page calls: load, one frame, a block of sound |
| `src/page.rs` | fetches the files, answers the calls of `game/native/host.h`, runs the frames and plays the sound |
| `src/draw.rs` | the passes of `game/native/metal_host.m` in WebGL |
| `src/shaders.rs` | turns `shade.inc` and `effects.inc` into GLSL, so that both hosts share their shading |
| `src/vert.glsl`, `src/frag.glsl` | the counterpart of `metal.inc` |
| `src/cull.rs` | the counterpart of `common.h` |

After the normal Blood setup, install Rust via rustup and run

```sh
rustup target add wasm32-unknown-unknown
sh play/run.sh
```

Then open [localhost:8128](http://localhost:8128/). Add `?watch=5` to the address to look on at match 5 between bots. `mise run site` builds this page and the [Jade Ford scene](../web/README.md) into `build/site`, as they are published on GitHub Pages.

A change to `metal_host.m`, `metal.inc`, `common.h` or `host.h` usually needs its twin here. Changes to `shade.inc` and `effects.inc` carry over by themselves, as long as they keep to what C, Metal and GLSL share.

`cargo test` in this folder checks culling, input and the shader text. `sh tools/opens.sh play/dist "Temple of the Last Bell is ready"` opens a built page in Chrome and fails if a shader doesn't compile.

## What differs from the Mac

- Browsers take Escape for themselves while the game holds the pointer, so losing the pointer pauses the match.
- A page can't time the GPU. The picture's resolution follows frames that come late.
- There is no diary of the last matches.
