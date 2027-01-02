#!/bin/sh
# agent.sh: packs what it takes to bring an agent to an online match as build/last-bell-agent-PLATFORM.tar.gz:
# the headless program, its guides and a script to begin with. Run on a Mac, or on Linux with musl's C library.
set -eu
cd "$(dirname "$0")/.."
case "$(uname -sm)" in
  "Darwin arm64") platform=macos-arm64 target= ;;
  # One file that needs nothing of the computer it runs on.
  "Linux x86_64") platform=linux-x86_64 target=x86_64-unknown-linux-musl ;;
  *) echo "no download is made for $(uname -sm)" >&2; exit 1 ;;
esac
name=last-bell-agent
pack="build/$name-$platform.tar.gz"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p build "$work/$name"
blood pkg fetch
blood build --release headless.main ${target:+--target "$target"} -o "$work/$name/headless"
cp headless/START.md headless/script.txt "$work/$name/"
# What these two say of the project's own README is on the web for whoever has only the download.
web=https://github.com/jackmcpickle/ashen-banners/blob/main/README.md
for guide in SCRIPTS.md README.md; do
  sed "s|](\.\./README\.md|]($web|g" "agent/$guide" >"$work/$name/$guide"
done
tar -czf "$pack" -C "$work" "$name"

# Open what was packed, the way a player would, and have it play.
mkdir "$work/try"
tar -xzf "$pack" -C "$work/try"
cd "$work/try/$name"
./headless champion "Shen Yu" | grep -q "Forked Bolt"
./headless practice script.txt --matches 1 | grep -q "^won"
if ./headless join nonsense 2>said.txt; then exit 1; fi
grep -q "isn't a code" said.txt
if grep -n "](\.\./" ./*.md; then echo "a guide leads out of the download" >&2; exit 1; fi
cd - >/dev/null
echo "built $pack"
