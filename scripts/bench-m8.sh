#!/usr/bin/env bash
# The M8 speed gate: `cherry --bench` on each exit title, best of two runs. Each row runs from
# power-on (no battery file: `--bench` never reads the saves folder) to its compat checkpoint
# frame with its compat input script and must end on that checkpoint's reviewed frame hash
# (tests/compat.toml; the core is deterministic, so the hash is the same on every machine).
# The machine follows the file name as everywhere: Phantasy Star (JP) is a Japanese SMS with the
# FM unit, Micro Machines (Europe) runs PAL (COMPAT "Region", "TV system"). Gate, per title, on
# the better of its two runs: p99 <= 16.7 ms (the 99th percentile frame time over frames 61..N)
# and fps >= the machine's own rate (59.92 NTSC, 49.70 PAL). worst and worst60 are reported, not
# gated.
#
#   scripts/bench-m8.sh ROMS      # ROMS: the folder holding sms/ and gg/ (CHERRY_ROMS)
#
# It builds the shipped profile first (`--profile dist`: fat LTO, one codegen unit, as
# release.yml does). Never judge speed under `--release`.
set -euo pipefail
roms="${1:?usage: scripts/bench-m8.sh ROMS}"
cd "$(dirname "$0")/.."
cargo build --profile dist -p cherry-frontend
cherry=target/dist/cherry
[ -x "$cherry" ] || cherry=target/dist/cherry.exe

# frames | input script | cart (under ROMS) | expected hash | rate | what is on screen at the end
rows=(
  "1300|tests/inputs/alex-kidd-play.toml|sms/Alex Kidd in Miracle World (USA, Europe, Brazil) (En) (Rev 1).sms|a79343c3682dc719|59.92|Alex Kidd: level 1 in play"
  "1400|tests/inputs/sonic-sms-play.toml|sms/Sonic The Hedgehog (USA, Europe, Brazil) (En).sms|0bf7a7ae38b23297|59.92|Sonic (SMS): Green Hill act 1 in play"
  "4200|tests/inputs/phantasy-star-save.toml|sms/Phantasy Star (USA, Europe) (Rev A).sms|354661437ce405e9|59.92|Phantasy Star: saved in Camineet"
  "3000|tests/inputs/phantasy-star-jp-town.toml|sms/Phantasy Star (JP) (1987) (Role Playing Game) (Sega Master System).sms|a394995a4cfc8312|59.92|Phantasy Star (Japan): Camineet with the FM music"
  "1800|tests/inputs/wonder-boy-iii-play.toml|sms/Wonder Boy III - The Dragon's Trap (USA, Europe).sms|9056c03820b868a5|59.92|Wonder Boy III: the opening castle"
  "3000|tests/inputs/micro-machines-race.toml|sms/Micro Machines (Europe).sms|a7b3fa538bbdc7f4|49.70|Micro Machines (PAL): the Powerboats qualifying race"
  "2100|tests/inputs/sonic-gg-play.toml|gg/Sonic The Hedgehog (Japan, USA) (En).gg|3e7e0a597cf7b7ab|59.92|Sonic (GG): Green Hill act 1 in play"
  "1800|tests/inputs/columns-play.toml|gg/Columns (USA, Europe, Brazil) (En) (Rev 2).gg|735759c9cfba5d01|59.92|Columns: a game under way"
)

fail=0
for row in "${rows[@]}"; do
  IFS='|' read -r frames input cart want rate what <<<"$row"
  best_p99=""
  best_fps=""
  for run in 1 2; do
    line=$("$cherry" --bench "$frames" --input "$input" "$roms/$cart")
    echo "run $run: $line"
    got=${line##*hash=}
    if [ "$got" != "$want" ]; then
      echo "  HASH MISMATCH ($what): got $got, want $want"
      fail=1
    fi
    p99=$(sed -n 's/.* p99=\([0-9.]*\)ms.*/\1/p' <<<"$line")
    fps=$(sed -n 's/.* fps=\([0-9.]*\) .*/\1/p' <<<"$line")
    if [ -z "$best_p99" ] || awk -v a="$p99" -v b="$best_p99" 'BEGIN { exit !(a < b) }'; then
      best_p99=$p99
      best_fps=$fps
    fi
  done
  if awk -v p="$best_p99" -v f="$best_fps" -v r="$rate" 'BEGIN { exit !(p <= 16.7 && f >= r) }'; then
    echo "  PASS  $what: p99 ${best_p99}ms, ${best_fps} fps"
  else
    echo "  FAIL  $what: p99 ${best_p99}ms, ${best_fps} fps (gate: p99 <= 16.7ms, fps >= $rate)"
    fail=1
  fi
done
exit $fail
