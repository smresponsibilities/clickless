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
