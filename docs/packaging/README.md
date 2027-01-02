# Offline package and signing checks

The existing generators still own the WinGet, Scoop, and Homebrew formats. This gate checks that each generated manifest is exactly what those renderers produce for the **actual local archive bytes**. It is read-only and does not fetch packages, install them, sign anything, or publish.

Run the built-in synthetic checks (fake package bytes and checksums, never publication evidence):

```sh
python scripts/validate_packaging_manifests.py --self-test
```

For release preparation, obtain the three tested archives and `SHA256SUMS.txt` from the approved build, the candidate bundle produced by `prepare_distribution.py`, and the directory of three WinGet manifests produced by `prepare_winget.py`. Use the verified release version and date:

```sh
python scripts/validate_packaging_manifests.py \
  --archives ./verified-archives \
  --distribution ./distribution-out \
  --winget ./winget-manifests \
  --version 1.0.0 --release-date YYYY-MM-DD
```

This byte-level check is **in addition to**, not a substitute for, the upstream WinGet and Scoop schema checks already in their respective preflight workflows, Ruby syntax checks in distribution CI, and native install/uninstall receipts. It intentionally checks generated candidates instead of the old disabled templates under `packaging/homebrew-tap/`. The manifest format, artifact names, and version/date must match the current generators. Do not manually fix up a mismatch or reuse an unsigned digest for a signed archive; regenerate against the approved files and rerun the native checks.

For a future Windows signing integration, start with the [draft policy](../../CODE_SIGNING.md), [application checklist](SIGNPATH_APPLICATION.md), and [inactive workflow sketch](signpath-release-snippet.yml).
