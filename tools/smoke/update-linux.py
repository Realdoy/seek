#!/usr/bin/env python3
"""On a test machine with Ubuntu: an old installed Seek updates itself to a newer one.

    python3 tools/smoke/update-linux.py <old .deb> <folder with latest.json and the new one> <folder for logs>

Only for test machines (.github/workflows/mac-update.yml): it installs Seek and
uses the real data folder. Needs debug builds and a screen (xvfb-run). There is
nobody to type a password, so a stand-in for pkexec says no first, then yes.
"""
import functools, http.server, os, subprocess, sys, tempfile, threading, time

OLD, NEW, OUT = map(os.path.abspath, sys.argv[1:4])
os.makedirs(OUT, exist_ok=True)
SUDO = [] if os.geteuid() == 0 else ["sudo", "-n"]
asked = []


class Site(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        asked.append(self.path)
        if self.path != "/tab":
            return super().do_GET()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(b"<title>My tab</title><h1>My tab</h1>")


server = http.server.ThreadingHTTPServer(("127.0.0.1", 8765), functools.partial(Site, directory=NEW))
threading.Thread(target=server.serve_forever, daemon=True).start()


def until(what, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if r := what():
            return r
        time.sleep(0.3)
    return False


def pids():
    out = subprocess.run(["pgrep", "-x", "seek"], capture_output=True, text=True).stdout.split()
    return {p for p in out if open(f"/proc/{p}/stat").read().rsplit(")", 1)[1].split()[0] != "Z"}


def version():
    return subprocess.run(["dpkg-query", "-W", "-f", "${Version}", "seek"], capture_output=True, text=True).stdout


def said():
    return open(f"{OUT}/old.log").read()


def check(name, ok):
    print("ok    " if ok else "FAILED", name, flush=True)
    if not ok:
        print(said()[-3000:], "\nasked:", asked)
        subprocess.run(["pkill", "-x", "seek"])
        sys.exit(1)


tools = tempfile.mkdtemp(prefix="seek-pkexec-")
no = f"{tools}/no"
open(no, "w").close()
with open(f"{tools}/pkexec", "w") as f:
    f.write(f'#!/bin/sh\necho "pkexec $*" >> {OUT}/pkexec.log\n[ -e {no} ] && exit 126\nexec {" ".join(SUDO)} "$@"\n')
os.chmod(f"{tools}/pkexec", 0o755)
subprocess.run([*SUDO, "apt-get", "install", "-yq", "--allow-downgrades", OLD], check=True, stdout=subprocess.DEVNULL)
check("the old one is installed", version() == "0.0.1")
env = dict(os.environ, PATH=f"{tools}:{os.environ['PATH']}", SEEK_TRY_UPDATE="1", NO_PROXY="127.0.0.1", no_proxy="127.0.0.1")
start = lambda: subprocess.Popen(["/usr/bin/seek", "http://127.0.0.1:8765/tab"], env=env, stdout=open(f"{OUT}/old.log", "w"), stderr=subprocess.STDOUT)
p = start()
check("the old Seek runs, with a tab", until(lambda: pids() and "/tab" in asked, 60))
check("without your password it says so", until(lambda: "needs your password" in said(), 90))
time.sleep(1)
check("and stays as it was", p.poll() is None and version() == "0.0.1")
p.terminate()
p.wait(20)
os.remove(no)
p = start()
check("with it the new Seek is installed", until(lambda: version() == "0.0.2", 120))
check("the old one closed and the new one started", until(lambda: p.poll() is not None and pids(), 40))
new, tabs = pids(), asked.count("/tab")
check("the tab came back", until(lambda: asked.count("/tab") > tabs or tabs > 2, 40))
time.sleep(8)
check("it keeps running, once", pids() == new and len(new) == 1)
subprocess.run(["pkill", "-x", "seek"])
