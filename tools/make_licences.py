"""Writes ui/licences.txt: the licence texts of everything built into Seek, for
Windows, Linux and the Mac. They have to travel with the app, so Seek shows them
under Settings > About Seek.

    python tools/make_licences.py           after changing a dependency (Cargo.lock)
    python tools/make_licences.py --check   says so if the file is out of date

Texts a package doesn't carry itself are in tools/licences/.
"""
import json, os, re, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
out = root / "ui" / "licences.txt"
extra = root / "tools" / "licences"
SYSTEMS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]

# Packages: everything that ends up in the program (not what only builds it).
packages = {}
for system in SYSTEMS:
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", system],
                                     cwd=root / "src-tauri", check=True, stdout=subprocess.PIPE).stdout)
    known = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo, seen = [meta["resolve"]["root"]], set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    packages.update((i, known[i]) for i in seen if known[i]["name"] != "seek")
packages = sorted(packages.values(), key=lambda p: (p["name"].lower(), p["version"]))
label = lambda p: f"{p['name']} {p['version']}"

if "--check" in sys.argv:
    text = out.read_text(encoding="utf-8")
    listed = set(re.findall(r"^  (\S+ \d\S*)  \[", text, re.M))
    wrong = sorted(listed ^ {label(p) for p in packages})
    if wrong:
        print(f"::warning::ui/licences.txt is out of date, run tools/make_licences.py: {', '.join(wrong[:12])}")
    else:
        print("ui/licences.txt is up to date")
    sys.exit(0)

def read(path):
    text = Path(path).read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").replace("\f", "\n")
    return "\n".join(line.rstrip() for line in text.strip().split("\n"))

def files(p):
    """The package's own licence files. Where it lets you choose, the MIT one."""
    folder = Path(p["manifest_path"]).parent
    names = sorted(f.name for f in folder.iterdir() if f.is_file() and re.match(r"(licen[sc]e|copying|notice|copyright|unlicense)", f.name, re.I))
    if re.search(r"\bOR\b|/", p["license"] or "") and " AND " not in (p["license"] or ""):
        mit = [n for n in names if re.search(r"mit", n, re.I)]
        names = (mit + [n for n in names if re.match(r"notice|copyright", n, re.I)]) or names
    return [read(folder / n) for n in names]

MIT = read(extra / "rust.txt").split("\n", 1)[1].strip()
mpl = next(files(p)[0] for p in packages if p["name"] == "adblock")
apache = read(extra / "apache-2.0.txt")
STAND_IN = [(r"^(objc2|block2|dispatch2)", "objc2"), (r"^webview2-com", "webview2-rs"), (r"^dlopen2", "dlopen2"), (r"^alloc-stdlib$", "alloc-stdlib")]

def texts(p):
    own = files(p)
    if own:
        return own
    for pattern, name in STAND_IN:
        if re.match(pattern, p["name"]):
            return [read(extra / f"{name}.txt")]
    if p["license"] == "MPL-2.0":
        return [mpl]
    if "Apache-2.0" in p["license"]:
        return [apache]
    if p["license"] == "MIT":
        return [f"Copyright (c) {', '.join(p['authors']) or 'the ' + p['name'] + ' authors'}\n\n{MIT}"]
    sys.exit(f"No licence text for {label(p)} ({p['license']}): put one in tools/licences/")

groups = {}  # the same text once, with everyone it belongs to
def add(name, text):
    groups.setdefault(" ".join(text.split()), (text, []))[1].append(name)

add("Feather icons (some of Seek's icons are based on them)", read(extra / "feather.txt"))
add("Liquid Glass by BitBoxBusiness", read(root / "ui/liquid-glass/LICENSE"))
add("Microsoft WebView2 loader (Windows)", read(extra / "webview2-loader.txt"))
add("The Rust standard library", read(extra / "rust.txt"))
add("Readability by Arc90 and Mozilla", read(root / "src-tauri/scripts/Readability.LICENSE.md"))
add("Readability by Arc90 and Mozilla", apache)
for p in packages:
    for text in texts(p):
        add(label(p), text)

line = "=" * 78
where = lambda p: p["repository"] or f"https://crates.io/crates/{p['name']}"
parts = ["""OPEN-SOURCE LICENCES

Seek itself is under the MIT licence: https://github.com/Realdoy/seek
It is built with the work of many others, listed here with their licences.

Packages under the MPL-2.0 (Mozilla Public License) are used unchanged. Their
source code is at the address next to each one, and on https://crates.io.
SQLite, used to import history, is in the public domain: https://sqlite.org
The app and browser logos in the welcome tour come from Simple Icons (CC0,
https://simpleicons.org). They are trademarks of their owners, who have no
connection to Seek.
The ad blocker downloads EasyList and EasyPrivacy from https://easylist.to; they
belong to their authors. The list of domain endings is Mozilla's Public Suffix
List (MPL-2.0, https://publicsuffix.org).""",
         "PACKAGES\n\n" + "\n".join(f"  {label(p)}  [{p['license'] or 'see its text'}]  {where(p)}" for p in packages)]
for text, names in groups.values():
    parts.append(line + "\n" + ", ".join(dict.fromkeys(names)) + "\n" + line + "\n\n" + text)
out.write_text("\n\n\n".join(parts) + "\n", encoding="utf-8", newline="\n")
print(f"ui/licences.txt: {len(packages)} packages, {len(groups)} texts, {out.stat().st_size // 1024} KB")
