# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, client_clean, plain): chunk sections with big block palettes on
# the real client. Check: palette (by name only). One section (chunk 1,1, y -59 and -58) is filled with several hundred
# different block states, the player goes away and back so the bridge sends that chunk again, and the client must still be
# connected and draw it. The bridge logs every palette over 16 entries (`RUST_LOG=chunks=debug`: entries, bits, global).

PALETTE_COLOURS="white orange magenta light_blue yellow lime pink gray light_gray cyan purple blue brown green red black"
PALETTE_WOODS="oak spruce birch jungle acacia dark_oak mangrove cherry crimson warped"

# palette_blocks: one Bedrock block (with states) per line, distinct Java states
palette_blocks() {
  local c w d
  for c in $PALETTE_COLOURS; do echo "${c}_wool"; echo "${c}_concrete"; echo "${c}_concrete_powder"; echo "${c}_terracotta"; echo "${c}_stained_glass"; echo "${c}_glazed_terracotta"; echo "${c}_carpet"; echo "${c}_candle"; echo "${c}_stained_glass_pane"; echo "${c}_shulker_box"; done
  for w in $PALETTE_WOODS; do
    echo "${w}_planks"
    for d in 0 1 2 3; do echo "${w}_stairs [\"weirdo_direction\"=$d,\"upside_down_bit\"=false]"; echo "${w}_stairs [\"weirdo_direction\"=$d,\"upside_down_bit\"=true]"; done
    echo "${w}_slab [\"minecraft:vertical_half\"=\"bottom\"]"; echo "${w}_slab [\"minecraft:vertical_half\"=\"top\"]"
    for d in x y z; do echo "${w}_log [\"pillar_axis\"=\"$d\"]"; done
  done
  for d in $(seq 0 15); do echo "redstone_wire [\"redstone_signal\"=$d]"; done
}

PALETTE_SMALL=40

# palette_k: setblock steps: the first $PALETTE_SMALL blocks go into chunk (3,1) (a linear palette of 5-6 bits), the rest into
# chunk (1,1), y -59 then -58 (over 256 entries: the global palette)
palette_k() {
  local i=0 line
  while IFS= read -r line; do
    if [ $i -lt $PALETTE_SMALL ]; then
      printf 'cmd=setblock+%d+-59+%d+%s ' $((48 + i % 16)) $((16 + i / 16)) "${line// /+}"
    else
      printf 'cmd=setblock+%d+%d+%d+%s ' $((16 + (i - PALETTE_SMALL) % 16)) $((-59 + (i - PALETTE_SMALL) / 256)) $((16 + ((i - PALETTE_SMALL) / 16) % 16)) "${line// /+}"
    fi
    i=$((i + 1))
  done < <(palette_blocks)
}

check_palette() {
  local k="wait=1 cmd=gamemode+creative+Bridge cmd=fill+16+-61+16+31+-60+31+stone cmd=fill+48+-61+16+63+-60+31+stone $(palette_k) cmd=tp+Bridge+-200+-60+-200 wait=10"
  k+=" cmd=tp+Bridge+24+-60+10+facing+24+-60+16 wait=10 shot=$OUT/palette-1a.png look=0,100 wait=1 shot=$OUT/palette-1.png look=0,400 wait=1 shot=$OUT/palette-1b.png"
  k+=" cmd=tp+Bridge+56+-60+10+facing+56+-60+16 wait=10 shot=$OUT/palette-2a.png look=0,100 wait=1 shot=$OUT/palette-2.png"
  run palette AFTER_JOIN=1 RUST_LOG=chunks=debug BRIDGE_LOG_LINES=4000 KEYS="$k"
  local big
  big=$(plain "$OUT/palette.log" | grep 'large palette' | grep 'blocks=true' | grep -o 'entries=[0-9]* bits=[0-9]* global=[a-z]*' | sort -u | tr '\n' ' ')
  verdict palette.small "$(echo "$big" | grep -q 'global=false'; echo $?)" "linear palette over 16 entries sent: $big"
  verdict palette.global "$(echo "$big" | grep -q 'global=true'; echo $?)" "global palette sent: $big"
  verdict palette.render "$(gt "$(img bright "$OUT/palette-1.png")" 0.9; echo $?)" "still connected and drawing: read $OUT/palette-1.png $OUT/palette-2.png"
  verdict palette.log "$(client_clean palette; echo $?)" "$OUT/palette.client.log"
}
