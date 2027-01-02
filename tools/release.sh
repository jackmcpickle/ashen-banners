#!/bin/sh
# release.sh: releases the commit at the tip of main. Commits that call for no version get a patch one.
# Run by the release workflow, which provides GH_TOKEN. The version, changelog and tag come from
# cocogitto. Nothing public changes until the disk image is built and uploaded to a draft.
set -eu
cd "$(dirname "$0")/.."

git fetch -q origin main
if [ "$(git rev-parse HEAD)" != "$(git rev-parse FETCH_HEAD)" ]; then
  echo "main has moved on; the run for its newest commit makes the release"
  exit 0
fi

# A release made by hand pushes its own commit, which needs no second one.
if git describe --exact-match --tags --match 'v[0-9]*' HEAD >/dev/null 2>&1; then
  echo "this commit is already released"
  exit 0
fi

bump=--auto
tag=$(cog bump --auto --dry-run)
# With nothing to release, cog prints a sentence here instead of a tag, and still succeeds.
case $tag in
  v[0-9]*) ;;
  "No conventional commits"*) bump=--patch; tag=$(cog bump --patch --dry-run) ;;
  *) echo "cog gave no version: $tag" >&2; exit 1 ;;
esac
cog bump "$bump"
version=${tag#v}
[ "$(git describe --exact-match --tags HEAD)" = "$tag" ] || { echo "HEAD is not tagged $tag" >&2; exit 1; }

sh tools/dmg.sh "$version"
dmg="Temple-of-the-Last-Bell-$version.dmg"
(cd build && shasum -a 256 "$dmg" > "$dmg.sha256")
cog changelog --at "$tag" > build/notes.md
[ "$bump" = --auto ] || printf '\nNothing a player would notice.\n' >> build/notes.md

# The tag is still local, and gh refuses that unless it is told the branch.
gh release create "$tag" --draft --target main --title "Temple of the Last Bell $version" --notes-file build/notes.md \
  "build/$dmg" "build/$dmg.sha256"
# The changelog commit and its tag land together or not at all.
if ! git push --atomic origin HEAD:refs/heads/main "refs/tags/$tag"; then
  gh release delete "$tag" --yes
  exit 1
fi
# If only this step fails, publish by hand with the same command.
gh release edit "$tag" --draft=false --latest
