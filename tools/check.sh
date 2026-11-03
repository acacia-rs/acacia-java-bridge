#!/bin/bash
# cargo check under the session's shared heavy-build lock (HEAVY_LOCK); short diagnostics only
cd "$(dirname "$0")/.." || exit 1
lock=${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}
flock -o "$lock" cargo check -j 2 --all-targets --message-format short "$@" 2>&1 |
  grep -E "error|warning|panicked|Finished" | cut -c1-300 | head -80
