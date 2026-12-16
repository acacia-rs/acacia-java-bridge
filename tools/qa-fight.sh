# Sourced by qa-shots.sh: attack, hurt, death and respawn with the real client.

# The target is a named adult cow, held by slowness 255 on the crosshair of a player tp'd to a fixed spot, with every
# other mob gone; the click must reach the bridge as an attack on a cow and leave no cow of that name.
fight_keys() {
  local as=execute+as+Bridge+at+@s+run+summon cow=@e[name=Qatarget] gone='Killed|No.targets'
  local k="cmdv=domobspawning@@gamerule+domobspawning+false cmdv=$gone@@kill+@e[type=!player]"
  k+=" cmdv=Gave.Strength@@effect+Bridge+strength+600+5+true cmd=$as+sheep+~2+~+~3+0+0+minecraft:entity_spawned+Dolly"
  k+=" cmd=$as+cow+~-2+~+~3+0+0+minecraft:entity_born wait=2 look=0,10 shot=$OUT/fight-1-mobs.png"
  # twice: the first kill's death drops are entities too
  k+=" cmdv=$gone@@kill+@e[type=!player] wait=2 cmdv=$gone@@kill+@e[type=!player]"
  # pitch 30 by mouse, from the bottom stop: a server tp's rotation never reaches the client. Yaw is the spawn's (+z).
  k+=" cmdv=Teleported.Bridge@@tp+Bridge+0.5+-60+0.5 look=0,900 wait=0.3 look=0,-400"
  k+=" cmdv=successfully@@summon+cow+0.5+-60+2.0+0+0+minecraft:ageable_grow_up+Qatarget"
  k+=" cmdv=Gave.Slowness@@effect+$cow+slowness+600+255+true cmdv=Teleported.Qatarget@@tp+$cow+0.5+-60+2.0"
  k+=" wait=2 cmdv=Found.Qatarget@@testfor+$cow shot=$OUT/fight-2-aim.png mouse1=0.1 wait=0.25 shot=$OUT/fight-2-hit.png"
  # the gamerule is only a marker in the BDS log (\`say\` is not logged): the testfor after it is the one that counts
  k+=" wait=1.5 shot=$OUT/fight-3-drops.png cmdv=commandblockoutput@@gamerule+commandblockoutput+false"
  k+=" cmdv=Found.Qatarget|No.targets@@testfor+$cow"
  k+=" cmd=damage+Bridge+6 wait=1.5 shot=$OUT/fight-4-hurt.png cmd=kill+Bridge wait=3 shot=$OUT/fight-5-dead.png"
  k+=" click=640,404 wait=3 shot=$OUT/fight-6-respawned.png"
  echo "$k"
}

check_fight() {
  run fight AFTER_JOIN=1 NO_COLOR=1 RUST_LOG=info,acacia_java_bridge::combat=debug BRIDGE_LOG_LINES=200 \
    BDS_GREP="commandblockoutput|Found Qatarget|No targets matched" KEYS="$(fight_keys)"
  local bds before after click alive dead
  # the BDS section only: xkeys echoes every step, so the whole log holds these strings regardless
  bds=$(sed -n '/^--- bds log/,/^--- bridge stderr/p' "$OUT/fight.log")
  before=$(sed '/commandblockoutput/,$d' <<< "$bds")
  after=$(sed -n '/commandblockoutput/,$p' <<< "$bds")
  grep -q 'click from the client.* kind="\?minecraft:cow"\? attack=true' "$OUT/fight.log"; click=$?
  grep -q 'Found Qatarget' <<< "$before"; alive=$?
  grep -q 'No targets matched' <<< "$after" && ! grep -q 'Found Qatarget' <<< "$after"; dead=$?
  verdict fight.mobs "$(gt "$(img bright "$OUT/fight-1-mobs.png")" 0.9; echo $?)" "baby cow, named sheep: $OUT/fight-1-mobs.png"
  verdict fight.click "$click" "the bridge logged an attack on a cow: $OUT/fight.log $OUT/fight-2-aim.png"
  verdict fight.kill "$([ "$click$alive$dead" = 000 ]; echo $?)" "click=$click alive_before=$alive gone_after=$dead $OUT/fight-2-hit.png $OUT/fight-3-drops.png"
  verdict fight.hurt "$(gt "$(img diff "$OUT/fight-3-drops.png" "$OUT/fight-4-hurt.png" 440,520,830,545)" 0.01; echo $?)" "hearts drop: $OUT/fight-4-hurt.png"
  verdict fight.death "$(gt "$(img diff "$OUT/fight-4-hurt.png" "$OUT/fight-5-dead.png")" 0.5; echo $?)" "death screen $OUT/fight-5-dead.png"
  verdict fight.respawn "$(gt "$(img diff "$OUT/fight-5-dead.png" "$OUT/fight-6-respawned.png")" 0.3; echo $?)" "$OUT/fight-6-respawned.png"
  verdict fight.log "$(client_clean fight; echo $?)" "$OUT/fight.client.log"
}
