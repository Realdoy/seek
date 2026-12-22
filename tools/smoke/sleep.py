#!/usr/bin/env python3
"""Tabs behind go to sleep, but not one that plays or holds typed text.

    python tools/smoke/sleep.py <the seek program>

Takes about four minutes. Settings > Sleep is on "Sooner": frozen after 30 s,
and only the last tab behind stays loaded after 2 minutes. That early sleep is
Windows' only (WebKit can't freeze a page), so elsewhere nothing may sleep yet.
On Windows it also prints the memory before and after. Uses SEEK_DATA_DIR,
so your own Seek isn't touched.
"""
import functools, http.server, json, os, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

WIN = sys.platform == "win32"
HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=HERE))
threading.Thread(target=server.serve_forever, daemon=True).start()
data = tempfile.mkdtemp(prefix="seek-sleep-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False, "sleepPace": "sooner"}, open(f"{data}/settings.json", "w"))
json.dump({"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow"}}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
env = dict(os.environ, SEEK_DATA_DIR=data, NO_PROXY="*", no_proxy="*")
app = subprocess.Popen([os.path.abspath(sys.argv[1])], env=env)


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


def memory():
    if not WIN:
        return 0
    ps = "[math]::Round(((Get-Process seek,msedgewebview2 -ErrorAction SilentlyContinue | Measure-Object PrivateMemorySize64 -Sum).Sum)/1MB)"
    return int(subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.strip() or 0)


failed = []
try:
    for _ in range(160):
        if os.path.exists(f"{data}/control.json"):
            break
        time.sleep(0.25)
    time.sleep(3)
    tabs = {}
    for name in ["old one", "old two", "typed", "music", "last behind", "front"]:
        host = name.replace(" ", "-") + ".localhost" if WIN else "localhost"
        tabs[name] = t = call("open_url", url=f"http://{host}:{server.server_port}/heavy.html", show=True)["tabId"]
        time.sleep(4)
        if name == "typed":
            call("type", tabId=t, selector="#note", text="a letter that isn't sent yet")
        if name == "music":
            # A real key press: pages may not play before you touch them.
            call("type", tabId=t, selector="#note", text="")
            call("press_key", tabId=t, key="Tab")
            call("press_key", tabId=t, key="Enter")
            time.sleep(2)
    start = time.time()

    def look():
        by_id = {t["tabId"]: t for t in call("list_tabs")["tabs"]}
        return {n: (by_id[i]["state"], by_id[i]["title"]) for n, i in tabs.items()}

    before = memory()
    print("opened:", look(), f"{before} MB", flush=True)
    playing = look()["music"][1] == "Playing running"
    while time.time() - start < 175:
        time.sleep(25)
        print(f"{time.time() - start:4.0f} s", {n: s for n, (s, _) in look().items()}, flush=True)
    end, after = look(), memory()
    expected = {"old one": WIN, "old two": WIN, "typed": False, "music": False, "last behind": False, "front": False}
    for n, asleep in expected.items():
        ok = (end[n][0] == "asleep") == asleep
        if n == "music" and not playing:
            print("skip   music: this machine can't play")
            continue
        print("ok    " if ok else "FAILED", n, end[n][0], flush=True)
        if not ok:
            failed.append(n)
    if playing and end["music"][0] != "hidden":
        print("FAILED music was frozen")
        failed.append("music frozen")
    if WIN:
        print(f"memory: {before} MB with six pages, {after} MB after three minutes")
    if app.poll() is not None:
        failed.append("Seek stopped")
finally:
    app.terminate()
    try:
        app.wait(10)
    except subprocess.TimeoutExpired:
        app.kill()
print("all good" if not failed else f"failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
