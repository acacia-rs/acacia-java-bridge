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
  cmdv=<regex>@@<command>[@@<check>]  the same, sent again until the BDS log shows <regex> (setblock: `placed`; a command that
                      prints nothing is followed by a <check> that does: `Found@@execute...summon...@@testfor+@e[type=villager]`)
  down=<key> / up=<key>  press or release a key without holding it for a time (sneak across other steps)
  wait=<seconds>      sleep
  waitgrey=<s> / waitbright=<s>  poll until a container screen's grey panel / a lit world shows (at most <s>)
  snap=0 / waitdiff=<s>,<fraction>  remember the window, then poll until more than <fraction> of it changed (at most <s>)
  open=<s>            right-click and waitgrey; repeats the click up to twice when no screen came
Example: `:97 w=3 look=0,300 mouse1=1.5`.
"""

import os
import re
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


WINDOW = (213, 120, 854, 480)  # the game window at 1280x720: x, y, width, height
GREY = (198, 198, 198)  # a container screen's panel


def pixels(d: display.Display, box=WINDOW, stride: int = 5):
    """Sampled (r, g, b) pixels of a screen box, straight from the root window."""
    x, y, w, h = box
    raw = d.screen().root.get_image(x, y, w, h, X.ZPixmap, 0xFFFFFFFF).data
    return list(zip(raw[2::4 * stride], raw[1::4 * stride], raw[0::4 * stride]))


def fraction(d: display.Display, test) -> float:
    px = pixels(d)
    return sum(1 for p in px if test(p)) / len(px)


def panel_open(d: display.Display) -> bool:
    return fraction(d, lambda p: all(abs(a - b) <= 6 for a, b in zip(p, GREY))) > 0.05


def world_lit(d: display.Display) -> bool:
    return fraction(d, lambda p: max(p) > 40) > 0.9


def wait_until(d: display.Display, ready, seconds: float) -> bool:
    """Poll a screen condition every 0.3 s; False on timeout (the step's verdict then fails on its own)."""
    end = time.time() + seconds
    while time.time() < end:
        if ready(d):
            return True
        time.sleep(0.3)
    print(f"timeout after {seconds}s", flush=True)
    return False


def console_line(command: str) -> None:
    with open(os.path.join(os.environ["BDS_DIR"], "console"), "w") as console:
        console.write(command.replace("+", " ") + "\n")
    time.sleep(0.4)  # BDS reads one console line per poll; back-to-back writes get lost


def verified_command(pattern: str, command: str, check: str = "") -> None:
    """A console command repeated (up to 4 times) until BDS's log shows <pattern> after it (after the optional <check>
    command, for ones that print nothing themselves): a slow BDS drops lines."""
    log = os.path.join(os.environ["BDS_DIR"], "bds.log")
    for _ in range(4):
        start = os.path.getsize(log)
        console_line(command)
        if check:
            console_line(check)
        end = time.time() + 10
        while time.time() < end:
            with open(log, "rb") as f:
                f.seek(start)
                seen = re.search(pattern + ".*", f.read().decode(errors="replace"))
            if seen:
                print(f"BDS said: {seen.group(0)}", flush=True)
                return
            time.sleep(0.3)
        print(f"no '{pattern}' in the BDS log, sending again", flush=True)


SNAP: list = []


def changed_since_snap(d: display.Display) -> float:
    now = pixels(d)
    return sum(1 for a, b in zip(SNAP[0], now) if max(abs(x - y) for x, y in zip(a, b)) > 24) / len(now)


def open_screen(d: display.Display, seconds: float) -> None:
    """Right-click, then wait for a container screen; a click the loaded client dropped is repeated (up to twice)."""
    for _ in range(3):
        hold(d, X.ButtonPress, X.ButtonRelease, 3, 0.2)
        if wait_until(d, panel_open, seconds):
            return


def main() -> None:
    d = display.Display(sys.argv[1])
    for step in sys.argv[2:]:
        name, value = step.split("=", 1)
        if name == "wait":
            time.sleep(float(value))
        elif name == "waitgrey":
            wait_until(d, panel_open, float(value))
        elif name == "waitbright":
            wait_until(d, world_lit, float(value))
        elif name == "snap":
            SNAP[:] = [pixels(d)]
        elif name == "waitdiff":
            seconds, fraction_wanted = (float(v) for v in value.split(","))
            wait_until(d, lambda dd: changed_since_snap(dd) > fraction_wanted, seconds)
        elif name == "open":
            open_screen(d, float(value))
        elif name == "cmd":
            console_line(value)
        elif name == "cmdv":
            verified_command(*value.split("@@"))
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
