#!/usr/bin/env python3
"""Require evidence from the installed registry executable, not a fixture pass."""
import json
import sys
from pathlib import Path

PNG = b"\x89PNG\r\n\x1a\n"


def verify(root, os_name, version):
    root = Path(root)
    if (root / "version.txt").read_text().strip() != f"clickless {version}":
        raise ValueError("Installed version mismatch")
    report = json.loads((root / "desktop-evidence.json").read_text(encoding="utf-8-sig"))
    if report.get("app") != "clickless":
        raise ValueError("Wrong application")
    if (root / "failure.txt").exists():
        raise ValueError("Desktop capture recorded failure")
    if os_name == "Windows":
        matches = [c for c in report.get("captures", []) if c.get("label") == "01-clickless"
                   and c.get("changedSamplePixels", 0) >= 12]
        image = "01-clickless-window.png"
    elif os_name in ("Linux", "macOS"):
        if report.get("status") != "passed":
            raise ValueError("Native desktop was not verified")
        matches = [c for c in report.get("captures", []) if c.get("binary") == "clickless-settings"
                   and c.get("changed_pixels", 0) >= 48]
        image = "clickless-settings-window.png"
    else:
        raise ValueError("Unsupported evidence platform")
    if len(matches) != 1 or not matches[0].get("pid") or "clickless" not in matches[0].get("title", "").lower():
        raise ValueError("Expected one visible rendered Settings window")
    path = root / image
    if path.stat().st_size <= 32 or path.read_bytes()[:8] != PNG:
        raise ValueError("Missing PNG screenshot")
    print(f"Registry desktop verified: {os_name} {version}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), sys.argv[2], sys.argv[3])
