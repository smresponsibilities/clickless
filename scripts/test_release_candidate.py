import hashlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from release_candidate import NAMES, verify_candidate, verify_deb, verify_draft, assemble_candidate

class ReleaseCandidateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name in NAMES:
            (self.root / name).write_bytes(name.encode())
        (self.root / "SHA256SUMS.txt").write_text("".join(
            f"{hashlib.sha256(name.encode()).hexdigest()}  {name}\n" for name in NAMES))

    def test_platform_assembly_rejects_collisions(self):
        import shutil
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            source = root / "in"
            for group, name in (("windows", "Clickless-windows-x64.zip"),
                                ("linux", "Clickless-linux-x64.tar.gz"),
                                ("macos", "Clickless-macos.zip")):
                target = source / group
                target.mkdir(parents=True)
                shutil.copyfile(self.root / name, target / name)
            mac = source / "macos" / "Clickless-macos.zip"
            mac.with_name(mac.name + ".sha256").write_text(
                hashlib.sha256(mac.read_bytes()).hexdigest() + "  " + mac.name + "\n")
            self.assertEqual(assemble_candidate(source, root / "out"), verify_candidate(self.root))
            duplicate = source / "linux" / "Clickless-windows-x64.zip"
            duplicate.write_bytes(b"collision")
            with self.assertRaises(ValueError):
                assemble_candidate(source, root / "duplicate")
            duplicate.unlink()
            mac.write_bytes(b"tampered")
            with self.assertRaises(ValueError):
                assemble_candidate(source, root / "tampered")

    def test_exact_candidate(self):
        self.assertEqual(set(verify_candidate(self.root)), set(NAMES))

    def test_tampered_archive(self):
        (self.root / NAMES[0]).write_bytes(b"tampered")
        with self.assertRaises(ValueError):
            verify_candidate(self.root)

    def test_unexpected_asset(self):
        (self.root / "unexpected").write_bytes(b"x")
        with self.assertRaises(ValueError):
            verify_candidate(self.root)

    def test_missing_asset(self):
        (self.root / NAMES[1]).unlink()
        with self.assertRaises(ValueError):
            verify_candidate(self.root)

    def test_duplicate_checksum(self):
        sums = self.root / "SHA256SUMS.txt"
        sums.write_text(sums.read_text() * 2)
        with self.assertRaises(ValueError):
            verify_candidate(self.root)

    def test_deb_separate_checksum(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            name = "clickless_0.1.3-1_amd64.deb"
            (root / name).write_bytes(b"deb")
            (root / (name + ".sha256")).write_text(hashlib.sha256(b"deb").hexdigest() + "  " + name + "\n")
            self.assertEqual(len(verify_deb(root, "0.1.3")), 2)
            (root / name).write_bytes(b"wrong")
            with self.assertRaises(ValueError):
                verify_deb(root, "0.1.3")

    def test_draft_readback(self):
        with tempfile.TemporaryDirectory() as folder:
            deb = Path(folder)
            name = "clickless_0.1.3-1_amd64.deb"
            (deb / name).write_bytes(b"deb")
            (deb / (name + ".sha256")).write_text(hashlib.sha256(b"deb").hexdigest() + "  " + name + "\n")
            paths = list(self.root.iterdir()) + list(deb.iterdir())
            assets = [{"id": i, "name": p.name, "size": p.stat().st_size,
                       "digest": "sha256:" + hashlib.sha256(p.read_bytes()).hexdigest()}
                      for i, p in enumerate(paths)]
            release = {"tag_name": "v0.1.3", "draft": True, "prerelease": False, "id": 1, "assets": assets}
            def readback(args, stdout, **kwargs):
                stdout.write(paths[int(args[-1].rsplit("/", 1)[1])].read_bytes())
            with patch("release_candidate.gh_json", return_value=[[release]]), patch(
                    "release_candidate.subprocess.run", side_effect=readback):
                result = verify_draft("smresponsibilities/clickless", "v0.1.3", self.root, deb)
                self.assertEqual(set(result["assets"]), {p.name for p in paths})
                release["draft"] = False
                with self.assertRaises(ValueError):
                    verify_draft("smresponsibilities/clickless", "v0.1.3", self.root, deb)
                release["draft"] = True
                assets[0]["digest"] = "sha256:" + "0" * 64
                with self.assertRaises(ValueError):
                    verify_draft("smresponsibilities/clickless", "v0.1.3", self.root, deb)

if __name__ == "__main__":
    unittest.main()
