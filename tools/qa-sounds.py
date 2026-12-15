"""Sound ids without an audio device (tools/qa-shots.sh): the bridge sends sounds as registry ids from acacia-java-proto's
sound_event table, so (1) its order must equal the client's registration order and (2) every Java name the
data tables can produce must be a registered sound. Prints OK or the problems. Needs java's javap on PATH.
"""

import glob
import os
import re
import subprocess
import sys

DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "acacia-java-bridge", "data")
JAR = os.path.expanduser("~/.gradle/caches/fabric-loom/26.3/minecraft-merged.jar")


def client_order() -> list[str]:
    out = subprocess.run(["javap", "-p", "-c", "-constants", "-cp", JAR, "net.minecraft.sounds.SoundEvents"],
                         capture_output=True, text=True, check=True).stdout
    return re.findall(r"ldc.*// String ([a-z0-9_.]+)$", out, re.M)


def azalea_order() -> list[str]:
    rev = re.search(r'acacia-java-proto = .*rev = "([0-9a-f]{7})', open(os.path.join(DATA, "..", "..", "..", "Cargo.toml")).read()).group(1)
    path = glob.glob(os.path.expanduser(f"~/.cargo/git/checkouts/acacia-*/{rev}/crates/acacia-java-proto/src/registry/data/sound_event.txt"))[0]
    return [line.strip().removeprefix("minecraft:") for line in open(path) if line.strip()]


def table_names() -> set[str]:
    names = set()
    for name in ("effects.tsv", "effects_hand.tsv"):
        for line in open(os.path.join(DATA, name)):
            names.update(m.strip().removeprefix("minecraft:") for m in line.split("\t") if m.startswith("minecraft:"))
    groups = {line.split("\t")[2].strip() for line in open(os.path.join(DATA, "block_sounds.tsv")) if line.count("\t") >= 2}
    names.update(f"block.{g}.break" for g in groups)
    return names


def main() -> int:
    client, azalea = client_order(), azalea_order()
    problems = []
    # SoundEvents' static init lacks the sounds built by helper methods (variants), so compare as a subsequence
    rest = iter(azalea)
    stray = next((c for c in client if c not in rest), None)
    if stray:
        problems.append(f"client registers {stray} out of azalea's order ({len(client)} client, {len(azalea)} azalea sounds)")
    known = set(azalea)
    # table names are sound events or particle names (one table); only fully sound-shaped misses matter
    missing = sorted(n for n in table_names() if n not in known and n.count(".") >= 2 and n.split(".")[0] in {"block", "entity", "item", "ambient", "music", "ui", "weather"})
    if missing:
        problems.append(f"{len(missing)} table names not registered, e.g. {missing[:8]}")
    print("OK " + f"{len(azalea)} sounds, order matches, tables resolve" if not problems else "\n".join(problems))
    return 0


if __name__ == "__main__":
    sys.exit(main())
