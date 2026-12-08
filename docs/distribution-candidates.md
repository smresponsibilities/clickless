# Distribution candidates

These are package candidates, not published packages. The release owner must first publish a stable GitHub release. The existing WinGet preflight stays independent.

`python scripts/prepare_distribution.py --out distribution-out` selects the highest public stable version and verifies the three archives against GitHub asset digests, sizes and the published SHA256SUMS. It rejects draft/prerelease assets, missing assets, unsafe paths and mismatched hashes. No candidate is emitted until every archive passes. An absent release is an explicit no-op.

| Channel | Destination after independent installation validation |
|---|---|
| Scoop x64 | smresponsibilities/scoop-bucket: bucket/clickless.json |
| Homebrew macOS universal | smresponsibilities/homebrew-tap: Casks/clickless.rb |
| Homebrew Linux x64 | smresponsibilities/homebrew-tap: Formula/clickless-linux.rb |
| WinGet | Existing preflight; microsoft/winget-pkgs after real install validation |
| Cargo | Existing scripts/publish.ps1; owner-controlled publication in dependency order |
| cargo-binstall | Check actual binary layout and registry metadata after publication |

The generated macOS cask does not remove quarantine or bypass OS security. The Linux formula is for experimental X11 only; compatibility, permissions and libraries must be checked. The Scoop manifest identifies prerequisites; these are not silently installed. The generator is intentionally read-only; no package repository writes or automatic public submissions. Verify install, launch, version, uninstall and upgrade on target systems, using the existing desktop capture scripts and actual installed binaries. Treat inaccessible macOS capture as unavailable. AUR/Nix/Chocolatey/Flathub/Snap are later candidates, not current supported channels.

The workflow runs fixture tests and regenerates verified candidates on a release, daily, or manual request. Fixture tests do not constitute native installation certification. No placeholder manifest is published.

The dry-run suite exercises the complete pipeline with generated PE/ZIP/tar/plist fixtures, corrupt assets, missing releases, draft exclusion, version ordering, stale output refusal and deterministic output. Fixtures are not runnable application binaries and never uploaded as public package candidates. For an actual public stable release the workflow repeats generation for the same version and compares every output byte, including provenance. The provenance file records exact release hashes, URLs, sizes and generated candidate hashes. Merge this workflow before tagging if possible; a daily run on the default branch can catch an earlier publication. Native installed-package validation remains a separate required gate.

Release events select the exact triggering stable tag, including when a newer stable release already exists. Prerelease events do not generate candidates. Manual runs can select a specific public version. The official Scoop schema is pinned to ScoopInstaller/Scoop commit fdd8f6a77e42e9650a53b0a6f033b92f263e6dc5. Native Homebrew on Linux and macOS loads the definitions from a private local tap, confirms the expected version and fetches the real package only after publication. No fixture packages are fetched or installed. The macOS cask declares the bundle's existing macOS 11 minimum; actual OS compatibility still requires runtime evidence. No automatic installation or submission is claimed by these checks.

## Regressions learned from DIYPets

DIYPets Homebrew run 48058560785 failed on GLIBC_2.43 on Ubuntu 24.04; the public candidate workflow now invokes the existing Clickless ELF ABI checker on each Linux binary before generating recipes. The synthetic tests reject GLIBC_2.43, GLIBC_PRIVATE and embedded RUNPATH. WinGet run 47929930132 and Scoop run 47928357551 failed during GUI launch (OpenGL); a package install or CLI version does not certify the GUI. Published Clickless packages now have real Homebrew and Scoop install/launch/uninstall gates, with native screenshots and process evidence. Linux uses the private uinput fixture rather than real host keyboards; macOS capture unavailability is not certification. Candidate bundles are rechecked on consuming runners. Nix and Arch GUI failures in DIYPets justify deferring those recipes until their own native input/graphics gates can run. No app code changes, no external publishing, no upgrade claim before a second release exists.

Native dry runs also compile a small disposable ELF fixture and run the actual readelf-based ABI checker. Windows runs bootstrap Scoop into a fresh runner directory and report its real revision even without a public release; no application installation is attempted without one. Linux package prerequisites must be present before the formula's version or dynamic-link checks. Nix/Arch DIYPets logs also show a GTK menu panic, so the Clickless Linux desktop test uses its existing real StatusNotifier host and private keyboard fixture, not the DIYPets GTK tray implementation.

The read-only update planner runs only after published candidate generation and all Homebrew/Scoop installed-package gates succeed. It inspects exact main commits in the package repositories, refuses downgrades or same-version changes, and detects prior deterministic branches, previous PRs and overlapping open PRs. It reports first additions or version updates with destination base SHAs, without making any external writes. This is preparation for automated package updates, not automatic submission. Manual review is still required; rerun against current destination state before any actual proposal.

Before any Homebrew Ruby is loaded or Scoop package is installed, verify the exact artifact file set, reject symlinks, and compare its provenance against the current official published release metadata. Release version syntax is canonical (no leading-zero components). The separate destination probe exercises live package repository API access even before a public release exists; it never prepares or submits a package. The actual planner also revalidates public metadata. Unexpected existing formula/cask URLs require manual review.

## Prepublication installed-package gate

PR #7 merged at 2373e5564fe8e5003711e0194d09ea02f496e1b1 with an identical tree to its tested head db5c5d728f9da056509489a9d14bc6f70bba01ea. The separate prepublication workflow verifies the exact successful CI run 48071941313, its artifact metadata digest/size, archive layout, current runtime/build inputs and main ancestry before installing real archives through isolated Scoop and Homebrew definitions served on runner loopback. The local-only definitions are never uploaded or promoted; only source and desktop evidence is retained. A manual run can select a newer exact successful CI run and SHA. Actual public release validation remains separate. A screenshot permission failure stays a failed certification, not a pass. No package publishing or tagging.
