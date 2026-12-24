# Semantic navigation: Windows parity checkpoint

This draft is based on the Windows parity branch (#22), not the move-only P0 branch (#32) or main. Activation is still opt-in and starts in Move. It does not enable a feature on a released build.

| Roadmap | Current parity branch | Not yet certified or implemented |
|---|---|---|
| #16 Explicit click | Enter visibly arms Click after opening move hints; a label still requires overlay hide, foreground/geometry validation, and a second check after hover. | Physical mixed-DPI/multi-monitor evidence and native acceptance on this exact change. |
| #17 Name search | F7 opens search, Enter submits. No results now leaves the draft editable; Backspace fixes a typo, F7 clears, and Enter on an empty query restores the original same-window labels. | UIA names are read only during explicit search. The editor accepts 24 ASCII characters, not Unicode/IME; no automatic target choice or stored queries. |
| #18 Scoped scrolling | F6, then select one region and direction. Arrows move in small steps; Page Up/Down and Home/End set larger movements; F4/F5 choose half a vertical viewport. | Continuous scroll and broader native app verification. The extended WPF fixture checks half-page displacement on the selected region; hosted execution is not claimed. |
| #19 Stable custom labels | Core reserves aliases without label collisions. | Persistent app-scoped identity, editing UI, and uniqueness checks across relaunch; not shipped. |
| #21 macOS accessibility | Existing macOS pointer and grid are not a semantic provider. | Native foreground AX discovery and fresh selection verification for Intel and ARM. |
| #20 Vision | No screenshot capture or model is started. | Independent opt-in, on-device-only detection and permission/physical QA. |
| Semantics UI | Overlay shows Move/Click/Search/Scroll controls; all three Windows Settings hosts explain them only on a feature-capable build. | Screen reader and UIA proof for this exact revision, plus wider accessibility and platform review. |

Reference: [Homerow's official changelog](https://homerow.app/changelog). Source feature comparison only, not a claim about Clickless or a measured competitor benchmark.

The updated Windows search fixture still ends with one balanced click on the correct real WinForms button. It now presses a typo first, waits for the no-match UI, asserts zero clicks and no badge, corrects the existing query and verifies the original positive path. Existing run and release criteria are unchanged. No WinGet cause or release acceptance is inferred from this change.


For half-page behavior, see [UIA viewport semantics](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.scrollpattern.scrollpatterninformation.verticalviewsize) and the [WPF provider implementation](https://source.dot.net/presentationframework/System/Windows/Automation/Peers/ScrollViewerAutomationPeer.cs.html). Clickless sends only one verified vertical ScrollPattern request, keeps the horizontal axis unchanged, rejects unavailable/invalid metrics, and never falls back to wheel or repeats.
