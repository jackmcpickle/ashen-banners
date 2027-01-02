#!/bin/sh
# run.sh: serves the whole game on localhost:8128. run.sh build: makes the static site in play/dist instead.
set -eu
cd "$(dirname "$0")/.."
rm -rf build/play
mkdir -p build/play/assets
mise x -- blood run tools.glsl.main -- build/play/shared.glsl
mise x -- blood build play --release --emit cdylib --target wasm32-unknown-unknown -o build/play/game.wasm
# Only what the game reads, as play/build.rs lists it.
(cd assets && find . \( -name '*.abm' -o -name '*.abt' -o -name 'font.*' -o -name 'OFL-*.txt' \) -type f | cpio -pdm --quiet ../build/play/assets)
mkdir -p build/play/web
cp -R web/titles build/play/web/
cd play
# Prefer the toolchain that rustup installed the wasm target into.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
if [ "${1:-}" = build ]; then
    # Relative addresses, because GitHub Pages serves it from a folder.
    exec mise x -- trunk build --release --locked --public-url ./
fi
exec mise x -- trunk serve --release --port 8128 "$@"
