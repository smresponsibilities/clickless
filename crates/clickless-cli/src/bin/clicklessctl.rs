//! Console diagnostic target. Always keeps stdout/stderr so `--help`,
//! `--version`, `--check-config`, `--smoke-output` and `--no-tray` stay
//! readable from a terminal. Shares `clickless_cli::run` with the GUI target.

use std::process;

#[path = "../semantic_ctl.rs"]
mod semantic_ctl;

fn main() {
    #[cfg(all(windows, feature = "semantic-hints"))]
    if let Some(result) = clickless_platform::windows::hint_probe::transport::worker_entry() {
        process::exit(if result.is_ok() { 0 } else { 1 });
    }
    if let Err(err) = run() {
        eprintln!("{err}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "semantic") {
        let listing = semantic_ctl::parse(&args[1..])?;
        #[cfg(all(windows, feature = "semantic-hints"))]
        return supervise_probe(listing);
        #[cfg(not(all(windows, feature = "semantic-hints")))]
        {
            let _ = listing;
            return Err(
                "Semantic listing requires Windows and the semantic-hints build feature.".into(),
            );
        }
    }
    if args.iter().any(|arg| arg == "--check-semantic-aliases") {
        if let [flag, path] = args.as_slice()
            && flag == "--check-semantic-aliases"
            && !path.starts_with('-')
        {
            return check_semantic_aliases(std::path::Path::new(path));
        }
        return Err("Usage: clicklessctl --check-semantic-aliases FILE".into());
    }
    if args.iter().any(|arg| arg == "--preview-semantic-aliases") {
        if args.as_slice() != ["--preview-semantic-aliases"] {
            return Err("Usage: clicklessctl --preview-semantic-aliases".into());
        }
        #[cfg(all(windows, feature = "semantic-hints"))]
        {
            return preview_semantic_aliases();
        }
        #[cfg(not(all(windows, feature = "semantic-hints")))]
        return Err("Saved label preview requires a Windows semantic-hints build.".into());
    }
    #[cfg(all(windows, feature = "semantic-hints"))]
    if args.as_slice() == ["--inspect-hints-json-worker"] {
        clickless_platform::windows::hint_probe::verify_startup_dpi()?;
        let stats = clickless_platform::windows::hint_probe::inspect()?;
        println!(
            "{{\"schema\":1,\"scope\":\"foreground\",\"visited\":{},\"candidates\":{}}}",
            stats.visited, stats.candidates
        );
        return Ok(());
    }
    if args.as_slice() == ["--help"] || args.as_slice() == ["-h"] {
        clickless_cli::run()?;
        #[cfg(all(windows, feature = "semantic-hints"))]
        println!(
            "    semantic list [--json]          Inspect aggregate counts in the current window; never dispatches input"
        );
        println!(
            "    --check-semantic-aliases FILE    Validate an offline alias draft; never activates labels"
        );
        #[cfg(all(windows, feature = "semantic-hints"))]
        println!(
            "    --preview-semantic-aliases       Check the local rules against a foreground app without activating labels"
        );
        return Ok(());
    }
    #[cfg(all(windows, feature = "semantic-hints"))]
    if args.as_slice() == ["--smoke-a11y-worker"] {
        let executable = std::env::current_exe().map_err(|_| "Cannot resolve worker executable")?;
        return clickless_platform::windows::hint_probe::transport::smoke_worker(&executable);
    }
    if args
        .iter()
        .any(|arg| arg == "--inspect-hints" || arg == "--inspect-hints-worker")
    {
        if args.len() != 1 {
            return Err("Hint inspection must be used as a standalone argument.".into());
        }
        #[cfg(all(windows, feature = "semantic-hints"))]
        {
            clickless_platform::windows::hint_probe::verify_startup_dpi()?;
            if args[0] == "--inspect-hints-worker" {
                let stats = clickless_platform::windows::hint_probe::inspect()?;
                println!(
                    "Read-only UIA probe: {} nodes visited; {} candidate hints.",
                    stats.visited, stats.candidates
                );
                return Ok(());
            }
            return supervise_probe(semantic_ctl::Listing::Human);
        }
        #[cfg(not(all(windows, feature = "semantic-hints")))]
        return Err(
            "Hint inspection requires Windows and the semantic-hints build feature.".into(),
        );
    }
    clickless_cli::run()
}

fn check_semantic_aliases(path: &std::path::Path) -> Result<(), String> {
    use clickless_core::hints::alias_book::{AliasBook, MAX_ALIAS_FILE_BYTES};
    use std::io::Read;

    let metadata = std::fs::symlink_metadata(path).map_err(|_| "Alias draft file unavailable")?;
    if !metadata.is_file() || metadata.len() > MAX_ALIAS_FILE_BYTES as u64 {
        return Err("Alias draft must be a regular local file of at most 16384 bytes.".into());
    }
    let mut content = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "Alias draft file unavailable")?
        .take(MAX_ALIAS_FILE_BYTES as u64 + 1)
        .read_to_end(&mut content)
        .map_err(|_| "Cannot read alias draft file")?;
    let text = std::str::from_utf8(&content).map_err(|_| "Alias draft is not UTF-8")?;
    let book = AliasBook::parse_with_location(text).map_err(|issue| {
        use clickless_core::hints::alias_book::DraftLocation;
        let error = issue.error;
        match issue.location {
            Some(DraftLocation::Line(line)) => {
                format!("Invalid alias draft: {error:?} (line {line})")
            }
            Some(DraftLocation::Rule(rule)) => {
                format!("Invalid alias draft: {error:?} (rule {rule})")
            }
            Some(DraftLocation::RulePair { first, second }) => {
                format!("Invalid alias draft: {error:?} (rules {first} and {second})")
            }
            None => format!("Invalid alias draft: {error:?}"),
        }
    })?;
    let count = book.rule_count();
    let noun = if count == 1 { "rule" } else { "rules" };
    println!("Alias draft valid: {count} {noun}. No labels activated.");
    Ok(())
}

#[cfg(any(all(windows, feature = "semantic-hints"), test))]
fn alias_preview_message(
    preview: clickless_core::hints::alias_book::AliasPreview,
) -> (String, bool) {
    use clickless_core::hints::alias_book::AliasPreview;

    let reason = match preview {
        AliasPreview::Routes {
            configured,
            eligible,
        } => {
            let all = eligible != 0 && configured == eligible;
            return (
                format!(
                    "Saved label preview: {eligible}/{configured} rules match current native controls. No labels activated."
                ),
                all,
            );
        }
        AliasPreview::FileUnavailable => {
            "local alias file unavailable; use the fixed local profile path"
        }
        AliasPreview::InvalidRules => {
            "invalid local rules; use --check-semantic-aliases to validate the file"
        }
        AliasPreview::UnattestedApp => "window owner is not an attested same-user packaged app",
        AliasPreview::NoRulesForAppBuild => "no rules for this exact app/build and Windows user",
        AliasPreview::UnattestedRoot => {
            "app-owned window root or its stable AutomationId is unavailable"
        }
        AliasPreview::IncompleteDiscovery => {
            "no complete verified provider-point discovery for this window"
        }
        AliasPreview::AmbiguousTarget => "multiple local rules resolve to the same live target",
        AliasPreview::RulesChanged => "local alias file changed during the preview; check it again",
    };
    (
        format!("Saved label preview: {reason}. No labels activated."),
        false,
    )
}

#[cfg(any(all(windows, feature = "semantic-hints"), test))]
fn alias_report_message(
    report: &clickless_core::hints::alias_book::AliasPreviewReport,
) -> (String, bool) {
    use clickless_core::hints::alias_book::AliasRouteStatus;
    use std::fmt::Write;
    let (mut message, ready) = alias_preview_message(report.summary());
    for row in report.rows() {
        let reason = match row.status {
            AliasRouteStatus::Ready => "eligible",
            AliasRouteStatus::MissingRoute => "root or child route not found",
            AliasRouteStatus::RepeatedSiblingId => "route uses an ID repeated among siblings",
            AliasRouteStatus::IneligibleControl => "no eligible visible control with this role",
            AliasRouteStatus::Incomplete => "could not verify; reopen the app view and check again",
        };
        let _ = write!(message, "\n  Rule {}: {reason}.", row.number);
    }
    if report
        .rows()
        .iter()
        .any(|row| row.status == AliasRouteStatus::Incomplete)
    {
        message.push_str("\nSaved label mode stays off when the scan is incomplete.");
    }
    (message, ready)
}

#[cfg(all(windows, feature = "semantic-hints"))]
fn preview_semantic_aliases() -> Result<(), String> {
    use std::time::Duration;

    println!("Switch to the app to check within three seconds. No input will be injected.");
    std::thread::sleep(Duration::from_secs(3));
    let executable = std::env::current_exe().map_err(|_| "Cannot resolve worker executable")?;
    let preview =
        clickless_platform::windows::hint_probe::transport::preview_foreground_saved_labels(
            &executable,
        )?;
    let (message, passed) = alias_report_message(&preview);
    println!("{message}");
    if passed {
        Ok(())
    } else {
        Err("Saved label preview did not resolve all rules in scope.".into())
    }
}

#[cfg(all(windows, feature = "semantic-hints"))]
fn supervise_probe(listing: semantic_ctl::Listing) -> Result<(), String> {
    use std::process::Command;
    use std::time::{Duration, Instant};

    eprintln!("Switch to the window to inspect within three seconds. No input will be injected.");
    std::thread::sleep(Duration::from_secs(3));
    let exe = std::env::current_exe().map_err(|_| "Cannot resolve diagnostic executable")?;
    let mut child = Command::new(exe)
        .arg(match listing {
            semantic_ctl::Listing::Human => "--inspect-hints-worker",
            semantic_ctl::Listing::Json => "--inspect-hints-json-worker",
        })
        .spawn()
        .map_err(|_| "Cannot start hint diagnostic worker")?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return if status.success() {
                    Ok(())
                } else {
                    Err("Hint diagnostic did not complete successfully.".into())
                };
            }
            Ok(None) if start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                if child.kill().is_err() {
                    return Err("Hint worker termination failed; cleanup is unconfirmed.".into());
                }
                let cleanup = Instant::now();
                loop {
                    match child.try_wait() {
                        Ok(Some(_)) => {
                            return Err("Hint diagnostic timed out; worker exited.".into());
                        }
                        Ok(None) if cleanup.elapsed() < Duration::from_secs(1) => {
                            std::thread::sleep(Duration::from_millis(25));
                        }
                        _ => return Err("Hint worker exit could not be confirmed.".into()),
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod preview_tests {
    use super::alias_preview_message;
    use clickless_core::hints::alias_book::AliasPreview;

    #[test]
    fn detailed_preview_distinguishes_repairable_rows_and_refuses_incomplete_survey() {
        use clickless_core::hints::alias_book::{
            AliasPreviewReport, AliasRouteRow, AliasRouteStatus::*,
        };
        let row = |number, status| AliasRouteRow { number, status };
        let report = AliasPreviewReport::from_rows(vec![
            row(1, Ready),
            row(3, MissingRoute),
            row(4, RepeatedSiblingId),
            row(6, IneligibleControl),
            row(7, Incomplete),
        ])
        .unwrap();
        let (message, pass) = super::alias_report_message(&report);
        assert!(!pass);
        for text in [
            "1/5",
            "Rule 1: eligible",
            "Rule 3: root or child route not found",
            "Rule 4: route uses an ID repeated among siblings",
            "Rule 6: no eligible visible control",
            "Rule 7: could not verify",
            "Saved label mode stays off",
            "No labels activated",
        ] {
            assert!(message.contains(text), "missing {text}");
        }
        let good = AliasPreviewReport::from_rows(vec![row(7, Ready)]).unwrap();
        assert!(super::alias_report_message(&good).1);
        let changed = AliasPreviewReport::summary_only(AliasPreview::RulesChanged);
        let (message, pass) = super::alias_report_message(&changed);
        assert!(!pass && message.contains("changed during the preview"));
    }

    #[test]
    fn full_count_is_required_and_preview_text_never_prints_selector_data() {
        let (ready, pass) = alias_preview_message(AliasPreview::Routes {
            configured: 2,
            eligible: 2,
        });
        assert!(pass);
        assert!(ready.contains("2/2") && ready.contains("No labels activated"));
        for (status, text) in [
            (
                AliasPreview::Routes {
                    configured: 2,
                    eligible: 1,
                },
                "1/2",
            ),
            (AliasPreview::UnattestedRoot, "window root"),
            (AliasPreview::UnattestedApp, "same-user packaged app"),
            (AliasPreview::InvalidRules, "--check-semantic-aliases"),
        ] {
            let (message, pass) = alias_preview_message(status);
            assert!(!pass);
            assert!(message.contains(text));
            assert!(message.contains("No labels activated"));
        }
    }
}
