#!/bin/sh
# Writes bootstrap/hsy.c again from selfhost/, with the self-hosted compiler of bootstrap/hsy,
# then checks the fixed point: the compiler built from the new C writes that C again.
set -e
cd "$(dirname "$0")/.."
[ -x bootstrap/hsy ] || bootstrap/build.sh
bootstrap/hsy build selfhost/src/hsy.hsy --release --emit-c -o bootstrap/stage1
mv bootstrap/stage1.c bootstrap/hsy.c
rm -f bootstrap/stage1
bootstrap/build.sh
bootstrap/hsy build selfhost/src/hsy.hsy --release --emit-c -o bootstrap/stage2
rm -f bootstrap/stage2
if cmp -s bootstrap/hsy.c bootstrap/stage2.c; then
    rm -f bootstrap/stage2.c
    echo "bootstrap/hsy.c is up to date, and a fixed point"
else
    echo "the compiler built from bootstrap/hsy.c writes other C: see bootstrap/stage2.c" >&2
    exit 1
fi
