# Clickless semantic navigation — independent technical review and shipping roadmap

Date: 2026-12-06. Draft [PR #10](https://github.com/smresponsibilities/clickless/pull/10); implementation checkpoint `e19f8c2f17c2f3cc4c2ec81c6861f05bc401378a`. Do not merge or advertise Homerow parity yet. This is a proposed engineering roadmap and independent-review request, not a review performed by a second LLM.

## 1. Product goal and non-goals

Make Clickless a free, open-source, keyboard-driven alternative to paid semantic navigation tools, by combining its existing spatial grid and free-pointer modes with a third, opt-in semantic target mode. Keep original native bindings and existing users' configurations intact. Start Windows, then macOS, then Linux. Do not promise Wayland-wide capture/output; enumerate compositor capabilities. No copying proprietary Homerow code, branding, assets or behavior that depends on private APIs. Do not add telemetry, cloud vision, persistent element names or licensing nags. No default activation until conflict and accessibility audits.

## 2. Competitor research (observed public documentation, not interactive testing)

| Reference | Documented capability / consequence |
|---|---|
| [Homerow product](https://homerow.app/) | macOS 13+, button/link labels, $25 one-time, trial reminder every 50 activations. |
| [Homerow changelog](https://homerow.app/changelog) | 3.0.0 Nov 16 2026: downloadable local vision model, stable editable labels, label styling, instant Spaces switching, shortcut recorder/Hyperkey, opt-in stats. Earlier releases: click chains; scroll half-screen/top/bottom; ignore apps; Mission Control; keyboard-layout fixes; Chromium tree loading; no chained clicks into text fields. |
| [Mousemaster](https://github.com/petoncle/mousemaster) | Open-source Windows/macOS competitor, configurable modes, chords and remapping. |
| [Mousemaster configuration](https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md) | UI hints from OS accessibility APIs alongside coordinate hint meshes; configurable overlays and pointer behavior. |
| [Mousemaster releases](https://github.com/petoncle/mousemaster/releases) | Empty hint meshes can leave mode, semantic hints and fixes. |
| [Mousemaster neo-mousekeys](https://github.com/petoncle/mousemaster/blob/main/docs/neo-mousekeys-wasd.md) | Select a semantic target then move/act in pointer mode. |
| [Mousemaster neru preset](https://github.com/petoncle/mousemaster/blob/main/docs/neru.md) | Recursive grids and semantic hints coexist. |
| [warpd manual](https://github.com/rvaiya/warpd/blob/master/warpd.1.md) | Modal virtual pointer: normal, spatial hint and grid movement complement each other. |

The differentiator is not merely semantic labels; Mousemaster already has these. Validate fewer key presses, faster target acquisition, fewer errors and simpler onboarding with controlled tests before making superiority claims. Competitor feature coverage is not independently device-tested.

## 3. Current code map and review risks

| File | Role / audit question |
|---|---|
| crates/clickless-core/src/hints.rs | Deterministic fixed-width labels, 9-letter alphabet, 729 limit, exact selection, prefix and cancellation. Is allocation ergonomic? Are persistent labels necessary in first release? |
| crates/clickless-core/src/hints/lifecycle.rs | Session generation, foreground/revision, expiry and candidate consumption. Is scope invalidation complete? Are callers monotonic? Can controller reset/recreation reuse generations? |
| crates/clickless-platform/src/windows/hint_probe.rs | Experimental read-only UIA probe. Check COM ownership, null-interface error distinction, bounded traversal, password exclusion, role coverage, duplicate semantics, occlusion, physical coordinates, DPI and hit tests. |
| crates/clickless-cli/src/bin/clicklessctl.rs | Optional probe process supervisor; no input injection. Verify kill/reap behavior, inherited console and direct worker flag; no unbounded wait claim without tests. |
| crates/clickless-platform/Cargo.toml, crates/clickless-cli/Cargo.toml | Opt-in feature using existing windows dependency. Verify lockfile, cargo package, no-default/all-features and binary size. |
| crates/clickless-platform/src/windows/mod.rs | Current keyboard callback, overlay queue, deferred grid events, chord guard and capture release. Integrate only after event/release ownership audit. |
| crates/clickless-platform/src/windows/display.rs | Mixed-DPI geometry; establish UIA physical pixel contract and actual overlay/output contract. |
| crates/clickless-platform/src/macos/geometry.rs | Core Quartz top-left logical points versus AppKit bottom-left. |
| crates/clickless-core/src/grid.rs and backend/overlay.rs | Existing OverlayFrame, grid hit geometry and shared rasterizer. Separate label placement from target bounds; do not make label rectangle the click destination. |
| crates/clickless-core/src/lib.rs, config/* | Existing Layer/Action/StateMachine, config validation, settings model and protocol. |
| crates/clickless-platform/src/linux/{keyboard,input,overlay,poll}.rs and macos/{input,overlay,permissions,iohid_remap}.rs | Audit actual lifecycle, permission and key ownership contracts before adding integration. |
| crates/clickless-cli/src/lib.rs, ui/* | Startup, settings and practice. New capability must be visible as unsupported/unavailable when not implemented. |
| .github/workflows/ci.yml | Four OS builds, fmt, clippy, workspace tests, packaging; do not weaken gates. |

Known limitations: probe reports aggregate counts only; current role allowlist excludes edit controls, no search, no global hook, no overlay, no native click, no runtime provider integration, no persistent labels, no macOS/Linux implementation. Strict hit identity may miss valid nested controls. Snapshot IDs are traversal-scoped and not native identity. No proven hard timeout outside CLI supervisor; a child wait/kill error must be treated as failure. Provider scope, point revalidation and successful delivery remain unimplemented. No compiler available in authoring environment. Old CI failure evidence and new run IDs in semantic-element-hints.md.

## 4. Shipping slices (group coherent work, not one PR per subtask)

### S0 — restore verified baseline (P0)
- Recheck exact PR HEAD and base. Inspect all four platform CI job logs; use actual formatter. Fix only observed warnings and compile errors; preserve source/lock/package gates.
- Review Cargo feature propagation including `cargo check -p clickless-platform --no-default-features`, `cargo test -p clickless-core`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`, `cargo package --workspace --locked`.
- Add mock/fixture tests for lifecycle on clock reversal, request reuse, cancel after select, old response after new request, invalidation while pending, empty/duplicate/malformed snapshots, generation exhaustion and deadline boundary. Do not rely on fresh candidate equality alone.
- Gate: completed green CI on exact SHA, plus compiler output proving the Windows probe compiled with feature enabled. If package lock changes, explain why.

### S1 — Windows discovery and deterministic fixture (P0)
- Introduce typed provider request/result and explicit capabilities; keep native handles on the same worker COM apartment. Separate read-only discovery from action dispatch. Decide persistent helper process vs dedicated worker with bounded restart after actual measurements; a synchronous COM call can hang indefinitely.
- Implement cached per-node property reads and bounded traversal; no unbounded FindAll on arbitrary descendants. Handle disabled, hidden, offscreen, password, virtualized, stale and duplicate items. Scope to foreground/root and verified process/window token. Include browser/Electron UIA provider quirks. Avoid reading input values, window titles and password contents. If name search later, transient accessible names only and strict privacy boundary.
- Normalize bounds/point to a documented desktop coordinate contract, monitor clipping and negative origins; compare with existing mixed-DPI overlay/output, actual cursor location and UIA hit test. Distinguish element bounds, visible region, clickable point and label rectangle.
- Build harmless native fixture with nested buttons, links, checkboxes, disabled/hidden/password controls, overlapping child, scroll container, moving item, modal, multiple windows. Simulate provider timeout/errors; no click on arbitrary applications in CI.
- Gate: exact expected fixture roles/IDs, correct filtered candidates, deadline/worker teardown, no sensitive content logs, foreground and layout changes invalidate. Windows physical smoke with 100/125/150/200% scale, multi-monitor and negative origin, standard user vs elevated/protected.

### S2 — label overlay, activation and first shipping interaction (P0)
- Add distinct semantic session state without disrupting Grid/Mouse/Initial, opt-in feature/config and conflict-checked shortcut. Avoid new global hotkey defaults; reserve Escape/cancel/backspace and avoid intercepted text entry.
- Hook fast path must not make UIA calls or paint; queue bounded work and balance consumed down/up even on cancellation, repeats, unknown keys, focus change, settings pause, sleep, shutdown, hook restart and permission loss. Test injected events and modifier chords; no silent stuck modifiers.
- Lay out visible labels collision-aware and inside monitor, using separate visual anchor/target point; adapt glyph sizes/contrast. Filter by prefix without relabeling. Empty/unavailable/expired -> explicit grid option or cancel, never synthetic fallback click.
- Choose one first action contract: move-only with explicit subsequent existing free-mode click, OR explicitly confirmed semantic invoke. Reviewer must justify. Never retry ambiguous mutation by clicking coordinates. Revalidate selected native identity/current actionable status/point/foreground immediately before action, hide overlay without focus theft, refuse stale result. Distinguish attempted/confirmed/uncertain.
- Gate: fixture journeys (activate, scan, select, confirm, cancel, mismatch, timeout, invalid key, repeat, backspace, no result, switch modes) and native keyboard pass-through in ordinary typing. No changed default grid behavior. Compare screenshots and accessibility. Only ship Windows as experimental once verified.

### S3 — useful parity (P1)
- Search accessible names (opt-in transient memory, Unicode normalization, exact/substring/fuzzy ranking benchmark, no logging/serialization, exclude protected fields), separate search mode from address typing.
- Stable session labels first; later editable per-app persistent aliases based on privacy-safe explicit user configuration. No silent cross-session ID reuse. Collision policy, localization, keyboard layout and reset.
- Click vs move/focus, right-click and double-click explicit, repeated clicking with re-scan per action and stop for text entry/focus changes. Scrollable region hints + line/page/half-page/start/end with provider/actual scroll semantics. Chaining is never blind repeat.
- Appearance: light/dark/high-contrast, font size, hint alphabet, placement, reduced motion, custom shortcuts and ignored apps. Add capability-aware onboarding, practice, troubleshooting and opt-in local performance summary that does not collect arbitrary keys or native content.
- Gate: fixture and hardware matrix plus tasks using browsers, native settings, VS Code/Electron, file manager and difficult custom canvas with explicit grid fallback. Measure actual correctness and input overhead.

### S4 — macOS provider (P1, separate platform gate)
- AXIsProcessTrusted/permissions; AXUIElement application/focused window, bounded traversal, supported AX actions and attributes, AXUIElementSetMessagingTimeout, AXUIElementCopyElementAtPosition and native identity. Use documented APIs, no private APIs to clone instant Spaces switching.
- Coordinate mapping must use actual Quartz/AppKit logical points; verify Retina, mixed displays and negative origins; release capture if permission changes, app focus changes, tap disabled, or device sleep.
- Permission onboarding and troubleshooting for accessibility/input monitoring as required by actual architecture. No screen recording needed for semantic-only path.
- Gate: native macOS Apple Silicon and Intel if supported; Safari, Finder, System Settings, Chromium and Electron. Explicit unsupported and permission-denied states, no hidden focus steals.

### S5 — Linux (P1, no unsupported claims)
- AT-SPI via maintained Rust D-Bus bindings or documented native library, decide dependency/license/packaging after spike. Scope active app/window with verified compositor/session data. Require visible/showing/enabled and supported action/component interfaces; cap IPC and handle disconnect/object reuse.
- Keep accessibility discovery separate from existing evdev/X11 capture/output. Do not bypass Wayland isolation; assess portal InputCapture, RemoteDesktop, compositor protocols and consent individually. X11 first; Wayland only where actual tested support.
- Gate: GNOME/KDE, X11 and separately supported Wayland environments, GTK/Qt/browser/Electron. Document limitations and permission setup.

### S6 — differentiation and advanced research (P2)
- Seamless explicit semantic -> grid refinement around actual selected rect -> free movement, and reverse transition. No wrong-click-on-transition.
- Nearest eligible element preview (explicit confirmation, ties and stale invalidation); compare with regular hints. Keyboard-driven drag and accessible scroll container selection; test balanced release on every failure.
- On-device vision/OCR only after semantic release: optional separately downloaded model with checksum, license/model card, offline processing, explicit screen-capture permission, private/ignored-app exclusions and clear candidate provenance. No data sent externally; no silent capture; no automatic action from prediction. Measure false positive rate and actual hardware cost. Existing spatial grid already works for inaccessible custom content; justify cost versus benefit.
- Workspace/desktop switching only with documented OS APIs and demonstrated demand. Avoid system-wide shortcut remapping until conflict/permission audit. Do not invent AI or model capabilities.
- Gate: independent privacy/security review, evidence of benefit over grid, representative benchmark, model/license and supply-chain audit.

## 5. Test and performance protocol

Targets are proposed acceptance criteria, not measured outcomes. Capture hook must have zero synchronous provider calls; test p50/p95/p99 latency and max on fixed fixture with cold/warm scans, 10/100/300/729 candidates, normal input and repeated activation. Report hardware/OS/app/version/build mode/fixture and sampling method. Proposed initial goal: p95 usable fixture hints <=250 ms warm on a reference machine; if unmet, present truthful loading/cancel state and report coverage/latency tradeoff, do not fabricate numbers. Hard deadline and bounded concurrency must be tested with deliberate hung provider and child shutdown. Compare original grid and feature-disabled baseline for input latency, idle CPU, RSS and binary size; choose budget after measurement. Test error rate, key count, time to target, cancellation/recovery, false-positive rate, accessibility and fatigue; compare with actual competitor when available. No global key history or desktop screenshots in logs. Tests should use local harmless fixtures, never arbitrary applications with destructive actions.

## 6. Primary API sources for independent verification

- [Microsoft UIA threading](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading)
- [UIA caching](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients)
- [UIA obtaining elements](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-obtainingelements)
- [ElementFromPoint](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-elementfrompoint)
- [CompareElements](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-compareelements)
- [Invoke pattern](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementinginvoke): element may vanish and invocation semantics can be asynchronous; no ambiguous retry.
- [windows 0.62.2 IUIAutomationElement bindings](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationElement.html)
- [IUIAutomation](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomation.html)
- [Tree walker](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationTreeWalker.html)
- [CoInitializeEx](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Com/fn.CoInitializeEx.html), [CoCreateInstance](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/System/Com/fn.CoCreateInstance.html)
- [Apple AXUIElement](https://developer.apple.com/documentation/applicationservices/axuielement_h), [messaging timeout](https://developer.apple.com/documentation/applicationservices/1459345-axuielementsetmessagingtimeout), [hit test](https://developer.apple.com/documentation/applicationservices/1462077-axuielementcopyelementatposition)
- [AT-SPI Accessible](https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/class.Accessible.html), [Component](https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/iface.Component.html), [Action](https://gnome.pages.gitlab.gnome.org/at-spi2-core/devel-docs/doc-org.a11y.atspi.Action.html)
- [XDG InputCapture portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.InputCapture.html), [RemoteDesktop portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.RemoteDesktop.html)

These pages were retrieved as documentation/search results; not all were read cover-to-cover. Verify exact locked versions rather than assuming current docs match Cargo.lock.

## 7. Copyable external web-enabled LLM prompt

Perform a hostile, independent engineering/product/security review of Clickless's semantic-navigation proposal. READ-ONLY. Do not write code to the repo, approve the PR, post comments, merge, deploy or recommend disabling tests. Repository https://github.com/smresponsibilities/clickless, PR https://github.com/smresponsibilities/clickless/pull/10, branch feat/semantic-element-hints. Verify current branch HEAD and compare to main; implementation checkpoint e19f8c2f17c2f3cc4c2ec81c6861f05bc401378a. Read full diff, actual code at pinned SHA, docs/semantic-element-hints.md and this roadmap; follow actual workflow run/job logs, not PR status alone. If access to repo/logs is unavailable, explicitly list missing evidence and request exact files; do not invent it.

Research extensively using dated official Homerow changelog (3.0.0 Nov 16 2026), Mousemaster, Shortcat, warpd and comparable free tools, primary Windows UIA, Apple AX and AT-SPI/Wayland docs, Rust binding versions and license constraints. Separate current observed feature availability from claims and prototypes; no copying proprietary source. Compare value vs complexity for a free Rust cross-platform app. Challenge every claim of parity, performance, compatibility, privacy and architectural necessity.

Deliver:
1. Exact head/base/CI evidence table, commands and failed logs; classify preexisting vs PR-introduced failures.
2. File-and-line anchored review, P0/P1/P2 issues, concrete counterexamples and minimal repairs. Look particularly for cross-window focus races (including away-and-back), reuse of HWND/snapshot IDs, timeout and child kill/reap, COM null-interface behavior, stale or spoofed provider results, duplicate/nested hit targets, DPI/coordinate mismatch, password descendants, inaccessible controls, label collision/keyboard layout, repeat and stuck key suppression, action ambiguity and no retry, permission loss and fail-closed recovery.
3. Compare viable architectures: single worker, supervised helper process, provider abstraction, snapshot and commit validation, move-only vs semantic invocation, overlay reuse vs dedicated labels; include dependency/IPC/packaging costs, privacy, failure modes. Choose smallest safe implementation; explain rejected options.
4. Feature parity matrix: competitor, feature, platform, source/date, Clickless existing/partial/absent/unsupported, effort, value, prerequisites, measurable acceptance test. Include search, stable labels, click chain, scroll regions, mode switching, multiple monitors, ignored apps, label styles, keyboard layouts, global shortcut conflicts, practice, vision fallback, workspace switching. Verify competitor status; do not claim every feature essential.
5. Revised dependency-ordered roadmap grouped into 4–7 shipping slices, with concrete files, public interfaces/state transitions, P0 gates, test fixtures, commands, Windows/macOS/Linux capability matrix and manual device gates. Separate shipping MVP from later work; no unnecessary micro-ticket bureaucracy.
6. Adversarial tests and benchmark protocol with realistic budgets labeled proposals, not measurements; include low-resource and large-tree/hung-provider cases. No desktop-content telemetry.
7. Release/marketing readiness decision, actual blockers and what is needed to certify each platform. Draft a concise implementation handoff prompt for next worker with verified checkpoint and exact immediate tasks.
8. Primary-source URLs and dates next to claims, note inaccessible data, mark inferences and unresolved decisions. Be skeptical: do not merely rephrase this roadmap. Suggest better design if evidence warrants it.

Return the complete review and revised roadmap as Markdown, suitable to paste back into ChatGPT. No actual external review has yet been performed by this author.


## Owner-supplied independent review: superseding execution order

The returned external review disclosed inaccessible repository sources and CI, so its findings were audited against real source. See [external-review-disposition.md](external-review-disposition.md) for F-01–F-13 pinned evidence, corrections to unsafe assumptions, exact CI runs and the revised five-slice roadmap. That document supersedes the seven-slice ordering above. New implementation checkpoint a033dcdcc334aa713ccd092329fcd41719cd1b15 is a candidate, not certified. Slices 1 and 2 remain incomplete. Keep PR #10 draft.


## 2026-12-07 — unified core contract and discovery hardening candidate

Baseline 19c2b7797bc3ed056c7d0b6eb0f1e90aa3302f5c: both CI runs 47783011372 and 47783002632 completed, all 10 jobs green. This section supersedes older implementation-status statements. New candidate not yet CI certified. Gate 0: format preflight and source-branch concurrency (protected/release/tag/manual runs isolated), all original jobs retained. Gate 1: DiscoverySnapshot includes worker epoch, candidate PointOrigin, full window identity and geometry; Controller accepts snapshot and emits one-shot SelectionToken, separate discovery and idle expiry; dense prefix-filtered layout preserves explicit overflow rows. Native overflow drawing not implemented. Gate 2 partial: validates SAFEARRAY type, element size, rank and exact bounds before OS VariantToDoubleArray conversion (no raw data access, so no manual lock guard needed); unknown structural password status no longer prunes, unknown text roles marked protected; existing occlusion semantics unchanged. No names/values or input dispatch. Remaining: foreground event revision, worker-local native handle retention and selected-target verification, actual DPI behavior across worker/test entry points, native renderer. Gate 3 pending: private half-duplex named pipe, individual rights excluding create-instance, mutual PID/session/creation identity, Job Object containment, 256 KiB frames, one pending operation, immediate and pending completion byte counts from completion APIs, bounded four-slot retirement, retain buffers until terminal completion. Gate 4 pending: seven native suites and real CI timings. Gate 5 locked: live input hooks and verified move-only then optional direct click, never automatic retry. Five shipping slices remain core, Windows MVP, Windows power-user polish, macOS, Linux/optional OCR. No merge or release.


### Gate 2 native-session candidate (based on a5064e2c)

Prepared code: read-only thread-affine ProbeSession, a dedicated WinEvent message pump and process-local revision, cached bounded runtime-ID arrays, retained single-generation COM references and validated DiscoverySnapshot, one-shot selected-target verification (fresh window/process/thread/root/display identity, clipped live geometry, runtime ID, occlusion, native HWND hit and bounded RawViewWalker ancestor comparison). Cancel/new discovery/drop discard retained references before COM teardown. Existing CLI remains aggregate-only. Normal feature-enabled GUI startup does not abort grid mode for DPI mismatch; semantic diagnostic verifies strictly. No input dispatch, no worker transport, no Gate 4 fixtures or certification. Worker-local revision must still be correlated with daemon foreground tracking; events are asynchronous and do not eliminate TOCTOU. UIPI typed error and process integrity checks, native fixture and persistent supervisor remain outstanding. This is an unverified candidate; existing branch CI must finish before applying. No claims of performance or release readiness.


### Blind equivalency acceptance extension (unverified candidate)

Gate 2 follow-up: rendezvous startup handshake, bounded join-after-unhook for foreground watcher, token-integrity checks before discover/verify. Access denial is distinct from higher integrity; diagnostic currently maps typed errors to strings. Gate 3 groundwork: pure 32-byte little-endian header codec with 256 KiB preallocation cap, version/kind/reserved/epoch/request validation and reply correlation tests. No secure pipe or worker transport implemented by the codec.

Blind scorecard (all pending; no measured latency): labels, fuzzy search, stable labels, scroll, chains, move/left/right/double/modifier actions, shell scope, per-app ignore and grid fallback. Require independent OS-side event oracle, not candidate IDs; randomized 10/50/150/300/500/729-control fixtures, nested virtual UIA controls and local Edge/Chromium HTML, password/edit canaries and layout/popup/crash/hang/key chaos. Report seeds, actual coverage, false actions, stuck keys, leaks, cold/warm p50/p95 and explicit manual-device-required outcomes. A role allowlist alone cannot guarantee that Name contains no user data; search and persistent aliases require separate privacy safeguards. Gate 5 and Slice 3 remain locked until Gate 4 passes. Feature remains off by default. No claim of Homerow equivalence.


### Native transport candidate

Adds early worker dispatch before GUI setup, creation-time Job Object assignment with retained attribute buffer, restricted local overlapped named pipe and mutual PID/creation/session checks, framed Ping/Shutdown smoke, and native fragmented pipe/PID test. This is deliberately not a production supervisor: the diagnostic has one pending operation, no reusable retirement pool, and does not dispatch Discover/Verify payloads yet. No live input or blind equivalence credit. Native compilation and tests pending. Gate 3/4 incomplete; Gate 5 locked.


Native transport follow-up: reserves at most four active/retired connection slots per process, moves pending overlapped allocations and handles to a round-robin nonblocking reaper after cancellation, fails closed on exhausted slots, and retains a slot if cleanup ownership cannot be transferred. Added native pending-read cancellation test and packaged GUI worker integration smoke test (included in existing all-target/all-feature Windows matrix). The reaper still needs explicit shutdown/parent-job ordering tests; no discovery/verify payload dispatch, persistent daemon supervisor, real provider or browser fixture, or blind product workflow is certified. No measured runner timings yet.


Native transport follow-up: fixed-width snapshot and selection payload codec, bounded counts/lengths and provenance, persistent request/response Worker with Ping/Discover/Verify/Cancel/Shutdown, lazy ProbeSession inside the worker and no native input path. Core payload tests cover 729 records, protected tokens, truncated/trailing payloads and oversized counts. Transport-level errors invalidate the connection. The diagnostic API is not yet connected to the daemon session controller. Worker error categories are not yet propagated in typed replies; validation, cancellation races, explicit fixture HWND scope and actual browser/control fixtures remain pending. No blind scorecard credit until OS-side effects are tested.


Added packaged-worker desktop fixture tests: native WinForms-backed controls and isolated non-headless Edge with forced renderer accessibility, unique title token and independent EnumWindows foreground identification, password geometry and secret-free fixed wire DTO, selected-target native verification and sanitized one-sample spawn/discover/verify timings. These require a genuine interactive foreground window; failure is explicit (no silent skip). They are native read-only coverage tests, not blind user-action equivalence. Actual CI results pending; no p50/p95 or scorecard credits claimed. Full custom provider, hung-provider proof, job crash and overlay tests remain outstanding.

### Consolidated Windows validation candidate

CI run 47797242069 on f3a0c961 failed Windows Clippy (job 146554069169): two deprecated atomic fetch_update calls. Replaced with try_update preserving ordering, saturation and retirement cap. Baseline a5064e2c run 47792093733 passed all six jobs. Includes the prepared native/Edge read-only fixtures from 898017a9 with formatting cleanup. New head not yet certified; Gate 4 remains incomplete, Gate 5 locked, feature opt-in, blind scorecard unchanged. Single samples are not percentile evidence.

### Gate 4 containment and malformed-response candidate

All response payload/provenance validation now runs within the transaction retirement boundary. Native fake peers send valid correlated frames with malformed discovery bytes and nonempty ping replies; both regressions require connection retirement and subsequent ping failure. The peer remains connected until retirement is checked. Added packaged-binary kill-on-close test with pipe kept open, one-second exit bound, warm-up and 20 cycles of parent handle counts plus nearest-rank p50/p95 cold spawn/auth and warm ping samples after an initial ping. The containment test has a separate integration test executable to isolate handle counts. No CI pass or timing measurements claimed yet. Parent-death, hung WM_GETOBJECT, virtual provider and overlay fixtures remain outstanding; Gate 5 remains locked. Microsoft contract: https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects .

### First native runtime failure and correction candidate

Run 47859766543 on 9526d389 passed formatting, Windows build and strict Clippy, Linux and both macOS jobs. Windows test job 146770528526 passed packaged worker authentication; native and Edge discovery both failed with generic Worker rejected request. Universal macOS skipped. Corrected documented UIA2 activation class to CUIAutomation8 (https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-entry-objects). Shared initialization is a hypothesis, not a proven runtime root cause. Added one-byte allowlisted provider failure reasons with unknown/malformed rejection and no arbitrary provider strings crossing IPC. Existing reply retirement and all fixture assertions preserved. Gate 4 incomplete and Gate 5 locked until real Windows results.

### Runtime fixture follow-up

Run 47880434980 on 6e8ef789 stopped at fmt job 146843438998 (one line wrap); no native execution or error code observed. Applied exact emitted formatter correction. Packaged worker already checks its own PerMonitorV2 before COM; the Rust integration harness does not create windows. WinForms fixture has its own ShowDialog message pump, separate from RPC. Edge readiness now polls only successful correctly scoped snapshots for button, protected edit and link within eight seconds, separately timing hydrated discovery. Failed RPC or foreground mismatch still fails loudly; no production explicit-HWND bypass added. Added abrupt mini-parent crash fixture using a live PID/creation-checked independent process handle, authenticated ping, forced parent termination and one-second exit bound. The previous last-handle-close test remains separate. CI test output now retains successful test logs for timing evidence. New code pending actual formatter/build/runtime verification; hung provider, custom virtual provider, occlusion/overlay and dense chaos remain outstanding. Gate 5 locked, scorecard unchanged.

### Explicit fixture scope candidate

Run 47884414906 was cancelled by concurrency; replacement 47884427596 stopped at formatter (job 146857603454), five wrapping differences in parent-crash and job source. Applied emitted changes. Added non-default test-fixture-target feature and authenticated worker startup scope --fixture-hwnd for CI read-only tests; regular worker requests remain foreground-bound, no scope change over the wire, no input API. Explicit scope validates visible non-minimized root, PID/TID/process creation and integrity, checks identity during discovery/verification and retains existing occlusion/hit-test checks. Fixture host publishes a visible HWND even if foreground activation is refused. SetAutoSetFocus(false) already present. New feature is enabled by CI all-features, not defaults. All new code is pending formatter/compiler/runtime verification. Gate 4 still open; no blind credit or timing certification.

Native occlusion validation candidate: separate integration process creates real topmost popup windows in Rust with opaque, bare-transparent and layered-transparent styles; checks actual above-target rectangles at independent fixture points and checks zero overlay WM_ACTIVATE and unchanged sampled foreground during SW_SHOWNOACTIVATE. This is a window-style/occlusion test, not a full semantic overlay renderer or focused-fixture E2E proof. Explicit fixture checks process identity at discovery/verification boundaries rather than opening tokens per UIA node. No test pass claimed.

### Parallel mandatory validation

On aaf0566e, push run 47914157144 was cancelled and replacement PR run 47914174641 failed at fmt job 146959451429; native jobs skipped. Applied exact logged formatting diff. Standalone fmt remains unconditional and failing; matrix no longer depends on fmt and duplicate pre-build fmt check is removed. Universal macOS still requires both fmt and matrix success. Default build, no-default platform check, all-features strict Clippy and all-features integration tests remain unchanged. No runtime certification or scorecard credit inferred from this CI scheduling fix.

### Native fault and browser fixture candidate

Added native dedicated-thread Win32 message pump fixture: armed WM_GETOBJECT proof flag and bounded teardown event, 500 ms supervisor deadline with 750 ms upper bound, independent worker exit witness and fresh healthy discovery. Added seeded native dense controls at 10/256/300 counts, independently measured button centers, MoveWindow +80 px and strict geometry/state rejection. Existing core allocator covers 729. Edge page now includes nested image/link, tab/close, overlapping siblings and scrollable pane; HTML alone does not establish virtual provider tree or tie rejection. Dedicated browser oracle assertions remain outstanding. No real CI timings or blind scorecard credit claimed. Gate 5 locked.

Added an Edge-only independent System.Windows.Automation oracle over the synthetic document, publishing only five allowlisted fixture keys and physical points. New test requires actual exposed sibling and nested ties, rejects ambiguous points and verifies both independently identified virtual targets on separate generations. Chromium may flatten tab descendants or provide distinct clickable points; missing or nonmatching oracle evidence fails explicitly, not credited as parity. Actual passive leaf hit ancestry is not yet independently witnessed. All new suites pending CI.

### First post-format native execution (fd79ffdd)

Run 47916577364 Windows job 146969173710 passed no-default platform check, default build, all-feature strict Clippy and compilation; integration executable semantic_containment failed after twenty kill-on-close cycles with aggregate parent handles 104 -> 105. No timings were printed because assertion preceded logging. Cargo stopped before semantic_worker, semantic_occlusion and semantic_parent_crash. Added --no-fail-fast to collect all test executable outcomes without weakening failure status; applied exact rustfmt log diffs. Added per-cycle aggregate handle counts, explicit RAII-owned handle counts and timing output before strict assertions; aggregate threshold unchanged. Root cause of +1 not yet established. Native validation tracker (8 required suites: packaged auth, close/leak, abrupt parent crash, native desktop, Edge desktop, Edge virtual, hung recovery, dense mutation; separate ninth occlusion/noactivation suite): 1/9 historical pass (packaged auth on 9526d389), 0/9 on fd79ffdd; containment failed, remaining not executed. Full blind user-action equivalency: 0/15. No Gate 5 authorization.

Run 47920605834 on 16dcf53d: standalone fmt job 146982435319 reported two wrapping corrections in transport.rs:342. Applied exact diff in candidate; native matrix was still running, so no handle trace or new native certification is claimed. Do not cancel active Windows diagnostics to publish a formatting-only correction. No change to leak threshold or warmup count until observed trace establishes the appropriate correction.

The prepared Edge oracle also independently hit-tests the link's actual clickable point and requires a passive Text/Image/Group descendant with a 1–8 hop raw-view ancestry to the exact link. The fixture publishes only the hop count, never UIA names or runtime IDs. Direct link hits do not satisfy this specific virtual-leaf test. This assertion is not yet executed and the candidate remains unpushed until the active native run completes.

### Run 47920605834 — actual Windows validation

Windows job 146982434237: strict Clippy and compilation passed. All nine Gate 4 suites executed. PASSED (3/9): packaged_gui_worker_authenticates_and_replies_twice (24 ms total), abrupt_parent_death_terminates_authenticated_packaged_worker (2 ms exit), real_topmost_occlusion_styles_and_noactivate_overlay. FAILED (6/9): containment (104 -> 105; all twenty measured counts 105, owned 0 -> 0), native desktop/Edge desktop/dense mutation (UIA tree traversal failed), Edge virtual oracle (PowerShell Object[] op_Division), hung WM_GETOBJECT (provider replied before transport deadline). Cold spawn auth p50 17082 us/p95 18239 us; warm ping p50 103 us/p95 129 us. 188 core and 169 platform unit tests passed. Full blind action parity 0/15. Corrections: two warmups before baseline with zero owned count after each and each measured cycle, strict aggregate no growth across all measured cycles; match windows-core 0.62.2 Error::empty() for successful NULL walker output, real HRESULT errors fail closed (regression test); fixture-only 1000 ms UIA budgets to exercise supervisor 500 ms timeout, production 200/350 unchanged; fixed typed PowerShell Point construction and rounding; added independent passive leaf proof; restored revision-before-HWND sampling. Sources: Microsoft GetFirstChildElementBuildCache and GetNextSiblingElementBuildCache documentation; windows-core 0.62.2 src/type.rs. No native passes inferred for this new commit. Gate 5 remains locked.

### Run 47927167107 — Gate 4 repair candidate

Actual checkpoint `4c774c76`: seven of nine native suites passed, including containment, parent crash, occlusion/no-activation, packaged authentication, native desktop/password, real Edge desktop/password and hung-provider recovery (499 ms). Core 188 and platform 170 unit tests passed. Linux and both macOS jobs passed; format failed at faults.rs:267, Windows failed at dense discovery (10 controls passed in 426 ms; 256 exceeded the existing five-second budget) and the virtual Edge oracle explicitly reported no passive raw-view descendant at the link clickable point. This is not an Edge launcher failure. Universal macOS skipped.

Candidate changes: direct-child UIA caching instead of per-sibling cache RPCs, bounded local queue/visited/depth/candidate counts and unchanged supervisor/production timeouts, linear retained-ID filtering, message-aware native fixture wait, exact logged format fix, image-only synthetic link with a larger passive child and fixture exit-status diagnostic. No subtree query, name/value collection, relaxed hit testing or changed assertions. UIA has no provider-side direct-child count cap; the local queue rejects oversized results before enqueuing, and supervisor timeout/containment remains necessary. New results are pending; do not claim 9/9 or proceed to Gate 5. Protected/password controls remain geometry-only targetable; a future verified focus/click may be permitted but must never collect, index, persist or log names/values. Blind action equivalence remains 0/15.

### Partial-discovery and oracle follow-up (candidate)

Run 48068727425 was cancelled by concurrency; replacement 48068737637 on 106ff369 is still executing native jobs at preparation time. Fmt job 147485616722 reported two exact wrapping corrections in faults.rs, applied here. Normal direct-child fanout is capped by remaining local node capacity; depth and candidate limits now yield a flagged partial discovery rather than rejecting the whole window. A provider array above 20,000 children remains an explicit failure. UIA can allocate its array before the local limit; timeout and process containment are unchanged. Snapshot completeness is propagated over wire protocol v2 with reserved-bit rejection and roundtrip tests. A partial result is not proof of absent controls or collision completeness: Gate 5 must explicitly handle it, and no automatic action may rely on omitted candidates. The native verifier remains evidence only, not dispatch authority. Edge oracle additionally requires a distinct runtime ID and passive Text/Image hit before walking to the parent link; no raw runtime IDs or text are published. No new CI credit, no runtime integration, no merge or release. Preserve existing active CI before publishing this follow-up.

Partial snapshot policy: completeness is advisory, not a blanket targeting prohibition. The controller accepts and selects discovered targets even when truncated, and still consumes a selection only after matching verification; a new regression covers both missing and matching verifier replies. Future overlay must display partial coverage and offer explicit grid fallback. A current native hit test reduces ambiguity but cannot make cross-process input atomic; the daemon must still recheck scope immediately before dispatch and fail closed on uncertain delivery. Shared Header codec is used on both sides of the packaged-worker IPC, with an explicit v2 Ping/v1 rejection test. No native or live-input pass is claimed. The preceding Windows job was still running Clippy, and GitHub returned 404 for the unfinished log; publishing the consolidated repair supersedes that already-format-failed run rather than leaving another detached candidate. No test thresholds or CI gates changed.

### CI diagnostic retention — format correction

Run 48068737637 on 106ff369 was cancelled during Windows Clippy; recovered logs contain no native suite results. Its successor on 01b91026, run 48071052969, failed fmt job 147493822117 at lifecycle.rs:384 (one exact wrap corrected here). Active native results were not yet available. Scope cancel-in-progress=false to feat/semantic-element-hints so new revisions queue behind active diagnostics rather than cancelling them; all original trigger events, strict checks, matrix jobs and universal packaging dependencies remain intact. No runtime test credit or live input certification added. Reconcile results by exact SHA; do not advance Gate 5 until all mandatory gates pass.
