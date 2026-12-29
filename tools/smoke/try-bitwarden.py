import ctypes, ctypes.wintypes as wt, os, sys
src = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "extensions-windows.py"), encoding="utf-8").read().split('\nmemory() if "memory"')[0]
exec(src)
OUT = os.path.abspath(sys.argv[2]); os.makedirs(OUT, exist_ok=True)
BW = "nngceckbapebfimnlniiiahkandclblb"
LOGIN = b"""<!doctype html><title>Pay login</title><h1>PayPal-like</h1><form onsubmit="return false"><input id=email name=login_email type=email autocomplete="username webauthn"><input id=password name=login_password type=password autocomplete=current-password><button id=go>Einloggen</button></form><pre id=o></pre>
<script>go.onclick=async()=>{o.textContent='asking';try{const c=await navigator.credentials.get({publicKey:{challenge:new Uint8Array(32),timeout:20000,userVerification:'preferred',allowCredentials:[]}});o.textContent='got '+c}catch(e){o.textContent='err '+e.name+': '+e.message}}</script>"""
SHOP = b"<!doctype html><title>Shop</title><button id=b style='width:300px;height:100px' onclick=\"window.open('/login','pp','width=500,height=600')\">Pay</button>"
def get(self):
    b = LOGIN if self.path.startswith("/login") else SHOP
    self.send_response(200); self.send_header("content-type", "text/html"); self.end_headers(); self.wfile.write(b)
Page.do_GET = get
SITE = f"http://localhost:{server.server_port}/"
u = ctypes.windll.user32
def windows():
    out = []
    @ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)
    def cb(h, _):
        if u.IsWindowVisible(h):
            t = ctypes.create_unicode_buffer(200); c = ctypes.create_unicode_buffer(100); r = wt.RECT()
            u.GetWindowTextW(h, t, 200); u.GetClassNameW(h, c, 100); u.GetWindowRect(h, ctypes.byref(r))
            if t.value or "Chrome" in c.value: out.append((t.value, c.value, r.left, r.top, r.right - r.left, r.bottom - r.top))
        return True
    u.EnumWindows(cb, 0)
    return out
n = 0
def show(s, what):
    global n; n += 1
    print(f"\n##### {n} {what}")
    for t in s.targets(): print("  T", t["type"], t["url"][:150], "|", t["title"][:60])
    for w in windows(): print("  W", w)
    try: print("  tabs", [(t["id"], t["url"][:110]) for t in s.ask("snapshot")["tabs"]])
    except Exception as e: print("  tabs?", e)
    shot = "Add-Type -A System.Windows.Forms,System.Drawing; $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $i=New-Object Drawing.Bitmap $b.Width,$b.Height; [Drawing.Graphics]::FromImage($i).CopyFromScreen(0,0,0,0,$i.Size); $i.Save('%s')" % f"{OUT}/{n}.png"
    subprocess.run(["powershell", "-NoProfile", "-Command", shot], timeout=40)
    sys.stdout.flush()
def click(s, url, sel):
    at = s.run(url, f"(()=>{{const r=document.querySelector('{sel}').getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]}})()")
    print("  click", sel, at)
    t = next(t for t in s.targets() if t["url"].startswith(url))
    ws = websocket.create_connection(t["webSocketDebuggerUrl"], timeout=20, suppress_origin=True)
    for i, k in enumerate(("mousePressed", "mouseReleased")):
        ws.send(json.dumps({"id": i + 1, "method": "Input.dispatchMouseEvent", "params": {"type": k, "x": at[0], "y": at[1], "button": "left", "clickCount": 1}}))
    time.sleep(1); ws.close()
data = data_folder(); s = Seek(data)
s.open(SITE + "shop"); time.sleep(2)
print(s.ask("extension_check", input=f"https://chromewebstore.google.com/detail/x/{BW}"))
print(s.ask("extension_add", id=BW))
time.sleep(8); show(s, "Bitwarden added")
s.open(SITE + "shop2"); time.sleep(3)
click(s, SITE + "shop2", "#b"); time.sleep(4); show(s, "popup open")
LOG = SITE + "login"
click(s, LOG, "#email"); time.sleep(3); show(s, "email clicked")
click(s, LOG, "#go"); time.sleep(5); show(s, "Einloggen clicked"); print("  page says", s.run(LOG, "o.textContent", 5))
SW_ = lambda url: "/background.js" in url and url.startswith("chrome-extension://")
for name, js in {
    "windows.create": "new Promise(r=>chrome.windows.create({url:chrome.runtime.getURL('popup/index.html?uilocation=popout&singleActionPopout=x'),type:'popup',width:380,height:630},w=>r(JSON.stringify([w,chrome.runtime.lastError]))))",
    "tabs.create": "new Promise(r=>chrome.tabs.create({url:chrome.runtime.getURL('popup/index.html?uilocation=tab')},w=>r(JSON.stringify([w,chrome.runtime.lastError]))))",
    "tabs.query": "new Promise(r=>chrome.tabs.query({},w=>r(JSON.stringify(w.map(t=>[t.id,t.windowId,t.active,t.url])))))",
}.items():
    print("\n", name, "->", s.run(SW_, js, 10)); time.sleep(4); show(s, name)
s.close()
