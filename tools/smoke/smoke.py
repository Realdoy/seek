#!/usr/bin/env python3
"""Starts a built Seek (any system) with an empty test profile, opens
pages in it and checks what depends on the system's web engine.

    python3 tools/smoke/smoke.py <the seek program> <folder for pictures>

Needs a screen (on Linux without one: xvfb-run, with a window manager) and
python only. Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import base64, ctypes, functools, http.server, json, os, re, shutil, subprocess, sys, tempfile, threading, time, traceback
import urllib.error, urllib.request
if sys.platform == "win32":
    import ctypes.wintypes

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
MAC, WIN = sys.platform == "darwin", sys.platform == "win32"
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www")
os.makedirs(OUT, exist_ok=True)
asked, failed = [], []


agents = {}


class Site(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        asked.append(self.path)
        agents[self.path] = self.headers.get("User-Agent")

    def do_GET(self):
        if self.path == "/tool":
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition", 'attachment; filename="seek-tool.exe"')
            self.send_header("Content-Length", "5000")
            self.end_headers()
            self.wfile.write(b"MZ" * 2500)
            return
        if self.path != "/big":
            return super().do_GET()
        asked.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Disposition", 'attachment; filename="seek-big.dat"')
        self.send_header("Content-Length", "3000000")
        self.end_headers()
        for _ in range(30):
            self.wfile.write(b"s" * 100_000)
            time.sleep(.15)

    def end_headers(self):
        if "attached" in self.path:
            self.send_header("Content-Disposition", 'attachment; filename="seek-smoke.txt"')
        super().end_headers()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Site, directory=HERE))
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"

SOUND = 60  # seconds for sound to come: more than a few only where the machine's own sound hangs
ONLY = os.environ.get("SEEK_SMOKE_ONLY")  # part of a check's name: just that one

data = tempfile.mkdtemp(prefix="seek-smoke-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "claudeUrl": f"{BASE}/link.html"}, open(f"{data}/settings.json", "w"))
everything = {"read": "allow", "act": "allow", "upload": "allow"}
json.dump({"version": 1, "agents": {"Claude": {"*": everything}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
log = open(f"{OUT}/seek.log", "w")
# The proxy settings of a build machine are not for pages on this computer.
env = dict(os.environ, SEEK_DATA_DIR=data, **({"SEEK_DEBUG_BLOCK": "1"} if sys.platform == "win32" else {}), NO_PROXY="localhost,127.0.0.1", no_proxy="localhost,127.0.0.1")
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
        if ONLY and not re.search(ONLY + "|typed in|starts and opens", name):
            return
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


@check("a tab opened only for a download goes by itself")
def _():
    call("select_tab", tabId=tab)
    before = {t["tabId"] for t in call("list_tabs")["tabs"]}
    list0 = len(json.load(open(f"{data}/downloads.json")))
    call("click", tabId=tab, selector="#savenew")
    def there():
        d = json.load(open(f"{data}/downloads.json"))
        return len(d) > list0 and d[0]["state"] == "done" and d[0]
    d = until(there)
    if not d:
        print(open(f"{data}/downloads.json").read()[:600], call("list_tabs"))
        return False
    os.remove(d["file"])
    def back():
        now = call("list_tabs")["tabs"]
        return {t["tabId"] for t in now} == before and next(t for t in now if t["tabId"] == tab).get("active", True)
    if not until(back, 8):
        print(call("list_tabs"))
        return False
    # A bigger one that takes its time: it isn't cut off.
    call("click", tabId=tab, selector="#bignew")
    d = until(lambda: next((x for x in json.load(open(f"{data}/downloads.json")) if "seek-big" in x["file"] and x["state"] == "done"), None), 25)
    if not d or os.path.getsize(d["file"]) != 3_000_000:
        print("the big one:", d, call("list_tabs"))
        return False
    os.remove(d["file"])
    if not until(back, 8):
        print("after the big one:", call("list_tabs"))
        return False
    if WIN:  # a program from a new tab: Seek's list asks "Keep?" (seek.log says so)
        call("click", tabId=tab, selector="#exenew")
        time.sleep(10)
        screen("2-program")
        log.flush()
        said = [l.strip() for l in open(f"{OUT}/seek.log", errors="replace") if "seek-tool" in l or l.startswith("download")]
        print("\n".join(said[-8:]))
        return any("be kept?" in l and "seek-tool" in l for l in said)
    return True


@check("a tab opened behind plays nothing until you look at it")
def _():
    heard = lambda what: sorted({a.split("-", 1)[1] for a in asked if a.startswith(f"/log?{what}-")})
    ran = lambda: heard("ran")
    def fresh():
        asked[:] = [a for a in asked if "/log?" not in a]
    # First in front: what plays by itself here (WebView2 itself holds back some
    # sound on a site nobody has clicked in yet). A build machine's sound can also
    # hang for a while, and then nothing plays in any tab: wait until it does, else
    # silence behind would prove nothing. A page that met the hang can stay
    # silent after it, so each try is a new one.
    usual, end = [], time.time() + SOUND
    while not usual and time.time() < end:
        fresh()
        other = call("open_url", url=f"{BASE}/play.html?front", show=True)["tabId"]
        until(ran, 10)
        time.sleep(6)
        usual = ran()
        call("close_tab", tabId=other)
    print("a tab in front:", usual)
    if not usual:
        print("no sound plays on this machine, not even in front")
        return False
    call("navigate", tabId=tab, url=f"{BASE}/index.html")
    call("select_tab", tabId=tab)
    before = {t["tabId"] for t in call("list_tabs")["tabs"]}
    until(lambda: "Seek smoke" in text(tab))
    fresh()
    call("click", tabId=tab, selector="#playnew")
    if not until(lambda: "/log?play-page" in asked):
        return False
    time.sleep(6)
    new = [t for t in call("list_tabs")["tabs"] if t["tabId"] not in before]
    print("started behind:", heard("began"), "played behind:", ran())
    # (On the Mac what has only an autoplay attribute doesn't even try behind.)
    if ran() or not {"later", "played"} <= set(heard("began")) or len(new) != 1:
        print(new)
        return False
    call("select_tab", tabId=new[0]["tabId"])
    looked = time.time()
    ok = until(lambda: ran() == ["autoplay", "frame", "later", "played"], SOUND)
    print("played once looked at:", ran(), f"after {time.time() - looked:.0f} s")
    # Its next page is like one in any tab in front.
    fresh()
    call("navigate", tabId=new[0]["tabId"], url=f"{BASE}/play.html?again")
    ok = until(lambda: set(ran()) >= set(usual), SOUND) and ok
    print("its next page:", ran())
    call("close_tab", tabId=new[0]["tabId"])
    call("select_tab", tabId=tab)
    return ok


@check("websites see a browser they know")
def _():
    ua = agents.get("/index.html")
    print(ua)
    return re.search(r"(Chrome|Version)/\d+[\d.]* .*Safari/", str(ua))


@check("another tab while a page is full screen: it shows, and full screen ends")
def _():
    one = call("open_url", url=f"{BASE}/full.html?1", show=True)["tabId"]
    two = call("open_url", url=f"{BASE}/full.html?2", show=True)["tabId"]
    if not until(lambda: "visible, normal" in text(two)):
        return False
    call("select_tab", tabId=one)
    until(lambda: "visible, normal" in text(one))
    call("click", tabId=one, selector="#name")
    call("press_key", tabId=one, key="f")
    if not until(lambda: "visible, full" in text(one), 6):
        print("no full screen from a key press here:", text(one))
        return True
    time.sleep(1)
    screen("3-full")
    call("select_tab", tabId=two)
    ok = until(lambda: "visible, normal" in text(two), 6)
    time.sleep(1)
    screen("3-after-full")
    ok = ok and "visible, normal" in text(two)
    print("the other tab:", text(two).split("\n")[-1])
    for t in (one, two):
        call("close_tab", tabId=t)
    call("select_tab", tabId=tab)
    return ok


@check("full screen of one part of a page, and of a frame")
def _():
    t = call("open_url", url=f"{BASE}/box.html", show=True)["tabId"]
    now = lambda *words: until(lambda: all(w in text(t) for w in words), 6)
    if not now("showing none"):
        return False
    call("click", tabId=t, selector="#name")
    call("press_key", tabId=t, key="f")
    ok = now("showing box, whole", "1 events", "rgb(1, 2, 3)", "screen true")
    screen("3-box-full")
    print("a box:", ok, text(t).split("showing")[1])
    call("press_key", tabId=t, key="o")
    back = now("showing none", "2 events", "rgb(255, 255, 255)", "screen false")
    print("back:", back, text(t).split("showing")[1])
    call("press_key", tabId=t, key="f")
    again = now("showing box, whole")
    call("press_key", tabId=t, key="Escape")
    esc = MAC or WIN or now("showing none", "screen false")
    print("again:", again, "Esc:", esc)
    if MAC or WIN:  # their engines do this themselves; Esc is theirs too
        call("close_tab", tabId=t)
        # Closed while it is still opening: the Mac's WebKit crashes if the page goes too soon.
        for wait in (0, 0.3, 1) if MAC else ():
            t = call("open_url", url=f"{BASE}/box.html", show=True)["tabId"]
            now("showing none")
            call("click", tabId=t, selector="#name")
            call("press_key", tabId=t, key="f")
            time.sleep(wait)
            call("close_tab", tabId=t)
            gone = until(lambda: all(x["tabId"] != t for x in call("list_tabs")["tabs"]), 25)
            print(f"closed after {wait} s:", gone)
            again = again and gone
        call("select_tab", tabId=tab)
        return ok and back and again
    framed = {}
    for f, want in (("frame", "full"), ("closed", "refused")):
        # Into the frame with Tab: its page is another site's.
        call("navigate", tabId=t, url=f"{BASE}/box.html?{f}")
        now("showing none", "frame: nothing")
        call("click", tabId=t, selector="#name")
        call("press_key", tabId=t, key="Tab")
        call("press_key", tabId=t, key="x")
        framed[f] = now(f"frame: {f} {want}") and (f == "closed" or now("showing frame, whole", "screen true"))
        print(f, framed[f], text(t).split("showing")[1])
        if f == "frame":
            screen("3-frame-full")
            call("press_key", tabId=t, key="Escape")
            framed["esc"] = now("showing none", "frame: frame normal", "screen false")
    call("close_tab", tabId=t)
    call("select_tab", tabId=tab)
    return ok and back and again and esc and all(framed.values())


@check("a frame of another site: an agent reads it and clicks in it")
def _():
    t = call("open_url", url=f"{BASE}/box.html", show=True)["tabId"]
    def button():
        frames = call("read_page", tabId=t)["page"].get("frames") or []
        return next((e["ref"] for f in frames for e in f["elements"] if e.get("label") == "button in a frame"), None)
    ref = until(button)
    start = time.time()
    button()
    took = time.time() - start
    print("the button:", ref, f"read in {took:.2f} s")
    call("click", tabId=t, ref=ref)
    ok = until(lambda: "frame: frame clicked" in text(t), 6)
    # The same frame again, and after a new page its number starts over.
    again = until(lambda: button() == ref)
    call("navigate", tabId=t, url=f"{BASE}/box.html?closed")
    call("click", tabId=t, ref=until(button))
    ok = ok and again and took < 3 and until(lambda: "frame: closed clicked" in text(t), 6)
    call("close_tab", tabId=t)
    call("select_tab", tabId=tab)
    return ok


if WIN or (not MAC and shutil.which("xdotool")):
    def hit(*names):
        """A real key press ("ctrl+t"), to whatever window is in front."""
        for name in names:
            if not WIN:
                # F11 by its place on the keyboard: xdotool on Fedora presses Alt with it.
                subprocess.run(["xdotool", "key", {"F11": "95"}.get(name, name)], timeout=20)
            else:
                codes = [{"ctrl": 0x11, "alt": 0x12, "F4": 0x73, "comma": 0xBC, "Escape": 0x1B, "Return": 0x0D, "F11": 0x7A}.get(k) or ord(k.upper()) for k in name.split("+")]
                for k in codes:
                    ctypes.windll.user32.keybd_event(k, 0, 0, 0)
                for k in reversed(codes):
                    ctypes.windll.user32.keybd_event(k, 0, 2, 0)
            time.sleep(1.5)

    def front():
        """The size of the window in front, and whether that is the whole screen."""
        if WIN:
            u, r = ctypes.windll.user32, ctypes.wintypes.RECT()
            u.GetWindowRect(u.GetForegroundWindow(), ctypes.byref(r))
            size, whole = (r.right - r.left, r.bottom - r.top), (u.GetSystemMetrics(0), u.GetSystemMetrics(1))
        else:
            out = lambda *a: subprocess.run(["xdotool", *a], capture_output=True, text=True, timeout=20).stdout.split()
            size, whole = tuple(out("getwindowgeometry", out("getactivewindow")[0])[-1].split("x")), tuple(out("getdisplaygeometry"))
        return size, size == whole

    def there_and_back(what):
        was = front()
        hit("F11")
        full = front()
        screen("f11-" + what)
        hit("F11")
        back = front()
        ok = not was[1] and full[1] and back == was
        print("     ", what, was, full, back)
        return ok

    @check("F11 on a page: the page gets the screen, and gives it back")
    def _():
        t = call("open_url", url=f"{BASE}/full.html?f11", show=True)["tabId"]
        until(lambda: "visible, normal" in text(t))
        time.sleep(1)
        high = lambda: int(text(t).split(" high")[0].split()[-1])
        was = high()
        hit("F11")
        full = high()
        hit("F11")
        print("      page", was, full, high())
        return there_and_back("page") and full != was and high() == was and "normal" in text(t)

    @check("F11 with a video full screen: both end; a video that ends leaves F11 alone")
    def _():
        t = next(t["tabId"] for t in call("list_tabs")["tabs"] if t["url"].endswith("?f11"))
        steps = []

        def step(name, whole, page):
            time.sleep(1.5)
            now = front()[1], next((w for w in ("full", "normal") if f"visible, {w}" in text(t)), "?")
            steps.append(now == (whole, page))
            print("      video:", name, now, "" if steps[-1] else f"but should be {(whole, page)}")

        def video():
            call("click", tabId=t, selector="#name")
            call("press_key", tabId=t, key="f")
            return until(lambda: "visible, full" in text(t), 6)

        if not video():
            print("no full screen from a key press here")
            return True
        step("on", True, "full")
        hit("F11")
        step("F11", False, "normal")
        hit("F11")
        step("F11 again", True, "normal")
        video()
        step("on", True, "full")
        hit("Escape")
        step("Esc", True, "normal")
        hit("F11")
        step("F11", False, "normal")
        if front()[1]:
            hit("F11")  # the next checks start from a window
        return all(steps)

    @check("F11 in a popup")
    def _():
        t = next(t["tabId"] for t in call("list_tabs")["tabs"] if t["url"].endswith("?f11"))
        was = front()
        call("click", tabId=t, selector="#pop")
        time.sleep(1)
        if front() == was:  # an agent's click isn't yours: no popup from it
            hit("Return")
            time.sleep(1.5)
        ok = front() != was and there_and_back("popup")
        hit("q")  # its page closes itself
        if front() != was:
            print("the popup stays when its page closes itself")
            hit("alt+F4")
            ok = False
        call("close_tab", tabId=t)
        return ok

    @check("a tab whose page closes itself goes, and you're back")
    def _():
        t = call("open_url", url=f"{BASE}/full.html?a", show=True)["tabId"]
        until(lambda: "visible" in text(t))
        tabs = lambda: [x["tabId"] for x in call("list_tabs")["tabs"]]
        before = tabs()
        call("click", tabId=t, selector="#tab")
        time.sleep(1)
        if tabs() == before:  # an agent's click isn't yours
            hit("Return")
        ok = until(lambda: len(tabs()) == len(before) + 1, 5) and until(lambda: tabs() == before, 8) and until(lambda: "visible" in text(t), 4)
        call("close_tab", tabId=t)
        return ok

    @check("F11 on a new tab, in the command bar and in Settings")
    def _():
        call("select_tab", tabId=tab)
        ok = []
        for what, key in (("new-tab", "ctrl+t"), ("command-bar", "ctrl+k"), ("settings", "ctrl+comma")):
            hit("Escape", key)
            ok.append(there_and_back(what))
        hit("Escape")
        call("select_tab", tabId=tab)
        return all(ok)

    @check("F11 in the Claude window")
    def _():
        was = front()
        hit("ctrl+j")
        until(lambda: front() != was, 10)
        time.sleep(2)
        screen("claude")
        ok = front() != was and there_and_back("claude")
        hit("ctrl+j")
        call("select_tab", tabId=tab)
        return ok


if MAC:
    @check("the right-click menu on a link has VirusTotal")
    def _():
        size = subprocess.run(["osascript", "-e", 'tell application "Finder" to get bounds of window of desktop'], capture_output=True, text=True, timeout=30).stdout
        w, h = [int(n) for n in size.split(",")[2:]] if size.count(",") == 3 else (1024, 768)
        press = lambda *a: subprocess.run(["osascript", "-l", "JavaScript", os.path.join(os.path.dirname(os.path.abspath(__file__)), "mac-menu.js"), *map(str, a)], capture_output=True, text=True, timeout=120)
        # macOS asks about Python and the local network: no menu opens until "Don't Allow".
        press(w // 2 - 60, 393, "left")
        t = call("open_url", url=f"{BASE}/biglink.html", show=True)["tabId"]
        until(lambda: "a link everywhere" in text(t))
        time.sleep(2)
        r = press(w // 2 + 60, h // 2, "check", f"{OUT}/4-menu.png")
        print("screen", w, h, r.stdout.strip(), r.stderr[-400:])
        ok = until(lambda: any("virustotal.com" in x["url"] for x in call("list_tabs")["tabs"]), 10)
        screen("4-after-menu")
        call("select_tab", tabId=tab)
        return ok


@check("back and forward")
def _():
    call("navigate", tabId=tab, url=f"{BASE}/two.html")
    until(lambda: "second page" in text(tab))
    call("go", tabId=tab, to="back")
    return until(lambda: "Seek smoke" in text(tab), 8)


screen("3-end")


if WIN:
    # Real mouse and keys: what WebView2 draws in Edge's look is Seek's here (pagelook.rs).
    import ctypes
    user = ctypes.windll.user32

    def ps(code):
        r = subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -A UIAutomationClient,UIAutomationTypes;" + code], capture_output=True, text=True, timeout=60)
        return r.stdout.strip()

    def find(name, tries=6):
        """The middle of the thing with this name, in screen pixels."""
        for _ in range(tries):
            at = ps(f"$c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,'{name}');"
                    "$e=[Windows.Automation.AutomationElement]::RootElement.FindFirst('Descendants',$c);"
                    "if($e){$r=$e.Current.BoundingRectangle;\"$([int]($r.X+$r.Width/2)) $([int]($r.Y+$r.Height/2))\"}")
            if at:
                return tuple(map(int, at.split()))
            time.sleep(1)

    def move(x, y):
        user.SetCursorPos(x, y)
        user.mouse_event(1, 1, 0, 0, 0)

    def press(right=False):
        user.mouse_event(8 if right else 2, 0, 0, 0, 0)
        time.sleep(.05)
        user.mouse_event(16 if right else 4, 0, 0, 0, 0)

    def keys(*codes):
        for k in codes:
            user.keybd_event(k, 0, 0, 0)
        for k in reversed(codes):
            user.keybd_event(k, 0, 2, 0)

    @check("a download leaves its page there; one that can't be reached gets the card")
    def _():
        call("navigate", tabId=tab, url=f"{BASE}/index.html")
        until(lambda: "Seek smoke" in text(tab))
        call("click", tabId=tab, selector="#save")
        time.sleep(3)
        screen("4-after-download")
        if find("Try again", 2):
            print("the card shows over a page that is there")
            return False
        try:
            call("navigate", tabId=tab, url="http://localhost:47999/")
        except RuntimeError as e:
            print(e)
        card = find("Try again", 10)
        # Away and back with the card showing: the next page must show (the
        # menu's check, next, needs to see it).
        other = next(t["tabId"] for t in call("list_tabs")["tabs"] if t["tabId"] != tab)
        call("select_tab", tabId=other)
        call("select_tab", tabId=tab)
        time.sleep(1)
        screen("4-card")
        return bool(card)

    @check("right-click after resting on a link: Seek's menu shows and stays")
    def _():
        call("navigate", tabId=tab, url=f"{BASE}/link.html")
        until(lambda: "link to check" in text(tab))
        time.sleep(2)
        at = find("a link to check")
        for n in range(5):
            move(*at)
            time.sleep(1.2)  # its address shows by now
            if n == 0:
                screen("5-link-address")
            press(right=True)
            time.sleep(1.5)
            if n == 0:
                screen("6-menu")
            if not find("Check link with VirusTotal", 2):
                screen("6-menu-missing")
                print("no menu in round", n + 1)
                return False
            keys(0x1B)
            time.sleep(.5)
            if find("Check link with VirusTotal", 1):
                print("Esc didn't close it")
                return False
        return True

    @check("a click in the menu runs its entry")
    def _():
        before = len(call("list_tabs")["tabs"])
        move(*find("a link to check"))
        press(right=True)
        time.sleep(1.5)
        move(*find("Open link in new tab"))
        press()
        return until(lambda: len(call("list_tabs")["tabs"]) > before, 8)

    @check("Watch: you go along when the agent changes tabs, and its cursor is always there")
    def _():
        front_tab = lambda: next((t["tabId"] for t in call("list_tabs")["tabs"] if t["active"]), None)
        cursor = lambda t: until(lambda: "cursor here" in text(t), 6)
        call("select_tab", tabId=tab)
        one = call("open_url", url=f"{BASE}/watch.html?one")["tabId"]
        away = front_tab() == tab  # nobody watches yet
        text(one)
        move(*find("Watch"))
        press()
        steps = {"not before you ask": away, "watch": until(lambda: front_tab() == one, 6), "there at once": cursor(one)}
        two = call("open_url", url=f"{BASE}/watch.html?two")["tabId"]
        steps["a new tab"] = front_tab() == two
        steps["on the new tab"] = cursor(two)
        screen("7-watch")
        call("click", tabId=one, selector="#next")
        steps["back to the first"] = front_tab() == one
        steps["on the page a click opened"] = until(lambda: "Page next" in text(one), 6) and cursor(one)
        time.sleep(10)  # it thinks: the card says "finished", you still watch
        steps["after a pause"] = cursor(one)
        call("read_page", tabId=two)
        steps["on after a pause"] = front_tab() == two
        call("close_tab", tabId=two)
        three = call("open_url", url=f"{BASE}/watch.html?three")["tabId"]
        steps["after it closed a tab"] = front_tab() == three
        # You pick another tab: the agent leaves you there.
        print("      following:", steps)
        keys(0x11, 0x31)  # Ctrl+1: the first tab
        steps["you pick a tab"] = until(lambda: front_tab() == one, 6)
        text(three)
        steps["left alone there"] = front_tab() == one
        print("      you leave:", list(steps.items())[-2:])
        for t in (one, three):
            call("close_tab", tabId=t)
        call("select_tab", tabId=tab)
        return all(steps.values())

    @check("Ctrl+F with real keys: Seek's box on a page")
    def _():
        t = call("open_url", url=f"{BASE}/index.html", show=True)["tabId"]
        until(lambda: "Seek smoke" in text(t))
        time.sleep(1)
        keys(0x11, 0x46)
        time.sleep(1)
        for c in "SMOKE":
            keys(ord(c))
        time.sleep(1)
        screen("7-find")
        return bool(find("Find on page", 3))

    @check("Ctrl+F in a PDF opens (see the picture)")
    def _():
        call("open_url", url=f"{BASE}/page.pdf", show=True)
        time.sleep(5)
        keys(0x11, 0x46)
        time.sleep(1.5)
        screen("8-pdf-find")
        keys(0x1B)
        return True


# (Not Wikipedia: it turns GitHub's machines away.)
@check("a real website")
def _():
    t = call("open_url", url="https://docs.python.org/3/", show=True)["tabId"]
    ok = until(lambda: "Library reference" in call("read_page", tabId=t)["page"]["text"], 30)
    time.sleep(2)
    screen("4-website")
    return ok


@check("still running")
def _():
    if app.poll() is not None and MAC:  # what macOS wrote down about it
        import glob
        time.sleep(10)
        for f in glob.glob(os.path.expanduser("~/Library/Logs/DiagnosticReports/seek*.ips")):
            r = json.loads(open(f).read().split("\n", 1)[1])
            print(r.get("exception"), r.get("asi"), r.get("lastExceptionBacktrace", [])[:3])
            for x in r["threads"][r.get("faultingThread", 0)]["frames"][:40]:
                print("  ", r["usedImages"][x["imageIndex"]].get("name"), x.get("symbol", x["imageOffset"]))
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
