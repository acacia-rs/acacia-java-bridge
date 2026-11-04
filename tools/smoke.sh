#!/bin/bash
# End-to-end smoke test: lease a pooled BDS, start the bridge against it, join with java_probe.
# Builds first, under HEAVY_LOCK like tools/check.sh. Usage: tools/smoke.sh [probe seconds]; SCENE=1 as client-shot.sh;
# PROBE_ARGS=walk runs the probe's movement script.
R=$(cd "$(dirname "$0")/.." && pwd)
log=$(mktemp)
(cd "$R" && flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" cargo build -j 2 --bins --examples > "$log" 2>&1)
status=$?
grep -E "error|warning|Finished" "$log" | cut -c1-300 | head -30
[ $status = 0 ] || exit 1
POOL=${POOL:-/srv/agents/work/acacia/acacia/tools/bds-pool.sh}
exec bash "$POOL" run bash -c '
  repo=$1 seconds=$2 out=$(mktemp)
  . "$repo/tools/scene.sh"
  "$repo/target/debug/acacia-java-bridge" --offline Bridge --server "127.0.0.1:$BDS_PORT" > "$out" 2> "$out.err" &
  bridge=$!
  for _ in $(seq 120); do grep -q event "$out" && break; sleep 0.5; done
  cat "$out"
  port=$(grep -o "\"port\":[0-9]*" "$out" | cut -d: -f2)
  [ -n "$port" ] && scene_start "$repo" "$out"
  [ -n "$port" ] && timeout 60 "$repo/target/debug/examples/java_probe" "127.0.0.1:$port" "$seconds" $PROBE_ARGS
  scene_stop "$out"
  kill $bridge 2>/dev/null; wait $bridge 2>/dev/null
  echo "--- bridge stderr (tail)"; tail -n 15 "$out.err" | cut -c1-300
' _ "$R" "${1:-5}"
