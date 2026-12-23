#!/usr/bin/env python3
"""What real websites need from a browser, tried in a built Seek on Windows with
the small pages in tools/test-pages/sites: new windows, drag and drop, zoom,
pages that hang, tabs that must not sleep, the ad blocker inside frames.

    python tools/smoke/sites.py <the seek program> <folder for pictures>

Presses real keys and moves the mouse: for a build machine or a screen you
aren't using. Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import ctypes, http.server, json, os, subprocess, sys, tempfile, threading, time, traceback
import urllib.error, urllib.request

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PAGES = [os.path.join(TOOLS, "test-pages", "sites"), os.path.join(TOOLS, "smoke", "www")]
os.makedirs(OUT, exist_ok=True)
asked, posted, failed = [], [], []


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def answer(self, body, kind="text/html; charset=utf-8", code=200):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        asked.append(self.path)
        name = self.path.split("?")[0].strip("/")
        file = next((f for f in (os.path.join(p, name) for p in PAGES) if name and os.path.isfile(f)), None)
        if not file:
            return self.answer(b"ok", "text/plain", 200 if name in ("log", "inner-call") else 404)
        kind = {"pdf": "application/pdf", "png": "image/png", "js": "text/javascript"}.get(name.rsplit(".", 1)[-1], "text/html; charset=utf-8")
        self.answer(open(file, "rb").read(), kind)

    def do_POST(self):
        asked.append(self.path)
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if self.path == "/slow":
            time.sleep(40)  # an upload the server takes its time over
        posted.append(body.decode("latin-1")[:200])
        self.answer(b"<title>Sent</title><h1>Sent</h1>")


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
threading.Thread(target=server.serve_forever, daemon=True).start()
PORT = server.server_port
BASE = f"http://localhost:{PORT}"


def until(what, seconds=12):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, IndexError, ValueError, RuntimeError, StopIteration):
            r = None
        if r:
            return r
        time.sleep(0.2)
    return False


class Seek:
    """One running Seek with an empty profile."""

    def __init__(self, name, settings={}, sites={}, **env):
        self.data, self.name = tempfile.mkdtemp(prefix="seek-sites-"), name
        json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False, "holiday": "off", **settings}, open(f"{self.data}/settings.json", "w"))
        yes = {"read": "allow", "act": "allow", "upload": "allow"}
        json.dump({"version": 1, "agents": {"Claude": {"*": yes}}, "sites": sites}, open(f"{self.data}/permissions.json", "w"))
        self.log = open(f"{OUT}/seek-{name}.log", "w")
        env = dict(os.environ, SEEK_DATA_DIR=self.data, SEEK_DEBUG_BLOCK="1", NO_PROXY="*", no_proxy="*", **env)
        self.app = subprocess.Popen([PROGRAM, f"{BASE}/two.html"], env=env, stdout=self.log, stderr=self.log)
        if not until(lambda: os.path.exists(f"{self.data}/control.json") and self.tabs(), 40):
            self.stop()
            sys.exit(f"Seek ({name}) didn't start")
        time.sleep(2)

    def call(self, tool, **args):
        c = json.load(open(f"{self.data}/control.json"))
        q = urllib.request.Request(f"http://127.0.0.1:{c['port']}/call", json.dumps({"tool": tool, "args": args, "agent": "Claude"}).encode(), {"Authorization": "Bearer " + c["token"], "Content-Type": "application/json"})
        try:
            r = json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=60))
        except urllib.error.HTTPError as e:
            r = json.loads(e.read())
        if not r.get("ok"):
            raise RuntimeError(f"{tool}: {r.get('error')}")
        return r["result"]

    def tabs(self):
        return self.call("list_tabs")["tabs"]

    def tab(self, i):
        return next(t for t in self.tabs() if t["tabId"] == i)

    def open(self, path, show=True):
        t = self.call("open_url", url=path if "://" in path else BASE + path, show=show)["tabId"]
        time.sleep(1.5)
        return t

    def press(self, tab):
        """Presses the button after the page's text box with a real key (a click by script isn't you)."""
        self.call("type", tabId=tab, selector="#note", text="")
        self.call("press_key", tabId=tab, key="Tab")
        self.call("press_key", tabId=tab, key="Enter")

    def stop(self):
        self.app.terminate()
        try:
            self.app.wait(10)
        except subprocess.TimeoutExpired:
            self.app.kill()
        self.log.close()


def screen(name):
    shot = "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{name}.png"
    subprocess.run(["powershell", "-NoProfile", "-Command", shot], check=False, timeout=40)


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
            screen("sites-failed-" + "".join(c if c.isalnum() else "-" for c in name)[:50])
    return run


def logged(what, seconds=8):
    return until(lambda: f"/log?{what}" in asked, seconds)


user = ctypes.windll.user32


def find(name, tries=5):
    """The middle of the thing with this name on screen, in pixels."""
    code = ("Add-Type -A UIAutomationClient,UIAutomationTypes;"
            f"$c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,'{name}');"
            "$e=[Windows.Automation.AutomationElement]::RootElement.FindFirst('Descendants',$c);"
            "if($e){$r=$e.Current.BoundingRectangle;\"$([int]($r.X+$r.Width/2)) $([int]($r.Y+$r.Height/2))\"}")
    for _ in range(tries):
        at = subprocess.run(["powershell", "-NoProfile", "-Command", code], capture_output=True, text=True, timeout=60).stdout.strip()
        if at:
            return tuple(map(int, at.split()))
        time.sleep(1)


def move(x, y):
    user.SetCursorPos(x, y)
    user.mouse_event(1, 1, 0, 0, 0)


def click(at):
    move(*at)
    user.mouse_event(2, 0, 0, 0, 0)
    time.sleep(.05)
    user.mouse_event(4, 0, 0, 0, 0)


def keys(*codes):
    for k in codes:
        user.keybd_event(k, 0, 0, 0)
    for k in reversed(codes):
        user.keybd_event(k, 0, 2, 0)


CTRL = 0x11
s = Seek("windows")


def way(name):
    t = s.open(f"/open.html?do={name}")
    before = {x["tabId"] for x in s.tabs()}
    s.press(t)
    return t, before


@check("an empty window that gets its address later")
def _():
    way("blank")
    return logged("child-blank")


@check("a window its opener writes into")
def _():
    way("write")
    return logged("write-ok")


@check("an opened window talks with its opener")
def _():
    way("opener")
    return logged("child-opener") and logged("opener-heard") and logged("opener-answered")


@check("also from another site")
def _():
    way("other")
    return logged("child-other") and logged("other-heard")


@check("a form sent into a new tab keeps what was typed")
def _():
    way("post")
    return until(lambda: any("secret=moien" in p for p in posted))


@check("a link into a new tab is one tab beside its page")
def _():
    t, before = way("link")
    if not logged("child-link"):
        return False
    time.sleep(1)
    order = [x["tabId"] for x in s.tabs()]
    new = [i for i in order if i not in before]
    return len(new) == 1 and order.index(new[0]) == order.index(t) + 1 and s.tab(new[0])["title"] == "Opened: link"


def grouped(tab):
    """The saved session's group of a tab, and how many tabs are in it."""
    d = json.load(open(f"{s.data}/session.json", encoding="utf-8"))
    g = next(t for t in d["tabs"] if t["id"] == tab)["group"]
    return next((x["name"], x["auto"], sum(t["group"] == g for t in d["tabs"])) for x in d["groups"] if x["id"] == g)


@check("the page and its link tab are a group, named after the site")
def _():
    t, before = way("link")
    new = until(lambda: [x["tabId"] for x in s.tabs() if x["tabId"] not in before])
    ok = until(lambda: grouped(t) == grouped(new[0]) and grouped(t)[1:] == (True, 2) and grouped(t)[0] in BASE)
    screen("sites-group")
    return ok


@check("a new tab's first page has Seek's scripts")
def _():
    print([a for a in asked if "child-scripts" in a])
    s.log.flush()
    heard = [l.split("?")[-1].strip() for l in open(f"{OUT}/seek-windows.log", errors="replace") if l.startswith('message "pw"')]
    print("asked for passwords:", heard)
    if "opener" not in heard:  # "other" is plain http elsewhere: no passwords there
        return False
    return all(logged(f"child-scripts-{n}-yes", 1) for n in ("link", "opener", "blank", "other"))


@check("a PDF made by the page opens in a tab")
def _():
    t, before = way("pdf")
    ok = logged("pdf-opened") and until(lambda: [x for x in s.tabs() if x["tabId"] not in before and x["url"].startswith("blob:")])
    time.sleep(2)
    screen("sites-pdf")
    return ok


@check("a tab that closes itself is gone, and you are back")
def _():
    t, before = way("closes")
    return logged("child-closes") and until(lambda: {x["tabId"] for x in s.tabs()} == before, 6)


@check("a window nobody asked for stays shut, and Seek says so")
def _():
    n = len(s.tabs())
    s.open("/open.html?do=late")
    ok = logged("late-null") and not logged("child-late", 3) and len(s.tabs()) == n + 1
    screen("sites-popup-blocked")
    return ok and find("Open it")


@check("a link in a popup window opens a tab")
def _():
    n = len(s.tabs())
    way("popup")
    if not logged("child-popup"):
        return False
    time.sleep(2)
    screen("sites-popup")
    click(find("Forgot your password?"))
    ok = logged("child-from-popup")
    time.sleep(1)
    more = len(s.tabs()) - n
    # Closes the popup.
    subprocess.run(["powershell", "-NoProfile", "-Command", "$w=Get-Process seek|?{$_.MainWindowTitle -like '*Opened*'};if($w){$w.CloseMainWindow()}"], check=False)
    return ok and more == 2


# From here on a window of its own again, so nothing lies on top.
s.stop()
s = Seek("pages")


@check("dragging inside a page")
def _():
    s.open("/page.html")
    a, b = find("drag this card"), find("drop it here")
    print("from", a, "to", b)
    move(*a)
    user.mouse_event(2, 0, 0, 0, 0)
    time.sleep(.3)
    for i in range(1, 16):
        move(a[0] + (b[0] - a[0]) * i // 15, a[1] + (b[1] - a[1]) * i // 15)
        time.sleep(.05)
    time.sleep(.3)
    user.mouse_event(4, 0, 0, 0, 0)
    return logged("drag-start", 3) and logged("dropped-card", 3)


@check("zoom: Ctrl+wheel, Ctrl+plus, remembered for the site, Ctrl+0")
def _():
    t = s.open("/page.html")
    ratio = lambda i=t: int(s.tab(i)["title"].split()[-1])
    base = until(lambda: ratio())
    at = find("drop it here")
    click(at)
    keys(CTRL, 0xBB)
    plus = until(lambda: ratio() > base and ratio(), 4)
    user.keybd_event(CTRL, 0, 0, 0)
    user.mouse_event(0x800, 0, 0, 120, 0)
    time.sleep(.3)
    user.keybd_event(CTRL, 0, 2, 0)
    wheel = until(lambda: ratio() > (plus or base) and ratio(), 4)
    time.sleep(1)
    saved = json.load(open(f"{s.data}/sites.json")).get("localhost", {}).get("zoom")
    s.call("navigate", tabId=t, url=f"{BASE}/page.html?again")
    time.sleep(2)
    again = ratio()
    s.call("navigate", tabId=t, url=f"http://b.localhost:{PORT}/page.html")
    time.sleep(2)
    elsewhere = ratio()
    s.call("navigate", tabId=t, url=f"{BASE}/page.html")
    time.sleep(2)
    back = ratio()
    click(find("drop it here"))
    keys(CTRL, 0x30)
    time.sleep(1.5)
    reset = ratio()
    s.call("navigate", tabId=t, url=f"{BASE}/page.html?last")
    time.sleep(2)
    print(dict(base=base, plus=plus, wheel=wheel, saved=saved, again=again, elsewhere=elsewhere, back=back, reset=reset, after=ratio()))
    return plus and wheel and again == wheel and elsewhere == base and back == wheel and reset == base and ratio() == base


@check("ads in frames: a frame's own things load, an ad company's frame doesn't")
def _():
    t = s.open("/frames.html")
    s.call("navigate", tabId=t, url=f"{BASE}/frames.html?again")
    ok = until(lambda: "/inner-call" in asked and "/inner-pixel.png" in asked)
    time.sleep(1)
    s.log.flush()
    lines = [l for l in open(f"{OUT}/seek-pages.log", errors="replace") if l.startswith("req ") and ("inner" in l or "doubleclick" in l or "frames.html" in l)]
    print("".join(lines))
    inner = [l for l in lines if "inner-call" in l]
    ad = [l for l in lines if "ad.doubleclick.net/adi" in l]
    top = [l for l in lines if "/frames.html?again " in l and "kind=document" in l]
    return ok and inner and "b.localhost" in inner[0].split("page=")[1] and ad and "kind=subdocument" in ad[0] and "block=true" in ad[0] and top


@check("a page that hangs for a while is asked about, not closed")
def _():
    t = s.open("/page.html?do=hang")
    at = find("drop it here")
    s.press(t)
    click(at)
    for _ in range(10):  # it only counts as hanging once it leaves keys unanswered
        time.sleep(1.2)
        keys(0x41)
    time.sleep(3)
    screen("sites-hanging")
    asks = find("Wait", 2)
    s.log.flush()
    print([l.strip() for l in open(f"{OUT}/seek-pages.log", errors="replace") if l.startswith("process failed")])
    ok = logged("hang-over", 30) and until(lambda: s.tab(t)["title"] == "back again", 5)
    time.sleep(2)
    screen("sites-hanging-after")
    return ok and asks and not find("Wait", 1)


@check("still running")
def _():
    return s.app.poll() is None


s.stop()
bell = f"http://bell.localhost:{PORT}"
s = Seek("sleep", sites={"": {bell: {"notifications": "allow"}}}, SEEK_SUSPEND_SECS="4", SEEK_SLEEP_SECS="10")


@check("tabs behind sleep, but not with an upload, unsaved work, a call or notifications")
def _():
    kept = {}
    for n in ("unsaved", "nags", "call", "upload", "bell", "plain"):
        kept[n] = s.open(f"http://{n}.localhost:{PORT}/page.html?do={n}")
        if n in ("unsaved", "call", "upload"):
            s.press(kept[n])
    # A tab a page opened sleeps like any other.
    _, before = way("opener")
    kept["opened"] = until(lambda: [t["tabId"] for t in s.tabs() if t["tabId"] not in before])[0]
    kept["typed"] = s.open(f"http://typed.localhost:{PORT}/page.html")
    s.call("type", tabId=kept["typed"], selector="#note", text="not sent yet")
    s.open("/two.html")
    for _ in range(5):
        time.sleep(4)
        states = {n: s.tab(i)["state"] for n, i in kept.items()}
        print(states, flush=True)
    ticks = asked.count("/log?bell-tick")
    time.sleep(3)
    ticking = asked.count("/log?bell-tick") - ticks
    print("ticks in 3 s:", ticking)
    asleep = {n for n, st in states.items() if st == "asleep"}
    return asleep == {"nags", "plain", "opened"} and ticking >= 2


@check("the upload arrived whole")
def _():
    return logged("upload-done", 45)


@check("after the upload its tab may sleep")
def _():
    return until(lambda: any("//upload." in t["url"] and t["state"] == "asleep" for t in s.tabs()), 40)


s.stop()
print("\n".join(l for l in open(f"{OUT}/seek-sleep.log", errors="replace").read().splitlines() if "/slow" in l or not l.startswith("req "))[-3000:])
print("all good" if not failed else f"{len(failed)} failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
