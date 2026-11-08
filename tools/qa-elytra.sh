# Sourced by qa-shots.sh (uses its run, verdict, client_clean, OUT). Check: elytra (by name only).
# A second Bedrock player (the walker) is given an elytra: standing with its back turned the wings must show in the
# chest slot, then teleported high up it glides (WALKER_GLIDE) and must be drawn in the fall-flying pose. Pass is the
# log and the bridge's pose; read the shots for the model.
check_elytra() {
  local k="wait=2 cmd=gamemode+survival+Walker cmd=replaceitem+entity+Walker+slot.armor.chest+0+elytra cmd=tp+Walker+0+-60+3+0+0 wait=3 shot=$OUT/elytra-1-worn.png"
  k+=" look=0,200 wait=1 shot=$OUT/elytra-2-back.png look=0,-200 look=0,-220 cmd=tp+Walker+25+-10+40+90+0 wait=0.6 shot=$OUT/elytra-3-glide.png"
  k+=" wait=0.4 shot=$OUT/elytra-4-glide.png wait=0.5 shot=$OUT/elytra-5-glide.png wait=0.5 shot=$OUT/elytra-6-glide.png"
  run elytra SCENE=1 WALKER_GLIDE=1 AFTER_JOIN=1 RUST_LOG="info,entities=debug" BDS_GREP="Walker" KEYS="$k"
  local pose
  pose=$(grep -c "walker glide: Ok" "$OUT/elytra.log")
  verdict elytra.glide "$([ "$pose" -gt 0 ]; echo $?)" "walker glide started: $pose; read $OUT/elytra-{1..6}*.png"
  verdict elytra.log "$(client_clean elytra; echo $?)" "$OUT/elytra.client.log"
}
