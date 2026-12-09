import hashlib
import tempfile
import unittest
from pathlib import Path
from release_candidate import NAMES, verify_candidate, verify_deb

class ReleaseCandidateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name in NAMES:
            (self.root / name).write_bytes(name.encode())
        (self.root / "SHA256SUMS.txt").write_text("".join(
            f"{hashlib.sha256(name.encode()).hexdigest()}  {name}\n" for name in NAMES))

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

if __name__ == "__main__":
    unittest.main()
