#!/usr/bin/env python3
"""A video goes on where you were after its tab slept, and after Seek restarted.

    python tools/smoke/video.py <the seek program>

Takes about a minute. Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import functools, http.server, json, os, re, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=HERE))
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"
data = tempfile.mkdtemp(prefix="seek-video-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False, "restoreSession": True}, open(f"{data}/settings.json", "w"))
json.dump({"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow"}}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_SUSPEND_SECS="3", SEEK_SLEEP_SECS="8", NO_PROXY="*", no_proxy="*")


def start():
    if os.path.exists(f"{data}/control.json"):
        os.remove(f"{data}/control.json")
    p = subprocess.Popen([os.path.abspath(sys.argv[1])], env=env)
    until(lambda: call("list_tabs") is not None, 40)
    time.sleep(2)
    return p


def stop(p):
    p.terminate()
    try:
        p.wait(10)
    except subprocess.TimeoutExpired:
        p.kill()


def call(tool, **args):
    c = json.load(open(f"{data}/control.json"))
    q = urllib.request.Request(f"http://127.0.0.1:{c['port']}/call", json.dumps({"tool": tool, "args": args, "agent": "Claude"}).encode(), {"Authorization": "Bearer " + c["token"], "Content-Type": "application/json"})
    try:
        r = json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=60))
    except urllib.error.HTTPError as e:
        r = json.loads(e.read())
    if not r.get("ok"):
        raise RuntimeError(f"{tool}: {r.get('error')}")
    return r["result"]


def until(what, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, ValueError, RuntimeError):
            r = None
        if r:
            return r
        time.sleep(0.3)
    return None


def where(tab):
    """Seconds into the long film, or None (not there yet, or the ad)."""
    m = re.search(r"at (\d+) of 120", json.dumps(call("read_page", tabId=tab)))
    return int(m[1]) + 1 if m else None  # + 1: 0 is an answer too


def state(tab):
    return next(t["state"] for t in call("list_tabs")["tabs"] if t["tabId"] == tab)


def goes_on(name, tab):
    """Looks at the tab: soon at the minute you left it at, and stays there."""
    call("select_tab", tabId=tab)
    there = until(lambda: (where(tab) or 0) > 60, 12)
    time.sleep(2)
    at = where(tab) or 0
    ok = bool(there) and 60 < at < 100
    print("ok    " if ok else "FAILED", f"{name}: at {at - 1} s", flush=True)
    if not ok:
        failed.append(name)


failed = []
app = start()
try:
    tabs = {}
    for name, page in {"a video": "video.html", "in a frame": "video.html?frame", "after an ad": "video.html?ad"}.items():
        tabs[name] = t = call("open_url", url=f"{BASE}/{page}", show=True)["tabId"]
        if not until(lambda: where(t)):
            print("FAILED", name, "doesn't play here:", call("read_page", tabId=t))
            failed.append(name)
        if name == "after an ad":
            time.sleep(2)  # past its own jump back to the start
        call("click", tabId=t, selector="#minute")
        until(lambda: where(t) > 61)
        call("click", tabId=t, selector="#stop")
    call("open_url", url=f"{BASE}/two.html", show=True)
    if not until(lambda: all(state(t) == "asleep" for t in tabs.values()), 60):
        print("FAILED they don't sleep:", {n: state(t) for n, t in tabs.items()})
        failed.append("sleep")
    for name, t in tabs.items():
        goes_on(name + ", after a sleep", t)
    # Seek closed and opened again.
    call("select_tab", tabId=tabs["a video"])
    call("click", tabId=tabs["a video"], selector="#stop")
    time.sleep(2)
    stop(app)
    app = start()
    again = next(t["tabId"] for t in call("list_tabs")["tabs"] if t["url"].endswith("/video.html"))
    goes_on("a video, after a restart", again)
finally:
    stop(app)
print("all good" if not failed else f"failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
