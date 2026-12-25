# Semantic engineering execution playbook — v2 (2026-12-10)

Companion: [handoff](semantic-engineering-handoff.md), [acceptance matrix](semantic-acceptance-matrix.md), [research register](semantic-research-register.md). This is an actionable plan, not executed tests. Owners below are roles, not assigned individuals. Keep PR #22 draft, no releases, no merge/force push without owner approval.

## 0. Start every session with reproducible evidence

1. Fetch refs and PR status; compare current parity HEAD and current base; review intervening merges and changed workflow. Inspect AGENTS.md, CONTRIBUTING.md, locked Cargo metadata, features and MSRV. Do not reset newer work.
2. Record exact source SHA, runner OS/build, toolchain, app version, workflow run/job, fixture version, permissions, monitor geometry/scale and feature flags. Redownload logs/artifacts for any failure, verify checksums and distinguish skip/cancel from pass.
3. Establish a stable code baseline and branch ownership. Use one focused commit per coherent change; compare parent and changed paths, CAS update. Preserve native gates and use docs-only skip-ci when appropriate. GitHub concurrency may cancel pending runs even without cancelling active runs (R36).
4. Record evidence state per matrix ID: NOT RUN / PASS / FAIL / BLOCKED / NOT APPLICABLE with justification; PASS requires exact executable evidence. A unit pass cannot certify a native journey.
5. Stop release on any wrong target, privacy exposure, unbalanced input, unchecked worker action, skipped required gate or failed required CI. Continue unrelated implementation without hiding errors.

## 1. Confirmed latest blockers and integration restoration (P0, Windows lead + CI owner)

At code HEAD 28edd013d856a1f924960432c2a818d43a2e12f9, run 48398995453: fmt, blocking RustSec audit, core, Windows fixture and native runtime job passed. Actual native baseline and Edge passed; Ubuntu and Intel macOS matrix passed. Apple Silicon matrix was running when inspected. Windows Build passed then Clippy failed job 148648156995 (transport.rs:379, chunks_exact_to_as_chunks under -D warnings); desktop artifact upload also failed because upstream build/test gate prevented artifact creation. Remaining Windows steps skipped. Historical search-to-click and WPF results must not be attributed to this run.

**Critical CI regression from upstream merge:** compare .github/workflows/ci.yml at 17a4161 against 28edd013. Latest native job runs only compile, baseline hook, Edge, artifact retention and nonfixture auth. Dedicated semantic phase/lifecycle and geometry regressions, parity search/click, WPF nested scroll, hung-provider recovery and production staging are absent. Core settings regression and semantic-specific release ZIP, WinUI/GPUI UIA, release PE audit, Scoop/WinGet acceptance and their evidence retention were removed from their earlier positions. Inherited generic platform archive/PE/desktop checks are valuable but not equivalent. Reconcile both sets, not revert entire main merge.

Tasks:
- A01: reproduce exact Clippy lint with locked all-feature/all-target command. Check MSRV against Rust slice as_chunks stabilization; choose typed 8-byte chunk decoding with explicit remainder rejection, preserve nonzero/unique/max count checks. Test zero/one/max, tail bytes and duplicates. No lint allow or weakening -D warnings.
- A02: reconstruct gate inventory from earlier workflow and current workflow, restore all missing semantic gates with unique IDs/step names. Preserve current RustSec, Linux/macOS native packaging, desktop evidence, release/distribution and locked commands. Validate YAML using parser and actionlint where available; inspect job DAG. No duplicate concurrency block.
- A03: run independent native baseline, parity click/search, WPF scroll, hung-provider, Edge and nonfixture staging on owned desktop sequentially with prerequisites and bounded timeout. Failed independent gate must not suppress another, but job must fail if any mandatory gate fails. Artifact collection on failure should retain partial evidence without fabricating missing files or masking original cause.
- A04: restore semantic-enabled release archive, WinUI/GPUI UIA and local installer acceptance (not a publish). Run separate PE audit and package prereqs; both package managers independently. Verify no production fixture exception.
- A05: update concurrency exemptions for resource and parity branches after reviewing existing behavior; do not cancel active useful runs. Check exact PR head and merge result; no release/tag.
- A06: add machine-readable required-gate manifest or CI test comparing actual step IDs, conditions and results against policy; a missing/skipped gate fails certification. Require retained per-gate artifact links and exact source SHA. Run workflow static test with deleted/renamed/skipped parity step to prove guard.
- A07: close only after exact-head full matrix, all semantic acceptance, security and package gates execute; ensure nonfixture packaged binary identity and no release side effect. Update tickets with actual log links.

## 2. Native discovery investigation (P0, UIA specialist)

Past failures: 17a4161 Edge unknown reason; dca954158 baseline deadline and WPF root failure. 28edd013 includes allowlist and root retry; baseline/Edge pass on current run, WPF not executed. Don't declare root cause solved. Source currently performs BuildUpdatedCache even after ElementFromHandleBuildCache succeeds; this is a measurable redundant-RPC candidate, not established cause. Inspect provider cooperative BUDGET (5s) versus supervisor 500ms; preserve cumulative action budget. R03–R08.

- B01 instrument finite stage enum, HRESULT classification, attempt count and monotonic elapsed time for auth/COM, root combined/fallback/cache, child batches, point fetch, snapshot encode, IPC reply, overlay show. No provider strings, names, queries, values, arbitrary windows or raw screenshots in production diagnostics.
- B02 compare root variants using WinForms/WPF/Edge at 1/10/50/100/300/729 candidates. Check whether successful combined result already has requested cache. Avoid second cache when proven complete. Validate same window/revision before and after each call.
- B03 classify UIA_E_ELEMENTNOTAVAILABLE, timeout, unsupported, access denied and unknown. Permit at most bounded same-root read-only retries for explicitly transient failures with remaining time; no retries of side effects. Stop immediately on scope change or security failure. Test forced root transient/sustained failure and no alternate window.
- B04 separate fixture readiness (foreground ownership, independent accessible target, worker ready) from timed warm activation. Record cold startup as separate metric. Avoid fixed sleeps masquerading as readiness. Confirm exact child/synthetic host belongs to runner.
- B05 profile cache traversal and live RPC count, cap nodes/depth/fanout/points, validate geometry and safe integer conversions. Return explicit truncation, never include inaccessible targets. No background scans, no implicit realization of virtualized content.
- B06 verify stale focus, HWND reuse, same-process tab changes, display events, accessibility revision and occlusion. Guard at reply/presentation/output. Retain worker process and hook isolation.
- B07 run 20 fresh cold and warm fixture trials per provider, then independent 100-cycle stress on one known runner and physical Windows; record errors/timeouts as failures rather than discard them. Document results before optimization.

## 3. Direct click #16 (P1, Windows input engineer + security reviewer)

Current Enter arm/toggle and one left click have historical native evidence. R10–R14, R37. State machine proposal: Idle -> Discover -> PresentedMove -> PresentedClick -> HideAcknowledged -> PrepareVerified -> PointerPositioned -> FinalVerified -> Dispatching -> Done; any pre-dispatch invalidation -> Cancelled, any ambiguous delivery -> Uncertain and stop. Query/scroll modes cannot reuse click authority.

- C01 audit token binding (worker epoch, generation, window, candidate, request/phase and absolute deadline), PrepareClick at most once, final Verify consumes. No action from forged reply, hidden badge, expired phase or inferred point.
- C02 independently validate native pointer coordinate, occlusion, integrity and held inputs immediately before SendInput. Distinguish observed insertion count from actual fixture event. Bound move/verify under original deadline; if hover changes target, no click. Already-issued verified move may remain; do not silently move again to compensate.
- C03 introduce injection adapter for deterministic 0/1/2 inserted-event tests; partial down attempts release only, no repeat. Report release unconfirmed if failed. Test button physically held, modifier, duplicate down, injected event, focus switch and pointer race. Use actual native fixture counters for end-to-end.
- C04 expand WinForms/WPF/Edge/Electron fixture to remove/relocate/cover target on hover and during preparation, fail hide, change foreground/display, cancel before second Verify, simulate stale/mismatched receipt. Assertions independently record exact event count and coordinate.
- C05 only after left-click certification, design separately armed right/middle/double policies, precise counters and documented timing. Do not confuse double click with retry. Evaluate shortcuts versus legacy grid/free keys. Explicit action indication and Esc always.
- C06 measure p50/p95/p99 for click preparation, move, post-hover verification and dispatch; preserve baseline discovery/hook goals. No claim that click succeeds merely because SendInput inserted events.
- C07 help/Settings: document mode entry, action arm, fallback and unsupported elevation; default remains move-only. Obtain owner review for new bindings.

## 4. Search #17 (P1, Windows text input + privacy specialist)

Current native F7 ASCII query, Enter submit, IDs-only filter. R09, R19–R24. Key design issue: a focusable native editor changes foreground; do not exempt arbitrary focus changes just to support IME.

- S01 prototype owned native edit control with composition and caret; choose host after measuring IME, accessibility, screen-reader and DPI behavior. Distinguish physical hotkey ownership from text composition; do not decode dead keys in low-level hook or intercept general typing.
- S02 explicit query transition: capture original target identity without authorizing action, disarm output and retire/invalidate original snapshot on foreground change. Allow only the exact owned query window while editing; no action while focused there. After submit/cancel, close it, restore only original permitted window if OS grants focus, verify actual focus; otherwise abort. Obtain fresh generation before displaying/selecting results. Do not reuse stale labels across generations; make change visible.
- S03 define committed text vs composing text; native IME candidates, Esc composition cancel before session cancel, Enter commit vs submit, grapheme-safe deletion/selection, Shift/AltGr/layout change. Bound raw and normalized UTF-8 bytes, graphemes and result count. Use synthetic international names (Latin accents, Devanagari, Japanese, Arabic/RTL, emoji); no user text in logs.
- S04 choose documented canonical normalization and case-fold policy; no compatibility folding that conflates distinct identities without explicit review. Test composed/decomposed, case expansions, locale-specific letters, whitespace, punctuation and bidi display. Prefer verified Unicode library and check license/MSRV.
- S05 implement eligible-role/property gate before retrieving names; unknown password status deny; exclude documents, editable and sensitive roles. Design app exclusion list and protected contexts. Review buffers and crash diagnostics; no accessible text/query persistence or raw telemetry.
- S06 add request sequence within generation, bounded latest-only queue/debounce, one in-flight provider request, deadline, cancellation and stale reply rejection. Start with 150ms proposed debounce; measure before adopting. No background search when mode closes. No automatic action on single match.
- S07 define ranking presentation, exact/prefix/token/substring tie-breakers; keep labels stable inside one snapshot, filter out IDs, never silently reassign a typed label. Display count, no-match, loading and partial indicators; no-result restores normal typing.
- S08 benchmark query response, filtering and cancellation with synthetic names at all capacities; audit accessibility and focus return. Native search-to-click test must verify expected target, unselected target and unchanged cursor during entry.

## 5. Scroll #18 (P1, provider and interaction engineer)

Current one-shot UIA ScrollPattern; historical WPF inner +16 only, latest previous run root failed and newest gate absent. R15–R18.

- D01 restore independent WPF test. Verify owned root, three actual offsets and selected bounds by independent fixture. Do not replace root failure with fixture-scoped action bypass. Extend independent oracle to horizontal, small up/down, large steps and endpoint. Compare actual offset direction and unchanged sibling/outer/other axis; don't assert exact pixel delta for generic providers.
- D02 native keyboard oracle: actual F6, visible region badge, arrow/pgup/end, label, overlay hide, action receipt, unchanged cursor and click count, selected offset changes. Use nested + overlapping regions and Edge split panes. Test no direction, unsupported/exhausted axis, Esc, focus/layout change, held input.
- D03 introduce explicit selected-region mode for continuous scrolling; session binds unique native region identity and target window. Every user command gets fresh validation and one single-use permit; no automatic repeating on held key without separately specified rate policy. One command in flight, bounded queue (suggest latest one), cancel/drain on invalidation, no action after cancel before dispatch. Do not keep stale token across UI change.
- D04 compare two-phase prepare/commit permit with current worker-side action. Security owner reviews cancellation before RPC dispatch, absolute monotonic deadline, authenticated sequence, capability separation, consume-once and no replay. After RPC starts outcome may be uncertain; no automatic retry; read-only post-observation where safe and scope unchanged.
- D05 half-page design: derive percentage step from provider ViewSize only if finite and valid (view fraction v of full content implies half-page scroll-range fraction 0.5*v/(1-v)); clamp within valid percent, reject v=1/no axis or unsupported. Large provider step is not guaranteed exact page. Test near boundaries, NaN, changing view size; separate semantics if providers behave differently.
- D06 implement scroll region cycle with visible selection, region names optional only with privacy gate, direction hints and explicit exit. Keep scroll/click/search mutually exclusive. Refresh geometry after each scroll; avoid automatically moving the pointer.
- D07 virtualized controls: do not implicitly realize or expand hidden items. Validate current visible region; provider may return errors; passive status restores normal input. Add browser, native list, nested panes, resize/reflow and app coverage.
- D08 benchmark selected-region activation and action latency, cancellation response, 100 repeated explicit operations and worker resources; no unrelated movement/click/scroll.

## 6. Persistent editable labels #19 (P2, configuration engineer)

Core allocator exists, persistence not integrated. R25–R26, R38.
- L01 design versioned schema with app identity, optional trusted stable window context/ancestor path, role and nonempty scoped AutomationId/AX identifier; user-defined label only. Do not persist RuntimeId, pointer geometry, sensitive names or URL/query data. Treat identifier as potentially sensitive; reject protected/unknown cases.
- L02 require unique live match during explicit edit; verify app identity and scope. Duplicate/sibling collision, missing ID, changed version/context, unknown app or conflicting labels => unresolved, never guessed.
- L03 integrate prefix-free allocator, deterministic ordering and reserved capacity. Preserve no-alias baseline efficiency; handle short label reducing tree capacity, duplicate alias, invalid characters and overflow explicitly.
- L04 add bounded edit/reset/export/import and conflict review. Atomic write under same config guard, stale-baseline refusal, schema migration/rollback, no default activation changes. Explicit per-app disable and removal.
- L05 test restarts, reordered controls, app upgrade, localization, duplicated IDs, alias edit while session active, corrupted schema, migration and capacity 729. Resolve fresh native identity for any action; never output solely from persisted identity.

## 7. macOS AX #21 (P2, macOS specialist)

R27–R31. Keep provider architecture separate from Windows-specific transport and semantics.
- M01 inspect existing macOS event tap, overlay, display and permission code and actual deployment target. Prototype AX trust prompt on explicit request, revocation and secure input handling; no elevation.
- M02 choose helper process versus dedicated worker based on signing/TCC identity and actual containment evidence. AXUIElementCreateApplication for foreground PID/window only, bounded AX reads, batch attributes with individual errors and timeout. Retain immutable opaque references only within generation.
- M03 convert AX top-left logical coordinates and backing scale to existing macOS display model; verify against independent AppKit window positions and native hit test. Test negative origin, non-primary Retina, scale changes and spaces.
- M04 gate role/enabled/visibility/secure fields, no text read on default discovery. Fresh identity, focus/window/display, occlusion where available and permission before move. Do not implement AXPress as fallback to physical click.
- M05 integrate event tap ownership, disabled-by-timeout recovery, overlay non-activation and cancellation. No blocking callback, restore captured key releases, no unauthorized synthetic activation.
- M06 AppKit fixture: button, protected field, nested scroll, menu, popup, destroyed target, hung provider, overlay failure. Safari and Electron realistic apps. Intel/ARM build, native window server fixture and actual physical acceptance separately. Explicit click/search/scroll only after move-only gate.
- M07 run matched physical task comparisons with Homerow under comparable conditions; document unsupported features instead of using Windows-vs-Mac numbers as speed ranking.

## 8. Optional local vision #20 (P3, ML/privacy engineer)

R32–R34. Default off; separate consent from Accessibility permission.
- V01 define capture contract: user-selected foreground window, exact window identity and frame timestamp, visible OS indicators, deny protected/secure/unknown content or unavailable capture, stop immediately on revoke/focus change. No bypass of OS restrictions; do not capture unrelated desktop.
- V02 compare OS OCR and a small licensed local control detector on held-out synthetic/consented application screenshots. Split by application/version/theme rather than adjacent frames; record model/weights/license/source checksum, CPU/GPU/RSS/size. OCR text != actionable control.
- V03 label provenance explicitly (AX/UIA vs visual), dedup overlap, calibrated precision/recall and abstention; no fabricated native clickable point. Geometry/mapping checked with DPI, occlusion, current frame and generation. Visual-only targets move-only until independent action validation exists.
- V04 local process/worker, bounded frame rate/size, one inference in flight, cancellation and deadline, memory cleared/released where feasible, no screen/text persistence, network or diagnostics leakage. Test offline with network disabled; feature off has no capture/model startup.
- V05 evaluate false positives, dark/light, contrast, icons, locale, tiny/overlap, disabled controls, password apps, occluded/stale/permission revoked. Record false positive rate and coverage separately; reject any unintended action. Define resource budgets from measured baseline rather than invented claims.
- V06 UI: explicit opt-in, indication, provenance badges and manual fallback. Review model licensing/security and package size; no release until owner privacy and physical review.

## 9. UI/UX, competitive protocol and release closure (cross-cutting)

- U01 compare Homerow task flows (R01/R02): labels-only, search + selection, click variants, scroll area cycling, continuous direction, editable labels, shortcuts, appearance and vision. Keep feature status per platform, note distinct workflows; no direct score without actual equivalent tests.
- U02 design non-obstructive overlay with mode/partial/truncated/no-result, legible labels in light/dark/high contrast, font/size/contrast, collision cases, DPI and screen-reader behavior. Capture actual composited pixels and no focus steal except deliberate owned search surface. Test 1..729 targets.
- U03 integrate Settings/help across native/GPUI/WinUI, restart semantics, errors, shortcuts conflict with grid/free, app exclusions, reset/defaults and persisted values. Avoid changing approved unrelated visuals.
- U04 independently reproduce equivalent tasks in Homerow and Clickless on same Mac after AX implementation. Use counterbalanced order, matched app/build/layout/permissions, at least 20 trials per task, time/keys/errors/abstentions/failure rate and cold/warm separation. No marketing parity based on docs or cherry-picked median.
- U05 release checklist: exact locked binaries, archive checksum/member inventory and PE deps, default-host settings, install/launch/uninstall in isolated paths, no fixture injection, UI evidence, Linux/macOS native packaging, security audit, physical acceptance, owner approval. Never use successful unrelated platform packaging as semantic evidence.
- U06 document all limitations, screenshots and measured values; update issues #16–21 with links and status. Separate proposal, implemented, unit-tested, native-tested, physical-tested, shipped. Do not close tickets early.

## 10. Evidence contract and scoring

Use the [matrix](semantic-acceptance-matrix.md) case IDs. Each record should include schema_version, case_id, source_sha, run_id/job_id, OS/build, architecture, app/version, feature/config, fixture seed, display scale/layout, permissions, stage, expected, observed, result, duration_ms, bounded reason, artifact path/checksum. Synthetic test data only. Missing fields or mismatched SHA => invalid evidence. Retain positive and negative results, not just screenshots. Score by mandatory pass counts per track, not a synthetic overall 100/100. A critical failure blocks its track; blocked/skipped remain denominator and never count as passed.

Existing P0 targets: 50-control warm activation p95 <500ms; hook own p99 <1ms; 20/20 dense trials; zero unintended clicks/moves and balanced key ownership; bounded cleanup. Measure distinct p50/p95/p99/max for discovery, overlay, selection, search, click, scroll. Record all samples and timeouts. 100 cycles for stress and handle/thread/RSS/worker count, compare off vs on; use repeated-run evidence, not a single sample to claim no leaks. Physical mixed-DPI and native permission cases cannot be replaced by hosted compile.

Review deliverables: independent red/green regression, exact diff and reason, commands/logs/artifacts, audit of privacy/security/performance, risk/rollback, docs/ticket status, required owner decision. No claims that this playbook's proposed tests have been run.
