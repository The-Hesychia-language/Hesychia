#!/bin/sh
# Builds the Hesychia compiler from the C it was translated to, with nothing but a C compiler:
# `bootstrap/hsy` (`hsy.exe` on Windows), from the C file of this machine, `<triple>.c`. `CC`
# picks the C compiler (`cc` by default); `HSY_TRIPLE` picks another file, to build with a cross
# compiler for instance.
set -e
cd "$(dirname "$0")"
if [ -n "$HSY_TRIPLE" ]; then
    case "$HSY_TRIPLE" in
        *-windows-*) out=hsy.exe; flags="-static -Wl,--stack,8388608" ;;
        *) out=hsy; flags="" ;;
    esac
    ${CC:-cc} -std=c11 -O2 -fno-strict-aliasing -o "$out" "$HSY_TRIPLE.c" $flags -lm
    echo "built $(pwd)/$out"
    exit 0
fi
case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    aarch64 | arm64) arch=aarch64 ;;
    riscv64) arch=riscv64 ;;
    *) echo "no bootstrap C for the processor $(uname -m)" >&2; exit 1 ;;
esac
case "$(uname -s)" in
    Linux) triple=$arch-linux-gnu; out=hsy; flags="" ;;
    Darwin) triple=$arch-macos; out=hsy; flags="" ;;
    MINGW* | MSYS* | CYGWIN*) triple=$arch-windows-gnu; out=hsy.exe; flags="-static -Wl,--stack,8388608" ;;
    *) echo "no bootstrap C for the system $(uname -s)" >&2; exit 1 ;;
esac
${CC:-cc} -std=c11 -O2 -fno-strict-aliasing -o "$out" "$triple.c" $flags -lm
echo "built $(pwd)/$out"
