#!/usr/bin/env python3
"""What websites ask, and what else the engine would draw in Edge's look: with
real mouse and keys on Windows (boxes.rs, print.rs, pagelook.rs).

    python tools/smoke/boxes.py <the seek program> <folder for pictures>

Uses SEEK_DATA_DIR, so your own Seek isn't touched. It makes a link type
"seek-test-app:" for this Windows user, and takes it away at the end.
"""
import base64, ctypes, http.server, json, os, shutil, ssl, subprocess, sys, tempfile, threading, time, traceback, urllib.error, urllib.request, winreg

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
ONLY = os.environ.get("SEEK_SMOKE_ONLY", "")
os.makedirs(OUT, exist_ok=True)
user = ctypes.windll.user32
user.SetProcessDPIAware()
threading.Timer(900, lambda: (print("took too long", flush=True), os._exit(1))).start()

PAGES = {
    "/": "<title>Start</title><h1>Boxes start</h1>",
    "/first": "<title>First</title><p id=o>nothing</p><script>o.textContent = 'said ' + confirm('Line one\\nand line two')</script>",
    "/name": "<title>Name</title><p id=o>nothing</p><script>setTimeout(() => o.textContent = 'name ' + prompt('Your name?', 'nobody'), 1500)</script>",
    "/many": "<title>Many</title><p id=o>nothing</p><script>setTimeout(() => { let n = 0; for (let i = 0; i < 6; i++) n += confirm('Number ' + i); o.textContent = 'yes ' + n }, 500)</script>",
    "/apps": "<title>Apps</title><style>a{display:block;font-size:40px;margin:30px}</style><a href='seek-test-app:hello there'>known app</a><a href='seek-no-such-app:x'>unknown app</a>",
    "/length": "<title>Length</title><p id=o></p><script>o.textContent = 'pages before: ' + (history.length - 1)</script>",
    "/leave": "<title>Leave</title><style>input{font-size:40px;margin:40px}</style><input aria-label='type here'><p>still here</p><script>onbeforeunload = (e) => { if (document.querySelector('input').value) e.preventDefault() }</script>",
    "/print": "<title>A page to print</title><h1>For paper</h1>" + "<p>One of many lines on this page, so that it needs more than one sheet.</p>" * 60,
}


SEEN = []


class Site(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        SEEN.append(self.path)
        body, status, extra = PAGES.get(self.path, ""), 200, {}
        if self.path == "/secret":
            if self.headers.get("Authorization") == "Basic " + base64.b64encode(b"ada:lovelace").decode():
                body = "<title>In</title><p>welcome in</p>"
            else:
                status, extra = 401, {"WWW-Authenticate": 'Basic realm="Test"'}
        elif self.path == "/own404":
            body, status = "<title>Own</title><p>our own not found page</p>", 404
        elif not body:
            status = 404
        self.send_response(status)
        for k, v in extra.items():
            self.send_header(k, v)
        if body:
            self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body.encode())))
        self.end_headers()
        self.wfile.write(body.encode())


def serve(context=None):
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    if context:
        s.socket = context.wrap_socket(s.socket, server_side=True)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    return s.server_port


PORT = serve()
BASE, HOST = f"http://localhost:{PORT}", f"localhost:{PORT}"

data = tempfile.mkdtemp(prefix="seek-boxes-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "holiday": "off", "httpsFirst": False}, open(f"{data}/settings.json", "w"))
json.dump({"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow", "upload": "allow"}}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
log = open(f"{OUT}/boxes.log", "w")
app = subprocess.Popen([PROGRAM, f"{BASE}/"], env=dict(os.environ, SEEK_DATA_DIR=data, NO_PROXY="localhost,127.0.0.1", no_proxy="localhost,127.0.0.1"), stdout=log, stderr=log)
failed = []


def until(what, seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, IndexError, ValueError, RuntimeError):
            r = None
        if r:
            return r
        time.sleep(.25)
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


def go(url):
    """Opens a tab in front; not waited for, as a page that asks isn't done loading."""
    before = {t["tabId"] for t in call("list_tabs")["tabs"]}
    threading.Thread(target=lambda: quietly(lambda: call("open_url", url=url, show=True)), daemon=True).start()
    return until(lambda: next((t["tabId"] for t in call("list_tabs")["tabs"] if t["tabId"] not in before), None))


def quietly(f):
    try:
        f()
    except Exception as e:
        print("     ", e)


def text(tab):
    return call("read_page", tabId=tab)["page"]["text"]


def screen(name):
    subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{name}.png"], timeout=60)


# One PowerShell for all looks at the screen's names: starting one takes seconds.
eyes = subprocess.Popen(["powershell", "-NoProfile", "-Command", "-"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
eyes.stdin.write("Add-Type -A UIAutomationClient,UIAutomationTypes\n")


def look(name):
    name = name.replace("'", "''")
    eyes.stdin.write(
        f"$c=New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::NameProperty,'{name}'); "
        "$o='-'; foreach($e in [Windows.Automation.AutomationElement]::RootElement.FindAll('Descendants',$c)){ $r=$e.Current.BoundingRectangle; if(-not $e.Current.IsOffscreen -and $r.Width -gt 1){ $o=\"$([int]($r.X+$r.Width/2)) $([int]($r.Y+$r.Height/2))\"; break } }; Write-Output \"at $o\"\n")
    while True:
        line = eyes.stdout.readline()
        if line.startswith("at "):
            return None if line[3:].strip() == "-" else tuple(map(int, line.split()[1:]))


def find(name, seconds=12):
    return until(lambda: look(name), seconds)


def click(at, right=False):
    user.SetCursorPos(*at)
    user.mouse_event(1, 1, 0, 0, 0)
    time.sleep(.15)
    user.mouse_event(8 if right else 2, 0, 0, 0, 0)
    time.sleep(.05)
    user.mouse_event(16 if right else 4, 0, 0, 0, 0)
    time.sleep(.6)


def press(name, seconds=12):
    at = find(name, seconds)
    if not at:
        raise RuntimeError(f"no {name!r} on the screen")
    click(at)


CTRL, SHIFT, ENTER, ESC, TAB, F5 = 0x11, 0x10, 0x0D, 0x1B, 0x09, 0x74


def keys(*codes):
    for k in codes:
        user.keybd_event(k, 0, 0, 0)
    for k in reversed(codes):
        user.keybd_event(k, 0, 2, 0)
    time.sleep(.15)


def write(word):
    for c in word:
        keys(ord(c.upper()))


def check(name):
    def run(f):
        if ONLY and ONLY not in name:
            return
        try:
            ok = bool(f())
        except Exception:
            traceback.print_exc()
            ok = False
        if not ok:
            screen("failed-" + "".join(c if c.isalnum() else "-" for c in name)[:40])
            failed.append(name)
            keys(ESC)
        print("ok    " if ok else "FAILED", name, flush=True)
    return run


if not until(lambda: any(t["title"] == "Start" for t in call("list_tabs")["tabs"]), 60):
    screen("not-started")
    sys.exit("Seek didn't start")
time.sleep(3)


@check("a question on a tab's very first page, over the page, answered with the keyboard")
def _():
    t = go(f"{BASE}/first")
    ok = find(f"{HOST} asks")
    time.sleep(.7)
    screen("1-question")
    keys(ENTER)
    return ok and until(lambda: "said true" in text(t))


@check("a new tab begins with its page, nothing before it")
def _():
    t = go(f"{BASE}/length")
    ok = until(lambda: "pages before: 0" in text(t))
    print("      asked for", SEEN.count("/length"), "time(s)")
    return ok and SEEN.count("/length") == 1


@check("a question with a text")
def _():
    t = go(f"{BASE}/name")
    ok = find(f"{HOST} asks")
    time.sleep(.7)
    screen("2-text")
    write("moien")
    keys(ENTER)
    return ok and until(lambda: "name moien" in text(t))


@check("no more messages from this page")
def _():
    t = go(f"{BASE}/many")
    find("Number 0")
    time.sleep(.8)
    press("OK")
    find("Number 1")
    time.sleep(.8)
    press("No more messages from this page")
    screen("3-many")
    press("OK")
    return until(lambda: "yes 2" in text(t))


@check("another tab while a page waits, and back")
def _():
    t = go(f"{BASE}/first")
    if not find(f"{HOST} asks"):
        return False
    other = next(x["tabId"] for x in call("list_tabs")["tabs"] if x["title"] == "Start")
    call("select_tab", tabId=other)
    ok = until(lambda: not look(f"{HOST} asks"), 5) and find("Show")
    time.sleep(.5)
    screen("4-card")
    press("Show")
    press("Cancel")
    return ok and until(lambda: "said false" in text(t))


@check("signing in to a server: wrong, then right")
def _():
    t = go(f"{BASE}/secret")
    ok = find(f"Sign in to {HOST}")
    time.sleep(.5)
    write("wrong")
    keys(TAB)
    write("wrong")
    keys(ENTER)
    again = until(lambda: look("That name or password wasn't right. This connection isn't private: someone on the same network could read the password."))
    time.sleep(.5)
    screen("5-sign-in")
    write("ada")
    keys(TAB)
    write("lovelace")
    keys(ENTER)
    print("      asked:", ok, "again:", again)
    return ok and again and until(lambda: "welcome in" in text(t))


@check("opening another app: asked first; one that isn't there")
def _():
    said = f"{data}\\app.txt"
    root = r"Software\Classes\seek-test-app"
    for key, name, value in ((root, "", "URL:Seek test"), (root, "URL Protocol", ""), (root + r"\shell\open\command", "", f'"{sys.executable}" -c "import sys; open(sys.argv[1], \'w\').write(sys.argv[2])" "{said}" "%1"')):
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, key) as k:
            winreg.SetValueEx(k, name, 0, winreg.REG_SZ, value)
    try:
        t = go(f"{BASE}/apps")
        until(lambda: "known app" in text(t))
        time.sleep(1)
        press("known app")
        ok = find("Open", 8)
        time.sleep(1)
        screen("6-app")
        early = os.path.exists(said)
        press("Open")
        ran = until(lambda: open(said).read(), 20)
        print("      it got:", ran)
        # One that isn't there: the engine says nothing about it (Chrome too).
        press("unknown app")
        none = not find("Open", 2)
        return ok and not early and ran == "seek-test-app:hello%20there" and none
    finally:
        for k in (r"\shell\open\command", r"\shell\open", r"\shell", ""):
            winreg.DeleteKey(winreg.HKEY_CURRENT_USER, root + k)


@check("leaving a page with something typed in it")
def _():
    t = go(f"{BASE}/leave")
    until(lambda: "still here" in text(t))
    time.sleep(1)
    press("type here")
    write("abc")
    keys(F5)
    ok = find("Leave this page?", 8)
    time.sleep(.5)
    screen("7-leave")
    press("Stay")
    stayed = until(lambda: "still here" in text(t)) and look("Leave this page?") is None
    keys(F5)
    find("Leave this page?", 8)
    time.sleep(.8)  # it can be found a moment before it's in front of the page
    press("Leave")
    return ok and stayed and until(lambda: "still here" in text(t))


@check("a site that isn't safe: Seek's card, the way on is the engine's")
def _():
    openssl = shutil.which("openssl") or r"C:\Program Files\Git\usr\bin\openssl.exe"
    cert, key = f"{data}\\c.pem", f"{data}\\k.pem"
    subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=nobody.example", "-keyout", key, "-out", cert], check=True, capture_output=True, env=dict(os.environ, MSYS_NO_PATHCONV="1"))
    c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    c.load_cert_chain(cert, key)
    go(f"https://localhost:{serve(c)}/")
    ok = find("This site isn't safe to open")
    time.sleep(.5)
    screen("8-not-safe")
    press("Details")
    time.sleep(1.5)
    screen("8-details")
    gone = look("This site isn't safe to open") is None
    return ok and gone


@check("an empty 404 gets the card, a site's own page stays")
def _():
    go(f"{BASE}/nothing")
    ok = find("This page isn't here")
    time.sleep(.5)
    screen("9-missing")
    t = go(f"{BASE}/own404")
    time.sleep(2)
    return ok and "our own" in text(t) and look("This page isn't here") is None


@check("Ctrl+P: Seek's print window, saved as a PDF")
def _():
    t = go(f"{BASE}/print")
    until(lambda: "For paper" in text(t))
    time.sleep(1)
    press("For paper")
    keys(CTRL, 0x50)
    ok = until(lambda: any(look(f"1 of {n}") for n in range(2, 6)), 25)
    time.sleep(1)
    screen("10-print")
    press("Save")
    time.sleep(3)
    screen("10-save")
    path = f"{data}\\out.pdf"
    subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard '{path}'"], timeout=60)
    keys(CTRL, 0x41)
    keys(CTRL, 0x56)
    keys(ENTER)
    made = until(lambda: open(path, "rb").read(5) == b"%PDF-", 10)
    print("      pages:", bool(ok), "file:", made)
    return ok and made


@check("right-click in Seek's own field")
def _():
    time.sleep(1.5)  # the print window hands the keyboard back to the page first
    keys(CTRL, 0x4B)
    time.sleep(1.5)
    write("abc")
    keys(CTRL, 0x41)
    x, y = user.GetSystemMetrics(0), user.GetSystemMetrics(1)
    at = look("Find a tab (or ? to ask your AI)") or (x // 2, y // 4)
    click(at, right=True)
    time.sleep(1)
    screen("11-field")
    # An entry's name has its keys in it.
    ok = look("Cut Ctrl+X") and look("Paste Ctrl+V") and not look("Inspect")
    press("Cut Ctrl+X", 3)
    time.sleep(.5)
    screen("11-after-cut")
    clip = subprocess.run(["powershell", "-NoProfile", "-Command", "Get-Clipboard"], capture_output=True, text=True, timeout=60).stdout.strip()
    keys(ESC)
    print("      menu:", bool(ok), "clipboard:", clip)
    return ok and clip == "abc"


@check("Shift+Esc: Seek's page about memory")
def _():
    t = go(f"{BASE}/")
    until(lambda: "Boxes start" in text(t))
    time.sleep(1)
    press("Boxes start")
    keys(SHIFT, ESC)
    ok = find("Close old tabs", 8)
    screen("12-memory")
    keys(ESC)
    return ok


@check("still running")
def _():
    return app.poll() is None


app.kill()
eyes.kill()
print("FAILED: " + ", ".join(failed) if failed else "all good")
os._exit(1 if failed else 0)
