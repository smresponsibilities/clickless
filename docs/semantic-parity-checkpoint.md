# Semantic navigation roadmap: certification before expansion

As of 2026-12-26. Use the [acceptance matrix](semantic-acceptance-matrix.md) for exact gates and the [engineering handoff](semantic-engineering-handoff.md) for history. [Homerow's guide](https://github.com/nchudleigh/homerow) and [changelog](https://homerow.app/changelog) define the comparison, not a Clickless release claim.

| Scope | Shipped in main source or implemented in the draft | Still required |
|---|---|---|
| Windows baseline | [Main `ce8e7c08`](https://github.com/smresponsibilities/clickless/commit/ce8e7c08db682626e3e8d6063142f56cbe87f14b) contains opt-in UIA hints starting in Move, explicitly armed primary click, submitted name search and scoped scroll. Source integration is not release certification. | Verify the candidate on the current source and finish actual display/input gates before claiming readiness. |
| Windows [draft #43](https://github.com/smresponsibilities/clickless/pull/43) | Alternative click/focus, ranked keyboard search with conservative corrections, direct localized input and bounded readable query previews, safe scroll rediscovery, app name-search exclusions, move-only saved labels for attested packaged apps. | Hosted native runtime, packaged labels and installer receipts passed together on the recorded source. Scroll continuation changes need their own native run; genuine mixed-DPI remains separate. |
| macOS | Grid/pointer support is not semantic navigation. | A native AX provider with trust, foreground, secure input and point checks; independent Intel and Arm evidence. |
| Linux | Grid/pointer support is not semantic navigation. | An independently scoped AT-SPI lane with separate X11/Wayland permissions and native evidence. |
| Out of this Windows certification | No vision capture/runtime, full IME/AltGr, unchecked double-click, or arbitrary unpackaged alias binding. | Design separately, after the current native gates. |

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

The initial hook fixture also failed one cold Discover at its unchanged 500 ms budget. The revised fixture captures the correlated provider phase on that first attempt without retrying or loosening the native deadline. The passing rows above are separate isolated fixtures, not one uninterrupted multi-app walkthrough.

Remaining gates: recheck exact source on native Windows, including the new follow-through fixture. **Mixed DPI: NOT RUN (fewer than two usable monitors)**; use an isolated Windows host with two usable displays of different effective DPI, not a simulated layout. [Physical acceptance](semantic-physical-windows-acceptance.md) covers real keys and additional providers. Do not generalize to full IME/AltGr, unchecked double-click, modifier-click chains, vision, or the macOS/Linux semantic providers.
