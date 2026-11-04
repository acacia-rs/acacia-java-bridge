"""Generate crates/acacia-java-bridge/data/effects.tsv: Bedrock sound and particle names -> Java.

usage: python3 tools/gen-effects.py [cached sounds.json particles.json]
Inverts GeyserMC/mappings sounds.json and particles.json (MIT) at the commit acacia-anvil's blocks come from.
Rows are `kind<TAB>key<TAB>key2<TAB>java`:
  named   <playsound name>   -            <java sound>      PlaySound by name
  entity  <event, normalised> <entity id>  <java sound>      LevelSoundEvent with an entity type
  blockid <event, normalised> <block id>   <java sound>      Geyser's per-block sounds
  pid     <particle id>       -            <java particle>   SpawnParticleEffect
  pevent  <event, normalised> -            <java particle>   LevelEvent AddParticle*
Normalised = lowercase, no underscores. Block sounds are not tabled: `block.<group>.<event>` is Java's own
naming. Gaps and overrides go in data/effects_hand.tsv, which loads after this file.
"""

import json
import sys
import urllib.request
from collections import defaultdict
from pathlib import Path

GEYSER = "https://raw.githubusercontent.com/GeyserMC/mappings/81700ab543c1f4e9f9041f58dac4154ecb0d0c8b"
OUT = Path(__file__).resolve().parent.parent / "crates/acacia-java-bridge/data/effects.tsv"
BLOCK_EVENTS = {"breakblock", "place", "hit", "step", "fall", "land", "break"}


def norm(name: str) -> str:
    return name.replace("_", "").lower()


def fetch(name: str, cached: list[str]) -> dict:
    for path in cached:
        if Path(path).name == name:
            return json.loads(Path(path).read_bytes())
    with urllib.request.urlopen(f"{GEYSER}/{name}") as response:
        return json.loads(response.read())


def closeness(java: str, key: str) -> tuple[int, str]:
    """Most shared dotted tokens first, then alphabetical: picks the natural Java name of a shared Bedrock one."""
    shared = len(set(java.replace("_", ".").split(".")) & set(key.replace("_", ".").split(".")))
    return (-shared, java)


def sound_rows(sounds: dict) -> list[str]:
    named: dict[str, list[str]] = defaultdict(list)
    entity: dict[tuple[str, str], list[str]] = {}
    rows = []
    for java, entry in sounds.items():
        name = f"minecraft:{java}"
        if "playsound_mapping" in entry:
            named[entry["playsound_mapping"]].append(java)
        event = entry.get("bedrock_mapping")
        if not event or entry.get("level_event"):
            continue
        parts = java.split(".")
        if parts[0] == "block":
            identifier = entry.get("identifier")
            if identifier and norm(event) in BLOCK_EVENTS:
                block = identifier.split("[")[0]
                rows.append(f"blockid\t{norm(event)}\t{block}\t{name}")
        elif parts[0] == "entity" and len(parts) > 2:
            kind = entry.get("identifier") or f"minecraft:{parts[1]}"
            entity.setdefault((norm(event), kind), []).append(java)
    for (event, kind), javas in sorted(entity.items()):
        rows.append(f"entity\t{event}\t{kind}\tminecraft:{min(javas, key=lambda j: closeness(j, event))}")
    for bedrock, javas in sorted(named.items()):
        rows.append(f"named\t{bedrock}\t\tminecraft:{min(javas, key=lambda j: closeness(j, bedrock))}")
    return rows


def particle_rows(particles: dict) -> list[str]:
    by_id: dict[str, list[str]] = defaultdict(list)
    by_event: dict[str, list[str]] = defaultdict(list)
    for key, entry in particles.items():
        if key.startswith("TRIAL_SPAWNER_DETECTED"):
            continue  # renamed in 26.3 (trial_spawner_detection)
        java = key.lower()
        if "bedrockId" in entry:
            by_id[entry["bedrockId"]].append(java)
        if "eventType" in entry:
            by_event[norm(entry["eventType"])].append(java)
    rows = []
    for table, kind in ((by_id, "pid"), (by_event, "pevent")):
        for bedrock, javas in sorted(table.items()):
            best = min(javas, key=lambda j: (norm(j) != norm(bedrock.split(":")[-1]), j))
            rows.append(f"{kind}\t{bedrock}\t\tminecraft:{best}")
    return rows


def main() -> None:
    cached = sys.argv[1:]
    rows = sound_rows(fetch("sounds.json", cached)) + particle_rows(fetch("particles.json", cached))
    OUT.write_text("\n".join(rows) + "\n")
    counts = defaultdict(int)
    for row in rows:
        counts[row.split("\t")[0]] += 1
    print(f"{len(rows)} rows {dict(counts)} -> {OUT}")


if __name__ == "__main__":
    main()
