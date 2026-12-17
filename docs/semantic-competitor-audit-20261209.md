# Independent competitor audit — 2026-12-09

Evidence: current public product documentation, release and issue records. No competitor binary executed. Clickless results are hosted Windows fixtures only. Do not rank performance without matched hardware. Move-only semantic selection is not a completed click.

## Released and beta features
- [Homerow 3.0.0, Nov 16 2026](https://homerow.app/changelog): optional local vision, editable stable labels, redesigned settings/onboarding, shortcut recorder, styles and workspace navigation. [Usage](https://github.com/nchudleigh/homerow): text search, label-only flow, click and scroll. macOS only ([product](https://homerow.app/)). Released claims, not independently executed.
- [Mouseless releases](https://github.com/cymian/mouseless/releases): v1.1.0 describes beta accessibility labels on macOS, Windows, X11 and GNOME Wayland, custom actions and layout-adapted presets. [Usage](https://mouseless.click/docs/using_mouseless.html) documents grid/free movement, dragging, clicks and scrolling; [keymap](https://mouseless.click/docs/keybindings.html) and [settings](https://mouseless.click/docs/customizing_mouseless.html) document mode-specific controls, configuration search, apply and save. [Install](https://mouseless.click/docs/getting_started.html) documents platform-specific setup. Beta labels are not stable simply because included in a release.
- [Mousemaster](https://github.com/petoncle/mousemaster): continuous pointer, grids and UI hints; [configuration](https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md). [Neru](https://github.com/y3owk1n/neru): hints, grid and scroll modes; platform support requires separate runtime checks. [Shortcat](https://shortcat.app/docs/features/selection): text/label selection. [warpd](https://github.com/rvaiya/warpd/blob/master/warpd.1.md): coarse-to-fine pointer modes. [Vimium](https://github.com/philc/vimium/blob/master/CHANGELOG.md): overlapping link hints and alternate layouts. Documentation-level design references, not copied implementation.

## Identical task protocol
Randomize tool and target order, same machine, display, keyboard layout, application fixture, permissions and equal training. Cold/warm separately, 20 repeats per task/condition, 100 sessions for resources. Include failures and cancellations, distinguish unsupported tasks. Record keystrokes, latency distributions, error rate, CPU/RSS/handles, coverage, setup friction. Separate move and completed click time.

| Task | Clickless evidence | Comparison test |
|---|---|---|
| Activation | Hosted native fixtures | Start label mode |
| Reach button | Hosted independent cursor oracle | Same known point |
| Complete click | Semantic click absent | Explicit action and independent counter |
| Dense 50 targets | 20/20 moves | Same controls |
| Cancel/recover | Selected aborts and 100 stress trials | Same focus/timeout/held keys |
| Changed UI | Prior stale geometry rejection | Move/replace target after label |
| Inaccessible canvas | Grid/free exist; transition unverified | Explicit fallback |
| Nested scroll | No semantic scroll | Intended child, unchanged focus |
| Drag | No semantic drag | Independent down/up and point |
| Non-US layout | Restricted; physical test pending | AZERTY/QWERTZ/Dvorak/IME |
| Switch display | Physical matrix pending | Mixed scale/negative origin/disconnect |
| Repeated sessions | Candidate 100/100; sampled resources | Same stress and baseline |
| Configure shortcut | TOML startup, GUI pending | Enable/disable/change/persist/restart |
| Clean install | Semantic package pending | Steps/prompts/time/uninstall residue |

## Bug-derived regressions (proposed unless separately certified)
- [Mouseless releases](https://github.com/cymian/mouseless/releases): initial Chromium/Electron accessibility exposure may be incomplete; report first/repeated scans separately, partial result explicit, no background scan.
- [Homerow issues](https://github.com/nchudleigh/homerow/issues) and [changelog](https://homerow.app/changelog): dead keyboard with hidden labels, activation leakage, stuck Space and layout fixes. Test Esc during pending work, modifier overlap, held/repeated keys, release after cancel/pause, layout switch, ordinary input counts, exact cursor/clicks.
- [Homerow #164](https://github.com/nchudleigh/homerow/issues/164): nested scroll and layout; preserve focus in split pane. Future scroll gate.
- [Mousemaster #96](https://github.com/petoncle/mousemaster/issues/96): overlay occlusion and scan latency. Place transparent topmost overlay over target; fail closed on uncertain point, compare dense repeat latency. Switch foreground during pending scan and reject stale labels.
- [Vimium changelog](https://github.com/philc/vimium/blob/master/CHANGELOG.md): overlap and layout option; verify readable overlapping labels and prefix mapping, distinct physical point and badge.
- Mouseless Wayland support is environment-specific; missed release after switch/sleep and modifier desync are regression scenarios. Unsupported compositor fails closed.

After P0: explicit verified actions, deliberate grid/free refinement, repeat actions, search, scroll, settings polish, macOS/Linux providers, aliases and optional vision. Current gap against commercial tools is task completion and settings usability, not established comparative latency.

## Independent task acceptance review — second pass

Freeze the task rubric before evaluating the current candidate. Use Pass only for matching executable evidence, Partial for a narrower completed outcome, Not implemented for an absent capability, and Unverified for source-only or pending evidence. This is a desk-based, criteria-first review, not a blinded hands-on product trial. Reference vendors' capabilities are documentation claims; no numerical competitor performance score is justified.

| Task (fixed acceptance) | Clickless current evidence | Verdict |
|---|---|---|
| Start semantic hints and show 50 targets | Original candidate run 48291035764, warm p95 319.596 ms | Pass (hosted original) |
| Select exact native target without a click | Original hosted dense 20/20 and 100 stress transactions | Pass (hosted original) |
| Complete intended semantic click | Move-only contract, no click | Not implemented |
| Cancel visible labels and recover | Original native stale/focus/idle cases; immediate/repeat/unknown/injected extensions queued | Partial |
| Cancel while asynchronous discovery/verification is pending | Pure controller and capture tests; explicit phase checks added, deterministic native interruption not run | Unverified |
| Never dispatch if overlay hide fails | Synchronous hide before verification; phase gate rejects still-presented replies; actual forced native hide error absent | Unverified |
| Navigate nested scroll areas | No semantic scrolling | Not implemented |
| Search by accessible text, stable label aliases | No semantic search/aliases | Not implemented |
| Use a nonaccessible canvas | Existing grid/free, deliberate semantic handoff absent | Partial |
| Configure shortcut, persist, restart | Shared three-host controls and standalone-save serialization committed; CI pending | Unverified |
| Native keyboard layouts, focus and display transitions | Hosted focus-loss only; physical layout and display transitions pending | Partial |
| Clean install/restart/uninstall | Production feature-enabled package certification pending | Unverified |

Original matching hosted results: 2 pass, 3 partial, 3 not implemented, 4 unverified out of 12 tasks. Do not call this 12-task performance a competitor win. Homerow documents click/search/scroll (https://github.com/nchudleigh/homerow), Mouseless documents configurable grid/free/actions and settings (https://mouseless.click/docs/using_mouseless.html), Mousemaster documents UI hints and off-hook detection (https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md). Mousemaster issue #74 reports cold hint mesh build delays on one specific system (https://github.com/petoncle/mousemaster/issues/74); release notes address overlay occlusion (#96), and issue list records stale overlays after window switch. Homerow issue list reports keyboard dead with no labels and activation leakage; these are useful adversarial tasks, not comparative failure rates. Use isolated physical hosts and anonymized task outcomes before making any comparative ranking.

## Fault-derived follow-through

The Homerow hidden-keyboard/activation-leakage and Mousemaster stale-overlay references informed the added daemon-side fault trials: explicit cancellation while a real discovery or verification request has been dispatched and reply acceptance withheld; simulated selection hide error; independent no-move/no-click and fresh recovery. These are pending executable evidence; do not upgrade the prior 12-task verdicts until the exact-head hosted fixture passes. No genuine OS hide failure or competitor binary execution is claimed.

## Homerow-focused third pass — 2026-12-09

Homerow public user guide (https://github.com/nchudleigh/homerow), product site (https://homerow.app/) and current changelog (https://homerow.app/changelog) describe labels-only, search, explicit clicks, scrolling, stable editable labels, appearance and shortcut customization. Current Windows source confirms repeated activation cancels, but text search, direct semantic click, scroll, durable aliases, optional vision and macOS provider remain absent. Do not present move-only as click parity. Homerow issue listing (https://github.com/nchudleigh/homerow/issues) reports dead keyboard with no visible labels. Independently found a related Clickless source defect: status(Empty/Unavailable) reactivated capture for two seconds after stop, so a first ordinary home-row letter was swallowed. Make status passive, pass new physical keys through, retain previous captured release ownership and dismiss on real down via the existing pump cancellation. Add focused regression in semantic_runtime::tests. Exact native execution pending. Current P0 branch only; direct click/search/scroll and other expanded authority remain separate roadmap slices. No competitor executable run.
