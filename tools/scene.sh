# Sourced inside a bds-pool job (BDS_DIR/BDS_PORT set). scene_start always makes the world peaceful (the flat
# world's slimes knock the idle player around, which reads as movement drift) and gives the bridge's player
# (offline name Bridge) dirt to place; with SCENE set it also runs
# tools/scene.txt on the BDS console and starts a walking second Bedrock player. scene_stop ends that walker.
scene_start() {
  printf 'difficulty peaceful\ngive Bridge dirt 64\n' > "$BDS_DIR/console"
  # PRE_CONSOLE=<command>: before the client joins (e.g. a dimension change, to join mid-dimension)
  [ -z "$PRE_CONSOLE" ] || { echo "$PRE_CONSOLE" > "$BDS_DIR/console"; sleep "${PRE_CONSOLE_WAIT:-4}"; }
  # CONSOLE_AFTER=<s> CONSOLE=<command>: one console command once the client has joined
  [ -z "$CONSOLE" ] || (sleep "${CONSOLE_AFTER:-40}"; echo "$CONSOLE" > "$BDS_DIR/console") &
  [ -n "$SCENE" ] || return 0
  "$1/target/debug/examples/bedrock_walker" "127.0.0.1:$BDS_PORT" > "$2.walker" 2>&1 &
  walker=$!
  cat "$1/tools/scene.txt" > "$BDS_DIR/console"
}

# PRE_BRIDGE_MAP=1 (run before the bridge starts): the walker fills a map and hangs it in a frame at (8,-59,7), then leaves, so
# the map's picture is made before the bridge's Bedrock player ever joins (BDS then has nothing to push to it)
scene_pre_bridge() {
  [ -n "$PRE_BRIDGE_MAP" ] || return 0
  . "$1/tools/lib.sh"
  WALKER_MAP=8,-59,7 WALKER_STAY=1 "$1/target/debug/examples/bedrock_walker" "127.0.0.1:$BDS_PORT" > "$2.prewalker" 2>&1 &
  local pre=$!
  wait_for "$BDS_DIR/bds.log" "Player connected: Walker" 90 || { echo "prewalker never joined"; tail -n 5 "$BDS_DIR/bds.log"; cat "$2.prewalker"; }
  sleep 8
  for c in "difficulty peaceful" "fill 3 -60 8 13 -57 8 stone" "setblock 8 -59 7 frame [\"facing_direction\"=2]" "tp Walker 8.5 -60 5.5"; do
    echo "$c" > "$BDS_DIR/console"; sleep 0.6
  done
  # the console drops lines while the walker is still spawning: give the map until it is held
  for _ in 1 2 3 4 5 6; do
    echo "replaceitem entity Walker slot.hotbar 0 map 1" > "$BDS_DIR/console"
    wait_for "$2.prewalker" "walker holds a map" 8 && break
  done
  wait_for "$2.prewalker" "walker frame" 30 || { echo "prewalker never framed the map"; cat "$2.prewalker"; tail -n 8 "$BDS_DIR/bds.log"; }
  sleep 2; kill $pre 2> /dev/null; wait $pre 2> /dev/null
  echo "--- prewalker"; tail -n 3 "$2.prewalker" | cut -c1-200
}

# CONSOLE_STEPS: lines of "<seconds to wait> <command>", run in order; client-shot.sh starts it once the client joined
console_steps() {
  [ -n "$CONSOLE_STEPS" ] || return 0
  while read -r delay cmd; do sleep "$delay"; echo "$cmd" > "$BDS_DIR/console"; done <<< "$CONSOLE_STEPS"
}

scene_stop() {
  [ -n "$walker" ] || return 0
  kill $walker 2>/dev/null
  echo "--- walker"; tail -n 3 "$1.walker" | cut -c1-300
}
