#!/usr/bin/env python3
"""Test the transcript's public CLI using an isolated real Cargo workspace."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from retain_cargo_test import COMPLETE_BYTES, DIAGNOSTIC_BYTES, Transcript


WRAPPER = Path(__file__).resolve().with_name("retain_cargo_test.py")


class WorkspaceEvidenceTest(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)

    def run_cargo(self, *arguments):
        log = self.root / "workspace test.log"
        proc = subprocess.run(
            [sys.executable, str(WRAPPER), str(log), "--locked", *arguments],
            env={**os.environ, "CARGO_NET_OFFLINE": "true", "CARGO_TARGET_DIR": str(self.root / "target")},
            cwd=self.root,
            capture_output=True,
            timeout=120,
            check=False,
        )
        self.assertTrue(log.is_file(), proc.stderr.decode(errors="replace"))
        return proc, log.read_bytes()

    def test_real_cargo_pass_and_aggregate_failures(self):
        (self.root / "Cargo.toml").write_text(
            '[package]\nname="transcript-fixture"\nversion="0.1.0"\nedition="2021"\n',
            encoding="utf-8",
        )
        (self.root / "Cargo.lock").write_text(
            'version = 4\n\n[[package]]\nname = "transcript-fixture"\nversion = "0.1.0"\n',
            encoding="utf-8",
        )
        for folder in ["src", "tests"]:
            (self.root / folder).mkdir()
        (self.root / "src/lib.rs").write_text(
            '#[test] fn fixture_passes() { println!("fixture stdout"); eprintln!("fixture stderr"); }\n',
            encoding="utf-8",
        )
        for name in ("alpha", "zulu"):
            (self.root / f"tests/{name}.rs").write_text(
                f'#[test] fn {name}_fails() {{ panic!("{name} fixture error"); }}\n',
                encoding="utf-8",
            )
        passed, log = self.run_cargo("fixture_passes", "--", "--nocapture")
        self.assertEqual(passed.returncode, 0, log)
        for expected in (b"Cargo exit: 0", b"fixture stdout", b"fixture stderr", b"test result: ok."):
            self.assertIn(expected, log)

        failed, log = self.run_cargo("--all-targets")
        self.assertEqual(failed.returncode, 101, log)
        for expected in (
            b"Cargo exit: 101",
            b"alpha_fails ... FAILED",
            b"alpha fixture error",
            b"zulu_fails ... FAILED",
            b"zulu fixture error",
        ):
            self.assertIn(expected, log)

    def test_large_log_is_bounded_and_middle_failure_is_retained(self):
        transcript = Transcript()
        transcript.add(b"start sentinel\n")
        chunk = b"x" * 4095 + b"\n"
        for _ in range(128):
            transcript.add(chunk)
        transcript.add(b"test middle_failure ... FAILED\n")
        for _ in range(128):
            transcript.add(chunk)
        transcript.add(b"end sentinel\n")

        path = self.root / "bounded.log"
        transcript.save(path, 101)
        retained = path.read_bytes()
        self.assertLess(len(retained), COMPLETE_BYTES + DIAGNOSTIC_BYTES + 1024)
        self.assertIn(b"transcript: truncated", retained)
        for expected in (b"start sentinel", b"middle_failure ... FAILED", b"end sentinel"):
            self.assertIn(expected, retained)


if __name__ == "__main__":
    unittest.main()
