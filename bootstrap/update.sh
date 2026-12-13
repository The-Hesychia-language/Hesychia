#!/bin/sh
# Writes the C of every target of bootstrap/targets.txt again from compiler/ with the compiler of
# bootstrap/hsy, then builds the compiler from the new C of this machine and starts again, until
# the C it writes is the C it was built from: a fixed point. A change to the code generator takes
# two rounds: the first compiler writes the new compiler, which then writes itself.
set -e
cd "$(dirname "$0")/.."
[ -x bootstrap/hsy ] || [ -x bootstrap/hsy.exe ] || bootstrap/build.sh
compiler=bootstrap/hsy
[ -x bootstrap/hsy.exe ] && compiler=bootstrap/hsy.exe
for round in 1 2 3; do
    changed=no
    for triple in $(cat bootstrap/targets.txt); do
        # The C alone is wanted: `true` stands in for each target's C compiler.
        variable="CC_$(echo "$triple" | tr '-' '_')"
        env "$variable=true" "$compiler" build compiler/src/hsy.hsy --release --target "$triple" --emit-c -o "bootstrap/next-$triple"
        rm -f "bootstrap/next-$triple" "bootstrap/next-$triple.exe"
        if cmp -s "bootstrap/next-$triple.c" "bootstrap/$triple.c"; then
            rm "bootstrap/next-$triple.c"
        else
            mv "bootstrap/next-$triple.c" "bootstrap/$triple.c"
            changed=yes
        fi
    done
    if [ "$changed" = no ]; then
        echo "bootstrap/*.c are up to date, and a fixed point"
        exit 0
    fi
    bootstrap/build.sh
done
echo "no fixed point after 3 rounds: the compiler writes different C each time it is rebuilt" >&2
exit 1
