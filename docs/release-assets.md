# Release assets

## Candidate workflow

Run **Release assets** manually in Actions to generate a private workflow artifact named `clickless-release-candidate`. A manual run never creates a GitHub Release. The release workflow reuses CI, including Clippy, tests and native macOS bundle assembly. All jobs must succeed before assembly.

Once a candidate has passed native acceptance in CONTRIBUTING.md, merge the release workflow and create an annotated version tag matching the workspace version (for example `v0.1.3`) on a reviewed main commit. The tag workflow validates ancestry and version, rebuilds and creates a **draft** GitHub Release. Review the draft, perform native checks against the exact archives, and publish manually. Existing releases are not overwritten.

| Archive | Contents |
|---|---|
| Clickless-windows-x64.zip | Three executables, README and licenses |
| Clickless-linux-x64.tar.gz | Three executables, README, licenses, desktop entry and icons |
| Clickless-macos.zip | Universal Intel/Apple Silicon Clickless.app |
| SHA256SUMS.txt | SHA-256 of all three archives |

Windows portable distribution may require the Windows App SDK runtime when using WinUI 3; CI installs it. Linux is an experimental X11 backend and may require desktop system libraries and input-device permissions. macOS requires Accessibility permission; the archive is ad-hoc signed, not Developer ID notarized. Do not claim native runtime support from CI compilation alone.

After publication, download and verify the public archives before preparing Scoop/WinGet manifests or enabling the disabled Homebrew formula/cask. Do not use placeholder hashes. Windows MSI/EXE installer and distro packages are separate work. Registry publication is separate and uses the three-crate order in scripts/publish.ps1.

## Evidence

Baseline main CI run 47115096701 failed Clippy on all four platforms; Linux log identified manual_contains in the UI test. The release change uses contains without weakening the lint gate. Native runtime acceptance and actual release workflow runs remain open until observed.
