#!/bin/sh
# golden.sh BINARY OUTDIR: takes the pictures that tools/golden.blood compares.
bin=$1; out=$2; ext=${3:-png}; mkdir -p "$out"; r=0
shot() { name=$1; shift; env "$@" ASHEN_SHOT="$out/$name.$ext" "$bin" || r=1; }
shot select ASHEN_SCREEN=select ASHEN_HERO=0
shot cinder ASHEN_SCREEN=select ASHEN_HERO=5 ASHEN_SIDE=cinder
shot start ASHEN_HERO=3 ASHEN_AT=6
shot fury ASHEN_AT=75 ASHEN_FURY=3
shot battle ASHEN_AT=580
shot board ASHEN_AT=580 ASHEN_SCREEN=board
exit $r
