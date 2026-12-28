#!/usr/bin/env python3
"""Closes a built Seek and opens it again, quickly and slowly, and looks at the
screen each time: is there a window, is its interface drawn, is the tab you were
on back and in its place, do the others still open, is the window where it was?

    python3 tools/smoke/reopen.py <the seek program> <folder for pictures>

Windows, or Linux with xdotool, wmctrl and ImageMagick (without a screen: xvfb-run
and a window manager). Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import http.server, json, os, subprocess, sys, tempfile, threading, time, traceback

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
WIN = sys.platform == "win32"
os.makedirs(OUT, exist_ok=True)
COLUMN = 260
WAITS = [None, 0, 0, .05, .15, .3, .6, 1, 2, 5, 10]
ROW = 180  # where the first tab is in the column
# Tab n is a page of one colour, so a look at the screen tells which one shows.
COLORS = [(200, 30, 30), (30, 160, 60), (30, 60, 200), (200, 160, 20), (150, 40, 170), (20, 160, 170)]


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        name = self.path.strip("/")
        body = b""
        if name.isdigit() and int(name) < len(COLORS):
            body = ("<!doctype html><title>Tab %s</title><style>html{background:rgb(%d,%d,%d)}</style>" % (name, *COLORS[int(name)])).encode()
        self.send_response(200 if body else 404)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"

data = tempfile.mkdtemp(prefix="seek-reopen-")
threading.Timer(600, lambda: (print("took too long", flush=True), os._exit(1))).start()
json.dump({"onboardingDone": "99", "askedDefault": True, "askedClaudePlugin": True, "theme": "light", "liquidGlass": False, "httpsFirst": False}, open(f"{data}/settings.json", "w"))
now = int(time.time())
json.dump({
    "spaces": [{"id": 1, "name": "Personal", "color": "#5b6cff", "icon": "", "active": 2, "split": None, "separate": False, "agent": ""}],
    "activeSpace": 1,
    "tabs": [{"id": n + 2, "space": 1, "url": f"{BASE}/{n}", "title": f"Tab {n}", "lastSeen": now} for n in range(len(COLORS))],
}, open(f"{data}/session.json", "w"))
log = open(f"{OUT}/reopen.log", "w")
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_TEST_PROFILES="1", SEEK_TIMING="1", NO_PROXY="localhost,127.0.0.1", no_proxy="localhost,127.0.0.1")
failed = []

if WIN:
    import ctypes
    from ctypes import wintypes
    user, gdi, kernel = ctypes.windll.user32, ctypes.windll.gdi32, ctypes.windll.kernel32
    user.SetProcessDPIAware()
    P, I = ctypes.c_void_p, ctypes.c_int
    for f in (user.GetDC, gdi.CreateCompatibleDC, gdi.CreateCompatibleBitmap, gdi.SelectObject, kernel.OpenProcess):
        f.restype = P
    user.GetDC.argtypes = gdi.CreateCompatibleDC.argtypes = gdi.DeleteObject.argtypes = gdi.DeleteDC.argtypes = [P]
    user.ReleaseDC.argtypes = gdi.SelectObject.argtypes = [P, P]
    gdi.CreateCompatibleBitmap.argtypes = [P, I, I]
    gdi.BitBlt.argtypes = [P, I, I, I, I, P, I, I, wintypes.DWORD]
    gdi.GetDIBits.argtypes = [P, P, wintypes.UINT, wintypes.UINT, P, P, wintypes.UINT]
    kernel.QueryFullProcessImageNameW.argtypes = [ctypes.c_void_p, wintypes.DWORD, ctypes.c_wchar_p, ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [ctypes.c_void_p]

    def program(pid):
        h = kernel.OpenProcess(0x1000, False, pid)
        name, n = ctypes.create_unicode_buffer(500), wintypes.DWORD(500)
        if h:
            kernel.QueryFullProcessImageNameW(h, 0, name, ctypes.byref(n))
            kernel.CloseHandle(h)
        return name.value.lower()

    def windows():
        """{handle: (x, y, width, height)} of the Seek windows that show."""
        found = {}
        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def each(h, _):
            r, pid = wintypes.RECT(), wintypes.DWORD()
            user.GetWindowRect(h, ctypes.byref(r))
            if user.IsWindowVisible(h) and r.right - r.left > 400 and r.bottom - r.top > 300:
                user.GetWindowThreadProcessId(h, ctypes.byref(pid))
                if program(pid.value) == PROGRAM.lower():
                    found[h] = (r.left, r.top, r.right - r.left, r.bottom - r.top)
            return True
        user.EnumWindows(each, 0)
        return found

    def pixels(points):
        """The screen's colours there. In one go: asking for one pixel takes a whole frame."""
        w, h = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
        dc = user.GetDC(None)
        mem = gdi.CreateCompatibleDC(dc)
        pic = gdi.CreateCompatibleBitmap(dc, w, h)
        old = gdi.SelectObject(mem, pic)
        gdi.BitBlt(mem, 0, 0, w, h, dc, 0, 0, 0xCC0020)
        gdi.SelectObject(mem, old)
        head = (ctypes.c_uint32 * 10)(40, w, 2**32 - h, 1 | 32 << 16)  # top row first, 4 bytes each
        raw = ctypes.create_string_buffer(w * h * 4)
        gdi.GetDIBits(mem, pic, 0, h, raw, head, 0)
        gdi.DeleteObject(pic)
        gdi.DeleteDC(mem)
        user.ReleaseDC(None, dc)
        body, out = raw.raw, []
        for px, py in points:
            i = (min(max(int(py), 0), h - 1) * w + min(max(int(px), 0), w - 1)) * 4
            out.append((body[i + 2], body[i + 1], body[i]))
        return out

    def click(px, py):
        user.SetCursorPos(int(px), int(py))
        user.mouse_event(1, 1, 0, 0, 0)
        time.sleep(.1)
        user.mouse_event(2, 0, 0, 0, 0)
        user.mouse_event(4, 0, 0, 0, 0)

    def engines():
        """How many of WebView2's processes there are."""
        return subprocess.run(["tasklist", "/fi", "imagename eq msedgewebview2.exe", "/nh"], capture_output=True, text=True).stdout.lower().count("msedgewebview2.exe")

    def place(h, x, y, w, hh):
        user.MoveWindow(h, x, y, w, hh, True)

    def maximize(h):
        user.ShowWindow(h, 3)

    def close(h):
        user.PostMessageW(h, 0x10, 0, 0)

    def running():
        r = subprocess.run(["tasklist", "/fi", f"imagename eq {os.path.basename(PROGRAM)}", "/nh"], capture_output=True, text=True).stdout
        return os.path.basename(PROGRAM).lower() in r.lower()

    def screen(name):
        shot = "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{name}.png"
        subprocess.run(["powershell", "-NoProfile", "-Command", shot], check=False, timeout=40)
else:
    def x(*a):
        return subprocess.run(["xdotool", *map(str, a)], capture_output=True, text=True).stdout.split()

    def windows():
        out = {}
        for i in x("search", "--onlyvisible", "--class", "^seek$"):
            g = dict(v.split("=") for v in x("getwindowgeometry", "--shell", i) if "=" in v)
            if g and int(g["WIDTH"]) > 400:
                out[i] = tuple(int(g[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))
        return out

    def pixels(points):
        raw = subprocess.run(["import", "-silent", "-window", "root", "-depth", "8", "ppm:-"], capture_output=True).stdout
        head = raw.split(b"\n", 3)
        w, h = map(int, head[1].split())
        body = head[3]
        out = []
        for px, py in points:
            i = (min(max(int(py), 0), h - 1) * w + min(max(int(px), 0), w - 1)) * 3
            out.append(tuple(body[i:i + 3]))
        return out

    def click(px, py):
        x("mousemove", int(px), int(py), "click", 1)

    def engines():
        return subprocess.run(["pgrep", "-c", "WebKitWebProces"], capture_output=True, text=True).stdout.strip()

    def place(h, px, py, w, hh):
        x("windowmove", h, px, py, "windowsize", h, w, hh)

    def maximize(h):
        subprocess.run(["wmctrl", "-i", "-r", h, "-b", "add,maximized_vert,maximized_horz"])

    def close(h):
        subprocess.run(["wmctrl", "-i", "-c", h])

    def running():
        for p in filter(str.isdigit, os.listdir("/proc")):
            try:
                if os.readlink(f"/proc/{p}/exe") == PROGRAM:
                    return True
            except OSError:
                pass
        return False

    def screen(name):
        subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"], check=False, timeout=20)


SCREEN = (user.GetSystemMetrics(0), user.GetSystemMetrics(1)) if WIN else tuple(map(int, x("getdisplaygeometry")))


def until(what, seconds=20, every=.05):
    end = time.time() + seconds
    while time.time() < end:
        r = what()
        if r:
            return r
        time.sleep(every)
    return False


def check(ok, name, more=""):
    print("ok    " if ok else "FAILED", name, more, flush=True)
    if not ok:
        failed.append(name)
        screen("x-" + "".join(c if c.isalnum() else "-" for c in name)[:60])
    return ok


def near(a, b, by=12):
    return all(abs(p - q) <= by for p, q in zip(a, b))


def shows(n):
    """Tab n's page fills its place: looked at near its corners and in the middle."""
    w = next(iter(windows().values()), None)
    if not w:
        return False
    X, Y, W, H = w
    W, H = min(W, SCREEN[0] - X), min(H, SCREEN[1] - 60 - Y)  # a small screen, a taskbar
    at = [(X + COLUMN + 40, Y + 40), (X + W - 40, Y + H - 40), (X + COLUMN + 40, Y + H - 40), (X + (COLUMN + W) / 2, Y + H / 2)]
    return all(near(p, COLORS[n]) for p in pixels(at))


def drawn():
    """The column has text in it: dark grey, which neither the window nor what's behind it has."""
    w = next(iter(windows().values()), None)
    if not w:
        return False
    X, Y, _, _ = w
    dark = [p for p in pixels([(X + a, Y + b) for a in range(20, COLUMN - 20) for b in range(50, 360, 2)]) if max(p) < 130 and max(p) - min(p) < 25]
    return len(dark) > 60


def pick(n):
    """Clicks tab n in the column. (A made-up click can get lost: up to three.)"""
    for again in range(3):
        w = next(iter(windows().values()))
        click(w[0] + 100, w[1] + ROW + 34 * n)
        if until(lambda: shows(n), 5):
            return True
        print("  click again", flush=True)
    return False


def saved():
    try:
        return json.load(open(f"{data}/session.json"))
    except (OSError, ValueError):
        return {}


def start():
    app = subprocess.Popen([PROGRAM], env=env, stdout=log, stderr=log)
    print("  engine processes still there:", engines(), flush=True)
    return app


def tabs_there():
    return [t["url"] for t in saved().get("tabs", [])] == [f"{BASE}/{n}" for n in range(len(COLORS))]


def look(what, n, patience=12):
    """Everything that must be so after a start with tab n in front."""
    t = time.time()
    if not check(until(windows, 15), f"{what}: a window opens"):
        return False
    came = time.time() - t
    check(until(drawn, patience), f"{what}: the interface is drawn", f"window {came:.1f} s, drawn {time.time() - t:.1f} s")
    check(until(lambda: shows(n), patience), f"{what}: the tab you were on is back, in its place", f"{time.time() - t:.1f} s")
    steps = [l for l in open(f"{OUT}/reopen.log", errors="replace") if "webview added" in l]
    print("  engine started:", steps[-1].split("ms")[0].replace("timing", "").strip() if steps else "?", "ms", flush=True)
    check(until(tabs_there, 3), f"{what}: all tabs are there", "" if tabs_there() else str(saved().get("tabs"))[:600])
    return True


try:
    start()
    look("first start", 0, 60)  # the engine's first time on this machine
    n = 0
    # None: once the old Seek is gone completely. Else seconds after its window went.
    for i, wait in enumerate(WAITS):
        what = "reopened " + ("later" if wait is None else f"{wait} s after closing")
        h = next(iter(windows()), None)
        if not h:
            start()
            until(windows, 15)
            time.sleep(4)
            h = next(iter(windows()))
        n = (n + 1 + i % 2) % len(COLORS)
        check(pick(n), f"{what}: a tab opens before it")
        close(h)
        until(lambda: not windows(), 10, .005)
        gone = time.time()
        if wait is None:
            until(lambda: not running(), 15)
            print(f"  the old one was gone {time.time() - gone:.2f} s after its window")
        else:
            time.sleep(wait)
        start()
        look(what, n)

    # The window comes back as you left it.
    h = next(iter(windows()))
    place(h, 70, 50, 1000, 620)
    time.sleep(1.5)
    was = next(iter(windows().values()))
    close(h)
    until(lambda: not running(), 15)
    start()
    look("moved and resized", n)
    is_now = next(iter(windows().values()), (0, 0, 0, 0))
    check(near(was, is_now, 3), "the window is where it was, as big as it was", f"{was} {is_now}")
    maximize(next(iter(windows())))
    time.sleep(1.5)
    was = next(iter(windows().values()))
    close(next(iter(windows())))
    until(lambda: not running(), 15)
    start()
    look("maximized", n)
    is_now = next(iter(windows().values()), (0, 0, 0, 0))
    check(near(was, is_now, 3), "a maximized window is maximized again", f"{was} {is_now}")
    screen("reopened")
except Exception:
    traceback.print_exc()
    screen("x-error")
    failed.append("the test itself")
finally:
    if WIN:
        # Only on a build machine: anywhere else that could be the Seek you use.
        if os.environ.get("CI"):
            subprocess.run(["taskkill", "/f", "/im", os.path.basename(PROGRAM)], capture_output=True)
    else:
        for p in filter(str.isdigit, os.listdir("/proc")):
            try:
                if os.readlink(f"/proc/{p}/exe") == PROGRAM and data.encode() in open(f"/proc/{p}/environ", "rb").read():
                    os.kill(int(p), 15)
            except OSError:
                pass
log.close()
print("--- what Seek said")
print("\n".join(l for l in open(f"{OUT}/reopen.log", errors="replace").read().splitlines() if not l.startswith("timing"))[-3000:])
print("all good" if not failed else f"{len(failed)} failed: {', '.join(failed)}")
sys.stdout.flush()
os._exit(1 if failed else 0)
