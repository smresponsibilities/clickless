import hashlib
import json
import io
import tarfile
import tempfile
import zipfile
from pathlib import Path
import unittest
from prepare_distribution import assets, verify_bytes, parse_sums, render, normalized, validate_unix, NAMES, REPO

class DistributionTests(unittest.TestCase):
    def setUp(self):
        self.hashes = {name: hashlib.sha256(name.encode()).hexdigest() for name in NAMES}

    def test_render(self):
        files = render("0.1.3", self.hashes)
        scoop = json.loads(files["scoop/bucket/clickless.json"])
        self.assertEqual(scoop["bin"], ["clickless.exe", "clicklessctl.exe", "clickless-settings.exe"])
        self.assertEqual(scoop["architecture"]["64bit"]["hash"], self.hashes[NAMES[0]])
        self.assertIn(self.hashes[NAMES[1]], files["homebrew/Formula/clickless-linux.rb"])
        self.assertIn(self.hashes[NAMES[2]], files["homebrew/Casks/clickless.rb"])
        self.assertNotIn("xattr", files["homebrew/Casks/clickless.rb"])

    def test_bad_version_hash(self):
        for version in ("../1", "0.1.3-rc1"):
            with self.assertRaises(ValueError):
                render(version, self.hashes)
        with self.assertRaises(ValueError):
            render("0.1.3", {name: "0"*64 for name in NAMES})

    def test_checksums(self):
        lines = "\n".join(f"{h}  {n}" for n, h in self.hashes.items())
        self.assertEqual(parse_sums(lines), self.hashes)
        for invalid in (lines + "\n" + lines, lines + "\ninvalid", ""):
            with self.assertRaises(ValueError):
                parse_sums(invalid)

    def test_release_rejection(self):
        r = {"tag_name": "v0.1.3", "draft": False, "prerelease": False,
             "published_at": "2026-12-08", "assets": [
                 {"name": n, "browser_download_url": f"https://github.com/{REPO}/releases/download/v0.1.3/{n}"}
                 for n in (*NAMES, "SHA256SUMS.txt")]}
        self.assertEqual(len(assets(r)), 4)
        for field in ("draft", "prerelease"):
            with self.assertRaises(ValueError):
                assets(dict(r, **{field: True}))
        with self.assertRaises(ValueError):
            assets(dict(r, assets=r["assets"][:-1]))

    def test_digest_and_paths(self):
        a = {"name": "test", "size": 1, "digest": "sha256:" + hashlib.sha256(b"x").hexdigest()}
        verify_bytes(b"x", a)
        with self.assertRaises(ValueError):
            verify_bytes(b"y", a)
        for name in ("../test", "/test", "a\\b"):
            with self.assertRaises(ValueError):
                normalized(name)

    def test_archive_layout(self):
        with tempfile.TemporaryDirectory() as tmp:
            linux = Path(tmp) / "linux.tar.gz"
            mac = Path(tmp) / "mac.zip"
            with tarfile.open(linux, "w:gz") as tar:
                for name in ("clickless", "clicklessctl", "clickless-settings"):
                    item = tarfile.TarInfo("./" + name)
                    item.mode = 0o755
                    item.size = 1
                    tar.addfile(item, io.BytesIO(b"x"))
            validate_unix(linux, False)
            with tarfile.open(linux, "w:gz") as tar:
                item = tarfile.TarInfo("../escape")
                tar.addfile(item)
            with self.assertRaises(ValueError):
                validate_unix(linux, False)
            with zipfile.ZipFile(mac, "w") as z:
                for name in ("Contents/Info.plist", "Contents/MacOS/Clickless",
                             "Contents/MacOS/clicklessctl", "Contents/MacOS/clickless-settings"):
                    z.writestr("Clickless.app/" + name, "fixture")
            validate_unix(mac, True)
            with zipfile.ZipFile(mac, "a") as z:
                z.writestr("../escape", "fixture")
            with self.assertRaises(ValueError):
                validate_unix(mac, True)

if __name__ == "__main__":
    unittest.main()
