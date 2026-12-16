# Sourced by qa-shots.sh (uses its run, img, gt, verdict, OUT, R, client_clean): item data held in NBT or outside the
# item. Checks: comps compsuse (by name only). Slot n of the inventory screen's hotbar is at (495 + 36n, 494); slot 0
# holds the scene's dirt. Read the tooltips in the shots; the metrics only say that one appeared.

# hovers <name> <label>...: opens the inventory and shoots the pointer on hotbar slots 1.. in turn.
hover_keys() {
  local name=$1 k="e=0.1 waitgrey=20 wait=1 shot=$OUT/$1-0-inventory.png" slot=1 label
  shift
  for label in "$@"; do
    k+=" move=$((495 + 36 * slot)),494 wait=1 shot=$OUT/$name-$slot-$label.png"
    slot=$((slot + 1))
  done
  echo "$k Escape=0.1 wait=1"
}

hover_verdicts() {
  local name=$1 slot=1 label
  shift
  for label in "$@"; do
    verdict "$name.$label" "$(gt "$(img diff "$OUT/$name-0-inventory.png" "$OUT/$name-$slot-$label.png" 213,120,1067,600)" 0.008; echo $?)" "tooltip: read $OUT/$name-$slot-$label.png"
    slot=$((slot + 1))
  done
  verdict "$name.sent" "$(! grep -q 'item data not sent' "$OUT/$name.log"; echo $?)" "$OUT/$name.log"
  verdict "$name.log" "$(client_clean "$name"; echo $?)" "$OUT/$name.client.log"
}

# Ominous banner and crossbow (a captain's loot), a bundle from tools/comps-pack, a tool that breaks and a block that
# places in adventure mode, and a shulker box broken with items in it.
check_comps() {
  local labels="banner loot bundle pickaxe cobble shulker" box=0+-60+1
  local k='cmd=loot+give+Bridge+loot+"entities/pillager_captain_equipment" wait=1 cmd=scriptevent+comps:give wait=1'
  k+=' cmd=give+Bridge+stone_pickaxe+1+0+{"minecraft:can_destroy":{"blocks":["stone","dirt"]}} wait=1'
  k+=' cmd=give+Bridge+cobblestone+1+0+{"minecraft:can_place_on":{"blocks":["grass_block"]}} wait=1'
  k+=" cmdv=placed@@setblock+$box+undyed_shulker_box cmd=replaceitem+block+$box+slot.container+0+diamond+5"
  # stand where the box was: the drop lands there and is picked up
  k+=" cmd=replaceitem+block+$box+slot.container+4+iron_sword+1 wait=1 cmd=setblock+$box+air+destroy wait=1 cmd=tp+Bridge+0.5+-60+1.5 wait=3"
  k+=" $(hover_keys comps $labels)"
  run comps POOL="$R/tools/bds-comps.sh" AFTER_JOIN=1 BDS_GREP="Gave|COMPS|placed|ERROR|rror" KEYS="$k"
  hover_verdicts comps $labels
}

# A crossbow loaded by holding right-click, a compass used on a lodestone and a water bucket used on a tropical fish.
check_compsuse() {
  local labels="crossbow arrow compass fishbucket" holds="testfor+@a[hasitem={item="
  local k="cmd=give+Bridge+crossbow+1 wait=1 cmd=give+Bridge+arrow+8 wait=1 cmd=give+Bridge+compass+1 wait=1 cmd=give+Bridge+water_bucket+1 wait=1"
  k+=" 2=0.1 wait=1 mouse3=2.5 wait=1"
  k+=" cmdv=placed@@setblock+0+-60+2+lodestone cmd=tp+Bridge+0.5+-60+0.5 4=0.1 look=0,230 wait=1.5 shot=$OUT/compsuse-lodestone.png"
  k+=" mouse3=0.2 wait=1.5 cmd=${holds}lodestone_compass}]"
  k+=" cmd=setblock+0+-60+2+air cmdv=placed@@setblock+0+-61+1+water cmd=summon+tropicalfish+0.5+-61+1.5 look=0,220"
  k+=" 5=0.1 wait=2 shot=$OUT/compsuse-fish.png mouse3=0.2 wait=2 cmd=${holds}tropical_fish_bucket}] $(hover_keys compsuse $labels)"
  run compsuse AFTER_JOIN=1 BDS_GREP="Gave|placed|summoned|Found|No targets|ERROR" KEYS="$k"
  verdict compsuse.used "$([ "$(grep -c 'Found Bridge' "$OUT/compsuse.log")" = 2 ]; echo $?)" "BDS saw the lodestone compass and the fish bucket: $OUT/compsuse.log"
  hover_verdicts compsuse $labels
}
