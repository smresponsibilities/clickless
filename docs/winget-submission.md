# WinGet submission checklist

Target package: `smresponsibilities.clickless`, display name Clickless.

This is preparation, not an existing catalog entry. Do not claim WinGet installation works until the upstream PR is merged and the live catalog is tested.

1. Merge the release engineering PR after native acceptance and security review. Publish a stable versioned release only after the release approval gate; never replace existing assets.
2. Generate manifests with `python scripts/prepare_winget.py <version> --out winget-out` or the WinGet preflight workflow after publication. The generator requires a public non-prerelease tag, exact archive layout, AMD64 PE32+ binaries, and matching published SHA256SUMS and GitHub asset metadata.
3. Review the dependencies. The candidate PE report confirms the VC++ Redistributable; the framework-dependent WinUI route warrants the Windows App Runtime 2 dependency. Verify the current dependency IDs and native UI path on a clean Windows machine; do not infer deployment success from a developer runner.
4. Run `winget validate --manifest <generated-directory>` and locally install the manifest in Windows Sandbox or a disposable VM (Microsoft's manifest testing procedure). Verify all three aliases, real desktop UI, uninstall, and upgrade. Retain screenshots and logs; do not use expiring Actions artifacts as InstallerUrl.
5. Check upstream for duplicate package IDs and open PRs. Branch from current microsoft/winget-pkgs master on the existing fork. Submit only the three generated manifest files with a concise, truthful description. Do not assert passing checks before they run.
6. After approval and catalog propagation, verify `winget install --id smresponsibilities.clickless -e` and `winget install clickless` before updating installation docs.

References:
- https://github.com/microsoft/winget-pkgs/pull/487350 (accepted DIYPets submission and dependency correction)
- https://learn.microsoft.com/en-us/windows/package-manager/package/repository
- https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/deploy-unpackaged-apps
- https://github.com/microsoft/winget-pkgs/pull/483906 (Windows App Runtime 2 package)

## Published v0.1.3 scope regression

[First public acceptance run 48435716589](https://github.com/smresponsibilities/clickless/actions/runs/48435716589) validated all three manifests, then stopped during dependency resolution: `No suitable installer found for manifest: Microsoft.WindowsAppRuntime.2 version 2.7.0`. The [upstream runtime installer](https://github.com/microsoft/winget-pkgs/blob/master/manifests/m/Microsoft/WindowsAppRuntime/2/2.7.0/Microsoft.WindowsAppRuntime.2.installer.yaml) requires elevation. WinGet's [documented dependency scope limitation](https://github.com/microsoft/winget-pkgs/issues/152555) means forcing `--scope user` can eliminate suitable dependency installers; ordinary preference is not a requirement. Remove the hard scope argument from install/uninstall, select the public winget dependency source, and accept either default portable root. Keep both declared dependencies; do not preinstall the runtime or use --skip-dependencies to obtain a pass.

First-party packaging PRs now run real published-release acceptance in addition to fixture validation. Record actual scope, exact installed hashes for all three executables, version, registered App Runtime packages, native desktop evidence, uninstall result and available WinGet logs. Do not submit externally until the actual public-package test passes. No released bytes, tag, checksum or runtime code changes. This change tests the suspected scope fix; native execution determines whether any additional upstream installer restrictions remain.

PR attempt [48436224326](https://github.com/smresponsibilities/clickless/actions/runs/48436224326) confirmed successful automatic App Runtime 2.7.0 installation, verified Clickless installation, three hashes/version/runtime registration and native capture (171858 changed samples). The remaining failure was uninstall querying the unrelated msstore source and requiring source agreements (-1978335162). Restrict uninstall to the winget source and accept source agreements noninteractively. Still require removal and complete acceptance before submitting. [Screenshot evidence from the failed cleanup run](https://github.com/smresponsibilities/clickless/actions/runs/48436224326/artifacts/16350311230).

The second attempt [48436679448](https://github.com/smresponsibilities/clickless/actions/runs/48436679448) again passed automatic dependency resolution, installed binary hashes, version, native screenshot (172285 changed samples), but uninstall restricted to `--source winget` could not find a local-only package (exit -1978335212). Use the same local manifest for uninstall, per [Microsoft's local uninstall documentation](https://learn.microsoft.com/en-us/windows/package-manager/winget/uninstall#local-uninstall), with source agreements accepted and no source restriction. Maintain executable removal and successful exit gates. No manual deletion substituted for the package manager operation.
