#!/bin/bash
# Rocket-attach A/B: N paired `phys-measure.sh glide` runs, attach on then off (ACACIA_NO_ROCKET_ATTACH), one
# report per run. Usage: tools/glide-ab.sh <out-dir> [pairs]. Heavy and slow: run it detached.
R=$(cd "$(dirname "$0")/.." && pwd)
out=${1:?out dir}
mkdir -p "$out"
for i in $(seq "${2:-3}"); do
  for mode in on off; do
    if [ "$mode" = off ]; then export ACACIA_NO_ROCKET_ATTACH=1; else unset ACACIA_NO_ROCKET_ATTACH; fi
    LOG=$out/glide-$mode-$i.log HEAVY_LOCK=${HEAVY_LOCK:-/tmp/jb-heavy.lock} timeout 900 "$R/tools/phys-measure.sh" glide > "$out/glide-$mode-$i.report" 2>&1
    echo "done $mode $i: $(tail -n 1 "$out/glide-$mode-$i.report")"
  done
done
