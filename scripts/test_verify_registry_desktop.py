import json
import tempfile
import unittest
from pathlib import Path

from verify_registry_desktop import PNG, verify


class EvidenceTests(unittest.TestCase):
    def test_valid_and_invalid_evidence(self):
        for platform in ("Windows", "Linux", "macOS"):
            with self.subTest(platform=platform), tempfile.TemporaryDirectory() as d:
                root = Path(d)
                (root / "version.txt").write_text("clickless 0.1.3\n")
                windows = platform == "Windows"
                capture = {"pid": 42, "title": "Clickless", "label": "01-clickless",
                           "binary": "clickless-settings", "changedSamplePixels": 100, "changed_pixels": 100}
                report = {"app": "clickless", "status": "passed", "captures": [capture]}
                path = root / "desktop-evidence.json"
                path.write_text(json.dumps(report))
                image = root / ("01-clickless-window.png" if windows else "clickless-settings-window.png")
                image.write_bytes(PNG + b"x" * 64)
                verify(root, platform, "0.1.3")
                with self.assertRaises(ValueError):
                    verify(root, platform, "0.1.4")
                image.write_bytes(b"x" * 72)
                with self.assertRaises(ValueError):
                    verify(root, platform, "0.1.3")
                image.write_bytes(PNG + b"x" * 64)
                capture.update(pid=0)
                path.write_text(json.dumps(report))
                with self.assertRaises(ValueError):
                    verify(root, platform, "0.1.3")
                capture.update(pid=42)
                report["status"] = "unavailable"
                path.write_text(json.dumps(report))
                if not windows:
                    with self.assertRaises(ValueError):
                        verify(root, platform, "0.1.3")
                (root / "failure.txt").write_text("failure")
                with self.assertRaises(ValueError):
                    verify(root, platform, "0.1.3")


if __name__ == "__main__":
    unittest.main()
