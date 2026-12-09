#!/usr/bin/env python3
"""Dated download counters, not unique users. Read-only."""
import datetime
import json
import urllib.error
from pathlib import Path
from prepare_distribution import list_releases, NAMES, stable
from prepare_winget import read_url

def summarize(releases):
    platforms = dict.fromkeys(("windows", "linux", "macos"), 0)
    aux = 0
    by_release = []
    for r in releases:
        if r.get("draft") or not r.get("published_at"):
            continue
        counts = dict.fromkeys(platforms, 0)
        for asset in r.get("assets", []):
            value = asset.get("download_count")
            if type(value) is not int or value < 0:
                raise ValueError("Invalid GitHub download counter")
            if asset["name"] in NAMES:
                key = tuple(platforms)[NAMES.index(asset["name"])]
                counts[key] += value
                platforms[key] += value
            else:
                aux += value
        by_release.append({"tag": r["tag_name"], "stable": bool(stable(r)), "platforms": counts})
    return {"github_release_binary_downloads": sum(platforms.values()),
            "platforms": platforms, "other_asset_downloads": aux, "releases": by_release}

def main():
    data = {"observed_utc": datetime.datetime.now(datetime.timezone.utc).isoformat()}
    data.update(summarize(list_releases()))
    try:
        c = json.loads(read_url("https://crates.io/api/v1/crates/clickless"))["crate"]
        data["crates_io"] = {k: c.get(k) for k in ("downloads", "recent_downloads", "max_version")}
    except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as e:
        data["crates_io"] = None
        data["crates_io_error"] = type(e).__name__
    data["note"] = "Raw downloads include CI, updates, and repeat downloads; not unique installs."
    result = json.dumps(data, indent=2) + "\n"
    Path("clickless-download-metrics.json").write_text(result)
    print(result, end="")

if __name__ == "__main__":
    main()
