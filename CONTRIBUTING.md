# Contributing to Clickless

Clickless controls global input. A small regression can swallow typing, hide the grid, or leave a mouse button held. Tests and native checks belong to each ticket.

## Before editing

1. Read workspace `AGENTS.md`, `HANDOFF.md`, and the active ticket in `plan-baby-steps.md`.
2. Run `git status --short`; preserve unrelated work.
3. Record ticket, assumptions, red check, and next action in `HANDOFF.md`.
4. Keep exactly one live hook instance. Do not stop an owner process without approval.

## Workflow

1. Add one failing behavior test at a public seam.
2. Record the expected failure.
3. Implement the smallest fix.
4. Run the targeted test and required gates.
5. Perform the matching native check below.
6. Update `HANDOFF.md` with commands, exits, evidence, changed files, blockers, and one next action.

Use `code-complete`, `native-open`, and `CI-open` honestly. Missing evidence means the ticket is not done.

## Required gates

```powershell
cargo fmt --all --check
cargo build
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features -- --skip bfs_covers_canonical_states --skip seeded_fuzz_reports_every_failure
```

Run the slow explorer separately when changing input, lifecycle, Settings focus, overlay ordering, config application, or cleanup. Check current test attributes before using `--ignored`:

```powershell
cargo test -p clickless-platform --test win_app_explorer bfs_covers_canonical_states -- --nocapture
cargo test -p clickless-platform --test win_app_explorer seeded_fuzz_reports_every_failure -- --nocapture
```

Run cross-target check and Clippy for `x86_64-unknown-linux-gnu` and `x86_64-apple-darwin` when shared/platform code changes. Cross-compilation is not native verification.

## Native check after each ticket

| Change | Required native check |
|---|---|
| Movement/bindings | Leader hold/release, each changed binding, repeats, Esc, missing release |
| Grid state | Slow/fast 3-key selection, repeated letters, rollover, invalid keys, Backspace/Esc at each level, exact target |
| Grid rendering | Light/dark/busy background, smallest display, 100/150/200% DPI, nested-label visibility |
| Suppression | Type in Notepad before/during/after capture; bound keys do not leak; PrintScreen and Win+Shift+S work |
| Drag/output | Drag ends on Esc, leader release, Pause, Settings open, error, and Quit |
| Settings controls | Mouse/keyboard edit, Tab/Shift+Tab, errors, Apply/Save/Cancel, dirty close, reset, search, restart |
| Settings shell | First open centered; reopen raised and scrolled to top; minimum size; placement; no overlap |
| Accessibility | Narrator names/descriptions, visible focus, high contrast, text scaling, keyboard-only flow |
| Config/save | Valid/malformed/missing file, failed write/rename, old bytes preserved, paused recovery |
| Tray/lifecycle | First/second launch, one tray icon, Pause/Resume, Explorer restart, Quit cleanup |
| GUI/console | Explorer GUI launch has no console; `clicklessctl` output and errors remain readable |
| Practice | Fresh profile, Skip/Finish, Esc, focus loss, Practice again, no system click |
| Platform backend | Run on that OS; compilation alone does not close native status |

## Release acceptance

Build fresh release binaries and use exactly one GUI instance:

```powershell
cargo build --release -p clickless
cargo run --release -p clickless-core --example grid_bench -- --check-budget
```

Verify no GUI console, readable `clicklessctl`, single instance, foreground Settings reopen at top, capture-safe typing, nested grid after 2 letters, Apply/Save/Cancel, failed-save preservation, screenshot chords, and complete Quit cleanup. Record binary paths and screenshots.

A running executable may lock its target directory. Prefer a separate `--target-dir`; do not kill an owner process.

## Boundaries

- Core/config stay free of OS APIs.
- Platform code stays in platform crates.
- Hook callbacks only decide suppression and queue work.
- `Config` is the only settings model and source of defaults.
- Apply/Save are transactional.
- Every error/exit path releases capture and held buttons.
- No control ships without a runtime effect.
- No account, telemetry, browser frontend, or service without an explicit ticket.

## Commits and pull requests

- Do not commit or push without owner approval.
- Conventional Commit subject, at most 50 characters.
- One behavior change per commit.
- Report red/green, gates, native evidence, and unverified platforms.
- Never describe compilation as native support.

## Start here as a new contributor

Browse the [open issues](https://github.com/smresponsibilities/clickless/issues) and check for existing work before proposing a change. Useful small contributions include correcting configuration documentation, adding focused core regression tests, and reporting reproducible platform-specific bugs. If a task references an internal ticket or a workspace file you cannot access, ask the maintainer before starting rather than inventing its requirements.

Fork the repository and work on a branch from `main`. For a bug report, include Clickless version, OS/version, display backend (X11 or Wayland on Linux), display scaling, relevant bindings, expected and actual behavior, and the smallest reproduction. Remove private paths, logs or input content before posting. Test native hooks only on a machine where you can recover control; keep the existing safety and cleanup rules above.

For documentation-only changes, verify the commands and links you edit and state that runtime checks were not applicable. For code changes, follow the gates and native checks above; never mark an untested platform as verified. If a required check is unavailable, state that explicitly.

Keep each PR narrowly scoped. Disclose material AI assistance, review every changed line, and avoid generated filler, speculative fixes, unnecessary rewrites and fabricated evidence. Contributions are under the project's MIT OR Apache-2.0 license terms. Obtain owner approval before committing or pushing changes to the owner's repository; use your own fork for proposed contributions.
