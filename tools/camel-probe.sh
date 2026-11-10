#!/bin/bash
# Bedrock camel dash probe on a pooled BDS: tools/camel-probe.sh [hold ticks]; PATCH=<abs cargo config> builds against
# a patched acacia (see docs/DESIGN.md, Camel dash). Heavy: under HEAVY_LOCK for the build only.
R=$(cd "$(dirname "$0")/.." && pwd)
cfg=()
[ -z "$PATCH" ] || cfg=(--config "$PATCH")
(cd "$R" && flock -o "${HEAVY_LOCK:-/tmp/jb-heavy.lock}" cargo build -j 2 "${cfg[@]}" --example camel_dash 2>&1 | grep -E "^error|Finished" | head)
POOL=${POOL:-/srv/agents/work/acacia/acacia/tools/bds-pool.sh}
exec bash "$POOL" run bash -c '
  repo=$1 hold=$2
  c() { echo "$1" > "$BDS_DIR/console"; sleep "${2:-1}"; }
  out=$(mktemp)
  timeout 90 "$repo/target/debug/examples/camel_dash" "127.0.0.1:$BDS_PORT" "$hold" > "$out" 2>&1 &
  probe=$!
  tail -n0 -F "$BDS_DIR/bds.log" 2>/dev/null | grep -m1 "Player connected: Rider" > /dev/null
  sleep 4
  c "difficulty peaceful"; c "tp Rider 0 -60 0"; c "summon camel 0.5 -60 2.0" 2
  c "event entity @e[type=camel] minecraft:ageable_grow_up"
  c "replaceitem entity @e[type=camel] slot.saddle 0 saddle"
  c "ride Rider start_riding @e[type=camel] teleport_rider" 1
  wait $probe
  grep -E "seated|RESULT|hold t=|release t=" "$out" | cut -c1-160 | head -${LINES_MAX:-70}
' _ "$R" "${1:-20}"
