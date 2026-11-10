"""Per-second speed of the client's vehicle and BDS's from a bridge log with `vehicle error` trace lines.
Usage: qa-speed.py <log> [lava-z-from lava-z-to]  (rows with z inside the range are marked lava, the others land)
Prints one row per second: t, client b/s, BDS b/s, ratio, client z, surface, then the `matching the vehicle speed` lines."""
import math
import re
import sys
from datetime import datetime

ANSI = re.compile(r"\x1b\[[0-9;]*m")
ERR = re.compile(r"(\S+)Z TRACE .*vehicle error err=\S+ client=Vec3 \{ x: (\S+), y: \S+, z: (\S+) \} simulated=Vec3 \{ x: (\S+), y: \S+, z: (\S+) \}")
RATIO = re.compile(r"matching the vehicle speed.*")

log = sys.argv[1]
lo, hi = (float(sys.argv[2]), float(sys.argv[3])) if len(sys.argv) > 3 else (math.inf, -math.inf)
samples, ratios = [], []
for line in open(log, errors="replace"):
    line = ANSI.sub("", line)
    if m := ERR.search(line):
        t = datetime.fromisoformat(m[1] + "+00:00").timestamp()
        samples.append((t, float(m[2]), float(m[3]), float(m[4]), float(m[5])))
    elif RATIO.search(line):
        ratios.append(line.strip()[:200])

if not samples:
    sys.exit("no vehicle error samples")
t0 = samples[0][0]
prev = None
for s in samples:
    if prev is None or s[0] - prev[0] >= 1.0:
        if prev is not None:
            dt = s[0] - prev[0]
            c = math.hypot(s[1] - prev[1], s[2] - prev[2]) / dt
            b = math.hypot(s[3] - prev[3], s[4] - prev[4]) / dt
            if max(c, b) > 0.3:
                surface = "lava" if lo <= s[2] <= hi else "land"
                print(f"t={s[0] - t0:5.1f}  client {c:5.2f}  bds {b:5.2f}  ratio {c / b if b else 0:4.2f}  z {s[2]:6.1f}  {surface}")
        prev = s
for r in ratios:
    print(r)
