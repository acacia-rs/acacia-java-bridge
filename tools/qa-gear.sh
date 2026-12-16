# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, R, client_clean, open_block from qa-stations.sh): item
# components and screens on the real client. Checks: tradebook anvilcreative book trim arrows horns stew beaconagain (by name only).
# Pixel = 213 + 2x, 120 + 2y at GUI scale 2; inventory screen hotbar slot n is at (495 + 36n, 494), main row r at y 378 + 36r.

# Trading: the enchanted-book offer is clicked, the result taken onto the cursor, put into a hotbar slot, and the
# inventory opened with the pointer on the book: its tooltip must list the enchantment.
check_tradebook() {
  local k="cmd=give+Bridge+emerald+64 cmd=give+Bridge+book+8 $(librarian) look=0,0 open=20 wait=0.5"
  k+=" click=453,290 wait=2 click=819,284 wait=1 shot=$OUT/tradebook-1-cursor.png click=702,494 wait=1 shot=$OUT/tradebook-2-placed.png"
  k+=" Escape=0.1 wait=1 e=0.1 waitgrey=20 wait=1 shot=$OUT/tradebook-3-inventory.png snap=0 move=603,494 waitdiff=10,0.008 shot=$OUT/tradebook-4-hover.png Escape=0.1 wait=1"
  run tradebook AFTER_JOIN=1 BDS_GREP="Gave|Summon|ERROR" KEYS="$k"
  verdict tradebook.cursor "$(gt "$(img diff "$OUT/tradebook-1-cursor.png" "$OUT/tradebook-2-placed.png" 213,120,1067,600)" 0.0005; echo $?)" "$OUT/tradebook-1-cursor.png"
  verdict tradebook.hover "$(gt "$(img diff "$OUT/tradebook-3-inventory.png" "$OUT/tradebook-4-hover.png" 213,120,1067,600)" 0.005; echo $?)" "tooltip: read $OUT/tradebook-4-hover.png"
  verdict tradebook.log "$(client_clean tradebook; echo $?)" "$OUT/tradebook.client.log"
}

# Anvil in creative: a sword is renamed; the cost shows and the result can be taken without the levels.
check_anvilcreative() {
  local k="cmd=give+Bridge+diamond_sword+1 wait=1 $(open_block setblock+0+-60+2+anvil)"
  k+=" down=Shift_L click=531,494 up=Shift_L wait=1 a=0.1 b=0.1 c=0.1 wait=1 shot=$OUT/anvilc-1-survival.png"
  k+=" cmd=gamemode+creative+Bridge wait=2 shot=$OUT/anvilc-2-creative.png Escape=0.1 wait=1"
  run anvilc AFTER_JOIN=1 BDS_GREP="Gave|placed|ERROR" KEYS="$k"
  verdict anvilcreative.cost "$(gt "$(img diff "$OUT/anvilc-1-survival.png" "$OUT/anvilc-2-creative.png" 213,120,1067,600)" 0.0003; echo $?)" "cost text red then green: read $OUT/anvilc-2-creative.png"
  verdict anvilcreative.log "$(client_clean anvilc; echo $?)" "$OUT/anvilc.client.log"
}

# book_ink <before.png> <after.png>: extra near-black pixels (fraction) in the page's text box. The page is light whatever the
# time of day, so unlike a whole-window diff this does not depend on the world behind the screen or the cursor blink.
book_ink() {
  local box=519,184,747,300
  awk -v a="$(img dark "$1" "$box")" -v b="$(img dark "$2" "$box")" 'BEGIN { print b - a }'
}

# Book and quill: opened with a right-click, text typed, closed; then the same book signed from the screen.
check_book() {
  local k="cmd=give+Bridge+writable_book+1 wait=1 1=0.1 2=0.1 wait=0.5 mouse3=0.2 wait=2 shot=$OUT/book-1-open.png h=0.1 e=0.1 l=0.1 l=0.1 o=0.1 wait=1 shot=$OUT/book-2-typed.png"
  k+=" click=536,531 wait=1 shot=$OUT/book-3-title.png t=0.1 o=0.1 m=0.1 wait=0.5 shot=$OUT/book-4-titled.png click=536,531 wait=2"
  k+=" e=0.1 wait=1.5 move=531,494 wait=1 shot=$OUT/book-5-hover.png Escape=0.1 wait=1"
  run book AFTER_JOIN=1 BDS_GREP="Gave|ERROR" KEYS="$k"
  verdict book.type "$(gt "$(book_ink "$OUT/book-1-open.png" "$OUT/book-2-typed.png")" 0.002; echo $?)" "typed text on the page: $OUT/book-2-typed.png"
  verdict book.signed "$(gt "$(img diff "$OUT/book-4-titled.png" "$OUT/book-5-hover.png" 213,120,1067,600)" 0.1; echo $?)" "title and author in the tooltip: read $OUT/book-5-hover.png"
  verdict book.log "$(client_clean book; echo $?)" "$OUT/book.client.log"
}

# Armor trim: a smithing table with a sentry template, copper and an iron chestplate; the result slot shows the trim.
check_trim() {
  local k="cmd=give+Bridge+sentry_armor_trim_smithing_template+1 cmd=give+Bridge+iron_chestplate+1 cmd=give+Bridge+copper_ingot+1 wait=1 $(open_block setblock+0+-60+2+smithing_table)"
  k+=" wait=1 shot=$OUT/trim-0-open.png down=Shift_L click=531,494 click=567,494 click=603,494 up=Shift_L wait=2 shot=$OUT/trim-1-result.png move=905,284 wait=1 shot=$OUT/trim-2-hover.png Escape=0.1 wait=1"
  run trim AFTER_JOIN=1 BDS_GREP="Gave|placed|ERROR" KEYS="$k"
  # Slot boxes, not the whole window: a window diff passed on world noise (chat fade, mobs) while the result slot stayed empty.
  verdict trim.inputs "$(gt "$(img diff "$OUT/trim-0-open.png" "$OUT/trim-1-result.png" 477,288,585,324)" 0.1; echo $?)" "$OUT/trim-1-result.png"
  verdict trim.result "$(gt "$(img diff "$OUT/trim-0-open.png" "$OUT/trim-1-result.png" 656,288,692,324)" 0.1; echo $?)" "trimmed chestplate in the result slot: read $OUT/trim-2-hover.png"
  verdict trim.log "$(client_clean trim; echo $?)" "$OUT/trim.client.log"
}

# Tipped arrows (and a suspicious stew): the inventory with the pointer on the arrow.
check_arrows() {
  local k="cmd=give+Bridge+arrow+1+7 cmd=give+Bridge+suspicious_stew+1 wait=1 e=0.1 wait=1.5 shot=$OUT/arrows-1-inventory.png move=531,494 wait=1 shot=$OUT/arrows-2-hover.png Escape=0.1 wait=1"
  run arrows AFTER_JOIN=1 BDS_GREP="Gave|ERROR" KEYS="$k"
  verdict arrows.hover "$(gt "$(img diff "$OUT/arrows-1-inventory.png" "$OUT/arrows-2-hover.png" 213,120,1067,600)" 0.003; echo $?)" "tooltip: read $OUT/arrows-2-hover.png"
  verdict arrows.log "$(client_clean arrows; echo $?)" "$OUT/arrows.client.log"
}

# Goat horn (aux 7, dream) and ominous bottle (aux 4) in hotbar 1 and 2: the tooltip names the instrument and the omen level.
check_horns() {
  local k="cmd=give+Bridge+goat_horn+1+7 cmd=give+Bridge+ominous_bottle+1+4 wait=1 e=0.1 wait=1.5 shot=$OUT/horns-1-inventory.png"
  k+=" move=531,494 wait=1 shot=$OUT/horns-2-horn.png move=567,494 wait=1 shot=$OUT/horns-3-bottle.png Escape=0.1 wait=1"
  run horns AFTER_JOIN=1 BDS_GREP="Gave|ERROR" KEYS="$k"
  verdict horns.horn "$(gt "$(img diff "$OUT/horns-1-inventory.png" "$OUT/horns-2-horn.png" 213,120,1067,600)" 0.003; echo $?)" "tooltip names Dream: read $OUT/horns-2-horn.png"
  verdict horns.bottle "$(gt "$(img diff "$OUT/horns-1-inventory.png" "$OUT/horns-3-bottle.png" 213,120,1067,600)" 0.003; echo $?)" "tooltip: read $OUT/horns-3-bottle.png"
  verdict horns.log "$(client_clean horns; echo $?)" "$OUT/horns.client.log"
}

# Suspicious stew: aux 0 (night vision) and 3 (blindness) in hotbar 1 and 2 (slot 0 holds the scene's dirt); the survival
# inventory with the pointer on one, then the creative screen (which sends SetCreativeModeSlot per hotbar slot) with the
# pointer on each. Read the shots: Java adds the effect line only for the creative grid's own stacks, so none is expected.
check_stew() {
  local k="cmd=give+Bridge+suspicious_stew+1+0 cmd=give+Bridge+suspicious_stew+1+3 wait=1 e=0.1 waitgrey=20 wait=1 shot=$OUT/stew-1-inventory.png"
  k+=" move=531,494 wait=1 shot=$OUT/stew-2-hover0.png Escape=0.1 wait=1 cmd=gamemode+creative+Bridge wait=2 e=0.1 wait=2 shot=$OUT/stew-3-creative.png"
  k+=" move=515,465 wait=1 shot=$OUT/stew-4-creative-hover0.png move=551,465 wait=1 shot=$OUT/stew-5-creative-hover3.png Escape=0.1 wait=1"
  run stew AFTER_JOIN=1 BDS_GREP="Gave|ERROR|isconnect|kick" KEYS="$k"
  verdict stew.hover "$(gt "$(img diff "$OUT/stew-1-inventory.png" "$OUT/stew-2-hover0.png" 213,120,1067,600)" 0.003; echo $?)" "tooltip: read $OUT/stew-2-hover0.png $OUT/stew-3-hover3.png $OUT/stew-4-advanced.png"
  verdict stew.log "$(client_clean stew; echo $?)" "$OUT/stew.client.log"
}

# Beacon set to speed, closed, opened again: the screen shows the power chosen.
check_beaconagain() {
  local k="cmd=fill+-1+-61+1+1+-61+3+iron_block cmd=give+Bridge+iron_ingot+3 wait=1"
  k+=" $(open_block setblock+0+-60+2+beacon) down=Shift_L click=533,548 up=Shift_L wait=2 click=537,206 wait=1 click=758,376 wait=2"
  k+=" open=20 wait=1 shot=$OUT/beaconagain-1-reopened.png Escape=0.1 wait=1"
  run beaconagain AFTER_JOIN=1 BDS_GREP="Gave|placed|ERROR" KEYS="$k"
  verdict beaconagain.shown "$(gt "$(img color "$OUT/beaconagain-1-reopened.png" 198,198,198 6)" 0.05; echo $?)" "speed chosen (highlighted): read $OUT/beaconagain-1-reopened.png"
  verdict beaconagain.log "$(client_clean beaconagain; echo $?)" "$OUT/beaconagain.client.log"
}
