# Clickless: SignPath Foundation application draft

**Not submitted.** The owner should review the [current Foundation terms](https://signpath.org/terms) and use the application route on the [Foundation website](https://signpath.org/) only after the open items below are cleared.

| Field | Proposed answer |
| --- | --- |
| Project | Clickless |
| Public source | https://github.com/smresponsibilities/clickless |
| Project and download instructions | https://shivammahajan.com/clickless/ and https://github.com/smresponsibilities/clickless/releases/latest |
| Released distribution | Existing Windows x64 portable ZIP. The current public asset is not asserted to be Foundation-signed. |
| Purpose | Keyboard-driven pointer navigation using labeled screen grids and keyboard movement. |
| License | Project code MIT OR Apache-2.0. Audit bundled asset licenses and dependencies independently. |
| Build system and requested files | GitHub-hosted GitHub Actions; three project-built PE binaries only, inside the Windows ZIP after signing. |
| Responsible owner | Shivam Mahajan (`smresponsibilities`); owner supplies the contact and confirms actual signer/approver roles. |

**Before submitting:** Confirm eligibility of the released artifact and bundled content, enforced PE metadata for each executable, and actual use of MFA and manual approval. Publish the policy and truthful privacy disclosure; ask the Foundation to approve the exact artifact configuration and trusted-build settings. Do not paste a signing token or certificate secret into a PR, issue, chat, or form.

Proposed README/download-page snippet (only after approval and activation):

> [Code signing policy](https://github.com/smresponsibilities/clickless/blob/main/CODE_SIGNING.md)  
> Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

The [workflow sketch](signpath-release-snippet.yml) is stored outside `.github/workflows` and its job is also hard-disabled. It never publishes a release, pushes a manifest, or submits an application.
