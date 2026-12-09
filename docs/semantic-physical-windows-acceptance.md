# Physical Windows semantic acceptance — not executed

Status: BLOCKED pending an owner-operated physical Windows desktop. No hosted synthetic input may substitute for physical activation in the production build. Capture exact SHA, archive SHA256, Windows version, display topology and scaling, keyboard layout, app versions, input permissions and observed outcomes. Use only benign local test targets; no credentials or real consequential controls.

## Setup

Use a fresh profile or VM snapshot for installation, and physical machine for actual keyboard/monitor tests. Verify the unpublished candidate archive checksum, install documented Microsoft prerequisites, use a separate config file, clear developer overrides, launch Settings and set Off/F8/F9/Off with restart. Repeat for Win32 minimal build, WinUI (CLICKLESS_SETTINGS_UI=native on default build) and GPUI (default build without override). Record screenshot of General page, selector and persisted config after reopening; do not expose private config. Verify no live Apply for activation change and failure retains draft. Actual WinGet package manager install/uninstall remains separate and must use an approved local source or published verified release; do not submit or publish here.

## Required observations

| Test | Pass criterion | Result |
|---|---|---|
| Physical F8/F9 activation and alternate key | Only configured key starts mode; Off never starts | NOT RUN |
| Native/Edge/Chrome/Firefox/Electron/Office | Exact independent target point; zero automatic clicks; explicit legacy click only on harmless button | NOT RUN |
| Dense 50 controls 20 trials | 20/20 correct moves, warm p95 <500 ms | NOT RUN |
| Layouts QWERTY/AZERTY/Dvorak/IME | No accidental action, no lost releases, unsupported layouts fail closed | NOT RUN |
| Held/repeated/modifier keys; Escape/unknown | Balanced delivery, no stale movement | NOT RUN |
| Primary + negative-origin monitor, 100/125/150/200% mixed DPI | Exact physical point; overlay labels on correct display; no movement on disconnect/scale change | NOT RUN |
| Occlusion, focus away/back, elevated app, UAC/secure desktop | Reject ambiguous/stale/privileged target; no dispatch | NOT RUN |
| Sleep/resume, lock/unlock, pause, shutdown and restart | No stuck input, overlay or child; recovery with new transaction only | NOT RUN |
| WinUI and GPUI full interaction | Enable, save, reopen, restart, disable and verify on both actual hosts | NOT RUN |
| Clean uninstall (Scoop and WinGet) | Process/worker stopped, shims and app files absent; retain owner config unless explicitly removed | NOT RUN |

Record per-case observed vs expected, pass/fail/blocked, timings, independent cursor and click counters, screenshots/video limited to synthetic desktop, and follow-up issue. Stop immediately on any unintended movement, click, lost keyboard ownership or unsafe permission behavior. Do not certify P0 from a checklist or prior commit. No comparative performance claim without matched hardware and blinded task outcomes.
