#!/bin/sh
# Exercise the installed CLI over pipes, including framing and the terminal renderer.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf 'state\r\nstep 6 112 112 walk\nauto 120\nbad\nstate\nquit\nstate\n' > "$tmp/orders"
sh tools/han.sh replay "$tmp/orders" 5 > "$tmp/replies"
build/han agent 5 < "$tmp/orders" > "$tmp/direct"
cmp "$tmp/direct" "$tmp/replies"
mise x -- jq -es '
    length == 5 and .[0].tick == 0 and .[1].tick == 6 and .[2].tick == 126
    and (.[2].cooldowns | length == 4) and (.[2].inventory | length > 0)
    and (.[3].error | type == "string") and .[2] == .[4]
' "$tmp/replies" >/dev/null
sh tools/han.sh watch < "$tmp/replies" > "$tmp/map"
grep -q "Tick 126" "$tmp/map"
printf '%0300d\nstate' 0 | build/han agent 5 > "$tmp/long"
mise x -- jq -es 'length == 2 and .[0].error and .[1].tick == 0' "$tmp/long" >/dev/null
if sh tools/han.sh batch 1 4294967296 2>/dev/null; then exit 1; fi
sh tools/han.sh batch 5 5 > "$tmp/batch"
mise x -- jq -es 'length == 2 and .[0] == .[1] and .[0].seed == 5 and .[0].tick > 0' "$tmp/batch" >/dev/null
echo "Han CLI checks passed"
