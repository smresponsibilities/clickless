# v0.1.3 release and distribution handoff

Base inspected: 047bfdcbdcbbda3d131dc4a7e60b65f989c99527. PR #7, #11 and #12 are reported merged; the exact main tree did not contain the three Debian candidate files. This change recovers the #12 implementation and binds it to the same-run release archive. No tag, release, external submission or package publication is implied.

## Ordered owner gates

1. Merge this PR only after exact-head release candidate checks and normal CI pass. Run Release assets on reviewed main. Retain the three installed-package evidence artifacts, Ubuntu clean-install/desktop evidence and candidate.
2. Complete CONTRIBUTING.md native keyboard suppression, nested grid, drag cleanup, permissions, settings, and Quit checks on supported hardware using the exact candidate. CI desktop screenshots are not equivalent. Record version, platform, SHA and results. macOS is ad-hoc signed/not notarized; Linux is experimental X11.
3. Once owner approves, create annotated tag matching Cargo workspace version: `git tag -a v0.1.3 -m "Clickless v0.1.3" <reviewed-main-sha>` then `git push origin v0.1.3`. The tag run rebuilds, installs the exact archives and deb, creates draft only and verifies uploaded bytes against candidate. No overwrites; on failure inspect the unpublished draft manually.
4. Download draft archives with authenticated owner access; verify SHA256SUMS and deb sidecar, repeat native checks on the actual tagged builds, verify draft-readback report and publish manually.
5. Publication triggers WinGet preflight and distribution-candidates. Require actual public asset installation, version, screenshot and uninstall tests before proposing the generated manifest files. Use the WinGet package ID smresponsibilities.clickless; use existing Scoop and Homebrew personal repos only after read-only update plans verify identity and no duplicate/downgrade. Submit separate external PRs, not speculative manifests. Check upstream eligibility for Scoop Extras and Homebrew core/cask.
6. Crates.io is separate: configure the repository Actions secret `CARGO_REGISTRY_TOKEN`, then manually dispatch Publish reviewed registry version on main after the matching stable GitHub release is public and native approval is recorded. The workflow checks the tag and workspace version, runs scripts/publish.ps1 with dependency order clickless-core, clickless-platform, clickless, then performs exact-version fresh registry installation on four runners. No registry credential is required in this PR and nothing publishes on a PR or push.
7. Confirm the public deb and its sidecar; cargo-binstall, AUR, Nix, Flatpak, official upstream package channels and other targets remain separate acceptance work. Do not claim support, catalog inclusion or unique downloads without evidence.

No tag or release was created by this PR. No package was submitted to external repositories. Existing daily public validation stays intact.

## Cancelled runner recovery (2026-12-10)

Main manual run [48317271304](https://github.com/smresponsibilities/clickless/actions/runs/48317271304), SHA dac62948525c12c4a16694490bd7de1ebafdb018, completed the builds, assembly, Windows/Linux installs and Ubuntu deb. macOS Homebrew acceptance job 148392002042 was cancelled; step logs were unavailable, so the cancellation cause is unconfirmed. Candidate artifact 16294969781 is retained. Do not infer an application defect or native success from this cancellation.

Avoid ref-shared cancellation in independent release runs and reusable package jobs. Never turn a cancellation into a pass. For this exact failure pattern, run the read-only planner:

```bash
python scripts/release_recovery.py 48317271304 dac62948525c12c4a16694490bd7de1ebafdb018
````

Review its proposed targeted `gh run rerun --job` command; it refuses a real test failure, wrong SHA, active run, missing or expired candidate, other unsuccessful jobs or any tag event. If approved, retry the single cancelled job using the retained candidate, not all builds. Confirm that all jobs and genuine macOS screenshot evidence are present. The old run certifies only its original SHA. For a new reviewed main commit, run a fresh candidate. A cancelled job still blocks tagging and publication. No screenshots or gates are bypassed.

Local regression: ten consecutive runs of the recovery fixture suite, each testing one permitted and nine rejected scenarios (100 cases total); these are simulated metadata checks, not ten native CI runs.

## Tagged run Windows cold-start failure (2026-12-10)

Tag v0.1.3 points to 7f34f372068439e8aa9e10d37f514be95284bf0a. [Release run 48417259196](https://github.com/smresponsibilities/clickless/actions/runs/48417259196) first attempt failed in [Windows job 148708853047](https://github.com/smresponsibilities/clickless/actions/runs/48417259196/job/148708853047): Practice creation exceeded the five-second XAML startup deadline; four other tests failed on the poisoned serialization mutex. Screenshot upload was subsequently attempted although the capture step never ran. The ARM macOS job was cancelled without logs; cause unknown. All six jobs of [main CI 48416215712](https://github.com/smresponsibilities/clickless/actions/runs/48416215712) passed on the identical commit. Requested failed-job rerun of the immutable original tag; no tag was moved or release published.

Follow-up: increase bounded XAML initialization allowance from 5 to 20 seconds without changing normal UI request deadlines; avoid cascading poison errors on the test-only serialization lock; retain mandatory screenshot upload after capture actually runs. Add ten fresh native Windows test processes with a minimum of five executed passing tests each. Any failure blocks CI; no retry-to-green or skipped tests. This is an attempted cold-start fix, not proof of the underlying runner scheduling cause. Native repetition and full CI must pass before declaring the new code validated. The existing tag cannot include this follow-up; if the owner wants its fixes in a published binary, use a reviewed new version/tag rather than force-push the existing one.

## Main CI: native first-window construction timeout (2026-12-10)

Run 48448760180 at 3cb45689eb529acf560c162959db7023bce80914: Linux, both macOS architectures and RustSec passed; Windows platform library passed 162/163 tests, Practice creation failed on the synchronous dispatcher reply, not dispatcher startup. Main and docs branch are not fully green. Distinguish the 20-second dispatcher startup allowance from the 5-second steady-state request deadline. Give Home and Practice creation a separate bounded 20-second request budget (resource loading and native overlay creation occur after dispatcher readiness); ordinary calls keep 5 seconds. No retry, no skipped tests; late unreceived creation results are dropped on the dispatcher as before. Enable existing ten fresh WinUI process tests on every Windows run. This is a bounded latency mitigation, not proof of an underlying driver or scheduling root cause; exact new-head CI must pass. No retag or publication.
