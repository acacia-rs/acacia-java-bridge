#!/bin/bash
# Real Java client end to end: lease a pooled BDS, start the bridge, run the modded client under Xvfb with
# quick-play into the bridge, screenshot after WAIT seconds. Usage: tools/client-shot.sh <out.png> [wait seconds]
# SCENE=1 adds mobs and a walking second player (see tools/scene.sh). KEYS="w=3 ..." presses keys in the client
# (tools/xkeys.py), starting KEYS_SECONDS (default 10) before the shot, or with AFTER_JOIN=1 once the world renders
# (then use shot=<png> steps; CONSOLE_STEPS runs from the same moment; the final shot is still taken).
# JOIN_LOG=<pattern> and JOIN_SETTLE=<s> change what AFTER_JOIN waits for in the client log and the pause after it.
# Build the bridge first (tools/smoke.sh builds it). Heavy: takes HEAVY_LOCK for the whole run.
R=$(cd "$(dirname "$0")/.." && pwd)
export ACACIA_BRIDGE_TOKEN=$(head -c16 /dev/urandom | od -An -tx1 | tr -d " \n")  # the login token both the bridge and the client read
POOL=${POOL:-/srv/agents/work/acacia/acacia/tools/bds-pool.sh}
exec flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" bash "$POOL" run bash -c '
  repo=$1 shot=$2 wait=$3 out=$(mktemp)
  . "$repo/tools/scene.sh"
  scene_pre_bridge "$repo" "$out"
  if [ -n "$GUI_JOIN" ]; then
    # GUI_JOIN=1: no bridge of ours and no token in the client; its Bedrock join screen (address saved here) spawns the bridge
    unset ACACIA_BRIDGE_TOKEN
    mkdir -p "$repo/mod/run/config"
    printf "last.address=127.0.0.1:%s\nlast.username=Bridge\n" "$BDS_PORT" > "$repo/mod/run/config/acacia_bridge.properties"
    echo "{\"event\":\"gui\",\"port\":0}" > "$out"
    sleep 1 & bridge=$!
    qp="--quickPlayMultiplayer 127.0.0.1:1"  # refused: lands on the disconnect screen, whose back button leads to the server list
  else
    "$repo/target/debug/acacia-java-bridge" --offline Bridge --server "127.0.0.1:$BDS_PORT" > "$out" 2> "$out.err" &
    bridge=$!
  fi
  . "$repo/tools/lib.sh"
  wait_for "$out" event 120
  cat "$out"
  port=$(grep -o "\"port\":[0-9]*" "$out" | cut -d: -f2)
  if [ -n "$port" ]; then
    scene_start "$repo" "$out"
    rm -f "$repo/mod/run/logs/latest.log"
    # -displayfd: the server takes a free display number, so a session running its own Xvfb is never shared or killed
    Xvfb -displayfd 7 -screen 0 1280x720x24 +extension GLX +render -nolisten tcp -noreset 7> "$out.display" 2> "$out.xvfb" &
    xvfb=$!
    for _ in $(seq 100); do [ -s "$out.display" ] && break; sleep 0.1; done
    disp=":$(head -n1 "$out.display")"
    DISPLAY=$disp LIBGL_ALWAYS_SOFTWARE=1 setsid "$repo/mod/gradlew" -p "$repo/mod" runClient --console=plain -q $CLIENT_GRADLE_ARGS \
      --args="${qp-"--quickPlayMultiplayer 127.0.0.1:$port"}" > "$out.client" 2>&1 &
    client=$!
    if [ -n "$KEYS" ]; then
      if [ -n "$AFTER_JOIN" ]; then
        # keys and CONSOLE_STEPS start once the world renders; shots are the shot= steps
        # 300 s: client start to world render was 29-59 s solo, 94-109 s with the pipeline on one busy core; 150 left no margin
        wait_for "$repo/mod/run/logs/latest.log" "${JOIN_LOG:-Resizing Chunk Sections}" 300 || echo "client never rendered the world (JOIN_LOG wait timed out)"
        sleep "${JOIN_SETTLE:-4}"
        console_steps &
      else
        # key steps (tools/xkeys.py) end just before the shot
        sleep "$((wait - ${KEYS_SECONDS:-10}))"
      fi
      uv run -q --with python-xlib "$repo/tools/xkeys.py" "$disp" $KEYS
      sleep 1
    else
      sleep "$wait"
    fi
    timeout 30 ffmpeg -loglevel error -y -f x11grab -video_size 1280x720 -i "$disp" -frames:v 1 "$shot"
    kill -- -$client 2>/dev/null
    for _ in $(seq 20); do kill -0 $client 2>/dev/null || break; sleep 0.1; done
    kill -9 -- -$client 2>/dev/null; kill $xvfb
    echo "--- client log (filtered)"
    grep -E "ERROR|Exception|Disconnect|disconnect|Connecting|kicked|lost connection" "$repo/mod/run/logs/latest.log" | cut -c1-300 | head -20
    tail -n "${CLIENT_LOG_LINES:-5}" "$out.client" | cut -c1-300
  fi
  [ -z "$BDS_GREP" ] || { echo "--- bds log"; grep -E "$BDS_GREP" "$BDS_DIR/bds.log" | cut -c1-200 | tail -n 20; }
  scene_stop "$out"
  kill $bridge 2>/dev/null; wait $bridge 2>/dev/null
  echo "--- bridge stderr (tail)"; tail -n "${BRIDGE_LOG_LINES:-15}" "$out.err" | cut -c1-"${BRIDGE_LOG_WIDTH:-300}"
' _ "$R" "$1" "${2:-90}"
