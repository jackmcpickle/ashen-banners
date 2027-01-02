#!/bin/sh
# check.sh [SECONDS]: starts the game server on this computer, signs someone in, has them and their agent play a guest over
# real connections, and fails unless their matches stay the same as the server's. No email leaves the computer: Wrangler
# writes down what would be sent.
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
# Nobody has an account yet.
rm -rf build/server/check-state
ASHEN_STATE=../build/server/check-state sh server/run.sh start >"$log" 2>&1 &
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
# say WHAT JSON [SESSION]: the answer to a request, and its status.
say() { curl -s -w ' %{http_code}' -X POST -H "authorization: Bearer ${3:-}" -d "$2" "http://$at/api/$1"; }
# expect STATUS WHAT JSON [SESSION]
expect() {
  want=$1
  shift
  got=$(say "$@")
  case $got in *" $want") ;; *) echo "$1 $2: $got instead of $want" >&2; exit 1 ;; esac
}
expect 400 code '{"email":"nobody"}'
expect 200 code '{"email":" Mad.T@Example.com "}'
expect 429 code '{"email":"mad.t@example.com"}'
sleep 1
code=$(sed -n 's/^Subject: \([0-9]\{6\}\) is your code.*/\1/p' "$log" | tail -1)
[ -n "$code" ] || { echo "no code was sent" >&2; exit 1; }
other=$(printf '%06d' $(((1$code + 1) % 1000000)))
expect 401 sign-in "{\"email\":\"mad.t@example.com\",\"code\":\"$other\"}"
expect 401 sign-in "{\"email\":\"old.reed@example.com\",\"code\":\"$code\"}"
session=$(say sign-in "{\"email\":\"mad.t@example.com\",\"code\":\"$code\"}" | sed -n 's/.*"session":"\([0-9a-f]*\)".*/\1/p')
[ "${#session}" = 64 ] || { echo "nobody was signed in" >&2; exit 1; }
# A code is good once, and a room needs someone who opens it.
expect 401 sign-in "{\"email\":\"mad.t@example.com\",\"code\":\"$code\"}"
expect 401 rooms '{"name":"Nobody'"'"'s"}'
# ask PATH SESSION: the answer to a question.
ask() { curl -fs -H "authorization: Bearer $2" "http://$at/api/$1"; }
# A name comes before the first match, and nobody gets one that somebody has.
ask me "$session" | grep -q '"name":""' || { echo "a new player has a name already" >&2; exit 1; }
say look '{"name":"Mad T"}' "$session" | grep -q '"free":true' || { echo "a free name isn't free" >&2; exit 1; }
expect 401 look '{"name":"Mad T"}'
expect 400 name '{"name":"Bot 4"}' "$session"
expect 200 name '{"name":" Mad  T "}' "$session"
expect 200 code '{"email":"old.reed@example.com"}'
sleep 1
code=$(sed -n 's/^Subject: \([0-9]\{6\}\) is your code.*/\1/p' "$log" | tail -1)
other=$(say sign-in "{\"email\":\"old.reed@example.com\",\"code\":\"$code\"}" | sed -n 's/.*"session":"\([0-9a-f]*\)".*/\1/p')
say look '{"name":"mad-t"}' "$other" | grep -q '"free":false' || { echo "a name that is taken looks free" >&2; exit 1; }
expect 409 name '{"name":"MAD T"}' "$other"
expect 200 name '{"name":"Old Reed"}' "$other"
ask me "$session" | grep -q '"name":"Mad T"' || { echo "a name wasn't kept" >&2; exit 1; }
if ask leaders "$session" | grep -q "@"; then echo "the leaderboard shows an address" >&2; exit 1; fi
room=$(curl -fs -X POST -H "authorization: Bearer $session" -d '{"name":"Check","password":"pea"}' "http://$at/api/rooms" | mise x -- jq -er .id)
if build/server/headless visit "ws://$at/api/rooms/$room/play" 12 wrong "$session" 2>build/server/wrong.txt; then
  echo "a wrong password was let in" >&2
  exit 1
fi
grep -q "the password is wrong" build/server/wrong.txt
if ! build/server/headless visit "ws://$at/api/rooms/$room/play" "${1:-24}" pea "$session"; then
  cat "$log" >&2
  exit 1
fi
# A program comes to its seat with a code, and a wrong one leads nowhere.
if build/server/headless join "$room-abcdefghij" "true" --server "ws://$at" 2>build/server/wrong.txt; then
  echo "a wrong code was let in" >&2
  exit 1
fi
grep -q "no seat here has that code" build/server/wrong.txt
if build/server/headless join abcdefghij-abcdefghij "true" --server "ws://$at" 2>build/server/wrong.txt; then
  echo "a room that isn't there let a program in" >&2
  exit 1
fi
grep -q "that room has closed" build/server/wrong.txt
curl -fs "http://$at/api/rooms" >build/server/rooms.json
if ! mise x -- jq -e '.rooms | any(.name == "Check" and .locked and .now.playing and .now.agents == 1 and (has("owner") | not))' build/server/rooms.json >/dev/null; then
  echo "the list doesn't show the match: $(cat build/server/rooms.json)" >&2
  cat "$log" >&2
  exit 1
fi
second=$(curl -fs -X POST -H "authorization: Bearer $session" -d '{"name":"Second"}' "http://$at/api/rooms" | mise x -- jq -er .id)
rm -rf build/server/desk build/server/code.txt
printf 'name Crane\nchampion Shen Yu, Bao Tie\notherwise: go road 1\n' >build/server/crane.txt
ASHEN_CODE=build/server/code.txt build/server/headless visit "ws://$at/api/rooms/$second/play" 24 "" "$session" &
visit=$!
tries=0
until [ -s build/server/code.txt ]; do
  tries=$((tries + 1))
  if [ "$tries" -gt 30 ]; then echo "no code was shown" >&2; exit 1; fi
  sleep 0.5
done
(cd build/server && exec ./headless join "$(cat code.txt)" --script crane.txt --server "ws://$at" 2>join.txt) &
program=$!
if ! wait "$visit"; then
  cat build/server/join.txt "$log" >&2
  kill "$program" 2>/dev/null || true
  exit 1
fi
# It has to be there still, and playing.
if ! kill "$program" 2>/dev/null || ! grep -q "the match is on. Bao Tie is yours" build/server/join.txt; then
  echo "the agent didn't play: $(cat build/server/join.txt)" >&2
  exit 1
fi
sleep 1
expect 429 rooms '{"name":"Third"}' "$session"
expect 200 sign-out '' "$session"
expect 401 rooms '{"name":"Third"}' "$session"
echo "the server holds up"
