#!/bin/sh
# Builds the tests, `tests/check.hsy`, with the compiler of `HSY_COMPILER` (`bootstrap/hsy` by
# default, built from `bootstrap/` when missing) and runs them: `tests/check.sh [suite...]`.
set -e
cd "$(dirname "$0")/.."
if [ -z "${HSY_COMPILER:-}" ]; then
    [ -x bootstrap/hsy ] || [ -x bootstrap/hsy.exe ] || bootstrap/build.sh
    HSY_COMPILER="$PWD/bootstrap/hsy"
    [ -x bootstrap/hsy.exe ] && HSY_COMPILER="$PWD/bootstrap/hsy.exe"
    export HSY_COMPILER
fi
mkdir -p target
"$HSY_COMPILER" build tests/check.hsy -o target/check
exec target/check "$@"
