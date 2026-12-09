# Stacked semantic integration audit — 2026-12-09

Status: inspection only; no merge, rebase, release or promotion. Candidate certification remains open.

## Exact refs inspected

- Main: `047bfdcbdcbbda3d131dc4a7e60b65f989c99527`.
- Candidate: `855471d9e7a99dbd2e683b81069720b0bb998db0`.
- Common ancestor: `d2fd336b9baea21c531ba0f03f410b6587a8c9cd`.
- Candidate 90 unique commits; main 43 unique commits. Counts are for inspected refs.
- Draft PR #14 target: `cfe5ec3e207fdd963eb58d82a64fd1c2e20639f3`; parent #10 remains separate.

## Three-way overlap inventory

| Path | Resolution requirement |
|---|---|
| .github/workflows/ci.yml | Compose main's callable release CI, locked commands, artifact naming, security audit, native desktop/package checks and semantic staged preflights. Preserve active semantic certification without changing ordinary main PR policy. |
| README.md | Preserve main's runtime prerequisites, website links and distribution instructions; document opt-in semantic feature separately. |
| crates/clickless-cli/src/lib.rs | Retain main's Linux tray failure fallback alongside candidate Windows guard and worker entry. |
| crates/clickless-cli/src/ui/mod.rs | Preserve main's startup-registration detection (`registered.contains(&path)`) alongside candidate semantic control, restart and save changes. |
| scripts/audit_windows_package.py | Both branches byte-identical (blob 804fda884293578be8e6c8e3fc2c990a90d24987). |
| scripts/serve_prepublication.py | Both byte-identical (blob 9a762dbe1de6e3195f0320db8feb76a70b11f8ef). |
| scripts/test_audit_windows_package.py | Both byte-identical (blob 332da280e4a93e99088cd919eb3fb990403ab584). |

These are shared changed paths, not a computed Git conflict list. No actual merge has been run.

Main-only changed files include Cargo.lock (candidate equals ancestor; main contains newer dependency pins including rustls and tokio), Linux input backend, publish script, release, distribution/prepublication and WinGet workflows, dependency and desktop audit scripts, AGENTS.md, HANDOFF.md and distribution docs. Preserve them all. Do not downgrade main's lockfile. Candidate matrix commands now require --locked like main.

## Integration acceptance

1. Refresh actual heads and current CI; do not merge pending candidate into #14.
2. Use a separate reconciliation branch once authorized. Compose parent/child changes, inspect actual conflicts. Keep three crates and fixture exclusion.
3. Preserve main-only security, ABI, dependency audit, Linux/macOS native launch, callable release artifacts and package-manager gates. Keep semantic candidate separate from stable artifacts.
4. Repeat exact-head full CI and physical Windows acceptance. Preserve main's distribution tracker; no duplicate external submissions or publishing.
5. Owner review. Until then: native-open/CI-open.

Earlier candidate ed10519 run 48303565841 passed all four preflight jobs and Windows Build/Clippy; matrix was still running at inspection. No pass is inferred for newer changes.
