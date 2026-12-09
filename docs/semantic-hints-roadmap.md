# Clickless semantic navigation — execution roadmap and competitive acceptance plan

**Reviewed 2026-12-09 · code checkpoint `14bf681554132c2c02078974226eb91e812af811` · [draft PR #14](https://github.com/smresponsibilities/clickless/pull/14), stacked on [draft PR #10](https://github.com/smresponsibilities/clickless/pull/10).** This is the current authoritative semantic roadmap. Historical engineering records are preserved in [archive](semantic-hints-roadmap-history.md) and the [Windows MVP execution contract](semantic-windows-mvp-execution.md). No release, merge, default activation, or competitor parity claim is authorized by this document. Existing grid/free behavior and 3-crate architecture are non-negotiable.

## 1. Verified checkpoint and blockers

| Evidence | Status | Interpretation |
|---|---|---|
| Parent `6107905955a2c71431fa4cabf1017976187962ad`, [CI 48071748679](https://github.com/smresponsibilities/clickless/actions/runs/48071748679) | All six jobs passed | Nine native provider/containment suites; not live semantic activation. Parent has historical base conflicts; recheck against main before integration. |
| `bb24784`, CI 48165927697, artifact 16220513695 | Native hook interaction passed | 1 and 10 controls, actual labels, prefix, Backspace, exact cursor, zero clicks. Full run superseded. |
| `b6c85c5`, CI 48167627927, artifact 16220531717 | Native and isolated Edge E2E passed | Actual browser label and independently queried point, not broad browser coverage. |
| `3a400ae`, [CI 48173028828](https://github.com/smresponsibilities/clickless/actions/runs/48173028828), artifact 16224001522 | Native and Edge steps passed | Stale child geometry, focus loss, idle timeout, recovery, warm-worker change; full run superseded. |
| `f91ee7a`, [CI 48175055782](https://github.com/smresponsibilities/clickless/actions/runs/48175055782) | Failed Windows; fmt/Linux/both macOS jobs passed | First 50-control scan expired. Single/dense-ten/abort phases passed again. Edge and later Windows tests skipped. Universal macOS skipped. No benchmark percentile claim. |
| `14bf681`, [CI 48273498458](https://github.com/smresponsibilities/clickless/actions/runs/48273498458) | Fmt passed; other jobs running at audit | Button-child RPC pruning and fixture aggregate metrics; not yet certified. |

**Immediate critical path:** dense discovery reliability -> full exact-head CI -> fixture-only hook/worker metrics -> opt-in settings -> feature-enabled real installation -> physical Windows matrix -> owner review and parent reconciliation. Do not start automatic clicking or macOS implementation in #14. No progress percentages derived from arbitrary feature counts.

### Current architecture

- `clickless-core/src/hints/{allocator,lifecycle,snapshot,geometry,presentation,key_ownership,wire}.rs`: deterministic prefix-free labels (up to 729), generation/epoch/token validation, provider versus inferred point provenance, explicit partial frame, bounded wire protocol and physical key ownership. Snapshot IDs are temporary, not persistent aliases.
- `clickless-platform/src/windows/{semantic_runtime,mod,overlay,scancode}.rs`: separate opt-in runtime, F8 via environment only, bounded hook intents, nonactivating layered overlay, exact hidden-before-verify sequence. English-layout restriction; no configurable semantic chord, theme or GUI enable switch. Runtime only moves the physical cursor, not click. Existing pointer actions are separate.
- `windows/hint_probe.rs` and `hint_probe/{daemon_scope,foreground,occlusion,integrity,transport}.rs`: thread-affine UIA, independent foreground revisions, authenticated private pipe, Job Object, bounded worker preparation, one in-flight session, provider point verification and native hit testing. No names or values. Cold prepare 2 s, idle retire 60 s, discovery/verify 500 ms; 64 live-point RPC cap; 2,048 nodes/40 depth/729 candidates. Limits are local and do not prevent provider-side array materialization. Race across process/output boundary cannot be made atomic.
- `clickless-cli/tests/fixtures/semantic-{desktop,interaction,edge-interaction,oracle-win32}.ps1` and `tests/semantic_*.rs`: independent native/DOM point, actual composited pixels, input nonce and foreground-scoped fixture build, cursor and click counters; no arbitrary desktop target. Existing product build must exclude fixture-target.
- `config/{mod,editor,editor_controls,settings_model,ui_protocol}.rs`, shared CLI UI, native settings process: reuse existing configuration and apply/save acknowledgment. Do not create second settings stack.
- macOS/Linux grid/free infrastructure exists; semantic provider/runtime integration does not. See [Wayland support](wayland-support.md): current Wayland path fails fast. Older Linux/macOS plan is historical, not current support evidence.

## 2. Clean-room competitive research (observed documentation, checked 2026-12-09)

| Product | What to learn | Clickless response |
|---|---|---|
| [Homerow product](https://homerow.app/), [changelog](https://www.homerow.app/changelog), [public usage docs](https://github.com/nchudleigh/homerow/blob/main/README.md) | Search and labels-only modes, clicking, chains, scroll commands, editable stable labels, appearance, shortcut recorder/Hyperkey, app exclusions, local vision, workspace navigation | Native Windows move-only is not equivalent; plan explicit actions, search, scroll, user-controlled aliases, macOS provider and optional vision. |
| [Neru](https://github.com/y3owk1n/neru), [releases](https://github.com/y3owk1n/neru/releases) | Desktop hints/grid/scroll, composable move-and-exit actions, cross-platform claims, typed client | Compose existing semantic/grid/free modes; CLI diagnostics first; evaluate local typed control API only after stable permissions/state. Verify platform support independently before comparing. |
| [Mousemaster](https://github.com/petoncle/mousemaster), [config reference](https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md), [neru preset](https://github.com/petoncle/mousemaster/blob/main/docs/neru.md) | Mode/chord macros, UIA hints, recursive precision, vision hints, configurable styling | Simpler ready-made defaults plus advanced opt-in settings; explicit fallback, test state transitions. Avoid unrestricted macro engine in MVP. |
| [Shortcat](https://shortcat.app/), [selection](https://shortcat.app/docs/features/selection), [changelog](https://shortcat.app/changelog) | Ranked text search, scoped results, keyboard action palette, native/Electron edge cases | Separate search intent from label typing, transient names only, deterministic ranking and explicit confirmation. |
| [warpd](https://github.com/rvaiya/warpd/blob/master/warpd.1.md) | Modal spatial and continuous pointer navigation | Preserve grid/free as first-class alternatives; compose around target rect, not a redesign. |
| [Vimium](https://vimium.github.io/), [changelog](https://github.com/philc/vimium/blob/master/CHANGELOG.md) | Filtered hints, collision handling, escape/insert isolation, text-search workflows | Test overlap, trailing keystrokes, non-US layout and dense filtering. Browser DOM access differs from native OS accessibility; not an equivalent coverage benchmark. |

Reported competitor failure classes (not universal performance facts): [Mousemaster issue #96](https://github.com/petoncle/mousemaster/issues/96) describes layered-overlay occlusion and sequential scan delay; [Mousemaster issues](https://github.com/petoncle/mousemaster/issues) include stale labels after focus switching and repeated slow scans; [Neru #1002](https://github.com/y3owk1n/neru/issues/1002) discusses tree-change refresh. Convert these into reproducible synthetic fixtures, not marketing claims. Homerow and Shortcat are macOS comparators; Neru and Mousemaster are more useful for Windows same-hardware tests. No competitor binary was run in this audit.

## 3. Capability ledger (not a weighted parity score)

| Capability | Clickless semantic branch | Target slice |
|---|---|---|
| Explicit activation, stable session labels, prefix/Backspace, Esc | Previously E2E verified; F8 environment only | W0/W1 |
| Native/Edge exact move-only and abort recovery | Previously E2E verified | W0 |
| Dense 50-control latency and full frame | Failed prior CI; repair running | W0 |
| High-density collision/overflow, actual mixed-DPI, multi-display | Core logic exists; native/hardware incomplete | W0/W2 |
| Ordinary typing, held modifiers, injected events, interruption | Core and subset fixtures exist; full physical ownership pending | W0/W2 |
| Persistent GUI config/shortcut recorder, onboarding, ignore apps | Missing for semantic mode | W1/P2 |
| Production package/install, no fixture bypass | Non-fixture worker smoke only | W2 |
| Existing explicit click after move | Core pointer modes exist; combined E2E pending | W2 |
| Direct left/right/middle/double/modifier click | Missing in semantic mode | P1 |
| Click chains, drag, safe repeat, focus/hover | Missing as semantic workflows | P1/P2 |
| Search accessible names/roles, fuzzy matching, IME | Missing | P2 |
| Semantic scroll-region hints, half/page/top/bottom/horizontal | Missing | P2 |
| Custom label theme/alphabet, stable cross-session editable aliases | Missing | P2 |
| macOS semantic navigation; permission/UIA-equivalent verification | Missing | M |
| Linux semantic navigation | Missing | L |
| Wayland capture/output/overlay | Unsupported currently | L2 |
| Vision/OCR for inaccessible canvas | Missing; explicit grid is available | V |
| Workspaces, Mission Control, local stats/automation API | Not established for semantic mode | X |

## 4. Shipping slices with dependency gates

### W0 — complete Windows move-only runtime certification (P0, current PR #14)

- **W0.1 Dense discovery:** inspect exact failed run and aggregate stages (scope, root/cache, child-cache RPC, live point RPC, dedupe, wire, rendering). Current button leaf pruning follows Microsoft's Button control-view specification; nonconforming custom providers may omit children. Explicitly test nested tree items, menus and DOM button descendants. Record provider point provenance, missing/partial reason and per-stage costs. Preserve 500 ms wall deadline including daemon dispatch; no retry, fixture-only bypass or center fallback. If still slow, evaluate bounded per-parent cache batching and measured deadline-aware partial results; avoid unbounded subtree FindAll. Require complete 50-control fixture, not a partial substitute. Evaluate reusing authenticated worker/provider across generations only with fresh epoch/request correlation, explicit cancel, candidate disposal and idle/memory limits. Keep at most one active request.
- **W0.2 Independent benchmark:** 20 real 50-button interactions, each all badge panels visible, first glyph decoded, exact independent point, zero clicks, raw samples including failures; report p50/p95/p99/max, environment, polling and cold/warm state. Add 1/10/100/300/729 and pathological fanout stress separately, with truthful completeness. Measure provider prep/discover/verify, overlay raster/present/hide, daemon scope and output timing. Compare cold and warm without warming a target or scanning before activation. Goal warm p95 under 500 ms on 50 controls, not a universal promise.
- **W0.3 Hook instrumentation:** fixture-only fixed-capacity numeric histogram or preallocated samples with overflow counters, no file I/O, heap growth, key text or logging inside callback; time own callback processing excluding chained hooks, distinguish semantic vs ordinary path and key-up/down only as aggregate buckets. Flush outside callback. Target p99 under 1 ms; use >=1,000 representative events and record sample count. Respect Microsoft LowLevelKeyboardProc timeout; no provider calls, IPC waits or painting in hook.
- **W0.4 Safety:** extend E2E for cancel while pending, unavailable/empty provider, malformed/stale reply, late replies across activation, focus away-and-back, provider point changes without HWND change, occlusion changes, overlay hide failure, monitor change, suspend/resume, config/pause, layout change, unknown key and held/repeated key-up ownership, unmarked injection and lower-integrity input. Assert unchanged cursor/click count, no stuck keys, fresh recovery, bounded worker handles. Retain nine previous native suites plus all-feature/no-default/package/fmt/clippy tests; no skipping existing gates.
- **W0 exit:** exact-head CI all jobs pass; 20/20 successful 50-control samples (performance shortfall explicitly triaged, not hidden), all aborts verified, sanitized artifacts, no unexplained timeout. Do not mistake Linux/macOS compile tests for semantic support.

### W1 — user-facing opt-in settings (P0, #14 scope)

- **W1.1 Config:** additive disabled-by-default versioned semantic config, optional activation; legacy empty TOML and existing presets unchanged. Decide environment override precedence explicitly (test harness compatibility, not hidden default); unsupported platform/build disables or explains capability. Validate F8/other permitted shortcut conflicts against leader, chords, grid/free, system shortcuts and layout; physical scan versus logical character decision recorded. No new broad remapper. Do not silently bind keys on upgrade.
- **W1.2 UI:** existing shared settings model/editor/IPC and platform adapters; semantic section with disabled switch, shortcut selector/recorder, move-only description, cancel/fallback, status unavailable reason, restart requirement if necessary. Keep current style, keyboard accessibility, focus order, scaling and Apply/Save behavior. No claim that feature-disabled binary supports it.
- **W1.3 Runtime transition:** apply only after validation and acknowledgment; cancel generation, release owned keys, retire worker, hide overlay, create/destroy runtime safely; rollback on failure. Preserve settings focus, ordinary typing and legacy grid/free behavior. Test pause/resume and repeated toggles, config roundtrip/old version, rejected conflicts, settings/practice no pointer moves.
- **W1 exit:** fresh install off; enabling via supported settings works; restart persistence; disabling leaves no active worker or overlay; tests plus actual settings screenshots, config schema documentation. Fixture env opt-in remains gated in fixture executable only for marked synthetic input.

### W2 — production readiness (P0, #14 scope)

- **W2.1 Packaging:** feature-enabled non-fixture Windows binary, locked build, verify shipped worker entry/authentication and negative nonce/injected key rejection. Distinguish test executable from release candidate. Use existing installation/uninstallation and package checks; no new distribution submissions or publishing in #14. Exercise installed executable startup, tray, enable, move-only and explicit separate existing click with harmless fixture and independent counter; physical manual if synthetic hook rejection prevents automation. Inspect manifest/DPI, binary size, signatures where available, package contents; no test-target feature.
- **W2.2 Hardware matrix:** Win10/11 supported versions (record actual build), 100/125/150/200% scale, mixed monitors including negative origin, rotated and disconnected display, keyboard layout/IME, standard/elevated/secure desktop (must deny unsupported), sleep/lock/RDP if supported. Native WinForms/WPF/WinUI, Explorer, Settings, Edge/Chrome/Firefox, VS Code/Electron, modal menus, scrolling/virtualization, custom canvas; explicitly record unsupported targets and grid fallback. Test 30-minute typing and 100 repeated activations; zero unintended action/stuck keys, measure resource trend. No inference from hosted runner to physical hardware.
- **W2.3 Release review:** reconcile #10 with current main and all packaging/security workflows; verify exact stacked base, run full gates after integration, owner approval. Document residual cross-process race and current limits. No merge/tag/release in this task. Any hardware not accessible marked BLOCKED, not passed.

### P1 — deliberate semantic actions and composition (separate PR after W2)

- Introduce explicit action policy `Move`, `Click`, `RightClick`, `MiddleClick`, `DoubleClick`, supported modifier combinations; default move-only retained. User chooses action before final selection or confirms after move. Do not conflate UIA Invoke with physical clicks: Invoke can be asynchronous and may change the UI. Physical click path must verify target, hide acknowledgment, independent scope/point, balanced down/up, no duplicate/automatic retry, clear uncertain delivery. Invoke only as separately documented capability with tests, never fallback after uncertain click.
- Test harmless fixture counters for exact single/right/double behavior, modifiers already held versus owned, context menu, disabled/occluded/stale target, text fields, changed foreground, capture loss. Require no click in move-only and abort; exactly expected event count in explicit action modes. Add move -> existing free/grid refinement -> explicit action, with clean exit. Chain only via fresh scan per deliberate action, stop on text-entry/focus change or uncertain output; drag with unconditional owned-release path and permission revocation. No arbitrary macros.
- Gate: independent event logs/counters, native browser and app fixture, hardware modifier/drag tests. Benchmark keystrokes and time-to-task against earlier move+click, not competitor without actual run.

### P2 — search, scroll, labels and usability (separate cohesive PRs)

- **Search:** separate label-only and query state; opt-in transient accessible name/role for focused window, never values/help text/password/unknown protected fields, no logs, clipboard, serialization or analytics; sensitive/ignored apps exclude search. Cap string bytes and candidate count, Unicode normalization/casefold, token/prefix/exact/substring scoring before fuzzy; deterministic ties, clear result count, no implicit click on last match, explicit confirmation, query cancel/IME/keyboard layout handling. Benchmark ranked retrieval on synthetic corpus including duplicates, CJK, accents, RTL and emoji. Verify text never appears in logs/wire beyond necessary transient scope; clear on cancel. Consider separate process memory lifetime.
- **Scroll:** discover eligible scroll containers (not every button), visible nested region geometry and native identity; explicit scroll mode with target label; line, half-page, page, top/bottom, horizontal where supported. Use UIA Scroll pattern or deliberate wheel-at-verified-point as distinct documented policies, not ambiguous fallback; no accidental click. Track nested/virtualized region, direction, end-of-range and focus. Revalidate on each action. Fixtures independently measure scroll offsets in WinForms and nested HTML; no cross-container movement.
- **Labels:** stable during prefix already works; cross-activation identity mapping only after measured churn. Use user-controlled per-app aliases and explicit conflict/reset policy; no raw runtime ID or sensitive accessible name as durable universal key. Test collision, rename, duplicate elements, reorder, app restart, display changes and locale. Never reuse old point/token.
- **Appearance/accessibility:** theme-aware contrast, scalable text and padding, configurable alphabet respecting physical/logical layout, clear pending/partial/empty/overflow and focus, reduced motion, high contrast; avoid unreadable overlapping labels and hidden selection. Screenshot dense 10/50/100, light/dark/high contrast, scales; measure legibility with user tasks. Per-app ignore and permissions, onboarding/practice with harmless synthetic UI; explicit troubleshooting and fallback. Local aggregate diagnostics off by default, no private data or automatic telemetry.
- **Gate:** feature-specific native journeys and regression tests, UI screenshots, privacy audit, task success/time/keystroke measurements, explicit unsupported contexts.

### M — macOS provider and parity (P1, separate platform implementation)

- Capability check AXIsProcessTrusted, event tap/Input Monitoring as required, permission denial/revocation instructions; no screen-recording permission for semantic-only path. Reuse shared lifecycle and config, AppKit nonactivating overlay on main thread and existing Quartz/AppKit geometry. AXUIElement focused app/window, bounded children and multi-attribute fetch when supported, AXUIElementSetMessagingTimeout, explicit role/action allowlist, AXObserver scope invalidation, selected AX identity and hit test. No background enumeration, values, private APIs or blind AXPress retry. Worker/process boundary if bounded calls do not guarantee timely cancellation.
- Start move-only, then separately add actions/search/scroll after exact parity of safety contracts. Test Finder, Safari, Chrome, Firefox, System Settings, Electron, menu bar, sheets, full-screen, Spaces, Retina/mixed displays, Apple Silicon and Intel where supported. Handle secure input, disabled event tap, permissions, sleep, monitor changes; release ownership. Signed/notarized package and physical permissions test where applicable. Workspace features only documented public APIs; no promise to replicate proprietary instant switching.

### L — Linux providers and honest display capabilities (P1/P2)

- **L1 X11:** AT-SPI D-Bus session accessibility bus, role/state/showing/enabled, Component extents/point and Action interfaces, cap requests/fanout, immutable scope bound to process/window identity and verified active X11 window; object path reuse and disconnect invalidation. Reuse existing X11 overlay and evdev capture/output after physical ownership audit; no new privileged blanket grab. Test GTK, Qt, browser, Electron, file manager, nested scroll and disabled/hidden/modal targets. X11 actual install/launch and permissions; do not mark Linux semantic supported merely because core tests compile.
- **L2 Wayland:** current product unsupported. Evaluate portal GlobalShortcuts (activation), InputCapture (capability/consent and barrier semantics), RemoteDesktop (authorized output), EIS/libei, compositor-specific overlay/layer-shell and foreground/coordinate APIs separately. Portals are not universal permission to capture arbitrary global keyboard or draw overlays; need actual compositor/backend/version verification. GNOME/KDE/wlroots matrix, approved session, revocation, screen mapping, no root/private protocol bypass. If no trustworthy foreground scope or input/output/overlay capability, disable semantic mode explicitly. No generic Wayland claim.

### V — optional local vision/OCR (P2 research, after native providers)

- Compare heuristic contrast segmentation (Mousemaster documents this) with OCR and small on-device detection models (Homerow documents local vision). First benchmark grid fallback vs these approaches on synthetic canvas/custom UI. Establish precision/recall, wrong-target risk, latency, idle CPU/RSS, download size, model license/source/checksum, CPU architecture and offline behavior. Explicit screen-capture permission, per-app exclusion, protected surfaces, no background recording, no cloud/telemetry, ephemeral images cleared on cancel. On macOS use public ScreenCaptureKit permission path; verify Windows/Linux equivalents. Do not treat guessed pixel/AI target as native identity. Distinct visual provenance, explicit confirmation and conservative move-only initially. Never automatic action from a prediction. Feature-off and separately downloadable optional model if justified.
- Gate: privacy/security and supply-chain review, zero unintended action, transparent limitations and benefit versus grid. No unsupported accuracy or model claims.

### X — differentiation after reliable core

- Explicit semantic -> selected-rect recursive grid -> free pointer workflow (and reverse); measure tasks with inaccessible canvas, tiny targets and crowded menus. User-selected target refinement rather than another provider scan. Compare actual key count, success and time.
- Optional local typed CLI status/diagnostics API, command palette integration, user-approved workspace switching via public platform APIs, local aggregate stats, accessible onboarding. Avoid network control, arbitrary scripts/macros or global logs by default. Evaluate each by task value and maintenance burden; no feature solely because competitor has it.

## 5. Independent test protocol and evidence rules

Use version-pinned competitor binaries on a controlled machine and same benign tasks; Homerow/Shortcat only on macOS, compare Clickless Windows to native Windows alternatives (Neru/Mousemaster) until macOS provider exists. Randomize tool order and target order, same physical display, scale, keyboard, app data, warm/cold conditions; train user equally, no leaderboard until actual measurements. Record unsupported tasks separately, do not count them as slow successes. Capture initial activation, complete labels, prefix, exact target point, explicit action, cancellation and recovery, collisions, stale UI, text-search retrieval, nested scroll, mixed DPI and ordinary typing. For current move-only MVP score pointer placement separately from completed click tasks; add deliberate existing click when comparing completed tasks.

| Metric | Protocol / gate |
|---|---|
| Correctness | Independent known control/DOM point/counter; zero unintended moves/clicks or stuck keys on negative paths; 20/20 complete 50-control samples |
| Latency | Activation->visible, selection->move/action, provider prep/discover/verify, rendering, hook own processing; raw samples + n/p50/p95/p99/max, failures included; distinguish cold/warm |
| Goals | 50-control warm overlay p95 <500 ms, hook p99 <1 ms; report unmet goals and repair, never loosen safety deadline |
| Resource | Idle and active CPU/RSS, peak worker count, handles before/after 100 transactions, binary/installer size, retirement/recovery; compare feature-off baseline before setting budgets |
| Usability | Keys per task, error/cancel rate, time to complete, label visibility/contrast, learning and fatigue; 1/10/50/100/300/729 controls and overlap |
| Compatibility | OS/build/hardware, app version, permissions, display scale/layout, keyboard locale, unsupported capabilities and fallback |
| Artifacts | Exact SHA + CI run/job links, machine-readable sample results, sanitized fixture screenshots, no desktop/user text or keys, reproduction commands and known limitations |

No fabricated benchmark, subjective design score, physical parity claim or green result from older SHA. Preserve full exact-head results rather than constantly canceling expensive CI for unrelated docs. For each slice: reproduce -> patch -> local/preflight where available -> CI -> inspect logs/artifacts -> document evidence -> next slice. If no local Rust compiler, label remote CI as first compilation, do not call it local dry run. Keep feature disabled by default. No silent click, automatic fallback, background scan, injected activation or unverified point.

## 6. Primary research and implementation references

- Microsoft [UIA caching](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients), [properties](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-propertiesforclients), [button control type](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-supportbuttoncontroltype), [tree item control type](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-supporttreeitemcontroltype), [GetClickablePoint](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getclickablepoint), [UIA threading](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading), [Invoke semantics](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementinginvoke), [LowLevelKeyboardProc](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc). Cache reduces cross-process RPCs but cannot prove clickable point or bounded provider behavior. Recheck exact locked windows-rs APIs before coding.
- Apple [AXUIElement](https://developer.apple.com/documentation/applicationservices/axuielement_h), [messaging timeout](https://developer.apple.com/documentation/applicationservices/1459345-axuielementsetmessagingtimeout), [perform action](https://developer.apple.com/documentation/applicationservices/1462091-axuielementperformaction), [ScreenCaptureKit](https://developer.apple.com/documentation/ScreenCaptureKit). Native action support is conditional; timeout/permissions cannot be ignored.
- Linux [AT-SPI accessible](https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/class.Accessible.html), [Component](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/doc-org.a11y.atspi.Component.html), [Action](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/doc-org.a11y.atspi.Action.html); [GlobalShortcuts](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html), [InputCapture](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.InputCapture.html), [RemoteDesktop](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html). Test actual backends, consent and coordinate support, not merely API existence.

## 7. Next-agent handoff (execute, not plan-only)

Read #14 exact HEAD, this roadmap and MVP contract. Inspect latest exact-head CI and failure logs. W0.1 is first unclosed gate; if dense scan fails, locate timing stage and make smallest safety-preserving repair. If passes, record raw 50-control samples and continue W0.3/W0.4, then W1 and W2. Do not reimplement verified parent infrastructure. Keep #14 draft, no force push, no edit to #10/main, no release or external package changes. Preserve active certification unless concrete failure requires repair. Check historical checkpoint before trusting old status. Always distinguish actual evidence from proposed acceptance. Stop at blocked physical tests with concrete reproduction steps and no false claim.

## 8. Dec 9 certification checkpoint (candidate, not promoted)

See the [execution contract](semantic-windows-mvp-execution.md#dec-9-exact-evidence-and-containment-follow-up) for exact job logs and latency distributions. Historical run 48286308038 passed all six jobs. Both current tips passed staged preflight; candidate 30deae79 measured 319.596 ms warm 50-control activation p95, 19.3 us own hook p99, 20/20 dense selections and 100/100 resource interactions with zero fixture clicks. These meet the measured hosted targets but do not certify a subsequent commit or physical desktop. Full matrices were active at inspection. Candidate-only follow-up strengthens persisted activation, delayed invariants, worker identification and exit evidence; do not integrate until certified. W0 resource containment is still open pending new evidence; GUI activation and packaging are next product gates. No automatic action, changed deadline or default activation. See [independent competitor audit](semantic-competitor-audit-20261209.md).

### Settings candidate progress

Original resource candidate 30deae79 passed all four platform jobs and staged preflight; universal macOS pending at inspection. The later candidate adds shared restart-only activation selectors across GPUI, WinUI and Win32, persisted activation IPC checks, and standalone-save serialization with runtime startup via the existing session-local guard. Current daemon must be quit before standalone Save, and then restarted. Do not claim live activation change, physical GUI acceptance or full P0 certification until new exact-head CI and installation tests complete.

### Interruption candidate progress

New held-key and modifier cancellation tests plus native Escape/repeat/unknown/injected input interruption and exact-point recovery evidence are implemented on the candidate, not yet certified. Keep all original timing gates; still require physical modifier/input ownership checks, deterministic pending IPC/verification interruption, shutdown and installation acceptance.

### Reply phase gate progress

Original candidate run 48291035764 completed 9/9. New candidate adds explicit production reply phase/deadline/cancellation checks, modifier recheck before dispatch, and deterministic unit regressions for late/wrong-phase/hidden-state and cancelled verification. The independent 12-task source/hosted rubric is recorded in the competitor audit. Native forced-hide and pending IPC fault injection and production-package acceptance remain P0 gaps; no competitor hands-on result claimed.

### Pending-reply fault gate

Candidate now includes scoped one-shot native fixture tests for pending discovery/verification cancellation before deadline, simulated selection-hide error, and exact-point recovery. Real provider calls remain in place; daemon acceptance is withheld. Physical OS hide failures and actual stalled provider RPC containment are distinct remaining tests. Exact-head CI required.

### Production staging acceptance

Historical target PR #14 passed 9/9. Candidate CI formatting failures addressed using exact diffs. Existing real hung-provider recovery now runs in preflight before full platform matrix. Production-feature non-fixture staged debug launch verifies persisted off/F8/F9/off, worker authentication, injection rejection and observed child cleanup. Actual installer/release archive, physical keyboard and GUI settings restart acceptance remain open. No P0 closure before latest exact-head CI.

### Native settings restart acceptance

Production staging oracle now drives the actual Win32 settings selector and Save across off/F8/F9/off and verifies disk/readback/daemon worker state. This is message-driven native control certification, not physical GUI usability testing. Standalone Apply is disabled, and failed dirty close-save remains visible. Latest exact-head CI required; WinUI/GPUI, actual release installer and physical keyboard/display matrix remain open.

### Release portable candidate gate

Added unpublished release-mode semantic-enabled default-feature Windows ZIP acceptance matching main's current six-member portable layout, with exact member list, extracted hashes, PE architecture, staged production process lifecycle, no-fixture-input rejection, and deletion evidence. No release publishing or existing distribution workflow changes. Main's dependency audit and actual Scoop/WinGet install/uninstall still need reconciliation; release default-host GUI persistence and physical activation remain separate.

### Distribution and host follow-through

Reuse main PE dependency audit and isolated local Scoop acceptance on candidate archive, with checksum/member/shim/uninstall evidence. WinUI standalone Apply disabled; GPUI save branch made explicit. Physical acceptance checklist records blocked hardware, WinGet and full default-host interaction rather than marking them passed. No release publishing; main remains untouched. Latest exact-head CI pending.

Installed-path oracle now directly executes the extracted/Scoop-installed binaries and checks daemon image provenance. GPUI choice accessibility labels distinguish selected states; actual GPUI UIA interaction remains unverified. No P0 completion claim.

Default-feature WinUI/GPUI now have an independent bounded UIA interaction gate, requiring real controls, selected-state readback, Save and persisted reopen. Missing UIA support is a failure, not a substitute for a physical acceptance run. Exact-head CI pending.

Local WinGet install/uninstall gate added for the same audited unpublished ZIP using isolated CI package identity and aliases. Actual runner availability and execution pending; not a published distribution acceptance. Physical Windows acceptance remains BLOCKED until measured on hardware.

Release acceptance now collects independent UIA, PE and package-manager failures without bypassing archive or dependency prerequisites. Target-only Cargo manifest change verified identical on candidate; integration still pending exact-head certification.

Native offline Save oracle now covers guard contention and rejected-draft retention before successful offline restart. Default settings hosts collect independent failures rather than suppressing the second host. Both remain mandatory.

All Windows standalone settings hosts now reject stale parsed configuration baselines under the startup/save guard. Lifecycle regressions cover conflicts, invalid files, deletion and refreshed save. No claim of cross-session or arbitrary external-writer atomicity.

Production injected-input rejection now samples every 15 ms requested interval during each 750 ms trial, with foreground and daemon-liveness checks. Actual sampling cadence is scheduler-dependent; continuous hardware trace remains outside hosted evidence.

### Integration compatibility checkpoint

See [three-way integration audit](semantic-integration-audit-20261209.md): seven shared changed paths, three byte-identical script additions; preserve main's locked dependency pins, Linux tray/registration fixes and release/distribution/security gates. Candidate full matrix uses locked build/check/test/Clippy commands. No merge performed.

Settings and installed-package gates now require owned-window PNG evidence with checksums; phase and configuration regressions run earlier. Screenshots are not substituted for independent interaction, and physical acceptance remains open.

Observed earlier Windows matrix failure: WinUI all-card write-back test omitted semantic activation. Test now exercises F9 and all three valid values plus invalid index; original exhaustive assertion retained. Exact-head re-certification required.
