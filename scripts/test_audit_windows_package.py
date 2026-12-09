import hashlib
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch
import audit_windows_package as audit


class PackageTests(unittest.TestCase):
    def test_os_imports_and_unknown(self):
        for dll in ("icuuc.dll", "icuin.dll", "icu.dll", "gdiplus.dll", "uiautomationcore.dll", "kernel32.dll"):
            self.assertEqual(audit.classify(dll, set()), "Windows OS")
        for dll in ("icuuc99.dll", "vcruntime140d.dll", "unknown.dll"):
            with self.assertRaises(ValueError):
                audit.classify(dll, set())

    def test_collect_all_unknown_imports(self):
        with tempfile.TemporaryDirectory() as temp:
            archive = Path(temp) / "package.zip"
            checksum = Path(temp) / "package.sha256"
            with zipfile.ZipFile(archive, "w") as z:
                for name in audit.EXES | {"readme.md", "license-mit", "license-apache"}:
                    z.writestr(name, b"fixture")
            checksum.write_text(hashlib.sha256(archive.read_bytes()).hexdigest())
            tables = {"DIRECTORY_ENTRY_IMPORT": ["unknown.dll"], "DIRECTORY_ENTRY_DELAY_IMPORT": ["vendor.dll"]}
            with patch.object(audit, "inspect_pe", return_value=tables):
                with self.assertRaises(ValueError) as exc:
                    audit.audit(archive, checksum, True)
                for name in audit.EXES:
                    for dll in ("unknown.dll", "vendor.dll"):
                        self.assertIn(f"{name}: {dll}", str(exc.exception))

if __name__ == "__main__":
    unittest.main()
