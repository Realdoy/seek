#!/usr/bin/env python3
"""Starts a built Seek (any system) with an empty test profile, opens
pages in it and checks what depends on the system's web engine.

    python3 tools/smoke/smoke.py <the seek program> <folder for pictures>

Needs a screen (on Linux without one: xvfb-run, with a window manager) and
python only. Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import base64, functools, http.server, json, os, subprocess, sys, tempfile, threading, time, traceback
import urllib.error, urllib.request

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
MAC, WIN = sys.platform == "darwin", sys.platform == "win32"
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www")
os.makedirs(OUT, exist_ok=True)
asked, failed = [], []


class Site(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        asked.append(self.path)

    def end_headers(self):
        if "attached" in self.path:
            self.send_header("Content-Disposition", 'attachment; filename="seek-smoke.txt"')
        super().end_headers()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Site, directory=HERE))
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"

data = tempfile.mkdtemp(prefix="seek-smoke-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True}, open(f"{data}/settings.json", "w"))
everything = {"read": "allow", "act": "allow", "upload": "allow"}
json.dump({"version": 1, "agents": {"Claude": {"*": everything}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
log = open(f"{OUT}/seek.log", "w")
# The proxy settings of a build machine are not for pages on this computer.
env = dict(os.environ, SEEK_DATA_DIR=data, NO_PROXY="localhost,127.0.0.1", no_proxy="localhost,127.0.0.1")
app = subprocess.Popen([PROGRAM, f"{BASE}/index.html"], env=env, stdout=log, stderr=log)


def until(what, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, IndexError, ValueError, RuntimeError):
            r = None
        if r:
            return r
        time.sleep(0.25)
    return False


def call(tool, **args):
    c = json.load(open(f"{data}/control.json"))
    body = json.dumps({"tool": tool, "args": args, "agent": "Claude"}).encode()
    q = urllib.request.Request(f"http://127.0.0.1:{c['port']}/call", body, {"Authorization": "Bearer " + c["token"], "Content-Type": "application/json"})
    try:
        r = json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=60))
    except urllib.error.HTTPError as e:
        r = json.loads(e.read())
    if not r.get("ok"):
        raise RuntimeError(f"{tool}: {r.get('error')}")
    return r["result"]


def screen(name):
    if WIN:
        shot = "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{name}.png"
        subprocess.run(["powershell", "-NoProfile", "-Command", shot], check=False, timeout=40)
        return
    cmd = ["screencapture", "-x", f"{OUT}/{name}.png"] if MAC else ["import", "-window", "root", f"{OUT}/{name}.png"]
    subprocess.run(cmd, check=False, timeout=20)


def check(name):
    def run(f):
        try:
            ok = bool(f())
        except Exception:
            traceback.print_exc()
            ok = False
        print(("ok    " if ok else "FAILED"), name, flush=True)
        if not ok:
            failed.append(name)
    return run


def text(tab):
    return call("read_page", tabId=tab)["page"]["text"]


@check("Seek starts and opens the page it was given")
def _():
    return until(lambda: os.path.exists(f"{data}/control.json") and any(t["title"] == "Seek smoke test" for t in call("list_tabs")["tabs"]), 40)


screen("1-start")
if failed:
    print(open(f"{OUT}/seek.log").read()[-3000:])
    app.kill()
    sys.exit("Seek didn't start")
tab = None



def blank(name):
    time.sleep(1.5)
    screen(name)

def show(what, t):
    blank(what)
    print(what, "|", text(t).split("\n")[-1], "|", [x["tabId"] for x in call("list_tabs")["tabs"]], flush=True)

def new(n):
    t = call("open_url", url=f"{BASE}/full.html?{n}", show=True)["tabId"]
    until(lambda: "high" in text(t))
    return t

home = new("home")
show("a0-home", home)
two = new(1); call("close_tab", tabId=two); show("a1-closed-one", home)
one, two = new(2), new(3); call("close_tab", tabId=one); call("close_tab", tabId=two); show("a2-closed-behind-and-front", home)
call("select_tab", tabId=home); show("a3-and-selected", home)

def full(t):
    call("select_tab", tabId=t); time.sleep(.5)
    call("click", tabId=t, selector="#name"); call("press_key", tabId=t, key="f")
    print("full:", bool(until(lambda: "visible, full" in text(t), 6)), flush=True); time.sleep(1)

one, two = new(4), new(5)
full(one); call("select_tab", tabId=two); show("b1-other-after-full", two)
call("select_tab", tabId=home); show("b2-home", home)
call("select_tab", tabId=one); show("b3-one-again", one)
call("select_tab", tabId=two); show("b4-two-again", two)
call("close_tab", tabId=one); show("b5-closed-one", two)
call("close_tab", tabId=two); show("b6-closed-two", home)
call("select_tab", tabId=home); show("b7-home", home)
three = new(6); call("select_tab", tabId=home); show("b8-home-after-other", home)
full(three); call("close_tab", tabId=three); show("c1-closed-while-full", home)
app.terminate()
