#!/bin/sh
# opens.sh FOLDER WORDS: serves a built site and opens it in Chrome without a window, until the page says WORDS in
# its console. Fails after four minutes, or as soon as the page says it stopped.
set -eu
[ -d "$1" ] || { echo "no folder $1" >&2; exit 1; }
chrome=$(command -v google-chrome || echo "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
work=$(mktemp -d)
# Chrome may still be writing to its profile, and what is left there harms nothing.
trap 'kill $chrome_pid $server_pid 2>/dev/null || true; wait 2>/dev/null || true; rm -rf "$work" 2>/dev/null || true' EXIT
chrome_pid=
python3 -m http.server 8139 --bind 127.0.0.1 -d "$1" >/dev/null 2>&1 &
server_pid=$!
sleep 1
"$chrome" --headless=new --no-sandbox --user-data-dir="$work/profile" --use-angle=swiftshader --enable-unsafe-swiftshader \
  --window-size=320,200 --enable-logging=stderr http://127.0.0.1:8139/ 2> "$work/log" &
chrome_pid=$!
for _ in $(seq 240); do
  if grep -q "CONSOLE.*$2" "$work/log"; then echo "$1 opens"; exit 0; fi
  if grep -q 'CONSOLE.*\(panicked\|stopped\|Uncaught\|compile here\)' "$work/log" || ! kill -0 "$chrome_pid" 2>/dev/null; then break; fi
  sleep 1
done
grep CONSOLE "$work/log" >&2 || tail -20 "$work/log" >&2
echo "$1 never said \"$2\"" >&2
exit 1
