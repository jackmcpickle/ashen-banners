#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p build
# Each champion is sculpted again only when their own files change. Two at a time leave the Mac usable.
printf '%s\n' 0 1 2 3 4 5 | xargs -P 2 -n 1 sh web/bake.sh
printf '%s\n' 0 1 2 3 4 | xargs -P 2 -n 1 sh web/jungle.sh
mise x -- blood run --release tools.ford.main
mise x -- blood build web --release --emit cdylib --target wasm32-unknown-unknown -o build/ford.wasm
cd web
# Prefer the toolchain that rustup installed the wasm target into.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
if [ "${1:-}" = build ]; then
    # Relative addresses, because GitHub Pages serves it from a folder.
    exec mise x -- trunk build --release --locked --public-url ./
fi
exec mise x -- trunk serve --release --port 8127 "$@"
