# Clickless agent instructions

Read CONTRIBUTING.md before editing runtime code and preserve the three-crate workspace. Treat the native input safety checks and release acceptance requirements as mandatory; compilation is not native runtime validation.

For distribution work, read [docs/distribution-tracker.md](docs/distribution-tracker.md). Check existing PRs, issues, review comments and exact-head CI before acting. Update the tracker when evidence changes, not on every scan. Do not open duplicate PRs, misrepresent platform support or bypass upstream acceptance rules. Do not tag or publish releases until the release gates and owner review are satisfied. Use dedicated branches for changes; do not modify unrelated PRs or main without approval.

When an external write returns HTTP 403, retain the verified branch and provide the owner with a compare link and exact PR title/body. Do not retry unchanged permission failures. Never count a prepared branch as an opened PR.

## Platform expansion priority

Prioritize actual installation channels over optional signing, SBOM, attestation and shared-workflow refactoring. Follow the ordered platform backlog in [docs/distribution-tracker.md](docs/distribution-tracker.md#platform-expansion-backlog). Complete existing channel PRs before opening duplicates; resolve current-head failures and respect stacked PR dependencies. Free routes first. Do not purchase accounts, paid certificates, hosting or subscriptions. Do not tag, publish, merge or submit externally without the relevant owner authorization and verified upstream eligibility. Keep package-only changes separate from runtime changes.

Every channel must use an exact verified stable release or clearly labeled prepublication CI artifact. Validate checksum, platform architecture, system dependencies, package-manager syntax, installation, native process/window evidence, and removal; test upgrade when an earlier compatible release exists. Test in an isolated supported environment with real screenshots where possible; explicitly report unsupported, skipped and unavailable tests rather than counting them as passes. Never expose private artifact URLs as public downloads or weaken sandbox/input permissions to make CI pass. Record platform, version, exact SHA, CI links and status separately from catalog acceptance.

For new catalog or directory candidates, check current official rules, fees, eligibility, existing listings, open/closed proposals, actual intake and account requirements before writing. Do not open redundant submissions or automate reviews, votes or unsolicited promotion. Report actionable blockers and real evidence; keep user acquisition and raw downloads separate from accepted package listings.
