# Distribution tracker

Snapshot: 2026-12-08 IST; branch/status refresh 2026-12-10 UTC. Historical research sections retain their original dates. Refresh live state before taking action.

## Already submitted — monitor, never duplicate

Verified 2026-12-08 IST through GitHub PR search: 10 external PRs, 3 merged, 7 open.

| Repository | Submission | Status |
|---|---|---|
| asimawdah/awesome-rust-apps | https://github.com/asimawdah/awesome-rust-apps/pull/3 | Open |
| jaywcjlove/awesome-rust-apps | https://github.com/jaywcjlove/awesome-rust-apps/pull/37 | Merged Dec 5 |
| thechampagne/awesome-windows | https://github.com/thechampagne/awesome-windows/pull/206 | Open |
| Axorax/awesome-free-apps | https://github.com/Axorax/awesome-free-apps/pull/639 | Open |
| erikw/vim-keybindings-everywhere-the-ultimate-list | https://github.com/erikw/vim-keybindings-everywhere-the-ultimate-list/pull/116 | Merged Dec 4 |
| edo-zhou/awesome-gpui | https://github.com/edo-zhou/awesome-gpui/pull/12 | Merged Dec 7 |
| zed-industries/awesome-gpui | https://github.com/zed-industries/awesome-gpui/pull/246 | Open |
| opensource-observer/oss-directory | https://github.com/opensource-observer/oss-directory/pull/1850 | Open |
| fithisux/awesome-windows-foss | https://github.com/fithisux/awesome-windows-foss/pull/34 | Open |
| kritagyadubey/awesome-tools | https://github.com/kritagyadubey/awesome-tools/pull/132 | Open |

Previously recorded suggestion issues: [awesome-accessibility #198](https://github.com/lukeslp/awesome-accessibility/issues/198), [awesome-useful-projects #45](https://github.com/Furthir/awesome-useful-projects/issues/45). Refresh issue state and review comments before acting. Do not ping maintainers merely to accelerate review.

## Directory queue — verify rules and fork access first

The five targets already submitted since Dec 4 are tracked above, not new leads.

| Target | Submission gate |
|---|---|
| https://github.com/longbridge/gpui-kit-showcases | Real complete-window PNG screenshots, manifest and validation; do not fabricate media |
| https://github.com/xlvisuals/awesome-windows | Check contribution format, current activity, duplicate listings and eligibility |

Verify current intake and authorized fork access before submitting. Do not reuse a historical eligibility result as current evidence.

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

## Release-dependent installation channels — 2026-12-08

[PR #7](https://github.com/smresponsibilities/clickless/pull/7) merged at 2373e5564fe8e5003711e0194d09ea02f496e1b1; [CI run 48071941313](https://github.com/smresponsibilities/clickless/actions/runs/48071941313) passed all six jobs. Workspace version 0.1.3. Public publication is not implied by merging.

[PR #11](https://github.com/smresponsibilities/clickless/pull/11) is open against main. [Prepublication run 48083983221](https://github.com/smresponsibilities/clickless/actions/runs/48083983221) verified actual Scoop install, native settings-window screenshot and uninstall; Linux Homebrew running and macOS queued at snapshot. [Windows evidence](https://github.com/smresponsibilities/clickless/actions/runs/48083983221/artifacts/16176729027). These are private runner-local recipe tests, not catalog acceptance or public package availability.

- WinGet: native fixture preflight passed in #7; public stable installation and catalog acceptance outstanding.
- Scoop and Homebrew: candidate generation, exact release checksums, ABI checks, package-manager and installed-desktop gates in #11. Destination probe and read-only update planner detect duplicate proposals and downgrades. Actual public release checks and package submission outstanding.
- Cargo: verify registry version and publish dependency crates first; no automatic publication implied.
- cargo-binstall, AUR, Nix, Chocolatey, Flathub and Snap: separate eligibility, packaging and native runtime gates. Do not claim Wayland support from an X11 build.
- Never use private CI artifact URLs as public package downloads.

Latest observed automated metrics from [run 48079295338](https://github.com/smresponsibilities/clickless/actions/runs/48079295338): 20 crate downloads, 0 GitHub binary release downloads. Raw counts include repeat/CI downloads; not unique users. Historical Dec 4 baseline above is retained for comparison.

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
| Official download / releases | https://mouseless.click/docs/getting_started.html ; https://github.com/cymian/mouseless/releases | Competitor offers Windows installer/portable ZIP, macOS DMG, Linux Flatpak route. Verify own published packages and native operation before claiming parity. |

Repeat competitor-link discovery across exact domain, canonical repository and known peers (warpd, mousemaster, keynav, Shortcat, Homerow, Scoot, Neru, Stochos). Prioritize independent directories with actual peer listing and explicit contribution rules. Deduplicate existing PRs/issues and downstream indexes. Do not solicit users in competitors' issue trackers or replace/remove competitor listings. Measure accepted listings and actual installs independently, not competitor traffic as Clickless adoption.

## Agent execution protocol

1. Check exact PR head, current run jobs, review comments, and recent relevant notifications. Do not restart passing or active current-head runs; do not repair stale SHA failures.
2. Prioritize genuine current-head failures and maintainer requests. Keep edits minimal and preserve existing unrelated files.
3. Check upstream README, contributor instructions, AGENTS, templates, open/closed PRs and existing listings. Verify fork parent and compare diff before submitting.
4. Use truthful, concise descriptions; disclose project affiliation, distinguish experimental Linux/macOS from primary Windows backend, and distinguish public downloads from source builds.
5. Submit at most one new listing per target, only when compliant. If permission fails, record the branch, commit, diff, compare link, copyable title/body and blocker. Owner can submit manually.
6. Report actionable changes with direct links, exact SHA, tests actually observed, remaining blockers and counts separated into opened PRs, issues and prepared branches. Do not manufacture activity or report zero-change checks as new submissions.

## Platform expansion backlog

Recorded 2026-12-08 IST. This is an ordered work queue, not a list of accepted packages. Recheck live PRs, upstream eligibility and release availability before acting. Do not widen release scope or delay already-ready releases merely to finish all rows.

### Existing work — merged 2026-12-09

- [#11](https://github.com/smresponsibilities/clickless/pull/11), head `a266830b44053062ed94aaaca6e4b1bba6d01a81`: prepublication real Windows Scoop, Linux Homebrew and macOS Homebrew installation, native settings screenshot and uninstall all passed in [run 48091464782](https://github.com/smresponsibilities/clickless/actions/runs/48091464782). [Distribution checks](https://github.com/smresponsibilities/clickless/actions/runs/48091464464) passed. MERGED into main by the owner on 2026-12-09. Public v0.1.3 publication and catalog submissions remain distinct.
- [#12](https://github.com/smresponsibilities/clickless/pull/12), the Ubuntu 24.04 amd64 .deb draft stacked on #11, MERGED into main by the owner on 2026-12-09. Do not create another .deb PR. Post-merge follow-up commit `0fca789549a74ce8a649049fd7af328e3add414a` ("Add native Ubuntu deb installation candidate": `.github/workflows/ubuntu-deb.yml`, `docs/ubuntu-deb.md`, `scripts/build_ubuntu_deb.py`) is preserved on local backup refs `backup/ci-ubuntu-deb-candidate` and `backup/ci-distribution-candidates` and in the bundle `clickless-divergent-branch-backup-20261210.bundle`; it is not on main. Promote it only through a fresh branch off current main with owner approval.

### Ordered additional channels

| Batch | Target | Acceptance and implementation gate |
|---|---|---|
| 1 | Ubuntu/Debian .deb | Finish existing draft. Ubuntu 24.04 amd64 clean-container apt install of declared dependencies, native desktop screenshot, purge, version and ABI checks. Debian releases require separately verified compatibility; do not claim Ubuntu 22.04 or Debian support from GLIBC 2.39. |
| 2 | [Chocolatey](https://docs.chocolatey.org/en-us/create/create-packages/) | Free community package eligibility; exact public Windows archive and checksums, noninteractive install/uninstall/upgrade, native screenshot; verify moderation and dependencies. Assess [Chocolatey AU](https://github.com/chocolatey-community/chocolatey-au) only after initial acceptance. |
| 3 | [AUR binary package](https://wiki.archlinux.org/title/AUR_submission_guidelines) | Check package name/ownership and existing drafts; PKGBUILD + .SRCINFO, checksums, non-root makepkg, namcap, clean Arch installation and GUI test; verify upstream submission/account rules. |
| 4 | [Pacstall](https://github.com/pacstall/pacstall) and [AM/AppMan](https://am.osowoso.org/) | Verify official intake, supported archive type, metadata and update conventions; no package if incompatible. Actual install/uninstall in supported Linux environment; avoid duplicated or misrepresented listings. |
| 5 | [Open Build Service](https://build.opensuse.org/) | Investigate free project eligibility and supported target distributions, repository hosting and account requirements; build independent Ubuntu/Debian, Fedora and openSUSE packages with native acceptance per target. Never assume hosted packages or permission. |
| 6 | [AppImage](https://docs.appimage.org/) and Fedora/openSUSE RPM | Portable artifact plus genuine native package; test dependencies, ABI baseline, desktop entry/icon, FUSE/extraction fallback for AppImage; RPM install/upgrade/removal and rpmlint on target distro. No unsupported cross-distro claims. |
| 7 | Additional CPU architectures | Test actual arm64 Linux, x86-64/arm64 macOS and Windows architectures as appropriate. Build, inspect architecture, install and run on real target or explicitly qualified emulation. |
| 8 | [Flathub](https://docs.flathub.org/docs/for-app-authors/submission/) and [Snap](https://snapcraft.io/docs) | Assess sandbox and desktop integration first. No broad permission escalation or classic confinement bypass. Require genuine user benefit and compliance, actual native launch and uninstall. Hold Clickless if global input/uinput cannot be supported safely. |
| Parallel low-cost | [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), [Nixpkgs](https://github.com/NixOS/nixpkgs) | Verify binstall metadata and exact compatible binary distribution before claim; Nix uses actual package closure, runtime dependencies and launch test, not just build. Resume existing work rather than duplicate. |

### User acquisition alongside packaging

Clickless: accessibility software directories, keyboard productivity communities, Vim ecosystems and mouseless-computing alternatives. Compare exact competitor listings and upstream submission rules. Both: AlternativeTo-style independent software directories, native package search pages, and truthful platform-specific download/SEO pages after actual availability. Only approved submission routes; no automated community posts, fake reviews, votes, competitor-thread promotion or unsolicited contact. Track accepted listings, actual release downloads, crate downloads and CI-generated/repeated downloads separately; none is a unique-user count.

### Explicitly deferred

Signing/notarization, SBOM, attestations, Dependabot grouping and shared distribution workflow consolidation are later improvements, not the immediate platform-expansion goal. Mandatory upstream signing or safety requirements remain release gates; do not bypass them. Do not create additional infrastructure-only PRs ahead of the current channel backlog without a concrete blocker or owner approval.

## v0.1.3 public distribution status (2026-12-10)

- [Stable release](https://github.com/smresponsibilities/clickless/releases/tag/v0.1.3): six published assets, release SHA `7f34f372068439e8aa9e10d37f514be95284bf0a`. Includes Ubuntu 24.04 amd64 DEB and sidecar. Do not change the published tag or bytes.
- [Public distribution run 48435716879](https://github.com/smresponsibilities/clickless/actions/runs/48435716879): 7/7 jobs passed, including Scoop, Linux Homebrew and macOS Homebrew installation, desktop capture and removal. Scoop uses documented Microsoft runtime prerequisites.
- [Personal Scoop PR #1](https://github.com/smresponsibilities/scoop-bucket/pull/1) and [personal Homebrew PR #2](https://github.com/smresponsibilities/homebrew-tap/pull/2) are merged; files verified on their main branches.
- [WinGet public acceptance 48437414799](https://github.com/smresponsibilities/clickless/actions/runs/48437414799): all three jobs passed after local-manifest uninstall correction. [Verified manifests](https://github.com/smresponsibilities/clickless/actions/runs/48437414799/artifacts/16349378526), [desktop evidence](https://github.com/smresponsibilities/clickless/actions/runs/48437414799/artifacts/16348603971). [Fix PR #26](https://github.com/smresponsibilities/clickless/pull/26) remains unmerged at inspection. Upstream package ID absent and no matching PR found. Prepared [fork branch](https://github.com/smresponsibilities/winget-pkgs/tree/clickless-0.1.3) from upstream master `a78c6abd23183aabad845957cc65ef32a3cc1f83` with three manifests; commit `48704fae3d9fb473f892de8ed0f6b933a73dd1e8`. Owner may submit via [compare](https://github.com/microsoft/winget-pkgs/compare/master...smresponsibilities:winget-pkgs:clickless-0.1.3?expand=1). Not an opened or accepted catalog PR.
- [Cargo publication](https://github.com/smresponsibilities/clickless/actions/runs/48437154217) was still running at inspection. Verify registry visibility and all four native install jobs before claiming success.
- Official Homebrew cask eligibility is constrained by [acceptance policy](https://docs.brew.sh/Acceptable-Casks); do not bypass security requirements. Scoop Extras needs independent dependency eligibility and actual install testing before submission. cargo-binstall metadata is future release work because published crate metadata cannot be edited in place.

## Single-dispatch release and post-publication distribution

The release workflow accepts an explicit workspace version and owner-only create_draft opt-in on exact main. Tag pushes and ordinary PRs are read-only rehearsals. Native package validation and exact draft readback remain mandatory; publication remains a separate owner decision. The existing registry workflow invokes Scoop/Homebrew candidate and WinGet validation workflows for the exact public version. Cargo publication remains explicit via confirm. Upstream package writes are not authorized by candidate validation. Existing Chocolatey/Binstall PR #29 is not duplicated. Fresh CI required.
