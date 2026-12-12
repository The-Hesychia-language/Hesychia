#!/bin/sh
# Builds the Hesychia compiler from the C it was translated to, with nothing but a C compiler:
# `bootstrap/hsy`. `CC` picks the C compiler (`cc` by default).
set -e
cd "$(dirname "$0")"
${CC:-cc} -std=c11 -O2 -o hsy hsy.c -lm
echo "built $(pwd)/hsy"
