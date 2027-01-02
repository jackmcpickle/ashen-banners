#!/bin/sh
# run.sh: builds the game server and runs it on localhost:8130, where guests need no account. run.sh build: only builds
# it, in build/server/worker. run.sh start: only runs what was built. run.sh deploy: builds it and puts it on the internet.
set -eu
cd "$(dirname "$0")/.."
start() {
  cd server
  export WRANGLER_SEND_METRICS=false
  exec mise x -- wrangler dev --port 8130 --var GUESTS:local --persist-to "${ASHEN_STATE:-../build/server/state}"
}
if [ "${1:-}" = start ]; then start; fi
mkdir -p build/server
mise x -- blood build server --release --emit cdylib --target wasm32-unknown-unknown -o build/server/match.wasm
export CARGO_TARGET_DIR="$PWD/build/server/target"
# Prefer the toolchain that rustup installed the wasm target into.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
cd server
mise x -- worker-build --release --out-dir ../build/server/worker
# The match is a module beside the Worker's own, and has to be named as one.
glue=../build/server/worker/index_bg.js
sed "s#from 'match.wasm'#from './match.wasm'#" "$glue" > "$glue.new"
mv "$glue.new" "$glue"
grep -q "from './match.wasm'" "$glue"
cp ../build/server/match.wasm ../build/server/worker/
if [ "${1:-}" = build ]; then exit; fi
if [ "${1:-}" = deploy ]; then exec mise x -- wrangler deploy; fi
cd ..
start
