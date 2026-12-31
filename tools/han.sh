#!/bin/sh
# Run from anywhere. Leave stdout to the match protocol.
set -eu
root=$(CDPATH='' cd "$(dirname "$0")/.." && pwd)
usage() {
    echo "Usage: sh tools/han.sh {auto|agent|duel|live} [seed] | watch | batch seed... | replay file [seed]" >&2
    exit 2
}
check_seed() {
    case "$1" in ''|*[!0-9]*) usage ;; esac
    [ "$1" -le 4294967295 ] || usage
}
build() {
    mkdir -p build
    mise x -- blood build headless --release -o build/han >&2
}
[ "$#" -ge 1 ] || usage
mode=$1
shift
case "$mode" in
    replay)
        [ "$#" -ge 1 ] || usage
        # Resolve the transcript against the caller's directory before changing it.
        exec < "$1"
        shift
        mode=agent
        ;;
    watch)
        [ "$#" -eq 0 ] || usage
        cd "$root"
        exec mise x -- jq -r --unbuffered -f tools/han-map.jq
        ;;
    batch)
        [ "$#" -ge 1 ] || usage
        for seed do check_seed "$seed"; done
        cd "$root"
        build
        results=$(mktemp)
        trap 'rm -f "$results"' EXIT
        for seed do
            build/han auto "$seed" > "$results"
            # $seed is a jq variable passed with --arg.
            # shellcheck disable=SC2016
            mise x -- jq -sce --arg seed "$seed" '
                if length == 0 then error("missing match result")
                else last | del(.units) + {seed: ($seed | tonumber), capped: (.winner == "")} end
            ' "$results"
        done
        exit 0
        ;;
    auto|agent|duel|live) ;;
    *) usage ;;
esac
[ "$#" -le 1 ] || usage
seed=${1-5}
check_seed "$seed"
cd "$root"
if [ "$mode" = live ]; then
    export ASHEN_HAN="$seed"
    exec sh play/run.sh --open
fi
build
exec build/han "$mode" "$seed"
