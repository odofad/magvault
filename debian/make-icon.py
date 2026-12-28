#!/usr/bin/env python3
"""make-icon.py <rhino-fine.txt>: Magvault's icon as SVG, on standard output (PLAN.md D67).

The rhino of the splash is drawn in braille characters. Each of their dots becomes one dot
of the icon, so the icon and the splash are one drawing, and no picture is kept here."""
import sys

# The dots of a braille character, by the bit of its number: (column, row).
DOTS = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)]
SIDE, EDGE = 256, 20
GROUND, LINE = "#14171c", "#d6dae0"

rows = open(sys.argv[1], encoding="utf-8").read().splitlines()
dots = []
for y, row in enumerate(rows):
    for x, c in enumerate(row):
        bits = ord(c) - 0x2800
        if 0 < bits < 256:
            dots += [(x * 2 + dx, y * 4 + dy) for b, (dx, dy) in enumerate(DOTS) if bits >> b & 1]
if not dots:
    sys.exit(f"{sys.argv[1]} holds no drawing")
left, top = min(x for x, _ in dots), min(y for _, y in dots)
wide, high = max(x for x, _ in dots) - left + 1, max(y for _, y in dots) - top + 1
step = (SIDE - 2 * EDGE) / max(wide, high)
x0, y0 = (SIDE - wide * step) / 2, (SIDE - high * step) / 2
at = [(x0 + (x - left + 0.5) * step, y0 + (y - top + 0.5) * step) for x, y in sorted(dots)]
path = "".join(f"M{x:.1f} {y:.1f}h0" for x, y in at)
print(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIDE} {SIDE}">')
print(f'<rect width="{SIDE}" height="{SIDE}" rx="44" fill="{GROUND}"/>')
print(f'<path d="{path}" stroke="{LINE}" stroke-width="{step * 1.5:.2f}" stroke-linecap="round" fill="none"/>')
print("</svg>")
