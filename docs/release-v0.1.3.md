# v0.1.3 release and distribution handoff

Base inspected: 047bfdcbdcbbda3d131dc4a7e60b65f989c99527. PR #7, #11 and #12 are reported merged; the exact main tree did not contain the three Debian candidate files. This change recovers the #12 implementation and binds it to the same-run release archive. No tag, release, external submission or package publication is implied.

## Ordered owner gates

1. Merge this PR only after exact-head release candidate checks and normal CI pass. Run Release assets on reviewed main. Retain the three installed-package evidence artifacts, Ubuntu clean-install/desktop evidence and candidate.
2. Complete CONTRIBUTING.md native keyboard suppression, nested grid, drag cleanup, permissions, settings, and Quit checks on supported hardware using the exact candidate. CI desktop screenshots are not equivalent. Record version, platform, SHA and results. macOS is ad-hoc signed/not notarized; Linux is experimental X11.
3. Once owner approves, create annotated tag matching Cargo workspace version: `git tag -a v0.1.3 -m "Clickless v0.1.3" <reviewed-main-sha>` then `git push origin v0.1.3`. The tag run rebuilds, installs the exact archives and deb, creates draft only and verifies uploaded bytes against candidate. No overwrites; on failure inspect the unpublished draft manually.
4. Download draft archives with authenticated owner access; verify SHA256SUMS and deb sidecar, repeat native checks on the actual tagged builds, verify draft-readback report and publish manually.
5. Publication triggers WinGet preflight and distribution-candidates. Require actual public asset installation, version, screenshot and uninstall tests before proposing the generated manifest files. Use the WinGet package ID smresponsibilities.clickless; use existing Scoop and Homebrew personal repos only after read-only update plans verify identity and no duplicate/downgrade. Submit separate external PRs, not speculative manifests. Check upstream eligibility for Scoop Extras and Homebrew core/cask.
6. Crates.io is separate: configure the owner-controlled crates-io-publish environment secret, then manually dispatch Publish reviewed registry version on main after the matching stable GitHub release is public and native approval is recorded. The workflow checks the tag and workspace version, runs scripts/publish.ps1 with dependency order clickless-core, clickless-platform, clickless, then performs exact-version fresh registry installation on four runners. No registry credential is required in this PR and nothing publishes on a PR or push.
7. Confirm the public deb and its sidecar; cargo-binstall, AUR, Nix, Flatpak, official upstream package channels and other targets remain separate acceptance work. Do not claim support, catalog inclusion or unique downloads without evidence.

No tag or release was created by this PR. No package was submitted to external repositories. Existing daily public validation stays intact.
