"""Read-only, scoped Windows launch evidence. Never exports raw event data."""
from __future__ import annotations

import argparse
from datetime import datetime, timezone
import json
import ntpath
import os
import subprocess
import xml.etree.ElementTree as ET


CHANNELS = {
    "Microsoft-Windows-CodeIntegrity/Operational": {3076: "audit", 3077: "block"},
    "Microsoft-Windows-AppLocker/EXE and DLL": {8003: "audit", 8004: "block"},
}
MAX_EVENTS = 32
ROLE_FILES = ("clickless.exe", "clickless-settings.exe")
FILE_FIELDS = {"filename", "filenamebuffer", "filepath"}


def canonical(path: str) -> str:
    return ntpath.normcase(ntpath.normpath(path.strip()))


def instant(value: str) -> datetime:
    parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    if parsed.utcoffset() is None:
        raise ValueError("time must include UTC offset")
    return parsed.astimezone(timezone.utc)


def aliases(directory: str, system_drive: str, device_for_drive) -> dict[str, str]:
    result = {}
    for name in ROLE_FILES:
        path = canonical(ntpath.join(directory, name))
        drive, tail = ntpath.splitdrive(path)
        if not drive or not tail.startswith("\\"):
            raise ValueError("install directory must be absolute")
        result[path] = name
        if drive.lower() == system_drive.lower():
            result[canonical("%osdrive%" + tail)] = name
        device = device_for_drive(drive)
        if device:
            result[canonical(device + tail)] = name
    return result


def parse_events(xml: str, event_ids: dict[int, str], paths: dict[str, str],
                 started: datetime, ended: datetime) -> dict:
    root = ET.fromstring(xml)
    if root.tag != "Events":
        raise ValueError("event query did not return the expected XML wrapper")
    records = root.findall("{*}Event")
    matches = []
    for record in records:
        event_id = int(record.findtext("./{*}System/{*}EventID") or "0")
        systemtime = record.find("./{*}System/{*}TimeCreated")
        if event_id not in event_ids or systemtime is None:
            continue
        occurred = instant(systemtime.attrib["SystemTime"])
        if not started <= occurred <= ended:
            continue
        roles = {paths[filename] for data in record.findall("./{*}EventData/{*}Data")
                 if data.get("Name", "").lower() in FILE_FIELDS
                 and (filename := canonical(data.text or "")) in paths}
        matches.extend({"role": role, "event_id": event_id, "kind": event_ids[event_id],
                        "utc": occurred.isoformat()} for role in sorted(roles))
    return {"status": "queried", "records_scanned": len(records),
            "scan_limit_reached": len(records) >= MAX_EVENTS, "matches": matches}


def device_for_drive(drive: str) -> str | None:
    # Windows Code Integrity may record NT device paths while the fixture
    # knows a DOS path. Resolve the exact volume, never accept suffix matches.
    import ctypes
    if len(drive) != 2 or drive[1] != ":":
        return None
    value = ctypes.create_unicode_buffer(4096)
    query = ctypes.windll.kernel32.QueryDosDeviceW
    query.argtypes = (ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_wchar), ctypes.c_uint32)
    query.restype = ctypes.c_uint32
    count = query(drive, value, len(value))
    return value.value if count else None


def read_channel(channel: str, event_ids: dict[int, str], paths: dict[str, str],
                 started: datetime, ended: datetime) -> dict:
    ids = " or ".join(f"EventID={event_id}" for event_id in event_ids)
    utc = lambda dt: dt.isoformat(timespec="microseconds").replace("+00:00", "Z")
    time_range = f"@SystemTime >= '{utc(started)}' and @SystemTime <= '{utc(ended)}'"
    query = f"*[System[({ids}) and TimeCreated[{time_range}]]]"
    try:
        run = subprocess.run(
            ["wevtutil.exe", "qe", channel, "/q:" + query, "/rd:true",
             "/f:xml", "/e:Events", f"/c:{MAX_EVENTS}", "/uni:true"],
            capture_output=True, timeout=4, check=False,
        )
        if run.returncode != 0:
            return {"status": "query-failed", "exit_code": run.returncode}
        data = run.stdout
        # /uni:true normally selects UTF-16. Also handle UTF-8 hosts.
        encoding = ("utf-16" if data.startswith((b"\xff\xfe", b"\xfe\xff"))
                    else "utf-16-le" if b"\0" in data[:16] else "utf-8-sig")
        return parse_events(data.decode(encoding), event_ids, paths, started, ended)
    except subprocess.TimeoutExpired:
        return {"status": "query-timed-out"}
    except OSError:
        return {"status": "query-unavailable"}
    except (ValueError, KeyError, ET.ParseError):
        return {"status": "unparseable-response"}


def self_test() -> None:
    start = instant("2026-12-23T12:00:00Z")
    end = instant("2026-12-23T12:00:09Z")
    paths = aliases(r"C:\fixture\install", "C:", lambda _: r"\Device\HarddiskVolume5")
    def event(path, event_id, field="FileNameBuffer", when="2026-12-23T12:00:03Z"):
        return f"""<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event">
          <System><EventID>{event_id}</EventID><TimeCreated SystemTime="{when}"/></System>
          <EventData><Data Name="{field}">{path}</Data></EventData></Event>"""
    events = [
        event(r"\Device\HarddiskVolume5\fixture\install\Clickless.EXE", 3077),
        event(r"%OSDRIVE%\fixture\install\clickless-settings.exe", 3076, "FilePath"),
        event(r"\Device\HarddiskVolume6\fixture\install\clickless.exe", 3077),
        event(r"C:\fixture\other\clickless.exe", 3077),
        event(r"C:\fixture\install\clickless.exe", 3077, "ProcessNameBuffer"),
        event(r"C:\fixture\install\clickless.exe", 3077, when="2026-12-23T11:59:59Z"),
        event(r"C:\fixture\install\clickless.exe", 9999),
    ]
    report = parse_events("<Events>" + "".join(events) + "</Events>",
                          CHANNELS["Microsoft-Windows-CodeIntegrity/Operational"], paths, start, end)
    assert report["records_scanned"] == 7
    assert [(e["role"], e["kind"]) for e in report["matches"]] == [
        ("clickless.exe", "block"), ("clickless-settings.exe", "audit")]
    assert "fixture" not in json.dumps(report)
    assert parse_events("<Events/>", {}, paths, start, end)["matches"] == []
    assert parse_events("<Events>" + events[0] * MAX_EVENTS + "</Events>",
                        {}, paths, start, end)["scan_limit_reached"]
    print("WinGet policy-evidence fixture: exact path/volume, time and field filtering passed")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--directory")
    parser.add_argument("--started")
    parser.add_argument("--ended")
    parser.add_argument("--output")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if os.name != "nt" or os.environ.get("GITHUB_ACTIONS") != "true":
        parser.error("policy trace requires an isolated Windows CI fixture")
    if not all((args.directory, args.started, args.ended, args.output)):
        parser.error("directory, started, ended and output are required")
    started, ended = instant(args.started), instant(args.ended)
    paths = aliases(args.directory, os.environ.get("SystemDrive", ""), device_for_drive)
    report = {
        "schema": 1, "started_utc": started.isoformat(), "ended_utc": ended.isoformat(),
        "note": "Only matching App Control/AppLocker events; no result does not rule out SmartScreen.",
        "channels": {name: read_channel(name, ids, paths, started, ended)
                     for name, ids in CHANNELS.items()},
    }
    with open(args.output, "w", encoding="utf-8") as output:
        json.dump(report, output, indent=2)
        output.write("\n")


if __name__ == "__main__":
    main()
