# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, client_clean): the scoreboard sidebar's sort order on the
# real client. Check: board (by name only). Fake players Alice 9, Dan 3, Cat 12, Bob 3, Eve 7 on one objective, set in
# that order so Dan (created first) and Bob tie against the alphabet. Shots: descending (Bedrock's default), ascending
# (the bridge sends negated scores with a red fixed number format), then Alice changed to 1 while ascending. READ the
# pngs: top to bottom Cat 12, Alice 9, Eve 7, then the 3s, for the first and the reverse for the second, the numbers
# real (not negative). Ties come out by owner (`b<scoreboard id>`) on Java, see docs/DESIGN.md (Scoreboard).

board_k() {
  local k="wait=1 shot=$OUT/board-0-base.png cmd=scoreboard+objectives+add+pts+dummy+Points"
  k+=" cmd=scoreboard+players+set+Alice+pts+9 cmd=scoreboard+players+set+Dan+pts+3 cmd=scoreboard+players+set+Cat+pts+12"
  k+=" cmd=scoreboard+players+set+Bob+pts+3 cmd=scoreboard+players+set+Eve+pts+7 cmd=scoreboard+objectives+setdisplay+sidebar+pts+descending"
  k+=" wait=2 shot=$OUT/board-1-descending.png cmd=scoreboard+objectives+setdisplay+sidebar+pts+ascending wait=2 shot=$OUT/board-2-ascending.png"
  k+=" cmd=scoreboard+players+set+Alice+pts+1 wait=2 shot=$OUT/board-3-changed.png"
  echo "$k"
}

check_board() {
  run board AFTER_JOIN=1 RUST_LOG=hud=debug BRIDGE_LOG_LINES=60 BDS_GREP="Alice|Success|ERROR" KEYS="$(board_k)"
  local side="900,230,1067,480" red=255,85,85
  verdict board.descending "$(gt "$(img diff "$OUT/board-0-base.png" "$OUT/board-1-descending.png" "$side")" 0.01; echo $?)" "$OUT/board-1-descending.png"
  verdict board.ascending "$(gt "$(img diff "$OUT/board-1-descending.png" "$OUT/board-2-ascending.png" "$side")" 0.01; echo $?)" "order flips: $OUT/board-2-ascending.png"
  verdict board.changed "$(gt "$(img diff "$OUT/board-2-ascending.png" "$OUT/board-3-changed.png" "$side")" 0.002; echo $?)" "$OUT/board-3-changed.png"
  verdict board.red "$(gt "$(img color "$OUT/board-2-ascending.png" "$red" 10)" 0.0005; echo $?)" "red numbers present: $OUT/board-2-ascending.png"
  verdict board.log "$(client_clean board; echo $?)" "$OUT/board.client.log"
}
