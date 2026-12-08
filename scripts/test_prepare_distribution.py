import hashlib
import json
import io
import plistlib
import stat
import struct
from unittest.mock import patch
import tarfile
import tempfile
import zipfile
from pathlib import Path
import unittest
import prepare_distribution as distribution
from download_metrics import summarize
from audit_linux_abi import inspect
from verify_distribution_bundle import verify
from plan_distribution_update import decide, plan_target, version_key, TARGETS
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
        self.assertIn('depends_on macos: ">= :big_sur"', files["homebrew/Casks/clickless.rb"])
        self.assertIn("clickless 0.1.3", files["homebrew/Formula/clickless-linux.rb"])

    def test_bad_version_hash(self):
        for version in ("../1", "0.1.3-rc1", "0.01.3"):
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

    @staticmethod
    def fixture(version="0.1.3"):
        windows = io.BytesIO()
        pe = bytearray(128)
        pe[:2] = b"MZ"
        struct.pack_into("<I", pe, 60, 64)
        pe[64:68] = b"PE\x00\x00"
        struct.pack_into("<H", pe, 68, 0x8664)
        struct.pack_into("<H", pe, 88, 0x20B)
        with zipfile.ZipFile(windows, "w") as z:
            for n in distribution.BIN:
                z.writestr(n + ".exe", pe)
            for n in ("README.md", "LICENSE-MIT", "LICENSE-APACHE"):
                z.writestr(n, "fixture")
        linux = io.BytesIO()
        with tarfile.open(fileobj=linux, mode="w:gz") as tar:
            for n in (*distribution.BIN, "README.md", "LICENSE-MIT", "LICENSE-APACHE",
                      "clickless.desktop", "icons/hicolor/48x48/apps/clickless.png"):
                item = tarfile.TarInfo("./" + n)
                item.mode = 0o755 if n in distribution.BIN else 0o644
                item.size = 1
                tar.addfile(item, io.BytesIO(b"x"))
        mac = io.BytesIO()
        with zipfile.ZipFile(mac, "w") as z:
            info = {"CFBundleExecutable": "Clickless",
                    "CFBundleIdentifier": "org.smresponsibilities.clickless",
                    "CFBundleShortVersionString": version}
            z.writestr("Clickless.app/Contents/Info.plist", plistlib.dumps(info))
            for n in ("Clickless", "clicklessctl", "clickless-settings"):
                entry = zipfile.ZipInfo("Clickless.app/Contents/MacOS/" + n)
                entry.create_system = 3
                entry.external_attr = (stat.S_IFREG | 0o755) << 16
                z.writestr(entry, b"fixture")
        blobs = dict(zip(NAMES, (windows.getvalue(), linux.getvalue(), mac.getvalue())))
        blobs["SHA256SUMS.txt"] = "".join(
            f"{hashlib.sha256(v).hexdigest()}  {n}\n" for n, v in blobs.items()).encode()
        base = f"https://github.com/{REPO}/releases/download/v{version}/"
        release = {"tag_name": "v" + version, "draft": False, "prerelease": False,
                   "published_at": "2026-12-08T00:00:00Z",
                   "assets": [{"name": n, "browser_download_url": base+n, "size": len(v),
                               "digest": "sha256:" + hashlib.sha256(v).hexdigest(),
                               "download_count": 2} for n, v in blobs.items()]}
        return release, {base+n: v for n, v in blobs.items()}

    def run_fixture(self, releases, blobs, out, *args):
        with patch.object(distribution, "list_releases", return_value=releases), \
                patch.object(distribution, "read_url", side_effect=lambda url: blobs[url]), \
                patch("sys.argv", ["prepare_distribution.py", "--out", str(out), *args]):
            distribution.main()

    def test_full_pipeline(self):
        release, blobs = self.fixture()
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp)/"first", Path(tmp)/"second"
            self.run_fixture([release], blobs, a)
            self.run_fixture([release], blobs, b, "--version", "0.1.3")
            first = {p.relative_to(a): p.read_bytes() for p in a.rglob("*") if p.is_file()}
            second = {p.relative_to(b): p.read_bytes() for p in b.rglob("*") if p.is_file()}
            self.assertEqual(first, second)
            self.assertEqual(len(first), 5)
            verify(a, "0.1.3")
            with self.assertRaises(ValueError):
                verify(a, "0.1.4")
            manifest = b / "scoop/bucket/clickless.json"
            manifest.write_text("{}")
            with self.assertRaises(ValueError):
                verify(b, "0.1.3")
            proof = json.loads((a/"provenance.json").read_text())
            for name, digest in proof["candidate_sha256"].items():
                self.assertEqual(hashlib.sha256((a/name).read_bytes()).hexdigest(), digest)
            with self.assertRaises(SystemExit):
                self.run_fixture([release], blobs, a)
            self.assertEqual(first, {p.relative_to(a): p.read_bytes() for p in a.rglob("*") if p.is_file()})

    def test_missing_draft_and_corruption_fail_closed(self):
        release, blobs = self.fixture()
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)/"out"
            self.run_fixture([], {}, out)
            self.run_fixture([dict(release, draft=True)], {}, out)
            self.assertFalse(out.exists())
            with self.assertRaises(SystemExit):
                self.run_fixture([], {}, out, "--version", "0.1.3")
            self.assertFalse(out.exists())
            for url in blobs:
                corrupted = dict(blobs)
                corrupted[url] = b"tampered"
                with self.assertRaises(ValueError):
                    self.run_fixture([release], corrupted, out)
                self.assertFalse(out.exists())

    def test_version_order(self):
        old, old_blobs = self.fixture("0.1.9")
        new, new_blobs = self.fixture("0.1.10")
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)/"out"
            self.run_fixture([old, dict(new, prerelease=True), new],
                             {**old_blobs, **new_blobs}, out)
            self.assertEqual((out/"version.txt").read_text().strip(), "0.1.10")

    def test_archive_layout(self):
        release, blobs = self.fixture()
        with tempfile.TemporaryDirectory() as tmp:
            linux, mac = Path(tmp)/"linux.tar.gz", Path(tmp)/"mac.zip"
            linux.write_bytes(blobs[release["assets"][1]["browser_download_url"]])
            mac.write_bytes(blobs[release["assets"][2]["browser_download_url"]])
            validate_unix(linux, False)
            validate_unix(mac, True, "0.1.3")
            with self.assertRaises(ValueError):
                validate_unix(mac, True, "0.1.4")
            with tarfile.open(linux, "w:gz") as tar:
                item = tarfile.TarInfo("../escape")
                tar.addfile(item)
            with self.assertRaises(ValueError):
                validate_unix(linux, False)
            with zipfile.ZipFile(mac, "a") as z:
                entry = zipfile.ZipInfo("Clickless.app/escape")
                entry.create_system = 3
                entry.external_attr = (stat.S_IFLNK | 0o777) << 16
                z.writestr(entry, "../../escape")
            with self.assertRaises(ValueError):
                validate_unix(mac, True)

    def test_explicit_release_not_latest(self):
        old, old_blobs = self.fixture("0.1.9")
        new, new_blobs = self.fixture("0.1.10")
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)/"out"
            self.run_fixture([old, new], {**old_blobs, **new_blobs},
                             out, "--version", "0.1.9")
            self.assertEqual((out/"version.txt").read_text().strip(), "0.1.9")

    def test_linux_abi_ceiling(self):
        import subprocess
        text = ("Class: ELF64\nMachine: Advanced Micro Devices X86-64\n"
                "[Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]\n"
                "Name: GLIBC_2.39\n")
        with patch("audit_linux_abi.subprocess.run", return_value=subprocess.CompletedProcess([], 0, text, "")):
            inspect(Path("fixture"))
        for bad in (text.replace("2.39", "2.43"), text + "Name: GLIBC_PRIVATE\n",
                    text + "(RUNPATH)\n"):
            with patch("audit_linux_abi.subprocess.run", return_value=subprocess.CompletedProcess([], 0, bad, "")):
                with self.assertRaises(ValueError):
                    inspect(Path("fixture"))

    def test_pipeline_abi_gate(self):
        release, blobs = self.fixture()
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)/"out"
            with patch("audit_linux_abi.inspect", side_effect=ValueError("incompatible glibc")) as check:
                with self.assertRaisesRegex(ValueError, "incompatible glibc"):
                    self.run_fixture([release], blobs, out, "--audit-linux")
                check.assert_called_once()
            self.assertFalse(out.exists())
            with patch("audit_linux_abi.inspect") as check:
                self.run_fixture([release], blobs, out, "--audit-linux")
                self.assertEqual(check.call_count, 3)

    def test_promotion_guards(self):
        mapping = TARGETS["smresponsibilities/scoop-bucket"]
        path, source = next(iter(mapping.items()))
        proposed = render("0.1.10", self.hashes)[source].encode()
        old = render("0.1.9", self.hashes)[source].encode()
        newer = render("0.2.0", self.hashes)[source].encode()
        self.assertEqual(decide(path, None, proposed, "0.1.10"), "add")
        self.assertEqual(decide(path, old, proposed, "0.1.10"), "update")
        self.assertEqual(decide(path, proposed, proposed, "0.1.10"), "unchanged")
        for bad in (newer, proposed + b"\n", b"{}"):
            with self.assertRaises((ValueError, KeyError)):
                decide(path, bad, proposed, "0.1.10")
        with self.assertRaises(ValueError):
            version_key("0.01.3")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / source).parent.mkdir(parents=True)
            (root / source).write_bytes(proposed)
            self.assertEqual(plan_target(mapping, {}, root, "0.1.10", [], False)["state"],
                             "ready-for-owner-review")
            self.assertEqual(plan_target(mapping, {}, root, "0.1.10", [{"number": 1}], False)["state"],
                             "existing-pr-review")
            self.assertEqual(plan_target(mapping, {}, root, "0.1.10", [], True)["state"],
                             "existing-branch-review")
            self.assertEqual(plan_target(mapping, {path: proposed}, root, "0.1.10", [], False)["state"],
                             "unchanged")
        for path, source in TARGETS["smresponsibilities/homebrew-tap"].items():
            previous = render("0.1.9", self.hashes)[source].encode()
            candidate = render("0.1.10", self.hashes)[source].encode()
            self.assertEqual(decide(path, previous, candidate, "0.1.10"), "update")
            with self.assertRaises(ValueError):
                decide(path, candidate, previous, "0.1.9")

    def test_consumer_rechecks_public_metadata(self):
        release, blobs = self.fixture()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)/"candidate"
            self.run_fixture([release], blobs, root)
            with patch("verify_distribution_bundle.list_releases", return_value=[release]):
                verify(root, "0.1.3", public=True)
            release["assets"][0]["digest"] = "sha256:" + "f"*64
            with patch("verify_distribution_bundle.list_releases", return_value=[release]):
                with self.assertRaisesRegex(ValueError, "metadata changed"):
                    verify(root, "0.1.3", public=True)
            (root/"homebrew/Casks/unexpected.rb").write_text("# unexpected")
            with self.assertRaisesRegex(ValueError, "Unexpected files"):
                verify(root, "0.1.3")

    def test_metrics(self):
        release, _ = self.fixture()
        result = summarize([release, dict(release, draft=True)])
        self.assertEqual(result["github_release_binary_downloads"], 6)
        self.assertEqual(result["other_asset_downloads"], 2)
        self.assertEqual(len(result["releases"]), 1)
        release["assets"][0]["download_count"] = -1
        with self.assertRaises(ValueError):
            summarize([release])

if __name__ == "__main__":
    unittest.main()
