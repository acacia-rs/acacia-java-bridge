#!/bin/bash
# The modded client's menus under Xvfb, no server: starts at the title screen, waits WAIT seconds, then runs
# KEYS (tools/xkeys.py steps; `click=x,y` and `shot=<png>` for menus). Usage: tools/ui-shot.sh <wait> <steps...>
# Heavy: takes HEAVY_LOCK for the whole run.
R=$(cd "$(dirname "$0")/.." && pwd)
exec flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" bash -c '
  repo=$1 wait=$2; shift 2
  rm -f "$repo/mod/run/logs/latest.log"
  Xvfb :97 -screen 0 1280x720x24 +extension GLX +render -nolisten tcp -noreset 2> /dev/null &
  xvfb=$!
  sleep 1
  DISPLAY=:97 LIBGL_ALWAYS_SOFTWARE=1 setsid "$repo/mod/gradlew" -p "$repo/mod" runClient --console=plain -q > /dev/null 2>&1 &
  client=$!
  sleep "$wait"
  uv run -q --with python-xlib "$repo/tools/xkeys.py" :97 "$@"
  kill -- -$client 2>/dev/null; sleep 2; kill -9 -- -$client 2>/dev/null; kill $xvfb
  echo "--- client log (filtered)"
  grep -E "ERROR|Exception|acacia_bridge" "$repo/mod/run/logs/latest.log" | grep -vE "authlib|Realms|OpenGL|SoundSystem|user properties|HTTP_ERROR" | cut -c1-300 | head -20
' _ "$R" "$@"
