#!/bin/bash
# Repeatable real-client pass: runs tools/client-shot.sh scenarios (Xvfb, quick-play into the bridge, XTEST input)
# and prints one PASS/FAIL line per check with the screenshot paths. Usage: tools/qa-shots.sh [check ...]
# Checks: world forms dim chat containers fight protocol ents skins sounds (default all) and, by name only, the slow
# ones in tools/qa-extra.sh: toast loadretry skulls paintings stands hud hudswitch hudslots fxothers mapdeco recovery status ride ridecart ridehorse, in tools/qa-rides.sh: ridecarrot ridecamel ridedonkey ridestrider ridestriderlava ridetwo ridechest ridecartslope ridecartramp ridecartroll ridedim rideretry, and in tools/qa-stations.sh: brewing trade beacon. and in tools/qa-gear.sh: tradebook anvilcreative book trim arrows horns stew beaconagain, in tools/qa-elytra.sh: elytra, in tools/qa-board.sh: board, in tools/qa-mapask.sh: mapask mapunasked, in tools/qa-palette.sh: palette, in tools/qa-signedchat.sh: signedchat, in tools/qa-commands.sh: commands, in tools/qa-comps.sh: comps compsuse. Pass rates of a check run singly: tools/qa-rate.sh (STRESS_CPUS pins to few cores). Shots land in $OUT (default target/qa-shots).
# PASS only means the metrics held (screenshot changed as expected, server saw the answers, client log clean):
# read the pngs too. Heavy: every scenario is one client run under HEAVY_LOCK; needs python3 http.server and ffmpeg.
R=$(cd "$(dirname "$0")/.." && pwd)
OUT=${OUT:-$R/target/qa-shots}
export HEAVY_LOCK=${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock} GRADLE_OPTS="${GRADLE_OPTS:--Dorg.gradle.workers.max=2}"
mkdir -p "$OUT"
FAILED=0

img() { uv run -q --with pillow python3 -W ignore -I "$R/tools/qa-img.py" "$@"; }
gt() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }

# verdict <check> <ok: 0|1> <detail>
verdict() {
  if [ "$2" = 0 ]; then echo "PASS  $1  $3"; else echo "FAIL  $1  $3"; FAILED=1; fi
}

# xfail <name> <0 = holds> <detail>: a check that is known not to hold yet; XFAIL does not fail the run, a pass is reported as PASS.
xfail() {
  if [ "$2" = 0 ]; then echo "PASS  $1  $3 (known blocker fixed: make this a verdict)"; else echo "XFAIL $1  $3"; fi
}

# run <name> <ENV=value>...: one client run; log in $OUT/<name>.log, the client's own in $OUT/<name>.client.log
run() {
  local name=$1; shift
  env "$@" bash "$R/tools/client-shot.sh" "$OUT/$name-final.png" 100 > "$OUT/$name.log" 2>&1
  cp "$R/mod/run/logs/latest.log" "$OUT/$name.client.log" 2> /dev/null
}

# client_clean <name>: no errors in the client log beyond the headless-box noise (offline auth, no OpenAL, no Realms)
client_clean() {
  [ -s "$OUT/$1.client.log" ] || return 1
  ! grep -E "ERROR|Exception|Disconnect|disconnect|kicked|lost connection|unknown|Unknown|Duplicate entity" "$OUT/$1.client.log" |
    grep -vE "authlib|Realms|OpenGL|SoundSystem|OpenAL|user properties|HTTP_ERROR|Failed to fetch|sessionserver|SocketTimeout" | grep -q .
}

# keys_for_click_through: the forms scenario's steps; pixel = 213 + 2x, 120 + 2y at GUI scale 2
form_keys() {
  local p=$OUT/forms k="wait=3 shot=$OUT/forms-1.png mouse5=0.1 mouse5=0.1 mouse5=0.1 mouse5=0.1 mouse5=0.1 mouse5=0.1 wait=1"
  k+=" drag=877,300,877,570 wait=1 shot=$OUT/forms-1-bar.png"
  for _ in $(seq 18); do k+=" mouse4=0.05"; done
  k+=" wait=1 click=638,263 wait=3 shot=$OUT/forms-2-modal.png click=638,230 wait=3 shot=$OUT/forms-3-custom.png"
  k+=" click=638,304 click=638,256 b=0.15 wait=0.3 o=0.15 wait=0.3 b=0.15 click=700,352 click=638,400 wait=1"
  k+=" shot=$OUT/forms-3-custom-filled.png click=638,448 wait=3 shot=$OUT/forms-4-esc.png Escape=0.1 wait=3"
  k+=" shot=$OUT/forms-5-close.png Escape=0.1 wait=3 shot=$OUT/forms-6-blockentities.png"
  k+=" cmd=give+Bridge+banner+1+15 wait=1 2=0.1 look=0,230 wait=0.5 mouse3=0.2 wait=1 look=0,-230 wait=1 shot=$OUT/forms-7-banner.png"
  echo "$k"
}

check_world() {
  local k="wait=1 shot=$OUT/world-1.png w=1.5 wait=0.5 shot=$OUT/world-2-walked.png look=0,230 wait=0.5 mouse3=0.2 wait=1.5"
  k+=" shot=$OUT/world-3-placed.png mouse1=1.5 wait=1 shot=$OUT/world-4-broken.png"
  run world SCENE=1 AFTER_JOIN=1 KEYS="$k"
  local lit place brk
  lit=$(img bright "$OUT/world-1.png"); place=$(img diff "$OUT/world-2-walked.png" "$OUT/world-3-placed.png" 400,300,880,480)
  brk=$(img diff "$OUT/world-3-placed.png" "$OUT/world-4-broken.png" 400,300,880,480)
  verdict world.render "$(gt "$lit" 0.9; echo $?)" "lit=$lit $OUT/world-1.png"
  verdict world.place "$(gt "$place" 0.002; echo $?)" "changed=$place $OUT/world-3-placed.png"
  verdict world.break "$(gt "$brk" 0.002; echo $?)" "changed=$brk $OUT/world-4-broken.png"
  verdict world.log "$(client_clean world; echo $?)" "$OUT/world.client.log"
}

check_forms() {
  run forms POOL="$R/tools/bds-forms.sh" AFTER_JOIN=1 KEYS="$(form_keys)"
  local f=$OUT/forms.log bar
  bar=$(img diff "$OUT/forms-1.png" "$OUT/forms-1-bar.png" 420,180,880,580)
  verdict forms.scroll "$(gt "$bar" 0.2; echo $?)" "changed=$bar $OUT/forms-1-bar.png"
  verdict forms.action "$(grep -q 'FORMTEST action canceled=false selection=0' "$f"; echo $?)" "$OUT/forms-1.png"
  verdict forms.modal "$(grep -q 'FORMTEST modal canceled=false selection=0' "$f"; echo $?)" "$OUT/forms-2-modal.png"
  verdict forms.custom "$(grep -q 'FORMTEST custom canceled=false values=\[null,"[a-z]*",false,[0-9]*,0\]' "$f"; echo $?)" "$OUT/forms-3-custom-filled.png"
  verdict forms.esc "$(grep -q 'FORMTEST customesc canceled=true reason=UserClosed' "$f"; echo $?)" "$OUT/forms-4-esc.png"
  verdict forms.close "$(grep -q 'FORMTEST close canceled=true reason=UserClosed' "$f"; echo $?)" "$OUT/forms-5-close.png"
  verdict forms.blockentities "$(grep -q 'blockentities placed' "$f"; echo $?)" "sign and banner: look at $OUT/forms-6-blockentities.png"
  verdict forms.banner "$(gt "$(img diff "$OUT/forms-6-blockentities.png" "$OUT/forms-7-banner.png" 400,330,880,480)" 0.01; echo $?)" "banner placed from an item (white: patterns still unchecked), look at $OUT/forms-7-banner.png"
  verdict forms.log "$(client_clean forms; echo $?)" "$OUT/forms.client.log"
}

check_dim() {
  local k="wait=1 shot=$OUT/dim-1-overworld.png cmd=execute+in+nether+run+tp+Bridge+30+70+30 wait=9 shot=$OUT/dim-2-nether.png"
  k+=" cmd=execute+in+overworld+run+tp+Bridge+0+-60+0 wait=12 shot=$OUT/dim-3-back.png"
  run dim AFTER_JOIN=1 KEYS="$k"
  local nether g
  nether=$(img diff "$OUT/dim-1-overworld.png" "$OUT/dim-2-nether.png"); g=$(img dominant "$OUT/dim-3-back.png" | cut -d, -f2)
  verdict dim.nether "$(gt "$nether" 0.5; echo $?)" "changed=$nether $OUT/dim-2-nether.png"
  verdict dim.back "$(gt "$g" 60; echo $?)" "mean green=$g (the Loading terrain screen has none) $OUT/dim-3-back.png"
  verdict dim.log "$(client_clean dim; echo $?)" "$OUT/dim.client.log"
}

# Chat: the client logs each chat line as "[CHAT] text", so translations are checked in its log (translated keys show
# Java's English, a key left untranslated shows as the key)
check_chat() {
  local k="cmd=give+Bridge+diamond+3 wait=1 cmd=gamemode+creative+Bridge wait=1"
  k+=" cmd=tellraw+Bridge+{\"rawtext\":[{\"text\":\"commands.give.successRecipient\"}]} wait=1 shot=$OUT/chat-1.png"
  run chat AFTER_JOIN=1 KEYS="$k"
  local c=$OUT/chat.client.log
  verdict chat.recipient "$(grep -q 'You were given 3 Diamond' "$c"; echo $?)" "$c"
  verdict chat.gamemode "$(grep -q 'Your game mode has been updated to Creative Mode' "$c"; echo $?)" "$c"
  verdict chat.plain_key "$(grep -q 'CHAT\].*commands.give.successRecipient' "$c"; echo $?)" "$OUT/chat-1.png"
  verdict chat.log "$(client_clean chat; echo $?)" "$c"
}

# Gui slot centre pixels at scale 2: inventory screen left/top = 125/37
check_containers() {
  local at=0+-60+2
  local k="cmd=give+Bridge+oak_planks+4 cmdv=placed@@setblock+$at+chest cmd=replaceitem+block+$at+slot.container+0+cobblestone+5"
  k+=" look=0,200 wait=2 open=20 wait=1 shot=$OUT/cont-1-chest.png Escape=0.1 wait=1 cmdv=placed@@setblock+$at+crafting_table wait=1"
  k+=" open=20 wait=1 shot=$OUT/cont-2-crafting.png Escape=0.1 wait=1 cmdv=placed@@setblock+$at+furnace wait=1"
  k+=" cmd=replaceitem+block+$at+slot.container+0+raw_iron+3 cmd=replaceitem+block+$at+slot.container+1+coal+2 wait=3"
  k+=" open=20 wait=2 shot=$OUT/cont-3-furnace.png Escape=0.1 wait=1 e=0.1 waitgrey=20 wait=1 shot=$OUT/cont-4-inventory.png"
  k+=" click=531,494 rclick=675,246 rclick=675,282 wait=1 shot=$OUT/cont-5-grid.png click=787,266 click=567,494 wait=1 shot=$OUT/cont-6-crafted.png"
  run containers AFTER_JOIN=1 BDS_GREP="Gave|placed|Replaced|ERROR|Could not|No " KEYS="$k"
  local panel
  for s in 1-chest 2-crafting 3-furnace 4-inventory; do
    panel=$(img color "$OUT/cont-$s.png" 198,198,198 6)
    verdict "containers.$s" "$(gt "$panel" 0.05; echo $?)" "panel=$panel $OUT/cont-$s.png"
  done
  verdict containers.craft "$(gt "$(img diff "$OUT/cont-5-grid.png" "$OUT/cont-6-crafted.png" 213,120,1067,600)" 0.001; echo $?)" "$OUT/cont-6-crafted.png"
  verdict containers.log "$(client_clean containers; echo $?)" "$OUT/containers.client.log"
}

check_fight() {
  local as=execute+as+Bridge+at+@s+run+summon
  local k="cmd=kill+@e[type=cow] cmd=kill+@e[type=sheep] cmd=effect+Bridge+strength+120+5+true cmd=$as+sheep+~2+~+~3+0+0+minecraft:entity_spawned+Dolly cmd=$as+cow+~-2+~+~3+0+0+minecraft:entity_born"
  k+=" wait=2 look=0,10 shot=$OUT/fight-1-mobs.png cmd=$as+cow+~+~+~1.5 wait=1 look=0,200 mouse1=0.1 wait=0.25 shot=$OUT/fight-2-hit.png"
  k+=" wait=1.5 shot=$OUT/fight-3-drops.png cmd=execute+as+Bridge+at+@s+run+testfor+@e[type=cow,r=2] cmd=damage+Bridge+6 wait=1.5"
  k+=" shot=$OUT/fight-4-hurt.png cmd=kill+Bridge wait=3 shot=$OUT/fight-5-dead.png click=640,404 wait=3 shot=$OUT/fight-6-respawned.png"
  run fight AFTER_JOIN=1 BDS_GREP="No targets|Found|Bridge" KEYS="$k"
  verdict fight.mobs "$(gt "$(img bright "$OUT/fight-1-mobs.png")" 0.9; echo $?)" "baby cow, named sheep: $OUT/fight-1-mobs.png"
  verdict fight.kill "$(sed -n '/Gave Strength/,$p' "$OUT/fight.log" | grep -q 'No targets matched'; echo $?)" "$OUT/fight-2-hit.png $OUT/fight-3-drops.png"
  verdict fight.hurt "$(gt "$(img diff "$OUT/fight-3-drops.png" "$OUT/fight-4-hurt.png" 440,520,830,545)" 0.01; echo $?)" "hearts drop: $OUT/fight-4-hurt.png"
  verdict fight.death "$(gt "$(img diff "$OUT/fight-4-hurt.png" "$OUT/fight-5-dead.png")" 0.5; echo $?)" "death screen $OUT/fight-5-dead.png"
  verdict fight.respawn "$(gt "$(img diff "$OUT/fight-5-dead.png" "$OUT/fight-6-respawned.png")" 0.3; echo $?)" "$OUT/fight-6-respawned.png"
  verdict fight.log "$(client_clean fight; echo $?)" "$OUT/fight.client.log"
}

# Protocol audit (docs/PROTOCOL_AUDIT.md): particles whose options azalea encodes wrongly (the client disconnects on a
# misread one), then teleports that make the bridge forget chunks with negative x.
check_protocol() {
  local p k="wait=1" name
  for name in dragon_breath_lingering evoker_spell mobspell_emitter splash_spell_emitter smash_ground_particle biome_tinted_leaves_particle breaking_item_icon; do
    k+=" cmd=particle+minecraft:$name+~+~2+~"
  done
  k+=" wait=2 shot=$OUT/protocol-1-particles.png cmd=tp+Bridge+-200+-60+-200 wait=8 shot=$OUT/protocol-2-west.png"
  k+=" cmd=tp+Bridge+0+-60+0 wait=8 shot=$OUT/protocol-3-back.png"
  run protocol AFTER_JOIN=1 KEYS="$k"
  p=$(img bright "$OUT/protocol-1-particles.png")
  verdict protocol.particles "$(gt "$p" 0.9; echo $?)" "still connected and lit after 7 particle kinds: $OUT/protocol-1-particles.png"
  verdict protocol.west "$(gt "$(img diff "$OUT/protocol-1-particles.png" "$OUT/protocol-2-west.png")" 0.01; echo $?)" "$OUT/protocol-2-west.png"
  verdict protocol.back "$(gt "$(img bright "$OUT/protocol-3-back.png")" 0.9; echo $?)" "$OUT/protocol-3-back.png"
  verdict protocol.ground "$(gt "$(img color "$OUT/protocol-3-back.png" 90,125,45 35)" 0.2; echo $?)" "grass drawn again after the far teleport (sky alone is bright too): $OUT/protocol-3-back.png"
  verdict protocol.log "$(client_clean protocol; echo $?)" "$OUT/protocol.client.log"
}

# Entities the real client has to decode: a painting placed on a wall, an armor stand, a boat, sand falling
check_ents() {
  local k="cmd=fill+-3+-60+4+3+-58+4+stone cmd=summon+armor_stand+-1.5+-60+2 cmd=summon+boat+1.5+-60+2 cmd=give+Bridge+painting+2"
  k+=" wait=1 2=0.1 wait=0.5 mouse3=0.2 wait=1.5 cmd=setblock+0+-56+3+sand wait=2.5 waitbright=30 shot=$OUT/ents-1.png look=0,-120 wait=1 shot=$OUT/ents-2-wall.png"
  run ents AFTER_JOIN=1 BDS_GREP="Success|Summon|Give|painting" KEYS="$k"
  verdict ents.render "$(gt "$(img bright "$OUT/ents-1.png")" 0.9; echo $?)" "stand, boat, sand, painting: $OUT/ents-1.png $OUT/ents-2-wall.png"
  verdict ents.log "$(client_clean ents; echo $?)" "$OUT/ents.client.log"
}

# Skins: a second Bedrock player (the walker, WALKER_CAPE) wears the flat skin and a solid red cape; stood 3 blocks
# in front of the player with its back turned, the client must draw red (no red means no CAPE texture was accepted)
check_skins() {
  local k="wait=2 cmd=tp+Walker+0+-60+3+0+0 wait=3 shot=$OUT/skins-1-cape.png look=0,200 wait=1 shot=$OUT/skins-2-turned.png"
  run skins SCENE=1 WALKER_CAPE=1 WALKER_STAY=1 AFTER_JOIN=1 BDS_GREP="Walker" KEYS="$k"
  local red
  red=$(img color "$OUT/skins-1-cape.png" 230,20,20 70)
  verdict skins.cape "$(gt "$red" 0.0005; echo $?)" "red=$red $OUT/skins-1-cape.png"
  verdict skins.log "$(client_clean skins; echo $?)" "$OUT/skins.client.log"
}

# Sounds: no audio device here (OpenAL fails), so check every Java sound name the bridge can send against the client's sounds.json.
check_sounds() {
  local out
  out=$(uv run -q python3 -I "$R/tools/qa-sounds.py" 2>&1)
  verdict sounds.names "$([ -z "${out##OK*}" ]; echo $?)" "$(echo "$out" | head -n 3 | tr '\n' ' ')"
}

. "$R/tools/qa-extra.sh"
. "$R/tools/qa-stations.sh"
. "$R/tools/qa-rides.sh"
. "$R/tools/qa-gear.sh"
. "$R/tools/qa-comps.sh"
. "$R/tools/qa-frames.sh"
. "$R/tools/qa-elytra.sh"
. "$R/tools/qa-board.sh"
. "$R/tools/qa-mapask.sh"
. "$R/tools/qa-palette.sh"
. "$R/tools/qa-signedchat.sh"
. "$R/tools/qa-commands.sh"

# Heavy runs share one http server for form images
python3 -m http.server 19199 --bind 127.0.0.1 --directory "$R/tools/formtest-pack" > /dev/null 2>&1 &
http=$!
trap 'kill $http 2> /dev/null' EXIT

for c in "${@:-world forms dim chat containers fight protocol ents skins sounds}"; do
  for one in $c; do "check_$one"; done
done
exit $FAILED
