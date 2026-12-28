#!/usr/bin/env python3
"""Sign-ins without a real button reach Seek, so it can offer to save the password.

    python tools/smoke/signin.py <the seek program>

Which pages count is tried in tools/ui-tests/passwords.js; this is whether what the
page says as it is left still arrives. Under a minute. Uses SEEK_DATA_DIR, so your
own Seek isn't touched.
"""
import functools, http.server, json, os, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

HERE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "www")


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=HERE))
threading.Thread(target=server.serve_forever, daemon=True).start()
PORT = server.server_port
data = tempfile.mkdtemp(prefix="seek-signin-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False}, open(f"{data}/settings.json", "w"))
json.dump({"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow"}}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_DEBUG_BLOCK="1", NO_PROXY="*", no_proxy="*")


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


def until(what, seconds=12):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, ValueError, RuntimeError, StopIteration):
            r = None
        if r:
            return r
        time.sleep(0.2)
    return None


def heard():
    return open(f"{data}/log.txt", errors="replace").read().count("sign-in sent on localhost")


failed = []
log = open(f"{data}/log.txt", "w")
app = subprocess.Popen([os.path.abspath(sys.argv[1])], env=env, stdout=log, stderr=log)
try:
    if not until(lambda: call("list_tabs") is not None, 40):
        sys.exit("Seek didn't start")
    time.sleep(2)
    for name, how in {
        "then the next page": "next=two.html",
        "then another site": f"next=http://127.0.0.1:{PORT}/two.html",
        "and the form is hidden": "hide",
        "in a frame": "frame",
    }.items():
        before = heard()
        tab = call("open_url", url=f"http://localhost:{PORT}/signin.html?{how}", show=True)["tabId"]
        if how != "frame":
            until(lambda: next(t for t in call("list_tabs")["tabs"] if t["tabId"] == tab)["title"] == "Ready")
            call("click", tabId=tab, selector="#go")
        n = until(lambda: heard() - before) or 0
        print("ok    " if n == 1 else "FAILED", f"a link as the button, {name}: told {n} times", flush=True)
        if n != 1:
            failed.append(name)
finally:
    app.terminate()
    try:
        app.wait(10)
    except subprocess.TimeoutExpired:
        app.kill()
    log.close()
if failed:
    print(open(f"{data}/log.txt", errors="replace").read()[-3000:])
    sys.exit(1)
