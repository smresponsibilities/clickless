# Semantic engineering research register — 2026-12-10

Public documentation reviewed for the expanded playbook. Each row identifies an actionable implication, not a claim that Clickless implements or certifies it. Competitive observations are documentation-only; verify installed Homerow on a physical Mac before parity claims. Official APIs take precedence over issue anecdotes; record versions and revisit changed references before implementation.

| Ref | Source | Engineering implication |
|---|---|---|
| R01 | [Homerow public interaction guide](https://github.com/nchudleigh/homerow) | Separate search and labels-only workflows; scroll region cycling. Compare task completion and key count, not only feature names. |
| R02 | [Homerow changelog](https://homerow.app/changelog) | Editable labels, on-device vision, label themes and shortcut customization are competitor documentation, not observed benchmark results. |
| R03 | [UIA client caching](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients) | Use requested cached properties in bounded batches; avoid redundant root re-cache after a successful combined query. |
| R04 | [UIA threading](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading) | Preserve dedicated COM apartment; avoid synchronous provider work on the hook or UI thread. |
| R05 | [UIA connection timeout](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_connectiontimeout) | Connection timeout is distinct from transaction and cumulative request deadlines. |
| R06 | [UIA transaction timeout](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomation2-put_transactiontimeout) | A per-RPC budget does not bound the entire scan; retain supervisor wall clock and job containment. |
| R07 | [UIA error codes](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-error-codes) | Classify stale element, unsupported, timeout and other errors by bounded reason/HRESULT; retry only explicitly safe read-only transient failures. |
| R08 | [Chromium accessibility architecture](https://www.chromium.org/developers/design-documents/accessibility/) | Browser and renderer processes are separate; window visibility is not evidence of a hydrated accessible tree. |
| R09 | [GetCurrentPropertyValueEx](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getcurrentpropertyvalueex) | Request ignoreDefaultValue; unsupported protection is not false. Never read Value or Text patterns for search. |
| R10 | [GetClickablePoint](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getclickablepoint) | Provider physical point is only one input to verification; actual effects require independent witness. |
| R11 | [Clickable point limitations](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.automationelement.getclickablepoint?view=netframework-4.8.1) | Clickable geometry does not guarantee an action; distinguish inserted input from application effect. |
| R12 | [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) | Inspect inserted count, respect UIPI, check held input and never retry an uncertain click. |
| R13 | [LowLevelKeyboardProc](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) | Hook must remain prompt; return unhandled input through the chain. Test hook loss and recovery. |
| R14 | [SetWinEventHook](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook) | Out-of-context events need message-loop delivery; use them for invalidation, not proof of a valid action. |
| R15 | [UIA ScrollPattern provider](https://learn.microsoft.com/en-us/dotnet/framework/ui-automation/implementing-the-ui-automation-scroll-control-pattern) | Supported axis, view size and scroll percent are provider-defined; large step is not guaranteed to equal one page. |
| R16 | [ScrollPattern.SetScrollPercent](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.scrollpattern.setscrollpercent?view=windowsdesktop-10.0) | Absolute endpoint requires preserving non-target axis and validating supported finite range. |
| R17 | [ScrollPattern.NoScroll](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.scrollpattern.noscroll?view=windowsdesktop-10.0) | Use native untouched-axis sentinel instead of moving both axes. |
| R18 | [UIA virtualization](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-workingwithvirtualizeditems) | Virtualized items may lack live data. Do not implicitly realize hidden items as part of discovery. |
| R19 | [Keyboard input overview](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input) | Physical ownership and text composition are distinct; respect OS input language and focus. |
| R20 | [ToUnicodeEx](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-tounicodeex) | Key translation can alter keyboard state; not a substitute for native IME composition. |
| R21 | [Text Services Framework](https://learn.microsoft.com/en-us/windows/win32/api/_tsf/) | Use an owned, focusable native text-entry surface with proper composition support; do not build a global keylogger. |
| R22 | [Foreground restrictions](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow) | Restoring target focus is not guaranteed; abort rather than force focus or dispatch to a different app. |
| R23 | [Unicode normalization UAX15](https://www.unicode.org/reports/tr15/) | Choose explicit normalization and case-fold policy; test canonical equivalence and preserve original display. |
| R24 | [Unicode segmentation UAX29](https://unicode.org/reports/tr29/) | Edit grapheme clusters and test combined marks/emoji, not byte slicing. |
| R25 | [Automation element identifiers](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-automation-element-propids) | AutomationId is not globally unique. Scope it to app and stable ancestor context, reject ambiguity. |
| R26 | [RuntimeId](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getruntimeid) | Opaque comparison identity, not durable alias key. |
| R27 | [AXUIElement API](https://developer.apple.com/documentation/applicationservices/axuielement_h) | AX uses its own coordinate, ownership and action contracts; do not copy Windows assumptions. |
| R28 | [AX messaging timeout](https://developer.apple.com/documentation/applicationservices/1459345-axuielementsetmessagingtimeout) | Bound per-call time and separately enforce cumulative deadline/process containment. |
| R29 | [AX trust](https://developer.apple.com/documentation/applicationservices/1459186-axisprocesstrustedwithoptions) | Explicit permission; prompt only on user action, cancel on denied/revoked trust. |
| R30 | [AX multi-attribute reads](https://developer.apple.com/documentation/applicationservices/1462051-axuielementcopymultipleattribute) | Evaluate bounded batch retrieval with per-attribute error handling. |
| R31 | [CGEvent tap timeout](https://developer.apple.com/documentation/coregraphics/cgeventtype/tapdisabledbytimeout) | Treat disabled tap as cancellation and recover only when safe. |
| R32 | [ScreenCaptureKit content filter](https://developer.apple.com/documentation/screencapturekit/sccontentfilter) | Limit capture scope to the explicitly permitted window; stop on scope change. |
| R33 | [Windows Graphics Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) | Use OS capture consent/picker and visible indicators. Do not bypass excluded capture. |
| R34 | [Vision text recognition](https://developer.apple.com/documentation/vision/vnrecognizetextrequest) | OCR gives text observations, not verified interactive control authority. |
| R35 | [Rust slice methods](https://doc.rust-lang.org/stable/std/primitive.slice.html) | Check declared MSRV before as_chunks; preserve strict remainder/duplicate/cap validation. |
| R36 | [Actions concurrency](https://docs.github.com/en/actions/concepts/workflows-and-actions/concurrency) | Pending runs may be replaced; avoid speculative pushes and check both semantic branch exemptions and actual event. |
| R37 | [UIA security](https://learn.microsoft.com/en-us/dotnet/framework/ui-automation/ui-automation-security-overview) | Respect integrity and secure desktop; no privilege escalation or UIAccess workaround for acceptance. |
| R38 | [UIA testing](https://learn.microsoft.com/en-us/dotnet/framework/ui-automation/using-ui-automation-for-automated-testing) | Use independent known fixtures and stable scoped selectors; name alone cannot establish identity. |

## Alternatives to evaluate, not preapproved decisions

- UIA root: combined ElementFromHandleBuildCache versus same-HWND ElementFromHandle plus cache, no duplicate successful cache. Measure both with the same workload before choosing; retry only read-only transient failures (R03–R08).
- Click: physical SendInput versus provider Invoke. Preserve current physical-click semantics; an Invoke action can behave differently and must not silently replace a failed click (R10–R12).
- Search: owned native edit with OS composition versus direct virtual-key translation. Prefer native text entry; document intentional focus transition and re-discovery after return (R19–R24).
- Scroll: ScrollPattern small/large/absolute versus wheel events. Keep provider actions and physical wheel modes separately authorized; never fallback after uncertain dispatch (R15–R18).
- Aliases: app + unique stable contextual identifier versus runtime IDs or names. Require user confirmation and refuse ambiguous identities (R25–R26, R38).
- AX: isolated helper with bounded messaging versus in-process provider calls. Prefer isolation if supported by actual signing/permission model, prototype before choosing (R27–R31).
- Vision: OCR versus control detector; compare held-out app families, licensed data and local resource cost; neither may silently grant click authority (R32–R34).
