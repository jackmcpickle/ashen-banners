#!/bin/sh
# check.sh [SECONDS]: starts the game server on this computer, has two people and an agent play on it over real
# connections, and fails unless their matches stay the same as the server's.
set -eu
cd "$(dirname "$0")/.."
mkdir -p build/server
mise x -- blood build --release headless.main -o build/server/headless
sh server/run.sh build
at=127.0.0.1:8130
if curl -s "http://$at/" >/dev/null; then
  echo "something else answers on $at. Stop it first" >&2
  exit 1
fi
log=build/server/check.txt
sh server/run.sh start >"$log" 2>&1 &
server=$!
# The server is a family of processes, and all of them have to go.
stop() {
  for child in $(pgrep -P "$1"); do stop "$child"; done
  kill "$1" 2>/dev/null || true
}
trap 'stop "$server"' EXIT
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
curl -fs "http://$at/api/rooms" >build/server/rooms.json
if ! mise x -- jq -e '.rooms | any(.name == "Check" and .locked and .now.playing and .now.agents == 1)' build/server/rooms.json >/dev/null; then
  echo "the list doesn't show the match: $(cat build/server/rooms.json)" >&2
  cat "$log" >&2
  exit 1
fi
echo "the server holds up"
