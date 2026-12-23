"""Takes a picture of every skin, for the Discord server: the little Seek from the skins page, big.
    previews.py <folder>        writes <id>.png for every skin, and previews.json
Needs playwright and an installed Chrome. Run by .github/workflows/skin-previews.yml."""
import functools, hashlib, http.server, json, pathlib, re, sys, threading
from playwright.sync_api import sync_playwright

ROOT = pathlib.Path(__file__).resolve().parents[2]
SHELF = "https://raw.githubusercontent.com/Realdoy/seek/main/skins/"
CSS = """.sk-mini { position: fixed !important; inset: 0; z-index: 99999; width: 400px; height: 225px; aspect-ratio: auto; gap: 8px; padding: 9px; }
.sk-side { width: 24%; }
.skin:not(.now) .sk-mini { display: none; }
.skin { transform: none !important; transition: none !important; }"""


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


def shelf(route):
    """The skins of this checkout, not the ones GitHub still has in its cache."""
    f = (ROOT / "skins" / route.request.url[len(SHELF):].split("?")[0]).resolve()
    if f.is_relative_to(ROOT / "skins") and f.is_file():
        return route.fulfill(path=f, headers={"Access-Control-Allow-Origin": "*"})
    route.abort()


def main(out):
    out.mkdir(parents=True, exist_ok=True)
    ids = [s["id"] for s in json.loads((ROOT / "skins/index.json").read_text("utf-8"))["skins"]]
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(ROOT / "site")))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    made = {}
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="chrome")
        page = browser.new_page(viewport={"width": 400, "height": 225}, device_scale_factor=3)
        page.route(SHELF + "**", shelf)
        page.goto(f"http://127.0.0.1:{server.server_port}/skins.html")
        page.wait_for_selector(".skin")
        page.add_style_tag(content=CSS)
        for i in ids:
            if not re.fullmatch(r"[a-z0-9][a-z0-9-]{0,39}", i):
                continue
            page.evaluate("i => { for (const c of document.querySelectorAll('.skin')) c.classList.toggle('now', c.id === i); }", i)
            page.wait_for_load_state("networkidle")
            png = page.screenshot(path=out / f"{i}.png")
            made[i] = f"{i}.png?v={hashlib.sha256(png).hexdigest()[:8]}"  # a changed picture gets a new address
        browser.close()
    (out / "previews.json").write_text(json.dumps(made, indent=1) + "\n", "utf-8")
    print(len(made), "of", len(ids), "pictures")
    if len(made) != len(ids):
        sys.exit("some skins have no picture")


main(pathlib.Path(sys.argv[1]))
