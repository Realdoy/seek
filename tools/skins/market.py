#!/usr/bin/env python3
"""The skin marketplace on GitHub: checks a skin someone sent, puts it in skins/, takes it out.

    market.py index                    rebuild skins/index.json (and check every skin in it)
    market.py check  EVENT OUT         say in OUT (Markdown) if the skin in this issue is good
    market.py add    EVENT OUT         the same, and write it into skins/
    market.py remove EVENT OUT         take out the skin that came from this issue

EVENT is GitHub's event file. Everything in it is a stranger's text: it is only parsed, never run, and
only what skins/rules.json allows is kept. Pictures are decoded and saved again, so nothing hides in them.
Seek checks every skin once more itself (src-tauri/src/skins.rs).
"""
import io, json, math, re, shutil, sys, unicodedata, urllib.request
from pathlib import Path

SKINS = Path(__file__).resolve().parents[2] / "skins"
RULES = json.loads((SKINS / "rules.json").read_text("utf-8"))
PICTURE = re.compile(r"https://github\.com/user-attachments/assets/[0-9a-f-]{36}\b")
HEX = re.compile(r"#[0-9a-fA-F]{6}")
ID = re.compile(r"[a-z0-9][a-z0-9-]{0,39}")
MAX_DOWNLOAD = 15_000_000


class Bad(Exception):
    """Something to tell the person who sent it."""


def number(v, low, high):
    if isinstance(v, bool) or not isinstance(v, (int, float)) or not math.isfinite(v):
        return None
    v = min(max(v, low), high)
    return int(v) if v == int(v) else v


def arrangement(rule, v):
    """What was moved in Seek's edit mode: known parts and numbers only (skins.rs, Arrange)."""
    if not isinstance(v, dict):
        return None
    names = lambda l: list(dict.fromkeys(n for n in l if isinstance(n, str) and n in rule["parts"])) if isinstance(l, list) else []
    inside = lambda o, k: o[k] if isinstance(o.get(k), dict) else {}
    sizes = lambda o: {k: number(o[k], *r) for k, r in rule["size"].items() if k in o and number(o[k], *r) is not None}
    out = {}
    for name in rule["layouts"]:
        if not isinstance(v.get(name), dict):
            continue
        raw, col, size = v[name], [], {}
        for l in (raw["col"] if isinstance(raw.get("col"), list) else [])[:len(rule["parts"])]:
            if isinstance(l, dict) and names(l.get("i")):
                col.append({"i": names(l["i"]), "a": l["a"] if isinstance(l.get("a"), str) and l["a"] in rule["align"] else ""})
        for n in rule["parts"]:
            z = sizes(inside(inside(raw, "size"), n))
            if n == "address":
                z.pop("w", None)  # it always has room to say where you are
            if z:
                size[n] = z
        out[name] = {"col": col, "bar": names(raw.get("bar")), "size": size, "hide": [n for n in names(raw.get("hide")) if n not in rule["keep"]]}
    if isinstance(v.get("start"), dict):
        out["start"] = {}
        for n in rule["start"]:
            p = v["start"].get(n)
            if isinstance(p, dict):
                one = sizes(p)
                one.update({k: number(p[k], *rule["place"]) for k in ("x", "y") if k in p and number(p[k], *rule["place"]) is not None})
                one.update({k: p[k] for k in ("ax", "ay") if isinstance(p.get(k), str) and p[k] in rule["sides"]})
                out["start"][n] = one
    return out


def allowed(rule, v):
    """The value if the rules allow it, else None."""
    if "arrange" in rule:
        return arrangement(rule["arrange"], v)
    if rule.get("colour"):
        return v.lower() if isinstance(v, str) and HEX.fullmatch(v) else None
    if rule.get("switch"):
        return v if isinstance(v, bool) else None
    if "of" in rule:
        return v if isinstance(v, str) and v in rule["of"] else None
    if "names" in rule:
        return list(dict.fromkeys(n for n in v if isinstance(n, str) and n in rule["names"])) if isinstance(v, list) else None
    if not isinstance(v, bool) and v == rule.get("or", math.nan):
        return v
    return number(v, rule["from"], rule["to"])


def line(v, most):
    v = v if isinstance(v, str) else ""
    v = "".join(" " if c.isspace() else c for c in v)
    v = "".join(c for c in v if unicodedata.category(c) not in ("Cc", "Cf", "Cs", "Co", "Cn"))
    return " ".join(v.split())[:most].strip()


def slug(name):
    s = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:32].strip("-")
    return s or "skin"


def luminance(c):
    def part(i):
        v = int(c[i:i + 2], 16) / 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)


def contrast(a, b):
    x, y = sorted((luminance(a), luminance(b)), reverse=True)
    return (x + 0.05) / (y + 0.05)


def clean(raw):
    """(skin, what was left out). Raises Bad if there is no usable skin."""
    if not isinstance(raw, dict) or raw.get("format") != RULES["format"] or not isinstance(raw.get("look"), dict):
        raise Bad("This isn't a Seek skin. In Seek, use Settings › Appearance › Skins › Yours › ⋯ › Share in the marketplace.")
    look, left = {}, []
    for key, value in raw["look"].items():
        v = allowed(RULES["look"][key], value) if key in RULES["look"] else None
        if v is None:
            left.append(line(str(key), 30))
        else:
            look[key] = v
    if not look:
        raise Bad("There is nothing in this skin that Seek knows.")
    for bg, fg, usual in (("bgLight", "fgLight", "#f3f2ef"), ("bgDark", "fgDark", "#161618")):
        if fg in look and contrast(look.get(bg, usual), look[fg]) < 3:
            raise Bad("The text can't be read on its background. Pick colours that are further apart.")
    text = RULES["text"]
    name = line(raw.get("name"), text["name"])
    if not name:
        raise Bad("The skin has no name.")
    tags = raw.get("tags") if isinstance(raw.get("tags"), list) else []
    tags = list(dict.fromkeys(t for t in tags if isinstance(t, str) and t in RULES["tags"]))[:RULES["maxTags"]]
    skin = {"format": RULES["format"], "id": slug(name), "name": name, "by": line(raw.get("by"), text["by"]),
            "about": line(raw.get("about"), text["about"]), "tags": tags,
            "look": {k: look[k] for k in RULES["look"] if k in look}, "picture": look.get("newTabLook") == "image"}
    return skin, left


# ---------------------------------------------------------------- pictures

def download(url):
    if not PICTURE.fullmatch(url):
        raise Bad("The picture has to be dropped into the form itself.")
    with urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "skin-check"}), timeout=30) as r:
        data = r.read(MAX_DOWNLOAD + 1)
    if len(data) > MAX_DOWNLOAD:
        raise Bad("The picture is too big. Use one under 15 MB.")
    return data


def pictures(data):
    """(picture.jpg, small.jpg): decoded and drawn again, without anything else that was in the file."""
    from PIL import Image, ImageOps
    Image.MAX_IMAGE_PIXELS = 50_000_000
    rule = RULES["picture"]
    try:
        with Image.open(io.BytesIO(data), formats=["JPEG", "PNG", "WEBP"]) as im:
            if im.width * im.height > Image.MAX_IMAGE_PIXELS:
                raise Bad("The picture has too many pixels. 1600 x 1000 is plenty.")
            im = ImageOps.exif_transpose(im).convert("RGB")
    except Bad:
        raise
    except Exception:
        raise Bad("The picture can't be opened. Use a JPEG, PNG or WebP.") from None
    if im.width < 640 or im.height < 400:
        raise Bad("The picture is too small. It should be at least 640 x 400.")
    out = []
    for size, most in (((rule["width"], rule["height"]), rule["bytes"]), ((480, 300), 60_000)):
        small = im.copy()
        small.thumbnail(size, Image.LANCZOS)
        clear = Image.new("RGB", small.size)
        clear.paste(small)
        for quality in range(84, 20, -8):
            b = io.BytesIO()
            clear.save(b, "JPEG", quality=quality, progressive=True)
            if b.tell() <= most:
                break
        else:
            raise Bad("The picture is too detailed to make small enough. Use a calmer one.")
        out.append(b.getvalue())
    return out


# ---------------------------------------------------------------- the shelf

def shelf():
    """Every skin in skins/, newest first. A folder that breaks the rules stops everything."""
    out = []
    for f in SKINS.glob("*/skin.json"):
        s = json.loads(f.read_text("utf-8"))
        skin, left = clean(s)
        skin["id"] = f.parent.name
        extra = {k: s[k] for k in ("added", "issue") if k in s}
        if left or not ID.fullmatch(skin["id"]) or {**skin, **extra} != s:
            raise SystemExit(f"{f}: not as the rules want it ({', '.join(left) or 'text, id or order'})")
        if skin["picture"] != (f.parent / "picture.jpg").exists() or skin["picture"] != (f.parent / "small.jpg").exists():
            raise SystemExit(f"{f}: picture.jpg and small.jpg don't fit the skin")
        out.append(s)
    return sorted(sorted(out, key=lambda s: s["id"]), key=lambda s: s.get("added", ""), reverse=True)


def index():
    skins = shelf()
    body = ",\n".join("  " + json.dumps(s, ensure_ascii=False) for s in skins)
    (SKINS / "index.json").write_text('{ "format": %d, "skins": [\n%s\n] }\n' % (RULES["format"], body), "utf-8")
    return skins


def put(skin, data=None):
    folder = SKINS / skin["id"]
    folder.mkdir(parents=True)
    if skin["picture"]:
        big, small = pictures(data)
        (folder / "picture.jpg").write_bytes(big)
        (folder / "small.jpg").write_bytes(small)
    (folder / "skin.json").write_text(json.dumps(skin, ensure_ascii=False, indent=2) + "\n", "utf-8")


# ---------------------------------------------------------------- the form on GitHub

def section(body, title):
    m = re.search(r"^### %s[ \t]*\n(.*?)(?=^### |\Z)" % re.escape(title), body.replace("\r\n", "\n"), re.S | re.M)
    return m.group(1).strip() if m else ""


def from_issue(event):
    body = event["issue"].get("body") or ""
    text = re.sub(r"\A```\w*\n|\n?```\Z", "", section(body, "The skin")).strip()
    if len(text) > 20_000:
        raise Bad("That's too long for a skin.")
    try:
        raw = json.loads(text)
    except (ValueError, RecursionError):
        raise Bad("The skin's text is damaged. Share it again from Seek instead of typing it.") from None
    skin, left = clean(raw)
    data = None
    if skin["picture"]:
        found = PICTURE.search(section(body, "The picture"))
        if not found:
            raise Bad("This skin has a picture for the new tab. Edit this issue and drop the picture from your Downloads folder under **The picture**.")
        data = download(found.group(0))
        pictures(data)
    if "[x]" not in section(body, "One question").lower():
        raise Bad("Please tick the box that says you may share this.")
    return skin, left, data


def md(text):
    """A stranger's words in a comment: no links, no @names, no formatting."""
    return re.sub(r"([^\w\s])", lambda m: "&#%d;" % ord(m.group(1)), text)


def main():
    what = sys.argv[1]
    if what == "index":
        print(len(index()), "skins")
        return
    event, out = json.loads(Path(sys.argv[2]).read_text("utf-8")), Path(sys.argv[3])
    issue = event["issue"]["number"]
    here = next((s for s in shelf() if s.get("issue") == issue), None)
    try:
        if what == "remove":
            if not here:
                raise Bad("This skin isn't in the marketplace.")
            shutil.rmtree(SKINS / here["id"])
            index()
            out.write_text(f"**{md(here['name'])}** is out of the marketplace. People who already have it keep it.", "utf-8")
            return
        skin, left, data = from_issue(event)
        if what == "check":
            note = f"\n\nLeft out, because Seek doesn't take it from skins: {md(', '.join(left[:10]))}." if left else ""
            out.write_text(f"**{md(skin['name'])}** passes the check: it only holds colours, shapes and sizes"
                           f"{' and a picture' if data else ''}.{note}\n\nSomeone from Seek has a look at it next. "
                           "(Owner: add the label `approved` and it goes into the marketplace by itself.)", "utf-8")
            return
        if here:
            raise Bad("This skin is already in the marketplace.")
        base, n = skin["id"], 1
        while (SKINS / skin["id"]).exists():
            n += 1
            skin["id"] = f"{base}-{n}"
        skin["added"] = event["issue"]["updated_at"][:10]
        skin["issue"] = issue
        put(skin, data)
        index()
        out.write_text(f"**{md(skin['name'])}** is in the marketplace now: Settings › Appearance › Skins in Seek. Thank you!", "utf-8")
    except Bad as e:
        out.write_text(str(e), "utf-8")
        sys.exit(3)


if __name__ == "__main__":
    main()
