#!/bin/bash
# Regenerates crates/acacia-java-bridge/data/max_damage.tsv from the 26.3 client jar's item components
# (tools/jar-oracle/MaxDamage.java). usage: tools/gen-max-damage.sh
R=$(cd "$(dirname "$0")/.." && pwd)
OUT=$R/crates/acacia-java-bridge/data/max_damage.tsv
tmp=$(mktemp)
"$R/tools/jar-oracle.sh" MaxDamage 2> /dev/null < /dev/null > "$tmp"
[ -s "$tmp" ] || { echo "no rows from the jar" >&2; exit 1; }
mv "$tmp" "$OUT"
echo "$(wc -l < "$OUT") items -> $OUT"
