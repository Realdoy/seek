"""Makes Seek's site art: flat, grainy landscape pieces in a warm palette,
each with the Seek arrow somewhere in it. Run: python tools/make_art.py
Writes site/art/*.svg. Deterministic (fixed seeds)."""
import math, random, os

OUT = os.path.join(os.path.dirname(__file__), "..", "site", "art")
W, H = 1200, 900
ARROW = "M-56 22 L-48 6 C-41 -8 -31 -14 -24 -17 L46 -45 C51 -47 54 -43 52 -39 L19 56 C18 58 16 58 15 56 L0 18 C-3 10 -8 7 -16 10 Z"

def grain(op=.15):
    return f'''<filter id="g" x="0" y="0" width="100%" height="100%"><feTurbulence type="fractalNoise" baseFrequency=".85" numOctaves="2" seed="3" stitchTiles="stitch"/>
<feColorMatrix values="0 0 0 0 .1  0 0 0 0 .08  0 0 0 0 .06  0 0 0 {op*3:.2f} -{op:.2f}"/></filter>'''

def ridge(rng, base, amp, n=7, jitter=.5):
    xs = [i * W / (n - 1) for i in range(n)]
    ys = [base + amp * (rng.random() - .5) * 2 for _ in xs]
    d = f"M-20 {H+20} L-20 {ys[0]:.0f}"
    for i in range(1, n):
        x0, y0, x1, y1 = xs[i-1], ys[i-1], xs[i], ys[i]
        cx = (x1 - x0) * (.35 + jitter * rng.random() * .3)
        d += f" C{x0+cx:.0f} {y0:.0f} {x1-cx:.0f} {y1:.0f} {x1:.0f} {y1:.0f}"
    return d + f" L{W+20} {ys[-1]:.0f} L{W+20} {H+20} Z"

def strokes(rng, x0, x1, y0, y1, n, color, w=2, lean=0):
    out = []
    for _ in range(n):
        x = rng.uniform(x0, x1); y = rng.uniform(y0, y1); h = rng.uniform(18, 46)
        out.append(f'<path d="M{x:.0f} {y:.0f} q{lean+rng.uniform(-6,6):.0f} {-h/2:.0f} {lean*1.6+rng.uniform(-10,10):.0f} {-h:.0f}" stroke="{color}" stroke-width="{w}" fill="none" stroke-linecap="round"/>')
    return "".join(out)

def svg(name, body, bg):
    s = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" preserveAspectRatio="xMidYMid slice"><defs>{grain()}</defs>
<rect width="{W}" height="{H}" fill="{bg}"/>{body}<rect width="{W}" height="{H}" filter="url(#g)"/></svg>'''
    open(os.path.join(OUT, name + ".svg"), "w").write(s)

def arrow(x, y, s, color, rot=0):
    return f'<path d="{ARROW}" transform="translate({x} {y}) rotate({rot}) scale({s})" fill="{color}"/>'

# 1 dawn: hero. cream sky, big sun, layered hills
r = random.Random(1)
body = '<circle cx="840" cy="330" r="150" fill="#eeb989"/>'
for i, (c, base, amp) in enumerate([("#d8c7a8", 470, 50), ("#b9b28f", 560, 55), ("#8f9a78", 650, 45), ("#5e6e57", 750, 40), ("#2f3b33", 850, 30)]):
    body += f'<path d="{ridge(r, base, amp)}" fill="{c}"/>'
body += strokes(r, 0, W, 760, 900, 140, "#46564a", 2.2, 4)
body += arrow(330, 230, .9, "#2f3b33", -6) + arrow(410, 285, .45, "#2f3b33", -2)
svg("dawn", body, "#f3ead9")

# 2 sea: horizon bands, waves, arrow as a sail
r = random.Random(2)
body = '<circle cx="300" cy="300" r="110" fill="#f1d7b0"/>'
body += f'<rect y="440" width="{W}" height="{H}" fill="#7d9aa6"/>'
for i in range(9):
    y = 470 + i * 50
    body += f'<path d="{ridge(r, y, 10, 12)}" fill="{["#6f8e9b","#5f7f8d","#53727f","#456472","#385664","#2e4a57","#263f4b","#203640","#1b2e37"][i]}"/>'
body += arrow(760, 400, 1.1, "#f3ead9", 8)
body += f'<path d="M700 470 h140" stroke="#2b2b2b" stroke-width="6" stroke-linecap="round"/>'
svg("sea", body, "#dfe4dc")

# 3 field: ochre field with grass lines
r = random.Random(3)
body = f'<path d="{ridge(r, 380, 30)}" fill="#cdb67e"/><path d="{ridge(r, 470, 25)}" fill="#c59e55"/><path d="{ridge(r, 580, 20)}" fill="#a97f3d"/>'
body += strokes(r, 0, W, 520, 900, 420, "#7a5a2a", 2, 6)
body += '<circle cx="980" cy="200" r="70" fill="#f6efe0"/>'
body += arrow(260, 200, .6, "#3a2f22", -10)
svg("field", body, "#ead9b7")

# 4 night: navy, stars, moon, dark hills
r = random.Random(4)
body = '<circle cx="880" cy="230" r="90" fill="#f2e6c9"/><circle cx="912" cy="210" r="84" fill="#1e2a3a"/>'
for _ in range(90):
    body += f'<circle cx="{r.uniform(0,W):.0f}" cy="{r.uniform(0,520):.0f}" r="{r.choice([1,1,1.4,2]):.1f}" fill="#f2e6c9" opacity="{r.uniform(.4,1):.2f}"/>'
body += f'<path d="{ridge(r, 600, 60)}" fill="#2b394b"/><path d="{ridge(r, 700, 50)}" fill="#223042"/><path d="{ridge(r, 800, 30)}" fill="#18222f"/>'
body += arrow(400, 330, .7, "#f2e6c9", -12)
svg("night", body, "#1e2a3a")

# 5 dunes: terracotta
r = random.Random(5)
body = '<circle cx="600" cy="300" r="130" fill="#f4dcc4"/>'
for c, base, amp in [("#e3a07c", 500, 70), ("#d4855e", 600, 60), ("#bf6c47", 700, 50), ("#9c5235", 820, 30)]:
    body += f'<path d="{ridge(r, base, amp, 5, .9)}" fill="{c}"/>'
for i in range(14):
    y = 640 + i * 18
    body += f'<path d="M{r.uniform(0,600):.0f} {y} q200 {-r.uniform(10,30):.0f} 400 0" stroke="#8a4529" stroke-width="1.6" fill="none" opacity=".5"/>'
body += arrow(880, 250, .55, "#7a3a22", 4)
svg("dunes", body, "#f1d9c3")

# 6 forest: sage, round trees
r = random.Random(6)
body = f'<path d="{ridge(r, 520, 40)}" fill="#b8c4a8"/>'
for layer, (c, y0, size) in enumerate([("#8fa17f", 560, 70), ("#6c825f", 640, 80), ("#4c6145", 740, 95)]):
    x = -40
    while x < W + 60:
        s = size * r.uniform(.7, 1.15)
        body += f'<ellipse cx="{x:.0f}" cy="{y0 - s*.6:.0f}" rx="{s*.55:.0f}" ry="{s:.0f}" fill="{c}"/><rect x="{x-3:.0f}" y="{y0-10:.0f}" width="6" height="40" fill="#3a3027"/>'
        x += s * r.uniform(.8, 1.2)
    body += f'<rect y="{y0+20}" width="{W}" height="{H}" fill="{c}"/>'
body += '<circle cx="250" cy="220" r="80" fill="#f2e3c6"/>' + arrow(800, 260, .6, "#3d4a36", -8)
svg("forest", body, "#e2e5d4")

# 7 rose: soft pink mountains (for "make it yours")
r = random.Random(7)
body = '<circle cx="320" cy="260" r="120" fill="#fbe9de"/>'
for c, base, amp in [("#e7b9ae", 460, 90), ("#d69a90", 560, 80), ("#b97b74", 670, 60), ("#8e5a58", 790, 40)]:
    body += f'<path d="{ridge(r, base, amp, 6, .2)}" fill="{c}"/>'
body += arrow(900, 220, .6, "#6d3f3e", -4)
svg("rose", body, "#f5dcd2")
print("ok", sorted(os.listdir(OUT)))
