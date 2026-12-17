//! Console diagnostic target. Always keeps stdout/stderr so `--help`,
//! `--version`, `--check-config`, `--smoke-output` and `--no-tray` stay
//! readable from a terminal. Shares `clickless_cli::run` with the GUI target.

use std::process;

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
            return supervise_probe();
        }
        #[cfg(not(all(windows, feature = "semantic-hints")))]
        return Err(
            "Hint inspection requires Windows and the semantic-hints build feature.".into(),
        );
    }
    clickless_cli::run()
}

#[cfg(all(windows, feature = "semantic-hints"))]
fn supervise_probe() -> Result<(), String> {
    use std::process::Command;
    use std::time::{Duration, Instant};

    println!("Switch to the window to inspect within three seconds. No input will be injected.");
    std::thread::sleep(Duration::from_secs(3));
    let exe = std::env::current_exe().map_err(|_| "Cannot resolve diagnostic executable")?;
    let mut child = Command::new(exe)
        .arg("--inspect-hints-worker")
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
