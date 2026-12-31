#!/bin/sh
# Keep player paths relative to the caller. Only the build runs in the repository.
set -eu
if [ "$#" -lt 2 ] || [ "$#" -gt 4 ]; then
    echo "Usage: sh tools/arena.sh JADE CINDER [SEED [TICKS]]" >&2
    exit 2
fi
root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
(
    cd "$root"
    mkdir -p build
    mise x -- blood build headless --release -o build/han
    cargo build --locked --release --manifest-path tools/arena/Cargo.toml --target-dir build/arena
) >&2
exec "$root/build/arena/release/ashen-arena" "$root/build/han" "$1" "$2" "${3-5}" "${4-30}"
