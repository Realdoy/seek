#!/usr/bin/env python3
"""On a Mac: pages that don't come, sites that ask for a name and password, and
links for other apps (all of it done by wkwebview.rs).

    python3 tools/smoke/mac.py <the seek program> <folder for pictures>

Only for test machines: it looks for windows with System Events, types in them,
and makes a small app (/tmp/SeekLink.app) that takes "seeklink:" links.
"""
import base64, http.server, json, os, socket, subprocess, sys, tempfile, threading, time, urllib.error, urllib.request

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
os.makedirs(OUT, exist_ok=True)
failed, seen = [], []
SECRET = "Basic " + base64.b64encode(b"anna:pass word").decode()


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        seen.append(self.path)
        if self.path == "/private" and self.headers.get("Authorization") != SECRET:
            self.send_response(401)
            self.send_header("WWW-Authenticate", 'Basic realm="router"')
            self.send_header("Content-Length", "6")
            self.end_headers()
            return self.wfile.write(b"go off")
        page = {
            "/links": "<title>links</title>Links<br><a id=app href='seeklink:hello'>app</a><br><a id=dead href='http://localhost:%d/late'>dead</a>" % LATE,
            "/private": "<title>private</title>You are in",
            "/late": "<title>late</title>Here after all",
        }.get(self.path, "<title>start</title>Start page").encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(page)))
        self.end_headers()
        self.wfile.write(page)


def serve(port=0):
    s = http.server.ThreadingHTTPServer(("127.0.0.1", port), Site)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return s.server_port


with socket.socket() as s:  # a port nobody answers on, yet
    s.bind(("127.0.0.1", 0))
    LATE = s.getsockname()[1]
BASE = f"http://localhost:{serve()}"

data = tempfile.mkdtemp(prefix="seek-mac-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True}, open(f"{data}/settings.json", "w"))
allow = {"read": "allow", "act": "allow", "upload": "allow"}
json.dump({"version": 1, "agents": {"Claude": {"*": allow}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
log = open(f"{OUT}/mac.log", "w")
app = subprocess.Popen([PROGRAM, f"{BASE}/"], env=dict(os.environ, SEEK_DATA_DIR=data, NO_PROXY="localhost,127.0.0.1"), stdout=log, stderr=log)


def until(what, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if r := what():
                return r
        except (OSError, KeyError, IndexError, ValueError, RuntimeError):
            pass
        time.sleep(0.25)
    return False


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


def later(tool, **args):
    """The same without waiting: a question on screen can hold up the answer."""
    def go():
        try:
            call(tool, **args)
        except Exception as e:
            print("  ", tool, e)
    threading.Thread(target=go, daemon=True).start()


def osa(script):
    return subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=60)


def screen(name):
    subprocess.run(["screencapture", "-x", f"{OUT}/mac-{name}.png"], timeout=20)


def lines():
    return open(f"{OUT}/mac.log").read()


def text(tab):
    return call("read_page", tabId=tab)["page"]["text"]


def shown(tab):
    return next(t for t in call("list_tabs")["tabs"] if t["tabId"] == tab)


def check(name):
    def run(f):
        try:
            ok = bool(f())
        except Exception as e:
            print("  ", type(e).__name__, e)
            ok = False
        print("ok    " if ok else "FAILED", name, flush=True)
        if not ok:
            failed.append(name)
            screen("failed-%d" % len(failed))
    return run


def enter(*keys):
    steps = "\n".join(f"{k}\ndelay 0.4" for k in keys)
    r = osa(f'tell application "System Events"\n{steps}\nend tell')
    if r.returncode:
        print("  ", r.stderr.strip())


def front():
    osa(f'tell application "System Events" to set frontmost of (first process whose unix id is {app.pid}) to true')
    time.sleep(0.5)


if not until(lambda: call("list_tabs")["tabs"], 60):
    print(lines()[-3000:])
    app.kill()
    sys.exit("Seek didn't start")
# macOS asks about Python and the local network, over everything: "Don't Allow".
size = osa('tell application "Finder" to get bounds of window of desktop').stdout
w = int(size.split(",")[2]) if size.count(",") == 3 else 1024
menu = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mac-menu.js")
print("screen", size.strip())
time.sleep(3)
screen("start")
subprocess.run(["osascript", "-l", "JavaScript", menu, str(w // 2 - 60), "393", "left"], timeout=60)
time.sleep(1)
screen("start-2")
front()
tab = call("list_tabs")["tabs"][0]["tabId"]
until(lambda: "Start page" in text(tab))


@check("a link to a site that doesn't answer: Seek says so, and the tab has its address")
def _():
    call("navigate", tabId=tab, url=f"{BASE}/links")
    until(lambda: "Links" in text(tab))
    later("click", tabId=tab, selector="#dead")
    ok = until(lambda: "no page (refused" in lines())
    time.sleep(2)
    screen("card")
    return ok and until(lambda: shown(tab)["url"] == f"http://localhost:{LATE}/late", 5)


@check("back from there: the page before it")
def _():
    call("go", tabId=tab, to="back")
    return until(lambda: "Links" in text(tab))


@check("Try again opens it once it answers")
def _():
    later("navigate", tabId=tab, url=f"http://localhost:{LATE}/late")
    until(lambda: lines().count("no page (refused") == 2)
    time.sleep(1)
    serve(LATE)
    later("go", tabId=tab, to="reload")
    ok = until(lambda: "Here after all" in text(tab))
    screen("card-gone")
    return ok


@check("a site that doesn't exist")
def _():
    later("navigate", tabId=tab, url="https://no-such-site-seek.invalid/")
    return until(lambda: "no page (name" in lines(), 30)


@check("a site with a wrong certificate")
def _():
    later("navigate", tabId=tab, url="https://expired.badssl.com/")
    ok = until(lambda: "no page (unsafe" in lines(), 30)
    time.sleep(1)
    screen("unsafe")
    return ok


@check("a site that asks for a name and password")
def _():
    later("navigate", tabId=tab, url=f"{BASE}/private")
    until(lambda: "/private" in seen)
    time.sleep(2)
    front()
    screen("sign-in")
    enter('keystroke "anna"', "keystroke tab", 'keystroke "pass word"', "keystroke return")
    return until(lambda: "You are in" in text(tab))


@check("a link for another app: Seek asks, and opens it there")
def _():
    got = "/tmp/seeklink.txt"
    if os.path.exists(got):
        os.remove(got)
    source = f'on open location u\ndo shell script "echo " & quoted form of u & " > {got}"\nend open location'
    subprocess.run(["osacompile", "-o", "/tmp/SeekLink.app", "-e", source], check=True)
    plist = "/tmp/SeekLink.app/Contents/Info.plist"
    subprocess.run(["plutil", "-replace", "CFBundleIdentifier", "-string", "app.seek.test.link", plist], check=True)
    subprocess.run(["plutil", "-replace", "CFBundleURLTypes", "-json", '[{"CFBundleURLName":"x","CFBundleURLSchemes":["seeklink"]}]', plist], check=True)
    subprocess.run(["codesign", "--force", "--deep", "-s", "-", "/tmp/SeekLink.app"], check=True)
    subprocess.run(["/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister", "-f", "/tmp/SeekLink.app"], check=True)
    call("navigate", tabId=tab, url=f"{BASE}/links")
    until(lambda: "Links" in text(tab))
    later("click", tabId=tab, selector="#app")
    time.sleep(3)
    front()
    screen("other-app")
    enter("keystroke return")
    return until(lambda: "seeklink:hello" in open(got).read(), 30)


@check("still running, and the page is still there")
def _():
    return app.poll() is None and "Links" in text(tab)


app.terminate()
try:
    app.wait(10)
except subprocess.TimeoutExpired:
    app.kill()
print(lines()[-2000:])
print("all good" if not failed else f"{len(failed)} failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
