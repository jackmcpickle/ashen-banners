#!/bin/sh
# refs.sh [OUTDIR]: takes the reference pictures with the software renderer, in a throwaway Linux container.
#
#   sh tools/refs.sh                 pictures go to build/refs, and tests/golden stays as it is
#   sh tools/refs.sh build/refs --write   the same, then replaces tests/golden with them
#
# Needs Docker, or something that answers to its command. The container sees a copy of the tracked files as
# they are now, changed or not, and is removed afterwards.
set -eu
cd "$(dirname "$0")/.."
out=${1:-build/refs}
write=${2:-}
case $write in "" | --write) ;; *) echo "usage: sh tools/refs.sh [OUTDIR [--write]]" >&2; exit 2 ;; esac

version=$(sed -n 's/^ *toolchain: "\(.*\)"$/\1/p' workspace.blood)
[ -n "$version" ] || { echo "refs: no toolchain in workspace.blood" >&2; exit 1; }
# From the release's own list. A new Blood needs its sums here.
case $version in
  0.0.30)
    arm64=db755c912a1de54152ba1cb7bebcc0cf7266356416df4f29e650df3bae96a387
    x86_64=634709a5df3dcea0b6922ad6d48c426cfe92987f1457c4a13e678ab4915cf1ab ;;
  *) echo "refs: add the checksums of Blood $version for Linux to tools/refs.sh" >&2; exit 1 ;;
esac

docker info > /dev/null || { echo "refs: Docker isn't answering" >&2; exit 1; }
rm -rf "$out"
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Deleted files are still tracked until they're committed.
git ls-files -z | xargs -0 sh -c 'for f; do [ ! -e "$f" ] || printf "%s\0" "$f"; done' sh > "$work/files"
tar --null -T "$work/files" -cf "$work/game.tar"

cat > "$work/inside.sh" <<'INSIDE'
set -eu
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -qq -y --no-install-recommends ca-certificates clang curl git libc6-dev > /dev/null
case $(uname -m) in aarch64) arch=arm64 sum=$ARM64 ;; *) arch=x86_64 sum=$X86_64 ;; esac
curl -fsSL -o /tmp/blood.tar.gz "https://github.com/anomalyco/blood/releases/download/v$VERSION/blood-$VERSION-linux-$arch.tar.gz"
echo "$sum  /tmp/blood.tar.gz" | sha256sum -c -
mkdir /opt/blood /game
tar -xzf /tmp/blood.tar.gz -C /opt/blood
blood=$(find /opt/blood -type f -name blood -perm -u+x | head -1)
PATH=$(dirname "$blood"):$PATH
export PATH BLOOD_TOOLCHAIN_AUTO=0
# A Mac adds notes of its own to the archive.
tar --warning=no-unknown-keyword -xf /work/game.tar -C /game
cd /game
blood pkg fetch
blood build --release game.main -o build/ashen
sh tools/golden.sh /game/build/ashen /out ppm
INSIDE

docker run --rm -e VERSION="$version" -e ARM64="$arm64" -e X86_64="$x86_64" \
  -v "$work:/work:ro" -v "$out:/out" ubuntu:24.04 sh /work/inside.sh
n=$(find "$out" -name '*.ppm' | wc -l)
[ "$n" -eq 6 ] || { echo "refs: $n pictures instead of 6" >&2; exit 1; }
echo "took 6 pictures in $out"
[ -z "$write" ] || blood run tools.refs.main -- "$out"
