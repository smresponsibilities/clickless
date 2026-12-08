# Experimental element hints (semantic targeting)

This is a clean-room Clickless feature inspired by observable Homerow and mousemaster behavior, not a port or dependency on either product. Existing grid and free pointer modes remain unchanged.

## Slice 1 (this draft)
Pure Rust snapshot labeling and prefix selection with bounded capacity, deterministic spatial order, negative desktop coordinates, checked bounds, unique opaque IDs, backspace, no-match recovery, cancellation and generation validation. No native click, scan, hook, new dependencies, settings change, or enabled-by-default feature. Tests are supplied but not executed in the authoring environment (no Rust compiler). Generation is a caller contract, not proof that a live target is still valid.

## Slice 2: first native provider, Windows
Use UI Automation on a dedicated worker (COM lifetime/thread ownership), active foreground window only, bounded traversal, batch cached bounds/control type/enabled/offscreen properties. Do not log names or values, read password contents, or enumerate background windows. Filter visible actionable controls and clip to verified monitor bounds; distinguish actionable containers from nested duplicate controls. Handle elevated/protected windows, inaccessible custom canvas, provider timeouts and empty results by returning to the existing grid without input. Use explicit cancellation and discard late results by generation; never block a keyboard hook. A worker timeout is not guaranteed to interrupt a blocked COM call: bound concurrency and abandon stale results, with a helper process considered if needed.

## Slice 3: integration
Opt-in configurable activation, no default shortcut changes until conflict audit. Integrate separate mode with balanced key suppression and release, Esc cancels, backspace clears prefix, invalid keys don't click, no repeat dispatch. Reuse existing overlay frames where compatible; add collision-aware placement without changing actual target bounds. On selection hide overlay and revalidate foreground window, element identity, current visibility, enabled state, coordinates and hit-test before a single explicit action. If invalid, cancel; do not click stale geometry. No automatic coordinate click after failed or uncertain semantic invocation. No implicit fallback action; user deliberately selects grid. For first release choose one activation strategy and test it; action-pattern invocation and physical pointer placement are distinct contracts. Never silently synthesize an action after an uncertain invocation.

## Slice 4: macOS then Linux
macOS AXUIElement, explicit Accessibility permission, per-provider timeouts, existing coordinate conversion tests and AXPress only when supported. Linux AT-SPI with actual app/compositor capabilities, no blanket Wayland support claim. No OCR, screen capture, cloud calls or ML in MVP.

## Acceptance
Core test, fmt, clippy; fixture-provider race tests (late result, stale focus, permission revocation, duplicates, timeout, empty, repeated key, partial prefix, cancellation); native physical Windows mixed-DPI/multi-monitor app matrix including browser, native settings, Electron, elevated window and canvas; keyboard continues normally after every abort; no capture changes in existing modes. Then repeat provider-specific gates for macOS/Linux. Explicit benchmark and screenshots before marketing support claims.

## Sources
- https://homerow.app/
- https://homerow.app/changelog
- https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading
- https://developer.apple.com/documentation/applicationservices/axuielement_h
- https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/method.Component.get_extents.html


## Review checkpoint — 2026-12-06

Implementation commit: `e19f8c2f17c2f3cc4c2ec81c6861f05bc401378a`. Earlier head a14ceeea79db842e6cfe8b78a0a9e5586d55bd02 failed format check on all four runners in both runs 47580231707 and 47580228430. Ubuntu job 145862763402 provided exact one-line formatting diff. Base run 47580124481 failed Clippy on all four runners; Ubuntu job 145862418422 identified manual_contains in clickless-cli/src/ui/mod.rs:1359. Both changes applied on this feature branch only. New runs 47677218761 and 47677212497 were observed in progress. No local Rust toolchain or physical device available. Not certified.

### What is actually implemented
- Existing fixed-width prefix-free home-row labels and pure HintSession (five tests).
- New hints/lifecycle.rs Controller owns a pending scan, active snapshot, selected candidate; cancellation invalidates all; monotonic generation, caller-provided window/revision and deadline, late replies do not cancel newer sessions, take_revalidated_candidate consumes matching-generation candidate even on mismatch. Six tests written. Caller must supply monotonic time, stable controller ownership, revision invalidation and independently observed identity/geometry. This is not input dispatch authorization.
- Optional semantic-hints feature in platform and CLI; default feature list unchanged. Windows-only opt-in hint_probe.rs uses COM MTA, foreground root/control view walker, conservative control-type list, enabled/offscreen/password checks, positive bounding rect, provider clickable point on enumerated monitor, strict UIA CompareElements hit test. No text or values requested. It reports only aggregate visited/candidate counts. Nodes <=2048, depth <=40, candidates <=729; cooperative 5s budget; CLI supervisor outer 8s process timeout, 3s user focus-switch opportunity. Does not install hooks, invoke, move, click, change config, read names or collect screenshots. The inner worker flag is an implementation detail and should not be used directly (no outer timeout).
- Exact UIA candidate counts, mixed DPI, COM traversal errors, clock/scope contracts, and process termination semantics still need native tests. Bounds/point are distinct; a count is not evidence a center click would succeed. No provider-handle persistence or action revalidation implemented. The current probe intentionally misses many controls (including text entry, nested hits, and custom canvases); no full compatibility claim.

Build after CI is green:
```powershell
cargo build -p clickless --bin clicklessctl --features semantic-hints
.\target\debug\clicklessctl.exe --inspect-hints
```
Switch to a harmless fixture window during the three seconds. This only prints counts. Do not use existing --smoke-output as a substitute: that command sends real input. Do not run an experimental binary against sensitive applications or elevated windows. No new shipping feature enabled.

### External review resources and plan
See [Homerow parity roadmap and independent review packet](semantic-hints-roadmap.md). Keep the PR draft until the provider and runtime gates pass; this commit alone is not a Homerow alternative.

### Formatter follow-up

Implementation runs 47677218761 and 47677212497 completed with Format check failures on all four runners. Job 146169703825 supplied the exact Rustfmt changes applied in the next commit (CLI argument guard, lifecycle constructor/test and Windows probe). No build/test pass is claimed. The roadmap was added in 889cb116. Check the newest exact HEAD, not an earlier run. Native verification remains outstanding.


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
