"""python3 tools/extensions/test_shop.py: what the check on GitHub lets through."""
import io, json, struct, subprocess, sys, tempfile, unittest, zipfile
from pathlib import Path
from unittest import mock
sys.path.insert(0, str(Path(__file__).parent))
import shop
from PIL import Image

ID = "ponmlkjihgfedcbaponmlkjihgfedcba"


def crx(manifest, **more):
    b, p = io.BytesIO(), io.BytesIO()
    Image.new("RGB", (128, 128), "red").save(p, "PNG")
    with zipfile.ZipFile(b, "w") as z:
        z.writestr("manifest.json", json.dumps(manifest))
        z.writestr("i.png", p.getvalue())
        for k, v in more.items():
            z.writestr(k.replace("__", "/"), v)
    return b"Cr24" + struct.pack("<II", 3, 4) + b"head" + b.getvalue()


GOOD = {"manifest_version": 3, "name": "Good one", "version": "1", "description": "Does <b>good</b> @things", "icons": {"128": "i.png"}, "permissions": ["tabs"]}


def issue(link=f"https://chromewebstore.google.com/detail/good/{ID}?hl=en", kind="Tools"):
    return {"issue": {"number": 7, "updated_at": "2026-12-29T00:00:00Z", "title": "Extension: x", "body": f"### Its page in the Chrome Web Store\n\n{link}\n\n### Kind\n\n{kind}\n\n### Why is it good?\n\n_No response_"}}


class Shop(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        p = mock.patch.object(shop, "SHOP", Path(self.dir.name) / "extensions")
        p.start()
        self.addCleanup(p.stop)
        shop.SHOP.mkdir()

    def run_(self, what, event, file=None):
        e, out = Path(self.dir.name) / "e.json", Path(self.dir.name) / "out.md"
        e.write_text(json.dumps(event))
        answer = mock.MagicMock()
        answer.__enter__.return_value.read.return_value = crx(GOOD) if file is None else file
        code = 0
        with mock.patch.object(sys, "argv", ["shop.py", what, str(e), str(out)]), mock.patch("urllib.request.urlopen", return_value=answer):
            try:
                shop.main()
            except SystemExit as x:
                code = x.code
        return code, out.read_text()

    def test_a_good_one_goes_in_and_out(self):
        code, said = self.run_("check", issue())
        self.assertEqual(code, 0)
        self.assertIn("tabs", said)
        self.assertNotIn("<b>", said)
        self.assertNotIn("@things", said)
        self.assertFalse(list(shop.SHOP.iterdir()), "a check changes nothing")
        self.assertEqual(self.run_("add", issue())[0], 0)
        x = json.loads((shop.SHOP / "index.json").read_text())["extensions"][0]
        self.assertEqual((x["ext"], x["kind"], x["issue"], x["icon"]), (ID, "tools", 7, "good-one/icon.png"))
        self.assertEqual({p.name for p in (shop.SHOP / "good-one").iterdir()}, {"icon.png", "extension.json"}, "none of its code")
        self.assertEqual(self.run_("add", issue())[0], 3, "not twice")
        self.assertEqual(self.run_("remove", issue())[0], 0)
        self.assertEqual(json.loads((shop.SHOP / "index.json").read_text())["extensions"], [])
        self.assertEqual(self.run_("remove", issue())[0], 3)

    def test_what_stays_out(self):
        for link in ("", "https://evil.example/", "a" * 32, "x" + ID, ID + "9"):
            self.assertEqual(self.run_("check", issue(link))[0], 3, link)
        for file in (b"", b"<html>", crx({**GOOD, "manifest_version": 2}), crx({**GOOD, "theme": {}}), crx({**GOOD, "icons": {"128": "../../etc/passwd"}})):
            self.assertEqual(self.run_("check", issue(), file)[0], 3)

    def test_names(self):
        m = {**GOOD, "name": "__MSG_n__", "default_locale": "de"}
        code, said = self.run_("check", issue(), crx(m, _locales__de__messages_json="{}"))
        self.assertEqual(code, 0)
        two = shop.look_up
        with mock.patch("urllib.request.urlopen") as u:
            u.return_value.__enter__.return_value.read.return_value = crx({**GOOD, "name": "../../x\u202e" + "y" * 200})
            x = two(ID)
        self.assertLessEqual(len(x["name"]), 48)
        self.assertNotIn("\u202e", x["name"])
        shop.put(ID, "tools", "", "", x)
        self.assertEqual(len(list(shop.SHOP.iterdir())), 1, "stays in the store's folder")

    def own(self, manifest=None, **files):
        d = shop.SHOP / "mine" / "files"
        d.mkdir(parents=True)
        (d.parent / "extension.json").write_text(json.dumps({"format": 1, "from": "seek", "name": "Mine", "by": "Seek", "about": "x", "kind": "tools"}))
        (d / "manifest.json").write_text(json.dumps({"manifest_version": 3, "name": "Mine", "version": "1.0", **(manifest or {})}))
        (d / "icon.png").write_bytes(b"x")
        for k, v in files.items():
            (d / k.replace("__", ".")).write_text(v)
        return d

    def test_own_ones(self):
        self.own(a__js="1")
        x = shop.index()[0]
        self.assertTrue(x["ext"].startswith("aaaaaaaa") and shop.CHROME_ID.fullmatch(x["ext"]))
        self.assertEqual([f[0] for f in x["files"]], ["a.js", "icon.png", "manifest.json"])

    def test_own_ones_that_want_too_much(self):
        for m in ({"permissions": ["nativeMessaging"]}, {"permissions": ["debugger"]}, {"manifest_version": 2}, {"version": "1.0-beta"}, {"externally_connectable": {}}):
            d = self.own(m)
            with self.assertRaises(SystemExit, msg=m):
                shop.index()
            shop.shutil.rmtree(d.parent)
        self.own(a__exe="x")
        with self.assertRaises(SystemExit):
            shop.index()

    def test_the_list_is_up_to_date(self):
        root = Path(__file__).resolve().parents[2]
        before = (root / "extensions/index.json").read_bytes()
        subprocess.run([sys.executable, "-I", str(root / "tools/extensions/shop.py"), "index"], check=True, stdout=subprocess.DEVNULL)
        self.assertEqual(before, (root / "extensions/index.json").read_bytes(), "run shop.py index")


if __name__ == "__main__":
    unittest.main()
