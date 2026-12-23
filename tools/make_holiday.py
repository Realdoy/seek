# Draws the holiday pictures in ui/holiday/ (python3 tools/make_holiday.py).
# Everything that repeats is one small tile, so it costs next to nothing to show.
import math
import os
import random

OUT = os.path.join(os.path.dirname(__file__), "..", "ui", "holiday")


def save(name, w, h, body):
    with open(os.path.join(OUT, name + ".svg"), "w", newline="\n") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>\n')


def n(v):
    return f"{v:.1f}".rstrip("0").rstrip(".")


# ---- a string of lights: the wire with its bulbs, and the glow of every other bulb (a, b)
def lights(name, wire, colours):
    w, h, swag = 120, 20, 60
    bulbs = []
    for s in range(2):
        for t in (1 / 6, 1 / 2, 5 / 6):
            bulbs.append((s * swag + swag * t, 2 + 4 * 6 * t * (1 - t)))  # on the curve below
    body = f'<path d="M0 2Q30 14 60 2Q90 14 120 2" fill="none" stroke="{wire}" stroke-width="1.2"/>'
    glow = ["", ""]
    defs = ["", ""]
    for i, (x, y) in enumerate(bulbs):
        c = colours[i % len(colours)]
        body += f'<rect x="{n(x-1.3)}" y="{n(y-.6)}" width="2.6" height="2.4" rx=".6" fill="{wire}"/>'
        body += f'<path d="M{n(x-2.2)} {n(y+3)}a2.2 2.2 0 0 1 4.4 0q0 2.600-2.200 5q-2.200-2.400-2.200-5z" fill="{c}"/>'
        k = i % 2
        defs[k] += f'<radialGradient id="g{i}"><stop offset="0" stop-color="{c}" stop-opacity=".75"/><stop offset=".4" stop-color="{c}" stop-opacity=".28"/><stop offset="1" stop-color="{c}" stop-opacity="0"/></radialGradient>'
        glow[k] += f'<circle cx="{n(x)}" cy="{n(y+4)}" r="8" fill="url(#g{i})"/><ellipse cx="{n(x-.5)}" cy="{n(y+3.4)}" rx=".9" ry="1.500" fill="#fff" opacity=".9"/>'
    save(name, w, h, body)
    for k, tag in enumerate("ab"):
        save(f"{name}-{tag}", w, h, f"<defs>{defs[k]}</defs>{glow[k]}")


# ---- a fir garland with baubles, a bow where it's held up
def garland():
    rnd = random.Random(4)
    w, h = 260, 64
    greens = ["#1f6b45", "#2b8256", "#17553a", "#379466"]
    strokes = {g: "" for g in greens}
    curve = lambda t: (w * t, 5 + 4 * 32 * t * (1 - t))
    for i in range(330):
        t = i / 329
        x, y = curve(t)
        slope = math.atan2(4 * 32 * (1 - 2 * t), w)
        side = 1 if i % 2 else -1
        a = slope + side * rnd.uniform(.5, 1.25)
        length = rnd.uniform(7, 12.5)
        strokes[rnd.choice(greens)] += f"M{n(x)} {n(y)}l{n(math.cos(a)*length)} {n(math.sin(a)*length)}"
    body = "".join(f'<path d="{d}" stroke="{g}" stroke-width="1.700" stroke-linecap="round" fill="none"/>' for g, d in strokes.items())
    baubles = [(.2, "#d63b45"), (.36, "#f0c04a"), (.52, "#d63b45"), (.68, "#e9eef5"), (.83, "#f0c04a")]
    for t, c in baubles:
        x, y = curve(t)
        body += f'<rect x="{n(x-1.5)}" y="{n(y+3)}" width="3" height="3" fill="#caa24a"/><circle cx="{n(x)}" cy="{n(y+11)}" r="6" fill="{c}"/><circle cx="{n(x)}" cy="{n(y+11)}" r="6" fill="url(#s)"/><ellipse cx="{n(x-2)}" cy="{n(y+8.7)}" rx="1.600" ry="1.100" fill="#fff" opacity=".85"/>'
    for x in (0, w):
        body += (f'<g transform="translate({x} 7)"><path d="M-2 3l-7 20 5-2 3 5 4-22zM2 3l7 20-5-2-3 5-4-22z" fill="#b3242f"/>'
                 '<path d="M0 0C-6-10-19-9-18 0s12 9 18 0C6-10 19-9 18 0S6 9 0 0z" fill="#d63b45"/><circle r="4" fill="#b3242f"/></g>')
    save("garland", w, h, '<defs><radialGradient id="s" cx=".35" cy=".3" r=".8"><stop offset=".5" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity=".28"/></radialGradient></defs>' + body)
    for tag, spots in (("a", (.12, .28, .44, .6, .76, .92)), ("b", (.06, .28 - .08 + .04, .4, .56, .72, .88))):
        g = '<defs><radialGradient id="w"><stop offset="0" stop-color="#fff3c4"/><stop offset=".25" stop-color="#ffd76a" stop-opacity=".7"/><stop offset="1" stop-color="#ffc83d" stop-opacity="0"/></radialGradient></defs>'
        for i, t in enumerate(spots):
            x, y = curve(t)
            g += f'<circle cx="{n(x)}" cy="{n(y + (-4 if i % 2 else 5))}" r="6.500" fill="url(#w)"/>'
        save(f"garland-{tag}", w, h, g)


# ---- pine trees along the ground (one colour: holiday.css paints it)
def forest(name, w, h, count, low, high, seed):
    rnd = random.Random(seed)
    d = f"M0 {h}V{h-10}H{w}V{h}z"
    for i in range(count):
        x = (i + rnd.uniform(.2, .8)) * w / count
        tall = rnd.uniform(low, high)
        for dx in (-w, 0, w):  # the ones over the tile's edge show on both sides
            cx = x + dx
            if cx < -60 or cx > w + 60:
                continue
            tiers, base = 5, h - 6
            half = tall * .24
            left, right = [], []
            for k in range(tiers):
                top = base - tall + tall * .86 * k / tiers
                bottom = base - tall + tall * .86 * (k + 1.25) / tiers
                out = half * (k + 1.1) / tiers
                inn = out * .5
                right += [(cx + out, bottom), (cx + inn, bottom - tall * .035)]
                left += [(cx - out, bottom), (cx - inn, bottom - tall * .035)]
            pts = [(cx, base - tall)] + right + [(cx + 2, base), (cx - 2, base)] + left[::-1]
            fixed = []
            # left side runs bottom to top: inner notch first, then the tip
            for p in pts:
                fixed.append(f"{n(p[0])} {n(p[1])}")
            d += "M" + "L".join(fixed) + "z"
    save(name, w, h, f'<path d="{d}"/>')


# ---- a town at night: houses, a cathedral with three spires, a big arched bridge
def town():
    rnd = random.Random(11)
    w, h = 1100, 170
    back, front, lit = "", "", ""
    x = 0
    while x < w:
        bw = rnd.randint(28, 60)
        bh = rnd.randint(52, 104)
        back += f"M{x} {h}V{h-bh}h{min(bw, w-x)}V{h}z"
        x += bw
    x = 0
    while x < w:
        if 330 <= x < 480:  # the cathedral
            front += f"M340 {h}V{h-70}H470V{h}z"
            for cx, t in ((356, 138), (405, 122), (454, 138)):
                front += f"M{cx-9} {h-66}V{h-92}L{cx} {h-t}L{cx+9} {h-92}V{h-66}z"
            for cx in (372, 388, 405, 422, 438):
                lit += f'<path d="M{cx-3} {h-28}v-14a3 4 0 0 1 6 0v14z" opacity=".9"/>'
            x = 480
            continue
        if 690 <= x < 950:  # the bridge
            front += f"M690 {h}V{h-54}H950V{h}h-12a40 40 0 0 0-1-6C930 {h-40} 890 {h-46} 820 {h-46}S710 {h-40} 703 {h-6}a40 40 0 0 0-1 6z"
            for cx in range(700, 950, 24):
                front += f"M{cx} {h-54}v-9h1.500v9z"
                lit += f'<circle cx="{cx+.8}" cy="{h-64}" r="1.700"/>'
            x = 950
            continue
        limit = 340 if x < 340 else 690 if x < 690 else w
        bw = min(rnd.randint(34, 64), limit - x)
        if limit - x - bw < 24:
            bw = limit - x
        bh = rnd.randint(30, 74)
        roof = rnd.choice([0, 12, 16])
        front += f"M{x} {h}V{h-bh}" + (f"L{n(x+bw/2)} {h-bh-roof}L{x+bw} {h-bh}" if roof else f"H{x+bw}") + f"V{h}z"
        for wx in range(x + 7, x + bw - 9, 11):
            for wy in range(h - bh + 9, h - 12, 14):
                if rnd.random() < .42:
                    lit += f'<rect x="{wx}" y="{wy}" width="4.500" height="6" rx=".7" opacity="{rnd.choice([".95", ".7", ".5"])}"/>'
        x += bw
    save("town", w, h, f'<path d="{back}" fill="#1c2446"/><path d="{front}" fill="#0b1024"/><g fill="#ffcf6b">{lit}</g>')


def stars():
    rnd = random.Random(8)
    body = "".join(f'<circle cx="{n(rnd.uniform(3, 497))}" cy="{n(rnd.uniform(3, 347))}" r="{n(rnd.choice([.6, .7, .9, 1.3]))}" opacity="{rnd.choice([".9", ".6", ".4", ".3"])}"/>' for _ in range(70))
    save("stars", 500, 350, f'<g fill="#fff">{body}</g>')


# ---- snow lying on the address field
def snowcap():
    w = 220
    body = f'<path d="M3 9.500C6 4 16 3.500 26 4.500S46 1.500 62 2.500s28 1 44 .5 26-2 42-.5 26 .5 38 1.500 24 0 31 5.500c-4 2.500-8-.5-13 .5s-6 3.500-10 2-5-3-11-2.500-10 1.500-16 .5-9 3.500-13 2.500-5-3.500-14-3-14 1.500-22 .5-11 3-16 2-6-2.500-15-2-15 1-23 0-10 4-14 3-5-4-12-3.500-12 1-17 .5-6 2-10 0z" fill="#fff" stroke="#b9cbe4" stroke-opacity=".55" stroke-width=".8"/>'
    save("snowcap", w, 14, body)


os.makedirs(OUT, exist_ok=True)
lights("lights-christmas", "#3f7d5d", ["#ef4a53", "#ffc83d", "#3ecb7f", "#4aa3ff", "#ef4a53", "#ffc83d"])
lights("lights-newyear", "#a88a4c", ["#ffd76a", "#ffe9ad", "#ffc24a"])
garland()
forest("forest-far", 640, 120, 26, 46, 88, 3)
forest("forest-near", 760, 150, 17, 66, 132, 5)
town()
stars()
snowcap()
