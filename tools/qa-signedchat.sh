# Sourced by qa-shots.sh (uses its run, verdict, OUT, client_clean, plain): signed chat from a client with profile keys.
# Check: signedchat (by name only). The offline client has none, so ACACIA_TEST_FAKE_PROFILE_KEY=1 makes the mod's
# FakeProfileKeyMixin hand it a locally made RSA key pair (mod/.../TestProfileKeys.java): it then sends a ChatSessionUpdate
# and signs its chat and commands like a signed-in client (the key's Mojang signature is junk; the bridge does not check it).
# The bridge's Login says online_mode=false, and vanilla then never prepares keys at all, so JAVA_BRIDGE_TEST_ONLINE_MODE=1 flips it.
# A signed command (ChatCommandSigned) is not reachable: the bridge sends no command tree, so the client sends /say as a plain
# ChatCommand (no `serverbound signed command` line); that path is unit-tested only.
# The bridge logs each signed frame it reduces (`RUST_LOG=chat=debug,acacia_java_bridge=debug`); the text must reach BDS and come back.

# typed <text>: xkeys steps typing lowercase letters and spaces
typed() {
  local i out=""
  for ((i = 0; i < ${#1}; i++)); do
    case "${1:i:1}" in " ") out+=" space=0.05" ;; *) out+=" ${1:i:1}=0.05" ;; esac
  done
  echo "$out"
}

check_signedchat() {
  local k="wait=1 t=0.1 wait=1 $(typed signedhello) Return=0.1 wait=2 slash=0.1 wait=1 $(typed 'say signedcmd') Return=0.1 wait=3 shot=$OUT/signedchat-1.png"
  run signedchat ACACIA_TEST_FAKE_PROFILE_KEY=1 JAVA_BRIDGE_TEST_ONLINE_MODE=1 AFTER_JOIN=1 RUST_LOG=chat=debug,acacia_java_bridge=debug BRIDGE_LOG_LINES=3000 KEYS="$k"
  local l=$OUT/signedchat.log c=$OUT/signedchat.client.log
  verdict signedchat.session "$(plain "$l" | grep -q 'chat session update'; echo $?)" "ChatSessionUpdate seen and dropped: $l"
  verdict signedchat.chat "$(plain "$l" | grep -q 'serverbound chat.*signed=true'; echo $?)" "chat carried a signature: $l"
  verdict signedchat.echo "$(grep -q 'CHAT.*signedhello' "$c"; echo $?)" "BDS relayed the chat back: $c"
  verdict signedchat.say "$(grep -q 'CHAT.*signedcmd' "$c"; echo $?)" "the signed /say ran on BDS: $c"
  verdict signedchat.log "$(client_clean signedchat; echo $?)" "$c"
}
