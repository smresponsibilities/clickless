## Release assets

Ticket: tested Windows/Linux/macOS distribution archives and draft-only release workflow.
Red: main CI run 47115096701 failed Clippy (manual_contains). Green/native: pending actual CI and native runs. See docs/release-assets.md for release gates and next action. No tags or public release created.

## v0.1.3 release distribution gate

Red: no public release; historical prepublication source differs from draft rebuild; Debian paths absent from exact main tree despite merged #12. Change: same-run candidate installation and Debian build, draft byte readback, regression fixtures. CI/native results pending; see docs/release-v0.1.3.md. Do not tag or publish before owner/native release approval.

## Semantic navigation / Homerow parity

Start with the [compact certification roadmap](docs/semantic-parity-checkpoint.md) for the current main, draft and native evidence boundaries. The [engineering handoff](docs/semantic-engineering-handoff.md) is historical, not an instruction to open another parity branch. Keep release gates intact.

## Windows semantic controls: ignored apps and read-only Tutor

Native-open. The earlier two-target preview is already in the exact base, and it has no native drag dispatch. This follow-up adds exact executable-basename exclusions for semantic activation and a read-only F3 Tutor on a focused ordinary badge. Ignored applications keep both halves of F8/F9 and a held key cannot be captured mid-repeat. Switching foreground resets the known executable; the callback reads only the validated foreground owner, and discovery verifies process creation identity again. Tutor reveals only a coarse cached role, never a UIA name/value, and exits without restoring earlier action authority.

The native WinForms ignore case uses the fixture process's actual basename in different case, then swaps in two valid near-matches and restarts the same exact daemon image to verify normal F8 and F9 return. The Tutor case verifies protected/no-output presentation and a clean modal exit. Both native cases must still run on an authorized isolated Windows host; local tests, cross-compilation and PowerShell parsing do not satisfy that gate. No new CI or release action has been taken.

## Windows Search-first default and return to labels

Off and the existing activation values are unchanged. Standalone Settings can save F8 Search first (TOML `F8-search`) and apply it on restart; F9 remains available to the native app. Before this change the one-key F8 profile could only start with ordinary labels. Held F8 cannot activate twice; leaving Search with F10 discards draft and previous action state. Neither operation requests names, trusts expired scope or restores a selected token.

The isolated `-SearchFirstOnly` fixture covers the persisted profile, held F8/F10, F9 passthrough and stale F10 after a real foreground change. Local CLI/config/lifecycle/receipt checks and Windows cross-checks are separate from this native fixture, which is not yet run. Keep the exact #46 head intact while this local stack is being prepared; no drag dispatch or new workflow was added.

## Ticket 028 follow-up: unreadable default profiles

The normal startup path treated any false `Path::exists()` result as first run. A missing profile environment or dangling settings link therefore selected **unpaused** defaults. A broken parent-directory link also made the original `clicklessctl --check-config` exit 0. In a disposable Linux profile the rebuilt old CLI (0cfdcb2b) exited 0; the new CLI exited 1 on the identical link, preserving it.

Daemon startup now uses the same strict optional read as validation and offline GPUI settings. Only a genuinely absent default config gets the normal first-run behavior. Read/parse/location errors produce a paused startup plan or a visible error in the editor/validator. A valid symlink still resolves normally. No change to global input dispatch, WinGet launch, security policy or the release gate.

Locally: `cargo fmt --all --check`; `cargo test --locked -p clickless --no-default-features --lib --test cli --test startup` (5 library, 5 CLI, 3 startup passed). Executed the real CLI against the broken directory link as above. Native GUI and installed-Windows validation are separate and not claimed. Keep this fix stacked until those acceptance checks run; do not replace the in-flight WinGet evidence for #22.

## Windows F7 quick-find (#17, after the #42 integration)

F7 now filters by ordered word fragments or adjacent initials. It never picks a target automatically. F2 replaces the last query word without leaving the session; in hex entry it clears only the digits. All output still requires the independently visible label, the existing generation and native checks. Neither UIA collection scope nor the default hotkey changed.

Baseline ce8e7c08 failed the new “wor set” regression: no IDs instead of two. On the feature branch, 271 locked Linux core tests passed, including deterministic ordering at 729 candidates, privacy exclusions, accents and mistaken word order. Rustfmt, strict core Clippy and the parity workflow inventory self-test passed. The Windows GNU target compiled all platform targets with semantic-hints and test-fixture-target, including the keyboard-hook tests. The revised real WinForms test asserts that editing and submitting a single match do not move or click; a separate visible label is still required. No interactive Windows desktop on the Linux test host: this acceptance scenario, keyboard feel and mixed-DPI display remain native-open. No release, full Homerow parity or CI pass claimed.

## Native Discover timing evidence (#43)

Red: the existing 50-control artifact dropped the first failed sample; success-only provider metrics could not distinguish a cold request, blocked/aborted UIA work, or a correlated reply with no visible frame. Keep the original timing and failure semantics. Green locally: the receipt classifier checks complete, interrupted, stale, ambiguous, missing, incomplete-presentation, impossible-timeline, and over-budget evidence. The fixture records actual independent pixel and movement stages plus bounded, generation-correlated provider/daemon checkpoints, with no product diagnostics or authorization change. Next: run the exact Windows fixture on an authorized isolated desktop and retain the first failure receipt; do not claim native Windows acceptance from cross-checks.

## Continuous F7 ranked navigation (#43)

Red: Tab/arrow traversal wrapped inside the current page, requiring a separate paging chord to reach lower results. The new dense navigation regressions failed against the prior head before implementation. One navigation step now focuses a currently visible badge or crosses to a new Move-only page, and the new visible edge gets focus only after the frame succeeds. Overflow-only pages have no action target; queued Enter before paint is rejected. The WinForms oracle now checks real focus pixels for backward and forward traversal across pages, without moving or clicking. Native exact-head execution remains open.

## Independent optimized Discover gate (#43)

Red: [Windows job 160750069999](https://github.com/smresponsibilities/clickless/actions/runs/51991268136/job/160750069999) completed 5/20 in the previous combined debug fixture. Sample 6 reached a provider checkpoint at 495.335 ms, with 178.808 ms in child collection and 298.146 ms across returned live-point calls; it never painted all 50. This is provider work near the existing deadline, not proof that compiler optimization will eliminate the miss.

The same WinForms geometry, badge-pixel test, exact move, zero clicks, and 500 ms native deadline now run in their own Windows job from the release-profile fixture. The independent receipt reader requires 20 complete samples and activation p95 below 500 ms. The failed trial, partial samples, and stage remain in the artifact; no sample is retried. The broader hook/lifecycle job retains its other assertions. No product point, time, geometry, or input guard changed.

[The first isolated release-profile run](https://github.com/smresponsibilities/clickless/actions/runs/52058381867/job/160965618023) failed before any completed sample. Its generation-1 provider spent 136.550 ms resolving the cold root and 166.206 ms on child collection before the first live point. It returned only 32 live point calls by the 447.458 ms checkpoint and reached the unchanged deadline before any complete frame. The isolated job had accidentally timed the first cold provider activation as a warm trial. It now separately proves a real, visible singleton activation and an exact move before the same WinForms provider's 20 dense trials (regular worker retirement and reauthentication remain unchanged). This restores the documented warm measurement, not a claim that the previous warm tail is fixed.

Native-open: observe the exact-run cold and warm receipts; diagnose any remaining measured provider bottleneck. Mixed DPI remains separate: the same earlier runner reported fewer than two usable monitors; no virtual display or substituted DPI is used.

## Native mixed-DPI acceptance lane (#43)

Red: the ordinary one-monitor WinForms oracle could not certify the same foreground HWND crossing displays with genuinely different DPI. The opt-in fixture requires two distinct usable monitor handles and different native DPI on the same process-owned HWND, then checks two fresh exact moves, stale-badge rejection after the transition, and foreground loss to an owned synthetic decoy. No new product input logic, display changes, launch permissions, or hosted jobs. Native execution requires a disposable mixed-DPI Windows desktop; a missing or not-run receipt is not a pass. Run the independent receipt reader against the exact clean-source and executable hashes when that desktop is available.

## Bounded F7 undo and redo (#43)

Red: F7 could edit a typo but did not support undoing a correction or redoing it after a no-match retry. F4/F5 now restore a bounded local text-and-caret history only while editing a query. Existing armed click and scroll shortcuts outside the editor, action verification, and separate Enter submission remain in place. Five core regressions cover grapheme caret, no-op/branching behavior, the 16-edit cap, Unicode insertion, and unchanged search eligibility. The native WinForms test also distinguishes an undo-restored non-match from a redo-restored match after separate full submits. Run the exact-head native case when an isolated Windows desktop is available.

## Explicit F7 swapped-letter offer (#43)

Red: a submitted adjacent-letter typo returned to the editor with no help. The new bounded fallback runs only after strict ranking returns nothing on a complete scan. A unique swap and verified in-scope witness can display a text-only offer; Tab only edits the local typed draft, a fresh Enter queries again, and the live input gates remain untouched. Ran Linux ranking, presentation and wire regressions plus Windows target and fixture checks. The actual native WinForms offer/accept/submit sequence is not yet run.

Local release microbenchmark (729 synthetic name entries, 21 interleaved pairs of 20 iterations): no-match p95 was 0.48 ms strict vs. 0.81 ms with the optional offer for short names, and 1.38 vs. 2.83 ms for approximately 210-byte names. This measures Rust ranking only, not native UIA or the keyboard-to-frame deadline.

## Revalidate names on F7 selections (#43)

Red: UI Automation can keep a control's ID and bounds while changing what its Name says. An F7 match can temporarily be stale; ordinary labels must still be text-free. Require a fresh protected-and-scoped name read against the selected result's short-lived witness, including after hover before clicking. This does not replace any existing runtime ID, focus, geometry, deadline, or explicit-action check.

The same-ID rename and visually equivalent changed-text regressions went red before implementing the witness comparison. The authenticated worker holds only two keyed fingerprints per matched ID for the current discovery and accepts neither new query suggestions nor an unqualified post-hover request as a named selection. Closed search can return to name-free labels; no text enters verification IPC. The native WinForms oracle checks that the same runtime ID and point still expose the renamed synthetic button, then reads independent pointer/button counters. No Windows desktop was available for native execution. Locked Linux core (306) and CLI/library/startup (16), extracted exact-source privacy/receipt tests (four distinct plus two core repeats), and the PowerShell/workflow/mixed-DPI receipt gates passed. Windows production and fixture targets separately compile; these are not runtime receipts.

## Keyboard selection of native scroll regions (#43)

Red: after F6 the only way to pick one of several independent scroll areas was to know its badge letters. Tab was passed through and could close the modal. Extend the existing owned Tab/Shift+Tab flow to directly painted scroll badges. Direction and focus are independent, Enter requests one existing native verified scroll only after both are visible, and a successful operation invalidates the selection before fresh discovery.

The original hook (with a dormant test-adapter flag) failed the owned Tab test. The final hook passes separate Tab/Enter ownership, held and reverse chord, and rediscovery negatives. Renderer tours covered exact forward/reverse painted order on two negative-origin monitor rectangles, dense overlap and overflow exclusion. Ran 308 locked core tests, 16 Linux CLI/startup/library tests, ten extracted hook/ownership/direction tests, strict Clippy and both Windows GNU compile gates; parsed all 18 PowerShell fixtures and verified the existing receipt readers. No isolated native Windows desktop was available. Next: run the exact-head WPF offset/pixel fixture and the independent WinForms, packaged-label, keyboard, mixed-DPI/focus and Discover gates on a supported isolated desktop, not the owner's active session.

## Recover from a proved native scroll boundary (#43)

Red: an explicit scroll that reaches the edge, or a vertical-only region selected for a horizontal scroll, closes the whole F6 session. Preserve focus, identity, scope, and deadline validation. Only a typed, worker-proved pre-dispatch no-op can recover through a fresh generation; ambiguous metrics and native dispatch failures must still close. No old badge, alternate action, or automatic repeat may be carried forward.

The red regression reproduced the old terminal response for a legitimate Windows NoScroll axis. The exact-match codec now distinguishes trusted edge/axis no-ops from native errors, and the runtime consumes the original token, budgets the attempt and paints a new unarmed generation. Local evidence: 310 locked core tests, 16 CLI/startup tests, 11 extracted scroll/ownership/cap tests, strict Clippy and both Windows GNU compile gates. PowerShell parsed 18 fixtures, with existing Discover/mixed-DPI and workflow inventory controls green. The real nested WPF case for both no-ops plus two verified later effects is authored, not natively executed. No changes to the owner desktop or hosted CI.

## Redacted alias edit and preview diagnostics (#43)

Red: reference to an editable rule by aggregate count or generic invalid reason leaves no clue which row to fix. Preserve privacy and the move-only gates. Show original numbered rows, bounded outcome codes, and parse line numbers rather than echoing selector data. Re-read rule bytes before returning a validated preview or activating a saved label.

The old console reproduced a bare LabelConflict. The actual CLI now gives stable original rule ordinals or a TOML line number and retains the same exit status, untouched file and redaction. Windows preview returns bounded reason codes only; no incomplete route sweep can arm a board, and newly observed edits invalidate live evidence. Local gates: 312 locked core tests, 18 CLI/startup/library tests, strict Clippy and both Windows GNU target builds; 18 PowerShell fixtures parsed with workflow and receipt controls green. The positive packaged relaunch/edit and live numbered-preview cases still need a supported isolated native Windows desktop.

## Repeat scrolling on a freshly re-identified region (#43)

Red: after every successful one-shot scroll, the user has to find the same scroll region again. Preserve a highlight only from corroborated fresh discovery of the same region and require a separate new Enter for each movement. Never carry the consumed selection token forward; blocked/uncertain dispatch, mismatched scope, changed region or unpainted badges are not continuation evidence.

The local red continuation case now accepts only an immediately following complete snapshot with exact scope and region, and rejects stale/changed/clickable/invalid replies. A locally retained provider object only proposes a visual highlight, and is dropped once read. The same 500 ms action and session caps, readiness, cancellation, user input ownership and native hit checks remain. Local: 314 locked core tests, 18 CLI/startup/library tests, strict Clippy and both Windows target checks. Parsed 18 PowerShell scripts and passed the workflow/Discover/mixed-DPI receipt controls. The nested native WPF flow records a verified fresh highlight separately from manual fallback; neither native result has been executed at this head.

## Windows name-search privacy exclusions (#43)

F7 reads a bounded versioned policy from `%LOCALAPPDATA%\clickless\semantic-search-privacy.toml`. When configured, the authenticated worker checks the actual foreground executable and process creation witness before collecting UIA names, skips foreign or unknown providers, and checks the live policy again before re-reading any selected name. Normal name-free hints and the existing action validation remain independent. Invalid settings, unavailable identity, and observed rule changes fail closed without exposing rule values in diagnostics. See the setup, supported matching and race limitations in [Homerow parity](docs/semantic-homerow-parity.md#exclude-an-app-from-windows-accessible-name-search).

The isolated WinForms native assertions cover excluded query, ordinary hints while excluded, recovery after removing an exclusion, and changing policy between an actual query and its armed Click. Native runtime verification remains separate from host tests and Windows cross-compilation.

## Keyboard-only hints on non-Latin Windows layouts (#43)

A stable Windows layout that cannot supply the ordinary unmodified Latin labels now has a Tab/arrow tour of directly painted ordinary badges; no physical-position letter guesses. Enter after a fresh visible highlight uses the existing native verification pipeline. The existing search/scroll, saved move-only, layout-change cancellation, and assigned modifier protections remain. This does not add IME composition. The isolated WinForms Cyrillic positive/no-letter-dispatch fixture is authored, not yet certified; see [Homerow parity](docs/semantic-homerow-parity.md#browse-windows-hints-when-the-layout-has-no-direct-latin-label-keys).

## Direct non-Latin letters in Windows F7 (#43)

An off-hook, non-mutating `ToUnicodeEx` fallback is used only for unmodified A–Z virtual-key slots that cannot be proven to represent Latin letters. It accepts one valid mapped character only after a strict, modifier-free round-trip through `VkKeyScanExW`; invalid, dead-key, multi-character, or unverified responses do not change the query. The exact existing activation, focus/layout, name privacy and native output rules remain. The WinForms Cyrillic-vs-Latin F7 test is authored and still requires isolated Windows execution; see [Homerow parity](docs/semantic-homerow-parity.md#type-direct-non-latin-letters-into-windows-name-search).

## Readable non-ASCII Windows F7 draft (#43)

For Latin accents, Cyrillic and Greek, the explicit query editor now uses a checked native grayscale glyph row inside the existing non-activating window. Other scripts, missing glyphs, non-grayscale or blank masks and text that does not fit keep the original code-point preview. This is presentation only: no provider names, actions, focus or target geometry are involved. The isolated WinForms native pixel oracle is authored and requires an actual Windows run; the pure mask tests independently check unchanged bytes outside the inset and refuse bad or transparent input.


## #43: scroll directions and supported zbus backport

At 02f20bec, scroll-mode H/J/K/L were interpreted as hint letters even while
no direction was armed. The directional keys now choose a scroll command only
in the visible direction chooser; they cannot invoke a region on their own.
The exact-parent [native Discover job](https://github.com/smresponsibilities/clickless/actions/runs/52349838353/job/161914683496)
timed out before sample 3 painted all 50 badges. Its three warm traversal
receipts spent 292–324 ms on 50 live point lookups. This input change does
not clear that timing gate, nor does it broaden native point authorization.
The [audit](https://github.com/smresponsibilities/clickless/actions/runs/52349838353/job/161914356468)
now recognizes zbus 5.19.1 as patched for RUSTSEC-2026-0724; the lockfile
updates only zbus and zbus_macros. Native Windows and hosted CI are distinct
from the Linux core tests, key-state replay and Windows cross-target checks.

Local PR candidate verification:
- cargo-audit 0.23.0, RustSec database `9cf119a0fb78a6366f6b65fe71e6a8bdee3d52e8`:
  parent lockfile exited 1 for RUSTSEC-2026-0724, zbus 5.19.0; candidate exited
  0, zero vulnerabilities and nine unmaintained-package warnings. No exception.
- `cargo test --offline --locked -p clickless-core`: 330 passed, one existing
  ignored. Rustfmt, strict core Clippy and all-target Windows GNU Clippy with
  semantic-hints,test-fixture-target passed. Five host replays used the actual
  key-state functions (including Shift ownership, repeats, and layout fallback).
- PowerShell parsed the updated WPF fixture; the Discover validator rejected
  all 17 negative receipts and the semantic workflow inventory self-test passed.
  Real WPF scrolling, installer, and visible 50-control timing on this revision
  still need their native jobs. Do not infer full workflow parity.

## #43: defer WinForms provider points until selection

The exact failing Windows Discover receipt (52349838353 / 161914683496)
spent 292–324 ms on 50 dedicated GetClickablePoint calls across the first
three warm scans. The existing root refinement and prepared worker remain.
Ordinary discovery now makes no dedicated live point call. A cached point
can still place a badge; otherwise its bounded layout is explicitly marked
unresolved, never authorized for Move, Click, Focus, or a click continuation.

The point-resolution message only upgrades the exact retained candidate
inside its original visible segment. It neither moves nor mutates input.
The daemon independently checks scope/phase and accepts a one-shot reply
for the original selection. The normal worker and daemon geometry/identity
checks remain, including live provider recheck after hover for Click and
the independent HWND hit check before Focus. The original 500 ms selection
deadline applies to all phases. A provider failure or a changed point,
identity, geometry, protection, window or selection does not substitute a
center or another target. Older wire versions reject the upgraded protocol.

Native follow-up: run exact-head cold readiness and all 20 physical-pixel
50-badge samples with zero clicks and matching Move. Compare both activation
and selection latency; then check Hover→Click, Focus, Search and saved-label
relaunch on the exact Windows build. Cross-checks alone do not close these
gates. Mixed-DPI and new drag/modifier/double-click behavior were not widened.

## #43: distinguish a rejected cursor read from a lingering badge

The [first failure on the e854d0c PR test merge](https://github.com/smresponsibilities/clickless/actions/runs/52377564755/job/162009802101)
was not a 500 ms overrun. The 50th badge had painted at 172.543 ms in sample
8. The daemon rejected immediate cursor readback, the fixture later saw the
exact point, and the no-overlay assertion failed. Only seven of 20 samples
completed, all between 162.620 and 224.201 ms, with zero clicks. The job built
merge checkout 23649df (tree 0deb0e17; only README differed from e854d0c's
tree). The [native keyboard job](https://github.com/smresponsibilities/clickless/actions/runs/52377564755/job/162009801952)
passed Search, Follow, nested WPF scrolling and the saved-label relaunch on
that same integration checkout. This does not identify why the immediate
reader disagreed and is not proof of a branch-head build or physical mixed DPI.

Cursor output now uses a matched pair of Win32 physical-coordinate calls.
One verified selection may issue one move; no missing, different, or late
read becomes permission to move again or to click. Scope and the original
deadline still apply after readback. The error stays visible but passive.
The fixture distinguishes residual benchmark badges from another overlay on
failure and retains a screenshot; both violate the no-overlay success gate.
The receipt labels PR event head, actual integration checkout and tree, and
binary SHA separately. The 20/20 validity, zero output and p95 gate is
unchanged. Warmed local regression and cross-target checks are distinct from
the still-open native Windows measurement; do not infer the historical
cause from the API change alone.

## #43: WPF half-page witness and native macOS prerequisites

Held locally at the owner freeze. [52475312143](https://github.com/smresponsibilities/clickless/actions/runs/52475312143)
tested merge checkout 0862cde against PR head 845f5ee. Discover passed
20/20, 50 painted badges and no clicks, at 225.396 ms activation p95.
The blocking RustSec check also passed. Neither gate was changed here.

The [standalone WPF job](https://github.com/smresponsibilities/clickless/actions/runs/52475312143/job/162336776343)
advanced its one-shot scroll and fresh focused badge to step 2, then rejected
the measured half-page at the independent offset assertion. The lower-level
provider test passed 16 → 91 → 16 and the same-binary combined journey
passed 16 → 91 → 166. The standalone failure receipt did not retain the
offsets or measured viewport, so it does not establish a stale percentage,
wrong key, duplicate action, or rendering race. Runtime review found a
consumed continuation anchor, a capped continuation budget, release-cleared
key ownership and new live position reads for each half-page. None is being
changed on an unproven diagnosis. The fixtures now retain offset/viewport
measurements alongside the failure, prove a held Enter still gives one
half-page across repaint, and exercise same-direction and reversed movement
from new native snapshots at the changed region geometry. The no-output,
no-other-region-motion and original half-page tolerance still apply.

The [universal macOS job](https://github.com/smresponsibilities/clickless/actions/runs/52475312143/job/162340502238)
found no native artifacts because the failed WPF gate skipped the whole
matrix. Universal assembly now requires a successful matrix, both native
slices, and the named ZIP with matching checksum and checkout/CPU proof for
each architecture. Final certification still rejects skipped, cancelled
or failed dependencies. Fix the independent WPF red before expecting a
verified ARM64 and Intel pair; no missing artifact has been counted as a pass.

Next native proof: run the unchanged acceptance itinerary on an interactive
Windows desktop, establish the standalone WPF result and preserve its raw
failure values if red; build and verify both native macOS inputs and the
universal archive. No pushed candidate or new hosted run is claimed.

## Theme color shorthand (#1)

The shared parser in `crates/clickless-core/src/config/mod.rs` accepts RGB
and RRGGBB with an optional #. The save format is unchanged. Config and
`config/editor.rs` tests cover invalid input and six-digit round trips.

On Windows x64, `cargo test --locked -p clickless-core --lib config::`
failed on the old parser (4 new failures, 27 passed) and passed after
the change (31 passed). With Rust 1.101.0 these checks also exited 0:

- `cargo fmt --all --check`, `cargo build --locked` and workspace Clippy
  with `--all-targets --all-features -- -D warnings`. Cargo still warns
  about the existing unused ctrlc dependency.
- `cargo test --locked -p clickless-core --all-targets --all-features`
  (370 passed, one opt-in benchmark ignored) and the platform
  `win_settings_editor` and `win_settings_help` tests (23 passed).
- Core check and Clippy for x86_64-unknown-linux-gnu and x86_64-apple-darwin.

Code-complete for #1. The full workspace test build was stopped for disk
space. No desktop, hooks or native Linux/macOS runs. Next: check PR CI.
