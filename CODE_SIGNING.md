# Code signing policy (draft, not active)

Clickless has not activated SignPath signing. This policy is proposed for the public Windows x64 portable package and only its three first-party executables: `clickless.exe`, `clicklessctl.exe`, and `clickless-settings.exe`. Do not sign vendor binaries, test helpers, unreviewed forks, or privately built files. Windows Authenticode does not notarize macOS builds or guarantee that SmartScreen will show no warnings.

## Roles and approval

- **Committers:** the repository owner, [Shivam Mahajan](https://github.com/smresponsibilities), and any other maintainers explicitly authorized by the owner before enrollment.
- **Reviewers:** owner-designated maintainers. Review outside contributions, and especially any build, workflow, dependency, or signing-policy change, before merge.
- **Signing approvers:** the owner and any additional approvers explicitly authorized by the owner and configured in SignPath. Approval is per signing request after checking the exact source commit, version, hosted CI, and unsigned digest. Use multifactor authentication on GitHub and SignPath.

## Source and artifact integrity

Use public reviewed source from the [Clickless repository](https://github.com/smresponsibilities/clickless), on a GitHub-hosted runner and with SignPath build-origin verification enabled. Configure file restrictions for those three exact paths and a common product name and version. Verify the PE version metadata is present on **all** executables first; do not waive missing metadata. Do not inject local binaries or build scripts. Keep the token in a restricted GitHub environment; require manual approval in SignPath, not just the workflow.

Verify each returned Authenticode signature and timestamp against the enrolled publisher, then **recompute** the signed archive and the WinGet/Scoop SHA-256 values. A failed check blocks advancement rather than falling back to unsigned assets under the same release version. Retain the run URL, commit, unsigned/signed digests, and approval evidence.

## Disclosure and activation

Before applying, confirm the roles above, review runtime and package network behavior, publish or link an accurate Clickless privacy policy, and place a link labeled **Code signing policy** on the project and release/download pages. No privacy declaration or signed-release status is inferred by this draft.

Use this attribution only after enrollment and certificate usage are confirmed: “Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).”

See [the Foundation’s conditions](https://signpath.org/terms), the [GitHub build integration](https://docs.signpath.io/trusted-build-systems/github), and the [owner application checklist](docs/packaging/SIGNPATH_APPLICATION.md).
