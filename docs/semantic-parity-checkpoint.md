# Semantic navigation: Windows parity checkpoint

This revision integrates the Windows Homerow parity stack (#22, #33–#40) onto `main` alongside #32's WinUI/WinGet CI fixes. Activation is still opt-in and starts in Move. It does not enable a feature on a released build.

| Roadmap | Current parity branch | Not yet certified or implemented |
|---|---|---|
| #16 Explicit click | Enter visibly arms Click after opening move hints; a label still requires overlay hide, foreground/geometry validation, and a second check after hover. | Physical mixed-DPI/multi-monitor evidence and native acceptance on this exact change. |
| #17 Name search | F7 opens search, Enter submits. No results now leaves the draft editable; Backspace fixes a typo, F7 clears, and Enter on an empty query restores the original same-window labels. | UIA names are read only during explicit search. Plain Latin input finds common accented names, but the editor accepts up to 24 scalars, with an explicit F3 code-point fallback. Direct unmodified characters work on layouts that prove the Latin hint keys; dead-key and IME composition are not implemented. Native non-English layout acceptance is pending. No automatic target choice or stored queries. |
| #18 Scoped scrolling | F6, then select one region and direction. Arrows move in small steps; Page Up/Down and Home/End set larger movements; F4/F5 choose half a vertical viewport. | Continuous scroll and broader native app verification. The extended WPF fixture checks half-page displacement on the selected region; hosted execution is not claimed. |
| #19 Stable custom labels | Core reserves aliases without label collisions. | Persistent app-scoped identity, editing UI, and uniqueness checks across relaunch; not shipped. |
| #21 macOS accessibility | Existing macOS pointer and grid are not a semantic provider. | Native foreground AX discovery and fresh selection verification for Intel and ARM. |
| #20 Vision | No screenshot capture or model is started. | Independent opt-in, on-device-only detection and permission/physical QA. |
| Semantics UI | Overlay shows Move/Click/Search/Scroll controls; all three Windows Settings hosts explain them only on a feature-capable build. GPUI and WinUI show a read-only first-run walkthrough. | Screen reader and UIA proof for this exact revision, plus wider accessibility and platform review. |

Reference: [Homerow's official changelog](https://homerow.app/changelog). Source feature comparison only, not a claim about Clickless or a measured competitor benchmark.

The updated Windows search fixture still ends with one balanced click on the correct real WinForms button. It now presses a typo first, waits for the no-match UI, asserts zero clicks and no badge, corrects the existing query and verifies the original positive path. Existing run and release criteria are unchanged. No WinGet cause or release acceptance is inferred from this change.


For half-page behavior, see [UIA viewport semantics](https://learn.microsoft.com/en-us/dotnet/api/system.windows.automation.scrollpattern.scrollpatterninformation.verticalviewsize) and the [WPF provider implementation](https://source.dot.net/presentationframework/System/Windows/Automation/Peers/ScrollViewerAutomationPeer.cs.html). Clickless sends only one verified vertical ScrollPattern request, keeps the horizontal axis unchanged, rejects unavailable/invalid metrics, and never falls back to wheel or repeats.


## First-time keyboard check
1. In standalone Windows Settings on a semantic-enabled build, find **Semantic navigation** in General, review the read-only walkthrough, choose F8 or F9 and restart. In unsupported builds, the walkthrough is omitted. Opening help itself cannot move or click.
2. Open a synthetic two-button window, press the selected activation key, and check the overlay starts in Move. F7 with a wrong name leaves editable search and no active badge; Backspace corrects it. Searching with plain Latin keys for the accented button must reveal only that original badge, not the Cyrillic-lookalike decoy.
3. On the results, Enter explicitly arms Click; selecting the visible target must emit one down/up pair, while typing a hidden label before arming does nothing. The legacy fixture verifies selection/click effects, not a provider's return alone.
4. With a fresh activation, choose F6 and then a direction before choosing a region label. F4/F5 here select a half page. Esc, focus change, or the existing deadline stop semantic mode and release its key ownership. Continuous scroll is still out of scope.
5. Repeat at native scale and high contrast with Windows screen reading. The current cloud build verifies the core workflow copy, local overlay rasterization, and compile checks as reported; it does not certify native host layout, reader announcements, full keyboard composition, or an actual physical first-run.

Canonical matching follows the Unicode normalization forms provided by [unicode-normalization](https://github.com/unicode-rs/unicode-normalization). The fallback strips only common combining marks attached to Latin ASCII bases; it does not transliterate other scripts or normalize compatibility glyphs.


### Optional Unicode fallback in Search
Press F7 to enter Search, then **F3** to type one Unicode code point in hex (for example \`00e9\` for é). Enter **inserts** that one character into the current query; it does not submit the search or arm Click. Enter again in the normal search editor when the query is ready. Backspace edits the active field; F3 a second time returns to the original query without inserting; F7 clears the query; Esc closes without acting. Code-point tokens such as \`u+00e9\` keep the input legible in the existing deterministic overlay. Invalid values, unsafe control/format characters, and overlong queries cannot mutate the draft. No clipboard access, text injection, permission change, or IME claim.
