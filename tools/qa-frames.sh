# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, client_clean, plain from qa-extra.sh): item frames and
# maps on the real client. Checks: frames framemap (by name only). docs/DESIGN.md, Maps outside the inventory.

# frames_at <x> <z-facing>: stand in front of the wall at block x, crosshair level on its centre
frames_at() { echo "cmd=tp+Bridge+$1.5+-60+5.5+facing+$1.5+-60+8 wait=1.2"; }

# Wall frames placed by right-click from a held stack, then filled by right-clicking the frame entity (the Java client sends
# an Interact; the bridge turns it into a Bedrock use of the frame block): a frame with a diamond turned once, a glow frame
# with a sword. Shots of the empty and the filled wall must differ, and the client log must stay clean.
check_frames() {
  local k="cmd=gamemode+creative+Bridge cmd=fill+3+-60+8+13+-57+8+stone cmd=replaceitem+entity+Bridge+slot.hotbar+1+frame+1"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+2+glow_frame+1 cmd=replaceitem+entity+Bridge+slot.hotbar+3+diamond+1"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+4+diamond_sword+1 wait=1 $(frames_at 5) shot=$OUT/frames-0-wall.png"
  k+=" 2=0.1 wait=0.3 mouse3=0.2 wait=1 $(frames_at 8) 3=0.1 wait=0.3 mouse3=0.2 wait=1"
  k+=" cmd=tp+Bridge+6.5+-60+3+facing+6.5+-60+8 wait=1.5 shot=$OUT/frames-1-empty.png"
  k+=" $(frames_at 5) 4=0.1 wait=0.3 mouse3=0.2 wait=1 mouse3=0.2 wait=1 $(frames_at 8) 5=0.1 wait=0.3 mouse3=0.2 wait=1"
  k+=" cmd=tp+Bridge+6.5+-60+3+facing+6.5+-60+8 wait=1.5 shot=$OUT/frames-2-filled.png"
  run frames AFTER_JOIN=1 RUST_LOG=frames=debug BRIDGE_LOG_LINES=300 BDS_GREP="Replaced|ERROR" KEYS="$k"
  verdict frames.placed "$([ "$(plain "$OUT/frames.log" | grep -c 'frames: frame pos')" -ge 2 ]; echo $?)" "$OUT/frames.log"
  verdict frames.filled "$(plain "$OUT/frames.log" | grep -q 'frame changed.*minecraft:diamond'; echo $?)" "read $OUT/frames-1-empty.png $OUT/frames-2-filled.png"
  verdict frames.render "$(gt "$(img diff "$OUT/frames-1-empty.png" "$OUT/frames-2-filled.png" 213,120,1067,600)" 0.002; echo $?)" "$OUT/frames-2-filled.png"
  verdict frames.log "$(client_clean frames; echo $?)" "$OUT/frames.client.log"
}

# A map in a frame the player never held: the walker (a second Bedrock player) fills one and hangs it in the frame the
# client placed; BDS sends the picture, the bridge relays it, and the frame must change from blank to a map.
check_framemap() {
  local k="cmd=gamemode+creative+Bridge cmd=fill+3+-60+8+13+-57+8+stone cmd=replaceitem+entity+Bridge+slot.hotbar+1+frame+1"
  k+=" wait=1 $(frames_at 8) 2=0.1 wait=0.3 mouse3=0.2 wait=1 cmd=tp+Walker+8.5+-60+5.5 wait=1"
  k+=" cmd=tp+Bridge+8.5+-60+3.5+facing+8.5+-60+8 wait=1.5 shot=$OUT/framemap-0-empty.png"
  k+=" cmd=replaceitem+entity+Walker+slot.hotbar+0+map+1 wait=6 cmd=tp+Walker+12.5+-60+3.5 wait=1.5 shot=$OUT/framemap-1-map.png"
  run framemap SCENE=1 WALKER_MAP=8,-59,7 WALKER_STAY=1 AFTER_JOIN=1 RUST_LOG=frames=debug,maps=debug BRIDGE_LOG_LINES=3000 BRIDGE_LOG_WIDTH=2000 BDS_GREP="Replaced|ERROR" KEYS="$k"
  verdict framemap.sent "$(plain "$OUT/framemap.log" | grep -q 'frame changed.*minecraft:filled_map'; echo $?)" "$OUT/framemap.log"
  verdict framemap.render "$(gt "$(img diff "$OUT/framemap-0-empty.png" "$OUT/framemap-1-map.png" 213,120,1067,600)" 0.01; echo $?)" "read $OUT/framemap-1-map.png"
  verdict framemap.log "$(client_clean framemap; echo $?)" "$OUT/framemap.client.log"
}

# Another player's held map: the walker fills a map and keeps it in hand next to the player.
check_mapheld() {
  local k="cmd=gamemode+creative+Bridge cmd=tp+Walker+4.5+-60+3.5+facing+4.5+-60+0.5 wait=1 cmd=tp+Bridge+4.5+-60+0.5+facing+4.5+-60+3.5 wait=1.5 shot=$OUT/mapheld-0-before.png"
  k+=" cmd=replaceitem+entity+Walker+slot.hotbar+0+map+1 wait=6 cmd=tp+Walker+4.5+-60+2.5+facing+4.5+-60+0.5 wait=1.5 shot=$OUT/mapheld-1-held.png"
  run mapheld SCENE=1 WALKER_MAP=1 WALKER_STAY=1 AFTER_JOIN=1 RUST_LOG=maps=debug BRIDGE_LOG_LINES=300 BDS_GREP="Replaced|ERROR" KEYS="$k"
  verdict mapheld.render "$(gt "$(img diff "$OUT/mapheld-0-before.png" "$OUT/mapheld-1-held.png" 213,120,1067,600)" 0.003; echo $?)" "read $OUT/mapheld-1-held.png"
  verdict mapheld.log "$(client_clean mapheld; echo $?)" "$OUT/mapheld.client.log"
}
