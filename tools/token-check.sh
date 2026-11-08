#!/bin/bash
# Login-token check on the real client against a fake loopback server (tools/token-probe.py) that asks the bridge's
# auth query. Usage: tools/token-check.sh dev|installed|installed-notoken. Prints what the server saw.
#   dev: dev client with ACACIA_BRIDGE_TOKEN set          -> must answer with the token
#   installed: -PnotDev client (fabric.development=false) with ACACIA_BRIDGE_TOKEN set -> must NOT answer
# Heavy: one client run; wrap with HEAVY_LOCK like qa-shots.sh (flock -o).
R=$(cd "$(dirname "$0")/.." && pwd)
mode=${1:?dev|installed}
T=$(mktemp -d)
flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" bash -c '
  R=$1 T=$2 mode=$3
  python3 -I "$R/tools/token-probe.py" "$T/port" "$T/result" &
  probe=$!
  for _ in $(seq 50); do [ -s "$T/port" ] && break; sleep 0.1; done
  Xvfb :96 -screen 0 1280x720x24 +extension GLX +render -nolisten tcp -noreset 2> "$T/xvfb" &
  xvfb=$!
  for _ in $(seq 50); do [ -S /tmp/.X11-unix/X96 ] && break; sleep 0.1; done
  extra=
  [ "$mode" = dev ] || extra=-PnotDev=1
  export ACACIA_BRIDGE_TOKEN=secrettoken0123456789abcdef0123
  rm -f "$R/mod/run/logs/latest.log"
  DISPLAY=:96 LIBGL_ALWAYS_SOFTWARE=1 setsid "$R/mod/gradlew" -p "$R/mod" runClient --console=plain -q --max-workers 2 $extra \
    --args="--quickPlayMultiplayer 127.0.0.1:$(cat "$T/port")" > "$T/client" 2>&1 &
  client=$!
  for _ in $(seq 1500); do [ -s "$T/result" ] && break; sleep 0.1; done
  grep -h "fabric.development" "$R/mod/.gradle/loom-cache/launch.cfg"
  echo "server saw: $(cat "$T/result" 2>/dev/null || echo nothing)"
  grep -i "development\|acacia" "$R/mod/run/logs/latest.log" | cut -c1-200 | head -5
  kill -- -$client 2>/dev/null; sleep 2; kill -9 -- -$client 2>/dev/null; kill $xvfb $probe 2>/dev/null
' _ "$R" "$T" "$mode"
