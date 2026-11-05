#!/usr/bin/env python3
"""Writes data/map_colors.tsv (Java MapColor id, rgb) and data/effect_colors.tsv (mob effect name, rgb) from the 26.3 jar.

    tools/gen-status.py [jar]   (needs temurin-25's javap)
"""
import os
import re
import subprocess
import sys

JAR = sys.argv[1] if len(sys.argv) > 1 else os.path.expanduser("~/.gradle/caches/fabric-loom/26.3/minecraft-merged.jar")
JAVAP = os.path.expanduser("~/.jdks/temurin-25/bin/javap")
DATA = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "acacia-java-bridge", "data")


def clinit(cls):
    out = subprocess.run([JAVAP, "-p", "-c", "-constants", "-cp", JAR, cls], capture_output=True, text=True, check=True).stdout
    return out[out.index("static {};"):].splitlines()


def int_of(line):
    m = re.search(r"(?:iconst_(m1|\d)|bipush\s+(-?\d+)|sipush\s+(-?\d+)|ldc\S*\s+#\d+\s+// int (-?\d+))", line)
    if not m:
        return None
    if m.group(1):
        return -1 if m.group(1) == "m1" else int(m.group(1))
    return int(next(g for g in m.groups()[1:] if g is not None))


def map_colors():
    rows, pending = {}, []
    for line in clinit("net.minecraft.world.level.material.MapColor"):
        if '"<init>":(II)V' in line:
            rows[pending[-2]] = pending[-1]
            pending = []
        elif "MATERIAL_COLORS" in line:
            pending = []
        elif (v := int_of(line)) is not None:
            pending.append(v)
    return rows


def effect_colors():
    rows, name, ints = {}, None, []
    for line in clinit("net.minecraft.world.effect.MobEffects"):
        if m := re.search(r"ldc\w*\s+#\d+\s+// String (\w+)$", line):
            name, ints = m.group(1), []
        elif (v := int_of(line)) is not None:
            ints.append(v)
        elif re.search(r'"<init>":\(Lnet/minecraft/world/effect/MobEffectCategory;IZ?\)V', line) and name:
            rows[name] = ints[0]
    return rows


def write(path, rows):
    with open(os.path.join(DATA, path), "w") as f:
        for k, v in rows.items():
            f.write(f"{k}\t{v & 0xFFFFFF}\n")
    print(path, len(rows))


write("map_colors.tsv", map_colors())
write("effect_colors.tsv", effect_colors())
