"""Per-scenario movement stats from a phys-measure.sh bridge log: usage phys-report.py <log>.

Scenarios sit between `START_<name>` and `END_<name>` chat markers. Prints polls, corrections ("correcting
drift"), and the position error: err = distance to the nearest position within the lag window (what the
correction compares against DRIFT), raw = plain client-to-acacia distance.
"""

import re
import statistics
import sys

ANSI = re.compile(r"\x1b\[[0-9;]*m")
MARK = re.compile(r"(START|END)_(\w+)")
FIELD = re.compile(r"\b(err|raw)=([0-9.e+-]+)")


def main() -> None:
    stats: dict[str, dict] = {}
    current = None
    for line in open(sys.argv[1], errors="replace"):
        line = ANSI.sub("", line)
        if "bedrock chat" in line and (m := MARK.search(line)):
            current = stats.setdefault(m[2], {"err": [], "raw": [], "fix": 0, "boost": 0, "rocket": 0}) if m[1] == "START" else None
            continue
        if current is None:
            continue
        if "glide boost rocket" in line:
            current["rocket"] += 1
        elif "glide boost" in line:
            current["boost"] += 1
        if "correcting drift" in line:
            current["fix"] += 1
        elif "movement error" in line:
            for key, value in FIELD.findall(line):
                current[key].append(float(value))
    print(f"{'scenario':12} {'polls':>6} {'fixes':>6} {'err mean':>9} {'err max':>8} {'raw mean':>9} {'raw max':>8}")
    for name, s in stats.items():
        if not s["err"]:
            print(f"{name:12} no samples")
            continue
        print(f"{name:12} {len(s['err']):6} {s['fix']:6} {statistics.mean(s['err']):9.3f} {max(s['err']):8.3f} "
              f"{statistics.mean(s['raw']):9.3f} {max(s['raw']):8.3f}"
              + (f"  boosts acacia={s['boost']} rockets sent={s['rocket']}" if s["boost"] or s["rocket"] else ""))


if __name__ == "__main__":
    main()
