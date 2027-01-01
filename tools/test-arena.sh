#!/bin/sh
# Run from the project root. Use long turns to limit the number of player requests.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
player=./tools/arena/advance.sh
sh tools/arena.sh "$player" "$player" 5 600 > "$tmp/turns"
arena=build/arena/release/ashen-arena
build/han duel 5 < "$tmp/turns" > "$tmp/replay"
[ "$(wc -l < "$tmp/turns")" -eq "$(wc -l < "$tmp/replay")" ]
mise x -- jq -es '
    length > 1 and last.done and all(has("error") | not) and
    all(.jade.tick == .cinder.tick and .jade.winner == .cinder.winner and
        .jade.side == "jade" and .cinder.side == "cinder")
' "$tmp/replay" >/dev/null

# A human can take a seat and leave without adding an extra turn.
if printf '112 112 walk\nquit\n' | "$arena" build/han human "$player" 5 6 > "$tmp/play" 2>"$tmp/log"; then exit 1; fi
grep -q 'player left' "$tmp/log"
grep -q '^turn 0 6 112 112 walk ' "$tmp/play"
[ "$(wc -l < "$tmp/play")" -eq 1 ]

# Make the fixtures read the request before replying or stalling.
cat > "$tmp/stale" <<'PLAYER'
#!/bin/sh
read -r request
echo "1 112 112 walk"
PLAYER
cat > "$tmp/slow" <<'PLAYER'
#!/bin/sh
read -r request
sleep 15 &
echo "$!" > "$0.pid"
wait
PLAYER
chmod +x "$tmp/stale" "$tmp/slow"
for bad in stale slow; do
    if ASHEN_TIMEOUT=1 "$arena" build/han "$tmp/$bad" "$player" 5 6 > "$tmp/out" 2>"$tmp/log"; then exit 1; fi
    [ ! -s "$tmp/out" ]
    case "$bad" in
        stale) grep -q 'jade at tick 0: stale tick' "$tmp/log" ;;
        slow) grep -q 'jade at tick 0: timed out' "$tmp/log" ;;
    esac
done
# A wrapper can spawn a worker. Give the OS a moment to reap it after timeout.
sleep 1
if kill -0 "$(cat "$tmp/slow.pid")" 2>/dev/null; then
    echo 'Timed-out worker is still alive' >&2
    exit 1
fi
echo "Arena checks passed"
