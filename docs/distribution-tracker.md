# Distribution tracker

Snapshot: 2026-12-04 IST. Refresh live state before taking action.

## Already submitted — monitor, never duplicate

| Repository | Submission | Snapshot |
|---|---|---|
| asimawdah/awesome-rust-apps | https://github.com/asimawdah/awesome-rust-apps/pull/3 | Open, mergeable |
| jaywcjlove/awesome-rust-apps | https://github.com/jaywcjlove/awesome-rust-apps/pull/37 | Open, mergeable |
| thechampagne/awesome-windows | https://github.com/thechampagne/awesome-windows/pull/206 | Open, mergeable |
| Axorax/awesome-free-apps | https://github.com/Axorax/awesome-free-apps/pull/639 | Open, mergeable |
| erikw/vim-keybindings-everywhere-the-ultimate-list | https://github.com/erikw/vim-keybindings-everywhere-the-ultimate-list/pull/116 | Open, mergeable |
| lukeslp/awesome-accessibility | https://github.com/lukeslp/awesome-accessibility/issues/198 | Submitted |
| Furthir/awesome-useful-projects | https://github.com/Furthir/awesome-useful-projects/issues/45 | Submitted |

No review comments or issue comments at snapshot. Do not ping maintainers merely to accelerate review.

## Directory queue — verify rules and fork access first

| Priority | Target | Submission gate |
|---|---|---|
| 1 | https://github.com/zed-industries/awesome-gpui | projects.json, Apps / System Utilities; image optional; follow generation and validation instructions |
| 2 | https://github.com/opensource-observer/oss-directory | Schema-valid project YAML, unique project name, verify artifact URLs and existing entries |
| 3 | https://github.com/edo-zhou/awesome-gpui | GPUI applications; verify actual GPUI dependency/source and bilingual contribution format |
| 4 | https://github.com/longbridge/gpui-kit-showcases | Real complete-window PNG screenshots, manifest and validation; do not fabricate media |
| 5 | https://github.com/fithisux/awesome-windows-foss | Native Windows FOSS scope, SPDX labels, alphabetic order |
| 6 | https://github.com/kritagyadubey/awesome-tools | Windows utilities; regenerate generated catalog and validate |
| 7 | https://github.com/xlvisuals/awesome-windows | Check contribution format and active status |

At snapshot no authorized forks for these seven were found. Ask for the correct upstream fork when necessary; never create a PR against the wrong fork network. No popularity threshold was found in the reviewed guidelines for the first, second, third, fifth, sixth and seventh targets; recheck before submission. Showcase requires real screenshots.

## Additional GitHub distribution and contributor channels (2026-12-04)

| Target | Intake and eligibility |
|---|---|
| [OSSDrop](https://github.com/OSSDrop/OSSDrop) | [Rules](https://github.com/OSSDrop/OSSDrop/blob/main/CONTRIBUTING.md): makers may submit one JSON object in data/tools.json. Public OSI-licensed project, category fit, description <=140 characters, no duplicates; don't edit generated README. Catalog and issue search found no Clickless entry; validate rules, PR history, and fork before writing. |
| [Up for Grabs](https://github.com/up-for-grabs/up-for-grabs.net) | [Submission rules](https://github.com/up-for-grabs/up-for-grabs.net/blob/gh-pages/docs/list-a-project.md): real starter tasks and willing maintainers. Clickless has four open good first issues (#1–#4); confirm each is still actionable/unassigned and owner agrees to guide contributors. YAML submission on gh-pages, validate and check duplicates. |
| [Open Source macOS Apps](https://github.com/serhii-londar/open-source-mac-os-apps) | Hold until actual macOS runtime/install evidence and any current automated popularity/metadata gates are met. Edit applications.json, not generated README; verify icon/screenshots and alphabetical order. |
| [OpenSrc](https://opensrc.studio/submit) | Contributor discovery, manual issue-based intake; four labelled starter issues now exist, but verify complete eligibility and actual tasks before submission. |

Avoid Remade: no specific proprietary software reimplementation target demonstrated. Avoid definitive-opensource: strict popularity and maturity criteria. Terminal Index is CLI/TUI-specific; Clickless is a desktop GUI pointer utility, so hold unless maintainers explicitly accept this scope.

## Popularity baseline — 2026-12-04 IST

| Metric | Verified value |
|---|---|
| GitHub stars / forks / subscribers | 0 / 0 / 0 |
| Owner-authored internal PRs (not external distribution) | 4 total; 2 merged, 2 open |
| External directory PRs | 5 open, 0 merged |
| External suggestion issues | 2 open |
| Public GitHub releases | 0 (no release asset download data) |
| crates.io latest indexed main package | 0.1.1, published 2026-10-03, not yanked |
| Current workspace version | 0.1.3, not present in registry index at audit |
| Crate downloads | 20 all-time, 20 recent, 1 published version (owner-provided crates.io screenshot, 2026-12-04 IST); daily API series not obtained |
| GitHub views / clones / referrers | Unavailable: connector rejects traffic endpoints |

Sources: [repository](https://github.com/smresponsibilities/clickless), [registry index](https://github.com/rust-lang/crates.io-index/blob/master/cl/ic/clickless), [releases](https://github.com/smresponsibilities/clickless/releases), [traffic dashboard (owner)](https://github.com/smresponsibilities/clickless/graphs/traffic). Record dated follow-up snapshots only when observed, keep unknown metrics null, and never treat source crate downloads as unique users or pending submissions as acceptance. Compare comparable intervals before claiming growth.

## Release-dependent installation channels

Release PR https://github.com/smresponsibilities/clickless/pull/7 is open. Current head at snapshot: 91449587873e6b8973d7194f07517c896471621e. CI runs https://github.com/smresponsibilities/clickless/actions/runs/47206912560 and https://github.com/smresponsibilities/clickless/actions/runs/47206924513 were in progress. Prior main and old branch failures are not current-head failures. No public release assets observed. Do not use fabricated hashes, workflow artifact URLs or unpublished drafts as public package downloads.

- WinGet: verify actual public Windows ZIP, SHA-256, nested executable paths, manifest schema and installer behavior.
- Personal Scoop bucket: test install/uninstall; upstream Extras requires separate eligibility and package request.
- Personal Homebrew tap: real public source/app archive checksums; verify formula/cask and document ad-hoc signing.
- Chocolatey: maintain own package source; upstream chocolatey-community repository generally does not accept new package sources.
- Cargo: verify published versions and ordered workspace publication; do not assume workspace version equals registry version.
- cargo-binstall: confirm supported archive layout and actual installation.
- Nixpkgs, AUR, Flathub, Snapcraft: conditional, validate package and native input permissions; do not claim Wayland support from an X11 build.
- Homebrew core/cask upstream: check current eligibility and signing requirements before opening submissions.

## Other discovery routes

AlternativeTo, Open Hub, SourceForge, BuildForPeople, FindOpenSources, OpenSourceChoice, FossHub and Product Hunt are candidates, not submitted listings. Verify current acceptance rules and manual account requirements. Do not bypass authentication or create duplicate listings. Do not submit to FOSS Index before its age requirement, FindOpenSource.dev before its stars requirement, or OpenSrc before its issue eligibility requirement. Verify requirements afresh. Awesome Rust requires popularity evidence (50 stars, 2,000 crate downloads or equivalent); avoid unsupported egui, MCP, Codex and desktop-pet listings.

## Mouseless competitor distribution footprint — 2026-12-04

Scope: https://mouseless.click/ and https://github.com/cymian/mouseless (735 stars, 4 forks at audit). Do not confuse with mouseless.app keyboard-shortcut training or jbensmann/mouseless (separate Linux tool). Track actual links, not name collisions. All Clickless channels below are leads/holds, not accepted listings.

| Channel | Competitor evidence | Clickless next action |
|---|---|---|
| The A11Y Project | https://www.a11yproject.com/resources/ ; actual entry in https://github.com/a11yproject/a11yproject.com/blob/main/src/_data/resources.json | Highest-priority new PR candidate. No Clickless URL in resource JSON or issue search; upstream 3,914 stars. Read https://www.a11yproject.com/contributing-guidelines/ and content style guide, confirm appropriate category and credibility, fork https://github.com/a11yproject/a11yproject.com/fork ; run required build. Resource contribution explicitly invited; owner fork missing. |
| AlternativeTo | https://alternativeto.net/software/mouseless--mouse-control/ | Submit legitimate standalone Clickless listing and related alternative through site-approved user flow; manual account action, no votes or duplicate listings. |
| Homebrew stable and preview | https://formulae.brew.sh/cask/mouseless ; https://formulae.brew.sh/cask/mouseless%40preview | Public macOS archive, checksum, real install evidence, signing and upstream acceptance gates; personal tap first. |
| Wares | https://www.wares.gg/apps/mouseless | System utilities directory; find official intake before requesting listing; not verified. |
| OpenNavo | https://opennavo.com/apps/mouseless/versions | Discover how app inclusion and releases are indexed; no verified intake. |
| NewReleases | https://newreleases.io/project/github/cymian/mouseless/release/v1.1.0 | Public tagged GitHub releases first; determine indexing/monitoring process. |
| State of Mac | https://stateofmac.com/app/mouseless/ | Homebrew-derived installs; downstream discovery after qualifying Homebrew listing. No direct submission assumed. |
| ToolGPA | https://toolgpa.com/tools/mouseless | Verify editorial intake and eligibility; no automated reviews. |
| No Mouse Mode | https://nomousemode.com/best-keyboard-mouse-apps-for-mac | Relevant editorial comparison; real macOS runtime and invited intake required. |
| ReaderFunded | https://readerfunded.com/site/mouseless.click | Assess scope/reader-funded model before any request; no evidence Clickless qualifies. |
| Hacker News | https://news.ycombinator.com/item?id=48383667 ; https://news.ycombinator.com/item?id=42396336 | Demand evidence only: observed 601 points/248 comments and 271 points/120 comments respectively. Owner may independently consider a genuine Show HN after usable release; agents must not post/comment/vote. |
| Reddit | https://www.reddit.com/r/ErgoMechKeyboards/comments/1q58yl6/mouseless_mouse_control_with_keyboard/ ; https://www.reddit.com/r/accessibility/comments/1pfubc0/if_computer_mouse_usage_is_an_issue_for_you_i/ ; https://www.reddit.com/r/MouselessApp/ | Read-only research of feature gaps and public community rules. No competitor-thread promotion, unsolicited contact or automated posts. |
| Official download / releases | https://mouseless.click/docs/getting_started.html ; https://github.com/cymian/mouseless/releases | Competitor offers Windows installer/portable ZIP, macOS DMG, Linux Flatpak route. Clickless PR #7 first; verify own artifacts/native operation before claiming parity. |

Repeat competitor-link discovery across exact domain, canonical repository and known peers (warpd, mousemaster, keynav, Shortcat, Homerow, Scoot, Neru, Stochos). Prioritize independent directories with actual peer listing and explicit contribution rules. Deduplicate existing PRs/issues and downstream indexes. Do not solicit users in competitors' issue trackers or replace/remove competitor listings. Measure accepted listings and actual installs independently, not competitor traffic as Clickless adoption.

## Agent execution protocol

1. Check exact PR head, current run jobs, review comments, and recent relevant notifications. Do not restart passing or active current-head runs; do not repair stale SHA failures.
2. Prioritize genuine current-head failures and maintainer requests. Keep edits minimal and preserve existing unrelated files.
3. Check upstream README, contributor instructions, AGENTS, templates, open/closed PRs and existing listings. Verify fork parent and compare diff before submitting.
4. Use truthful, concise descriptions; disclose project affiliation, distinguish experimental Linux/macOS from primary Windows backend, and distinguish public downloads from source builds.
5. Submit at most one new listing per target, only when compliant. If permission fails, record the branch, commit, diff, compare link, copyable title/body and blocker. Owner can submit manually.
6. Report actionable changes with direct links, exact SHA, tests actually observed, remaining blockers and counts separated into opened PRs, issues and prepared branches. Do not manufacture activity or report zero-change checks as new submissions.
