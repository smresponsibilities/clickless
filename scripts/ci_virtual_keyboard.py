#!/usr/bin/env python3
"""Private CI-only kernel keyboard; never select or grant access to host keyboards."""
import os
from pathlib import Path
import pwd
import re
import signal
import subprocess
import sys
import threading
import time

from evdev import UInput, ecodes

NAME = "Clickless CI fixture keyboard"
UINPUT = "/dev/uinput"


def main():
    ready = Path(sys.argv[1])
    user = sys.argv[2]
    if os.geteuid() != 0 or not re.fullmatch(r"[a-zA-Z0-9_-]+", user):
        raise RuntimeError("Expected a privileged fixture and a specific runner user")
    if pwd.getpwnam(user).pw_uid == 0:
        raise RuntimeError("Application must run as an unprivileged user")
    stop = threading.Event()
    signal.signal(signal.SIGTERM, lambda *_: stop.set())
    signal.signal(signal.SIGINT, lambda *_: stop.set())
    (ready / "pid").write_text(str(os.getpid()) + "\n")
    saved = subprocess.check_output(["getfacl", "-p", UINPUT])
    try:
        subprocess.run(["setfacl", "-m", f"u:{user}:rw", UINPUT], check=True)
        with UInput({ecodes.EV_KEY: [ecodes.KEY_CAPSLOCK, ecodes.KEY_A]},
                    name=NAME, bustype=ecodes.BUS_VIRTUAL, devnode=UINPUT) as keyboard:
            device = None
            for _ in range(100):
                for entry in Path("/sys/class/input").glob("event*"):
                    try:
                        if (entry / "device/name").read_text().strip() == NAME:
                            if device is not None and device != entry.name:
                                raise RuntimeError("Ambiguous CI keyboard")
                            device = entry.name
                    except FileNotFoundError:
                        continue
                if device is not None and Path("/dev/input", device).exists():
                    break
                if stop.wait(0.1):
                    return
            if not device or not re.fullmatch(r"event[0-9]+", device):
                raise RuntimeError("Kernel did not expose the virtual keyboard")
            path = Path("/dev/input", device)
            if not path.is_char_device():
                raise RuntimeError("Fixture is not a character device")
            subprocess.run(["setfacl", "-m", f"u:{user}:rw", str(path)], check=True)
            (ready / "device.tmp").write_text(str(path) + "\n")
            (ready / "device.tmp").replace(ready / "device")
            print(f"Real kernel fixture ready: {path}", flush=True)
            # Bound the root helper even if the parent job is interrupted.
            stop.wait(240)
    finally:
        subprocess.run(["setfacl", "--restore=-"], input=saved, check=True)


if __name__ == "__main__":
    main()
