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
