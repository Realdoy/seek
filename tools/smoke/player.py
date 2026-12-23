#!/usr/bin/env python3
"""A pretend music app for Linux, to try src-tauri/src/mpris.rs with.

    dbus-run-session -- python3 tools/smoke/player.py

Needs python3-gi. Starts the app, runs the test in mpris.rs against it, and stops.
"""
import os, subprocess, sys, threading
from gi.repository import Gio, GLib

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
XML = """<node><interface name="org.mpris.MediaPlayer2.Player">
<method name="Next"/><method name="Previous"/><method name="Pause"/><method name="Play"/><method name="PlayPause"/>
<method name="SetPosition"><arg type="o" direction="in"/><arg type="x" direction="in"/></method>
<property name="PlaybackStatus" type="s" access="read"/><property name="Metadata" type="a{sv}" access="read"/>
<property name="Position" type="x" access="read"/><property name="CanGoNext" type="b" access="read"/>
<property name="CanGoPrevious" type="b" access="read"/><property name="CanSeek" type="b" access="read"/>
</interface></node>"""
now = {"state": "Playing", "song": 1, "at": 12_500_000}
picture = os.path.abspath(os.path.join(ROOT, "tools/smoke/www/icon.png"))


def call(_c, _who, _path, _what, method, args, answer):
    if method in ("Play", "Pause", "PlayPause"):
        now["state"] = {"Play": "Playing", "Pause": "Paused"}.get(method) or ("Paused" if now["state"] == "Playing" else "Playing")
    elif method == "Next":
        now["song"] += 1
    elif method == "SetPosition":
        track, at = args.unpack()
        if track == f"/song/{now['song']}":
            now["at"] = at
    answer.return_value(None)


def get(_c, _who, _path, _what, name):
    V = GLib.Variant
    return {
        "PlaybackStatus": V("s", now["state"]), "Position": V("x", now["at"]), "CanGoNext": V("b", True), "CanGoPrevious": V("b", False), "CanSeek": V("b", True),
        "Metadata": V("a{sv}", {"mpris:trackid": V("o", f"/song/{now['song']}"), "mpris:length": V("x", 200_000_000), "xesam:title": V("s", f"Song {now['song']}"),
                                "xesam:artist": V("as", ["One", "Two"]), "mpris:artUrl": V("s", "file://" + picture)}),
    }[name]


loop, result = GLib.MainLoop(), []


def test(*_):
    def run():
        result.append(subprocess.run(["cargo", "test", "--bin", "seek", "--", "--ignored", "a_player"], cwd=os.path.join(ROOT, "src-tauri")).returncode)
        loop.quit()
    threading.Thread(target=run).start()


bus = Gio.bus_get_sync(Gio.BusType.SESSION)
bus.register_object("/org/mpris/MediaPlayer2", Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], call, get, None)
Gio.bus_own_name_on_connection(bus, "org.mpris.MediaPlayer2.testplayer", 0, test, None)
loop.run()
sys.exit(result[0])
