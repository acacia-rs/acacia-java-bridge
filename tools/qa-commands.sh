# Sourced by qa-shots.sh (uses its run, verdict, img, gt, OUT, client_clean, plain, and typed from qa-signedchat.sh).
# Check: commands (by name only): the Java command tree (ClientboundCommands built from Bedrock's AvailableCommands) on the real client.
# A typed "/" must pop up the command suggestions, "gamemode " its values, Tab completes one and Return runs it; with the
# fake profile key (see qa-signedchat.sh) "/say" goes out as ChatCommandSigned with a signature for its message argument;
# a bad command answers with the syntax message.

check_commands() {
  local k="wait=1 shot=$OUT/cmds-0-before.png slash=0.1 wait=1 g=0.05 a=0.05 wait=1.5 shot=$OUT/cmds-1-slash.png $(typed 'memode ') wait=1.5 shot=$OUT/cmds-2-gamemode.png"
  k+=" c=0.05 r=0.05 Tab=0.1 wait=1 shot=$OUT/cmds-3-tab.png Return=0.1 wait=2"
  k+=" slash=0.1 wait=1 $(typed 'say signedcmd') Return=0.1 wait=2"
  k+=" slash=0.1 wait=1 $(typed 'gamemode notamode') Return=0.1 wait=2 shot=$OUT/cmds-4-syntax.png"
  run commands ACACIA_TEST_FAKE_PROFILE_KEY=1 JAVA_BRIDGE_TEST_ONLINE_MODE=1 AFTER_JOIN=1 RUST_LOG=chat=debug,acacia_java_bridge=debug BRIDGE_LOG_LINES=3000 KEYS="$k"
  local l=$OUT/commands.log c=$OUT/commands.client.log
  verdict commands.tree "$(plain "$l" | grep -q 'java command tree'; echo $?)" "the bridge built the tree: $l"
  verdict commands.slash "$(gt "$(img diff "$OUT/cmds-0-before.png" "$OUT/cmds-2-gamemode.png" 213,540,500,575)" 0.01; echo $?)" "command-name suggestion popup (shot 1 lags a frame behind the keys): $OUT/cmds-2-gamemode.png"
  verdict commands.enum "$(gt "$(img diff "$OUT/cmds-2-gamemode.png" "$OUT/cmds-3-tab.png" 213,540,500,575)" 0.005; echo $?)" "enum value suggested and Tab-completed: $OUT/cmds-3-tab.png"
  verdict commands.run "$(grep -q 'Your game mode has been updated to Creative' "$c"; echo $?)" "tab-completed command ran: $c"
  verdict commands.signed "$(plain "$l" | grep -q 'serverbound signed command.*arguments=1'; echo $?)" "ChatCommandSigned with one signature: $l"
  verdict commands.say "$(grep -q 'CHAT.*signedcmd' "$c"; echo $?)" "the signed /say ran on BDS: $c"
  verdict commands.syntax "$(grep -q 'Incorrect argument for command' "$c"; echo $?)" "$OUT/cmds-4-syntax.png"
  verdict commands.log "$(client_clean commands; echo $?)" "$c"
}
