#!/bin/sh
# check.sh [SECONDS]: starts the game server on this computer, has two people and an agent play on it over real
# connections, and fails unless their matches stay the same as the server's.
set -eu
cd "$(dirname "$0")/.."
mkdir -p build/server
mise x -- blood build --release headless.main -o build/server/headless
sh server/run.sh build
log=build/server/check.txt
sh server/run.sh start >"$log" 2>&1 &
server=$!
# The server is a family of processes, which goes when its shell does.
trap 'pkill -P "$server" 2>/dev/null || true; kill "$server" 2>/dev/null || true' EXIT
at=127.0.0.1:8130
tries=0
until curl -fs "http://$at/api/rooms" >/dev/null; do
  tries=$((tries + 1))
  if [ "$tries" -gt 60 ]; then cat "$log" >&2; exit 1; fi
  sleep 1
done
room=$(curl -fs -X POST -d '{"name":"Check","password":"pea"}' "http://$at/api/rooms" | mise x -- jq -er .id)
if build/server/headless visit "ws://$at/api/rooms/$room/play" 12 wrong 2>build/server/wrong.txt; then
  echo "a wrong password was let in" >&2
  exit 1
fi
grep -q "the password is wrong" build/server/wrong.txt
if ! build/server/headless visit "ws://$at/api/rooms/$room/play" "${1:-24}" pea; then
  cat "$log" >&2
  exit 1
fi
curl -fs "http://$at/api/rooms" | mise x -- jq -e '.rooms | any(.name == "Check" and .locked and .now.playing and .now.agents == 1)' >/dev/null
echo "the server holds up"
