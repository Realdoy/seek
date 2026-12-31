#!/usr/bin/env python3
"""On a Mac (15.4 or newer): Chrome extensions in Seek.

    python3 tools/smoke/extensions.py <the seek program, a debug build> <folder for pictures>

First Seek's own small test extension (tools/smoke/extension), there from the
start; then real ones from the Chrome Web Store, added as Settings adds them.
"""
import glob, http.server, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.request

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "extension")
OWN = "abcdefghijklmnopabcdefghijklmnop"
REAL = {"uBlock Origin Lite": "ddkjiahejlhfcafbddmgiahcphecmpfh", "Dark Reader": "eimadpbcbfnmbkopoojfekhnkhdbieeh", "Bitwarden": "nngceckbapebfimnlniiiahkandclblb"}
os.makedirs(OUT, exist_ok=True)
asked, failed = [], []


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        asked.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"<!doctype html><title>Extension test</title><h1>A page</h1><img src=" + self.path.encode() + b"-ext-blocked.png><img src=" + self.path.encode() + b"-fine.png>") if "png" not in self.path else None


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"

data = tempfile.mkdtemp(prefix="seek-ext-")
put = lambda name, what: json.dump(what, open(f"{data}/{name}", "w"))
put("settings.json", {"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True})
put("permissions.json", {"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow", "upload": "allow"}}}, "sites": {}})
shutil.copytree(HERE, f"{data}/extensions/{OWN}")
put("extensions.json", {OWN: {"storeId": OWN, "dir": f"{data}/extensions/{OWN}", "name": "Seek test extension", "version": "1.0", "popup": "popup.html", "options": "options.html", "button": True, "access": []}})
put("extensions-mac.json", {OWN: {"dir": f"{data}/extensions/{OWN}", "on": True}})
LOG = f"{OUT}/extensions.log"
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_TRY_EXTENSION=",".join(REAL.values()))
began = time.time()
app = subprocess.Popen([PROGRAM, f"{BASE}/first"], env=env, stdout=open(LOG, "w"), stderr=subprocess.STDOUT)


def until(what, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if r := what():
                return r
        except Exception as e:
            until.last = e
        time.sleep(0.3)
    return False


def call(tool, **args):
    c = json.load(open(f"{data}/control.json"))
    q = urllib.request.Request(f"http://127.0.0.1:{c['port']}/call", json.dumps({"tool": tool, "args": args, "agent": "Claude"}).encode(), {"Authorization": "Bearer " + c["token"], "Content-Type": "application/json"})
    return json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=60))["result"]


def check(name, ok, note=""):
    print("ok    " if ok else "FAILED", name, note, flush=True)
    if not ok:
        failed.append(name)


tabs = lambda: call("list_tabs")["tabs"]
text = lambda t: call("read_page", tabId=t)["page"]["text"]
shot = lambda n: subprocess.run(["screencapture", "-x", f"{OUT}/{n}.png"], timeout=20)

first = until(lambda: next(t["tabId"] for t in tabs() if t["url"].endswith("/first")), 40)
check("the first page has the extension", first and until(lambda: "content script here, chrome-extension://" + OWN in text(first)))
check("its background answers, and knows the tabs", first and until(lambda: '"word":"kept"' in text(first) and '"me":true' in text(first)), first and text(first))
# WebKit makes every blocking list in one queue: the first time, an extension's
# comes after Seek's own long one (and uBlock's). Later starts only read them.
made = lambda: [f for f in glob.glob(os.path.expanduser(f"~/Library/WebKit/*/WebExtensions/*/{OWN}/DeclarativeNetRequestContentRuleList.data")) if os.path.getmtime(f) > began - 1]
check("WebKit made its rules", until(made, 180), f"{time.time() - began:.0f} s after the start")
time.sleep(2)


# macOS 26 reads a list only after the ones being made (uBlock's, added meanwhile): new tabs get it then.
def new_tab_blocks():
    n = f"/try{sum(a.startswith('/try') and 'png' not in a for a in asked)}"
    call("open_url", url=BASE + n, show=True)
    until(lambda: n + "-fine.png" in asked)
    time.sleep(1)
    return n + "-fine.png" in asked and n + "-ext-blocked.png" not in asked


check("new tabs get its rules", until(new_tab_blocks, 150), f"{time.time() - began:.0f} s after the start")
second = call("open_url", url=f"{BASE}/second#options", show=True)["tabId"]
check("it opens its own page in a tab", until(lambda: any(t["title"] == "options know kept" for t in tabs())), [(t["title"], t["url"]) for t in tabs()])
check("it blocks what its rules say, and only that", until(lambda: "/second-fine.png" in asked) and "/second-ext-blocked.png" not in asked, asked)
check("and is told so", until(lambda: '"opened":"number"' in text(second)), text(second))
call("navigate", tabId=second, url=f"{BASE}/third")
check("also on the next page in that tab", until(lambda: "/third-fine.png" in asked) and "/third-ext-blocked.png" not in asked, asked)
call("open_url", url=f"{BASE}/fourth", show=True)
check("also in another new tab", until(lambda: "/fourth-fine.png" in asked) and "/fourth-ext-blocked.png" not in asked, asked)
# A tab on a site it has no access to: WebKit asked you about it whenever the extension listed its tabs.
call("open_url", url="https://example.com/?no-access", show=True)
fifth = call("open_url", url=f"{BASE}/list", show=True)["tabId"]
check("it can list its tabs, also with one it may not read", until(lambda: "background says" in text(fifth)), text(fifth))
shot("ext-1-options")

for n, (name, i) in enumerate(REAL.items()):
    log = lambda: open(LOG).read()
    added = until(lambda: f"added {i}: " in log(), 90)
    check(f"{name}: added from the Web Store", added and f"added {i}: Ok" in log())
    if n == 0:
        call("open_url", url="https://example.com/", show=True)
    until(lambda: f"popup {i}: " in log(), 30)
    time.sleep(4)
    shot(f"ext-{n + 2}-{name.split()[0].lower()}")
until(lambda: "tried all" in open(LOG).read(), 30)
call("open_url", url="https://example.com/?dark", show=True)
time.sleep(4)
shot("ext-5-new-tab")
check("still running", app.poll() is None)
app.terminate()
try:
    app.wait(10)
except subprocess.TimeoutExpired:
    app.kill()
print(open(LOG).read()[-6000:])

# The next start: the rules are there at once.
del env["SEEK_TRY_EXTENSION"]
os.remove(f"{data}/control.json")
began = time.time()
app = subprocess.Popen([PROGRAM, f"{BASE}/later"], env=env, stdout=open(LOG + ".2", "w"), stderr=subprocess.STDOUT)
until(lambda: "/later-fine.png" in asked, 40)
print("       the page it starts with:", "NOT blocked" if "/later-ext-blocked.png" in asked else "blocked", flush=True)
until(tabs, 40)
call("open_url", url=f"{BASE}/fifth", show=True)
check("started again, it blocks in a new tab", until(lambda: "/fifth-fine.png" in asked) and "/fifth-ext-blocked.png" not in asked, f"{time.time() - began:.0f} s after the start")
app.terminate()
try:
    app.wait(10)
except subprocess.TimeoutExpired:
    app.kill()
sys.exit(f"{len(failed)} failed: {', '.join(failed)}" if failed else 0)
