#!/usr/bin/env python3
"""Chrome extensions in a built Seek for Windows, with a test folder of its own:
they run on pages but never on Seek's interface, update themselves, and what the
interface kept in the old shared profile comes along.

    pip install websocket-client
    python tools/smoke/extensions-windows.py <seek.exe> [memory | windows | popups | store | developer | <folder for pictures>]

"memory": only compares the memory of one shared profile with two.
"windows": only the windows an extension opens. "popups": only the popups of their buttons. "store": only Seek's own store.
"developer": only chrome://extensions and developer mode.
"""
import ctypes, http.server, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.request
import websocket
from ctypes import wintypes as wt

PROGRAM = os.path.abspath(sys.argv[1])
PORT = 9377
MINE = "abcdefghijklmnopabcdefghijklmnop"
STORE = "ddkjiahejlhfcafbddmgiahcphecmpfh"  # uBlock Origin Lite
PREMID = "agjnjboanicjcpenljmaaigopkgdnihi"
failed = []


def check(ok, what, more=""):
    print(("ok    " if ok else "FAIL  ") + what + (f"  ({more})" if more != "" and not ok else ""), flush=True)
    if not ok:
        failed.append(what)


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("content-type", "text/html")
        self.end_headers()
        self.wfile.write(b"<title>plain page</title><p>Hello")

    def log_message(self, *_):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
threading.Thread(target=server.serve_forever, daemon=True).start()
SITE = f"http://127.0.0.1:{server.server_port}/"


def data_folder():
    data = tempfile.mkdtemp(prefix="seek-ext-")
    json.dump({"onboardingDone": "99", "askedDefault": True, "askedClaudePlugin": True, "holiday": "off"}, open(f"{data}/settings.json", "w"))
    return data


class Seek:
    def __init__(self, data, **env):
        env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_BROWSER_ARGS=f"--remote-debugging-port={PORT}", **env)
        self.p = subprocess.Popen([PROGRAM], env=env)
        if not until(lambda: self.ui() is True, 40):
            sys.exit(f"Seek's interface doesn't answer: {self.ui()} {[t['url'] for t in self.targets()]}")

    def targets(self):
        try:
            return json.load(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5))
        except OSError:
            return []

    def run(self, wanted, js, wait=30):
        """A script's answer from the first target whose address starts with `wanted`, or fits it."""
        fits = wanted if callable(wanted) else lambda url: url.startswith(wanted)
        until, last = time.time() + wait, "not there"
        while time.time() < until:
            for t in self.targets():
                if fits(t["url"]) and t.get("webSocketDebuggerUrl"):
                    try:
                        ws = websocket.create_connection(t["webSocketDebuggerUrl"], timeout=wait, suppress_origin=True)
                        ws.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": js, "awaitPromise": True, "returnByValue": True}}))
                        while (m := json.loads(ws.recv())).get("id") != 1:
                            pass
                        ws.close()
                        if "exceptionDetails" in m.get("result", {}):
                            return "failed: " + str(m["result"]["exceptionDetails"].get("exception", {}).get("value") or m["result"]["exceptionDetails"])
                        return m["result"]["result"].get("value")
                    except (OSError, KeyError, websocket.WebSocketException) as e:
                        last = str(e)
            time.sleep(0.5)
        return "no answer: " + last

    def ui(self, js="!!(window.Seek && Seek.settings && Seek.settings.layout)"):
        return self.run(lambda url: url.split("://")[-1].split("#")[0] in ("tauri.localhost/", "tauri.localhost/index.html"), js)

    def ask(self, command, **args):
        return self.ui(f"window.__TAURI__.core.invoke({json.dumps(command)}, {json.dumps(args)})")

    def open(self, url):
        self.ask("open_url", input=url)

    def close(self):
        subprocess.run(["taskkill", "/pid", str(self.p.pid)], capture_output=True)
        try:
            self.p.wait(15)
        except subprocess.TimeoutExpired:
            print("(had to be stopped)")
            subprocess.run(["taskkill", "/f", "/t", "/pid", str(self.p.pid)], capture_output=True)
        for _ in range(40):  # the browser process ends a little later
            if not self.targets():
                break
            time.sleep(0.25)
        time.sleep(1.5)


def until(f, secs=20):
    end = time.time() + secs
    while not (r := f()) and time.time() < end:
        time.sleep(0.5)
    return r


def extension(data, folder, version, permissions=("storage",)):
    d = f"{data}/extensions/{folder}"
    os.makedirs(d, exist_ok=True)
    json.dump({"manifest_version": 3, "name": "Marker", "version": version, "permissions": list(permissions),
               "background": {"service_worker": "sw.js"}, "action": {"default_popup": "p.html"},
               "content_scripts": [{"matches": ["<all_urls>"], "js": ["c.js"], "all_frames": True}]}, open(f"{d}/manifest.json", "w"))
    open(f"{d}/sw.js", "w").write(f"chrome.runtime.onMessage.addListener((m, s, answer) => answer('{version}'));")
    open(f"{d}/c.js", "w").write(f"document.documentElement.dataset.ext = '{version}'; const ask = () => chrome.runtime.sendMessage('x').then((v) => (document.documentElement.dataset.sw = v)); ask(); setInterval(ask, 1000);")
    open(f"{d}/p.html", "w").write("popup")


SETTINGS = lambda url: "tauri.localhost" in url and "window=settings" in url
MARK = "document.documentElement.dataset.ext || ''"
SW = "document.documentElement.dataset.sw || ''"


def mine(s):
    return next((x for x in s.ask("extensions_list") or [] if x["storeId"] == MINE), None)


def memory():
    """MB only Seek's own processes use (private working set), a page open."""
    def of(shared):
        data = data_folder()
        s = Seek(data, **({"SEEK_ONE_PROFILE": "1"} if shared else {}))
        s.open(SITE)
        time.sleep(14)
        q = f"""$all = Get-CimInstance Win32_Process | Select ProcessId, ParentProcessId
$ids = @({s.p.pid}); do {{ $n = $ids.Count; $ids = @($ids + ($all | ? {{ $ids -contains $_.ParentProcessId }} | % ProcessId) | Sort -Unique) }} while ($ids.Count -ne $n)
$m = 0; $c = 0; Get-CimInstance Win32_PerfRawData_PerfProc_Process | ? {{ $ids -contains $_.IDProcess }} | % {{ $m += $_.WorkingSetPrivate; $c++ }}; "$([math]::Round($m/1MB,1)) $c" """
        out = subprocess.run(["powershell", "-NoProfile", "-Command", q], capture_output=True, text=True).stdout.split()
        s.close()
        shutil.rmtree(data, ignore_errors=True)
        return float(out[0]), int(out[1])
    of(True)  # warm up
    one, two = [], []
    for _ in range(4):
        one.append(of(True))
        two.append(of(False))
    print("one profile:", one)
    print("two profiles:", two)
    mid = lambda v: sorted(x[0] for x in v)[len(v) // 2]
    print(f"difference of the middle values: {mid(two) - mid(one):+.1f} MB")


def window_of(title):
    """An open window's handle, and how far its page lies from its corner and how big it is."""
    u, found = ctypes.windll.user32, []
    each = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)

    def name(h, ask):
        b = ctypes.create_unicode_buffer(200)
        ask(h, b, 200)
        return b.value

    @each
    def top(h, _):
        if u.IsWindowVisible(h) and name(h, u.GetWindowTextW) == title:
            found.append(h)
        return True

    u.EnumWindows(top, 0)
    if not found:
        return None
    corner, room, pages = wt.POINT(), wt.RECT(), []
    u.ClientToScreen(wt.HWND(found[0]), ctypes.byref(corner))
    u.GetClientRect(wt.HWND(found[0]), ctypes.byref(room))

    @each
    def inside(h, _):
        r = wt.RECT()
        if name(h, u.GetClassNameW).startswith("Chrome_"):
            u.GetWindowRect(wt.HWND(h), ctypes.byref(r))
            pages.append((r.left - corner.x, r.top - corner.y, r.right - r.left, r.bottom - r.top))
        return True

    u.EnumChildWindows(wt.HWND(found[0]), inside, 0)
    return found[0], (room.right, room.bottom), pages


def windows():
    """An extension's own small window, as Bitwarden opens for a passkey."""
    print("== an extension's own window")
    data = data_folder()
    s = Seek(data)
    s.open(SITE + "w")
    extension(data, f"new-{MINE}", "1.0", ["storage", "tabs"])
    d = f"{data}/extensions/new-{MINE}"
    open(f"{d}/popup.html", "w").write("<title>Small one</title><p>Allow this?")
    open(f"{d}/sw.js", "a").write("chrome.windows.onRemoved.addListener((id) => { globalThis.gone = id; });")
    s.ask("extension_add", id=MINE)
    background = lambda url: url.startswith("chrome-extension://") and url.endswith("/sw.js")
    until(lambda: s.run(SITE + "w", SW) == "1.0")
    s.run(SITE + "w", SW)
    tabs = len(s.ask("snapshot")["tabs"])
    made = s.run(background, "new Promise((ok) => chrome.windows.create({ url: 'popup.html?popout', type: 'popup', focused: true, width: 480, height: 600, left: 300, top: 60 }, (w) => ok(w && w.id)))")
    check(isinstance(made, int), "the extension is told which window it got", made)
    check(until(lambda: s.run(lambda url: url.endswith("popup.html?popout"), "document.body.innerText", 5) == "Allow this?"), "the window shows the extension's page")
    check(len(s.ask("snapshot")["tabs"]) == tabs, "it isn't a tab")

    def right():
        w = window_of("Small one")
        return w and w[1] == (480, 600) and w[2] and all(p == (0, 0, 480, 600) for p in w[2])
    check(until(right), "the window is as big as asked, the page fills it", window_of("Small one"))
    print("the extension sees", s.run(background, f"chrome.windows.get({json.dumps(made)}).then((w) => JSON.stringify(w))"))
    s.run(background, f"chrome.windows.update({json.dumps(made)}, {{ width: 420, height: 500, left: 200, top: 40 }})")
    time.sleep(3)
    w = window_of("Small one")
    check(w and w[1] == (420, 500), "a new size counts", w)
    check(w and w[2] and all(p == (0, 0, *w[1]) for p in w[2]), "also when the extension moves it", w)
    if w:
        ctypes.windll.user32.PostMessageW(wt.HWND(w[0]), 0x10, 0, 0)  # its X
    check(until(lambda: s.run(background, "globalThis.gone", 5) == made, 10), "and the extension hears that it was closed")
    s.close()
    shutil.rmtree(data, ignore_errors=True)


def picture(name):
    """The whole screen, for whoever looks at the run."""
    if len(sys.argv) < 3 or sys.argv[2] in ("memory", "windows", "popups", "developer"):
        return
    os.makedirs(sys.argv[2], exist_ok=True)
    subprocess.run(["powershell", "-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[Windows.Forms.SystemInformation]::VirtualScreen; "
                    f"$i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location,[Drawing.Point]::Empty,$b.Size); $i.Save('{os.path.abspath(sys.argv[2])}\\{name}.png')"], capture_output=True)


def where(title):
    """An open window's left, top, width and height on the screen."""
    w = window_of(title)
    if not w:
        return None
    r = wt.RECT()
    ctypes.windll.user32.GetWindowRect(wt.HWND(w[0]), ctypes.byref(r))
    return r.left, r.top, r.right - r.left, r.bottom - r.top


def popups():
    """The popup of an extension's button."""
    print("== an extension's popup")
    data = data_folder()
    s = Seek(data)
    s.open(SITE + "p")
    extension(data, f"new-{MINE}", "1.0", ["storage", "tabs"])
    d = f"{data}/extensions/new-{MINE}"
    open(f"{d}/p.html", "w").write("""<!doctype html><title>Pop</title><style>body{margin:0;width:320px;font:14px sans-serif}div{height:240px}</style>
<div id=a>popup</div><button id=more>more</button><button id=bye>bye</button><script src=p.js></script>""")
    open(f"{d}/p.js", "w").write("more.onclick = () => (a.style.height = '400px'); bye.onclick = () => window.close(); chrome.tabs.query({ active: true, currentWindow: true }).then(([t]) => (document.body.dataset.url = t.url));")
    added = s.ask("extension_add", id=MINE)
    if not isinstance(added, dict):
        return check(False, "it is added", added)
    popup = lambda url: url.endswith("/p.html")
    press = lambda b: s.ask("extension_open", id=added["id"], page="popup", button=b)
    LOW = [150, 640, 180, 670]
    press(LOW)
    check(until(lambda: where("Marker")), "it opens")
    time.sleep(2)
    room = s.run(popup, "[innerWidth, innerHeight, document.documentElement.scrollHeight]")
    check(room and room[0] == 320 and room[1] == room[2] and 240 < room[1] < 300, "as big as its page", room)
    check(until(lambda: s.run(popup, "document.body.dataset.url") == SITE + "p"), "its current tab is the page you were on")
    background = lambda url: url.startswith("chrome-extension://") and url.endswith("/sw.js")
    said = s.run(background, "chrome.tabs.query({ active: true, lastFocusedWindow: true }).then((t) => t.map((x) => [x.url, x.id > 0]))")
    check(said == [[SITE + "p", True]], "for its background part too", said)
    main = s.ui("[screenX, screenY, innerHeight]")
    at = where("Marker")
    print("popup at", at, "Seek at", main, "scale", s.ui("devicePixelRatio"))
    picture("popup")
    s.run(popup, "more.click()")
    check(until(lambda: s.run(popup, "innerHeight") == room[1] + 160), "it grows with its page", s.run(popup, "innerHeight"))
    grown = where("Marker")
    check(abs((grown[1] + grown[3]) - (at[1] + at[3])) <= 2 and grown[0] == at[0], "and stays by its button", (at, grown))
    press(LOW)
    check(until(lambda: not where("Marker"), 5), "its button again closes it")
    time.sleep(0.6)
    press(LOW)
    check(until(lambda: where("Marker")), "and opens it once more")
    time.sleep(1.5)
    s.run(popup, "setTimeout(() => bye.click(), 200)")
    check(until(lambda: not where("Marker"), 5), "it can close itself")
    time.sleep(0.6)
    press([150, 8, 180, 38])
    check(until(lambda: where("Marker")), "a button at the top")
    time.sleep(1.5)
    high = where("Marker")
    check(high and high[1] < at[1] + 100, "it hangs below", high)
    u = ctypes.windll.user32
    if u.GetForegroundWindow() == window_of("Marker")[0]:
        # Another window comes in front, as when you click there.
        other = subprocess.Popen(["notepad"])
        until(lambda: u.GetForegroundWindow() != (window_of("Marker") or [0])[0], 10)
        check(until(lambda: not where("Marker"), 5), "it goes when you click elsewhere")
        other.kill()
    else:
        print("(this machine doesn't let it come to the front: closing by a click elsewhere not tried)")
        press([150, 8, 180, 38])
    listed = mine(s)
    check(listed and not listed["lost"] and not listed["pinned"], "listed", listed)
    s.ask("extension_pin", id=added["id"], on=True)
    check(until(lambda: s.ui("document.querySelectorAll('.ext-pins button').length") == 1, 5), "pinned: a button of its own")
    time.sleep(0.6)
    s.ui("document.querySelector('.ext-pins button').click()")
    check(until(lambda: where("Marker")), "which opens it")
    s.ask("extension_enable", id=added["id"], on=False)
    check(until(lambda: not where("Marker"), 5), "turning it off closes it")
    # The engine loses it, its files are still there.
    metas = json.load(open(f"{data}/extensions.json"))
    s.ask("extension_remove", id=added["id"])
    check(s.ask("extensions_list") == [], "removed")
    s.close()
    extension(data, MINE, "1.0", ["storage", "tabs"])
    json.dump(metas, open(f"{data}/extensions.json", "w"))
    s = Seek(data)
    s.open(SITE + "q")
    s.run(SITE + "q", "1")
    check(until(lambda: (mine(s) or {}).get("lost") is True), "one the engine lost stays listed", mine(s))
    said = s.ask("extension_repair", id=mine(s)["id"])
    check(until(lambda: (mine(s) or {}).get("lost") is False), "and can be started again", (said, mine(s)))

    print("== real ones")
    for id, name in (("nngceckbapebfimnlniiiahkandclblb", "Bitwarden"), ("eimadpbcbfnmbkopoojfekhnkhdbieeh", "Dark Reader"), (STORE, "uBlock Origin Lite")):
        s.ask("extension_check", input=id)
        x = s.ask("extension_add", id=id)
        if not isinstance(x, dict):
            check(False, f"{name}: added", x)
            continue
        check(x["icon"].startswith("data:image/") and x["about"], f"{name}: its picture and its line", (x["icon"][:40], x["about"]))
        time.sleep(4)
        s.ask("extension_open", id=x["id"], page="popup", button=LOW)
        until(lambda: where(x["name"]))
        time.sleep(4)
        now = where(x["name"])
        size = s.run(lambda url: url.startswith(f"chrome-extension://{x['id']}/") and "background" not in url and not url.endswith(".js"), "[innerWidth, innerHeight, document.documentElement.scrollWidth, document.documentElement.scrollHeight, location.href]", 5)
        print(name, now, size)
        picture(name.split()[0])
        check(now and now[2] >= 250 and now[3] >= 150, f"{name}: its popup shows", now)
        s.ask("extension_open", id=x["id"], page="popup", button=LOW)
        time.sleep(1)
    print("update:", s.ask("extensions_update"))
    s.open(f"https://chromewebstore.google.com/detail/x/{'mnjggcdmjocbbbhaepdhchncahnbgone'}")
    check(until(lambda: "to Seek?" in str(s.ui("document.querySelector('#prompts').innerText")), 30), "on a store page a card offers to add it")
    time.sleep(6)
    print(s.ui("document.querySelector('#prompts').innerText"))
    picture("store")
    s.close()
    shutil.rmtree(data, ignore_errors=True)


def store():
    """Seek's own store: from the page in Settings to an extension that runs, and its update."""
    print("== Seek's own store")
    here, copy = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../.."), tempfile.mkdtemp(prefix="seek-shop-")
    for folder in ("extensions", "tools/extensions"):
        shutil.copytree(f"{here}/{folder}", f"{copy}/{folder}")

    class Files(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a):
            super().__init__(*a, directory=f"{copy}/extensions")

        def log_message(self, *_):
            pass

    shop = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Files)
    threading.Thread(target=shop.serve_forever, daemon=True).start()
    data = data_folder()
    s = Seek(data, SEEK_STORE=f"http://127.0.0.1:{shop.server_port}/")
    s.open(SITE + "s")
    s.ui("Seek.openPanel('settings', 'extstore')")
    check(until(lambda: s.ui("document.querySelectorAll('.es-card').length") > 20), "the store shows", s.ui("document.querySelector('.panel')?.innerText"))
    time.sleep(1)
    check(s.ui("[...document.querySelectorAll('.es-card img')].slice(0, 4).every((i) => i.naturalWidth > 0)"), "with its pictures")
    picture("own-store")
    card = "[...document.querySelectorAll('.es-card')].find((c) => c.innerText.startsWith('Video Speed'))"
    s.ui(f"{card}.querySelector('.btn').click()")
    check(until(lambda: "Read and change everything on every site" in str(s.ui("document.querySelector('dialog[open]')?.innerText"))), "it says what an extension may do")
    check(s.ask("extensions_list") == [], "nothing is added before a yes")
    s.ui("document.querySelector('dialog[open] .primary').click()")
    speed = lambda: next((x for x in s.ask("extensions_list") if x["name"] == "Video Speed"), None)
    check(until(speed), "a yes adds it", s.ask("extensions_list"))
    x = speed() or {}
    check(x.get("ours") and x.get("enabled") and x.get("version") == "1.0", "listed as Seek's own", x)
    s.ui("Seek.closeOverlay(true)")
    s.open(SITE + "t")
    s.ask("extension_open", id=x.get("id", ""), page="popup", button=[150, 640, 180, 670])
    popup = lambda url: url.endswith("/popup.html")
    check(until(lambda: s.run(popup, "document.querySelectorAll('#steps button').length", 5) == 6), "its popup opens")
    time.sleep(2)
    picture("own-popup")
    s.run(popup, "document.querySelector('#steps button[value=\"2\"]').click()")
    play = "(() => { const a = document.createElement('audio'); document.body.append(a); a.dispatchEvent(new Event('play')); return a.playbackRate; })()"
    check(until(lambda: s.run(SITE + "t", play) == 2), "and it does its work on the page", s.run(SITE + "t", play))

    f = f"{copy}/extensions/video-speed/files/manifest.json"
    old = open(f, encoding="utf-8").read()
    open(f, "w", encoding="utf-8", newline="\n").write(old.replace('"version": "1.0"', '"version": "1.1"'))
    said = s.ask("extension_check", input=x.get("storeId", ""))
    check("isn't the one" in str(said), "a file that was changed behind the list's back is refused", said)
    subprocess.run([sys.executable, f"{copy}/tools/extensions/shop.py", "index"], check=True)
    s.ask("extensions_store", again=True)
    print("update:", s.ask("extensions_update"))
    check(until(lambda: (speed() or {}).get("version") == "1.1"), "a newer one is put in place", speed())
    s.ask("extension_remove", id=x.get("id", ""))
    check(until(lambda: s.ask("extensions_list") == []), "removed")
    s.close()
    shop.shutdown()
    shutil.rmtree(data, ignore_errors=True)
    shutil.rmtree(copy, ignore_errors=True)


def developer():
    """chrome://extensions leads to Seek's own page; one loaded from a folder of yours."""
    print("== chrome://extensions, and developer mode")
    data, yours = data_folder(), tempfile.mkdtemp(prefix="my-extension-")
    s = Seek(data)
    s.open(SITE + "v")
    extension(data, "mine", "1.0", ["storage", "tabs"])
    d = f"{yours}/marker"
    shutil.move(f"{data}/extensions/mine", d)
    said = s.ask("extension_load", path=d)
    check("developer mode" in str(said), "nothing is loaded from a folder without developer mode", said)
    s.ask("set_settings", patch={"extDev": True})
    said = s.ask("extension_load", path=yours)
    check("no manifest.json" in str(said), "a folder without an extension: it says so", said)
    before = open(f"{d}/sw.js").read()
    x = s.ask("extension_load", path=d)
    if not isinstance(x, dict):
        return check(False, "loaded from a folder", x)
    check(x["unpacked"] and x["enabled"] and x["storeId"] == "", "loaded from a folder", x)
    s.open(SITE + "w1")
    check(until(lambda: s.run(SITE + "w1", MARK) == "1.0" and s.run(SITE + "w1", SW) == "1.0"), "it runs")

    # An extension's own link to that page.
    background = lambda url: url.startswith("chrome-extension://") and url.endswith("/sw.js")
    panel = lambda: s.ui("[...document.querySelectorAll('.ext-item')].filter((i) => i.querySelector('details').open).map((i) => i.dataset.id).join()")
    tabs = lambda: [t["url"] for t in s.ask("snapshot")["tabs"]]
    had = tabs()
    for address in (f"chrome://extensions/?id={x['id']}", f"edge://extensions/?id={x['id']}"):
        s.run(background, f"void chrome.tabs.create({{ url: {json.dumps(address)} }}).catch(() => {{}})")
        check(until(lambda: panel() == x["id"], 10), f"{address[:19]} opened by an extension: Seek's page, at that one", panel())
        check(tabs() == had, "and no dead tab", tabs())
        if address.startswith("chrome"):
            picture("developer")
        s.ui("Seek.closeOverlay(true)")
        time.sleep(0.5)
    s.run(background, "chrome.tabs.query({}).then((all) => { const t = all.find((t) => t.url.endsWith('/w1')); return chrome.tabs.update(t.id, { url: 'chrome://extensions' }).then(() => 1, () => 0); })")
    check(until(lambda: s.ui("!!document.querySelector('.ext-item')"), 10), "a tab sent there: Seek's page")
    check(tabs() == had, "and the tab keeps its own", tabs())
    s.ui("Seek.closeOverlay(true)")
    s.ask("open_url", input="chrome://extensions")
    check(until(lambda: s.ui("!!document.querySelector('.ext-item')"), 10) and tabs() == had, "typed: the same", tabs())
    s.ui("Seek.closeOverlay(true)")

    # Changed and reloaded.
    s.ask("extension_pin", id=x["id"], on=True)
    for name in ("manifest.json", "sw.js", "c.js"):
        text = open(f"{d}/{name}").read()
        open(f"{d}/{name}", "w").write(text.replace("1.0", "1.1"))
    now = s.ask("extension_reload", id=x["id"])
    check(isinstance(now, dict) and now["id"] == x["id"] and now["version"] == "1.1" and now["pinned"], "reloaded: the new version, still pinned", now)
    s.open(SITE + "w2")
    check(until(lambda: s.run(SITE + "w2", MARK) == "1.1" and s.run(SITE + "w2", SW) == "1.1"), "and it runs, background part too", s.run(SITE + "w2", SW))
    s.close()
    s = Seek(data)
    s.open(SITE + "w3")
    check(until(lambda: s.run(SITE + "w3", MARK) == "1.1"), "still there at the next start")
    check(open(f"{d}/sw.js").read() == before.replace("1.0", "1.1"), "nothing in your folder was changed")
    s.ask("extension_remove", id=x["id"])
    check(s.ask("extensions_list") == [] and os.path.exists(f"{d}/manifest.json"), "removed, your folder stays", os.listdir(yours))

    print("== PreMiD, which wants user scripts")
    said = s.ask("extension_check", input=PREMID)
    premid = s.ask("extension_add", id=PREMID)
    check(isinstance(premid, dict) and premid["userScripts"], "Seek says what can't work", (said, premid))
    s.close()
    shutil.rmtree(data, ignore_errors=True)
    shutil.rmtree(yours, ignore_errors=True)


def main():
    windows()
    popups()
    store()
    developer()
    print("== the old way, for comparison: one profile")
    data = data_folder()
    s = Seek(data, SEEK_ONE_PROFILE="1")
    s.open(SITE)
    extension(data, f"new-{MINE}", "1.0")
    added = s.ask("extension_add", id=MINE)
    check(isinstance(added, dict) and added["name"] == "Marker", "an extension is added", added)
    s.ui("localStorage.setItem('seek-snow', 'off'); localStorage.setItem('seek.skins.by', 'Test')")
    time.sleep(3)
    s.close()
    s = Seek(data, SEEK_ONE_PROFILE="1")
    check(until(lambda: s.ui(MARK) == "1.0", 10), "there the extension does run on the interface (so this test sees it)")
    s.close()

    print("== a profile of its own")
    s = Seek(data)
    s.open(SITE + "a")
    check(until(lambda: s.run(SITE + "a", MARK) == "1.0"), "the extension runs on a page")
    check(until(lambda: s.run(SITE + "a", SW) == "1.0"), "and its background part answers")
    s.ui("setTimeout(() => location.reload(), 100)")
    time.sleep(3)
    check(s.ui(MARK) == "", "never on the interface", s.ui(MARK))
    s.ask("open_settings_window", panel="settings", section="passwords")
    check(until(lambda: s.run(SETTINGS, "!!document.querySelector('.panel')", 15)) is True, "the Settings window opens")
    check(s.run(SETTINGS, MARK) == "", "never on Settings")
    check(until(lambda: s.ui("localStorage.getItem('seek-snow') + localStorage.getItem('seek.skins.by')") == "offTest", 20), "what the interface kept came along")
    check((mine(s) or {}).get("enabled") is True, "it is listed", mine(s))
    s.ask("extension_enable", id=mine(s)["id"], on=False)
    time.sleep(1)
    check(mine(s)["enabled"] is False, "turned off")
    s.ask("extension_enable", id=mine(s)["id"], on=True)
    time.sleep(1)
    s.close()

    print("== a newer version, at the next start")
    extension(data, f"ready-{MINE}", "2.0")
    s = Seek(data)
    time.sleep(6)  # it is put in place a moment after the start
    s.open(SITE + "b")
    check(until(lambda: s.run(SITE + "b", MARK) == "2.0"), "the new one runs", s.run(SITE + "b", MARK))
    check(until(lambda: s.run(SITE + "b", SW) == "2.0"), "its background part too", s.run(SITE + "b", SW))
    check(mine(s)["version"] == "2.0" and not os.path.exists(f"{data}/extensions/ready-{MINE}"), "listed as the new one", mine(s))
    s.close()
    extension(data, f"new-{MINE}", "3.0", ["storage", "cookies"])
    s = Seek(data)
    s.open(SITE + "c")
    check(until(lambda: s.run(SITE + "c", MARK) == "2.0"), "one that wants more waits")
    check(mine(s)["newer"] == {"version": "3.0", "access": ["Read and change cookies"]}, "and says what it wants", mine(s))
    s.ask("extension_add", id=MINE)
    time.sleep(1)
    check(mine(s)["version"] == "3.0" and mine(s)["newer"] is None, "a yes puts it in", mine(s))
    s.open(SITE + "d")
    check(until(lambda: s.run(SITE + "d", MARK) == "3.0"), "and it runs")
    check(until(lambda: s.run(SITE + "d", SW) == "3.0"), "its background part too", s.run(SITE + "d", SW))

    print("== the real store")
    offer = s.ask("extension_check", input=f"https://chromewebstore.google.com/detail/x/{STORE}")
    check(isinstance(offer, dict) and offer["id"] == STORE, "uBlock Origin Lite: looked up", offer)
    added = s.ask("extension_add", id=STORE)
    check(isinstance(added, dict) and added["enabled"], "added", added)
    s.close()
    # As if it had been added long ago.
    f = f"{data}/extensions/{STORE}/manifest.json"
    m = json.load(open(f, encoding="utf-8-sig"))
    now, m["version"] = m["version"], "1.0"
    json.dump(m, open(f, "w"))
    metas = json.load(open(f"{data}/extensions.json"))
    for x in metas.values():
        if x["storeId"] == STORE:
            x["version"] = "1.0"
    json.dump(metas, open(f"{data}/extensions.json", "w"))
    s = Seek(data, SEEK_TEST_EXT_UPDATES="1")
    check(until(lambda: os.path.exists(f"{data}/extensions/ready-{STORE}/manifest.json"), 40), "its newer version is fetched", os.listdir(f"{data}/extensions"))
    time.sleep(2)
    s.close()
    s = Seek(data)
    time.sleep(6)
    s.open(SITE + "e")
    there = lambda: next((x for x in s.ask("extensions_list") if x["storeId"] == STORE), None)
    check((there() or {}).get("version") == now, "and in place at the next start", there())

    print("== no page awake")
    for x in [x["id"] for x in s.ask("extensions_list")]:
        s.ask("extension_remove", id=x)
    time.sleep(1)
    check(s.ask("extensions_list") == [], "both removed")
    s.close()
    shutil.rmtree(data, ignore_errors=True)
    data = data_folder()
    s = Seek(data)
    extension(data, f"new-{MINE}", "1.0")
    added = s.ask("extension_add", id=MINE)
    check(isinstance(added, dict) and added["enabled"], "added on an empty new tab", added)
    s.ask("extension_enable", id=mine(s)["id"], on=False)
    time.sleep(1)
    check(mine(s)["enabled"] is False, "turned off there")
    time.sleep(4)
    check(not [t for t in s.targets() if t["url"] == "about:blank"], "and nothing stays behind", [t["url"] for t in s.targets()])
    s.close()
    s = Seek(data)
    s.open(SITE)
    check(until(lambda: s.run(SITE, "document.title") == "plain page") and s.run(SITE, MARK) == "", "still off at the next start")
    s.close()
    shutil.rmtree(data, ignore_errors=True)


memory() if "memory" in sys.argv else windows() if "windows" in sys.argv else popups() if "popups" in sys.argv else store() if "store" in sys.argv else developer() if "developer" in sys.argv else main()
print("all good" if not failed else f"{len(failed)} failed: {failed}")
sys.exit(bool(failed))
