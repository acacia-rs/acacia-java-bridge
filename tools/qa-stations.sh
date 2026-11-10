# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, R, client_clean): the brewing stand, trading and beacon
# screens on the real client. Checks: brewing trade beacon (by name only). Pixel = 213 + 2x, 120 + 2y at GUI scale 2;
# a 176x166 screen is at gui (125, 37), the 276x166 trade screen at (75, 37), the 230x219 beacon screen at (98, 10).
# Hotbar slot n of the brewing and beacon screens is at x 495 + 36n (brewing) / 497 + 36n (beacon); the scene's dirt is slot 0.

# open_block <command that places it>: look down at the block two south and use it. The BDS `tp ... facing` aim tried
# for anvilcreative left the view level (brewing and beacon missed the block), so the relative look stays.
open_block() {
  echo "cmdv=placed@@$1 look=0,200 wait=1 open=20 wait=0.5"
}

# librarian: a villager two blocks south of the player, summoned again until BDS reports one (a slow BDS drops console lines).
# Slowness 255 pins it: a villager that wandered off the crosshair (seen in a trade.offers failure) made every open click miss.
librarian() {
  echo "cmdv=Found@@execute+as+Bridge+at+@s+run+summon+villager+~+~+~2+0+0+minecraft:become_librarian@@testfor+@e[type=villager] cmd=effect+@e[type=villager]+slowness+300+255+true wait=1"
}

# Brewing: awkward potion, blaze powder and golden carrot are shift-clicked into the stand; the brew (20 s) turns the
# potion into night vision, so the bottle slot's colour changes. The first shot is the empty stand, the second the
# filled one with the arrow running, the third the finished brew.
check_brewing() {
  local k="cmd=give+Bridge+potion+1+4 cmd=give+Bridge+blaze_powder+2 cmd=give+Bridge+golden_carrot+1 wait=1"
  k+=" $(open_block setblock+0+-60+2+brewing_stand) shot=$OUT/brew-1-empty.png down=Shift_L click=531,494 click=567,494 click=603,494 up=Shift_L"
  k+=" wait=4 shot=$OUT/brew-2-brewing.png wait=20 shot=$OUT/brew-3-done.png Escape=0.1 wait=1"
  run brewing AFTER_JOIN=1 BDS_GREP="Gave|placed|ERROR" KEYS="$k"
  verdict brewing.panel "$(gt "$(img color "$OUT/brew-1-empty.png" 198,198,198 6)" 0.05; echo $?)" "$OUT/brew-1-empty.png"
  verdict brewing.fill "$(gt "$(img diff "$OUT/brew-1-empty.png" "$OUT/brew-2-brewing.png" 213,120,1067,600)" 0.003; echo $?)" "$OUT/brew-2-brewing.png"
  verdict brewing.done "$(gt "$(img diff "$OUT/brew-2-brewing.png" "$OUT/brew-3-done.png" 213,120,1067,600)" 0.001; echo $?)" "$OUT/brew-3-done.png"
  verdict brewing.log "$(client_clean brewing; echo $?)" "$OUT/brewing.client.log"
}

# Trading: a librarian two blocks south; the second offer (emeralds and a book for an enchanted book) is clicked, its
# result shift-clicked. Shots: the screen with its offers, the offer selected (payment in the slots, result shown), after
# the trade.
check_trade() {
  local k="cmd=give+Bridge+emerald+64 cmd=give+Bridge+book+8 $(librarian) look=0,0 open=20 wait=0.5"
  k+=" shot=$OUT/trade-1-offers.png click=453,290 wait=2 shot=$OUT/trade-2-selected.png down=Shift_L click=819,284 up=Shift_L wait=2 shot=$OUT/trade-3-done.png Escape=0.1 wait=1"
  run trade AFTER_JOIN=1 BDS_GREP="Gave|Summon|ERROR" KEYS="$k"
  verdict trade.offers "$(gt "$(img color "$OUT/trade-1-offers.png" 198,198,198 6)" 0.05; echo $?)" "$OUT/trade-1-offers.png"
  verdict trade.select "$(gt "$(img diff "$OUT/trade-1-offers.png" "$OUT/trade-2-selected.png" 213,120,1067,600)" 0.002; echo $?)" "$OUT/trade-2-selected.png"
  verdict trade.take "$(gt "$(img diff "$OUT/trade-2-selected.png" "$OUT/trade-3-done.png" 213,120,1067,600)" 0.001; echo $?)" "$OUT/trade-3-done.png"
  verdict trade.log "$(client_clean trade; echo $?)" "$OUT/trade.client.log"
}

# Beacon: an iron pyramid of one layer, one ingot shift-clicked into the payment slot, speed picked and confirmed.
# Shots: the screen, payment in and power picked, after the confirm (the client closes the screen).
check_beacon() {
  local k="cmd=fill+-1+-61+1+1+-61+3+iron_block cmd=give+Bridge+iron_ingot+3 wait=1"
  k+=" $(open_block setblock+0+-60+2+beacon) shot=$OUT/beacon-1-open.png down=Shift_L click=533,548 up=Shift_L wait=2"
  k+=" click=537,206 wait=1 shot=$OUT/beacon-2-paid.png click=758,376 wait=2 shot=$OUT/beacon-3-confirmed.png"
  run beacon AFTER_JOIN=1 BDS_GREP="Gave|placed|ERROR" KEYS="$k"
  verdict beacon.panel "$(gt "$(img color "$OUT/beacon-1-open.png" 198,198,198 6)" 0.05; echo $?)" "$OUT/beacon-1-open.png"
  verdict beacon.pay "$(gt "$(img diff "$OUT/beacon-1-open.png" "$OUT/beacon-2-paid.png" 213,120,1067,600)" 0.0005; echo $?)" "$OUT/beacon-2-paid.png"
  verdict beacon.confirm "$(gt "$(img diff "$OUT/beacon-2-paid.png" "$OUT/beacon-3-confirmed.png" 213,120,1067,600)" 0.01; echo $?)" "screen closes: $OUT/beacon-3-confirmed.png"
  verdict beacon.log "$(client_clean beacon; echo $?)" "$OUT/beacon.client.log"
}
