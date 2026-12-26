#!/bin/sh
# release.sh: releases the commit at the tip of main, when it holds a feat, a fix or a breaking change.
# Run by the release workflow, which provides GH_TOKEN. The version, changelog and tag come from
# cocogitto. Nothing public changes until the disk image is built and uploaded to a draft.
set -eu
cd "$(dirname "$0")/.."

git fetch -q origin main
if [ "$(git rev-parse HEAD)" != "$(git rev-parse FETCH_HEAD)" ]; then
  echo "main has moved on; the run for its newest commit makes the release"
  exit 0
fi

tag=$(cog bump --auto --dry-run)
# With nothing to release, cog prints a sentence here instead of a tag, and still succeeds.
case $tag in
  v[0-9]*) ;;
  "No conventional commits"*) echo "nothing to release since the last version"; exit 0 ;;
  *) echo "cog gave no version: $tag" >&2; exit 1 ;;
esac
cog bump --auto
version=${tag#v}
[ "$(git describe --exact-match --tags HEAD)" = "$tag" ] || { echo "HEAD is not tagged $tag" >&2; exit 1; }

sh tools/dmg.sh "$version"
dmg="Ashen-Banners-$version.dmg"
(cd build && shasum -a 256 "$dmg" > "$dmg.sha256")
cog changelog --at "$tag" > build/notes.md

# The tag is still local, and gh refuses that unless it is told the branch.
gh release create "$tag" --draft --target main --title "Ashen Banners $version" --notes-file build/notes.md \
  "build/$dmg" "build/$dmg.sha256"
# The changelog commit and its tag land together or not at all.
if ! git push --atomic origin HEAD:refs/heads/main "refs/tags/$tag"; then
  gh release delete "$tag" --yes
  exit 1
fi
# If only this step fails, publish by hand with the same command.
gh release edit "$tag" --draft=false --latest
