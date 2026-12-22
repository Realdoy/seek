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


@check("the ad list is there")
def _():
    return until(lambda: (WIN or any(os.scandir(f"{data}/shield-webkit"))) and os.path.getsize(f"{data}/shield.dat"), 45)


@check("a tab can be read, and typed in")
def _():
    global tab
    tab = call("open_url", url=f"{BASE}/index.html", show=True)["tabId"]
    until(lambda: "Seek smoke" in text(tab))
    call("type", tabId=tab, selector="#name", text="moien")
    call("click", tabId=tab, selector="#copy")
    return "typed: moien" in text(tab)


@check("ads are blocked, other sites aren't")
def _():
    return until(lambda: "ad blocked" in text(tab) and "other loaded" in text(tab), 15)


@check("a page can't use the way Seek's own scripts talk")
def _():
    return WIN or "bridge hidden" in text(tab)  # WebView2 has no such bridge


@check("the site's icon")
def _():
    return until(lambda: "/icon.png" in asked)


@check("a picture of the page")
def _():
    s = call("screenshot", tabId=tab)
    raw = base64.b64decode(s["data"])
    open(f"{OUT}/2-page.jpg", "wb").write(raw)
    return raw[:2] == b"\xff\xd8" and len(raw) > 3000


@check("a key press")
def _():
    call("click", tabId=tab, selector="#name")
    call("press_key", tabId=tab, key="z")
    return until(lambda: "key z" in text(tab), 5)


@check("a new address without a new page")
def _():
    call("click", tabId=tab, selector="#push")
    return until(lambda: any(t["tabId"] == tab and t["url"].endswith("/pushed") for t in call("list_tabs")["tabs"]), 5)


@check("a download goes to the list and the folder")
def _():
    call("navigate", tabId=tab, url=f"{BASE}/index.html")
    call("click", tabId=tab, selector="#save")
    def there():
        d = json.load(open(f"{data}/downloads.json"))[0]
        return d["state"] == "done" and open(d["file"]).read().startswith("Seek") and d
    d = until(there)
    if d:
        os.remove(d["file"])
    return d


@check("back and forward")
def _():
    call("navigate", tabId=tab, url=f"{BASE}/two.html")
    until(lambda: "second page" in text(tab))
    call("go", tabId=tab, to="back")
    return until(lambda: "Seek smoke" in text(tab), 8)



def ps(code):
    r = subprocess.run(["powershell", "-NoProfile", "-Command", code], capture_output=True, text=True, timeout=60)
    print("ps:", r.stdout.strip()[-1500:], r.stderr.strip()[-500:], flush=True)
    return r.stdout.strip()

def mouse(x, y, right=False):
    if WIN:
        import ctypes
        u = ctypes.windll.user32
        u.SetCursorPos(int(x), int(y)); time.sleep(.3)
        a, b = (8, 16) if right else (2, 4)
        u.mouse_event(a, 0, 0, 0, 0); time.sleep(.05); u.mouse_event(b, 0, 0, 0, 0)
    else:
        subprocess.run(["xdotool", "mousemove", str(int(x)), str(int(y)), "click", "3" if right else "1"])

def on_screen():
    """Middle of the link, in screen pixels."""
    if WIN:
        ps("Add-Type -A UIAutomationClient,UIAutomationTypes; 1")
        return find("a link to check")
    v = subprocess.run(["bash", "-c", "xdotool search --name Seek getwindowgeometry"], capture_output=True, text=True).stdout
    print(v)
    return None

UIA = "Add-Type -A UIAutomationClient,UIAutomationTypes; $c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,'%s'); $e=[Windows.Automation.AutomationElement]::RootElement.FindFirst('Descendants',$c); if($e){$r=$e.Current.BoundingRectangle; \"$([int]($r.X+$r.Width/2)) $([int]($r.Y+$r.Height/2))\"}"
def find(name):
    for _ in range(6):
        o = ps(UIA % name)
        if o: return tuple(map(int, o.split()))
        time.sleep(1)

@check("a link's right-click menu checks it with VirusTotal")
def _():
    t = call("navigate", tabId=tab, url=f"{BASE}/link.html")
    until(lambda: "link to check" in text(tab))
    time.sleep(2)
    at = find("a link to check") if WIN else tuple(map(int, os.environ["LINK_AT"].split()))
    print("link at", at)
    mouse(*at, right=True); time.sleep(2)
    screen("5-menu")
    if WIN:
        ps("Add-Type -A UIAutomationClient,UIAutomationTypes; $c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty,[Windows.Automation.ControlType]::MenuItem); [Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants',$c) | %{$_.Current.Name}")
        item = find("Check link with VirusTotal")
    else:
        item = tuple(map(int, os.environ["ITEM_AT"].split()))
    print("item at", item)
    mouse(*item); ok = until(lambda: any("virustotal.com/gui/" in x["url"] for x in call("list_tabs")["tabs"]), 20)
    time.sleep(12)
    print([x["url"] for x in call("list_tabs")["tabs"]])
    screen("6-virustotal")
    return ok

screen("3-end")


@check("a real website")
def _():
    t = call("open_url", url="https://en.wikipedia.org/wiki/Luxembourg", show=True)["tabId"]
    ok = until(lambda: "Grand Duchy" in call("read_page", tabId=t)["page"]["text"], 30)
    time.sleep(2)
    screen("4-website")
    return ok


@check("still running")
def _():
    return app.poll() is None


app.terminate()
try:
    app.wait(10)
except subprocess.TimeoutExpired:
    app.kill()
log.close()
print(open(f"{OUT}/seek.log").read()[-3000:])
print("all good" if not failed else f"{len(failed)} failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
