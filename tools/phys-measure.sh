#!/bin/bash
# Movement rubber-banding per scenario: one real-client run walks each scenario (tools/xkeys.py), `say` markers
# bracket it in the bridge log, and tools/phys-report.py counts "correcting drift" and the position error.
# Usage: tools/phys-measure.sh [scenario ...]   (default: all). Heavy: wrap in `flock -o /tmp/jb-heavy.lock`.
R=$(cd "$(dirname "$0")/.." && pwd)
ALL="walk sprint jump sprintjump sneak sneakedge swim ladder vines scaffold glide stairs ice"
LOG=${LOG:-/tmp/phys-measure-$(basename "$R").log}

# scenario <name> <x> <z> <fx> <fz> <keys...>: teleport (feet y -60) facing (fx,fz), settle, press keys between markers
scenario() {
  local name=$1 x=$2 z=$3 fx=$4 fz=$5 y=${Y:--60}; shift 5
  echo "cmd=tp+Bridge+$x+$y+$z+facing+$fx+$y+$fz wait=2.5 cmd=say+START_$name $* wait=1.5 cmd=say+END_$name"
}

steps() {
  case $1 in
    walk) scenario walk -30 -20 -30 40 w=4 w=0.1 ;;
    sprint) scenario sprint -25 -20 -25 40 Control_L+w=4 ;;
    jump) scenario jump -20 -20 -20 40 space+w=4 ;;
    sprintjump) scenario sprintjump -15 -20 -15 40 Control_L+space+w=4 ;;
    sneak) scenario sneak -10 -20 -10 40 Shift_L+w=4 ;;
    sneakedge) scenario sneakedge -33 31 -33 60 Shift_L+w=4 ;;
    swim) scenario swim 25 -28 25 0 w+space=5 ;;
    ladder) scenario ladder -9.5 19.5 -9.5 25 w=4 ;;
    vines) scenario vines -4.5 19.5 -4.5 25 w=4 ;;
    scaffold) scenario scaffold 0.5 19.5 0.5 25 space=4 ;;
    glide) Y=150 scenario glide -40 -300 -40 0 2=0.1 space=0.15 wait=1 mouse3=0.15 wait=3 ;;
    stairs) scenario stairs 0.5 5.5 20 5.5 w=2.5 ;;
    ice) scenario ice 35.5 1 35.5 40 Control_L+w=2 wait=2 ;;
  esac
}

# structures the scenarios stand on
BUILD="cmd=fill+12+-62+-30+40+-58+-10+water cmd=fill+-10+-61+20+-10+-45+20+stone cmd=fill+-10+-60+19+-10+-45+19+ladder+[\"facing_direction\"=2]
cmd=fill+-5+-61+20+-5+-45+20+stone cmd=fill+-5+-60+19+-5+-45+19+vine+[\"vine_direction_bits\"=1] cmd=fill+0+-60+19+0+-45+19+scaffolding
cmd=fill+35+-61+0+36+-61+40+ice cmd=fill+-35+-60+30+-31+-60+34+stone"
for i in 0 1 2 3 4 5; do
  BUILD="$BUILD cmd=fill+$((i + 1))+-60+5+$((i + 1))+$((-60 + i))+5+stone cmd=setblock+$((i + 1))+$((-60 + i))+5+stone_stairs+[\"weirdo_direction\"=0]"
done

want=${*:-$ALL}
GEAR="cmd=replaceitem+entity+Bridge+slot.armor.chest+0+elytra cmd=give+Bridge+firework_rocket+64"
KEYS="cmd=gamemode+survival+Bridge $(echo $BUILD) $GEAR wait=3"
for s in $want; do KEYS="$KEYS $(steps "$s")"; done

HEAVY_LOCK=${HEAVY_LOCK:-/tmp/jb-heavy-inner.lock} AFTER_JOIN=1 KEYS="$KEYS" BDS_GREP="ladder|stairs|fill|blocks|Could not|Unknown" BRIDGE_LOG_LINES=400000 \
  RUST_LOG="info,acacia_java_bridge::movement=trace,acacia_java_bridge::glide=debug,acacia_bot::movement=debug,entities=debug,chat=debug" NO_COLOR=1 \
  "$R/tools/client-shot.sh" "${SHOT:-/tmp/phys-measure.png}" 150 > "$LOG" 2>&1
python3 -I "$R/tools/phys-report.py" "$LOG"
