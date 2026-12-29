# Homerow parity implementation program — 2026-12-09

The owner expanded scope to all six features. Keep the Windows move-only P0 candidate separate; this is a stacked development branch, not an approved release. Current references: [Homerow user guide](https://github.com/nchudleigh/homerow), [changelog](https://homerow.app/changelog), [issue tracker](https://github.com/nchudleigh/homerow/issues). Homerow's query/focus/Return, label-only, scroll area selection, stable editable labels and on-device vision are documented capabilities, not independently measured here.

| Issue | Scope | Status on first parity commit |
|---|---|---|
| #16 | Explicit verified click | Open; native action path not implemented |
| #17 | Accessible-name search | Core ranker and 4 unit tests added; provider, query UI and privacy gate outstanding |
| #18 | Semantic scrolling | Open; native scroll region provider/action not implemented |
| #19 | Persistent editable labels | Windows F11 move-only board for exact packaged app/build and active user; editable local TOML; positive native acceptance pending |
| #20 | Optional vision | Open; capture/model/permission integration not implemented |
| #21 | macOS provider | Open; AX discovery and native integration not implemented |

## Native contracts and sequencing

1. Certify P0 independently. For #16 use explicit Return/selection action policy and a Windows SendInput batch, fresh foreground/geometry check, exactly one click pair and uncertain-delivery handling. No automatic retry, no hidden default change. [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput).
2. #17: keep default discovery text-free; permission-gated name extraction only in explicit search mode, never Value, password/unknown protection, documents or text fields. Index bounded transient data. Core ranking uses Unicode lowercase and deterministic exact/prefix/word prefix/substring; normalization, IME, provider protection and actual runtime UI remain open. [UIA properties](https://learn.microsoft.com/en-us/dotnet/framework/ui-automation/ui-automation-properties-overview).
3. #18: discover nested scroll containers separately, validate each axis and target freshness, use native ScrollPattern, verify actual scroll offsets and focus. No pointer action on uncertainty. [ScrollPattern](https://learn.microsoft.com/dotnet/api/system.windows.automation.scrollpattern). [Homerow layout issue](https://github.com/nchudleigh/homerow/issues/164).
4. #19: stable user-owned aliases scoped to app and fresh unique accessible identity, never durable raw runtime ID or pointer geometry. [Windows saved labels](semantic-alias-draft.md) applies this to an explicit, move-only F11 board. It does not enable global custom shortcuts, unpackaged apps or alias clicks.
5. #21: AXUIElement bounded foreground-only discovery, permission and process isolation, Quartz coordinate conversion, fresh hit testing. Separate macOS Intel/ARM native evidence and physical multi-display acceptance. [AX API](https://developer.apple.com/documentation/applicationservices/axuielement_h).
6. #20: opt-in local vision, explicit window capture permission, provenance distinct from accessible points, no network/persistence, fresh visual evidence and move-only until independently verified. OCR alone is not interactive control detection. [Vision](https://developer.apple.com/documentation/vision/vnrecognizetextrequest).

## Evidence requirements

Use fixed task rubric, 20 repeats, 100-cycle stress, actual cursor/click/scroll counters, matched physical hardware for any competitor latency comparison. Run full existing regression suite and new tests, retain exact-head screenshots and logs. Keep tickets open until native integration and acceptance pass. First core tests are authored, not yet executed (local Rust unavailable); no native functionality claimed from them. No merge or release authorized.

## #16 first native click implementation

Each activation begins move-only. Enter while labels are ready toggles an explicitly displayed click mode; Enter again returns to move. Selection still requires visible badge, current generation, hide acknowledgement, worker verification, daemon-side scope, deadline and no held modifiers. For click, move to the verified point, recheck native scope/point, then use a Windows SendInput pair only if cursor is still exact and no physical button/modifier is held. A partial down-only delivery attempts release only, reports uncertainty, and never retries the click. Other backends fail closed. Added capture/renderer/default-backend unit regressions. Native click counter, stale-hover geometry, physical acceptance, documentation in settings and exact-head compilation remain outstanding. The worker still has no input authority. See Microsoft SendInput documentation linked above.

## #17 first authenticated search path

F7 while labels are ready enters an explicit bounded ASCII search mode; type up to 24 letters/digits/spaces, Backspace edits, Enter submits. The existing authenticated worker reads only explicitly non-password live button/link/toggle/menu/tab names, excluding unknown/protected/text-bearing roles, validates scope/identity, ranks transient names and returns IDs only. Default discovery remains text-free. The daemon narrows its original immutable labels, rejects stale reply, and never auto-selects one result. Search uses existing 500ms IPC deadline; large/provider-heavy searches may fail closed. No app-level exclusion UI, Unicode/IME input, ranking UI or native test evidence yet. Search input is visible only in the overlay, not logged or persisted. New protocol operation is additive; old peers reject unknown kind. Current search is a single submit, not live-as-you-type.

## #18 first nested-region scrolling implementation

F6 in a ready semantic session initiates a distinct new generation that caches UIA ScrollPattern availability, retaining scroll-region geometry and native identity rather than pointer targets. Arrow keys choose direction, displayed before label selection. The selected region's token is one-shot and cannot authorize a move/click. After overlay hide, the authenticated worker rechecks its generation, window, identity, geometry, occlusion, ancestor hit, supported axis and percentage, then issues a single SmallIncrement/SmallDecrement UIA Scroll call. The sender provides a same-machine GetTickCount64 deadline bounded to 500ms, checked before dispatch. A timeout or cancellation after the RPC starts does not prove no action; no retry or wheel fallback. Core direction/end-of-range tests added. Native fixture counters, page/half-page/end commands, continuous scroll chaining, keyboard layouts and actual verification are still outstanding. References: https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationscrollpattern-scroll and https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/UI/Accessibility/struct.IUIAutomationElement.html.

### Cross-mode and post-hover safety follow-up

Click now performs two independent worker verifications under the same original 500ms deadline: PrepareClick retains the generation on first successful check, daemon moves only to that verified point, and final Verify consumes the generation after hover-induced UI changes. No click without exact second verification/current cursor, and repeated preparation fails. Search filtering regression proves hidden labels cannot select and original labels remain unchanged. Modal hook test covers F6/F7/arrow pass-through outside the session, explicit query chars and scroll directions, and balanced releases. Exact-head native execution remains pending. Scroll RPC is the sole explicitly authorized provider action; ordinary discovery/verify/search still do not invoke actions.

### First integrated candidate CI

PR run 48331171719 at 53616a2 passed core/workspace tests and Windows fixture preflight; rustfmt alone failed, blocking native runtime. Applied all 65 exact formatter hunks from job 148399827107 without changing feature logic. Native Windows action/search/scroll compilation and independent interaction evidence still outstanding.

### Native acceptance follow-up

The CI interaction fixture now runs a separate two-button search-to-click scenario, verifies composited badge pixels, unchanged cursor and no click during filtering/hidden-label entry, then checks exactly one actual target click with matching mouse down/up and zero unrelated button clicks. Artifacts are retained separately. The scroll dispatcher now denies read-only fixture scopes, rechecks the cached role and native top-level HWND hit, and rejects held modifiers/buttons immediately before dispatch. These gates are authored, not yet native-certified. Scroll offset isolation still needs a real nested-region fixture. The formatted candidate adfb98a passed fmt, core/workspace and Windows fixture preflights; native runtime was in progress at inspection.

### Native certification follow-up — 2026-12-09

Exact ac52bbb run 48332494051: fmt, core/workspace, fixture preflight, native compilation and semantic/lifecycle unit checks passed. The original move-only fixture failed on its first label discovery (activation accepted; session expired before actual badge); parity scenario was not reached. Startup overlap is a hypothesis, not a confirmed root cause. Added an explicit authenticated worker-prepared marker and initial fixture readiness wait, with separate discovery/verification/search/lifetime expiry diagnostics. The 500 ms action deadline is unchanged. Split fixture build, baseline interaction, search/click and nested scroll into independent CI steps; the latter two execute even if the baseline fails, provided the binary built successfully. WPF nested ScrollViewer oracle checks independently observed physical bounds and actual inner/outer/sibling offsets, using the production foreground worker rather than read-only fixture authority. Tests authored, not yet passed. Microsoft ScrollPattern provider contract: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingscroll ; GetCurrentPropertyValueEx: https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-propertiesforclients ; SendInput: https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput .

### Extended scroll commands and query idle handling

Page Up/Down choose UIA LargeDecrement/LargeIncrement; Home/End use SetScrollPercent with the untouched horizontal axis set to the native NoScroll sentinel (-1.0). Small four-direction scrolling stays unchanged. Endpoint guards and wire decode tests extended. Direction choice and query typing now renew only the active generation's idle deadline; the outer 20-second session cap and all action deadlines remain. See https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationscrollpattern-setscrollpercent and https://www.homerow.app/changelog. The interactive WPF test is explicitly ignored by normal cargo test and selected by CI's dedicated --ignored command. Not yet certified on native Windows. Half-page/continuous scroll and full IME search remain open.

Run 48334078168 at a0a4ffd passed core and Windows fixture preflights; fmt rejected one extra blank line in semantic_worker.rs, now removed. Added idle-renewal regression for expiration and changed worker epoch. No native pass claimed for the new changes.

## Consolidated engineering handoff — 2026-12-10

See [current engineering handoff](semantic-engineering-handoff.md) for exact branch history, refreshed CI failures, actual native evidence, complete parity audit inventory, roadmap and specialist review needs. The earlier chronological entries are historical, not current certification status.

## Expanded audit and implementation package

Read [execution playbook](semantic-execution-playbook.md), [acceptance matrix](semantic-acceptance-matrix.md) and [research register](semantic-research-register.md) before next implementation. Latest native baseline/Edge pass on 28edd013 is narrower than earlier certification because upstream workflow merge removed mandatory gates. Windows Clippy failure confirmed; restore gates and fix lint first. Full status in [handoff](semantic-engineering-handoff.md).

### F7: find controls without typing their whole names

In the Windows hint session, press **F7** and type `wor set` or `ws` for **Workspace Settings**. Space-separated fragments match the beginnings of different words in order; they can skip an intervening word. Initials must match consecutive words, so `ws` is not a shortcut for **Workspace and Settings**. Literal matches remain preferred. This is a filter, not a command: even a single result still requires its visible hint label before the pointer can move.

**F2** erases the last word in the search editor. **Backspace** erases a character, **F7** clears the query, and **Esc** exits. F2 in the F3 Unicode entry clears only its hex digits. F2 is not taken from the foreground app outside a search editor. Nothing is stored; password, text-entry, and document names are still excluded before ranking. Native evidence comes from the Windows parity job, not from Linux unit tests.

### F7: step through ranked matches without typing labels

After searching, **Tab** or **Down** highlights the next directly visible result; **Up** or **Shift+Tab** highlights the previous one. Navigation wraps, skips overflow, and doesn't move the pointer. No result starts highlighted, even when there's only one. **Enter** on a highlighted badge does the shown action (Move by default). For Click, press Enter to arm it **before** highlighting a match. Typing a label still works, and Backspace clears focus if you want to change modes without editing the query. F7 reopens the editor; Esc cancels. Only Shift caught inside an already visible results frame can qualify Shift+Tab. It navigates without moving or clicking. A pre-held or other modifier chord cancels; no modified Enter can invoke a result.

The keyboard path uses the same focus/scope stamp, independently visible badge, hide acknowledgment, exact provider point, HWND/UIA ownership, and post-hover click checks as label entry. The native parity harness tests focus pixels and zero output while browsing, then one balanced click on the independently verified WinForms control. No changes to the discovery deadline or eager provider-point admission. The existing discovery benchmark's 50 live point calls cannot be hidden by admitting unproved bounding-box centers as action-ready badges.

**F3** changes a ranked result board to one result at a time when badges crowd each other. It starts at the highlighted result or the current page's first result, but clears the highlight and resets to Move. Browse with Page Up/Down or Tab/Shift+Tab, then explicitly confirm a directly painted badge. **F3** again shows the full page containing the current rank. Inside the search editor, F3 still opens code-point entry. This does not authorize a click from an overflow list or carry an armed action into the new view.

### Choose the mouse button without leaving hints

In a Windows hint session, **Enter** without a focused result arms a left (primary) click, **F4** arms right (secondary) click, and **F5** arms middle click. The banner names the armed action. Press the same mode key again to return to Move, or select a different mode. Then type a visible label or, in search results, highlight a match and press Enter. Arming never outputs input; every new session still starts in Move. In F6 Scroll mode, F4/F5 retain their half-page meanings.

All three clicks use one native down/up pair, and the selected button is pinned when the visible target is selected. The same overlay-hide, exact provider point, window and target checks, move, and post-hover revalidation all precede the click. Windows swapped-button settings are respected for logical primary/secondary; an observed setting change before injection cancels. If only the down event is accepted, the runtime sends only the matching release, and never retries the click. No second click is batched: the first could change the target, so double-click remains out of scope. See [Win32 mouse button terminology](https://learn.microsoft.com/en-us/windows/win32/learnwin32/mouse-input) and [Chromium's physical injection mapping](https://chromium.googlesource.com/chromium/src/+/HEAD/remoting/host/input_injector_win.cc).

The existing native WinForms scenario now counts left, right and middle events independently on an actual target and a decoy. It requires no output when arming and exactly one matching pair after a separate label. The platform-independent tests separately cover swapped mapping, release-only partial delivery, stale armed actions, and the preservation of scroll and keyboard ownership.

### Focus a text field without moving the mouse

Open Windows hints and press **F10** to arm **Focus**, then choose a directly visible label. In search results, you can instead highlight a match and use Enter. F10 again returns to Move; starting the next session still defaults to Move. Once focus is accepted, type normally. Clickless neither types for you nor moves or clicks the pointer. Search still excludes password, document and edit names; use the visible unfiltered hint to select a text field.

The daemon hides the overlay and independently checks provider-point provenance, native window ownership and the same selection before sending a one-shot action. The worker checks the original generation, live focusability, point/geometry, focus scope and deadline, then calls [UIA SetFocus](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-setfocus). A successful receipt requires an [independent native focus readback](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-getfocusedelement) of that exact element, not just a successful call. There is no fallback click, text injection or retry. A provider can reject focus or perform a side effect before a timed-out call returns; Clickless cannot undo it. Native execution is a required separate check, not implied by compiling the Windows target.

### Continue scrolling without restarting hints

Press F6, choose a direction, and type the visible region label. Once the native step is confirmed, Clickless rediscovers the same foreground window and paints new labels. Pick a fresh label to scroll again. Change direction first if needed; the current direction stays visible. F4/F5 still choose half-pages. Stop on Escape, a focus change, an unavailable target, a failed scan, or the original time limit. There is no continuous motion while holding a key.

Each label selection consumes its generation. An acknowledgement can start read-only rediscovery, never a second scroll. The next step still requires a newly displayed, separately chosen label and fresh exact native action checks. Chains stop after at most 12 confirmed steps and never extend the 20-second session. The independent WPF fixture checks two steps through the real keyboard hook, different directions, fresh rendered labels, unchanged neighboring offsets and cursor, and Escape. Cross-compiling is not native evidence.

### Fix a typo in the middle of a search

The F7 editor now shows a caret. **Left/Right** move by a whole character, **Home/End** jump to either end, **Delete/Backspace** remove the next/previous character, and **F2** erases the preceding word without deleting the suffix. F3 inserts the validated code point at the caret. Its hex composer still edits at the end of its own field. The normal Enter is a separate submit; editing cannot run a search or trigger a hint.

The editor uses [Unicode extended grapheme boundaries](https://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundaries), with the pinned segmentation library already in the workspace lockfile. The query stays within the same 24-scalar cap; no new text is copied, recorded or read from applications. Long previews preserve the caret and complete code-point tokens. This adds editing to the explicit Windows query, not IME/AltGr composition, native Unicode rendering, or collection of protected names. The real WinForms scenario separately verifies that an in-place correction does not invoke or submit before Enter.

### F7: bounded provider eligibility and a measurable search receipt

Explicit Search asks UI Automation for a fresh single-element batch of runtime ID, role, enabled state and visibility. It does not prefetch names or values. A provider that cannot fill the batch uses the existing current-property checks; contradictory evidence is never retried. Every eligible name still needs a current, explicitly non-password result immediately before it can be read. The unchanged foreground, identity, deadline and visible-selection checks still apply. See [Microsoft UI Automation caching](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients).

The native WinForms search fixture now records batch, fallback, protection and name-read counts plus worker elapsed microseconds in `parity-search-profile.json`. It never records query or accessible name strings. This measures explicit F7 Search, not F8/F9 Discover; it is not a native timing result until the fixture runs on Windows.

### Direct keyboard layouts without changing the foreground input queue

Semantic hints no longer select implicitly from an English language ID. The foreground thread's actual Windows key map must provide the nine visible hint letters (`asdfghjkl`) on their ordinary unmodified virtual keys. Layout changes invalidate the session, including an already highlighted result. Layouts without this Latin mapping never guess by physical position; see the keyboard-only tour documented below.

F7 accepts direct unmodified letters/digits, supported OEM alphanumerics and numeric keypad digits. For example, French AZERTY's unmodified top-row 2 can type `é`; the same key on US QWERTY types `2`. Translation happens outside the global hook and does not attach to another process, activate a keyboard layout, call a stateful composition translator, or write text to the foreground app. Non-character, punctuation and dead-key outputs do not change the draft; F3 remains available for explicit Unicode code-point entry. Shifted text, AltGr, dead-key composition, and IME candidate selection are not included. Queries remain transient and only Enter submits.

The existing native WinForms parity fixture includes a French keyboard round trip and a layout change before selection, gated to an isolated runner. Cross-compilation and syntax checks are not a native pass. [Microsoft GetKeyboardLayout](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getkeyboardlayout), [VkKeyScanExW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-vkkeyscanexw), [MapVirtualKeyExW](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-mapvirtualkeyexw).

### Browse dense F7 results without selecting off-screen badges

A twelve-result page gives later-ranked controls room for directly visible badges. **Page Up/Down** changes the current ranked subset when there is more than one page, and **Home/End** jumps to the first or last page. These keys do not scroll or act on the foreground application. The same labels remain assigned, but only badges on the painted current page may be selected. Each new page clears the pending label prefix, focus and armed click/focus action; it starts in Move. Tab or Shift+Tab first highlights a currently visible result and a separate Enter requests its displayed action. [Windows keyboard navigation guidance](https://learn.microsoft.com/windows/apps/design/input/keyboard-interactions).

The native WinForms fixture now checks a 12/2 split of 14 independently located target controls, no pointer/click output when turning pages, then Move instead of the Click armed on the previous page. It still requires an exact-head Windows run for certification.

### Faster placement for dense, already verified badges

Starting at 150 targets, Clickless uses a bounded tile table to find nearby badges. It still tests actual rectangle collisions, uses the same ordered anchors and visible labels, and leaves native point and foreground verification unchanged. Small result sets and unusually large or widely separated monitor layouts stay on the linear path. Mixed negative-coordinate and crowded layouts are checked against the exact linear result, including overflow order.

Reproduce the local placement-only benchmark with `cargo test --locked -p clickless-core --release --lib compare_badge_layout_strategies -- --ignored --nocapture`. On the tested Linux host, for 729 targets the placement p50 was 1,039.61 → 122.12 µs on the spread case and 224.42 → 119.96 µs on the crowded case. At 50 targets the index was not faster, so small frames keep the old path. These are not UIA provider-call or native activation timings. The Windows fixture now logs only layout time, frame-cell and overflow counts separately from the existing overlay-paint timings.

### Keep the native point budget for controls with verifiable identities

A candidate without a valid cached session-local UIA RuntimeId cannot become an actionable badge. Discovery now rejects it before calling the dedicated clickable-point API and marks the scan partial. The existing cap of 64 live point calls, privacy boundary, and verification deadlines are unchanged. A modeled run with 50 unusable IDs followed by 50 valid candidates spends zero calls on the former and leaves enough budget for the latter; this is a call-count test, not a native timing claim. Runtime IDs are still opaque and never persisted ([Microsoft documentation](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getruntimeid)).

When UIA supplies a live physical point in a different monitor segment from the inferred center, discovery recomputes the visible segment from the original control bounds. It rejects window-exterior points, monitor gaps and occluders. Nothing moves unless the existing exact live identity, bounds, provider point, focus, and native hit checks agree. This models seam and negative-origin cases locally; real mixed-DPI desktop acceptance is still outstanding. [UIA physical-coordinate contract](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-screenscaling).

### Locate a native Discover miss without another benchmark run

CI's independent **Windows / native 50-control Discover timing** job uses the optimized fixture build, not a shipped package. It binds the clean workflow checkout, staged binary and launched process image. One independently verified cold singleton activation and exact move on the same foreground window is recorded separately as `discover-cold-readiness.json`, before adding the other 49 controls. The warm phase still requires 20 distinct successful activations and exact moves with zero clicks and computes the nearest-rank activation p95 below 500 ms. The 256 KiB acceptance receipt contains the oracle witnesses; the same unabridged provider/daemon diagnostics are uploaded separately as `benchmark-50-discover-diagnostics.json`, bound to the same checkout and executable. A cold readiness failure stops the job and is retained; it is neither retried nor counted among the warm samples. The existing isolated WinForms 50-control benchmark retains the failing attempt in `benchmark-50-controls.json`, alongside successful samples. It does not retry the failing activation or change the 500 ms Discover budget, the all-50-badge screenshot oracle, or the independent exact-move and zero-click checks. The daemon records dispatch, correlated reply/rejection, and presentation; the worker records scope/root/collection/revalidation checkpoints plus cumulative time for returned root, cache, child-cache and live clickable-point calls. A trace stops at the last observed checkpoint if the supervisor terminates a blocked worker. Sampled checkpoints do not identify the exact in-flight call or prove the cause of a timeout; the separately recorded pixel-oracle stage still determines whether all 50 badges actually appeared.

Only the fixture build and the timed 50-control section enable this marked trace. There are at most four sampled checkpoints per RPC class per attempt and bounded separate daemon/worker files; no query, title, window/control identifier, pointer position or raw provider error is exported. Per-phase time is elapsed monotonic time in the recording process, not a sum of independent clocks. Receipt aggregation runs after the timed sections; recording checkpoints is additional fixture work and old/native timing comparisons should state its presence. [Microsoft UIA provider transaction timeout](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_transactiontimeout) and [Windows high-resolution timing](https://learn.microsoft.com/windows/win32/sysinfo/acquiring-high-resolution-time-stamps) describe the distinct provider and elapsed timing contracts.

### Browse the entire ranked query with Tab or arrows

In Windows F7 results, **Tab/Down** now move forward and **Shift+Tab/Up** move backward across page boundaries rather than wrapping the current twelve matches forever. At the outer ends they wrap across the result set. Page Up/Down and Home/End remain direct jumps with no automatic focus. Crossing a page resets Click/Focus mode and any typed label prefix; the next painted, directly visible badge is highlighted in Move mode. If a crowded page has only overflow labels, it highlights nothing and Enter does not select a result; continue browsing or narrow the query. A separate Enter after the painted focus is required, followed by the existing native target and foreground checks. No names are newly read or persisted. See [Windows keyboard interactions](https://learn.microsoft.com/windows/apps/develop/input/keyboard-interactions).

The independent WinForms parity fixture now crosses a 12/2 split in both directions, observes the real highlighted pixels, and requires an unchanged pointer and click counter during navigation. The existing page-jump and exact-move controls stay in place. Native tests require an isolated Windows run.

### Optional mixed-DPI native acceptance lane

Run the full acceptance only in a **disposable GitHub Actions Windows desktop** with two active extended displays already configured at different scales. The hosted draft CI capability check is separate: a single display, mirrored monitor handles, or identical measured DPI cannot pass. [Run 51991268136](https://github.com/smresponsibilities/clickless/actions/runs/51991268136/job/160750069999) observed fewer than two usable monitors and recorded **NOT RUN**, not a mixed-DPI pass. [GitHub's runner reference](https://docs.github.com/en/actions/reference/runners/github-hosted-runners) does not specify a mixed-DPI desktop. If an isolated, explicitly authorized runner with genuine display paths is available, run the strict command below without the hosted prerequisite-absence option. Do not set the isolated-runner marker manually on a live desktop. The fixture does not change Windows display settings or inject input into other applications.

From the clean checked-out commit on that runner:

```powershell
$sha = git rev-parse HEAD
cargo build -p clickless --no-default-features --features semantic-hints,test-fixture-target --locked
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$exe = (Resolve-Path '.\target\debug\clickless.exe').Path
$binary = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLowerInvariant()
$evidence = Join-Path $env:RUNNER_TEMP 'semantic-mixed-dpi'
powershell.exe -NoProfile -STA -File .\crates\clickless-cli\tests\fixtures\semantic-interaction.ps1 -Executable $exe -Evidence $evidence -MixedDpiOnly -ExpectedSha $sha
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
python scripts/check_semantic_mixed_dpi.py (Join-Path $evidence 'mixed-dpi-result.json') --expected-sha $sha --expected-binary $binary
```

The lane measures [GetDpiForWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getdpiforwindow) and distinct [MonitorFromWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-monitorfromwindow) witnesses on the same owned per-monitor-v2 HWND. It compares two fresh visible badge moves with separate UI Automation clickable points, rejects the old badge after moving that same window to a different monitor/DPI, and requires no move or mouse-button events when an owned decoy steals foreground. The saved checkout and executable hashes identify the test inputs; one cannot substitute for the other. This proves a real monitor/DPI transition, not a provider point spanning a seam, and does not certify other apps, scaling combinations, or packaged aliases. Keep the JSON and synthetic screenshots (or the first failing stage) for exact-head review.

### Undo or redo a query correction without reopening hints

In the Windows F7 text editor, **F4** undoes a draft edit and **F5** redoes it. Both restore the text and its exact Unicode grapheme caret. The latest 16 edits remain available during this explicit session, even after a no-match retry. Moving the caret or pressing a key that makes no text change does not erase Redo. Typing or deleting after Undo starts a new history branch. The separate F3 hex composer keeps its own input; accepting one scalar makes one undoable draft edit.

These keys do not submit, select, move, or click. Enter must still be pressed separately after editing, and an actionable result still needs a visible badge or acknowledged highlight plus the existing live checks. The short history is discarded with its explicit session; it does not store provider names or use the clipboard. Outside F7, F4/F5 keep their existing click-arm and scroll meanings. See [Windows keyboard guidance](https://learn.microsoft.com/windows/apps/develop/input/keyboard-interactions) and [Unicode grapheme boundary rules](https://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundaries).

The WinForms fixture checks two Undo steps restore a no-match query and two Redo steps restore the intended target only after a separate Enter, without pointer motion or clicks during editing. Native execution on an isolated Windows desktop is still required.

### Accept a conservative swapped-letter suggestion

If an explicitly submitted F7 query is one ASCII word of 4–24 letters and finds nothing, Clickless can offer one adjacent-letter swap. It only does so on a complete scan when exactly one swap matches a whole eligible control-name word on exactly one target. The existing Latin-accent fallback still finds names like `Tést`; a similar-looking letter from another script does not match. A normal result always wins, and an ambiguous, partial, multiword, or ordinary no-match query is not corrected. The worker skips this optional pass once native name collection reaches 350 ms; the existing 500 ms supervisor deadline is unchanged.

**Tab** on the visible offer only edits the draft (F4 can undo it). A **separate Enter** searches again with fresh eligibility checks. No badge, pointer action, or target selection comes from the offer. The worker replies with only a swap offset and its ephemeral witness, never the matched name; the displayed correction is reconstructed from the letters already typed. This follows the separation between a suggestion and user acceptance described in the [W3C manual-selection pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/) without claiming a web accessibility role for the native overlay.

The WinForms fixture covers typing `tset`, a text-only offer, no worker request or pointer action on Tab, and an explicit fresh search yielding only the intended button. It still needs an isolated Windows run for native evidence.

### Reject renamed F7 results before action

A foreground app can reuse the same accessible control and coordinates while changing the name that a query found. Selecting a filtered badge now re-reads just that control's live name, after confirming its current role, identity, and explicitly non-password status. An unavailable or different name closes the selection with “result changed / reopen hints”; start a fresh search. Click repeats this after pointer positioning: a late rename can therefore prevent the click after the pointer has already moved. The existing geometry, hit, scope and deadline checks remain in force; this is not an atomic guarantee against a change after verification.

Only short-lived keyed fingerprints of matched names live in the authenticated worker. They never enter the wire reply, log, settings or durable storage. The verification receipt must echo the exact selection mode and the post-hover verification must match the prepared selection. Clearing the query returns to ordinary name-free hints. See [Microsoft UIA property retrieval](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-propertiesforclients) and its [element identity guidance](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-usefortesting).

The isolated WinForms fixture renames its own synthetic control without replacing it, independently observes the same RuntimeId/point, and checks no pointer move or button input on the previous search match. It then reruns the standard positive search-to-click flow. This native fixture has not yet executed on this revision.

### Scroll a visible region without typing its label

After F6, **Tab** or **Shift+Tab** moves the amber highlight among the painted region badges, in visual order. Choose the direction or distance with the existing scroll keys. **Enter** scrolls the highlighted region once only when a direction is shown. You can choose the direction before or after highlighting. The direction keys and traversal themselves don't move the pointer or scroll the app. Typing the badge still works.

After a successful scroll, Clickless refreshes the regions. The direction remains. If the same region can be verified in the new scan and its badge paints visibly, it gets a fresh highlight; press Enter again for one more scroll. Otherwise press Tab to choose a new badge. Neither a held Enter nor refreshing the screen acts. The selected fresh badge still passes the existing independent native scope, geometry, current direction and deadline checks. See [Windows keyboard interactions](https://learn.microsoft.com/windows/apps/design/input/keyboard-interactions) and the [native ScrollPattern API](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nn-uiautomationclient-iuiautomationscrollpattern).

The isolated nested WPF fixture checks actual amber pixels, unchanged independent viewport/cursor/click counters during traversal and incomplete activation, and two separate verified scrolls on the same inner region. It has not been run natively on this revision.

### Change direction at a scroll boundary without restarting

At an exact edge, or when a selected region does not support the chosen axis, the F6 board refreshes and says why nothing moved. Choose a new direction and fresh region badge. The old direction, highlight and selection are gone. Pressing Enter alone cannot reuse them, and the blocked attempt still counts toward the original session limit.

Clickless only keeps the session open after the worker proves **no provider action ran**. It requires an exact 0/100 percent endpoint or a non-scrollable axis paired with UI Automation's -1 sentinel, plus the usual live scope, identity and deadline checks. Invalid or contradictory metrics, provider errors, lost foreground or uncertain dispatch still close the session. There is no wheel fallback or automatic retry. See [Microsoft's Scroll control pattern contract](https://learn.microsoft.com/windows/win32/winauto/uiauto-implementingscroll) and the [WPF ScrollViewer provider implementation](https://source.dot.net/PresentationFramework/System/Windows/Automation/Peers/ScrollViewerAutomationPeer.cs.html).

The isolated WPF fixture now asks to scroll up at the top and left in a vertical-only region, checks both typed no-dispatch receipts and unchanged independent offsets/cursor/button counters, then proves real scrolling resumes without a new activation. Windows native execution remains pending.

### Repeat on the same scroll region only after a fresh match

A successful scroll consumes the old selection. Clickless compares only the next complete scan of the same window, process lifetime, foreground revision and displays. It requires one matching provider identity, the same role and geometry, and a live answer from the old object. These are short-lived UIA witnesses, not persistent IDs. See [Microsoft's RuntimeId](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getruntimeid) and [CompareElements](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation-compareelements) contracts.

In [the prior native WPF run](https://github.com/smresponsibilities/clickless/actions/runs/51966751559/artifacts/17919461866), offsets moved only in the chosen inner area, but two fresh scans took **151.911 ms** and **108.225 ms**. Both had already exceeded the old 100 ms cutoff before re-identification could begin. Optional reads now use the existing supervisor deadline and shorter [UIA connection](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_connectiontimeout) and [transaction](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_transactiontimeout) timeouts only during the comparison. They start only if time remains for both checks and the reply. No extra RPCs run for the initial board, after a blocked attempt, or when identity, geometry or timing is ambiguous.

A verified and directly visible region is highlighted after refresh; each additional scroll still needs a separate Enter and a fresh action guard. Otherwise choose a new badge. [Native run 51971855733](https://github.com/smresponsibilities/clickless/actions/runs/51971855733/job/160688598453) moved the selected region and painted its fresh board in **157.289 ms**, but did not retain the highlight with the initial 40 ms setting. UIA-v2's maintainers [report a 50 ms floor](https://github.com/Descolada/UIA-v2/wiki/03.-UIA-main-class#properties). The revision now requests and reads back 50 ms or less before either optional call, reserves that time inside the same outer deadline, and verifies restoration. [Native WPF evidence at `fae19ada`](https://github.com/smresponsibilities/clickless/actions/runs/51973616385/artifacts/17922401237) recorded two verified continuation offers and rejected the third when the actual region widened. Pixel readback, independent offsets **16 → 91 → 166**, and zero extra output confirmed the sequence. [The later native control](https://github.com/smresponsibilities/clickless/actions/runs/51976429669/job/160702950172) confirmed that both 40 ms requests were rejected, leaving original 200/350 ms values unchanged. The bounded 50 ms readback and restoration passed.

### Exclude an app from Windows accessible-name search

Create `%LOCALAPPDATA%\clickless\semantic-search-privacy.toml`:

```toml
version = 1
exclude = ["KeePass.exe", "Private Workspace.exe"]
```

Use the executable name from Task Manager's **Details** tab, not a window title or path. Matching is exact and case-insensitive; this first version accepts up to 32 ASCII executable basenames (letters, numbers, space, dot, underscore, hyphen, ending in `.exe`). All applications sharing one basename are excluded, not just a particular installation. No file or an explicit `exclude = []` preserves ordinary behavior. Invalid, unavailable or oversized settings disable name search rather than silently dropping the exclusions. An exclusion does not disable ordinary name-free labels, F6 or F11.

The Windows worker checks the file before collecting any F7 names and before re-reading a selected result, including after hover on Click. With a nonempty exclusion list it resolves the foreground process's executable with a creation-time witness; unknown names or identities fail closed, and foreign/unknown embedded UIA providers are omitted. If it observes changed rules, it discards the pending result. Changes apply to the next query or verification without restart. This is not a hard boundary against an app deliberately masquerading by renaming its executable, and an update cannot retroactively cancel an already in-flight name RPC. It is a local text setting, not yet exposed in Settings; neither paths, configured names nor query text enter diagnostics. Sources: [QueryFullProcessImageNameW](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew), [GetProcessTimes](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes), [UIA property access](https://learn.microsoft.com/windows/win32/winauto/uiauto-propertiesforclients).

The isolated WinForms fixture derives the actual foreground process name independently, verifies excluded search produces no actionable badges or collection receipt while ordinary hints still paint, removes exclusion for a positive query, then adds it before Click to verify no pointer move or mouse-button events. Local parser and Windows build evidence are not a native execution receipt.

### Let an app keep its Windows semantic hotkeys

Create `%LOCALAPPDATA%\clickless\semantic-activation-ignore.toml` with `version = 1` and
`exclude = ["MyGame.exe", "RemoteSession.exe"]`, then restart Clickless. This is
separate from name-search privacy. An ignored app receives the original semantic
hotkey press and release; Clickless does not open a board, collect accessible names, or dispatch semantic input.
Legacy non-semantic shortcuts are unchanged. Match Task Manager's **Details** executable name exactly (case-insensitive),
up to 32 ASCII basenames ending in `.exe`. Remove the file or set `exclude = []` and restart to restore the default.
Malformed or unreadable configuration disables semantic activation without disabling legacy shortcuts.

With a nonempty list, a window whose process cannot be verified keeps its keys.
After a foreground switch the first press can also pass through while Clickless checks the new process.
That press is never replayed or taken over on repeat. No names, titles, or executable paths are written to the log.
This is a local shortcut setting, not an executable trust list.

### Browse visible hints without typing their labels

On regular layouts, **Tab/Down** and **Shift+Tab/Up** now browse the standard board in visual order, without entering F7 or typing a badge. **Enter** confirms the visibly highlighted action. Before highlighting, Enter still only arms left click; Move is the default and ordinary label typing still works. Saved labels remain move-only.

The [WinForms native receipt at `fae19ada`](https://github.com/smresponsibilities/clickless/actions/runs/51973616385/artifacts/17922401237) observed focus pixels on two independent controls, no pointer or button events during traversal, and a separate Enter hitting the exact provider point. Partial boards preserve the action, Tab and confirmation cues in the smallest supported status row. The full caption matrix now runs locally; the new draft still needs native verification.

### Keep working in the same window after a click

On ordinary Windows hints or a visible name-search result, **F12** toggles **Follow** for this session. Explicitly arm and confirm a primary click as usual. A successful click on a verified non-text control can reopen fresh labels in the same still-current foreground window. The new board always starts in **Move**, with no selected badge, old label prefix, or carried-over name query. When browsing search results, changing the results page or opening the editor clears Follow. To click again, explicitly arm, choose the fresh badge and confirm. F12 turns follow-through back off.

This does not replay a click, follow focus to another window, retain a text or saved-label board, or run after right clicks, middle clicks, Focus, or a failed delivery. Each refreshed board gets its own target checks and still uses the original session's clock: at most four refreshes within the 20-second session. The Windows fixture independently moves a second button before the first click and requires actual new label pixels, two separate confirmations, exact positions and exactly one mouse-button pair per button. The first [native run](https://github.com/smresponsibilities/clickless/actions/runs/51982456954/job/160722151709) reached exact pre- and post-hover verification, then closed the worker before fresh discovery. The revised worker retains one time-limited, next-generation **read** only after successfully verifying an eligible click. It still retires on Move, Focus, failure or scope loss. The revised native fixture now reports time from first Enter to fresh paint and from the second Enter to exact click and overlay close, and checks that crossing to another window never reopens the board. This new run is pending.

### Browse Windows hints when the layout has no direct Latin label keys

Clickless can now open hints on a stable layout where the nine printed label letters have no exact unmodified keys. **Tab/Down**, **Shift+Tab/Up** highlight a directly visible ordinary badge, in its visual order; **Enter** on the highlighted badge requests the displayed action. Move is the default. To click instead, arm the action before highlighting. In scrolling, arrows still choose direction and only Tab/Shift+Tab browse regions. F11 saved labels, where available, remain move-only. A layout change still cancels rather than carrying a highlight or key mapping across.

No letter acts as a guessed physical label on the fallback board. A typing key outside the explicitly opened F7 editor goes to the foreground app normally and closes hints without movement or clicks. Traversal excludes overflow entries and only an acknowledged paint can precede selection. The same fresh scope, target, geometry, action and post-hover checks apply. This is not IME/AltGr support; F7 only accepts direct characters it can prove and also has its explicit F3 code-point editor. See [GetKeyboardLayout](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getkeyboardlayout), [VkKeyScanExW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-vkkeyscanexw), and [Keyboard interactions](https://learn.microsoft.com/windows/apps/develop/input/keyboard-interactions).

The isolated WinForms fixture confirms a real Cyrillic keyboard layout without exact Latin label mappings, observes actual badge and focus pixels, checks that a key in a familiar Latin position cannot dispatch, then verifies a fresh Tab plus separate Enter with exact cursor and unchanged mouse-button counters. It restores the original layout. Native execution is separate from local host tests, static PowerShell checks, and Windows compilation.

### Repair one adjacent-letter typo in Russian Cyrillic

On a complete native search with no matches, Windows can now offer one same-alphabet swap for plain Russian Cyrillic. The result must be a whole word of exactly one eligible control. Mixed-script text, combining sequences, ambiguous matches and protected controls do not offer edits. The suggestion is reconstructed solely from the typed text. **Tab** edits the draft and **Enter** separately searches again. Neither chooses a badge or dispatches input.

The native WinForms fixture types a transposed query on a real Cyrillic layout, verifies a readable text-only suggestion, observes no second provider request or motion after Tab, and confirms only the real Cyrillic control appears after a separate Enter. A Latin lookalike remains excluded. This proof is pending on the updated revision.

### Type direct non-Latin letters into Windows name search

The explicitly opened F7 editor can now accept unmodified letters from a layout such as Cyrillic even if those virtual keys would otherwise look like A–Z. The confirmed native layout translates that key without mutating the keyboard buffer. A single valid character is accepted only if a reverse lookup proves it belongs to the very same key with no modifiers. Dead keys, composition, ligatures, unexpected characters and ambiguous mappings remain out of scope. This does not add IME or AltGr. Unicode feedback is described in the native-preview section below.

Enter submits; neither typing nor result highlighting performs a desktop action. No name is read before the explicit submission, no app-specific exclusion is relaxed, and any layout change still closes the modal session. The non-Latin ordinary-hint board still does not treat these letters as label shortcuts. See [ToUnicodeEx](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-tounicodeex), [VkKeyScanExW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-vkkeyscanexw), and [MapVirtualKeyExW](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-mapvirtualkeyexw).

The isolated WinForms scenario types unmodified Cyrillic into F7, checks that the app, cursor, and provider-name collection stay unchanged until Enter, and uses visible badges and an independent UI Automation oracle to distinguish the intended Cyrillic target from a Latin-only decoy. Those native checks require a Windows execution; local modeling and cross-compilation do not certify them.

### Read the non-ASCII query while you edit

Windows uses readable system glyphs for supported Latin accents, Cyrillic and Greek in the explicitly opened F7 draft. The caret stays at the editor's logical grapheme boundary; the title and shortcuts are unchanged. This is a bounded left-to-right preview, not full writing-system shaping: other scripts, missing or oversized glyphs, and unusable native rendering keep the existing code-point preview. No provider name, search-result badge, geometry, pointer action, input permission or foreground window changes.

The GDI renderer first proves the glyphs exist and the text fits. It draws into a private bitmap without reading the desktop. Only an opaque, inset query row can accept the grayscale mask; colored, blank, clipped or invalid masks leave the deterministic raster fallback untouched. Microsoft documents [font glyph indices](https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-getglyphindicesw), [text bounds](https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-gettextextentpoint32w), [DIB synchronization](https://learn.microsoft.com/windows/win32/api/wingdi/nf-wingdi-createdibsection), and [layered windows](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-updatelayeredwindow).

The isolated Cyrillic WinForms workflow now captures only the verified daemon-owned opaque query row, checks the actual composited compact glyph extent, and still checks that typing did not submit, leak to the test app, or dispatch any desktop action. Native runtime has not been established by cross-compilation.

### Explicit, independently checked double-click

This local stack adds an opt-in double-click operation to an already painted
ordinary or ranked hint. Focus a hint with Tab, press **F2** to arm, then
press **Enter** separately. F2 in the name editor still erases a word.
Escape cancels; changing the selection disarms. Saved labels, Scroll,
protected text controls and Follow are not new double-click entry points.

The pointer is positioned only once. Each tap is preceded by a fresh check
of the same provider target, active foreground, input desktop, root and
window geometry. The second tap is bounded by both the original action
deadline and the Windows double-click interval. It is not delivered if
the cursor, physical button mapping, capture ownership, or target no longer
match. If the first tap was already delivered and the second becomes
unsafe, there is no retry or rollback of the first; the user sees a
passive notice. No modifier or mouse button is intentionally held between
the two separate native down/up pairs.

The exact Windows fixture requires one real WM_LBUTTONDBLCLK message, no
decoy output or held button, and no second tap when the first changes the
target geometry. Compiler and model proof are not a native pass. Modified
click and drag remain outside this stack: they need input ownership and
abort designs backed by independent native evidence.

### Scoped physical Control-click candidate

Highlight an ordinary or ranked result, arm primary with F1, hold the physical
left Ctrl key, and press Enter. The modifier is never synthesized or released
by Clickless. A release observed during pending verification stops the
attempt. Releasing before confirmation disarms the painted result: bare
Enter closes it without sending app Enter or clicking; F1 can re-arm it. Windows does
not provide an atomic physical-key-state query and input insertion; keep Ctrl
held until the click lands. A fresh same-window provider
point, uncaptured native hit, exact cursor readback, and original deadline
still apply. Shift/Alt/right Ctrl are not added, nor is drag. Follow, saved
labels, scrolling and text/password targets do not get this action.

The exact-image WinForms fixture drives nonce-tagged `keybd_event` through
Windows, enabled only for the isolated fixture executable. It does not
simulate a physical keyboard as evidence. It checks actual button
`MK_CONTROL` down/up bits and that the driver still owns Ctrl after the
click. It also checks that release before Enter sends no dialog Enter or
mouse output, that release or foreground loss with a pending receipt
sends no pointer/button output, and that the legacy free-move tap did not
fire. Native execution of this fixture is required; a physical-input
production run remains independently unproven.


### Two-target selection preview (no drag output)

The local preview model can record two distinct painted targets without arming
the regular action controller. Explicit confirmation starts one 500 ms
budget that includes hiding the overlay. The two exact provider points must
then be freshly verified in the same window/generation with independent
native hit and occlusion evidence. A held button, Escape, foreground or
pointer revision change, stale receipt, or an out-of-range span ends the
preview. The terminal value exposes only target IDs. This deliberately has no
native dispatch or user hotkey: the mouse-button ownership and cleanup
protocol for a genuine drag is not established.

`semantic-homerow-stack.ps1` runs the two existing native WinForms action
fixtures independently from the same immutable binary and checkout and rejects
stale hashes, incomplete receipts, and mismatched native button messages.
`-SelfTest` checks synthetic receipt and PR ancestry contracts only. No
physical keyboard or drag proof may be attributed to these results.

The dedicated Windows evidence workflow only accepts the same-repository
`proof/homerow-native` draft #45 based on `main`. It does
not wait for another CI job, does not package a release, and uploads only
receipts and fixture evidence. The combined receipt binds the runner attempt,
GitHub's immutable test merge and actual parents, its tree (which must equal
the pushed head tree), and the immutable executable digest. It records the
event base separately and rejects an advanced merge base unless local Git
proves it descends from that event base. Ordinary repository CI still applies
to drafts independently. Do not merge the evidence draft.


### Scoped dash and numbered scroll regions

In an undirected Scroll board, Shift+H/J/K/L chooses one large native step
in that direction; it does not scroll until Enter confirms a visibly
highlighted region. If a direction is already set, F3 reopens the chooser.
F2 opens a numbered board for the first ten directly painted regions in
top-to-bottom, left-to-right order (1–9, then 0). A number highlights its
region and returns to the normal Scroll board. A missing number clears the
previous focus; Enter while the numbered board remains open does nothing.
Escape cancels. The provider still revalidates the original foreground,
region, axis, and deadline; no pointer move, wheel fallback, or click is
added.

The Windows-only draft proof runs `semantic-scroll-chain.ps1 -ShortcutsOnly`
in a separate step from double-/Control-click using the same immutable
staged executable. Its receipt binds both PR parents, the actual checkout
tree, run attempt, and executable hash. Tagged Windows keyboard injection
and independent WPF offset/pixel observations check that an unused number
and Escape followed by Enter produce no scroll, then a fresh selection and
Enter move only the chosen region by one viewport. This is not physical
keyboard proof. Earlier native runs are not proof of these new shortcuts.

### Inspect a label with Tutor

On the ordinary Windows labels board, Tab to highlight a visible label and
press **F3**. Tutor shows only a generic role (such as button or link), or
“protected field.” It does not ask for a provider name, read an app's text
or value, move the pointer, or arm an action. Enter, Tab, and ordinary
mode keys are inactive while this help panel is open. F3 returns to
ordinary Move labels without the previous highlight; Escape cancels.
Search keeps its Unicode and density controls, and Scroll keeps its
direction chooser.

The staged-image direct-search fixture checks one modal
presentation on held F3, zero output or provider-name reads, independent
native overlay geometry, and return to unarmed labels. The tagged driver
does not establish physical-keyboard proof.

### Choose what F8 opens

In standalone Windows Settings, choose **F8** for name-free labels first,
or **F8 Search first** to open the empty name editor immediately. Save and
restart Clickless as for other semantic shortcut changes. In TOML the new
value is `semantic_hotkey = "F8-search"`. Off is still the default. Existing
F8, F9 and the combined F8 Hints / F9 Search setting do not change. Opening
Search does not read names or act on a control; Enter still submits an
explicit query. In Search-first mode F9 belongs to the foreground app.

### Return from name search to ordinary labels

In the search editor, **F10 Labels** discards the draft (including undo and
the Unicode composer) and returns to the name-free board in the current
foreground window. From results, use **F7**, then **F10**. The revealed
labels do not carry the old highlight, result filter, Follow, or click mode:
a new selection is required, and the default action is Move. This switch
does not ask for application text, use a cached search query, or extend
the overall session. Escape still cancels, and F10 on the regular labels
board retains its normal Focus binding.

The Windows direct-search fixture checks the mode round trip using the
staged fixture image, one activation, actual pointer/WinForms observations,
and the provider-call count. It then reaches a previously filtered control
only after a fresh Tab/Enter selection.

The hosted-only native `semantic-interaction.ps1 -SearchFirstOnly` fixture
uses the actual persisted config and a separately staged image. It checks
one visible editor on held F8, one clean return on held F10, both F9 edges
at the native app, and stale F10 after foreground loss. No provider names,
pointer movement or button messages are allowed in this lane. The #46-only
Windows job checks it beside Tutor, ignored-app bypass, and the established
Left-Ctrl flow on one staged executable, under independent fixture sessions.
Native execution of this updated candidate remains a separate gate.

### Shift-click one focused ordinary label

Tab to an ordinary label, press **F1** to arm primary click, then
**Space** to choose Shift-click. Hold **left Shift** and confirm with
**Enter**. This scope rejects right or mixed modifiers and never generates
a keyboard down or up. Leaving the mode, losing the foreground, or
releasing Shift early cancels authorization rather than sending a plain
click. Keep ordinary Shift-Tab and dash scrolling outside this mode.
The isolated Windows fixture checks both native MK_SHIFT mouse messages,
one driver-owned keyboard pair, early release and actual foreground
loss; the driver is nonce-tagged synthetic, not physical keyboard proof.
Alt, real drag and cross-window dispatch are not part of this change.
