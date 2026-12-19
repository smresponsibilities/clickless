# Clickless semantic engineering handoff — 2026-12-10

## Ownership and exact baseline

Repository: https://github.com/smresponsibilities/clickless
Active draft: https://github.com/smresponsibilities/clickless/pull/22
Branch: feat/semantic-homerow-parity
Code HEAD at handoff: 28edd013d856a1f924960432c2a818d43a2e12f9
Base: feat/semantic-p0-resource-stress at eeb427f5d8dbf9fb45492414103f283866e59020.
Historical target PR #14: feat/semantic-windows-mvp; parent PR #10: feat/semantic-element-hints. Fetch current refs before work. The prior handoff HEAD 17a41611d752c9c3ae5bb129742c3ecea8e06dea is historical: intervening agents integrated the upstream branch stack and main, repaired CI concurrency, added failure classification and a bounded transient root-resolution retry. Preserve their changes. No merge of PR #22 or release is authorized.

## Current evidence — do not use stale green claims

- Latest code-head run [48398995453](https://github.com/smresponsibilities/clickless/actions/runs/48398995453) queued at inspection. Root retry ba20953050d1c5beb5a0d0982eb48ad8e8be8e1f is included; efficacy unverified.
- Last completed parity run [48392322684](https://github.com/smresponsibilities/clickless/actions/runs/48392322684) at dca954158: fmt/core/fixture, native compile, phase/lifecycle/settings tests, fixture build and independent search-to-click passed. Baseline move-only interaction failed with "Semantic discovery deadline expired" / "Timed out: visible actual a badge". WPF scroll test failed at semantic_worker.rs:366 with "Cannot resolve foreground accessibility root". Hung-provider, Edge, production staging and matrix were skipped. Investigate both baseline and WPF failures, not only the earlier Edge error. [Native job 148619674627](https://github.com/smresponsibilities/clickless/actions/runs/48392322684/job/148619674627).
- Historical run [48334711316](https://github.com/smresponsibilities/clickless/actions/runs/48334711316) at 17a4161: all cheap preflights, Windows compile, 14 semantic runtime tests, three lifecycle tests, two Settings geometry regressions, original move-only interaction, search-to-click, WPF nested region and hung-provider recovery passed. Edge discovery failed "Worker rejected request (unknown provider failure)" despite worker-prepared marker. This motivated allowlisted failure classification (23cfe9c) and subsequent root retry; not proof of a fix.
- [Historical native artifact 16302046028](https://github.com/smresponsibilities/clickless/actions/runs/48334711316/artifacts/16302046028) contains 35 files. Download and inspect actual counter reports, screenshots and failure logs. Historical p95 activation 418.018 ms, selection 40.742 ms, hook p99 18.6 us across 1024 events (144 captured, 880 passed); 20/20 dense trials, 100/100 resource cycles, zero unintended baseline clicks, hung-provider timeout 499 ms. WPF offsets [0,0,0] -> [16,0,0]. These measure older exact SHA, not current performance or feature parity.
- The previous standalone P0 rustfmt failure on f4c988b was addressed in later branch history (3e57a09), not an outstanding instruction to patch an old SHA. Verify current exact-head gates.

## Work delivered

P0: opt-in Off/F8/F9, bounded authenticated Job Object worker and COM apartment, physical DPI and monitor handling, foreground/process identity, deterministic prefix-free labels, native overlay, generation and visible-badge checks, strict provider point and occlusion verification, balanced key ownership, interruption and recovery, warm worker, passive failure status. Existing grid/free behavior preserved. Native settings: shared restart-only selectors, lifecycle/save guard and stale baseline protection, final Off reopen, viewport clipping/scroll restoration, PNG evidence. Packaging: exact source/version/hash/PE member identity, native process file identity, independent WinUI/GPUI, Scoop and WinGet acceptance gates. See [execution history](semantic-windows-mvp-execution.md), [roadmap](semantic-hints-roadmap.md), [integration audit](semantic-integration-audit-20261209.md), [physical checklist](semantic-physical-windows-acceptance.md). Hosted fixture success is not full physical or installer acceptance.

Parity commits before intervening integration: ea1c06a (bounded search and aliases), e905203 (armed click), b3718af (worker search), 25fab50 (scroll discovery/dispatch), 53616a2 (post-hover verify and modal tests), adfb98a (fmt), ac52bbb (native search-to-click oracle/scroll scope), a0a4ffd (independent gates/readiness/WPF), bfbf768 (page/end and idle scope), 57bb66f (idle regression/fmt), 17a4161 (fmt). Later agent commits include 23cfe9c (allowlist failure reasons), d794ae0 (CI concurrency), ba20953 (root retry), and upstream merge commits. Use git log and diff against the *current* base for complete inventory, rather than treating all incoming upstream release changes as parity changes.

## Feature contracts and open acceptance

### #16 Direct click

Enter toggles explicitly displayed click mode; new activation defaults move-only. Label must be visible. Hide overlay, PrepareClick retains verified generation, move to exact provider point, Verify consumes after hover, recheck cursor and native scope, reject held buttons/modifiers, issue a single SendInput left-down/up pair. Partial down-only delivery attempts release only, reports uncertainty and never retries. No inferred center or Invoke fallback. Initial native two-button test observed precisely one target click/down/up, zero unrelated clicks and no action while filtering. Remaining: hover relocation/removal, cancellation during both phases, pointer movement races, partial injection, multiple app types and physical testing. The final OS TOCTOU cannot be eliminated entirely. Extended explicit right/middle/double actions and settings UX not implemented.

### #17 Accessible-name search

F7 enters explicit 24-character ASCII letter/digit/space query; Backspace edits, Enter submits, Esc cancels. UIA names read only for eligible actionable roles with explicitly false password status, live identity/role/enabled/visibility checks; names remain transient in worker and response returns IDs only. Default geometry discovery is text-free. Exact/prefix/word-prefix/substring ranker, Unicode lowercase ranking, immutable label filtering and unknown/duplicate ID rejection. Query refreshes active generation idle only; never revives stale scope, hard 20s cap. Native filter/click scenario passed again at dca954158. Remaining: proper layout-aware native text control with Unicode/IME/TSF, live cancellable search, cursor/selection editing, result presentation/no-results, app exclusions and privacy audit, large app/browser tests. No global text interception or clipboard scraping.

### #18 Semantic scroll

F6 distinct ScrollPattern generation, arrows small directions, PageUp/PageDown large steps, Home/End vertical endpoints (horizontal NoScroll sentinel -1.0), label selects exact region. Scroll token cannot authorize pointer movement/click. Check generation, foreground/process identity, cached/live role, runtime ID, enabled/visible, bounds, monitors, occlusion, HWND/ancestor hit, supported axis, valid non-exhausted percent, held inputs, bounded deadline. One provider operation; no retry/wheel fallback. Read-only fixture override cannot scroll. WPF worker test historically proved inner only moved, latest failed at root resolution. End-to-end hook/overlay/scroll UI test still missing, as are horizontal/page/endpoint native offsets, half-page and continuous scrolling. Worker scroll action authority deserves independent security/cancellation review; a dispatched provider RPC cannot reliably be undone.

### #19–21

#19 persistent labels: core allocator only; scope aliases by stable unique app identity, validate prefix collisions/capacity, local atomic config, migration, editor and restart tests; never persist raw RuntimeId/coordinates or protected text.
#21 macOS AX: not implemented; foreground only, permission/revocation, bounded AX messaging and supervisor, Quartz coordinates, mixed scale, native event tap/overlay, move-only first, AppKit/Safari on Intel/ARM.
#20 vision: not implemented; default off, local capture/inference, permission and protected exclusion, no retention/network, explicit provenance and fresh verification; OCR does not establish actionable controls. Move-only first.
Tickets https://github.com/smresponsibilities/clickless/issues/16 through /21. Keep open until full native acceptance, not just authored tests.

## Audit inventory

Current parity diff includes:
- crates/clickless-core/src/backend/mod.rs
- crates/clickless-core/src/hints.rs and hints/{aliases,lifecycle,presentation,scroll,search,wire}.rs
- crates/clickless-platform/Cargo.toml; src/output_enigo.rs; src/windows/{hint_probe,semantic_runtime}.rs; src/windows/hint_probe/transport.rs and transport/failure.rs
- crates/clickless-cli/tests/semantic_worker.rs; tests/fixtures/{semantic-desktop,semantic-fixture-host,semantic-interaction}.ps1
- docs/semantic-element-hints.md, docs/semantic-homerow-parity.md
Inherited CI and P0 gates also require audit: .github/workflows/ci.yml, semantic-edge-interaction.ps1, production/archive/settings/Scoop/WinGet fixtures. Protocol extensions Search=8, DiscoverScroll=9, Scroll=10, PrepareClick=11. Review old-peer/version handling, replay/phase/direction, cancellation and provider action isolation. Retain all security and performance gates; no general continue-on-error or timeout inflation.

## Priority roadmap and requests for help

1. Windows/UIA specialist: inspect latest code-head run and transient root retry; reproduce baseline deadline and WPF root failure, then Edge. Collect bounded allowlisted reason and stage/timing evidence; keep 500ms warm goal and no inferred-center output.
2. Native input/security reviewer: independent double verification, SendInput partial delivery, mode/key ownership, worker authentication, scroll dispatch/cancel race, replay/late replies. Preserve no unintended output and balanced releases.
3. QA: complete physical mixed DPI/multi-monitor/negative origin, browser/Electron/native apps; add actual hook-to-scroll and endpoint/cancel/overlap tests. Measure click/search/scroll separately, not from move-only benchmark.
4. Text-entry specialist: native Unicode/IME/TSF search and cancellation rather than guessing virtual-key characters; design accessibility and privacy controls.
5. Product/UX: visible mode, query and no-results feedback, help, configurable shortcuts, appearance and grid/free transitions.
6. Release engineer: actual nonfixture production launch, default WinUI/GPUI UIA, release ZIP, Scoop and WinGet, locked full Windows/Linux/macOS matrix. Physical acceptance remains separate.
7. After first three tickets: persistent aliases, macOS provider, then optional local vision. Need actual Mac for hands-on Homerow task comparison.

Read AGENTS.md, CONTRIBUTING.md and [parity program](semantic-homerow-parity.md). Research references: https://homerow.app/changelog ; https://github.com/nchudleigh/homerow ; https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput ; https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-propertiesforclients ; https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingscroll ; https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationscrollpattern-setscrollpercent ; https://developer.apple.com/documentation/applicationservices/axuielement_h ; https://developer.apple.com/documentation/vision/vnrecognizetextrequest.

Commands: cargo fmt --all -- --check; cargo test -p clickless-core --locked; cargo check -p clickless --locked --no-default-features --features semantic-hints,test-fixture-target --all-targets; cargo test -p clickless-platform --locked --no-default-features --features semantic-hints,test-fixture-target --lib semantic_runtime::tests. Dedicated isolated Windows desktop: cargo test -p clickless --locked --no-default-features --features semantic-hints,test-fixture-target --test semantic_worker native_nested_scroll_changes_only_selected_region -- --exact --ignored --show-output. Inspect actual logs and artifacts. Do not claim local tests were executed where no native environment exists. Continue independent work without idly waiting, but avoid superseding costly runs for speculative edits. Report exact SHA, evidence, unresolved blockers and help required. No merge/release without owner approval.

## Updated verification and deeper execution plan — 2026-12-10

Code HEAD 28edd013 run [48398995453](https://github.com/smresponsibilities/clickless/actions/runs/48398995453): fmt/RustSec/core/fixture/native job passed; actual baseline and Edge passed, Ubuntu and Intel Mac passed; Windows Build passed but Clippy failed (transport.rs:379 chunks_exact_to_as_chunks); Apple Silicon running at inspection. **The merge removed dedicated parity and semantic release gates**; latest native pass does not include search-to-click, WPF isolation, hung provider, settings phase/geometry or production staging. Restore missing CI steps while preserving inherited main distribution/security checks. Historical first-three results remain historical. See [execution playbook](semantic-execution-playbook.md), [acceptance matrix](semantic-acceptance-matrix.md) (165 planned cases), and [research register](semantic-research-register.md) (38 sources). Documentation-only; no fix or test execution claimed.
