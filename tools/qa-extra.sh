# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, R, client_clean): the checks added by the verification pass.
# Checks: toast loadretry skulls paintings stands hud hudswitch hudslots fxothers mapdeco recovery status ride ridecart ridehorse

plain() { sed 's/\x1b\[[0-9;]*m//g' "$1"; }

# Secure-chat toast ("Chat messages can't be verified", dark blue box at the top right of the window): the client
# shows it unless it can validate profile keys and Login says enforcesSecureChat (docs/DESIGN.md, Secure chat).
# toast_run <name> <ENV=value>...: shots back to back (about one a second) from the client's "Connecting to" log line, which
# is just before the Login that raises the toast. A timer from launch missed it: the client's start-up time varies by 20 s.
TOAST_SHOTS=40
toast_run() {
  local name=$1 k="wait=0.1" i; shift
  for i in $(seq -w 1 $TOAST_SHOTS); do k+=" shot=$OUT/$name-$i.png wait=0.3"; done
  env "$@" AFTER_JOIN=1 JOIN_LOG="Connecting to" JOIN_SETTLE=0 KEYS="$k" bash "$R/tools/client-shot.sh" "$OUT/$name-final.png" 100 > "$OUT/$name.log" 2>&1
  cp "$R/mod/run/logs/latest.log" "$OUT/$name.client.log" 2> /dev/null
}

# toast_frames <name>: how many shots show the toast (the box's blue covers well over 3% of the window)
toast_frames() {
  local i n=0
  for i in $(seq -w 1 $TOAST_SHOTS); do gt "$(img color "$OUT/$1-$i.png" 8,44,76 4)" 0.03 && n=$((n + 1)); done
  echo "$n"
}

check_toast() {
  toast_run toast-secure X=1
  toast_run toast-insecure JAVA_BRIDGE_TEST_INSECURE_CHAT=1
  local secure insecure
  secure=$(toast_frames toast-secure); insecure=$(toast_frames toast-insecure)
  verdict toast.secure "$([ "$secure" = 0 ]; echo $?)" "shots with the toast: $secure of $TOAST_SHOTS, none expected ($OUT/toast-secure-NN.png)"
  verdict toast.insecure "$([ "$insecure" -ge 2 ]; echo $?)" "shots with the toast: $insecure of $TOAST_SHOTS ($OUT/toast-insecure-NN.png)"
  verdict toast.log "$(client_clean toast-secure; echo $?)" "$OUT/toast-secure.client.log"
}

# Loading-terrain retry: JAVA_BRIDGE_TEST_SKIP_WAIT=1 leaves the WaitForLevelChunks event out of the first level
# started after the first PlayerLoaded (here the Nether), which strands the client on its loading screen; the bridge's
# 35 s watch must send the level again and the client must then get in.
check_loadretry() {
  local k="wait=1 shot=$OUT/loadretry-1-overworld.png cmd=execute+in+nether+run+tp+Bridge+30+70+30 wait=20 shot=$OUT/loadretry-2-stuck.png"
  k+=" wait=30 shot=$OUT/loadretry-3-recovered.png"
  run loadretry AFTER_JOIN=1 BRIDGE_LOG_LINES=60 JAVA_BRIDGE_TEST_SKIP_WAIT=1 KEYS="$k"
  local l=$OUT/loadretry.log
  verdict loadretry.stuck "$(gt "$(img diff "$OUT/loadretry-1-overworld.png" "$OUT/loadretry-2-stuck.png")" 0.3; echo $?)" "still on the loading screen: $OUT/loadretry-2-stuck.png"
  verdict loadretry.retry "$(plain "$l" | grep -q 'client still loading.*resend=true'; echo $?)" "$l"
  verdict loadretry.recovered "$(plain "$l" | grep -q 'client loaded the level.*retries=1'; echo $?)" "$OUT/loadretry-3-recovered.png"
  verdict loadretry.log "$(client_clean loadretry; echo $?)" "$OUT/loadretry.client.log"
}

# Armor stand poses: Bedrock cycles the 13 presets on a sneaking, empty-handed interact. One stand facing the player
# (yaw 180) is cycled through all of them, a second one (yaw 90) stands to its left for the yaw sign.
check_stands() {
  local i k="cmd=summon+armor_stand+0.5+-60+3+180+0 cmd=summon+armor_stand+-2.5+-60+3+90+0"
  k+=" cmd=tp+Bridge+0.5+-60+0.5+facing+0.5+-59.3+3.5 wait=2 shot=$OUT/stand-00.png down=Shift_L wait=0.5"
  for i in $(seq -w 1 12); do k+=" mouse3=0.15 wait=1.2 shot=$OUT/stand-$i.png"; done
  run stands AFTER_JOIN=1 KEYS="$k"
  verdict stands.pose "$(gt "$(img diff "$OUT/stand-00.png" "$OUT/stand-05.png")" 0.003; echo $?)" "pose changed on the client: $OUT/stand-NN.png"
  verdict stands.log "$(client_clean stands; echo $?)" "$OUT/stands.client.log"
}

# Paintings of mixed sizes: eight 4x4 wall patches, each clicked at a different block of its second row (Bedrock
# centres a painting on the clicked block and takes the biggest that fits; a corner click only fits 1x1 and 1x2).
# The bridge log lists each title with Bedrock's centre; the shots show whether every painting hangs on its patch.
check_paintings() {
  local k="wait=1" i x
  for i in 0 1 2 3 4 5 6 7; do x=$((i * 6)); k+=" cmd=fill+$x+-60+8+$((x + 3))+-57+8+stone"; done
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+1+painting+64 wait=0.5 2=0.1 wait=0.5"
  for i in 0 1 2 3 4 5 6 7; do
    x=$((i * 6))
    k+=" cmd=tp+Bridge+$((x + 2))+-60+4+facing+$((x + 1 + i % 3)).5+-60+8 wait=0.8 mouse3=0.15 wait=0.6"
  done
  k+=" cmd=tp+Bridge+11+-60+-8+facing+11+-60+8 wait=3 shot=$OUT/paintings-1.png"
  k+=" cmd=tp+Bridge+35+-60+-8+facing+35+-60+8 wait=3 shot=$OUT/paintings-2.png"
  run paintings AFTER_JOIN=1 RUST_LOG=entities=debug BRIDGE_LOG_LINES=200 KEYS="$k"
  verdict paintings.placed "$([ "$(grep -c 'AddPainting' "$OUT/paintings.log")" -ge 6 ]; echo $?)" "$(grep -o 'title: "[A-Za-z_0-9]*"' "$OUT/paintings.log" | tr '\n' ' ')"
  verdict paintings.render "$(gt "$(img diff "$OUT/paintings-1.png" "$OUT/paintings-2.png")" 0.05; echo $?)" "$OUT/paintings-1.png $OUT/paintings-2.png"
  verdict paintings.log "$(client_clean paintings; echo $?)" "$OUT/paintings.client.log"
}

# Riding (docs/DESIGN.md, Riding). ride_run <name> <keys>: one client run, then the three verdicts every vehicle shares. The
# keys board with a right-click (shots -2-seated), drive for a while (-3-moved), look from outside with F5 (-4-outside) and
# leave with shift (-5-left, still in the outside view). The bridge log names each SetPassengers.
ride_run() {
  local name=ride$1 l=$OUT/ride$1.log
  run "$name" AFTER_JOIN=1 RUST_LOG="${RIDE_LOG:-ride=debug,acacia_java_bridge::ride=debug,acacia_java_bridge::combat=debug,acacia_java_bridge::movement=debug}" BRIDGE_LOG_LINES="${RIDE_LOG_LINES:-200}" BRIDGE_LOG_WIDTH="${RIDE_LOG_WIDTH:-600}" KEYS="$2"
  verdict "$name.board" "$(plain "$l" | grep -qE "passengers.*${RIDERS:-riders=\[1\]}"; echo $?)" "SetPassengers names the player: $OUT/$name-2-seated.png"
  verdict "$name.moved" "$(gt "$(img diff "$OUT/$name-2-seated.png" "$OUT/$name-3-moved.png")" 0.02; echo $?)" "the view moved with the vehicle: $OUT/$name-3-moved.png"
  verdict "$name.left" "$(plain "$l" | grep -qE "passengers.*${LEFT:-riders=\[\]}"; echo $?)" "$OUT/$name-5-left.png"
  verdict "$name.log" "$(client_clean "$name"; echo $?)" "$OUT/$name.client.log"
  echo "      vehicle corrections: $(plain "$l" | grep -c 'correcting the vehicle'), player corrections: $(plain "$l" | grep -c 'correcting drift')"
}

# ride_tail <name> <drive keys>: the steps after the board click
ride_tail() {
  echo "wait=2.5 shot=$OUT/ride$1-2-seated.png $2 wait=0.3 shot=$OUT/ride$1-3-moved.png F5=0.1 wait=1.5 shot=$OUT/ride$1-4-outside.png Shift_L=0.3 wait=2.5 shot=$OUT/ride$1-5-left.png"
}

# A boat on a pool, boarded from the shore and paddled forward for 3 s.
check_ride() {
  local k="cmd=fill+0+-61+2+8+-61+10+water cmd=summon+boat+2+-60+3 cmd=tp+Bridge+2+-60+1.2+facing+2+-60+3 wait=2.5 look=0,245 wait=0.5 mouse3=0.15"
  ride_run "" "$k $(ride_tail "" w=3)"
}

# A minecart on a powered rail (a stone behind it launches it once the rail is powered), boarded and then launched.
check_ridecart() {
  local k="cmd=fill+0+-60+3+12+-60+3+golden_rail+[\"rail_direction\"=1] cmd=setblock+-1+-60+3+stone cmd=summon+minecart+0+-60+3"
  k+=" cmd=tp+Bridge+0+-60+1.2+facing+0+-60+3 wait=2.5 look=0,170 wait=0.5 mouse3=0.15 wait=1 cmd=setblock+0+-61+3+redstone_block"
  ride_run cart "$k $(ride_tail cart wait=3)"
}

# A tamed horse, saddled by a right-click with a saddle (the scene's hotbar slot 0), boarded and ridden forward for 2.5 s.
check_ridehorse() {
  local k="cmd=summon+horse+0+-60+3 cmd=effect+@e[type=horse]+slowness+300+255+true cmd=event+entity+@e[type=horse]+minecraft:ageable_grow_up cmd=event+entity+@e[type=horse]+minecraft:on_tame cmd=replaceitem+entity+Bridge+slot.hotbar+0+saddle"
  k+=" cmd=tp+Bridge+0+-60+1.2+facing+0+-60+3 wait=2.5 look=0,140 wait=0.5 mouse3=0.15 wait=1.5 cmd=replaceitem+entity+Bridge+slot.hotbar+0+air wait=0.5 mouse3=0.15"
  ride_run horse "$k $(ride_tail horse w=2.5)"
}

# place_skull <kind> <x>: hotbar slot 2 gets a skull of <kind>, placed on the wall at z 4 from 3.5 blocks away. BDS
# works out the pitch of `tp ... facing` from the feet, so a target at feet height (-60) aims level at block y -59.
place_skull() {
  echo "cmd=replaceitem+entity+Bridge+slot.hotbar+1+skull+1+$1 cmd=tp+Bridge+$2+-60+0+facing+$2.5+-60+4 wait=0.8 mouse3=0.15 wait=0.5"
}

# Skulls: skeleton, wither skeleton, zombie, player, creeper, dragon and piglin heads placed from items on a wall.
check_skulls() {
  local k="cmd=fill+0+-60+4+7+-59+4+stone wait=1 2=0.1 wait=0.5" kind
  for kind in 0 1 2 3 4 5 6; do k+=" $(place_skull $kind $kind)"; done
  k+=" cmd=tp+Bridge+3+-60+-2+facing+3.5+-60+4 wait=1.5 shot=$OUT/skulls-1.png"
  run skulls AFTER_JOIN=1 BDS_GREP="Success|Replaced|ERROR" KEYS="$k"
  verdict skulls.render "$(gt "$(img bright "$OUT/skulls-1.png")" 0.9; echo $?)" "seven heads in a row, in kind order: $OUT/skulls-1.png"
  verdict skulls.log "$(client_clean skulls; echo $?)" "$OUT/skulls.client.log"
}

# HUD: scoreboard sidebar, titles and action bar, boss bar. Boxes are in display pixels (the game window is 854x480
# at (213,120)): sidebar on the right edge, title and action bar mid screen, boss bar at the top centre. The wither
# needs a non-peaceful difficulty and a player who survives it (creative).
check_hud() {
  local k="wait=1 shot=$OUT/hud-0.png cmd=scoreboard+objectives+add+kills+dummy+\"Kill+Count\""
  k+=" cmd=scoreboard+objectives+setdisplay+sidebar+kills cmd=scoreboard+players+set+Alice+kills+7 cmd=scoreboard+players+set+Bob+kills+3"
  k+=" cmd=scoreboard+objectives+setdisplay+list+kills wait=1.5 shot=$OUT/hud-1-sidebar.png"
  k+=" cmd=scoreboard+players+set+Alice+kills+9 cmd=scoreboard+players+reset+Bob+kills wait=1.5 shot=$OUT/hud-2-scores.png"
  k+=" cmd=title+Bridge+times+5+400+20 cmd=title+Bridge+subtitle+§bSub+line cmd=title+Bridge+title+§6Big+Title"
  k+=" cmd=title+Bridge+actionbar+§aAction+bar+text wait=2 shot=$OUT/hud-3-titles.png"
  k+=" cmd=title+Bridge+clear wait=1.5 shot=$OUT/hud-4-cleared.png"
  k+=" cmd=difficulty+easy cmd=gamemode+creative+Bridge cmd=summon+wither+0+-55+14 wait=3 shot=$OUT/hud-5-boss.png"
  k+=" cmd=kill+@e[type=wither] wait=2 shot=$OUT/hud-6-boss-gone.png"
  run hud AFTER_JOIN=1 RUST_LOG=hud=debug BRIDGE_LOG_LINES=40 BDS_GREP="Alice|Success|ERROR" KEYS="$k"
  local side="1000,250,1067,450" title="440,250,840,420" boss="440,120,840,170"
  verdict hud.sidebar "$(gt "$(img diff "$OUT/hud-0.png" "$OUT/hud-1-sidebar.png" "$side")" 0.01; echo $?)" "$OUT/hud-1-sidebar.png"
  verdict hud.scores "$(gt "$(img diff "$OUT/hud-1-sidebar.png" "$OUT/hud-2-scores.png" "$side")" 0.002; echo $?)" "$OUT/hud-2-scores.png"
  verdict hud.titles "$(gt "$(img diff "$OUT/hud-2-scores.png" "$OUT/hud-3-titles.png" "$title")" 0.01; echo $?)" "$OUT/hud-3-titles.png"
  verdict hud.cleared "$(gt "$(img diff "$OUT/hud-3-titles.png" "$OUT/hud-4-cleared.png" "$title")" 0.01; echo $?)" "$OUT/hud-4-cleared.png"
  verdict hud.boss "$(gt "$(img diff "$OUT/hud-4-cleared.png" "$OUT/hud-5-boss.png" "$boss")" 0.01; echo $?)" "$OUT/hud-5-boss.png"
  verdict hud.boss_gone "$(gt "$(img diff "$OUT/hud-5-boss.png" "$OUT/hud-6-boss-gone.png" "$boss")" 0.01; echo $?)" "$OUT/hud-6-boss-gone.png"
  verdict hud.log "$(client_clean hud; echo $?)" "$OUT/hud.client.log"
}

# Sidebar scoreboard plus a wither's boss bar carried through a dimension switch and a death. The client keeps both over a
# Respawn (scoreboard on its connection, boss bars in the Hud), so each must still show afterwards (Bedrock itself drops the
# bar in the Nether, shot 2, and re-adds it on return). Read the shots for a doubled bar or sidebar: a boss bar is keyed by UUID.
check_hudswitch() {
  local k="wait=1 shot=$OUT/hudsw-0-base.png cmd=difficulty+easy cmd=gamemode+creative+Bridge cmd=scoreboard+objectives+add+kills+dummy+\"Kill+Count\""
  k+=" cmd=scoreboard+objectives+setdisplay+sidebar+kills cmd=scoreboard+players+set+Bridge+kills+7 cmd=scoreboard+players+set+Alice+kills+3"
  k+=" cmd=summon+wither+0+-55+14 wait=3 shot=$OUT/hudsw-1-before.png"
  k+=" cmd=execute+in+nether+run+tp+Bridge+30+70+30 wait=10 shot=$OUT/hudsw-2-nether.png"
  k+=" cmd=title+Bridge+title+§6Nether+Title wait=1.5 shot=$OUT/hudsw-2b-title.png"
  k+=" cmd=execute+in+overworld+run+tp+Bridge+0+-60+0 wait=12 shot=$OUT/hudsw-3-back.png"
  k+=" cmd=kill+Bridge wait=3 shot=$OUT/hudsw-4-dead.png click=640,404 wait=5 shot=$OUT/hudsw-5-respawned.png"
  run hudsw AFTER_JOIN=1 RUST_LOG=hud=debug BRIDGE_LOG_LINES=60 BDS_GREP="Alice|Success|ERROR" KEYS="$k"
  local side="1000,250,1067,450" boss="440,120,840,170" title="440,250,840,420" s
  for s in 1-before 3-back 5-respawned; do
    verdict "hudsw.sidebar.$s" "$(gt "$(img diff "$OUT/hudsw-0-base.png" "$OUT/hudsw-$s.png" "$side")" 0.01; echo $?)" "$OUT/hudsw-$s.png"
    verdict "hudsw.boss.$s" "$(gt "$(img diff "$OUT/hudsw-0-base.png" "$OUT/hudsw-$s.png" "$boss")" 0.01; echo $?)" "$OUT/hudsw-$s.png"
  done
  verdict hudsw.title "$(gt "$(img diff "$OUT/hudsw-2-nether.png" "$OUT/hudsw-2b-title.png" "$title")" 0.01; echo $?)" "$OUT/hudsw-2b-title.png"
  verdict hudsw.log "$(client_clean hudsw; echo $?)" "$OUT/hudsw.client.log"
}

# Tab list score column and the below-name score: both slots show one objective; the walker (a second player) stands in
# front of the camera for the below-name line, Tab is held for the list. BDS sends no scores when a slot is set to
# belowname (only when they change afterwards), so the scores are set after the slot.
check_hudslots() {
  local k="wait=2 cmd=tp+Walker+0+-60+3+0+0 cmd=tp+Bridge+0+-60+0+facing+0+-59.3+3 wait=3 shot=$OUT/hudslots-0-base.png"
  k+=" cmd=scoreboard+objectives+add+kills+dummy+\"Kill+Count\" cmd=scoreboard+objectives+setdisplay+belowname+kills"
  k+=" cmd=scoreboard+players+set+Bridge+kills+7 cmd=scoreboard+players+set+Walker+kills+3 wait=2 shot=$OUT/hudslots-1-belowname.png"
  k+=" cmd=scoreboard+objectives+setdisplay+list+kills wait=1 down=Tab wait=1 shot=$OUT/hudslots-2-list.png up=Tab wait=0.5"
  k+=" cmd=scoreboard+players+set+Walker+kills+11 down=Tab wait=1.5 shot=$OUT/hudslots-3-list-changed.png up=Tab"
  run hudslots SCENE=1 WALKER_STAY=1 AFTER_JOIN=1 RUST_LOG=hud=debug BRIDGE_LOG_LINES=60 BDS_GREP="Walker|Success|ERROR" KEYS="$k"
  verdict hudslots.belowname "$(gt "$(img diff "$OUT/hudslots-0-base.png" "$OUT/hudslots-1-belowname.png" 440,200,840,330)" 0.003; echo $?)" "$OUT/hudslots-1-belowname.png"
  verdict hudslots.list "$(gt "$(img diff "$OUT/hudslots-1-belowname.png" "$OUT/hudslots-2-list.png" 440,120,840,260)" 0.02; echo $?)" "$OUT/hudslots-2-list.png"
  verdict hudslots.list_score "$(gt "$(img diff "$OUT/hudslots-2-list.png" "$OUT/hudslots-3-list-changed.png" 440,120,840,260)" 0.0005; echo $?)" "$OUT/hudslots-3-list-changed.png"
  verdict hudslots.log "$(client_clean hudslots; echo $?)" "$OUT/hudslots.client.log"
}

# Effects of another player: the walker gets speed (particles around it) and invisibility, 3 blocks in front of the camera.
check_fxothers() {
  local k="wait=2 cmd=tp+Walker+0+-60+3+0+0 cmd=tp+Bridge+0+-60+0+facing+0+-59.3+3 wait=3 shot=$OUT/fxothers-0-base.png"
  k+=" cmd=effect+Walker+speed+60+1+false wait=3 shot=$OUT/fxothers-1-particles.png"
  k+=" cmd=effect+Walker+invisibility+60+0+true wait=2 shot=$OUT/fxothers-2-invisible.png"
  k+=" cmd=effect+Walker+clear wait=2 shot=$OUT/fxothers-3-cleared.png"
  run fxothers SCENE=1 WALKER_STAY=1 AFTER_JOIN=1 RUST_LOG=status=debug BRIDGE_LOG_LINES=40 BDS_GREP="Walker|ERROR" KEYS="$k"
  local box="500,200,780,480"
  verdict fxothers.particles "$(gt "$(img diff "$OUT/fxothers-0-base.png" "$OUT/fxothers-1-particles.png" "$box")" 0.002; echo $?)" "$OUT/fxothers-1-particles.png"
  verdict fxothers.invisible "$(gt "$(img diff "$OUT/fxothers-1-particles.png" "$OUT/fxothers-2-invisible.png" "$box")" 0.01; echo $?)" "$OUT/fxothers-2-invisible.png"
  verdict fxothers.cleared "$(gt "$(img diff "$OUT/fxothers-2-invisible.png" "$OUT/fxothers-3-cleared.png" "$box")" 0.01; echo $?)" "$OUT/fxothers-3-cleared.png"
  verdict fxothers.log "$(client_clean fxothers; echo $?)" "$OUT/fxothers.client.log"
}

# Map decorations: BDS marks the holder on a filled map (a white marker, type 0, that follows the player), and the bridge
# sends it in the Java MapItemData. The map is filled, a banner is placed and the map used on it, then the player is moved
# 40 blocks; the bridge log ("map frame sent", target maps) must list the white marker at two different offsets. BDS adds no
# marker for the banner (a use on a placed banner leaves the list unchanged, 2026-11), so the log's other markers are only reported.
map_markers() {
  plain "$OUT/mapdeco.log" | grep 'map frame sent' | grep -o 'markers=.*'
}

check_mapdeco() {
  local k="cmd=gamemode+survival+Bridge cmd=replaceitem+entity+Bridge+slot.hotbar+3+map+1 cmd=replaceitem+entity+Bridge+slot.hotbar+4+banner+1+15"
  k+=" 4=0.1 wait=1 mouse3=0.2 wait=4 shot=$OUT/mapdeco-0-plain.png"
  k+=" 5=0.1 cmd=tp+Bridge+4.5+-60+0.2+facing+4.5+-61.1+2.5 wait=1.5 mouse3=0.2 wait=1"
  k+=" 4=0.1 cmd=tp+Bridge+4.5+-60+1.2+facing+4.5+-61.1+3.5 wait=1.5 mouse3=0.2 wait=3 shot=$OUT/mapdeco-1-banner.png"
  k+=" cmd=tp+Bridge+-40+-60+40 wait=3 shot=$OUT/mapdeco-2-moved.png"
  run mapdeco AFTER_JOIN=1 RUST_LOG=maps=debug BRIDGE_LOG_LINES=200 BDS_GREP="Replaced|ERROR" KEYS="$k"
  local own others
  own=$(map_markers | grep -o '(Some(0), \[[-0-9]*, [-0-9]*\])' | sort -u | wc -l)
  others=$(map_markers | grep -o '(Some([1-9][0-9]*), ' | sort -u | tr '\n' ' ')
  verdict mapdeco.marker "$([ "$own" -ge 2 ]; echo $?)" "own white marker seen at $own offsets, other kinds: ${others:-none} ($OUT/mapdeco.log)"
  verdict mapdeco.moved "$(gt "$(img diff "$OUT/mapdeco-1-banner.png" "$OUT/mapdeco-2-moved.png" 440,300,880,600)" 0.002; echo $?)" "marker moves on the held map: $OUT/mapdeco-1-banner.png $OUT/mapdeco-2-moved.png"
  verdict mapdeco.log "$(client_clean mapdeco; echo $?)" "$OUT/mapdeco.client.log"
}

# Recovery compass: the Respawn names where the player died (SpawnInfo.last_death_location), and the needle in hand turns
# to it. Two deaths 40 blocks east and west of the spawn; the held compass must look different afterwards.
check_recovery() {
  local k="cmd=gamerule+keepinventory+true cmd=gamemode+survival+Bridge cmd=replaceitem+entity+Bridge+slot.hotbar+2+recovery_compass+1 3=0.1 wait=1"
  k+=" cmd=tp+Bridge+40+-60+0 wait=3 cmd=kill+Bridge wait=3 click=640,404 wait=6 3=0.1 wait=1.5 shot=$OUT/recovery-1-east.png"
  k+=" cmd=tp+Bridge+-40+-60+0 wait=3 cmd=kill+Bridge wait=3 click=640,404 wait=6 3=0.1 wait=1.5 shot=$OUT/recovery-2-west.png"
  run recovery AFTER_JOIN=1 RUST_LOG=status=debug BRIDGE_LOG_LINES=40 BDS_GREP="Replaced|ERROR" KEYS="$k"
  verdict recovery.needle "$(gt "$(img diff "$OUT/recovery-1-east.png" "$OUT/recovery-2-west.png" 850,380,1067,600)" 0.01; echo $?)" "needle in hand: $OUT/recovery-1-east.png $OUT/recovery-2-west.png"
  verdict recovery.death_logged "$(plain "$OUT/recovery.log" | grep -q 'died'; echo $?)" "$OUT/recovery.log"
  verdict recovery.log "$(client_clean recovery; echo $?)" "$OUT/recovery.client.log"
}

# Player status: effect icons and extra hearts, the compass needle, a filled map in hand, an item pickup. Survival so the
# hearts show. The map is made from an empty one over a lapis/gold/redstone patch (the map is centred on the player).
check_status() {
  local as=execute+as+Bridge+at+@s+run k="cmd=gamemode+survival+Bridge wait=1 shot=$OUT/status-0-base.png"
  k+=" cmd=effect+Bridge+speed+120+2+false cmd=effect+Bridge+absorption+120+3+false cmd=effect+Bridge+night_vision+120+0+false"
  k+=" cmd=effect+Bridge+health_boost+120+3+false cmd=effect+Bridge+regeneration+120+4+false wait=4 shot=$OUT/status-1-effects.png"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+2+compass+1 3=0.1 cmd=setworldspawn+40+-60+0 wait=3 shot=$OUT/status-2-compass-east.png"
  k+=" cmd=setworldspawn+-40+-60+0 wait=3 shot=$OUT/status-3-compass-west.png"
  k+=" cmd=fill+2+-61+-6+8+-61+-2+lapis_block cmd=fill+2+-61+2+8+-61+6+redstone_block cmd=fill+-8+-61+-8+-2+-61+-2+gold_block"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+3+map+1 4=0.1 wait=1 mouse3=0.2 wait=4 shot=$OUT/status-4-map.png"
  k+=" look=0,350 wait=2 shot=$OUT/status-4b-map-held.png look=0,-350 wait=1 e=0.1 wait=1.5 shot=$OUT/status-5-inventory.png Escape=0.1 wait=1"
  k+=" cmd=$as+summon+chicken+~+~+~2 wait=1 cmd=$as+kill+@e[type=chicken] wait=3 shot=$OUT/status-6-pickup.png"
  run status AFTER_JOIN=1 RUST_LOG=entities=debug BRIDGE_LOG_LINES=300 KEYS="$k"
  local l=$OUT/status.log
  verdict status.effects "$(gt "$(img diff "$OUT/status-0-base.png" "$OUT/status-1-effects.png" 840,120,1067,260)" 0.01; echo $?)" "effect icons top right: $OUT/status-1-effects.png"
  verdict status.hearts "$(gt "$(img diff "$OUT/status-0-base.png" "$OUT/status-1-effects.png" 440,520,830,570)" 0.02; echo $?)" "extra and golden hearts: $OUT/status-1-effects.png"
  verdict status.compass "$(gt "$(img diff "$OUT/status-2-compass-east.png" "$OUT/status-3-compass-west.png" 850,380,1067,600)" 0.01; echo $?)" "needle in hand turns with the world spawn: $OUT/status-2-compass-east.png $OUT/status-3-compass-west.png"
  verdict status.map "$(gt "$(img diff "$OUT/status-4-map.png" "$OUT/status-4b-map-held.png" 440,300,880,600)" 0.3; echo $?)" "filled map in hand: $OUT/status-4b-map-held.png $OUT/status-5-inventory.png"
  verdict status.pickup "$(plain "$l" | grep -q 'pickup'; echo $?)" "$l"
  verdict status.log "$(client_clean status; echo $?)" "$OUT/status.client.log"
}
