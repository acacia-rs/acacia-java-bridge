#!/bin/bash
# Pass rate of qa-shots.sh checks, each run singly N times. Usage: tools/qa-rate.sh <runs> <tag> <check ...>
# Verdict lines land in $R/target/qa-rate/<tag>/<check>-<i>.txt (shots next to them); the summary prints PASS counts
# per verdict name. Heavy: one client run at a time under HEAVY_LOCK (taken by client-shot.sh, do not wrap in a flock).
R=$(cd "$(dirname "$0")/.." && pwd)
runs=$1 tag=$2; shift 2
base=$R/target/qa-rate/$tag
mkdir -p "$base"
# STRESS_CPUS=0-2: pin the whole pipeline (BDS, bridge, Xvfb, client) to those cores; a cheap, repeatable stand-in for a loaded
# machine that costs the other sessions nothing. The gradle daemon would escape the pin, so the client gets a one-off one.
pin=
[ -z "$STRESS_CPUS" ] || { pin="taskset -c $STRESS_CPUS"; export GRADLE_OPTS="-Dorg.gradle.workers.max=2 -Dorg.gradle.daemon=false"; }
for check in "$@"; do
  for i in $(seq "$runs"); do
    OUT=$base/$check-$i $pin bash "$R/tools/qa-shots.sh" "$check" > "$base/$check-$i.txt" 2>&1
  done
  echo "== $check ($runs runs)"
  cat "$base/$check"-*.txt | grep -E '^(PASS|FAIL)' | awk '{ n[$2]++; if ($1 == "PASS") p[$2]++ } END { for (k in n) printf "%-28s %d/%d\n", k, p[k], n[k] }' | sort
done
