# Sourced by smoke.sh / client-shot.sh (and inside their pool jobs).
now() { date +%s.%N; }

# phase <label> <start>: with TIMES set, print the seconds since <start>
phase() { [ -z "$TIMES" ] || printf 'TIME %s %.1f s\n' "$1" "$(echo "$(now) - $2" | bc)"; }

# wait_for <file> <pattern> <seconds>: poll every 0.1 s until the pattern appears or the time is up
wait_for() {
  local i
  for ((i = 0; i < $3 * 10; i++)); do grep -q "$2" "$1" && return 0; sleep 0.1; done
  return 1
}
