#!/bin/bash
# Regenerates crates/acacia-java-bridge/src/java/jar_values/*.txt, the bytes the 26.3 client jar writes for the known
# values the jar_* tests assert. A diff after a jar or tool change is a finding.
R=$(cd "$(dirname "$0")/.." && pwd)
out=$R/crates/acacia-java-bridge/src/java/jar_values
for pair in Serverbound:serverbound Joining:joining Ids:ids Expected:expected; do
    "$R/tools/jar-oracle.sh" "${pair%:*}" 2> /dev/null | grep -E '^[a-z0-9_]+ ([0-9a-f]+|(client|server)bound [0-9]+ [a-z0-9_./]+)$' > "$out/${pair#*:}.txt"
    echo "${pair#*:}: $(wc -l < "$out/${pair#*:}.txt") lines"
done
