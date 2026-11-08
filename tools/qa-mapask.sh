# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, R, client_clean, plain, frames_at from qa-frames.sh): the
# MapInfoRequest ask path on the real client. Checks: mapask mapunasked (by name only). docs/DESIGN.md, Maps outside the inventory.
# A map dropped from a chest is no case: `replaceitem block ... map` makes the empty `map` item, which has no map id to ask for.

# map_asks <log>: `map=<id> answered_ms=<n|none> before=<k> ...` per ask, see tools/qa-mapask.py
map_asks() { python3 -I "$R/tools/qa-mapask.py" "$1"; }

# JAVA_BRIDGE_TEST_ASK_MAPS=1 makes the bridge ask for every map once. The walker hangs a map in the frame the client placed
# (as framemap); BDS must answer the request with a picture packet and the frame must show it.
check_mapask() {
  local k="cmd=gamemode+creative+Bridge cmd=fill+3+-60+8+13+-57+8+stone cmd=replaceitem+entity+Bridge+slot.hotbar+1+frame+1"
  k+=" wait=1 $(frames_at 8) 2=0.1 wait=0.3 mouse3=0.2 wait=1 cmd=tp+Walker+8.5+-60+5.5 wait=1"
  k+=" cmd=tp+Bridge+8.5+-60+3.5+facing+8.5+-60+8 wait=1.5 shot=$OUT/mapask-0-empty.png"
  k+=" cmd=replaceitem+entity+Walker+slot.hotbar+0+map+1 wait=6 cmd=tp+Walker+12.5+-60+3.5 wait=1.5 shot=$OUT/mapask-1-map.png"
  run mapask SCENE=1 WALKER_MAP=8,-59,7 WALKER_STAY=1 AFTER_JOIN=1 JAVA_BRIDGE_TEST_ASK_MAPS=1 RUST_LOG=frames=debug,maps=trace BRIDGE_LOG_LINES=6000 BDS_GREP="Replaced|ERROR" KEYS="$k"
  local asks
  asks=$(map_asks "$OUT/mapask.log")
  verdict mapask.asked "$(plain "$OUT/mapask.log" | grep -q 'asking for a map'; echo $?)" "$(echo "$asks" | tr '\n' ' ')"
  verdict mapask.answered "$(echo "$asks" | grep -qE 'answered_ms=[0-9]'; echo $?)" "picture packet after the request: $OUT/mapask.log"
  verdict mapask.render "$(gt "$(img diff "$OUT/mapask-0-empty.png" "$OUT/mapask-1-map.png" 213,120,1067,600)" 0.01; echo $?)" "read $OUT/mapask-1-map.png"
  verdict mapask.log "$(client_clean mapask; echo $?)" "$OUT/mapask.client.log"
}

# A map made before the bridge joined (scene.sh PRE_BRIDGE_MAP: the walker fills it, hangs it in a frame and leaves): BDS has
# nothing to push, so the bridge must ask without the TEST hook, BDS must answer, and the frame must show the picture.
check_mapunasked() {
  local k="cmd=gamemode+creative+Bridge wait=2 cmd=tp+Bridge+8.5+-60+3.5+facing+8.5+-60+8 wait=8 shot=$OUT/mapunasked-1.png"
  run mapunasked PRE_BRIDGE_MAP=1 AFTER_JOIN=1 RUST_LOG=frames=debug,maps=trace BRIDGE_LOG_LINES=6000 KEYS="$k"
  local asks
  asks=$(map_asks "$OUT/mapunasked.log")
  verdict mapunasked.asked "$(plain "$OUT/mapunasked.log" | grep -q 'asking for a map'; echo $?)" "$(echo "$asks" | tr '\n' ' ')"
  verdict mapunasked.answered "$(echo "$asks" | grep -qE 'answered_ms=[0-9]+ before=0'; echo $?)" "no packet before the ask, a picture after: $OUT/mapunasked.log"
  verdict mapunasked.render "$(gt "$(img color "$OUT/mapunasked-1.png" 127,178,56 40)" 0.005; echo $?)" "green map in the frame: read $OUT/mapunasked-1.png"
  verdict mapunasked.log "$(client_clean mapunasked; echo $?)" "$OUT/mapunasked.client.log"
}
