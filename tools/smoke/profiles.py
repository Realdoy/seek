#!/usr/bin/env python3
"""Two profiles taking turns in one window (src-tauri/src/swap.rs), with a
built Seek, a test folder of its own, real keys and clicks.

    python3 tools/smoke/profiles.py <the seek program> <folder for pictures>

Windows, or Linux with xdotool, wmctrl, xwininfo and ImageMagick (without a screen: xvfb-run and
a window manager). Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import json, os, subprocess, sys, tempfile, time

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
WIN = sys.platform == "win32"
WAIT = 8  # seconds a profile out of sight stays ready, in this test
os.makedirs(OUT, exist_ok=True)
data = tempfile.mkdtemp(prefix="seek-profiles-")
work = os.path.join(data, "profiles", "p1")
os.makedirs(work)
json.dump({"list": [{"id": "main", "name": "Personal", "color": "#5b6cff"}, {"id": "p1", "name": "Work", "color": "#e5484d"}]}, open(f"{data}/profiles.json", "w"))
for d, color in ((data, "#5b6cff"), (work, "#e5484d")):
    json.dump({"onboardingDone": "99", "askedDefault": True, "askedClaudePlugin": True, "theme": "light", "accent": color}, open(f"{d}/settings.json", "w"))
log = open(f"{OUT}/profiles.log", "w")
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_TEST_PROFILES="1", SEEK_TIMING="1", SEEK_SUSPEND_SECS="300", SEEK_SLEEP_SECS=str(WAIT))
failed = []

if WIN:
    import ctypes
    from ctypes import wintypes
    user = ctypes.windll.user32
    user.SetProcessDPIAware()
    CODES = {"ctrl": 0x11, "shift": 0x10, "u": 0x55}

    def program(pid):
        h = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid)
        name, n = ctypes.create_unicode_buffer(500), wintypes.DWORD(500)
        if h:
            ctypes.windll.kernel32.QueryFullProcessImageNameW(h, 0, name, ctypes.byref(n))
            ctypes.windll.kernel32.CloseHandle(h)
        return name.value.lower()

    def handles():
        """{process: window} of the Seek windows that show."""
        found = {}
        @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        def each(h, _):
            pid, r = wintypes.DWORD(), wintypes.RECT()
            user.GetWindowRect(h, ctypes.byref(r))
            if user.IsWindowVisible(h) and r.right - r.left > 400 and r.bottom - r.top > 300:
                user.GetWindowThreadProcessId(h, ctypes.byref(pid))
                if program(pid.value) == PROGRAM.lower():
                    found[pid.value] = h
            return True
        user.EnumWindows(each, 0)
        return found

    def windows():
        """{process: (x, y, width, height)}"""
        out = {}
        for pid, h in handles().items():
            r = wintypes.RECT()
            user.GetWindowRect(h, ctypes.byref(r))
            out[pid] = (r.left, r.top, r.right - r.left, r.bottom - r.top)
        return out

    def front():
        pid = wintypes.DWORD()
        user.GetWindowThreadProcessId(user.GetForegroundWindow(), ctypes.byref(pid))
        return pid.value

    def keys(*names):
        for n in names:
            user.keybd_event(CODES[n], 0, 0, 0)
        for n in reversed(names):
            user.keybd_event(CODES[n], 0, 2, 0)

    def click(x, y):
        user.SetCursorPos(x, y)
        user.mouse_event(1, 1, 0, 0, 0)
        time.sleep(.1)
        user.mouse_event(2, 0, 0, 0, 0)
        user.mouse_event(4, 0, 0, 0, 0)

    def place(pid, x, y, w, h):
        user.MoveWindow(handles()[pid], x, y, w, h, True)

    def maximize(pid):
        user.ShowWindow(handles()[pid], 3)

    def close(pid):
        user.PostMessageW(handles()[pid], 0x10, 0, 0)

    def alive(pid):
        h = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid)
        code = wintypes.DWORD()
        ok = h and ctypes.windll.kernel32.GetExitCodeProcess(h, ctypes.byref(code)) and code.value == 259
        if h:
            ctypes.windll.kernel32.CloseHandle(h)
        return bool(ok)

    def screen(name):
        shot = "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{name}.png"
        subprocess.run(["powershell", "-NoProfile", "-Command", shot], check=False, timeout=40)
else:
    def x(*a):
        return subprocess.run(["xdotool", *map(str, a)], capture_output=True, text=True).stdout.split()

    def ids():
        out = {}
        for i in x("search", "--onlyvisible", "--class", "^seek$"):
            pid = x("getwindowpid", i)
            if pid:
                out[int(pid[0])] = i
        return out

    def windows():
        # xdotool finds nothing when any window goes away while it searches, so
        # an empty answer is checked with the windows it knew.
        out = look()
        if not out:
            for pid, (i, at) in known.items():
                if "IsViewable" in subprocess.run(["xwininfo", "-id", i], capture_output=True, text=True).stdout:
                    out[pid] = at
        return out or look()

    known = {}

    def look():
        out = {}
        for pid, i in ids().items():
            g = dict(v.split("=") for v in x("getwindowgeometry", "--shell", i) if "=" in v)
            if g and int(g["WIDTH"]) > 400:
                out[pid] = tuple(int(g[k]) for k in ("X", "Y", "WIDTH", "HEIGHT"))
                known[pid] = (i, out[pid])
        return out

    def front():
        return int((x("getactivewindow", "getwindowpid") or [0])[0])

    def keys(*names):
        x("key", "+".join(names))

    def click(px, py):
        x("mousemove", px, py, "click", 1)

    def place(pid, px, py, w, h):
        x("windowmove", ids()[pid], px, py, "windowsize", ids()[pid], w, h)

    def maximize(pid):
        subprocess.run(["wmctrl", "-i", "-r", ids()[pid], "-b", "add,maximized_vert,maximized_horz"])

    def close(pid):
        subprocess.run(["wmctrl", "-i", "-c", ids()[pid]])

    def alive(pid):
        try:
            return open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()[0] != "Z"
        except OSError:
            return False

    def screen(name):
        subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"], check=False, timeout=20)


def until(what, seconds=20, every=.02):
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


def near(a, b):
    return all(abs(p - q) <= 3 for p, q in zip(a, b))


def switch(old):
    """Ctrl+Shift+U, the other profile. (its process, how long, the most and fewest windows seen)"""
    until(lambda: front() == old, 5)
    time.sleep(.6)
    keys("ctrl", "shift", "u")
    time.sleep(1)
    screen(f"menu-{old}")
    # The menu hangs from the face in the column: Personal, below it Work.
    first = windows()[old]
    t, fewest, last = time.time(), 9, None
    click(first[0] + 100, first[1] + (200 if old == MAIN else 168))
    # GitHub's Windows machines stand still for some seconds about 7 to 10 minutes after they start.
    while time.time() - t < 40:
        now = windows()
        if os.environ.get("SEEK_TRACE") and str(now) != str(last):
            print(f"  {time.time() - t:.2f}", now)
        last = now
        fewest = min(fewest, len(now))
        if now and old not in now:
            break
        time.sleep(.01)
    took = time.time() - t
    time.sleep(.7)
    now = windows()
    new = next(iter(now), 0)
    return new, took, fewest, first, now.get(new, (0, 0, 0, 0)), len(now)


page = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www", "index.html")
app = subprocess.Popen([PROGRAM, page], env=env, stdout=log, stderr=log)
try:
    MAIN = next(iter(until(windows, 40) or {0: 0}))
    # The window is there long before the engine on a machine that starts it for the first time (20 s seen).
    until(lambda: "interface webview added" in open(f"{OUT}/profiles.log", errors="replace").read(), 60, .1)
    time.sleep(4)
    place(MAIN, 90, 70, 1000, 640)
    time.sleep(1)
    screen("p1-personal")
    print("windows", windows(), "front", front())

    new, took, fewest, was, now, n = switch(MAIN)
    WORK = new
    # Its first start can take a while: a key pressed before it has drawn is lost.
    time.sleep(3 if took > 3 else 0)
    screen("p2-work")
    check(new != MAIN and n == 1, "Work replaces Personal: one window", f"{took:.1f} s")
    check(new != MAIN and near(was, now), "in the same place and size", f"{was} {now}")
    check(fewest >= 1, "there was never no window")
    check(new != MAIN and front() == WORK, "Work has the keyboard")
    check(alive(MAIN), "Personal is still ready")

    back, took, fewest, was, now, n = switch(WORK)
    screen("p3-personal-again")
    check(back == MAIN and n == 1, "back: the same Personal as before", f"{took:.1f} s")
    check(near(was, now) and fewest >= 1, "same place, no gap", f"{was} {now}")
    check(front() == MAIN, "Personal has the keyboard")

    maximize(MAIN)
    time.sleep(1.5)
    new, took, fewest, was, now, n = switch(MAIN)
    screen("p4-work-full")
    check(new == WORK and n == 1 and near(was, now), "full size stays full size", f"{was} {now}")

    t = time.time()
    check(until(lambda: not alive(MAIN), WAIT + 15, .2), "Personal closes by itself after a while", f"{time.time() - t:.0f} s")
    check(alive(WORK) and len(windows()) == 1, "Work stays")

    new, took, fewest, was, now, n = switch(WORK)
    screen("p5-personal-new")
    check(new not in (MAIN, WORK, 0) and n == 1 and near(was, now), "Personal starts again in the same place", f"{took:.1f} s {was} {now}")
    MAIN = new
    close(MAIN)
    check(until(lambda: not alive(MAIN) and not alive(WORK), 12, .2), "closing the window you see closes everything")
except Exception:
    import traceback
    traceback.print_exc()
    screen("p-error")
    failed.append("the test itself")
finally:
    if WIN:
        subprocess.run(["taskkill", "/f", "/im", os.path.basename(PROGRAM)], capture_output=True) if os.environ.get("CI") else app.kill()
    else:
        for p in filter(str.isdigit, os.listdir("/proc")):
            try:
                if os.readlink(f"/proc/{p}/exe") == PROGRAM and data.encode() in open(f"/proc/{p}/environ", "rb").read():
                    os.kill(int(p), 15)
            except OSError:
                pass
log.close()
print(open(f"{OUT}/profiles.log").read()[-2000:])
print("all good" if not failed else f"{len(failed)} failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
