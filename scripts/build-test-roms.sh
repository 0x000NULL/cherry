#!/bin/sh
# Build WLA-DX at scripts/wla-dx-pin.txt (cached in <tools dir>/wla-dx-<tag>) and assemble Cherry's
# own test ROMs: tests/roms/<name>/<name>.asm -> tests/roms/<name>/build/<name>.sms (gitignored).
# Windows twin: scripts/build-test-roms.ps1. Needs git, cmake and a C compiler.
#   sh scripts/build-test-roms.sh [tools dir]     (default: tools)
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
TOOLS="${1:-$ROOT/tools}"
read -r TAG COMMIT < "$ROOT/scripts/wla-dx-pin.txt"
WLA="$TOOLS/wla-dx-$TAG"
if [ ! -x "$WLA/bin/wla-z80" ] || [ ! -x "$WLA/bin/wlalink" ]; then
    rm -rf "$WLA" "$WLA-src"
    git init -q "$WLA-src"
    git -C "$WLA-src" remote add origin https://github.com/vhelin/wla-dx.git
    git -C "$WLA-src" fetch -q --depth 1 origin "$COMMIT"
    git -C "$WLA-src" checkout -q --detach FETCH_HEAD
    cmake -S "$WLA-src" -B "$WLA-src/build" -DCMAKE_BUILD_TYPE=Release > /dev/null
    cmake --build "$WLA-src/build" --target wla-z80 wlalink -j 4 > /dev/null
    mkdir -p "$WLA/bin"
    cp "$WLA-src/build/binaries/wla-z80" "$WLA-src/build/binaries/wlalink" "$WLA/bin/"
    rm -rf "$WLA-src"
    echo "WLA-DX: built $TAG ($COMMIT)"
else
    echo "WLA-DX: cached $TAG"
fi
for dir in "$ROOT"/tests/roms/*/; do
    name="$(basename "$dir")"
    [ -f "$dir/$name.asm" ] || continue
    mkdir -p "$dir/build"
    (cd "$dir" && "$WLA/bin/wla-z80" -o "build/$name.o" "$name.asm" && \
        printf '[objects]\nbuild/%s.o\n' "$name" > build/link.txt && \
        "$WLA/bin/wlalink" -S build/link.txt "build/$name.sms")
    echo "built tests/roms/$name/build/$name.sms"
done
