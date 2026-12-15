#!/bin/sh
# Builds every benchmark into bench/bin/, and the memory probe `measure`. `HSY` names the compiler:
# by default `bootstrap/hsy` of this clone when it is built, else `hsy` from PATH.
set -e
cd "$(dirname "$0")"
if [ -z "$HSY" ]; then
    if [ -x ../bootstrap/hsy ]; then HSY=../bootstrap/hsy; else HSY=hsy; fi
fi
mkdir -p bin
cc -O2 -o measure measure.c
for b in fib sieve mandel matmul hashmap sort strings; do
    cc -O2 -o bin/c_$b c/$b.c
    c++ -O2 -o bin/cpp_$b cpp/$b.cpp
    rustc -C opt-level=3 -o bin/rs_$b rs/$b.rs
    "$HSY" build hsy/$b.hsy --release -o bin/hsy_$b --emit-c
    cc -std=c11 -O2 -o bin/hsyO2_$b bin/hsy_$b.c -lm
done
echo "built bench/bin/"
