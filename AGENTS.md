# Clickless agent instructions

Read CONTRIBUTING.md before editing runtime code and preserve the three-crate workspace. Treat the native input safety checks and release acceptance requirements as mandatory; compilation is not native runtime validation.

For distribution work, read [docs/distribution-tracker.md](docs/distribution-tracker.md). Check existing PRs, issues, review comments and exact-head CI before acting. Update the tracker when evidence changes, not on every scan. Do not open duplicate PRs, misrepresent platform support or bypass upstream acceptance rules. Do not tag or publish releases until the release gates and owner review are satisfied. Use dedicated branches for changes; do not modify unrelated PRs or main without approval.

When an external write returns HTTP 403, retain the verified branch and provide the owner with a compare link and exact PR title/body. Do not retry unchanged permission failures. Never count a prepared branch as an opened PR.
