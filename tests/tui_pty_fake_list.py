#!/usr/bin/env python3
"""A stand-in TUI list for testing tests/tui_pty.py `seek` (not Magvault code).

It draws a list of drives with ▶ on the selected row, like the Prepare popup, and is
deliberately awkward in the ways a slow machine is:
- the selection starts on a "system" loop device, not on the first row;
- after each Down / Up it first sends one more frame with the OLD selection (a redraw that
  was already on its way), and the frame with the new selection only 0.4 s later;
- device names are prefixes of each other (/dev/loop6, /dev/loop60).
A bot that presses Down again as soon as any frame arrives overshoots (seen on real hardware,
2026-12-02: /dev/loop6 asked for, /dev/loop7 picked). Enter prints PICKED <row> and exits.
"""
import os
import sys
import termios
import time
import tty

ROWS = [
    "/dev/loop0   system  squashfs",
    "/dev/loop1   system  squashfs",
    "/dev/loop2   system  squashfs",
    "/dev/loop60  USB drive · 32 MiB",
    "/dev/loop6   USB drive · 64 MiB",
    "/dev/loop7   USB drive · 96 MiB",
]
DELAY = 0.4


def frame(sel, note=""):
    out = "\x1b[H\x1b[2J  Prepare: pick a drive\r\n\r\n"
    for i, r in enumerate(ROWS):
        out += ("  ▶ " if i == sel else "    ") + r + "\r\n"
    out += "\r\n  " + note + "\r\n"
    os.write(1, out.encode())


def main():
    fd = 0
    old = termios.tcgetattr(fd)
    tty.setraw(fd)
    sel = 1
    try:
        frame(sel)
        buf = b""
        while True:
            buf += os.read(fd, 64)
            while buf:
                if buf.startswith(b"\x1b[B") or buf.startswith(b"\x1b[A"):
                    down = buf.startswith(b"\x1b[B")
                    buf = buf[3:]
                    frame(sel)  # the redraw already on its way: old selection
                    time.sleep(DELAY)
                    sel = min(sel + 1, len(ROWS) - 1) if down else max(sel - 1, 0)
                    frame(sel)
                elif buf.startswith(b"\r"):
                    buf = buf[1:]
                    frame(sel, "PICKED " + ROWS[sel])
                    time.sleep(0.3)
                    return 0
                elif buf.startswith(b"\x1b") and len(buf) < 3:
                    break  # the rest of the key is still coming
                else:
                    buf = buf[1:]
    finally:
        termios.tcsetattr(fd, termios.TCSADRAIN, old)


if __name__ == "__main__":
    sys.exit(main())
