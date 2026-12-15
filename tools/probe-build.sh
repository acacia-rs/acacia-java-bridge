#!/bin/bash
# Builds the azalea-based probe (probe/: its own nightly pin and target dir) under HEAVY_LOCK, like smoke.sh does for
# the bridge. Binaries land in probe/target/debug/ (java_probe, record_config). Usage: tools/probe-build.sh [cargo args]
R=$(cd "$(dirname "$0")/.." && pwd)
(cd "$R/probe" && flock -o "${HEAVY_LOCK:-/tmp/acacia-java-bridge-heavy.lock}" cargo build -j 2 "$@")
