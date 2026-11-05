#!/bin/bash
# Headless repro of the intermittent "Loading terrain..." hang after a dimension change: runs the java_probe `dimloop`
# scenario N times (default 10) and prints each run's LOADING lines (the probe's model of what the 26.3 client needs to
# leave its loading screen) plus a total. Exit 1 if any level was stuck. Logs land in $OUT (default target/dim-loop).
# Usage: tools/dim-loop.sh [runs]. Heavy: wrap in `flock -o /tmp/jb-heavy.lock`; the inner builds use HEAVY_LOCK.
R=$(cd "$(dirname "$0")/.." && pwd)
OUT=${OUT:-$R/target/dim-loop}
export HEAVY_LOCK=${HEAVY_LOCK:-/tmp/jb-heavy-inner.lock}
mkdir -p "$OUT"
ready=0 stuck=0
for i in $(seq "${1:-10}"); do
  PROBE_TIMEOUT=100 PROBE_ARGS=dimloop bash "$R/tools/smoke.sh" 74 > "$OUT/run-$i.log" 2>&1
  line=$(grep "LOADING SUMMARY" "$OUT/run-$i.log")
  echo "run $i: ${line:-NO SUMMARY (see $OUT/run-$i.log)}"
  grep -E "LOADING (STUCK|chunk)" "$OUT/run-$i.log"
  ready=$((ready + $(echo "$line" | awk '{print $4 + 0}')))
  stuck=$((stuck + $(echo "$line" | awk '{print $6 + 0}')))
done
echo "TOTAL ready $ready stuck $stuck"
[ "$stuck" = 0 ]
