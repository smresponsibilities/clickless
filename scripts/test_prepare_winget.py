import importlib.util
import hashlib
import tempfile
import unittest
import zipfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("prepare_winget", Path(__file__).with_name("prepare_winget.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class Preflight(unittest.TestCase):
    def release(self):
        return {"tag_name": "v0.1.3", "draft": False, "prerelease": False,
                "published_at": "2026-12-08T00:00:00Z", "assets": [
                    {"name": n, "browser_download_url": f"https://github.com/{module.REPO}/releases/download/v0.1.3/{n}"}
                    for n in (module.ARCHIVE, "SHA256SUMS.txt")]}

    def test_reject_unpublished_and_wrong_url(self):
        release = self.release()
        module.verify_release(release, "0.1.3")
        for field in ("draft", "prerelease"):
            bad = dict(release, **{field: True})
            with self.assertRaises(ValueError):
                module.verify_release(bad, "0.1.3")
        with self.assertRaises(ValueError):
            module.verify_release(release, "0.1.4")
        release["assets"][0]["browser_download_url"] = "https://example.com/temporary.zip"
        with self.assertRaises(ValueError):
            module.verify_release(release, "0.1.3")

    def test_manifest_dependencies_and_aliases(self):
        files = module.manifests("0.1.3", "2026-12-08", self.release()["assets"][0]["browser_download_url"], "A"*64)
        self.assertEqual(len(files), 3)
        installer = files[module.PACKAGE + ".installer.yaml"]
        for name in module.EXES:
            self.assertIn("PortableCommandAlias: " + name[:-4], installer)
        self.assertIn(module.VC, installer)
        self.assertIn(module.APP_RUNTIME, installer)
        with self.assertRaises(ValueError):
            module.manifests("0.1.3", "2026-12-08", "", "PLACEHOLDER")

    def test_real_install_does_not_force_dependency_scope(self):
        workflow = (Path(__file__).resolve().parents[1] / ".github/workflows/winget-preflight.yml").read_text()
        installs = [line.strip() for line in workflow.splitlines() if line.strip().startswith("winget install --manifest ")]
        self.assertEqual(len(installs), 1)
        command = installs[0]
        self.assertNotIn("--scope", command)
        self.assertNotIn("--skip-dependencies", command)
        self.assertIn("--dependency-source winget", command)
        self.assertIn("github.event.pull_request.head.repo.full_name == github.repository", workflow)
        self.assertIn("Installed binary mismatch", workflow)
        self.assertIn("Windows App Runtime 2 package not registered", workflow)
        self.assertIn("capture_windows_desktop.ps1", workflow)
        self.assertIn("Installed executable remains after removal", workflow)
        uninstalls = [line.strip() for line in workflow.splitlines() if line.strip().startswith("winget uninstall ")]
        self.assertEqual(len(uninstalls), 1)
        self.assertIn('--manifest "winget-out/manifests/s/smresponsibilities/clickless/$env:VERSION"', uninstalls[0])
        self.assertNotIn("--source winget", uninstalls[0])
        self.assertIn("--accept-source-agreements", uninstalls[0])
        self.assertNotIn("--scope", uninstalls[0])

    def test_reject_corrupt_hash_and_non_pe(self):
        with tempfile.TemporaryDirectory() as temp:
            p = Path(temp) / module.ARCHIVE
            with zipfile.ZipFile(p, "w") as z:
                for name in module.EXES + ("README.md", "LICENSE-MIT", "LICENSE-APACHE"):
                    z.writestr(name, b"not executable")
            with self.assertRaisesRegex(ValueError, "SHA256SUMS"):
                module.verify_archive(p, "0"*64+"  "+module.ARCHIVE, {})
            digest = hashlib.sha256(p.read_bytes()).hexdigest()
            with self.assertRaisesRegex(ValueError, "not a PE"):
                module.verify_archive(p, digest+"  "+module.ARCHIVE, {"size": p.stat().st_size, "digest": "sha256:" + digest})


if __name__ == "__main__":
    unittest.main()
