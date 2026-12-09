## Release assets

Ticket: tested Windows/Linux/macOS distribution archives and draft-only release workflow.
Red: main CI run 47115096701 failed Clippy (manual_contains). Green/native: pending actual CI and native runs. See docs/release-assets.md for release gates and next action. No tags or public release created.

## v0.1.3 release distribution gate

Red: no public release; historical prepublication source differs from draft rebuild; Debian paths absent from exact main tree despite merged #12. Change: same-run candidate installation and Debian build, draft byte readback, regression fixtures. CI/native results pending; see docs/release-v0.1.3.md. Do not tag or publish before owner/native release approval.
