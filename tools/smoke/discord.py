#!/usr/bin/env python3
"""Runs a built Seek beside a stand-in for the Discord app and reads what Seek tells it.

    python3 tools/smoke/discord.py <the seek program>

Linux only (without a screen: xvfb-run). Uses SEEK_DATA_DIR, so your own Seek isn't touched.
"""
import json, os, queue, shutil, socket, struct, subprocess, sys, tempfile, threading, time

data, run = tempfile.mkdtemp(prefix="seek-discord-"), tempfile.mkdtemp(prefix="run-")
got = queue.Queue()
server = socket.socket(socket.AF_UNIX)
server.bind(f"{run}/discord-ipc-0")
server.listen()


def frame(c):
    head = c.recv(8, socket.MSG_WAITALL)
    if len(head) < 8:
        return None
    kind, size = struct.unpack("<II", head)
    return kind, json.loads(c.recv(size, socket.MSG_WAITALL))


def discord():
    while True:
        c, _ = server.accept()
        while (f := frame(c)):
            kind, v = f
            got.put(v)
            text = json.dumps({"cmd": "DISPATCH", "evt": "READY"} if kind == 0 else {"cmd": v["cmd"], "nonce": v["nonce"], "evt": None}).encode()
            c.sendall(struct.pack("<II", 1, len(text)) + text)
        got.put("gone")


threading.Thread(target=discord, daemon=True).start()


def tries(what, settings, url, title, want, quiet=False):
    """Starts Seek on one tab; `want` is the last thing Discord should have been told."""
    shutil.rmtree(data)
    os.makedirs(data)
    json.dump({"onboardingDone": "99", "askedDefault": True, "askedClaudePlugin": True, **settings}, open(f"{data}/settings.json", "w"))
    json.dump({"spaces": [{"id": 1, "name": "Personal", "color": "#5b6cff", "icon": "", "active": 2, "split": None, "separate": False, "agent": ""}],
               "activeSpace": 1, "tabs": [{"id": 2, "space": 1, "url": url, "title": title, "lastSeen": int(time.time())}]}, open(f"{data}/session.json", "w"))
    seek = subprocess.Popen([sys.argv[1]], env=dict(os.environ, SEEK_DATA_DIR=data, XDG_RUNTIME_DIR=run), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    seen, until = [], time.time() + 14
    while time.time() < until:
        try:
            v = got.get(timeout=.5)
        except queue.Empty:
            continue
        if isinstance(v, dict) and v.get("cmd") == "SET_ACTIVITY":
            a = v["args"]["activity"]
            seen.append((a["details"], a.get("state")) if a else None)
    seek.terminate()
    seek.wait()
    while not got.empty():
        got.get()
    ok = (not seen) if quiet else bool(seen) and seen[-1] == want
    print("ok  " if ok else "FAIL", what, seen, flush=True)
    return ok


on = {"discordPresence": True}
all_ok = all([
    tries("off: Discord hears nothing", {}, "https://www.youtube.com/watch?v=1", "A video - YouTube", None, quiet=True),
    tries("another site isn't named", {**on, "discordTitles": True}, "http://localhost:9/secret", "My secret", ("Browsing the web", None)),
    tries("a listed site by name", on, "https://www.chess.com/home", "Startseite - Chess.com", ("Chess.com", None)),
])
sys.exit(0 if all_ok else 1)
