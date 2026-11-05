#!/bin/bash
# Riding probe scenarios in turn (scripts/rides.rs, rides2.rs), one smoke run each; prints the riding lines of each.
# Usage: tools/ride-probes.sh [name[:seconds] ...] (default 20 s each; scenario names in java_probe/scripts.rs, `ride*`).
# Heavy: runs under /tmp/jb-heavy.lock like smoke.sh.
R=$(cd "$(dirname "$0")/.." && pwd)
for one in "${@:-rideboat ridecart ridehorse ridepig}"; do
  for item in $one; do
    name=${item%%:*}
    secs=20
    [ "$item" = "$name" ] || secs=${item##*:}
    echo "== $name"
    out=$(mktemp)
    PROBE_ARGS=$name PROBE_TIMEOUT=$((secs + 40)) RUST_LOG=ride=debug,acacia_java_bridge::ride=debug,acacia_java_bridge::combat=debug BRIDGE_LOG_LINES=300 flock -o /tmp/jb-heavy.lock bash "$R/tools/smoke.sh" "$secs" > "$out" 2>&1
    grep -E "^t=|passengers|vehicle|riding|equipment of|UNDECODED|BAD |refused|dismount|correct|teleport|spawn frame|chat: " "$out" | grep -v "^chat: .*Success\|^chat: Summon" | cut -c1-240
    echo "(full log: $out)"
  done
done
