"""Drive keys and the mouse in an X display through XTEST (Xvfb has it; no xdotool needed).

usage: uv run --with python-xlib tools/xkeys.py <display> <step> [...]
Steps run in order:
  <key>=<seconds>     hold a key (X keysym name: w, space, Shift_L, ...); `Control_L+w=3` holds several together
  mouse<n>=<seconds>  hold mouse button n (1 left: break, 3 right: use/place)
  look=<dx>,<dy>      move the mouse by pixels (turns the camera; +dy looks down)
  click=<x>,<y>       left-click at a screen pixel (menus; at 1280x720 the GUI scale is 3)
  rclick=<x>,<y>      right-click at a screen pixel
  move=<x>,<y>        put the pointer on a screen pixel (hover tooltips)
  drag=<x1>,<y1>,<x2>,<y2>  press at 1, move to 2 in steps, release (scroll bars)
  mouse4=<s> / mouse5=<s>   scroll wheel up / down (one notch per hold)
  shot=<png>         screenshot the display now
  cmd=<command>       a BDS console command inside a pool job ($BDS_DIR set); `+` stands for a space
  down=<key> / up=<key>  press or release a key without holding it for a time (sneak across other steps)
  wait=<seconds>      sleep
Example: `:97 w=3 look=0,300 mouse1=1.5`.
"""

import os
import subprocess
import sys
import time

from Xlib import X, XK, display
from Xlib.ext import xtest


def hold(d: display.Display, press: int, release: int, detail: int, seconds: float) -> None:
    xtest.fake_input(d, press, detail)
    d.sync()
    time.sleep(seconds)
    xtest.fake_input(d, release, detail)
    d.sync()


def combo(d: display.Display, codes: list[int], seconds: float) -> None:
    for code in codes:
        xtest.fake_input(d, X.KeyPress, code)
    d.sync()
    time.sleep(seconds)
    for code in reversed(codes):
        xtest.fake_input(d, X.KeyRelease, code)
    d.sync()


def main() -> None:
    d = display.Display(sys.argv[1])
    for step in sys.argv[2:]:
        name, value = step.split("=", 1)
        if name == "wait":
            time.sleep(float(value))
        elif name == "cmd":
            with open(os.path.join(os.environ["BDS_DIR"], "console"), "w") as console:
                console.write(value.replace("+", " ") + "\n")
            time.sleep(0.4)  # BDS reads one console line per poll; back-to-back writes get lost
        elif name == "look":
            # in small steps: the client reads motion per frame and recentres a grabbed pointer
            dx, dy = (int(v) for v in value.split(","))
            for _ in range(10):
                xtest.fake_input(d, X.MotionNotify, True, x=dx // 10, y=dy // 10)
                d.sync()
                time.sleep(0.05)
        elif name == "click":
            x, y = (int(v) for v in value.split(","))
            xtest.fake_input(d, X.MotionNotify, False, x=x, y=y)
            d.sync()
            time.sleep(0.1)
            hold(d, X.ButtonPress, X.ButtonRelease, 1, 0.1)
        elif name == "move":
            x, y = (int(v) for v in value.split(","))
            xtest.fake_input(d, X.MotionNotify, False, x=x, y=y)
            d.sync()
            time.sleep(0.3)
        elif name == "rclick":
            x, y = (int(v) for v in value.split(","))
            xtest.fake_input(d, X.MotionNotify, False, x=x, y=y)
            d.sync()
            time.sleep(0.1)
            hold(d, X.ButtonPress, X.ButtonRelease, 3, 0.1)
        elif name == "drag":
            x1, y1, x2, y2 = (int(v) for v in value.split(","))
            xtest.fake_input(d, X.MotionNotify, False, x=x1, y=y1)
            d.sync()
            time.sleep(0.2)
            xtest.fake_input(d, X.ButtonPress, 1)
            d.sync()
            for i in range(1, 11):
                xtest.fake_input(d, X.MotionNotify, False, x=x1 + (x2 - x1) * i // 10, y=y1 + (y2 - y1) * i // 10)
                d.sync()
                time.sleep(0.05)
            xtest.fake_input(d, X.ButtonRelease, 1)
            d.sync()
        elif name == "shot":
            screen = d.screen()
            size = f"{screen.width_in_pixels}x{screen.height_in_pixels}"
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "x11grab", "-video_size", size, "-i", sys.argv[1],
                            "-frames:v", "1", value], check=True)
        elif name in ("down", "up"):
            code = d.keysym_to_keycode(XK.string_to_keysym(value))
            xtest.fake_input(d, X.KeyPress if name == "down" else X.KeyRelease, code)
            d.sync()
        elif name.startswith("mouse"):
            hold(d, X.ButtonPress, X.ButtonRelease, int(name[5:]), float(value))
        else:
            combo(d, [d.keysym_to_keycode(XK.string_to_keysym(k)) for k in name.split("+")], float(value))
        print(step, flush=True)


if __name__ == "__main__":
    main()
