# The built-in profile pictures: python tools/make_avatars.py writes ui/avatars/*.svg.
# Flat shapes on a 64x64 tile; the interface crops them to a circle.
import pathlib

OUT = pathlib.Path(__file__).resolve().parent.parent / "ui" / "avatars"

def tile(bg, body, to=None):
    fill, defs = bg, ""
    if to:
        defs = f'<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{bg}"/><stop offset="1" stop-color="{to}"/></linearGradient></defs>'
        fill = "url(#g)"
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{defs}<rect width="64" height="64" fill="{fill}"/>{body}</svg>\n'

def c(x, y, r, f, extra=""):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}"{extra}/>'

def e(x, y, rx, ry, f, extra=""):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{f}"{extra}/>'

def p(d, f, extra=""):
    return f'<path d="{d}" fill="{f}"{extra}/>'

def line(d, col, w=2, extra=""):
    return f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"{extra}/>'

def eyes(x, y, r=2.6, col="#2b2b33"):
    return "".join(c(q, y, r, col) + c(q + .8, y - .9, r * .32, "#fff") for q in (x, 64 - x))

ART = {
    # animals and nature
    "fox": tile("#ffd9b8",
        p("M12 12 29 22 14 34Z", "#e8732c") + p("M52 12 35 22 50 34Z", "#e8732c") + p("M16 18 24 23 17 29Z", "#5a2f1c") + p("M48 18 40 23 47 29Z", "#5a2f1c")
        + p("M32 18C47 18 54 32 54 38 46 40 40 52 32 54 24 52 18 40 10 38 10 32 17 18 32 18Z", "#f28a3c")
        + p("M10 38C20 36 26 42 32 46 38 42 44 36 54 38 46 40 40 52 32 54 24 52 18 40 10 38Z", "#fff7ee")
        + eyes(23, 35) + e(32, 47, 3.4, 2.6, "#2b2b33")),
    "cat": tile("#cfe0ff",
        p("M13 14 30 24 14 36Z", "#8a8fa3") + p("M51 14 34 24 50 36Z", "#8a8fa3") + p("M17 20 25 25 17 30Z", "#f4b6c2") + p("M47 20 39 25 47 30Z", "#f4b6c2")
        + e(32, 38, 21, 18, "#a3a8bb") + eyes(23, 36, 3) + p("M29 43h6l-3 3.5Z", "#e58a9d")
        + line("M32 46.5q-3 3-6 1M32 46.5q3 3 6 1", "#4a4d5e", 1.4) + line("M7 40l10 2M8 48l9-2M57 40l-10 2M56 48l-9-2", "#fff", 1.4)),
    "owl": tile("#2f3a68",
        c(50, 12, 4, "#ffe9a3") + p("M14 18 24 22 18 30Z", "#a8724a") + p("M50 18 40 22 46 30Z", "#a8724a")
        + e(32, 40, 20, 22, "#b98157") + e(32, 50, 12, 12, "#f3d9b5") + c(23, 33, 10, "#fdf3e1") + c(41, 33, 10, "#fdf3e1") + eyes(23, 33, 4.6)
        + p("M28 39h8l-4 7Z", "#f2a13b") + line("M26 52l3 3 3-3 3 3 3-3", "#b98157", 1.6)),
    "panda": tile("#c9ecd8",
        c(16, 19, 8.5, "#2b2b33") + c(48, 19, 8.5, "#2b2b33") + c(32, 37, 21, "#fff")
        + e(22.5, 35, 6, 7.5, "#2b2b33", ' transform="rotate(35 22.5 35)"') + e(41.5, 35, 6, 7.5, "#2b2b33", ' transform="rotate(-35 41.5 35)"')
        + c(23.5, 34.5, 2.6, "#fff") + c(40.5, 34.5, 2.6, "#fff") + c(24, 35, 1.4, "#2b2b33") + c(40, 35, 1.4, "#2b2b33")
        + e(32, 45, 3.6, 2.6, "#2b2b33") + line("M32 47.6v2.4m-4 0q4 3 8 0", "#2b2b33", 1.4)),
    "frog": tile("#ffe9a8",
        c(20, 24, 10, "#5cbf63") + c(44, 24, 10, "#5cbf63") + e(32, 40, 23, 18, "#6fd076") + c(20, 23, 6, "#fff") + c(44, 23, 6, "#fff")
        + c(20, 24, 3, "#2b2b33") + c(44, 24, 3, "#2b2b33") + line("M19 43q13 10 26 0", "#2f6b37", 2.2)
        + e(15, 42, 3.5, 2.2, "#f59fa8") + e(49, 42, 3.5, 2.2, "#f59fa8")),
    "penguin": tile("#bfe6f5",
        p("M0 54q32-10 64 0v10H0Z", "#fff") + e(32, 36, 20, 24, "#2e3447") + p("M32 24c4-6 14-4 13 5-.5 6-2 8-2 14 0 8-5 14-11 14s-11-6-11-14c0-6-1.500-8-2-14-1-9 9-11 13-5Z", "#fff")
        + eyes(25.5, 31) + p("M27 37h10l-5 6Z", "#f7a531") + e(25, 58, 6, 3, "#f7a531") + e(39, 58, 6, 3, "#f7a531")),
    "whale": tile("#e4f2ff",
        line("M40 20c0-6-5-7-6-4M40 20c0-6 6-7 7-3M40 26v-6", "#6fb2f0", 2)
        + p("M8 38c0-10 12-15 24-12 10 2 14 8 18 7 3-1 3-7 8-8 0 4-1 6-3 8 3 0 5 2 6 4-4 1-7 1-9 0-2 12-12 19-24 19S8 50 8 38Z", "#3f7fd6")
        + p("M9 43c4 8 12 13 20 13 9 0 16-4 20-10-12 4-27 3-40-3Z", "#cfe4ff") + c(19, 37, 2.6, "#1d2740") + c(19.8, 36.2, .8, "#fff")
        + p("M0 58q8-4 16 0t16 0 16 0 16 0v6H0Z", "#9ccdf7")),
    "bunny": tile("#f6d5f0",
        e(23, 18, 6, 15, "#fff", ' transform="rotate(-10 23 18)"') + e(41, 18, 6, 15, "#fff", ' transform="rotate(10 41 18)"')
        + e(23, 18, 2.6, 10, "#f4a9c0", ' transform="rotate(-10 23 18)"') + e(41, 18, 2.6, 10, "#f4a9c0", ' transform="rotate(10 41 18)"')
        + c(32, 42, 19, "#fff") + eyes(24, 39) + p("M29 46h6l-3 3Z", "#e8798f") + line("M32 49q-2 3-5 2M32 49q2 3 5 2", "#8a6a78", 1.3)
        + e(19, 47, 3.5, 2.2, "#ffd0dc") + e(45, 47, 3.5, 2.2, "#ffd0dc")),
    "mountain": tile("#ffb88c",
        c(46, 20, 7, "#fff3c4") + p("M-4 56 22 24 46 56Z", "#5b5f8f") + p("M22 24 30 34l-5-2-3 4-3-4-5 2Z", "#fff")
        + p("M24 58 44 32 68 58Z", "#3f426b") + p("M44 32l6.500 7-4-1.500-2.500 3-2.500-3-4 1.500Z", "#fff") + p("M0 52q20-6 32 1t32-1v12H0Z", "#2e5d53"), "#ff7a9a"),
    "moon": tile("#1d2350",
        p("M40 12a22 22 0 1 0 12 36A19 19 0 0 1 40 12Z", "#ffe9a3") + c(22, 34, 3, "#f5d97e") + c(29, 46, 2.2, "#f5d97e")
        + "".join(c(x, y, r, "#fff") for x, y, r in ((12, 12, 1.2), (50, 24, 1.6), (56, 10, 1), (48, 56, 1), (8, 50, 1.4))), "#44357a"),
    "leaf": tile("#e9f7d9",
        p("M50 10C22 10 10 28 14 50c24 4 40-10 36-40Z", "#4caf6d") + p("M50 10C44 34 32 46 14 50c24 4 40-10 36-40Z", "#3b9a5c")
        + line("M11 55c8-14 18-24 31-35M24 40l-1-10M31 33l9 1", "#e9f7d9", 1.8)),
    "flower": tile("#2f7d74",
        "".join(f'<ellipse cx="32" cy="17" rx="9" ry="13" fill="#ffd3e0" transform="rotate({a} 32 32)"/>' for a in range(0, 360, 60))
        + c(32, 32, 9, "#ffc53d") + c(29, 30, 1.3, "#c98a14") + c(35, 31, 1.3, "#c98a14") + c(32, 36, 1.3, "#c98a14")),
    # abstract
    "bloom": tile("#5b6cff", c(20, 22, 22, "#ff8fab", ' opacity=".85"') + c(46, 42, 24, "#ffd166", ' opacity=".8"') + c(22, 50, 16, "#6ee7d8", ' opacity=".75"'), "#8e4ec6"),
    "orbit": tile("#14162e",
        '<g fill="none" stroke="#8ea2ff" stroke-width="1.600"><ellipse cx="32" cy="32" rx="26" ry="11" transform="rotate(-25 32 32)"/><ellipse cx="32" cy="32" rx="26" ry="11" transform="rotate(35 32 32)" stroke="#ff9ac1"/></g>'
        + c(32, 32, 9, "#ffd166") + c(54, 22, 3, "#8ea2ff") + c(15, 20, 2.6, "#ff9ac1"), "#2a2350"),
    "waves": tile("#dff6ff", p("M0 24q16-12 32 0t32 0v40H0Z", "#8fd3f4") + p("M0 37q16-12 32 0t32 0v27H0Z", "#4ba3e3") + p("M0 50q16-12 32 0t32 0v14H0Z", "#2562c4")),
    "tiles": tile("#f4efe6", p("M0 0h32v32H0Z", "#e5484d") + p("M32 0a32 32 0 0 1 32 32H32Z", "#f7a531") + c(48, 48, 16, "#30a46c") + p("M0 64V32a32 32 0 0 1 32 32Z", "#3b6fe0")),
    "arcs": tile("#2b2140",
        "".join(line(f"M{32 - r} 52a{r} {r} 0 0 1 {2 * r} 0", col, 5.5) for r, col in ((28, "#ff6b6b"), (21, "#ffa94d"), (14, "#ffe066"), (7, "#8ce99a")))),
    "prism": tile("#101820", p("M32 10 56 52H8Z", "#4dd0e1") + p("M32 10 56 52 32 38Z", "#7c4dff") + p("M8 52 32 38 56 52Z", "#ff4081") + line("M32 10v28", "#fff", 1, ' opacity=".5"')),
    "dunes": tile("#ffd8a8", c(44, 18, 8, "#fff4e0") + p("M0 36q18-14 38 0t26-2v30H0Z", "#f4a261") + p("M0 48q22-14 40-2t24-4v22H0Z", "#e76f51") + p("M0 58q20-10 34-2t30-2v10H0Z", "#9c4a3c"), "#ffa8a8"),
    "rings": tile("#0f766e", "".join(f'<circle cx="24" cy="40" r="{r}" fill="none" stroke="#b7f5e6" stroke-width="3" opacity="{o}"/>' for r, o in ((7, 1), (16, .75), (25, .5), (34, .3), (43, .18))) + c(24, 40, 2.5, "#fff")),
    "blobs": tile("#ffe3ec", p("M10 20c8-12 26-10 28 2s-10 14-20 16S2 32 10 20Z", "#f06595") + p("M38 30c14-4 24 8 20 20s-20 14-28 6-6-22 8-26Z", "#845ef7", ' opacity=".9"') + c(48, 15, 7, "#ffa94d") + c(14, 50, 6, "#22b8cf")),
    "stripes": tile("#fff3bf", '<g transform="rotate(-35 32 32)">' + "".join(f'<rect x="-20" y="{y}" width="104" height="8" rx="4" fill="{col}"/>' for y, col in ((8, "#ff922b"), (20, "#f03e3e"), (32, "#ae3ec9"), (44, "#4263eb"))) + "</g>"),
    "sunrise": tile("#3b2f63", "".join(line(f"M32 44 {x} {y}", "#ffd8a8", 2.5) for x, y in ((6, 34), (13, 20), (25, 13), (39, 13), (51, 20), (58, 34))) + c(32, 44, 15, "#ffc078") + p("M0 44h64v20H0Z", "#2a214a") + line("M14 51h36M22 57h20", "#ffc078", 2), "#e8590c"),
    "confetti": tile("#f1f3f5", "".join(f'<rect x="{x}" y="{y}" width="9" height="4" rx="2" fill="{col}" transform="rotate({a} {x + 4} {y + 2})"/>' for x, y, a, col in (
        (10, 12, 30, "#f03e3e"), (30, 8, -40, "#4263eb"), (47, 14, 60, "#2f9e44"), (16, 28, -15, "#f59f00"), (36, 24, 25, "#ae3ec9"), (49, 32, -60, "#1098ad"),
        (8, 45, 70, "#4263eb"), (26, 40, -30, "#2f9e44"), (40, 46, 40, "#f03e3e"), (20, 53, 10, "#ae3ec9"), (44, 56, -20, "#f59f00"))) + c(28, 32, 3, "#1098ad") + c(54, 48, 2.5, "#f03e3e")),
}

if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    for name, svg in ART.items():
        (OUT / f"{name}.svg").write_text(svg, encoding="utf-8", newline="\n")
    print(len(ART), "avatars")
