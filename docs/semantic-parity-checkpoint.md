# Semantic navigation roadmap: certification before expansion

As of 2026-12-26. Use the [acceptance matrix](semantic-acceptance-matrix.md) for exact gates and the [engineering handoff](semantic-engineering-handoff.md) for history. [Homerow's guide](https://github.com/nchudleigh/homerow) and [changelog](https://homerow.app/changelog) define the comparison, not a Clickless release claim.

| Scope | Shipped in main source or implemented in the draft | Still required |
|---|---|---|
| Windows baseline | [Main `ce8e7c08`](https://github.com/smresponsibilities/clickless/commit/ce8e7c08db682626e3e8d6063142f56cbe87f14b) contains opt-in UIA hints starting in Move, explicitly armed primary click, submitted name search and scoped scroll. Source integration is not release certification. | Verify the candidate on the current source and finish actual display/input gates before claiming readiness. |
| Windows [draft #43](https://github.com/smresponsibilities/clickless/pull/43) | Alternative click/focus, ranked keyboard search with conservative corrections, direct localized input and bounded readable query previews, safe scroll rediscovery, app name-search exclusions, move-only saved labels for attested packaged apps. | Hosted native runtime, packaged labels and installer receipts passed together on the recorded source. Scroll continuation changes need their own native run; genuine mixed-DPI remains separate. |
| macOS | Grid/pointer support is not semantic navigation. | A native AX provider with trust, foreground, secure input and point checks; independent Intel and Arm evidence. |
| Linux | Grid/pointer support is not semantic navigation. | An independently scoped AT-SPI lane with separate X11/Wayland permissions and native evidence. |
| Out of this Windows certification | No vision capture/runtime, full IME/AltGr, unchecked double-click, or arbitrary unpackaged alias binding. | Design separately, after the current native gates. |


### Keyboard scroll directions on the PR candidate

On a Windows Scroll board (F6 inside hints), choose a direction with **H/J/K/L**
(left/down/up/right), **U/D** (half page), **gg** (top), or **Shift+G** (bottom).
Tab highlights a region; only a separately confirmed Enter or a complete visible
label scrolls it. Once a direction is chosen, letters are labels again. On an
already highlighted and directed region, F3 clears the direction without
scrolling or losing the region, so the next direction can be chosen afresh.
Arrow, Page, Home/End and F4/F5 controls remain available, including layouts
that cannot safely use letter labels. The candidate's Windows fixture uses
J → Enter and F3 → unarmed Enter → D → Enter on a real nested WPF region.
A passing host-side key model is not a native Windows receipt.


## Verified Windows candidate and next parity gap

[Run 51966751559](https://github.com/smresponsibilities/clickless/actions/runs/51966751559) tested GitHub merge checkout `efb22b39aeb5c9f22f4941840547a524623dea1c`, with zero source differences from draft `7db45cd458db6ba7aa6aea145e492792eb760231`. This is hosted Windows evidence, not a release, all-provider, or hardware claim.

| Workflow | What the candidate proved |
|---|---|
| [Labels, search, focus and scroll](https://github.com/smresponsibilities/clickless/actions/runs/51966751559/artifacts/17919461866) | Exact WinForms and Edge choices; deliberate move/click/focus and stale layout/foreground rejection; 50 controls **20/20**, Discover p95 **430.931 ms** and move selection p95 **41.714 ms**, zero benchmark clicks. Nested WPF confirmed offset **16 → 91** only in the chosen inner region; automatic continuation was not observed, so the test used manual refocus. |
| Signed synthetic MSIX | Live package identity, a new process after relaunch, stale edit/wrong build rejected, new edit accepted; duplicate and removed control routes both denied; restored route allowed only a fresh move. |
| [Actual installer candidate and receipts](https://github.com/smresponsibilities/clickless/actions/runs/51966751559/artifacts/17920712737) | Exact-source artifact independently verified, including ZIP SHA-256 `f727dbd46d3b16bb8c0267040cd71923c2ed0d6803d16bcf418dbd985df95b3b`, eight WinUI/GPUI settings trials, PE audit, and real isolated ZIP/Scoop/WinGet direct launch plus uninstall evidence. The [full matrix](https://github.com/smresponsibilities/clickless/actions/runs/51966751559) is separate. |

Homerow's [keyboard guide](https://github.com/nchudleigh/homerow#scroll-with-hjkl-keys-) separates choosing an area from each movement. [Exact native run 51973616385](https://github.com/smresponsibilities/clickless/actions/runs/51973616385/artifacts/17922401237) did that on draft `fae19ada`: ordinary Tab/Down/Shift+Tab traversed real WinForms elements without output until a separate Enter; the nested WPF test kept two successive highlights, then resized the selected region and rejected stale Enter. Only the inner offset changed (**16 → 91 → 166**); the pointer, button events and sibling/outer offsets did not change.

The same source still failed a 320 px action-banner check. The layout defect reproduced on the host: the old partial Left Click banner was too long. The fix keeps the action, partial status, Tab and confirmation/mode cues visible; the action/phase and complete caption matrix now runs locally against the minimum overlay width. A new Windows run is required for the updated draft.

Both [native Windows runtime](https://github.com/smresponsibilities/clickless/actions/runs/51976429669/job/160702950172) and [Windows build, install and test](https://github.com/smresponsibilities/clickless/actions/runs/51976429669/job/160705885630) passed on `ffc789db`. The [latest native artifact on draft `01aad525`](https://github.com/smresponsibilities/clickless/actions/runs/51984451771/artifacts/17926237472) contained distinct Windows proofs, despite its overall failing job:

| Workflow | What the native fixture observed |
|---|---|
| Typo and multilingual search | Native Russian layout offered a Cyrillic adjacent-letter swap after **80.864 ms**. Tab changed only the draft; a separate Enter submitted, the Latin lookalike stayed hidden, and highlight sent no input. The expanded test now requires a separately armed, exact-child click; that extra step still needs a run. |
| Dense search | **12 + 2** disjoint results, 14 independent integral native points, both keyboard edges, and exact final Move with zero clicks. |
| Repeated scroll | Nested WPF **16 → 91 → 166** on separate confirmations; wrong-axis and stale Enter did not scroll; no pointer or button output. |
| Saved labels | Disposable MSIX passed relaunch under a new process and edit; wrong build, duplicated and missing routes were rejected. |
| Follow | First exact click repainted a fresh board with a relocated target and no selected result. The second produced a total of two fixture clicks, but the old exact-point/close assertion timed out. The fixture's 65 px button can yield a fractional managed UIA center; the revised fixture requires integral UIA coordinates, the exact native child/point, and independent down/up/click counts. |

The [next matching native artifact on draft `b061b24b`](https://github.com/smresponsibilities/clickless/actions/runs/51987259283/artifacts/17927541832) passed **both Follow clicks** in nine key gestures: **122.456 ms** from first confirm to fresh labels, **53.474 ms** from second confirm to exact native click and close. Exact pointer delta was **[0, 0]**, and each button got one down/up/click. The board retired on an independent foreign HWND and did not reopen. Cold Discover completed and painted in **223.351 ms** in the daemon trace; the 50-control run completed **20/20**, p95 **415.214 ms**, with no clicks. WPF repeated scroll and packaged aliases also passed again.

The same job still failed the expanded Cyrillic click workflow **before any search or click**, during four native editor keystrokes: one presentation took **495.605 ms**, and only three of four localized paints arrived. The renderer now prepares its font and bounded surface before installing the opt-in keyboard hook, reuses those resources on the same thread, and clears the private bitmap after each paint. The native deliberate-key fixture now waits for each actual paint without retry (burst entry remains a separate test). Its corrected-query click and metrics still require exact Windows proof. These results are separate isolated fixtures, not one multi-app walkthrough.

[Exact native Windows run 51989056922](https://github.com/smresponsibilities/clickless/actions/runs/51989056922/artifacts/17928765239) closed Cyrillic correction-to-click on draft `a7c63a9`: **12 keystrokes / 858.419 ms** in the fixture, including checks and screenshot work. First glyph **37.054 ms**, first submit to suggestion **68.092 ms**, final confirm to exact native click/close **74.703 ms**. No input escaped to the Latin decoy, and no movement or click happened before confirmation. Native runtime passed; this is not a full workflow/release claim. The same native artifact reconfirmed 12+2 ranked navigation, exact pointers, packaged relaunch/edit, and Discover **20/20 at 240.585 ms p95**.

In crowded ranked results, **F3** can now show one result at a time, then return to the page containing the currently displayed rank. It anchors to the current highlight or page start, but resets to Move with nothing selected. Page Up/Down and Tab/Shift+Tab can traverse the isolated ranks. Overflow itself never authorizes a click. A portable regression proves a previously unpaintable badge becomes directly visible only after isolation; the new native six-key inspection and restoration test still requires execution.

Remaining gates: new exact-source native Windows result inspection, the full workflow gate, and physical display proof. **Mixed DPI: NOT RUN (fewer than two usable monitors)**; use an isolated Windows host with two usable displays of different effective DPI, not a simulated layout. [Physical acceptance](semantic-physical-windows-acceptance.md) covers real keys and additional providers. Do not generalize to full IME/AltGr, unchecked double-click, modifier-click chains, vision, or the macOS/Linux semantic providers.

### Independent Hints and Search shortcuts

Homerow documents separate shortcuts for labels and search. The opt-in **F8 Hints / F9 Search** setting keeps F8 as the normal, name-free hint board and opens the search editor directly from F9. Existing Off, F8, and F9 choices are unchanged. The new mode uses the same foreground-scoped discovery and opens the editor only after a fresh correlated result; it does not send a name-read until Enter submits the query or select or click a result automatically. To navigate a search result, use a visible badge or Tab and a separate Enter; deliberately arm the desired click action first. Escape or either activation key closes the active mode. Save in standalone Settings and restart Clickless.

The dedicated Windows acceptance checks both shortcuts in the same session with a saved config, excludes the decoy's badge, and requires independent evidence of one explicitly confirmed native click. It is not a mixed-DPI, full IME, or hardware-input claim.

The first [native F9 run](https://github.com/smresponsibilities/clickless/actions/runs/52240441347/job/161548704521) opened the editor directly and delivered one intended click. Its fixture mistakenly ran a zero-click assertion after the deliberate confirmation. The corrected test retains zero pre-confirmation output, then checks position and the exact intended button down/up/click, zero decoy events, and one aggregate click separately. In the same run, the packaged alias transport refused the missing route, but the older fixture conflated a historical diagnostic count with saved file integrity. The fixture now requires one refusal and recovery in the current native activation and independently records the rule's before/after hashes. Both amended receipts require a new exact-head Windows result.

The [next exact Windows run](https://github.com/smresponsibilities/clickless/actions/runs/52292551839/job/161719678199) passed both amended gates on draft `bb0c3b7`: F9 drew its editor in **62.05 ms** with no earlier query or click, then the separately confirmed target received one down, one up and one click, with zero decoy events. Both packaged-label route mutations got one refused reply, zero successful replies, completed worker recovery and identical saved-rule SHA-256 values. The separate [Discover run](https://github.com/smresponsibilities/clickless/actions/runs/52292551839/job/161719678275) measured **20/20**, no clicks, and **415.418 ms p95**.

### Arm a click after browsing ranked results

On a visible highlighted ordinary or ranked badge, **F1** switches between primary Click and Move while keeping the same page and highlight. It neither moves the pointer nor clicks. A separate **Enter** still does the named action through the existing live UIA and post-hover checks. F1 is not claimed by Clickless in the query editor, saved-label board, scroll mode, or an inactive session. Changing a results page still clears action and focus; no arm or target is transferred to an unseen badge.

The Windows fixture keeps the previous 14-control Move-only proof, then starts fresh, highlights the second result on the last page, arms it with F1 without backtracking, and confirms one click using its independent quiet native point and child HWND. It checks every synthetic button event before confirmation and all decoys after it. The two gestures after highlight are F1 and Enter. The [exact-source Windows run on draft `0774c71`](https://github.com/smresponsibilities/clickless/actions/runs/52339050684/job/161877703421) passed: 12 + 2 controls, F1 repainted the same focus in **56.521 ms**, and Enter delivered one exact-child click in **65.203 ms** with zero decoy button events.

### Follow from name search

Press **F12** on ordinary hints or visible name-search results to enable Follow, **F1** to arm primary click on an existing highlight, and **Enter** to confirm. A verified, successfully delivered click on an eligible non-text control can repaint ordinary hints in the same still-current window. It discards the submitted query, alternatives, rank position, and selection; it does not read names again. The fresh board starts in Move. F6 opens explicit region selection from that board, independently of the old query. Editing the query or changing its results page clears the Follow choice.

The new Windows fixture keeps the prior direct-F9 proof and separately exercises F9 → submit → Tab → F12 → F1 → Enter, one exact click, the formerly excluded control painted on the new ordinary board, a verified Move with no added button events, and separate stale-foreground and moved-control checks after arming live ranked Follow selections. The WinForms Search → Follow case and standalone scoped-scroll case retain separate receipts.

The single-activation WPF journey now starts directly in F9 Search, confirms a provider-identified WPF button via F12/F1/Enter, and uses F6 on the resulting name-free ordinary board. It then uses the keyboard to choose a nested region and confirm three explicit scroll steps, preserves outer and sibling offsets, observes live inner-region resizing, and rejects stale Enter. It requires exactly one physical button down/up/click triplet for the initial action and none during scroll, no pointer movement during scroll, and one explicit name query across the journey. The [matching hosted native artifact for draft `b4697e2`](https://github.com/smresponsibilities/clickless/actions/runs/52345358794/artifacts/18070827945) passed the combined case: one activation, one query, one exact down/up/click, inner offsets **16 → 91 → 166**, and zero outer/sibling offsets or additional button events. F9 to the first scroll board took **1,408.718 ms**, confirmation to the fresh ordinary board **204.073 ms**. Stale Enter did not scroll after geometry changed, and the packaged aliases also passed. The overall runtime job was not green.

Two independent fixture gates still failed on that run. WinForms rendered a correct **d** badge with the Latin target and no decoy once the neutral field was added, but the assertion required a fixed **a**. Decode the actual badge at the target and check decoy absence from that same image. The standalone WPF wrong-axis case logged the refused dispatch and fresh repaint, but its two-image witness did not finish; now require distinct markers for this specific request and one current unhighlighted, decodable badge crop, preserving the independent no-offset/no-output limits. Those amended cases need new native receipts.


### Dense Discover: cached layout, then a native point for one selection

Normal hints now paint from batched UIA geometry and cached provider points.
If a provider omits its cached point, the layout center can place a badge,
but it cannot dispatch input. Only a visible, explicitly selected label may
request a single live point from its retained UIA element. Epoch, foreground
window/revision, runtime ID, and the original visible monitor segment remain
bound to that selection. Move and Focus still use their independent native
checks. Click repeats the point, target and geometry checks after hover.
A missing provider point, changed geometry, or a mismatched reply fails closed.
Saved-label preview can still read its layout; it never resolves a point or
grants output permission.

The 500 ms Discover gate still requires 20 native samples, 50 visible badges
per sample, exact movement and zero clicks. The patch does not claim a new
timing or grant multi-window scope. A new native receipt must confirm
activation and selection timing separately, plus focused and clicked actions.

### Cold Discover still needs exact Windows proof

The [a131f50 Windows semantic runtime](https://github.com/smresponsibilities/clickless/actions/runs/52347244865/job/161905784029) passed the repaired standalone WPF and WinForms Follow cases, the combined WPF case, Cyrillic correction, and saved-label relaunch. The [separate optimized cold timing job](https://github.com/smresponsibilities/clickless/actions/runs/52347244865/job/161905783995) did not reach the warm 50-control benchmark: one cold control reached the root-phase checkpoint in **0.921 ms**, but no traversal checkpoint or real badge arrived before the same 500 ms supervisor deadline. This bounds the fault to the root-resolution phase, not a proved individual hanging API or 50-control sample.

Ordinary discovery now requests only protected-state and control type at the root. Structural roots skip five unneeded enabled/geometry/point/identity properties, without skipping the independent password boundary. If the root itself can be a hint, require its full same-scope evidence and reject role or protection drift before accepting a candidate. All child scans and scroll-root caches keep their existing complete evidence, and selection still revalidates the live target. No 500 ms budget, workload, cold rejection, hot timing threshold, provider-point validation, or receipt rule changes. The next optimized native run needs to prove both cold and warm acceptance again.

### Next Windows witness: destination and closed hint frame

The [e854d0c PR integration run](https://github.com/smresponsibilities/clickless/actions/runs/52377564755/job/162009802101)
reached sample 8 before cursor readback was rejected. This was a failed
journey, not an established warm timing overrun; seven complete samples do
not establish a 20-sample p95. The patch requests a single native physical
move and reads it in the same coordinate space. Wrong or unavailable
readback still fails closed. If the hint window is visible after the move,
the test keeps the failure while retaining the image and frame
classification. The next run must check all 20 full samples (including all
50 visible badges, exact movement, zero clicks and no leftover overlay) and
report the PR commit and actual integration checkout separately.
