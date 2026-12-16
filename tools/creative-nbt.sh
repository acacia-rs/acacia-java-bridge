#!/bin/bash
# Dumps the item NBT of BDS's creative inventory on a pooled BDS: tools/creative-nbt.sh > file. Heavy: build under the lock.
R=$(cd "$(dirname "$0")/.." && pwd)
(cd "$R" && flock -o "${HEAVY_LOCK:-/tmp/jb-heavy.lock}" cargo build -j 2 --example creative_nbt 2>&1 | grep -E "^error|Finished" | head)
POOL=${POOL:-/srv/agents/work/acacia/acacia/tools/bds-pool.sh}
exec bash "$POOL" run bash -c '
  timeout 90 "$1/target/debug/examples/creative_nbt" "127.0.0.1:$BDS_PORT" 2>&1
' _ "$R"
