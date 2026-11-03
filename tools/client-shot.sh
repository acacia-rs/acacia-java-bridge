#!/bin/bash
# Real Java client end to end: lease a pooled BDS, start the bridge, run the modded client under Xvfb with
# quick-play into the bridge, screenshot after WAIT seconds. Usage: tools/client-shot.sh <out.png> [wait seconds]
# Build the bridge first (tools/smoke.sh builds it). Heavy: takes HEAVY_LOCK for the whole run.
R=$(cd "$(dirname "$0")/.." && pwd)
POOL=/srv/agents/work/acacia/acacia/tools/bds-pool.sh
exec flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" bash "$POOL" run bash -c '
  repo=$1 shot=$2 wait=$3 out=$(mktemp)
  "$repo/target/debug/acacia-java-bridge" --offline Bridge --server "127.0.0.1:$BDS_PORT" > "$out" 2> "$out.err" &
  bridge=$!
  for _ in $(seq 120); do grep -q event "$out" && break; sleep 0.5; done
  cat "$out"
  port=$(grep -o "\"port\":[0-9]*" "$out" | cut -d: -f2)
  if [ -n "$port" ]; then
    rm -f "$repo/mod/run/logs/latest.log"
    Xvfb :97 -screen 0 1280x720x24 +extension GLX +render -nolisten tcp -noreset 2> "$out.xvfb" &
    xvfb=$!
    sleep 1
    DISPLAY=:97 LIBGL_ALWAYS_SOFTWARE=1 setsid "$repo/mod/gradlew" -p "$repo/mod" runClient --console=plain -q \
      --args="--quickPlayMultiplayer 127.0.0.1:$port" > "$out.client" 2>&1 &
    client=$!
    sleep "$wait"
    ffmpeg -loglevel error -y -f x11grab -video_size 1280x720 -i :97 -frames:v 1 "$shot"
    kill -- -$client 2>/dev/null; sleep 2; kill -9 -- -$client 2>/dev/null; kill $xvfb
    echo "--- client log (filtered)"
    grep -E "ERROR|Exception|Disconnect|disconnect|Connecting|kicked|lost connection" "$repo/mod/run/logs/latest.log" | cut -c1-300 | head -20
    tail -n 5 "$out.client" | cut -c1-300
  fi
  kill $bridge 2>/dev/null; wait $bridge 2>/dev/null
  echo "--- bridge stderr (tail)"; tail -n 15 "$out.err" | cut -c1-300
' _ "$R" "$1" "${2:-90}"
