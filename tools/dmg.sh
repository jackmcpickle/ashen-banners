#!/bin/sh
# dmg.sh [VERSION]: builds the app and packs it as build/Temple-of-the-Last-Bell-VERSION.dmg. Run on a Mac.
set -e
cd "$(dirname "$0")/.."
version=${1:-0.0.0}
dmg="build/Temple-of-the-Last-Bell-$version.dmg"
sh tools/app.sh "$version"

work=$(mktemp -d)
trap 'hdiutil detach -quiet "$work/mnt" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir "$work/root" "$work/mnt"
ditto "build/Temple of the Last Bell.app" "$work/root/Temple of the Last Bell.app"
ln -s /Applications "$work/root/Applications"
# hdiutil sometimes finds its own volume or image busy, most often on CI machines. Its -quiet hides errors too.
disk() {
  for try in 1 2 3; do
    if said=$(hdiutil "$@" 2>&1); then return 0; fi
    echo "hdiutil $1 failed, try $try of 3: $said" >&2
    [ "$try" = 3 ] || sleep 5
  done
  return 1
}
disk create -ov -volname "Temple of the Last Bell" -srcfolder "$work/root" -format UDZO "$dmg"

# Open what was packed, the way a player would.
disk verify "$dmg"
disk attach -nobrowse -readonly -mountpoint "$work/mnt" "$dmg"
codesign --verify --strict "$work/mnt/Temple of the Last Bell.app"
packed=$(plutil -extract CFBundleShortVersionString raw "$work/mnt/Temple of the Last Bell.app/Contents/Info.plist")
[ "$packed" = "$version" ] || { echo "the packed app says $packed, not $version" >&2; exit 1; }
echo "built $dmg"
