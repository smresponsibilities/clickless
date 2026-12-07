# Semantic hinting — external review disposition and five-slice execution ledger

2026-12-06. External review supplied by owner (reviewer explicitly could not inspect repository or CI). Fault classes F-01–F-13 were checked against actual GitHub source at baseline `561afe6d315ccf6ddafa46093d103abe9cb3ca43`. This is a read-only/source audit and candidate implementation checkpoint, not physical-device certification. GitHub API verified PR #10, base `d2fd336b9baea21c531ba0f03f410b6587a8c9cd`, draft/open, main unchanged. Direct git transport and local Rust tools are unavailable; exact source refs and CI logs obtained using connected GitHub tools.

## CI evidence

- [47677616144](https://github.com/smresponsibilities/clickless/actions/runs/47677616144) at 561afe6d: Ubuntu, macOS ARM64 and Intel completed successfully; Windows failed Clippy (`146170947078`, collapsible_if at hint_probe.rs:153); universal package skipped.
- [8451053a](https://github.com/smresponsibilities/clickless/commit/8451053a6cc7d519e80924d24d004c907fabe2ac): corrected exact Clippy warning; core mixed-length allocator, key ownership, checked clipping and placement, monotonic clock. Eight new test functions (including 10,000 seeded input traces and every capacity 1..729). Runs 47683511428 and 47683507454 failed format; actual Rustfmt differences from job 146189771544 applied in next commit.
- [a033dcdc](https://github.com/smresponsibilities/clickless/commit/a033dcdcc334aa713ccd092329fcd41719cd1b15): exact formatter corrections, Windows read-only cached property scanning, COM timeouts, physical-coordinate context and process identity, point ambiguity rejection, bounded cleanup polling. Runs 47683790832 / 47683785416 observed in progress. No success claim for either new commit. No dependencies, lockfile, default bindings, existing grid behavior or release workflows changed.

## F-01 through F-13 — evidence and disposition

Line references below are pinned to baseline 561afe6d, not a floating branch. Current references are pinned to a033dcdc. "PASS" means only the specifically described limited source invariant, not production safety; MISSING means feature/gate not implemented; FAIL means identified gap relative to proposed requirements.

| ID | Baseline verdict and actual evidence | Current disposition / residual |
|---|---|---|
| F-01 | PARTIAL/FAIL: windows/hint_probe.rs:32,46–49 MTA and cooperative deadline; clicklessctl.rs:44–72 supervisor polls but no UIA timeouts and unbounded wait after kill | a033dcdc hint_probe.rs:235–241 per-call 200/350ms; clicklessctl.rs:69–82 bounded cleanup polling. Still 8s diagnostic outer timeout, no production 450ms deadline, Job Object, persistent worker or hung fixture. No COM on current hook because diagnostic is separate. |
| F-02 | MISSING for real dispatch: hints/lifecycle.rs:136–152 equality of caller-supplied snapshot records only; hint_probe.rs:106–118 point hit checks during discovery, no native action | Clock reversal guard at lifecycle.rs:53 and fresh-generation equality at :152. Full runtime ID/point/foreground revalidation before any action remains required. No tolerance-based blind click. |
| F-03 | FAIL: hint_probe.rs:45–52,127 HWND-only guard | Current :87–116 process PID/thread/creation sampled and :319–326 compared; same-process handle reuse and away-and-back races still require window/event revision; no guarantee from sampled identity. |
| F-04 | MISSING semantic integration: windows/mod.rs:160 process_key and :485 release_capture are existing runtime; hints.rs:131–133 caller contract | key_ownership.rs:27–46 preserves original owner and freshness. No physical scancode mapping, hook integration, modifier handling, injected-event tracking or hook-loss recovery yet. Seeded traces written, not proptest or native audit. |
| F-05 | FAIL/MISSING mixed DPI proof: hint_probe.rs:95–111 UIA rect/point and monitor membership only; macos/geometry.rs:3 existing logical point conversion | Current probe :59–74 per-monitor-v2 thread context, :119–134 window bounds, :198–206 clipped point. Full overlay-to-output round trip and mixed-DPI hardware test absent. Do not normalize macOS logical points to physical pixels blindly. |
| F-06 | PASS limited no-text probe: hint_probe.rs:161–164 skips password/error; candidate :76–119 no names/values | Current :248–263 property allowlist excludes name/value; :290 skips password/error. A typed getter may use provider defaults; unsupported status must be explicitly verified before enabling name search. Protected-field focus deliberately deferred; no actual credential fixture. No search or persistence. |
| F-07 | MISSING: no action in hint_probe.rs; existing windows/mod.rs:390–415 dispatches grid/free operations only | Move-only first, then explicitly selected pointer click with fresh point verification; never call invoke or send input on worker merely because snapshot matched. No automatic retry after uncertain action. |
| F-08 | FAIL: hint_probe.rs:95–118 only positive geometry, monitor membership and strict CompareElements | Current core geometry.rs:31–43 clipping; :47–79 bounded badge candidate placement; probe :302–305 rejects conflicting exact points. Conservative omissions, no near-overlap merge or tested nested-control dedupe. Labels not drawn yet. |
| F-09 | PASS existing style invariant only: windows/overlay.rs:115 WS_EX_NOACTIVATE and :244 SWP_NOACTIVATE; no semantic overlay | Reuse current nonactivating renderer if fixture proves correct. No new overlay or popup/modal activation test. |
| F-10 | MISSING: probe had no explicit elevation policy | Current process identity denies inaccessible process, but query-limited handle access is not elevation detection and no UIPI safety status. No dispatch. Verify token integrity and secure desktop before action. |
| F-11 | FAIL: hint_probe.rs:76–95,161 repeated Current properties and per-node walking | Current :245–265 element-only cache, :280–313 BuildCache walker. Intentionally live references for bounded traversal and hit verification, no unbounded subtree FindAll or None mode yet; measure IPC and coverage. |
| F-12 | PARTIAL/FAIL: lifecycle.rs:45–94 pending/epoch cancel, clicklessctl.rs:69–70 kill then unbounded wait | Clock guard, bounded cleanup check, old replies rejected. Parent crash containment and Job Object assignment (prefer creation-time), worker handshake/framed IPC, queue backpressure and native hook teardown tests still missing. |
| F-13 | MISSING: no browser-specific accessibility behavior in read-only probe | No undocumented AX property writes or forced browser retry thresholds. Cold/warm native fixtures and published API support first. |

File paths abbreviated only in table: windows/* = crates/clickless-platform/src/windows/*; macos/* = crates/clickless-platform/src/macos/*; hints/* = crates/clickless-core/src/hints/*; clicklessctl.rs = crates/clickless-cli/src/bin/clicklessctl.rs.

## Decisions correcting the external review

1. Windows UIA per-call timeout defaults (2s and 20s) are documented, but 200ms/350ms settings are not a guaranteed total deadline. A production supervisor must use a deadline, bounded queues, crash containment and tested termination. Do not describe kill-on-job-close as a guarantee before proving assignment and last-handle lifetime.
2. Use element-scope caching first; subtree FindAllBuildCache may materialize an unbounded tree before our node cap is enforced. AutomationElementMode_None cannot be used directly for subsequent live hit tests. Benchmark a bounded cache strategy before switching.
3. Preserve actual platform units (Windows physical virtual-screen pixels; macOS existing Quartz logical points; Linux only validated coordinate space). Never blindly rescale.
4. Do not merge distinct controls merely because IoU or center distance is high. Exact conflicting points are omitted today. Native identity and actionable ancestor relationship are required for stronger dedupe.
5. No 12px stale-click tolerance and no implicit retry. Start with verified move-only selection and then explicit click; cursor movement may itself cause hover layout changes, so revalidate again before clicking. TOCTOU cannot be eliminated merely with a DTO.
6. Password focus and name search are separate later capability gates. Current probe excludes protected subtrees and never reads values/names. No persistent name hashing (hashes of predictable strings are not anonymity).
7. Avoid new dependencies before baseline green. Current key ownership is a pure HashMap primitive, seeded tests not proptest; current mixed-length allocator keeps existing 9-letter alphabet/729 cap, simple hand alternation not empirically ranked finger biomechanics. Search, snapshot transport DTO, full dedupe and layout manager remain incomplete.
8. Proposed 120ms p95, 15MB RSS, 8MB binary, 450ms timeout and 90% coverage are unmeasured. Use hardware-specific baselines and compare existing app with feature off/on. No performance or superiority marketing until measured.
9. No automatic fallback action, no blanket Linux/Wayland support, no heavy vision model. Optional OS OCR only after actual semantic usability and privacy gates; availability, language packs, permissions and latency must be measured.

## Five shipping slices (supersedes seven-slice ordering)

| Slice | Work / dependencies | Gate / current state |
|---|---|---|
| 1. Core safety and discovery DTO | Finish immutable snapshot and candidate with separate native point/identity and units; conservative dedupe; mixed-length allocator; complete placement and overflow UI; privacy-safe transient name search with dependency/lock review; physical ownership mapping and state integration. | **IN PROGRESS**. Core primitives committed; format/clippy/tests on newest SHA, property and fixture tests, no native input wiring. |
| 2. Windows usable semantic navigation | Persistent isolated UIA worker, bounded framed IPC, Job Object at process creation, crash/timeout harness, process/window identity/event revision, foreground-only cached discovery, UIPI, overlay placement, opt-in activation, move-only then explicit pointer action after revalidation. Add Win32 fixture, no arbitrary app clicks in CI. | **IN PROGRESS (read-only probe only)**. No native mode or action yet. Native mixed-DPI and actual device gates. |
| 3. Windows power-user polish | Search, explicit persistent user aliases, repeated click with fresh scan, scroll-region selection, modifiers/action modes, ignored apps, label themes, onboarding. | BLOCKED by 1–2. No blind chain across text-entry/focus changes. |
| 4. macOS | AX provider using documented APIs, permissions, bounded recovery, logical geometry, nonactivating overlay, release ownership. | BLOCKED. Verify Intel/ARM64 and actual apps. |
| 5. Linux and optional OCR | AT-SPI provider on verified X11; separately validate compositor/portal capabilities; explicit unsupported Wayland paths; only opt-in OS OCR after separate privacy/utility evaluation. | BLOCKED. No unsupported claims. |

## Next execution gate

Read newest exact SHA and both CI runs. Apply only actual formatter/compiler/lint changes before adding scope. Run all existing permanent CI gates. Then complete pure DTO and native fixture/supervisor before hooking input. No merge; no unverified numeric results. Report actual unit counts and platform results rather than count written tests as executed. This turn did not complete slices 1 or 2, no physical Windows or native hardware is available.

## Verified documentation sources

- https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_connectiontimeout
- https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_transactiontimeout
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-screenscaling
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomation2.html
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationTreeWalker.html
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationCacheRequest.html
- https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationElement.html
- https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects

No external review claim of exact code inspection: supplied document lacked repository access. Treat external recommendations as hypotheses until actual source and fixtures prove them.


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
