## Release assets

Ticket: tested Windows/Linux/macOS distribution archives and draft-only release workflow.
Red: main CI run 47115096701 failed Clippy (manual_contains). Green/native: pending actual CI and native runs. See docs/release-assets.md for release gates and next action. No tags or public release created.

## v0.1.3 release distribution gate

Red: no public release; historical prepublication source differs from draft rebuild; Debian paths absent from exact main tree despite merged #12. Change: same-run candidate installation and Debian build, draft byte readback, regression fixtures. CI/native results pending; see docs/release-v0.1.3.md. Do not tag or publish before owner/native release approval.

## Semantic navigation / Homerow parity

See [semantic engineering handoff](docs/semantic-engineering-handoff.md) and [semantic parity checkpoint](docs/semantic-parity-checkpoint.md) for the consolidated Homerow parity baseline integrated onto `main`, alongside BOM/CRLF config hardening, redacted TOML parse errors, and single-pass `ElementFromHandleBuildCache` root caching. Keep release gates intact.

## Ticket 028 follow-up: unreadable default profiles

The normal startup path treated any false `Path::exists()` result as first run. A missing profile environment or dangling settings link therefore selected **unpaused** defaults. A broken parent-directory link also made the original `clicklessctl --check-config` exit 0. In a disposable Linux profile the rebuilt old CLI (0cfdcb2b) exited 0; the new CLI exited 1 on the identical link, preserving it.

Daemon startup now uses the same strict optional read as validation and offline GPUI settings. Only a genuinely absent default config gets the normal first-run behavior. Read/parse/location errors produce a paused startup plan or a visible error in the editor/validator. A valid symlink still resolves normally. No change to global input dispatch, WinGet launch, security policy or the release gate.

Locally: `cargo fmt --all --check`; `cargo test --locked -p clickless --no-default-features --lib --test cli --test startup` (5 library, 5 CLI, 3 startup passed). Executed the real CLI against the broken directory link as above. Native GUI and installed-Windows validation are separate and not claimed. Keep this fix stacked until those acceptance checks run; do not replace the in-flight WinGet evidence for #22.
