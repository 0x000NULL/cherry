#!/bin/sh
# Fetch the CPU test data into a tests directory (CI; scripts/fetch-tests.ps1 is the Windows twin,
# with the same pins). Needs git, curl, sha256sum.
#   sh scripts/fetch-tests.sh <tests dir>
#
# - SingleStepTests/z80 (MIT) at scripts/sst-pin.txt into <tests dir>/z80 (v1: 1604 JSON files,
#   1.3 GB unpacked; cached between runs by the pin).
# - zexdoc.com and zexall.com (Frank D. Cringle, GPL-2.0) from agn453/ZEXALL at a pinned commit,
#   SHA-256 checked, into <tests dir>/zex.
# - FluBBa's SMS VDP Test v1.31 (no licence stated; fetched from its author's host on SMS Power!,
#   never redistributed), SHA-256 checked, into <tests dir>/flubba/VDPTEST.sms.
set -eu
DIR="$1"
mkdir -p "$DIR"
HERE="$(dirname "$0")"

SST="$(head -n1 "$HERE/sst-pin.txt")"
if [ "$(git -C "$DIR/z80" rev-parse -q --verify HEAD 2>/dev/null)" != "$SST" ]; then
    rm -rf "$DIR/z80"
    git init -q "$DIR/z80"
    git -C "$DIR/z80" remote add origin https://github.com/SingleStepTests/z80.git
    git -C "$DIR/z80" fetch -q --depth 1 origin "$SST"
    git -C "$DIR/z80" checkout -q --detach FETCH_HEAD
    echo "z80 SST: $SST"
else
    echo "z80 SST: cached"
fi

ZEX_COMMIT=8f71d418bae69a476a5a0e5c6e122c8801b8d9f4
mkdir -p "$DIR/zex"
for pair in "zexdoc.com 34923a7ed82285d3038b2d54bd64899e12173eebb61f9d07b4fc72e78af2ae8f" \
            "zexall.com 6e2da55147a04f28d303d5da6a1e6b771557ac244653590a0f24a2d39c8537e8"; do
    set -- $pair
    if [ -f "$DIR/zex/$1" ] && echo "$2  $DIR/zex/$1" | sha256sum -c --quiet - 2>/dev/null; then
        echo "$1: cached"
    else
        curl -fsSL --retry 3 -o "$DIR/zex/$1" "https://raw.githubusercontent.com/agn453/ZEXALL/$ZEX_COMMIT/$1"
        echo "$2  $DIR/zex/$1" | sha256sum -c --quiet - || { echo "$1: checksum mismatch" >&2; rm -f "$DIR/zex/$1"; exit 1; }
        echo "$1: $ZEX_COMMIT"
    fi
done

VDPTEST_URL=https://www.smspower.org/uploads/Homebrew/SMSVDPTest-SMS-1.31.zip
VDPTEST_SHA=6b8f113e54c084d542ae2f87951451724b4dfa85eae95f3b9a5121e6b1bd1179
if [ -f "$DIR/flubba/.pin" ] && [ "$(cat "$DIR/flubba/.pin")" = "$VDPTEST_SHA" ]; then
    echo "SMS VDP Test: cached"
else
    tmp="$(mktemp -d)"
    curl -fsSL --retry 3 -A "Mozilla/5.0" -o "$tmp/vdptest.zip" "$VDPTEST_URL"
    echo "$VDPTEST_SHA  $tmp/vdptest.zip" | sha256sum -c --quiet - || { echo "SMS VDP Test: checksum mismatch" >&2; exit 1; }
    rm -rf "$DIR/flubba"
    mkdir -p "$DIR/flubba"
    unzip -q -j "$tmp/vdptest.zip" VDPTEST.sms -d "$DIR/flubba"
    rm -rf "$tmp"
    echo "$VDPTEST_SHA" > "$DIR/flubba/.pin"
    echo "SMS VDP Test: 1.31"
fi
