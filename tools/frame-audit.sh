#!/bin/bash
# Feeds every frame the bridge's unit tests build through the 26.3 client jar's codecs (tools/jar-oracle.sh) and prints
# the verdict counts plus every non-OK line. Login, status and configuration (config.bin included) frames are in it too.
# The other direction, values the jar encoded: tools/jar-values.sh. Live frames: run any qa script with ACACIA_BRIDGE_FRAME_TAP=<file> and
# pipe that file to tools/jar-oracle.sh the same way. REENCODE with equal length is a set or compound ordering
# difference; the mod's own custom_payload channel is unknown to the jar and never re-encodes.
R=$(cd "$(dirname "$0")/.." && pwd)
tap=$(mktemp)
ACACIA_BRIDGE_FRAME_TAP=$tap flock -o "${HEAVY_LOCK:-/tmp/jb-heavy.lock}" cargo test --manifest-path "$R/Cargo.toml" -p acacia-java-bridge --lib -j 2 2>&1 | grep 'test result'
"$R/tools/jar-oracle.sh" < "$tap" 2> /dev/null | grep -E '^(OK|ERR|TRAILING|REENCODE)' > "$tap.out"
cut -d' ' -f1 "$tap.out" | sort | uniq -c
grep -vE '^(OK|REENCODE)' "$tap.out" | cut -c1-300
