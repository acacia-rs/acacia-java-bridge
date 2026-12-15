#!/bin/bash
# End-to-end smoke test: lease a pooled BDS, start the bridge against it, join with java_probe.
# Builds first (only what the run needs; the probe via tools/probe-build.sh), under HEAVY_LOCK like tools/check.sh. Usage: tools/smoke.sh [probe seconds];
# SCENE=1 as client-shot.sh; PROBE_ARGS=walk runs the probe's movement script; TIMES=1 prints per-phase seconds.
R=$(cd "$(dirname "$0")/.." && pwd)
. "$R/tools/lib.sh"
t0=$(now)
log=$(mktemp)
examples=()
[ -z "$SCENE" ] || examples+=(--example bedrock_walker)
(cd "$R" && flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" cargo build -j 2 --bin acacia-java-bridge "${examples[@]}" > "$log" 2>&1)
status=$?
[ $status != 0 ] || { bash "$R/tools/probe-build.sh" --bin java_probe >> "$log" 2>&1; status=$?; }
grep -E "error|warning|Finished" "$log" | cut -c1-300 | head -30
[ $status = 0 ] || exit 1
[ -z "$TIMES" ] || phase build "$t0"
export TIMES T0=$(now)
export ACACIA_BRIDGE_TOKEN=$(head -c16 /dev/urandom | od -An -tx1 | tr -d " \n")  # the login token both the bridge and the client read
POOL=${POOL:-/srv/agents/work/acacia/acacia/tools/bds-pool.sh}
exec bash "$POOL" run bash -c '
  repo=$1 seconds=$2 out=$(mktemp)
  . "$repo/tools/scene.sh"; . "$repo/tools/lib.sh"
  phase lease "$T0"; t=$(now)
  "$repo/target/debug/acacia-java-bridge" --offline Bridge --server "127.0.0.1:$BDS_PORT" > "$out" 2> "$out.err" &
  bridge=$!
  wait_for "$out" event 120
  cat "$out"
  phase bridge-ready "$t"; t=$(now)
  port=$(grep -o "\"port\":[0-9]*" "$out" | cut -d: -f2)
  [ -n "$port" ] && scene_start "$repo" "$out"
  [ -n "$port" ] && timeout "${PROBE_TIMEOUT:-60}" "$repo/probe/target/debug/java_probe" "127.0.0.1:$port" "$seconds" $PROBE_ARGS
  phase probe "$t"
  scene_stop "$out"
  kill $bridge 2>/dev/null; wait $bridge 2>/dev/null
  [ -z "$KEEP_ERR" ] || cp "$out.err" "$KEEP_ERR"
  echo "--- bridge stderr (tail)"; tail -n "${BRIDGE_LOG_LINES:-15}" "$out.err" | cut -c1-"${BRIDGE_LOG_WIDTH:-300}"
' _ "$R" "${1:-5}"
