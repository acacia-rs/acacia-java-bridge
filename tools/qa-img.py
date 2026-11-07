"""Screenshot metrics for tools/qa-shots.sh (needs pillow; run with `uv run --with pillow`).

usage: qa-img.py diff <a.png> <b.png> [x0,y0,x1,y1]   fraction of pixels that changed by more than 24 (box default: all)
       qa-img.py color <a.png> <r,g,b> [tol]          fraction of pixels within tol (default 8) of a colour
       qa-img.py dark <a.png> [x0,y0,x1,y1]           fraction of near-black pixels (text on a light page, whatever the world's light)
       qa-img.py bright <a.png>                       fraction of pixels brighter than 40 in the game window
       qa-img.py dominant <a.png>                     mean r,g,b of the game window
The game window is the 854x480 area at (213,120) in the 1280x720 display.
"""

import sys

from PIL import Image, ImageChops

WINDOW = (213, 120, 1067, 600)


def load(path: str, box=WINDOW) -> Image.Image:
    return Image.open(path).convert("RGB").crop(box)


def fraction(pixels) -> float:
    pixels = list(pixels)
    return sum(pixels) / len(pixels)


def main() -> None:
    cmd = sys.argv[1]
    if cmd == "diff":
        box = tuple(int(v) for v in sys.argv[4].split(",")) if len(sys.argv) > 4 else WINDOW
        d = ImageChops.difference(load(sys.argv[2], box), load(sys.argv[3], box)).convert("L")
        print(f"{fraction(1 if p > 24 else 0 for p in d.getdata()):.4f}")
    elif cmd == "color":
        want = tuple(int(v) for v in sys.argv[3].split(","))
        tol = int(sys.argv[4]) if len(sys.argv) > 4 else 8
        print(f"{fraction(1 if all(abs(a - b) <= tol for a, b in zip(p, want)) else 0 for p in load(sys.argv[2]).getdata()):.4f}")
    elif cmd == "dark":
        box = tuple(int(v) for v in sys.argv[3].split(",")) if len(sys.argv) > 3 else WINDOW
        print(f"{fraction(1 if max(p) < 70 else 0 for p in load(sys.argv[2], box).getdata()):.4f}")
    elif cmd == "bright":
        print(f"{fraction(1 if max(p) > 40 else 0 for p in load(sys.argv[2]).getdata()):.4f}")
    else:
        px = list(load(sys.argv[2]).getdata())
        print(",".join(str(sum(p[i] for p in px) // len(px)) for i in range(3)))


if __name__ == "__main__":
    main()
