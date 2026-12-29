# Semantic acceptance matrix — v2

Planned verification cases; **not executed by this documentation commit**. Each case is independent; record actual result and evidence against exact SHA, with NOT RUN as default. Historical successes in handoff do not automatically populate this matrix. P0 and feature-specific safety failures block release; future-feature rows are blocked until implemented rather than considered passed. For each case collect independent witness where applicable (actual native event/offset, process/file identity, source/checksum, signed log or screenshot). Do not use user desktop text or raw production captures.

## P0 CI/build/evidence
Owner role: CI owner. 14 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| G-01 | Workflow merge | Compare old/current required gates | No semantic or inherited release gate missing |
| G-02 | Required step deleted | Remove a gate in static fixture | Manifest validator rejects |
| G-03 | Required step skipped | Simulate condition false | Certification fails with missing evidence |
| G-04 | Clippy decoder | Locked all-feature Clippy | No warning suppression; malformed tail rejected |
| G-05 | Feature-off build | Check no-default targets | Build succeeds; no semantic action authority |
| G-06 | Full matrix | Windows Linux Intel ARM | All mandatory jobs pass exact SHA |
| G-07 | Concurrency | Queue two revisions | Useful active run preserved; superseded pending recorded |
| G-08 | Artifacts absent | Fail before package stage | Original failure retained; no fabricated evidence |
| G-09 | SHA mismatch | Supply previous commit report | Evidence rejected |
| G-10 | RustSec audit | Run locked audit | Blocking policy enforced |
| G-11 | Windows packaging | Run actual archive/PE test | Exact version/member/hash and imports valid |
| G-12 | WinUI GPUI | Drive each actual settings host | Independent successful readback and close |
| G-13 | Scoop WinGet | Install each isolated package | Exact binary launch, uninstall and cleanup |
| G-14 | Nonfixture auth | Attempt fixture-only injected key | No action; real worker auth still passes |

## P0 provider/root
Owner role: UIA specialist. 16 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| R-01 | Cold prepare | Fresh worker on owned app | Preparation timed separately; no scan |
| R-02 | Warm discovery | 50 controls x20 | All trials; p95 under 500ms |
| R-03 | Transient root | Fault first safe read-only root call | Same HWND retry within budget |
| R-04 | Persistent root failure | Reject all root calls | Bounded failure; normal input |
| R-05 | Root stale during retry | Change foreground | Immediate abort; no new scope |
| R-06 | Cached root | Compare combined/cache fallback | No redundant RPC after proven cache |
| R-07 | WPF root | Three-region fixture | Independent root and regions found |
| R-08 | Edge hydration | Cold renderer then ready | Readiness separate from timing |
| R-09 | HRESULT timeout | Simulate provider timeout | Classified bounded reason; kill/recover |
| R-10 | Unknown error | Provider arbitrary text | No raw text exposed |
| R-11 | Unsupported property | Reserved NotSupported variant | No false default authorization |
| R-12 | Huge fanout | Over cap child list | Bounded memory; explicit partial/fail |
| R-13 | Depth/cycle | Maliciously deep or repeated tree | Bounded traversal; no hang |
| R-14 | Virtualized item | Invisible unrealized node | No implicit realize or selection |
| R-15 | COM thread | Check apartment/thread ownership | No provider call from hook |
| R-16 | Protected window | Elevated/secure target | No output or escalation |

## P0 input/session isolation
Owner role: Input reviewer. 16 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| I-01 | Feature off | Ordinary F6/F7/F8/F9/Enter | All ordinary keys pass |
| I-02 | Activation cancel | Press same activation again | Overlay removed; balanced releases |
| I-03 | Escape discovery | Cancel before reply | Late reply ignored |
| I-04 | Escape verification | Cancel before output | No output |
| I-05 | Status typing | Empty/unavailable and first letter | Letter passes; old captured release balanced |
| I-06 | Held key | Auto-repeat selected key | At most one intentional operation |
| I-07 | Modifier | Ctrl/Shift/Alt/Win held | Cancel; no output |
| I-08 | Injected input | Unmarked/marked production keys | No activation |
| I-09 | Focus away/back | Change and restore before reply | Old revision rejected |
| I-10 | Display mutation | Scale/monitor change in session | Cancel; no stale point |
| I-11 | Hide failure | Injected one-shot native fault | No output |
| I-12 | Queue overflow | Rapid intents before redraw | Fail closed; balanced ownership |
| I-13 | Unknown key | Type nonmode key | Normal input restored |
| I-14 | Hook loss | Simulate disabled/unresponsive hook | Mode cancelled and safe recovery |
| I-15 | Pause/reload/quit | Interrupt each active phase | No orphan worker or stuck key |
| I-16 | Legacy modes | Grid/free before and after semantic | Unchanged existing behavior |

## P1 direct click
Owner role: Windows input engineer. 18 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| C-01 | Move default | Select label without Enter | One verified move, zero clicks |
| C-02 | Arm/disarm | Enter twice | Status and output move-only |
| C-03 | Explicit click | Two native buttons | One selected down/up/click, zero others |
| C-04 | Hover relocate | Move control on hover | No click after first verified move |
| C-05 | Hover destroy | Destroy selected target | No click |
| C-06 | Hover menu | Show covering popup | No click on either surface |
| C-07 | Post-prepare cancel | Esc before final verify | No click |
| C-08 | Final stale | Wrong token/reply | No click |
| C-09 | Pointer race | Move real pointer before injection | No click or retry |
| C-10 | Button held | Hold physical mouse button | No click |
| C-11 | SendInput zero | Inject adapter returns zero | Error, no retry |
| C-12 | SendInput partial | Return one inserted event | Release only; uncertainty recorded |
| C-13 | Release failure | Partial then release fails | No duplicate click; unconfirmed release |
| C-14 | Double prepare | Replay PrepareClick | Second refused |
| C-15 | Unseen badge | Select occluded/unrendered label | No output |
| C-16 | Right/middle | Arm with F4/F5, then select a visible native label | Exactly one matching down/up on the target, zero events on the decoy; double remains out of scope |
| C-17 | Focus and type | Arm F10, choose a visible text-field hint | Native focus readback matches the exact field; no pointer movement, click or label leakage; next ordinary key reaches the field |
| C-18 | Stale/unavailable focus | Refuse stale deadline, changed target, or unfocusable control | No fallback, refocus, click or typing. An already-dispatched provider operation cannot be recalled. |

## P1 name search
Owner role: Text/privacy engineer. 18 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| S-01 | Exact vs prefix | Synthetic colliding names | Deterministic rank |
| S-02 | Hidden label | Search filters two buttons | No hidden target output |
| S-03 | Single result | One match | No auto-select/click |
| S-04 | No match | Unmatched query | Passive no-result; normal typing |
| S-05 | Protected | Password/unknown flag | Name never queried |
| S-06 | Text-bearing | Document/Edit/Combo | Excluded; no Value read |
| S-07 | No query | Normal discovery | No name collection |
| S-08 | Unicode NFC | Composed/decomposed accents | Specified equivalence |
| S-09 | Combining sequences | Move, insert or delete around a composed character | The caret and both delete directions stay on complete graphemes; unsafe input is still rejected |
| S-10 | Japanese IME | Composition then commit | No premature submit |
| S-11 | Dead key/AltGr | International layout | Correct text; no stuck keys |
| S-12 | RTL/emoji | Arabic and emoji sequence | Legible UI; correct deletion |
| S-13 | Focus editor | Owned query surface | No target action while editor focused |
| S-14 | Restore denied | OS refuses original focus | Abort; no forced dispatch |
| S-15 | Stale query reply | New query while old pending | Only latest sequence accepted |
| S-16 | Limit | Oversize bytes/graphemes | Reject/clamp before allocation |
| S-17 | App exclusion | Explicit excluded synthetic app | No name retrieval |
| S-18 | Privacy | Inspect logs/wire/files | No names or query persistence |

## P1 scrolling
Owner role: Provider/QA engineer. 19 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| D-01 | Nested WPF | Inner/outer/sibling offsets | Only chosen inner moves |
| D-02 | Actual keyboard journey | F6 arrow label | Correct region moves; no pointer/click |
| D-03 | Vertical small | Up then down | Direction correct; other axis same |
| D-04 | Horizontal small | Left then right | Direction correct; vertical same |
| D-05 | Large step | Page Up/Down | Provider-defined direction; no unrelated scroll |
| D-06 | Endpoints | Home/End | 0/100 or verified provider endpoint |
| D-07 | Half page | Future valid view size | Bounded formula; correct direction |
| D-08 | Unsupported axis | Non-scrollable horizontal | No RPC action |
| D-09 | NaN/invalid | Invalid scroll percent | Reject |
| D-10 | At endpoint | Direction exhausted | No operation; clear status |
| D-11 | Overlapping regions | Nested same center | Unique identity; no wrong region |
| D-12 | No direction | Label before choosing arrow | No operation |
| D-13 | Cancel before commit | Esc/focus change | No provider action |
| D-14 | In-flight timeout | Provider accepts then stalls | Uncertain; never retry |
| D-15 | Read-only fixture | Try Scroll on read-only worker | Rejected |
| D-16 | Replay | Reuse consumed scroll token | Rejected |
| D-17 | Repeated commands in one Scroll session | Choose a region, wait for new painted labels, then choose again | One native step per selection; no held-key repeat, stale token, pointer output or after-Escape scroll |
| D-18 | Reflow | Region changes after action | Reverify or cancel |
| D-19 | Browser split pane | Edge actual DOM counters | Only selected pane scrolls |

## P2 alias persistence

Windows packaged-app saved-label board: [scope, setup and remaining positive native controls](semantic-alias-draft.md).
Owner role: Config engineer. 12 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| L-01 | Restart | Persist supported alias then relaunch | Fresh unique identity resolved |
| L-02 | Reorder | Shuffle candidate order | Reserved label stable |
| L-03 | Duplicate ID | Same AutomationId siblings | Ambiguous; no output |
| L-04 | Different app | Same ID in another app | No cross-app alias |
| L-05 | Locale | Change UI language | Stable ID or unresolved; no guessed name |
| L-06 | Upgrade | Control identity changes | Unresolved/explicit rebind |
| L-07 | Prefix collision | a and as reservations | Reject conflict |
| L-08 | Capacity | 729 targets plus short alias | Explicit exhaustion; no overwrite |
| L-09 | Corrupt config | Malformed alias schema | Fail closed; preserve file |
| L-10 | Stale editor | Two standalone saves | Second stale writer refused |
| L-11 | Protected target | Try alias sensitive/unknown target | Reject; no identifier persistence |
| L-12 | Delete/reset | Remove alias, restart | No stale assignment |

## P2 macOS AX
Owner role: macOS specialist. 14 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| M-01 | Trust denied | Launch without Accessibility | Passive status; no actions |
| M-02 | Trust revoked | Revoke mid-session | Cancel immediately before output |
| M-03 | Secure input | Protected native field | No capture/name read |
| M-04 | App scope | Change foreground PID/window | Discard generation |
| M-05 | AX timeout | Hung synthetic AX provider | Bounded recovery |
| M-06 | Attribute errors | Unsupported/partial batch | Fail closed per property |
| M-07 | Retina | Mixed backing scale monitors | Independent exact move |
| M-08 | Negative origin | Left/top secondary monitor | Correct coordinates |
| M-09 | Spaces | Switch workspace mid-session | No stale action |
| M-10 | Tap disabled | Timeout notification | Cancel/recover safely |
| M-11 | AppKit native | Known button and popup | Independent point/zero click |
| M-12 | Safari | Native accessibility target | Verified move only |
| M-13 | Intel/ARM | Build and physical app | Separate evidence per architecture |
| M-14 | Signed helper | TCC identity/permissions | Actual trust and lifecycle verified |

## P3 optional vision
Owner role: ML/privacy engineer. 14 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| V-01 | Default off | Launch without opt-in | No capture/model startup |
| V-02 | Consent denied | Decline capture picker | No frame read |
| V-03 | Revoke permission | Revoke during inference | Discard result and stop |
| V-04 | Protected capture | Secure/excluded window | No capture/action |
| V-05 | Window scope | Switch foreground during frame | Discard stale frame |
| V-06 | Offline | Network disabled | Local inference works or fails cleanly |
| V-07 | OCR vs control | Text-only and disabled targets | No automatic click authority |
| V-08 | False positive | Decorative icons and images | Abstain/explicit move only |
| V-09 | Scale/contrast | Dark light HDR DPI tiny controls | Measured precision/recall |
| V-10 | Stale/occluded | Cover target after capture | No stale move |
| V-11 | Model audit | License/weights/source/hash | Reproducible authorized assets |
| V-12 | Resource cap | Large frame/inference stalls | Bounded memory/time and cleanup |
| V-13 | Privacy | Inspect disk/network/logs | No retained screenshot/text |
| V-14 | Feature rollback | Turn off/restart | Capture/model resources released |

## Cross-platform UX/settings
Owner role: UX + QA. 12 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| U-01 | Overlay focus | Present labels in native app | No unintentional focus steal |
| U-02 | Mode indicator | Move click search scroll | Unambiguous visible state |
| U-03 | High contrast | Dark light high contrast | Legible composited labels |
| U-04 | Dense collision | 1/10/50/100/300/729 | Selectable labels or explicit omission |
| U-05 | Negative origin | Overlay across monitors | No clipping or incorrect mapping |
| U-06 | Settings navigation | Scroll then switch pages | Content and scrollbar reset |
| U-07 | Help column | General at DPI/font sizes | No clipped text |
| U-08 | Save conflict | Running daemon or stale editor | Config intact; draft retained |
| U-09 | Final Off | Reopen after saved Off | Off, unchanged hash, no worker |
| U-10 | Key conflicts | Configure activation/actions | Reject conflicting bindings |
| U-11 | Screen reader | Owned editor/settings | Controls named and focus correct |
| U-12 | Usability comparison | Matched physical tasks | Time/keys/errors/failures recorded |

## Performance/physical/release
Owner role: QA + release engineer. 14 cases.

| ID | Scenario | Procedure | Expected result |
|---|---|---|---|
| P-01 | Dense 20 trials | 50-control warm benchmark | 20/20 and p95 <500ms |
| P-02 | Hook 1024 | Balanced mixed input events | Own p99 <1ms; no swallowed keys |
| P-03 | Stress 100 | Fresh interactions with aborts | Bounded workers/handles/threads |
| P-04 | Idle baseline | Feature off vs on | Record CPU/RSS delta |
| P-05 | Click timing | Preparation/move/second verify/dispatch | Stage timings with failures |
| P-06 | Search timing | Short/long queries at capacity | Measured p50/p95/p99 and cancellations |
| P-07 | Scroll timing | Repeated explicit directions | Measured timings and unrelated offsets |
| P-08 | Physical Windows | Mixed DPI/multi monitor real keyboard | Exact point and no unwanted actions |
| P-09 | Elevation | Ordinary vs elevated/secure apps | Respect security; no bypass |
| P-10 | App matrix | Explorer Settings Office browser Electron | Expected supported behavior or explicit unsupported |
| P-11 | Production launch | Actual staged release executable | Path/file identity and no fixture acceptance |
| P-12 | Cleanup | Uninstall both package managers | No owned leftover processes/files |
| P-13 | Security audit | Locked dependency and protocol checks | No unresolved blocking issue |
| P-14 | Owner approval | Review exact candidate evidence | No publish or merge before approval |

## Evidence template

For every row report: case ID; code SHA; workflow/job; app/OS/arch; config and display/permissions; procedure and expected; observed result and counter(s); status; duration; reason; artifact path and SHA256. Distinguish independent application effect from provider return value. Physical-only cases remain BLOCKED on hosted runners.
