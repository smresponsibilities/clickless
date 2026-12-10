#!/usr/bin/env python3
"""Launch real installed GUI binaries, require an owned visible window and pixel change.

Linux: run inside a private Xvfb desktop with a window manager/compositor.
macOS: native WindowServer only. An unavailable capture session is reported,
not counted as a desktop pass. Any application failure on a usable display fails.
"""
import argparse
import json
import os
import platform
import re
import signal
import subprocess
import tempfile
import time
from pathlib import Path

from PIL import Image, ImageChops

SWIFT = r"""
import AppKit
import CoreGraphics
import Foundation

let args = CommandLine.arguments
if args.count == 2 && args[1] == "probe" {
    if CGSessionCopyCurrentDictionary() == nil || !CGPreflightScreenCaptureAccess() {
        exit(77)
    }
    print("WindowServer and screen capture authorized")
    exit(0)
}
let pid = Int(args[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
let owned = windows.filter { w in
    guard let owner = w[kCGWindowOwnerPID as String] as? Int,
          let bounds = w[kCGWindowBounds as String] as? [String: Any],
          let width = bounds["Width"] as? Double,
          let height = bounds["Height"] as? Double else { return false }
    return owner == pid && width >= 16 && height >= 16 &&
        (w[kCGWindowAlpha as String] as? Double ?? 0) > 0
}.map { w in
    ["id": w[kCGWindowNumber as String] as? Int ?? 0,
     "title": w[kCGWindowName as String] as? String ?? "",
     "bounds": w[kCGWindowBounds as String] as? [String: Any] ?? [:]] as [String: Any]
}
let data = try JSONSerialization.data(withJSONObject: owned)
print(String(data: data, encoding: .utf8)!)
"""


def run(*args, **kwargs):
    return subprocess.run(args, text=True, capture_output=True, timeout=15, **kwargs)


def grab(path, mac):
    result = run("screencapture", "-x", str(path)) if mac else run("import", "-window", "root", str(path))
    if result.returncode or not path.is_file():
        raise RuntimeError(f"Desktop capture failed: {result.stderr}")
    with Image.open(path) as im:
        return im.convert("RGB")


def visible_windows(pid, mac, helper):
    if mac:
        result = run(str(helper), str(pid), check=True)
        for w in json.loads(result.stdout):
            b = w["bounds"]
            yield w["id"], w["title"], tuple(int(b[k]) for k in ("X", "Y", "Width", "Height"))
        return
    ids = run("xdotool", "search", "--onlyvisible", "--pid", str(pid))
    if ids.returncode not in (0, 1):
        raise RuntimeError(ids.stderr)
    for wid in ids.stdout.split():
        title = run("xdotool", "getwindowname", wid)
        geo = run("xwininfo", "-id", wid)
        if title.returncode or geo.returncode:
            continue
        fields = [re.search(rf"{k}:\s*(-?\d+)", geo.stdout) for k in
                  ("Absolute upper-left X", "Absolute upper-left Y", "Width", "Height")]
        if all(fields):
            yield wid, title.stdout.strip(), tuple(int(m.group(1)) for m in fields)


def changed(before, after, bounds):
    if before.size != after.size:
        raise RuntimeError("Display dimensions changed during acceptance")
    x, y, w, h = bounds
    box = (max(0, x), max(0, y), min(after.width, x+w), min(after.height, y+h))
    if box[2]-box[0] < 16 or box[3]-box[1] < 16:
        return 0, None
    delta = ImageChops.difference(before.crop(box), after.crop(box))
    # Count real changes, not a single altered pixel or screenshot metadata.
    count = sum(1 for rgb in delta.getdata() if sum(rgb) > 36)
    return count, box


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--app", choices=["diypets", "clickless"], required=True)
    p.add_argument("--bin-dir", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--allow-unavailable-macos", action="store_true")
    p.add_argument("--clickless-runtime-name", choices=["clickless", "Clickless"],
                   help="Use the installed registry binary name instead of the bundle executable")
    p.add_argument("--clickless-default-tray", action="store_true",
                   help="Launch the normal runtime with its optional tray integration")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    mac = platform.system() == "Darwin"
    report = {"app": a.app, "platform": platform.system(), "commit": os.getenv("GITHUB_SHA"),
              "status": "failed", "captures": []}
    children = []
    try:
        with tempfile.TemporaryDirectory() as tmp:
            helper = Path(tmp) / "window-probe"
            if mac:
                source = Path(tmp) / "probe.swift"
                source.write_text(SWIFT)
                subprocess.run(["swiftc", str(source), "-o", str(helper)], check=True, timeout=90)
                probe = run(str(helper), "probe")
                if probe.returncode == 77 and a.allow_unavailable_macos:
                    report.update(status="unavailable", reason="WindowServer session or screen-recording authorization unavailable")
                    print("GUI NOT VERIFIED:", report["reason"])
                    return
                if probe.returncode:
                    raise RuntimeError("Native macOS capture capability probe failed")
            elif not os.getenv("DISPLAY"):
                raise RuntimeError("Linux desktop acceptance requires DISPLAY")
            plan = ([("diypets", r"^diypets - ", []), ("diypets-settings", r"DIYPets Settings", []),
                     ("diypets-creator", r"DIYPets Studio", [])] if a.app == "diypets"
                    else [("clickless-settings", r"Clickless", ["--gpui"])])
            if a.app == "clickless":
                exe = a.bin_dir / (a.clickless_runtime_name or ("Clickless" if mac else "clickless"))
                runtime_args = [] if a.clickless_default_tray else ["--no-tray"]
                daemon = subprocess.Popen([str(exe.resolve()), *runtime_args], cwd=tmp, start_new_session=True,
                                          stdout=(a.out/"runtime-stdout.txt").open("wb"),
                                          stderr=(a.out/"runtime-stderr.txt").open("wb"))
                children.append(daemon)
                report["runtime_args"] = runtime_args
                time.sleep(3)
                if daemon.poll() is not None:
                    stderr = (a.out / "runtime-stderr.txt").read_text(errors="replace")
                    raise RuntimeError(f"Clickless runtime exited {daemon.returncode}: {stderr[-2000:]}")
            for name, title_pattern, args in plan:
                before = grab(a.out / f"{name}-before.png", mac)
                exe = a.bin_dir / name
                if not exe.is_file() or not os.access(exe, os.X_OK):
                    raise RuntimeError(f"Missing installed executable {exe}")
                with (a.out/f"{name}-stdout.txt").open("wb") as stdout, (a.out/f"{name}-stderr.txt").open("wb") as stderr:
                    # Preserve the invoked path (including Nix/Homebrew wrappers).
                    proc = subprocess.Popen([str(exe.absolute()), *args], cwd=tmp, stdout=stdout, stderr=stderr, start_new_session=True)
                    children.append(proc)
                    deadline = time.monotonic() + 45
                    while time.monotonic() < deadline:
                        if proc.poll() is not None:
                            raise RuntimeError(f"{name} exited before GUI capture: {proc.returncode}")
                        for wid, title, bounds in visible_windows(proc.pid, mac, helper):
                            if not re.search(title_pattern, title, re.I):
                                continue
                            shot = grab(a.out / f"{name}-desktop.png", mac)
                            n, box = changed(before, shot, bounds)
                            if n < 48:
                                continue
                            shot.crop(box).save(a.out/f"{name}-window.png")
                            report["captures"].append({"binary": name, "pid": proc.pid, "title": title,
                                                       "window": wid, "bounds": bounds, "changed_pixels": n})
                            print(f"Captured {name}: {n} changed pixels, PID {proc.pid}")
                            break
                        else:
                            time.sleep(0.5)
                            continue
                        break
                    else:
                        raise RuntimeError(f"No rendered app-owned window for {name}")
                    if proc.poll() is not None:
                        raise RuntimeError(f"{name} exited immediately after capture")
                    os.killpg(proc.pid, signal.SIGTERM)
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(proc.pid, signal.SIGKILL)
                        proc.wait(timeout=5)
            if a.app == "clickless" and children[0].poll() is not None:
                raise RuntimeError("Clickless runtime exited during GUI test")
            report["status"] = "passed"
    except Exception as exc:
        report["reason"] = str(exc)
        raise
    finally:
        for proc in children:
            if proc.poll() is None:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait(timeout=5)
        (a.out/"desktop-evidence.json").write_text(json.dumps(report, indent=2)+"\n")


if __name__ == "__main__":
    main()
