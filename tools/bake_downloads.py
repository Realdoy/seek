"""Writes direct file links into the website's download buttons (pages.yml, before make_de.py).

Usage: python tools/bake_downloads.py <site folder> <releases.json>   (GitHub's list of releases)

app.js also looks up the newest files when the page opens. These links are for when it
can't (GitHub's API is slow, or its hourly limit is reached): a click still downloads.
The Mac button says "coming soon" until a release has a .dmg.
style.css and app.js get ?v=<their content>, so nobody sees a new page with old files.
"""
import hashlib, json, re, sys
from pathlib import Path

page = Path(sys.argv[1]) / "index.html"
html = page.read_text(encoding="utf-8")
for f in ("style.css", "app.js"):
    v = hashlib.sha256((page.parent / f).read_bytes()).hexdigest()[:8]
    html = html.replace(f'="{f}"', f'="{f}?v={v}"')
page.write_text(html, encoding="utf-8", newline="\n")
try:
    releases = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
    files = [a for r in releases if not r["draft"] and not r["prerelease"] for a in r["assets"]]
except (OSError, ValueError, KeyError, TypeError) as e:
    print(f"::warning::Download links not updated: {e!r}")
    sys.exit(0)
for cls, name in (("dl", r"-setup\.exe$"), ("dl-linux", r"_amd64\.deb$"), ("dl-rpm", r"x86_64\.rpm$"), ("dl-mac", r"\.dmg$")):
    url = next((a["browser_download_url"] for a in files if re.search(name, a["name"], re.I)), None)
    if not url and cls == "dl-mac":
        print("dl-mac: coming soon")
        continue
    if not url:
        print(f"::warning::No file for .{cls} in the latest releases")
        continue
    html, n = re.subn(rf'(<a class="(?:[^"]* )?{cls}(?: [^"]*)?" href=")[^"]*"', lambda m: f'{m[1]}{url}"', html)
    if cls == "dl-mac":
        html = re.sub(r'(class="[^"]*\bmac-on"[^>]*?) hidden>', r"\1>", html)
        html = re.sub(r'(class="[^"]*\bmac-off")>', r"\1 hidden>", html)
    print(f"{cls}: {n} links -> {url}")
page.write_text(html, encoding="utf-8", newline="\n")
