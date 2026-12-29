"""Seek's extension store on GitHub: the extensions/ folder.

    shop.py index                      rebuild extensions/index.json (and check everything in the store)
    shop.py put    ID KIND BY ABOUT    put one from the Chrome Web Store in (or renew its words and picture)
    shop.py check  EVENT OUT           say in OUT (Markdown) if the extension suggested in this issue can go in
    shop.py add    EVENT OUT           the same, and put it in
    shop.py remove EVENT OUT           take out the one that came from this issue

There are two sorts. "chrome": the store only names it; Seek gets the files from Google, who checked and
signed them. "seek": made for Seek, its files are here in files/, and Seek takes a file only if it has the
fingerprint index.json says. Those only come in as a change to this repository that the owner agreed to:
a suggestion (an issue) can never bring code of its own.

EVENT is GitHub's event file. Everything in it is a stranger's text: it is only parsed, never run.
"""
import hashlib, io, json, re, shutil, struct, sys, unicodedata, urllib.request, zipfile
from pathlib import Path

SHOP = Path(__file__).resolve().parents[2] / "extensions"
RULES = json.loads((SHOP / "rules.json").read_text("utf-8"))
CHROME_ID = re.compile(r"(?<![0-9A-Za-z])[a-p]{32}(?![0-9A-Za-z])")
SLUG = re.compile(r"[a-z0-9][a-z0-9-]{0,39}")
PATH = re.compile(r"[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9_-][A-Za-z0-9._-]*)*")
VERSION = re.compile(r"\d{1,5}(\.\d{1,5}){0,3}")
GOOGLE = "https://clients2.google.com/service/update2/crx?response=redirect&prodversion=146.0.0.0&acceptformat=crx2,crx3&x=id%3D{}%26installsource%3Dondemand%26uc"
MAX_DOWNLOAD = 100_000_000
OURS = "aaaaaaaa"


class Bad(Exception):
    """Something to tell the person who sent it."""


def line(v, most):
    v = v if isinstance(v, str) else ""
    v = "".join(" " if c.isspace() else c for c in v)
    v = "".join(c for c in v if unicodedata.category(c) not in ("Cc", "Cf", "Cs", "Co", "Cn"))
    v = " ".join(v.split())
    return v if len(v) <= most else v[:most - 1].rstrip(" ,.;:-–") + "…"


def slug(name):
    s = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:32].strip("-")
    return s or "extension"


def own_id(name):
    """The ID Seek knows its own extensions by (shop.rs, own_id). The eight a's in front tell them from Chrome's."""
    digest = hashlib.sha256(b"seek-store:" + name.encode()).digest()[:12]
    return OURS + "".join(chr(97 + n) for b in digest for n in (b >> 4, b & 15))


# ---------------------------------------------------------------- the store

def files(folder):
    """The files of an extension made for Seek: (path, size, fingerprint)."""
    rule, out = RULES["own"], []
    for f in sorted(folder.rglob("*")):
        if f.is_symlink():
            raise SystemExit(f"{f}: links aren't allowed")
        if f.is_dir():
            continue
        name = f.relative_to(folder).as_posix()
        if not PATH.fullmatch(name) or f.suffix[1:] not in rule["types"]:
            raise SystemExit(f"{f}: this name or kind of file isn't allowed")
        data = f.read_bytes()
        out.append([name, len(data), hashlib.sha256(data).hexdigest()])
    if len(out) > rule["files"] or sum(f[1] for f in out) > rule["bytes"]:
        raise SystemExit(f"{folder}: too many or too big files")
    return out


def manifest(folder):
    m = json.loads((folder / "manifest.json").read_text("utf-8"))
    if m.get("manifest_version") != 3 or not VERSION.fullmatch(m.get("version", "")):
        raise SystemExit(f"{folder}: needs manifest_version 3 and a plain version number")
    extra = set(m.get("permissions", [])) - set(RULES["own"]["permissions"])
    if extra or "externally_connectable" in m or "content_security_policy" in m:
        raise SystemExit(f"{folder}: may not ask for {', '.join(sorted(extra)) or 'that'}")
    return m


def read(folder):
    """One extension as index.json has it. Anything that breaks the rules stops everything."""
    x, name = json.loads((folder / "extension.json").read_text("utf-8")), folder.name
    known = {"format", "from", "ext", "name", "by", "about", "kind", "tried", "added", "issue"}
    text = RULES["text"]
    good = (x.get("format") == RULES["format"] and SLUG.fullmatch(name) and not set(x) - known and x.get("name") and x.get("about")
            and all(line(x.get(k, ""), n) == x.get(k, "") for k, n in text.items()) and x.get("kind") in RULES["kinds"])
    if not good:
        raise SystemExit(f"{folder}: extension.json isn't as rules.json wants it")
    out = {"id": name, **{k: v for k, v in x.items() if k != "format"}}
    if x["from"] == "seek":
        m, all_files = manifest(folder / "files"), files(folder / "files")
        if "ext" in x or not any(f[0] == "icon.png" for f in all_files):
            raise SystemExit(f"{folder}: no ID of its own, and an icon.png")
        return {**out, "ext": own_id(name), "version": m["version"], "icon": f"{name}/files/icon.png", "files": all_files}
    if x["from"] != "chrome" or not CHROME_ID.fullmatch(x.get("ext", "")) or x["ext"].startswith(OURS) or (folder / "files").exists() or not (folder / "icon.png").exists():
        raise SystemExit(f"{folder}: one from Chrome has an ID and an icon.png, and no files")
    return {**out, "icon": f"{name}/icon.png"}


def shelf():
    out = [read(f.parent) for f in sorted(SHOP.glob("*/extension.json"))]
    ids = [x["ext"] for x in out]
    if len(set(ids)) != len(ids):
        raise SystemExit("One extension is there twice")
    # Seek's own first, then the ones tried in Seek, then by name.
    return sorted(out, key=lambda x: (x["from"] != "seek", not x.get("tried"), x["name"].lower()))


def index():
    all_ = shelf()
    body = ",\n".join("  " + json.dumps(x, ensure_ascii=False) for x in all_)
    (SHOP / "index.json").write_text('{ "format": %d, "kinds": %s, "extensions": [\n%s\n] }\n' % (RULES["format"], json.dumps(list(RULES["kinds"].items())), body), "utf-8")
    return all_


# ---------------------------------------------------------------- from the Chrome Web Store

def unpacked(crx, limit=20_000_000):
    """(manifest, a way to read a file) of a .crx. Nothing is written to disk."""
    try:
        if crx[:4] != b"Cr24":
            raise ValueError
        z = zipfile.ZipFile(io.BytesIO(crx[12 + struct.unpack("<I", crx[8:12])[0]:]))

        def one(name):
            if z.getinfo(name).file_size > limit:
                raise ValueError
            return z.read(name)
        return json.loads(one("manifest.json").decode("utf-8-sig")), one
    except Exception:
        raise Bad("The Chrome Web Store doesn't have that extension (any more), or its file is damaged.") from None


def said(m, one, key):
    """A text of the manifest, in English if there is a choice."""
    text = m.get(key) if isinstance(m.get(key), str) else ""
    k = re.fullmatch(r"__MSG_(.+)__", text)
    for lang in ("en", "en_US", m.get("default_locale")) if k else ():
        try:
            words = json.loads(one(f"_locales/{lang}/messages.json").decode("utf-8-sig"))
        except (KeyError, ValueError):
            continue
        for name, v in words.items():
            if name.lower() == k[1].lower():
                return v.get("message", "")
    return "" if k else text


def picture(m, one):
    from PIL import Image
    Image.MAX_IMAGE_PIXELS = 5_000_000
    sizes = m.get("icons") or (m.get("action") or {}).get("default_icon") or {}
    sizes = {"0": sizes} if isinstance(sizes, str) else sizes
    for size in sorted(sizes, key=lambda s: -int(s) if str(s).isdigit() else 0):
        try:
            with Image.open(io.BytesIO(one(sizes[size].lstrip("/"))), formats=["PNG", "JPEG", "WEBP", "GIF"]) as im:
                im = im.convert("RGBA")
        except Exception:
            continue
        im.thumbnail((96, 96), Image.LANCZOS)
        clear = Image.new("RGBA", im.size)
        clear.paste(im)
        b = io.BytesIO()
        clear.save(b, "PNG", optimize=True)
        return b.getvalue()
    raise Bad("That extension has no picture the store can show.")


def look_up(ext):
    with urllib.request.urlopen(GOOGLE.format(ext), timeout=120) as r:
        crx = r.read(MAX_DOWNLOAD + 1)
    if len(crx) > MAX_DOWNLOAD:
        raise Bad("That extension is too big for Seek.")
    m, one = unpacked(crx)
    if m.get("manifest_version") != 3 or "theme" in m or "app" in m:
        raise Bad("That's a theme, an app or a very old extension. They don't run in Seek.")
    name = said(m, one, "name")
    return {"name": line(re.split(r"\s+[-–|:]\s+", name)[0] if len(name) > RULES["text"]["name"] else name, RULES["text"]["name"]),
            "about": line(said(m, one, "description"), RULES["text"]["about"]), "icon": picture(m, one),
            "wants": [line(str(p), 60) for k in ("permissions", "host_permissions") for p in m.get(k, []) if isinstance(p, str)],
            "sites": sorted({line(str(p), 60) for c in m.get("content_scripts", []) for p in c.get("matches", [])})}


def put(ext, kind, by, about, found, more=()):
    here = next((x for x in shelf() if x["ext"] == ext), None)
    base = here["id"] if here else slug(found["name"])
    name, n = base, 1
    while not here and (SHOP / name).exists():
        n += 1
        name = f"{base}-{n}"
    x = {"format": RULES["format"], "from": "chrome", "ext": ext, "name": found["name"], "by": by, "about": about or found["about"], "kind": kind, **dict(more)}
    if here:
        x.update({k: here[k] for k in ("tried", "added", "issue") if k in here})
    folder = SHOP / name
    folder.mkdir(exist_ok=True)
    (folder / "icon.png").write_bytes(found["icon"])
    (folder / "extension.json").write_text(json.dumps(x, ensure_ascii=False, indent=2) + "\n", "utf-8")
    return x


# ---------------------------------------------------------------- the form on GitHub

def section(body, title):
    m = re.search(r"^### %s[ \t]*\n(.*?)(?=^### |\Z)" % re.escape(title), body.replace("\r\n", "\n"), re.S | re.M)
    return m.group(1).strip() if m else ""


def from_issue(event):
    body = event["issue"].get("body") or ""
    ids = CHROME_ID.findall(section(body, "Its page in the Chrome Web Store"))
    if not ids or ids[0].startswith(OURS):
        raise Bad("There's no link to an extension in it. It looks like `https://chromewebstore.google.com/detail/…` and ends with 32 letters. Edit this issue and paste it in.")
    kind = next((k for k, t in RULES["kinds"].items() if t == section(body, "Kind")), "tools")
    if any(x["ext"] == ids[0] for x in shelf()):
        raise Bad("This one is in the store already.")
    return ids[0], kind, look_up(ids[0])


def md(text):
    """A stranger's words in a comment: no links, no @names, no formatting."""
    return re.sub(r"([^\w\s])", lambda m: "&#%d;" % ord(m.group(1)), text)


def main():
    what = sys.argv[1]
    if what == "index":
        print(len(index()), "extensions")
        return
    if what == "put":
        ext, kind, by, about = sys.argv[2:6]
        print(put(ext, kind, by, about, look_up(ext))["name"])
        index()
        return
    event, out = json.loads(Path(sys.argv[2]).read_text("utf-8")), Path(sys.argv[3])
    issue = event["issue"]["number"]
    try:
        if what == "remove":
            here = next((x for x in shelf() if x.get("issue") == issue), None)
            if not here:
                raise Bad("This one isn't in the store.")
            shutil.rmtree(SHOP / here["id"])
            index()
            out.write_text(f"**{md(here['name'])}** is out of the store. People who already have it keep it.", "utf-8")
            return
        ext, kind, found = from_issue(event)
        if what == "check":
            wants = "\n".join(f"- {md(w)}" for w in (found["wants"] + found["sites"])[:30]) or "- nothing special"
            out.write_text(f"**{md(found['name'])}** is in the Chrome Web Store and can go into Seek's store.\n\n> {md(found['about'])}\n\nIt asks for:\n{wants}\n\n"
                           f"[Its page in the Chrome Web Store](https://chromewebstore.google.com/detail/{ext})\n\nSomeone from Seek has a look at it next. "
                           "(Owner: add the label `approved` and it goes into the store by itself. Is it well known, with many users and good reviews?)", "utf-8")
            return
        x = put(ext, kind, "", "", found, {"added": event["issue"]["updated_at"][:10], "issue": issue}.items())
        index()
        out.write_text(f"**{md(x['name'])}** is in the store now: Settings › Extensions › Store in Seek. Thank you!", "utf-8")
    except Bad as e:
        out.write_text(str(e), "utf-8")
        sys.exit(3)


if __name__ == "__main__":
    main()
