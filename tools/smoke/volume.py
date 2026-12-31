#!/usr/bin/env python3
"""Each tab's own volume in a built Seek for Windows, with a test folder of its own.

    pip install websocket-client
    python tools/smoke/volume.py <seek.exe>

How loud a sound really is gets read beside the page (in a script world of its
own), where the page's view of it (scripts/volume.js) doesn't reach.
"""
import http.server, json, os, subprocess, sys, tempfile, threading, time, urllib.request
import websocket

PORT = 9378
failed = []
RATE = 8000
WAV = b"RIFF" + (36 + RATE).to_bytes(4, "little") + b"WAVEfmt " + bytes([16, 0, 0, 0, 1, 0, 1, 0]) + RATE.to_bytes(4, "little") * 2 + bytes([1, 0, 8, 0]) + b"data" + RATE.to_bytes(4, "little") + bytes(128 + (i // 9 % 2) * 20 for i in range(RATE))


def check(ok, what, more=""):
    print(("ok    " if ok else "FAIL  ") + what + (f"  ({more})" if more != "" and not ok else ""), flush=True)
    if not ok:
        failed.append(what)


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        sound = self.path == "/tone.wav"
        frame = f'<iframe src="http://localhost:{server.server_port}/frame"></iframe>' if self.path != "/frame" else ""
        body = WAV if sound else f"<!doctype html><head><title>{self.path}</title></head><body><audio id=a src=/tone.wav loop></audio>{frame}".encode()
        self.send_response(200)
        self.send_header("content-type", "audio/wav" if sound else "text/html")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
threading.Thread(target=server.serve_forever, daemon=True).start()
SITE, FRAME = f"http://127.0.0.1:{server.server_port}", f"http://localhost:{server.server_port}/frame"


def until(f, secs=20):
    end = time.time() + secs
    while not (r := f()) and time.time() < end:
        time.sleep(0.3)
    return r


class Seek:
    def __init__(self, data):
        env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_SUSPEND_SECS="3", SEEK_SLEEP_SECS="600", SEEK_BROWSER_ARGS=f"--remote-debugging-port={PORT}")
        self.p = subprocess.Popen([os.path.abspath(sys.argv[1])], env=env)
        if not until(lambda: self.ui("!!(window.Seek && Seek.settings && Seek.settings.layout)") is True, 40):
            sys.exit("Seek's interface doesn't answer")

    def run(self, fits, js, beside=False):
        """A script's answer from the first page whose address fits; `beside` it, in a world of its own. None: no answer."""
        try:
            for t in json.load(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5)):
                if not fits(t["url"]) or not t.get("webSocketDebuggerUrl"):
                    continue
                ws = websocket.create_connection(t["webSocketDebuggerUrl"], timeout=5, suppress_origin=True)
                try:
                    def ask(method, **params):
                        ws.send(json.dumps({"id": 1, "method": method, "params": params}))
                        while (m := json.loads(ws.recv())).get("id") != 1:
                            pass
                        return m["result"]
                    more = {}
                    if beside:
                        top = ask("Page.getFrameTree")["frameTree"]["frame"]["id"]
                        more["contextId"] = ask("Page.createIsolatedWorld", frameId=top)["executionContextId"]
                    return ask("Runtime.evaluate", expression=js, awaitPromise=True, returnByValue=True, userGesture=True, **more)["result"].get("value")
                finally:
                    ws.close()
        except (OSError, KeyError, websocket.WebSocketException):
            pass
        return None

    def ui(self, js):
        return self.run(lambda url: url.split("://")[-1].split("#")[0] in ("tauri.localhost/", "tauri.localhost/index.html"), js)

    def ask(self, command, **args):
        return self.ui(f"window.__TAURI__.core.invoke({json.dumps(command)}, {json.dumps(args)})")

    def tab(self, path):
        return next((t for t in json.loads(self.ui("JSON.stringify(Seek.state.tabs)") or "[]") if t["url"].endswith(path)), None)

    def loud(self, url):
        """(what the page sees, how loud it is)"""
        fits = lambda u: u == url
        js = "(() => { const a = document.getElementById('a'); return a && Math.round(a.volume * 1000) / 1000; })()"
        return self.run(fits, js), self.run(fits, js, beside=True)

    def is_loud(self, what, url, real, sees=1):
        until(lambda: self.loud(url) == (sees, real), 15)
        now = self.loud(url)
        check(now == (sees, real), f"{what}: {round(real * 100)} %", now)

    def close(self):
        subprocess.run(["taskkill", "/pid", str(self.p.pid)], capture_output=True)
        try:
            self.p.wait(15)
        except subprocess.TimeoutExpired:
            subprocess.run(["taskkill", "/f", "/t", "/pid", str(self.p.pid)], capture_output=True)
        time.sleep(3)


data = tempfile.mkdtemp(prefix="seek-volume-")
json.dump({"onboardingDone": "99", "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False, "restoreSession": True, "holiday": "off"}, open(f"{data}/settings.json", "w"))
s = Seek(data)
try:
    ONE, TWO, OTHER = SITE + "/one", SITE + "/two", SITE + "/other"
    s.ask("open_url", input=OTHER)
    until(lambda: s.loud(OTHER)[0])
    s.ask("open_url", input=ONE)
    s.is_loud("at first", ONE, 1)
    s.is_loud("a frame of another site", FRAME, 1)
    plain = "Function.prototype.toString.call(HTMLMediaElement.prototype.play).startsWith('function play()')"
    check(s.run(lambda u: u == ONE, plain) is True, "nothing of the page is replaced at full volume")
    s.run(lambda u: u == ONE, "a.play().then(() => 1)")
    print("      heard here:", bool(until(lambda: s.tab("/one")["audible"], 10)))
    id = s.tab("/one")["id"]
    for v in (0.8, 0.55, 0.3):  # as the slider does
        s.ask("set_volume", id=id, volume=v)
    s.is_loud("turned down while it plays", ONE, 0.3)
    s.is_loud("the other tab", OTHER, 1)
    check(until(lambda: s.tab("/one")["volume"] == 0.3), "the interface knows", s.tab("/one"))
    time.sleep(1)
    s.run(lambda u: u == ONE, f"location.href = {json.dumps(TWO)}, 1")
    s.is_loud("its next page", TWO, 0.3)
    s.ask("set_volume", id=id, volume=0)
    check(until(lambda: s.tab("/two")["muted"]), "all the way down is muted")
    s.ask("toggle_mute", id=id)
    check(until(lambda: not s.tab("/two")["muted"] and s.tab("/two")["volume"] == 0.3), "unmuted: as loud as before", s.tab("/two"))
    s.ask("select_tab", id=s.tab("/other")["id"])
    check(until(lambda: s.tab("/two")["state"] == "suspended", 30), "frozen behind", s.tab("/two"))
    s.ask("set_volume", id=id, volume=0.5)
    time.sleep(1)
    s.ask("select_tab", id=id)
    s.is_loud("changed while frozen", TWO, 0.5)
    s.ask("select_tab", id=s.tab("/other")["id"])
    s.ask("sleep_tab", id=id)
    check(until(lambda: s.tab("/two")["state"] == "asleep"), "asleep")
    s.ask("select_tab", id=id)
    s.is_loud("after a sleep", TWO, 0.5)
    time.sleep(2)
    s.close()
    s = Seek(data)
    until(lambda: s.tab("/two"))
    s.ask("select_tab", id=s.tab("/two")["id"])
    s.is_loud("after Seek restarted", TWO, 0.5)
    s.ask("set_volume", id=s.tab("/two")["id"], volume=1)
    s.is_loud("and back up", TWO, 1)
finally:
    s.close()
print("all good" if not failed else f"failed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
