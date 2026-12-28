#!/usr/bin/env python3
"""A website pinned to the Windows taskbar (src-tauri/src/taskbar.rs): the
shortcut, the window that has Windows ask, and what a press on the pin does.

    python tools/smoke/taskbar.py <the seek program> <folder for pictures>

Windows only, about a minute. Seek itself uses SEEK_DATA_DIR, but the shortcut
is a real one in the Start menu (taken away at the end): meant for a build machine.
"""
import ctypes, functools, http.server, json, os, shutil, subprocess, sys, tempfile, threading, time, urllib.request

PROGRAM, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SITES = os.path.join(os.environ["APPDATA"], r"Microsoft\Windows\Start Menu\Programs\Seek sites")
PINS = os.path.join(os.environ["APPDATA"], r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar")
os.makedirs(OUT, exist_ok=True)
user = ctypes.windll.user32
user.SetProcessDPIAware()
failed = []


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(f"<title>Site {self.path}</title><h1>{self.path}</h1>".encode())

    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
threading.Thread(target=server.serve_forever, daemon=True).start()
BASE = f"http://localhost:{server.server_port}"
data = tempfile.mkdtemp(prefix="seek-taskbar-")
json.dump({"onboardingDone": "99", "claudeControl": True, "askedDefault": True, "askedClaudePlugin": True, "autoUpdate": False}, open(f"{data}/settings.json", "w"))
json.dump({"version": 1, "agents": {"Claude": {"*": {"read": "allow", "act": "allow"}}}, "sites": {}}, open(f"{data}/permissions.json", "w"))
env = dict(os.environ, SEEK_DATA_DIR=data, SEEK_TEST_PROFILES="1", NO_PROXY="*", no_proxy="*")


def check(ok, what):
    print("ok    " if ok else "FAILED", what, flush=True)
    if not ok:
        failed.append(what)


def powershell(text):
    r = subprocess.run(["powershell", "-NoProfile", "-Command", text], capture_output=True, text=True, timeout=60)
    return (r.stdout + r.stderr).strip()


def picture(name):
    powershell("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b=[System.Windows.Forms.SystemInformation]::VirtualScreen; "
               "$i=New-Object System.Drawing.Bitmap $b.Width,$b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); "
               f"$i.Save('{OUT}\\{name}.png')")


def spot(name):
    """The middle of something on screen, by its name (the start of it)."""
    at = powershell("Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes; $a=[System.Windows.Automation.AutomationElement]; "
                    "$r=$a::RootElement; $c=[System.Windows.Automation.Condition]::TrueCondition; "
                    "foreach($w in $r.FindAll('Children',$c)) { if ($w.Current.ClassName -notmatch 'Shell_TrayWnd|Popup|Xaml|Windows.UI|JumpList') { continue }; "
                    "foreach($e in $w.FindAll('Descendants',$c)) { $n=$e.Current; "
                    f"if ($n.Name -like '{name}*' -and $n.BoundingRectangle.Width -gt 0) {{ $b=$n.BoundingRectangle; \"$([int]($b.X+$b.Width/2)) $([int]($b.Y+$b.Height/2))\"; exit }} }} }}")
    p = at.split()
    return (int(p[0]), int(p[1])) if len(p) == 2 and all(x.lstrip("-").isdigit() for x in p) else None


def click(at, right=False):
    user.SetCursorPos(*at)
    time.sleep(0.3)
    for flag in ((8, 16) if right else (2, 4)):
        user.mouse_event(flag, 0, 0, 0, 0)
        time.sleep(0.05)
    time.sleep(1.5)


def pinned():
    return [n for n in os.listdir(PINS) if n.startswith("Test Site")] if os.path.isdir(PINS) else []


def until(what, seconds=20):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = what()
        except (OSError, KeyError, ValueError):
            r = None
        if r:
            return r
        time.sleep(0.3)
    return None


def call(tool, **args):
    c = json.load(open(f"{data}/control.json"))
    q = urllib.request.Request(f"http://127.0.0.1:{c['port']}/call", json.dumps({"tool": tool, "args": args, "agent": "Claude"}).encode(), {"Authorization": "Bearer " + c["token"], "Content-Type": "application/json"})
    return json.load(urllib.request.build_opener(urllib.request.ProxyHandler({})).open(q, timeout=30))["result"]


def tabs():
    return [t["url"] for t in call("list_tabs")["tabs"] if t["url"].startswith(BASE)]


try:
    print("Windows", powershell("$k=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; \"$($k.ProductName) $($k.CurrentBuild).$($k.UBR)\""))
    icon = os.path.join(data, "site.ico")
    shutil.copy(os.path.join(ROOT, "src-tauri", "icons", "icon.ico"), icon)
    log = open(f"{OUT}/pin.log", "w+")
    helper = subprocess.Popen([PROGRAM, "--pin-site", "main", BASE + "/", "Test: Site", icon], env=env, stderr=log)
    link = os.path.join(SITES, "Test Site.lnk")
    check(until(lambda: os.path.exists(link)), "the shortcut is in the Start menu")
    window = until(lambda: user.FindWindowW(None, "Test Site"))
    check(window, "its small window is there")
    time.sleep(8)
    picture("asked")
    # This Windows doesn't let apps ask (its log says so): by hand, as the window says.
    if window and helper.poll() is None and not pinned():
        button = until(lambda: spot("Test Site"))
        if button:
            click(button, right=True)
            picture("right-clicked")
            for key in (0x28, 0x0D):  # Down (from the site's name to "Pin to taskbar"), Enter
                user.keybd_event(key, 0, 0, 0)
                user.keybd_event(key, 0, 2, 0)
                time.sleep(0.5)
        check(until(pinned, 10), f"pinned by hand, from its icon at {button}")
        picture("pinned")
    if window and helper.poll() is None:
        user.PostMessageW(window, 0x10, 0, 0)  # WM_CLOSE
    try:
        code = helper.wait(15)
    except subprocess.TimeoutExpired:
        helper.kill()
        code = None
    log.seek(0)
    print("its log:", log.read().strip() or "-", "| exit code", code)
    print("pinned:", os.listdir(PINS) if os.path.isdir(PINS) else "-")
    check(code in (10, 12, 13), "it ends by itself or when it's closed")

    # What Windows would start, from the shortcut itself.
    if not os.path.exists(link):
        raise SystemExit("no shortcut to go on with")
    seen = json.loads(powershell(f"$l=(New-Object -ComObject WScript.Shell).CreateShortcut('{link}'); @{{t=$l.TargetPath;a=$l.Arguments;i=$l.IconLocation}} | ConvertTo-Json"))
    print("shortcut:", seen)
    check(seen["t"].lower() == PROGRAM.lower() and seen["a"] == f'--profile main --site "{BASE}/"' and icon.lower() in seen["i"].lower(), "it starts Seek with the site, with its icon")
    names = powershell("(New-Object -ComObject Shell.Application).NameSpace('shell:AppsFolder').Items() | % { $_.Name + ' = ' + $_.Path } | Select-String 'app.seek.site'")
    check("Test Site = app.seek.site." in names, "Windows knows it as a program of its own: " + names)

    # The pin Windows made starts the same (a press on it would lack this test's folder).
    if pinned():
        link = os.path.join(PINS, pinned()[0])
        args = powershell(f"(New-Object -ComObject WScript.Shell).CreateShortcut('{link}').Arguments")
        check(args == seen["a"], "the pin in the taskbar opens the site too: " + args)
    press = lambda: subprocess.Popen(f'cmd /c start "" "{link}"', env=env)
    press()
    check(until(lambda: tabs() == [BASE + "/"], 40), "pressed while Seek is closed: Seek opens with the site")
    time.sleep(3)
    picture("opened")
    call("open_url", url=BASE + "/further/in")
    until(lambda: len(tabs()) == 2)
    time.sleep(1)
    press()
    time.sleep(5)
    check(len(tabs()) == 2, f"pressed again: goes to the open tab, no new one: {tabs()}")
finally:
    subprocess.run(["taskkill", "/f", "/im", os.path.basename(PROGRAM)], capture_output=True)
    shutil.rmtree(SITES, ignore_errors=True)

print("failed:", failed)
sys.exit(1 if failed else 0)
