# Semantic navigation roadmap: certification before expansion

As of 2026-12-26. Use the [acceptance matrix](semantic-acceptance-matrix.md) for exact gates and the [engineering handoff](semantic-engineering-handoff.md) for history. [Homerow's guide](https://github.com/nchudleigh/homerow) and [changelog](https://homerow.app/changelog) define the comparison, not a Clickless release claim.

| Scope | Shipped in main source or implemented in the draft | Still required |
|---|---|---|
| Windows baseline | [Main `ce8e7c08`](https://github.com/smresponsibilities/clickless/commit/ce8e7c08db682626e3e8d6063142f56cbe87f14b) contains opt-in UIA hints starting in Move, explicitly armed primary click, submitted name search and scoped scroll. Source integration is not release certification. | Await the installed release-candidate and actual display/input gates before claiming readiness. |
| Windows [draft #43](https://github.com/smresponsibilities/clickless/pull/43) | Alternative click/focus, ranked keyboard search with conservative corrections, direct localized input and bounded readable query previews, safe scroll rediscovery, app name-search exclusions, move-only saved labels for attested packaged apps. | Hosted native runtime and packaged alias now passed together. The installed release candidate and genuine mixed-DPI remain separate. |
| macOS | Grid/pointer support is not semantic navigation. | A native AX provider with trust, foreground, secure input and point checks; independent Intel and Arm evidence. |
| Linux | Grid/pointer support is not semantic navigation. | An independently scoped AT-SPI lane with separate X11/Wayland permissions and native evidence. |
| Out of this Windows certification | No vision capture/runtime, full IME/AltGr, unchecked double-click, or arbitrary unpackaged alias binding. | Design separately, after the current native gates. |

## Latest verified native Windows candidate

[Run 51955929555](https://github.com/smresponsibilities/clickless/actions/runs/51955929555), [native job](https://github.com/smresponsibilities/clickless/actions/runs/51955929555/job/160638424828) and [downloadable receipts](https://github.com/smresponsibilities/clickless/actions/runs/51955929555/artifacts/17915915564) ran merge checkout `0436630caa7f90fc90a2615059acecf67b73f888`, with zero source differences from draft `68e1075f98cd36fb9f759596e8760d349cc3cbb0`. These are native Windows results on that exact source, not physical-device or release certification.

| Gate | Observed |
|---|---|
| WinForms/Edge, action and layout | Exact native points; all 14 quiet ranked witnesses integral, last highlighted point at **[0, 0] offset** and correct child. Search and no-action guards passed. Stale layout Enter was discarded before the board retired, with zero dialog/target/decoy events; an ordinary following key was delivered. Focus reached the right field once with zero mouse input; foreign scope and the returned retired label could not move or click. |
| WPF and resilience | Separate confirmed scrolls changed only the inner offset **16 → 91**, no outer/sibling/pointer/click changes. A missing verified continuation required manual refocus; automatic continuation is not claimed E2E on this run. Hung provider and **100/100** resource cycles passed. |
| Signed synthetic MSIX and staged production | Verified real process package identity, saved-label relaunch into a new process, stale edit and wrong-build rejection, fresh exact pointer-only move and cleanup. Separately, a non-fixture staged debug build passed Win32 Off/F8/F9/Off settings readback, injected activation rejection and process cleanup. Neither is the release ZIP or a package-manager run. |
| Native timing | 50 controls **20/20**, p95 **418.708 ms**, max **428.032 ms**; verified selection-to-move p95 **40.686 ms**, zero benchmark clicks. Marked fixture hook p99 **32.2 µs** excludes chained hooks. Name-search metadata profile is not end-to-end F7 latency. |

## Remaining Windows exit criteria

1. Read the same run's [release/installer job](https://github.com/smresponsibilities/clickless/actions/runs/51955929555/job/160641018768) and retained artifact. This is separate from staged launch. Verify the exact ZIP and extracted binaries, WinUI/GPUI settings, PE imports, actual local-manifest Scoop/WinGet installs and cleanup. Do not claim public publication from a local-manifest install.
2. **Mixed DPI: NOT RUN (fewer than two usable monitors).** A supported isolated Windows desktop with two usable displays of different effective DPI is needed for exact fresh points on both displays, stale original badge refusal after crossing, no movement on foreground loss, and no unexpected mouse events. [Physical checklist](semantic-physical-windows-acceptance.md) also covers genuine keys, additional providers, sleep/lock and other cases absent from the hosted lane. Do not substitute a simulated geometry check or reuse the owner's active session.
3. Preserve opt-in and fresh target validation. Finish the bounded Windows release scope before designing macOS/Linux providers, full IME or local vision. See [saved labels](semantic-alias-draft.md) for their deliberately narrow app identity contract.

Platform boundaries: [UIA RuntimeId is an opaque comparison witness](https://learn.microsoft.com/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getruntimeid), [AutomationId can recur in different scope](https://learn.microsoft.com/dotnet/api/system.windows.automation.automationelement.automationelementinformation.automationid), [scrollbars can expose independent button children](https://learn.microsoft.com/windows/win32/winauto/uiauto-supportscrollbarcontroltype), and [UIA positions are physical screen coordinates](https://learn.microsoft.com/windows/win32/winauto/uiauto-screenscaling). A visible label is only a choice: foreground, target identity, geometry, action, deadline and post-hover checks still govern output.
