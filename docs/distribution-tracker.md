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
| Own repository PRs | 4 total; 2 merged, 2 open |
| External directory PRs | 5 open, 0 merged |
| External suggestion issues | 2 open |
| Public GitHub releases | 0 (no release asset download data) |
| crates.io latest indexed main package | 0.1.1, published 2026-10-03, not yanked |
| Current workspace version | 0.1.3, not present in registry index at audit |
| Crate total / version / daily downloads | Unavailable: crates.io API and alternative metadata endpoints inaccessible in current audit |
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

## Agent execution protocol

1. Check exact PR head, current run jobs, review comments, and recent relevant notifications. Do not restart passing or active current-head runs; do not repair stale SHA failures.
2. Prioritize genuine current-head failures and maintainer requests. Keep edits minimal and preserve existing unrelated files.
3. Check upstream README, contributor instructions, AGENTS, templates, open/closed PRs and existing listings. Verify fork parent and compare diff before submitting.
4. Use truthful, concise descriptions; disclose project affiliation, distinguish experimental Linux/macOS from primary Windows backend, and distinguish public downloads from source builds.
5. Submit at most one new listing per target, only when compliant. If permission fails, record the branch, commit, diff, compare link, copyable title/body and blocker. Owner can submit manually.
6. Report actionable changes with direct links, exact SHA, tests actually observed, remaining blockers and counts separated into opened PRs, issues and prepared branches. Do not manufacture activity or report zero-change checks as new submissions.
