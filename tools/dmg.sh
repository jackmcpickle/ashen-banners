#!/bin/sh
# dmg.sh [VERSION]: builds the app and packs it as build/Ashen-Banners-VERSION.dmg. Run on a Mac.
set -e
cd "$(dirname "$0")/.."
version=${1:-0.0.0}
dmg="build/Ashen-Banners-$version.dmg"
sh tools/app.sh "$version"

work=$(mktemp -d)
trap 'hdiutil detach -quiet "$work/mnt" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir "$work/root" "$work/mnt"
ditto "build/Ashen Banners.app" "$work/root/Ashen Banners.app"
ln -s /Applications "$work/root/Applications"
# hdiutil sometimes finds its own volume busy, most often on CI machines.
for try in 1 2 3; do
  hdiutil create -quiet -ov -volname "Ashen Banners" -srcfolder "$work/root" -format UDZO "$dmg" && break
  [ "$try" -lt 3 ] || exit 1
  sleep 5
done

# Open what was packed, the way a player would.
hdiutil verify -quiet "$dmg"
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/mnt" "$dmg"
codesign --verify --strict "$work/mnt/Ashen Banners.app"
packed=$(plutil -extract CFBundleShortVersionString raw "$work/mnt/Ashen Banners.app/Contents/Info.plist")
[ "$packed" = "$version" ] || { echo "the packed app says $packed, not $version" >&2; exit 1; }
echo "built $dmg"
