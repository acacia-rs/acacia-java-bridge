# Sourced by qa-shots.sh after qa-extra.sh (uses ride_run, ride_tail, plain, verdict, gt, img, run, OUT): more vehicles.
# Checks: ridecarrot ridecamel ridedonkey ridestrider ridestriderlava ridetwo ridechest ridecartslope ridecartramp ridecartroll ridedim rideretry
# Every mob stands at (0,-60,3), the player at (0,-60,1.2). `tp ... facing` takes the pitch from a level eye, so the
# facing target is the mob's centre height minus the eye's (-60 + h - 1.62).

# ride_mob <name> <type> <aim y> <setup commands> <steer item> <drive keys>: summon, saddle with a right-click, swap
# the hotbar to the steering item, board with another, drive. A tamed horse family needs `setup` to tame.
ride_mob() {
  local name=$1 type=$2 aim=$3 setup=$4 steer=$5
  local k="cmd=summon+$type+0+-60+3+0+0 $setup cmd=effect+@e[type=$type]+slowness+60+255+true cmd=replaceitem+entity+Bridge+slot.hotbar+0+saddle"
  k+=" cmd=tp+Bridge+0+-60+1.2+facing+0+$aim+3 wait=2.5 mouse3=0.15 wait=1.5 cmd=replaceitem+entity+Bridge+slot.hotbar+0+$steer wait=0.5 mouse3=0.15 wait=0.5"
  k+=" cmd=effect+@e[type=$type]+clear"
  ride_run "$name" "$k $(ride_tail "$name" "$6")"
}

# Pig steered with a carrot on a stick: the client drives it (MoveVehicle) only while the stick is held.
check_ridecarrot() { ride_mob carrot pig -61.17 "" carrot_on_a_stick "w=3"; }

# Camel: walk, then hold jump for the dash.
check_ridecamel() { camel_variant camel "" "down=w wait=1 space=1.5 up=w wait=1.5"; }

# Dash edge cases (a dash covers about 17 blocks in 1.5 s of hold; the camel's heading after boarding is not
# controlled, so wall and step are 2-thick rings 6-8 blocks out, whichever way it faces): from rest (no walking first),
# into a 3-high wall, up a one-block step.
check_ridecamelrest() { camel_variant camelrest "" "space=1.5 wait=1.5"; }
check_ridecamelwall() { camel_variant camelwall "$(camel_ring -58)" "down=w wait=1 space=1.5 up=w wait=1.5"; }
check_ridecamelstep() { camel_variant camelstep "$(camel_ring -60)" "down=w wait=1 space=1.5 up=w wait=1.5"; }

# camel_ring <top y>: four 2-thick slabs around the camel's spot, none overlapping it (stone filled over a mob pushes it aside)
camel_ring() {
  local top=$1
  echo "cmd=fill+-8+-60+-5+8+$top+-4+stone cmd=fill+-8+-60+10+8+$top+11+stone cmd=fill+-8+-60+-3+-7+$top+9+stone cmd=fill+7+-60+-3+8+$top+9+stone"
}

# camel_variant <name> <setup commands> <drive keys>: ride_mob with the camel logging, then camel_report
camel_variant() {
  RIDE_LOG=${RIDE_LOG:-info,ride=debug,acacia_java_bridge::ride=trace} RIDE_LOG_LINES=${RIDE_LOG_LINES:-30000} \
    ride_mob "$1" camel -60.42 "cmd=event+entity+@e[type=camel]+minecraft:ageable_grow_up $2" air "$3"
  camel_report "$OUT/ride$1.log"
}

# camel_report <log>: dashes the client made, the travel of the client's and BDS's camel (blocks, from the first to the
# last `vehicle error` trace line) and the worst client-vs-BDS gap.
camel_report() {
  echo "      dashes: $(plain "$1" | grep -c 'the client dashes'), vehicle corrections: $(plain "$1" | grep -c 'correcting the vehicle'), client y max: $(plain "$1" | grep 'vehicle error' | sed -E 's/.*client=Vec3 \{ x: [-0-9.e]+, y: ([-0-9.e]+),.*/\1/' | sort -g | tail -n 1)"
  plain "$1" | grep 'correcting the vehicle' | sed -E 's/.*client=Vec3 \{ x: ([-0-9.e]+), y: [-0-9.e]+, z: ([-0-9.e]+) \}.*simulated=Vec3 \{ x: ([-0-9.e]+), y: [-0-9.e]+, z: ([-0-9.e]+) \}.*/\1 \2 \3 \4/' |
    awk '{ printf "      correction: %.1f blocks\n", sqrt(($1-$3)^2+($2-$4)^2) }'
  plain "$1" | grep 'vehicle error' | sed -E 's/.*err=([0-9.e-]+).*client=Vec3 \{ x: ([-0-9.e]+), y: [-0-9.e]+, z: ([-0-9.e]+) \}.*simulated=Vec3 \{ x: ([-0-9.e]+), y: [-0-9.e]+, z: ([-0-9.e]+) \}.*/\1 \2 \3 \4 \5/' |
    awk 'NF==5 { if (!n++) { cx=$2; cz=$3; sx=$4; sz=$5 } if ($1>m) m=$1; ex=$2; ez=$3; fx=$4; fz=$5; last=$1 }
         END { if (n) printf "      client travel %.1f, BDS travel %.1f, max gap %.1f, final gap %.1f, final client z %.1f BDS z %.1f (%d samples)\n", sqrt((ex-cx)^2+(ez-cz)^2), sqrt((fx-sx)^2+(fz-sz)^2), m, last, ez, fz, n; else print "      no vehicle error samples" }'
}

# Donkey: the horse's family, tamed and chested by event. BDS spawns a summoned donkey as a foal 1 time in 5, so it is
# grown up first. The saddlebags and the heart row (15 for max health 30) are read off the outside shot.
check_ridedonkey() {
  local d="cmd=event+entity+@e[type=donkey]"
  ride_mob donkey donkey -60.87 "$d+minecraft:ageable_grow_up $d+minecraft:on_tame $d+minecraft:on_chest" air "snap=0 down=w waitdiff=20,0.03 wait=0.5 up=w"
}

# Strider on land, steered with a warped fungus on a stick. BDS spawns a summoned strider as a baby or with a piglin
# jockey at random: Java cannot saddle a baby (Strider.canUseSlot), and a piglin takes the first passenger seat.

check_ridestrider() { ride_mob strider strider -60.77 "cmd=event+entity+@e[type=strider]+minecraft:ageable_grow_up cmd=event+entity+@e[type=strider]+minecraft:on_saddled cmd=kill+@e[type=zombified_piglin]" warped_fungus_on_a_stick "w=3"; }

# The same strider standing on a lava strip (x -3..4, z 2-70), driven along it: a steered strider moves forward by itself
# at about 5 b/s, so the strip is long enough to stay on the lava through the shots. Read -1-pool (warm red strider on
# lava), -3-moved and -4-outside (still red, lava around) and the vehicle corrections line.
check_ridestriderlava() {
  local k="cmd=fill+-3+-61+14+4+-61+44+lava wait=2 cmd=summon+strider+0+-60+3+0+0 wait=1 cmd=event+entity+@e[type=strider]+minecraft:ageable_grow_up"
  k+=" cmd=event+entity+@e[type=strider]+minecraft:on_saddled cmd=kill+@e[type=zombified_piglin] cmd=effect+@e[type=strider]+slowness+60+255+true"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+0+saddle cmd=tp+Bridge+0+-60+1.2+facing+0+-60.77+3 wait=2.5 shot=$OUT/ridestriderlava-1-pool.png mouse3=0.15 wait=1.5"
  k+=" cmd=replaceitem+entity+Bridge+slot.hotbar+0+warped_fungus_on_a_stick wait=0.5 mouse3=0.15 wait=1 mouse3=0.15 wait=0.5 cmd=effect+@e[type=strider]+clear"
  RIDE_LOG=${RIDE_LOG:-info,ride=debug,acacia_java_bridge::ride=trace} RIDE_LOG_LINES=${RIDE_LOG_LINES:-30000} \
    ride_run striderlava "$k $(ride_tail striderlava w=11)"
  local l=$OUT/ridestriderlava.log
  echo "      client drove: $(plain "$l" | grep -c 'steering changed.*driven=true') times (0 = baby or jockey run, discard)"
  plain "$l" | grep -c 'correcting the vehicle' | sed 's/^/      corrections: /'
  uv run -q python3 -I "$R/tools/qa-speed.py" "$l" 14 44 | sed 's/^/      /'
}

# Two seats: the player boards, then a villager is put on the second seat (clicking a boat with a villager in it
# would hit the villager). The villager stays when the player leaves. Seat order with the villager first is the
# probe's `rideboat2`.
check_ridetwo() {
  local k="cmd=fill+0+-61+2+8+-61+10+water cmd=summon+boat+2+-60+3 cmd=summon+villager+12+-60+12"
  k+=" cmd=tp+Bridge+2+-60+1.2+facing+2+-61.37+3 wait=2.5 mouse3=0.15 wait=1 cmd=ride+@e[type=villager]+start_riding+@e[type=boat]+teleport_rider"
  RIDERS='riders=\[1, [0-9]+\]' LEFT='riders=\[[0-9]+\]' ride_run two "$k $(ride_tail two w=2.5)"
}

# Chest boat: one seat, the chest where the second would be.
check_ridechest() {
  local k="cmd=fill+0+-61+2+8+-61+10+water cmd=summon+chest_boat+2+-60+3 cmd=tp+Bridge+2+-60+1.2+facing+2+-61.37+3 wait=2.5 mouse3=0.15"
  ride_run chest "$k $(ride_tail chest w=3)"
}

# Minecart over a slope and a curve (the probe's `ridecartslope` layout, shifted to z 3): rails east from x 1, up at x 7,
# a curve at x 10 and south. Boarded first, launched after the seated shot, then shot in the outside view every
# half second while it runs the course (shot 3 is 0.8 s after the launch).
check_ridecartslope() {
  local k="cmd=fill+8+-60+3+10+-60+8+stone cmd=fill+1+-60+3+6+-60+3+golden_rail+[\"rail_direction\"=1] cmd=setblock+7+-60+3+golden_rail+[\"rail_direction\"=2]"
  k+=" cmd=fill+8+-59+3+9+-59+3+golden_rail+[\"rail_direction\"=1] cmd=setblock+10+-59+3+rail+[\"rail_direction\"=7] cmd=fill+10+-59+4+10+-59+8+rail+[\"rail_direction\"=0]"
  k+=" cmd=setblock+0+-60+3+stone cmd=summon+minecart+1.5+-60+3.5 cmd=tp+Bridge+1.5+-60+1.4+facing+1.5+-61.27+3.5 wait=2.5 shot=$OUT/cartslope-1-before.png mouse3=0.15 wait=1.5"
  k+=" shot=$OUT/ridecartslope-2-seated.png F5=0.1 wait=0.5 cmd=setblock+2+-61+3+redstone_block cmd=setblock+8+-60+2+redstone_block shot=$OUT/ridecartslope-3a.png wait=0.4"
  k+=" shot=$OUT/ridecartslope-3-moved.png wait=0.5 shot=$OUT/ridecartslope-3b.png wait=0.5 shot=$OUT/ridecartslope-3c.png wait=3 shot=$OUT/ridecartslope-4-outside.png"
  k+=" Shift_L=0.3 wait=2.5 shot=$OUT/ridecartslope-5-left.png"
  ride_run cartslope "$k"
}

# Minecart pitch on a slope, without the timing of a run: the cart is boarded standing on an ascending rail (an unpowered
# golden rail brakes it), then shot from behind (the slope rises to the right) and from the front. Read the shots: a cart
# on a Java slope is tilted about 45 degrees, flat grass beside it shows the level.
check_ridecartramp() {
  local k="cmd=fill+8+-60+3+9+-60+3+stone cmd=fill+4+-60+3+6+-60+3+golden_rail+[\"rail_direction\"=1] cmd=setblock+7+-60+3+golden_rail+[\"rail_direction\"=2]"
  k+=" cmd=fill+8+-59+3+9+-59+3+golden_rail+[\"rail_direction\"=1] cmd=summon+minecart+7.5+-60+3.5"
  k+=" cmd=tp+Bridge+7.5+-60+1.4+facing+7.5+-60.3+3.5 wait=2.5 mouse3=0.15 wait=1.5 shot=$OUT/ridecartramp-2-seated.png F5=0.1 wait=1.5 shot=$OUT/ridecartramp-3-back.png"
  k+=" F5=0.1 wait=1.5 shot=$OUT/ridecartramp-4-front.png F5=0.1 Shift_L=0.3 wait=2.5 shot=$OUT/ridecartramp-5-left.png"
  run ridecartramp AFTER_JOIN=1 RUST_LOG=info,ride=debug BRIDGE_LOG_LINES=300 KEYS="$k"
  local l=$OUT/ridecartramp.log
  verdict ridecartramp.board "$(plain "$l" | grep -q 'passengers.*riders=\[1\]'; echo $?)" "$OUT/ridecartramp-2-seated.png"
  verdict ridecartramp.left "$(plain "$l" | grep -qE 'passengers.*riders=\[\]'; echo $?)" "$OUT/ridecartramp-5-left.png"
  verdict ridecartramp.log "$(client_clean ridecartramp; echo $?)" "$OUT/ridecartramp.client.log"
}

# Minecart pitch while moving: powered rails east from x 1, then a long slope of plain ascending rails (x 7-16, rising 1 a
# block) the cart climbs while slowing. Boarded first, launched by a redstone block, then shot in the outside view every
# ~0.2 s (-3a..-3n): a cart on the slope is tilted about 45 degrees, on the flat rails level. Read them.
check_ridecartroll() {
  local k="cmd=fill+1+-60+3+6+-60+3+golden_rail+[\"rail_direction\"=1] cmd=setblock+0+-60+3+stone"
  for x in 7 8 9 10 11 12 13 14 15 16; do
    k+=" cmd=fill+$x+-60+3+$x+$((x - 68))+3+stone cmd=setblock+$x+$((x - 67))+3+rail+[\"rail_direction\"=2]"
  done
  k+=" cmd=summon+minecart+1.5+-60+3.5 cmd=tp+Bridge+1.5+-60+1.4+facing+1.5+-61.27+3.5 wait=2.5 mouse3=0.15 wait=1.5"
  k+=" shot=$OUT/ridecartroll-2-seated.png F5=0.1 wait=1 shot=$OUT/ridecartroll-3-before.png cmd=setblock+2+-61+3+redstone_block wait=0.3"
  for s in a b c d e f g h i j k l m n; do k+=" shot=$OUT/ridecartroll-3$s.png wait=0.1"; done
  k+=" wait=3 shot=$OUT/ridecartroll-4-rest.png F5=0.1 Shift_L=0.3 wait=2.5 shot=$OUT/ridecartroll-5-left.png"
  run ridecartroll AFTER_JOIN=1 RUST_LOG=info,ride=debug,cartpose=trace BRIDGE_LOG_LINES=2000 KEYS="$k"
  local l=$OUT/ridecartroll.log
  echo "      BDS cart pitch (first, then each change): $(plain "$l" | grep 'minecart pose' | sed -E 's/.*pitch=([-0-9.e]+) yaw=([-0-9.e]+) x=([-0-9.e]+) y=([-0-9.e]+).*/p\1@x\3,y\4/' | uniq | head -n 40 | tr '\n' ' ')"
  verdict ridecartroll.board "$(plain "$l" | grep -q 'passengers.*riders=\[1\]'; echo $?)" "$OUT/ridecartroll-2-seated.png"
  verdict ridecartroll.left "$(plain "$l" | grep -qE 'passengers.*riders=\[\]'; echo $?)" "$OUT/ridecartroll-5-left.png"
  verdict ridecartroll.log "$(client_clean ridecartroll; echo $?)" "$OUT/ridecartroll.client.log"
}

# Dimension change while seated: a boat, then a teleport to the Nether and back. The client must end up in each
# level on foot with no dangling seat, and be able to walk.
check_ridedim() {
  local k="cmd=fill+0+-61+2+8+-61+10+water cmd=summon+boat+2+-60+3 cmd=tp+Bridge+2+-60+1.2+facing+2+-61.37+3 wait=2.5 mouse3=0.15 wait=2.5 shot=$OUT/ridedim-1-seated.png"
  k+=" cmd=execute+in+nether+run+tp+Bridge+30+70+30 wait=25 shot=$OUT/ridedim-2-nether.png w=1.5 wait=0.5 shot=$OUT/ridedim-3-walked.png"
  k+=" cmd=execute+in+overworld+run+tp+Bridge+0+-60+0 wait=25 shot=$OUT/ridedim-4-back.png w=1.5 wait=0.5 shot=$OUT/ridedim-5-walked.png"
  run ridedim AFTER_JOIN=1 RUST_LOG=ride=debug,acacia_java_bridge::ride=debug,acacia_java_bridge::movement=debug BRIDGE_LOG_LINES=200 KEYS="$k"
  local l=$OUT/ridedim.log
  verdict ridedim.board "$(plain "$l" | grep -q 'passengers.*riders=\[1\]'; echo $?)" "$OUT/ridedim-1-seated.png"
  verdict ridedim.nether "$(gt "$(img diff "$OUT/ridedim-1-seated.png" "$OUT/ridedim-2-nether.png")" 0.3; echo $?)" "$OUT/ridedim-2-nether.png"
  verdict ridedim.walk1 "$(gt "$(img diff "$OUT/ridedim-2-nether.png" "$OUT/ridedim-3-walked.png")" 0.01; echo $?)" "walked after the change: $OUT/ridedim-3-walked.png"
  verdict ridedim.walk2 "$(gt "$(img diff "$OUT/ridedim-4-back.png" "$OUT/ridedim-5-walked.png")" 0.01; echo $?)" "$OUT/ridedim-5-walked.png"
  verdict ridedim.log "$(client_clean ridedim; echo $?)" "$OUT/ridedim.client.log"
}

# Level resend while seated: the Nether level is started with its wait event left out (JAVA_BRIDGE_TEST_SKIP_WAIT), a
# minecart is boarded there, and the 35 s watch sends the same level again with the Bedrock link intact. SetPassengers
# must go out again for the new entities and the client must come back seated.
check_rideretry() {
  local k="wait=1 cmd=execute+in+nether+run+tp+Bridge+30+70+30 wait=5 cmd=execute+in+nether+positioned+30+70+30+run+summon+minecart+30+70+30"
  local board="cmd=execute+in+nether+positioned+30+70+30+run+ride+Bridge+start_riding+@e[type=minecart,r=6]+teleport_rider"
  k+=" wait=2 $board wait=2 $board wait=11 shot=$OUT/rideretry-1-stuck.png"
  k+=" wait=40 shot=$OUT/rideretry-2-recovered.png F5=0.1 wait=1 shot=$OUT/rideretry-3-outside.png F5=0.1 Shift_L=0.3 wait=2.5 shot=$OUT/rideretry-4-left.png"
  run rideretry AFTER_JOIN=1 JAVA_BRIDGE_TEST_SKIP_WAIT=1 RUST_LOG=info,ride=debug,acacia_java_bridge::ride=debug BRIDGE_LOG_LINES=2000 KEYS="$k"
  local l=$OUT/rideretry.log
  verdict rideretry.retry "$(plain "$l" | grep -q 'client still loading.*resend=true'; echo $?)" "$l"
  verdict rideretry.resent "$([ "$(plain "$l" | grep -c 'passengers.*riders=\[1\]')" -ge 2 ]; echo $?)" "SetPassengers sent for the old and the resent level"
  verdict rideretry.recovered "$(plain "$l" | grep -q 'client loaded the level.*retries=1'; echo $?)" "$OUT/rideretry-2-recovered.png"
  verdict rideretry.left "$(plain "$l" | grep -qE 'passengers.*riders=\[\]'; echo $?)" "$OUT/rideretry-4-left.png"
  verdict rideretry.log "$(client_clean rideretry; echo $?)" "$OUT/rideretry.client.log"
}
