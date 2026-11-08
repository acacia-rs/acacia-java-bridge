"""MapInfoRequest answers in a bridge log (RUST_LOG=maps=trace): for each "asking for a map" line, the delay until the
next Bedrock map packet with a picture for the same map, how many map packets that map had before the ask, and how that
compares with BDS's own cadence of picture packets (a reply that is just the periodic one would sit a cadence away).

usage: qa-mapask.py <bridge log>
prints `map=<id> answered_ms=<n|none> before=<k> prev_picture_gap_ms=<n|none> picture_period_ms=<median|none>` per map
"""

import re
import statistics
import sys
from datetime import datetime

ANSI = re.compile(r"\x1b\[[0-9;]*m")
STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT[\d:.]+)Z")


def stamp(line: str) -> float:
    return datetime.fromisoformat(STAMP.match(line).group(1)).timestamp()


def pictures(lines: list[str], mid: str) -> list[float]:
    return [stamp(l) for l in lines if "map packet" in l and f"map={mid}" in l and "picture=true" in l]


def ms(seconds: float | None) -> str:
    return "none" if seconds is None else f"{seconds * 1000:.0f}"


def main() -> None:
    lines = [ANSI.sub("", l) for l in open(sys.argv[1], errors="replace")]
    lines = [l for l in lines if STAMP.match(l)]
    seen: set[str] = set()
    for i, line in enumerate(lines):
        if "asking for a map" not in line:
            continue
        m = re.search(r"\bid=(-?\d+)", line)
        if not m or m.group(1) in seen:
            continue
        mid = m.group(1)
        seen.add(mid)
        asked = stamp(line)
        before = [t for t in pictures(lines[:i], mid)]
        after = [t for t in pictures(lines[i + 1 :], mid)]
        gaps = [b - a for a, b in zip(before + after, (before + after)[1:])]
        answer = after[0] - asked if after else None
        prev_gap = after[0] - before[-1] if before and after else None
        period = statistics.median(gaps[1:]) if len(gaps) > 2 else None
        n_before = sum(1 for l in lines[:i] if "map packet" in l and f"map={mid}" in l)
        print(f"map={mid} answered_ms={ms(answer)} before={n_before} prev_picture_gap_ms={ms(prev_gap)} picture_period_ms={ms(period)}")


if __name__ == "__main__":
    main()
