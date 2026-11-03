"""Generate crates/acacia-java-bridge/data/items.tsv: Bedrock item (name, data) -> Java item.

usage: python3 tools/gen-items.py [cached items.json]
Inverts GeyserMC/mappings items.json (MIT) at the commit acacia-anvil's blocks come from. Where several Java
items share one Bedrock item (filled_map, arrow, ...), the Java item of the same name wins, else the first.
"""

import json
import sys
import urllib.request
from pathlib import Path

GEYSER = "https://raw.githubusercontent.com/GeyserMC/mappings/81700ab543c1f4e9f9041f58dac4154ecb0d0c8b"
OUT = Path(__file__).resolve().parent.parent / "crates/acacia-java-bridge/data/items.tsv"


def main() -> None:
    if len(sys.argv) > 1:
        raw = Path(sys.argv[1]).read_bytes()
    else:
        with urllib.request.urlopen(f"{GEYSER}/items.json") as response:
            raw = response.read()
    table: dict[tuple[str, int], str] = {}
    for java, entry in json.loads(raw).items():
        key = (entry["bedrock_identifier"], entry.get("bedrock_data", 0))
        if key[0] == "minecraft:unknown":
            continue
        if key not in table or java == key[0]:
            table[key] = java
    lines = [f"{bedrock}\t{data}\t{java}" for (bedrock, data), java in sorted(table.items())]
    OUT.write_text("\n".join(lines) + "\n")
    print(f"{len(lines)} items -> {OUT}")


if __name__ == "__main__":
    main()
