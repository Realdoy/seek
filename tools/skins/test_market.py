"""python3 tools/skins/test_market.py: what the check on GitHub lets through."""
import importlib.util, io, json, shutil, tempfile, unittest
from pathlib import Path
from PIL import Image

spec = importlib.util.spec_from_file_location("market", Path(__file__).with_name("market.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)

URL = "https://github.com/user-attachments/assets/01234567-89ab-cdef-0123-456789abcdef"


def picture(kind="PNG", size=(1920, 1200)):
    b = io.BytesIO()
    Image.effect_noise(size, 20).convert("RGB").save(b, kind)
    return b.getvalue()


def event(look, pic="_No response_", tick="x", name="Neon", number=5):
    skin = json.dumps({"format": 1, "id": "x", "name": name, "by": "Ann", "look": look, "picture": False})
    body = f"### The skin\r\n\r\n```json\r\n{skin}\r\n```\r\n\r\n### The picture\r\n\r\n{pic}\r\n\r\n### One question\r\n\r\n- [{tick}] I made this skin"
    return {"issue": {"number": number, "body": body, "updated_at": "2026-12-23T10:00:00Z"}}


class Market(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.was, m.SKINS = m.SKINS, self.dir
        self.get, m.download = m.download, lambda url: picture()

    def tearDown(self):
        m.SKINS, m.download = self.was, self.get
        shutil.rmtree(self.dir)

    def run_it(self, what, e):
        f, out = self.dir / "event", self.dir / "say"
        f.write_text(json.dumps(e), "utf-8")
        m.sys.argv = ["market.py", what, str(f), str(out)]
        code = 0
        try:
            m.main()
        except SystemExit as x:
            code = x.code
        return code, out.read_text("utf-8")

    def test_only_what_the_rules_allow(self):
        skin, left, _ = m.from_issue(event({"accent": "#FF00AA", "tint": 9e9, "css": "x", "bgDark": "red;}", "hiddenParts": ["address", "clock"], "customSearch": "https://evil.example"}))
        self.assertEqual(skin["look"], {"accent": "#ff00aa", "tint": 400, "hiddenParts": ["clock"]})
        self.assertEqual(sorted(left), ["bgDark", "css", "customSearch"])

    def test_arrangement(self):
        raw = {"side": {"col": [{"i": ["address", "evil", "address", 3], "a": "x"}, 5, {"i": []}], "bar": "no", "css": "x",
                        "size": {"address": {"w": 1, "h": 9e9}, "tabs": {"w": "url(x)"}, "music": {"w": 40, "z": 1}}, "hide": ["address", "music", "tabs"]},
               "nope": {}, "start": {"clock": {"ax": "l", "x": 1e9, "ay": "}", "s": 2}, "evil": {"x": 1}}}
        good = {"side": {"col": [{"i": ["address"], "a": ""}], "bar": [], "size": {"address": {"h": 110}, "music": {"w": 40}}, "hide": ["music"]},
                "start": {"clock": {"ax": "l", "x": 3000, "s": 2}}}
        rule = m.RULES["look"]["arrange"]
        self.assertEqual(m.allowed(rule, raw), good)
        self.assertEqual(m.allowed(rule, good), good)
        for junk in ([], "x", 3, None):
            self.assertIsNone(m.allowed(rule, junk))

    def test_bad_ones(self):
        ok = {"accent": "#ff00aa"}
        for e in [event({}), event({"css": "x"}), event(ok, tick=" "), event(ok, name="\u202e "), event({"bgDark": "#000000", "fgDark": "#111111"}),
                  event({**ok, "newTabLook": "image"}), event({**ok, "newTabLook": "image"}, pic="![](https://evil.example/a.png)"), {"issue": {"number": 1, "body": None}},
                  {"issue": {"number": 1, "body": "### The skin\n\n```json\n" + "[" * 9000 + "\n```"}}]:
            code, say = self.run_it("add", e)
            self.assertEqual(code, 3, say)
            self.assertFalse(list(self.dir.glob("*/skin.json")))

    def test_in_and_out_again(self):
        look = {"accent": "#ff00aa", "newTabLook": "image"}
        pic = f"![picture]({URL})"
        self.assertEqual(self.run_it("check", event(look, pic))[0], 0)
        self.assertEqual(self.run_it("add", event(look, pic))[0], 0)
        self.assertEqual(self.run_it("add", event(look, pic))[0], 3)  # twice
        self.assertEqual(self.run_it("add", event(look, pic, number=6))[0], 0)  # the same name
        self.assertEqual({s["id"] for s in json.loads((self.dir / "index.json").read_text("utf-8"))["skins"]}, {"neon", "neon-2"})
        for f, most in (("picture.jpg", 1_200_000), ("small.jpg", 60_000)):
            data = (self.dir / "neon" / f).read_bytes()
            self.assertTrue(data.startswith(b"\xff\xd8\xff") and len(data) <= most)
        self.assertEqual(self.run_it("remove", event(look, pic))[0], 0)
        self.assertEqual([s["id"] for s in m.shelf()], ["neon-2"])

    def test_pictures(self):
        with Image.open(io.BytesIO(m.pictures(picture("WEBP"))[0])) as im:
            self.assertEqual((im.format, im.size, im.getexif()), ("JPEG", (1600, 1000), {}))
        for bad in (b"<svg/>", b"\xff\xd8\xff junk", picture(size=(100, 100)), picture("GIF")):
            with self.assertRaises(m.Bad):
                m.pictures(bad)

    def test_comments_are_plain(self):
        self.assertEqual(m.md("@you [x](y)"), "&#64;you &#91;x&#93;&#40;y&#41;")


unittest.main()
