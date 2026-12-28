#!/usr/bin/env python3
"""On a Mac: an old Seek in Applications updates itself to a newer one.

    python3 tools/smoke/update.py <old Seek.app> <folder with latest.json and the new one> <folder for pictures>

Only for test machines (.github/workflows/mac-update.yml): it replaces
/Applications/Seek.app and uses the real data folder. Needs debug builds.
"""
import functools, http.server, os, plistlib, shutil, subprocess, sys, threading, time

OLD, NEW, OUT = map(os.path.abspath, sys.argv[1:4])
APP, EXE = "/Applications/Seek.app", "/Applications/Seek.app/Contents/MacOS/seek"
os.makedirs(OUT, exist_ok=True)
asked = []


class Site(http.server.SimpleHTTPRequestHandler):
    def do_GET(self):
        asked.append(self.path)
        if self.path == "/tab":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(b"<title>My tab</title><h1>My tab</h1>")
        else:
            super().do_GET()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 8765), functools.partial(Site, directory=NEW))
threading.Thread(target=server.serve_forever, daemon=True).start()


def until(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if r := what():
            return r
        time.sleep(0.5)
    return False


def pids(exe):
    return set(subprocess.run(["pgrep", "-f", "^" + exe], capture_output=True, text=True).stdout.split())


def version():
    try:
        return plistlib.load(open(APP + "/Contents/Info.plist", "rb"))["CFBundleShortVersionString"]
    except OSError:
        return None


def check(name, ok):
    print("ok    " if ok else "FAILED", name, flush=True)
    if not ok:
        subprocess.run(["screencapture", "-x", f"{OUT}/failed.png"])
        for f in os.listdir(OUT):
            if f.endswith(".log"):
                print(f, open(f"{OUT}/{f}").read()[-3000:], sep="\n")
        print("asked:", asked)
        sys.exit(1)


# 1. Opened from the disk image: it says to move it, and downloads nothing.
image, mount = f"{OUT}/../seek-test.dmg", "/tmp/seek-test-dmg"
# GitHub's Macs say "Resource busy" now and then.
check("a disk image was made", until(lambda: subprocess.run(["hdiutil", "create", "-quiet", "-ov", "-srcfolder", OLD, "-format", "UDRO", image]).returncode == 0, 90))
subprocess.run(["hdiutil", "attach", "-quiet", "-nobrowse", "-readonly", "-mountpoint", mount, image], check=True)
log = f"{OUT}/image.log"
p = subprocess.Popen([f"{mount}/Seek.app/Contents/MacOS/seek"], env=dict(os.environ, SEEK_TRY_UPDATE="1"), stdout=open(log, "w"), stderr=subprocess.STDOUT)
check("from the disk image it asks to be moved", until(lambda: "Applications folder" in open(log).read(), 60) and not any("tar.gz" in a for a in asked))
p.terminate()
p.wait(20)
subprocess.run(["hdiutil", "detach", "-force", "-quiet", mount])

# 2. In Applications it updates itself.
shutil.rmtree(APP, ignore_errors=True)
shutil.copytree(OLD, APP, symlinks=True)
subprocess.run(["open", "--env", "SEEK_TRY_UPDATE=1", "--stdout", f"{OUT}/old.log", "--stderr", f"{OUT}/old.log", "-a", APP, "http://127.0.0.1:8765/tab"], check=True)
check("the old Seek runs, with a tab", until(lambda: pids(EXE) and "/tab" in asked, 60) and version() == "0.0.1")
old, tabs = pids(EXE), asked.count("/tab")
check("the new Seek is in its place", until(lambda: version() == "0.0.2", 90))
check("the old one closed and the new one started", until(lambda: pids(EXE) and not pids(EXE) & old, 40))
new = pids(EXE)
check("the tab came back", until(lambda: asked.count("/tab") > tabs, 40))
# macOS only lets the program that made a Keychain item read it: the new Seek
# got the key from the old one, and needs no password from you.
keys = subprocess.run([EXE, "--try-keys"], capture_output=True, text=True, timeout=30).stdout.strip()
print("keys:", keys, open(f"{OUT}/old.log").read()[-600:])
check("the new one reads the key for passwords without a question", "own: true" in keys)
time.sleep(12)
check("it keeps running, once", pids(EXE) == new and len(new) == 1)
check("its signature is whole", subprocess.run(["codesign", "--verify", "--deep", "--strict", APP]).returncode == 0)
front = subprocess.run("lsappinfo info -only name $(lsappinfo front)", shell=True, capture_output=True, text=True).stdout.strip()
check(f"it is in front ({front})", "seek" in front.lower())
subprocess.run(["screencapture", "-x", f"{OUT}/after.png"])
