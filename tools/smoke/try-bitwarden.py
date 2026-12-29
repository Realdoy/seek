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
HELP = sys.argv[3] == "help"
data = data_folder(); s = Seek(data)
s.open(SITE + "shop"); time.sleep(2)
print(str(s.ask("extension_check", input=f"https://chromewebstore.google.com/detail/x/{BW}"))[:100])
print(str(s.ask("extension_add", id=BW))[:100])
time.sleep(8)
if HELP:  # as if an older Seek had added it: it is helped at the next start
    f = f"{data}/extensions/{BW}/background.js"
    t = open(f, encoding="utf-8").read(); print("helped when added:", "end of Seek's part" in t[:9000])
    open(f, "w", encoding="utf-8").write(t.split("/* end of Seek's part */\n", 1)[1])
    s.close(); s = Seek(data); s.open(SITE + "shop"); time.sleep(12)
    print("helped at the next start:", "end of Seek's part" in open(f, encoding="utf-8").read()[:9000])
SW_ = lambda url: "/background.js" in url and url.startswith("chrome-extension://")
ID = "11111111-1111-4111-8111-111111111111"
b64 = lambda d: __import__("base64").urlsafe_b64encode(json.dumps(d).encode()).decode().rstrip("=")
token = b64({"alg": "RS256"}) + "." + b64({"sub": ID, "email": "me@test.example", "exp": 4102444800, "name": "Me", "premium": False, "iss": "x"}) + ".AAAA"
put = {"global_account_accounts": {ID: {"email": "me@test.example", "name": "Me", "emailVerified": True}}, "global_account_activeAccountId": ID, f"user_{ID}_token_accessToken": token, f"user_{ID}_token_refreshToken": "x"}
print("put", s.run(SW_, f"chrome.storage.local.set({json.dumps(put)}).then(()=>'ok')", 10))
xid = next(x for x in s.ask("extensions_list") if x["storeId"] == BW)["id"]
s.ask("extension_enable", id=xid, on=False); time.sleep(2); s.ask("extension_enable", id=xid, on=True); time.sleep(8)
print("kept", s.run(SW_, "chrome.storage.local.get(null).then(v=>Object.keys(v).filter(k=>/account|token/.test(k)).join(' '))", 10))
s.open(SITE + "shop2"); time.sleep(3)
click(s, SITE + "shop2", "#b"); time.sleep(4); show(s, "popup open")
LOG = SITE + "login"
click(s, LOG, "#go"); time.sleep(8); show(s, "Einloggen clicked"); print("  page says", s.run(LOG, "o.textContent", 5))
POP = lambda url: "uilocation=popout" in url
print("  popout says", s.run(POP, "document.body.innerText.slice(0,400)", 5))
print("on", s.run(SW_, "String(globalThis.__seekWindows)", 5), "windows", s.run(SW_, "chrome.windows.getAll({populate:true}).then(w=>JSON.stringify(w.map(x=>[x.id,x.type,x.tabs.map(t=>t.url.slice(0,80))])))", 10))
print("  page.close ->", s.run(POP, "setTimeout(()=>window.close(),100);1", 5)); time.sleep(4); show(s, "popout closed"); print("  page says", s.run(LOG, "o.textContent", 5))
s.close()
