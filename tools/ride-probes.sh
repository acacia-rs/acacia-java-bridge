#!/bin/bash
# Riding probe scenarios in turn (scripts/rides.rs), one smoke run each; prints the riding lines of each.
# Usage: tools/ride-probes.sh [ridecart ridehorse ridepig rideboat]. Heavy: runs under /tmp/jb-heavy.lock like smoke.sh.
R=$(cd "$(dirname "$0")/.." && pwd)
for one in "${@:-rideboat ridecart ridehorse ridepig}"; do
  for name in $one; do
    echo "== $name"
    out=$(mktemp)
    PROBE_ARGS=$name RUST_LOG=ride=debug,acacia_java_bridge::combat=debug BRIDGE_LOG_LINES=300 flock -o /tmp/jb-heavy.lock bash "$R/tools/smoke.sh" 20 > "$out" 2>&1
    grep -E "^t=|passengers|vehicle|riding|equipment of|UNDECODED|BAD |refused|dismount|correct" "$out" | cut -c1-240
    echo "(full log: $out)"
  done
done
