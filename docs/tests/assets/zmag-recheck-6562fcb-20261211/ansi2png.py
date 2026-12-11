#!/usr/bin/env python3
# ansi2png.py in.ansi out.png : render a tmux capture-pane -e capture (SGR colours) to PNG
import re, sys
from PIL import Image, ImageDraw, ImageFont
src, dst = sys.argv[1], sys.argv[2]
lines = open(src, encoding='utf-8', errors='replace').read().rstrip('\n').split('\n')
fs = 16
font = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf', fs)
bold = ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf', fs)
cw = font.getlength('M'); lh = fs + 4
base = [(0,0,0),(205,49,49),(220,170,40),(229,229,16),(36,114,200),(188,63,188),(17,168,205),(229,229,229),
        (118,118,118),(241,76,76),(35,209,139),(245,245,67),(59,142,234),(214,112,214),(41,184,219),(255,255,255)]
base[2] = (60,190,80); base[3] = (230,170,30)   # green, amber as a terminal theme shows them
def c256(n):
    if n < 16: return base[n]
    if n < 232:
        n -= 16; v = [0,95,135,175,215,255]; return (v[n//36], v[(n//6)%6], v[n%6])
    g = 8 + (n-232)*10; return (g,g,g)
FG, BG = (210,210,210), (12,12,12)
tok = re.compile(r'\x1b\[([0-9;]*)m')
cols = 0; parsed = []
for l in lines:
    st = {'fg':None,'bg':None,'b':False,'r':False}; cells = []; pos = 0
    for m in tok.finditer(l):
        for ch in l[pos:m.start()]: cells.append((ch, dict(st)))
        pos = m.end(); ps = [int(x) if x else 0 for x in m.group(1).split(';')] or [0]; i = 0
        while i < len(ps):
            p = ps[i]
            if p == 0: st = {'fg':None,'bg':None,'b':False,'r':False}
            elif p == 1: st['b'] = True
            elif p == 22: st['b'] = False
            elif p == 7: st['r'] = True
            elif p == 27: st['r'] = False
            elif p == 39: st['fg'] = None
            elif p == 49: st['bg'] = None
            elif 30 <= p <= 37: st['fg'] = base[p-30]
            elif 90 <= p <= 97: st['fg'] = base[p-90+8]
            elif 40 <= p <= 47: st['bg'] = base[p-40]
            elif p in (38, 48) and i+2 < len(ps) and ps[i+1] == 5:
                st['fg' if p == 38 else 'bg'] = c256(ps[i+2]); i += 2
            i += 1
    for ch in l[pos:]: cells.append((ch, dict(st)))
    parsed.append(cells); cols = max(cols, len(cells))
W = int(cw*(cols+2)); H = lh*len(parsed)+20
im = Image.new('RGB', (W, H), BG); d = ImageDraw.Draw(im)
for y, cells in enumerate(parsed):
    for x, (ch, s) in enumerate(cells):
        fg = s['fg'] or FG; bg = s['bg']
        if s['r']: fg, bg = (bg or BG), (s['fg'] or FG)
        px, py = cw*(x+1), 10+y*lh
        if bg: d.rectangle([px, py, px+cw, py+lh], fill=bg)
        if ch != ' ': d.text((px, py), ch, font=bold if s['b'] else font, fill=fg)
im.save(dst); print(dst, im.size)
