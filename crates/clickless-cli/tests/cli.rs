use std::process::Command;

// Console assertions run against clicklessctl: clickless.exe is the GUI
// subsystem target and has no console for readable output.
fn ctl() -> String {
    env!("CARGO_BIN_EXE_clicklessctl").to_string()
}

#[test]
fn unsupported_invocations_fail_instead_of_claiming_initialization() {
    for args in [
        vec!["clickless://show-overlay"],
        vec!["--config"],
        vec!["--unknown"],
    ] {
        let output = Command::new(ctl()).args(&args).output().unwrap();
        assert!(!output.status.success(), "accepted {args:?}");
        assert!(!String::from_utf8_lossy(&output.stdout).contains("initialized successfully"));
    }
    #[cfg(all(not(windows), not(feature = "gpui-settings")))]
    {
        let output = Command::new(env!("CARGO_BIN_EXE_clickless-settings"))
            .output()
            .unwrap();
        assert!(!output.status.success(), "unsupported Settings must fail");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Settings UI is unavailable"));
    }
}

#[test]
fn explicit_validation_and_information_commands_succeed() {
    for args in [vec!["--check-config"], vec!["--help"], vec!["--version"]] {
        let output = Command::new(ctl()).args(args).output().unwrap();
        assert!(output.status.success());
    }
    let output = Command::new(ctl())
        .args([
            "--check-config",
            "--config",
            "missing-config-for-cli-test.toml",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("IO error"));
}

#[test]
fn read_only_validation_rejects_version_or_help_instead_of_returning_false_success() {
    for args in [
        ["--check-config", "--version"],
        ["--version", "--check-config"],
        ["--check-config", "--help"],
        ["--help", "--check-config"],
    ] {
        let output = Command::new(ctl()).args(args).output().unwrap();
        assert!(
            !output.status.success(),
            "accepted conflicting flags {args:?}"
        );
        assert!(output.stdout.is_empty(), "printed an unrelated success");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("--check-config")
                || String::from_utf8_lossy(&output.stderr).contains("--help cannot")
        );
    }
}

#[test]
fn validation_checks_real_profile_config_without_creating_or_editing_it() {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn validation_at(root: &Path) -> Command {
        let mut command = Command::new(ctl());
        command
            .env("HOME", root)
            .env("APPDATA", root)
            .arg("--check-config");
        command
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "clickless-validation-{}-{nonce}",
        std::process::id()
    )));
    fs::create_dir(&scratch.0).unwrap();
    let base = if cfg!(windows) {
        scratch.0.clone()
    } else {
        scratch.0.join(".config")
    };
    let config = base.join("clickless").join("clickless.toml");

    let defaults = validation_at(&scratch.0).output().unwrap();
    assert!(defaults.status.success());
    assert!(String::from_utf8_lossy(&defaults.stdout).contains("Pointer runtime is not started."));
    assert!(
        !config.parent().unwrap().exists(),
        "validation created a profile directory"
    );
    let unresolved = Command::new(ctl())
        .arg("--check-config")
        .env_remove("HOME")
        .env_remove("APPDATA")
        .output()
        .unwrap();
    assert!(
        !unresolved.status.success(),
        "unknown profile location reported as valid"
    );
    assert!(String::from_utf8_lossy(&unresolved.stderr).contains("not set"));

    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let search_first = b"semantic_hotkey = \"F8-search\"\n";
    fs::write(&config, search_first).unwrap();
    let output = validation_at(&scratch.0).output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("Pointer runtime is not started."));
    assert_eq!(fs::read(&config).unwrap(), search_first);
    fs::remove_file(&config).unwrap();

    fs::create_dir(&config).unwrap();
    let unreadable = validation_at(&scratch.0).output().unwrap();
    assert!(
        !unreadable.status.success(),
        "directory reported as valid config"
    );
    assert!(String::from_utf8_lossy(&unreadable.stderr).contains("IO error"));
    fs::remove_dir(&config).unwrap();

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(scratch.0.join("missing.toml"), &config).unwrap();
        let broken = validation_at(&scratch.0).output().unwrap();
        assert!(
            !broken.status.success(),
            "dangling config symlink reported as valid"
        );
        assert!(
            fs::symlink_metadata(&config)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        fs::remove_file(&config).unwrap();
        // A broken link to the entire profile directory is not a fresh install.
        let parent = config.parent().unwrap();
        fs::remove_dir(parent).unwrap();
        std::os::unix::fs::symlink(scratch.0.join("missing-profile"), parent).unwrap();
        let broken_parent = validation_at(&scratch.0).output().unwrap();
        assert!(
            !broken_parent.status.success(),
            "dangling profile directory was treated as first run"
        );
        assert!(String::from_utf8_lossy(&broken_parent.stderr).contains("IO error"));
        assert!(fs::symlink_metadata(parent).unwrap().is_symlink());
        fs::remove_file(parent).unwrap();
        fs::create_dir(parent).unwrap();
    }

    let invalid = b"[settings]\nhold_ms = 0\n";
    fs::write(&config, invalid).unwrap();
    let rejected = validation_at(&scratch.0).output().unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("hold_ms"));
    assert_eq!(fs::read(&config).unwrap(), invalid);
    let explicit = scratch.0.join("valid config.toml");
    fs::write(&explicit, b"[settings]\nhold_ms = 350\n").unwrap();
    let accepted = validation_at(&scratch.0)
        .arg("--config")
        .arg(&explicit)
        .output()
        .unwrap();
    assert!(accepted.status.success(), "valid explicit file rejected");
    assert_eq!(fs::read(&config).unwrap(), invalid);
    assert_eq!(fs::read(&explicit).unwrap(), b"[settings]\nhold_ms = 350\n");
}

#[test]
fn help_advertises_bounded_output_smoke_path() {
    let output = Command::new(ctl()).arg("--help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--smoke-output"));
    assert!(stdout.contains("--settings"));
    assert!(stdout.to_lowercase().contains("cursor"));
}

#[test]
#[cfg(feature = "gpui-settings")]
fn primary_cli_opens_settings_help_without_a_window() {
    let output = Command::new(ctl())
        .args(["--settings", "--help"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "documented Settings command failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("clickless-settings"));
}

/// The GUI target reports explicit-command errors through the dialog plus
/// the local log instead of stderr: a bad config still fails loudly.
/// (MessageBoxW returns immediately in a headless session.)
///
/// Windows-only: the log location is derived from LOCALAPPDATA, which is the
/// Windows variable. On linux and macos the same fault is written under the
/// XDG/HOME data dir, so this assertion is about the Windows GUI target.
#[test]
#[cfg(windows)]
fn gui_target_logs_explicit_command_errors_instead_of_stderr() {
    let dir = std::env::temp_dir().join("clickless-gui-cli-test");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gui = env!("CARGO_BIN_EXE_clickless").to_string();
    let output = Command::new(gui)
        .env("LOCALAPPDATA", &dir)
        .env("CLICKLESS_NO_DIALOG", "1")
        .args([
            "--check-config",
            "--config",
            "missing-config-for-cli-test.toml",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    let log = std::fs::read_to_string(dir.join("clickless").join("clickless.log")).unwrap();
    assert!(log.contains("IO error"), "log names the fault: {log}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn checks_editable_semantic_alias_file_without_starting_input_or_echoing_selectors() {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "clickless-alias-draft-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("aliases.toml");
    let sample = include_bytes!("../../../configs/semantic-aliases.example.toml");
    fs::write(&path, sample).unwrap();

    let candidate = Command::new(ctl())
        .env_remove("HOME")
        .env_remove("APPDATA")
        .arg("--check-semantic-aliases")
        .arg(&path)
        .output()
        .unwrap();
    assert!(candidate.status.success(), "{:?}", candidate.stderr);
    assert!(String::from_utf8_lossy(&candidate.stdout).contains("1 rule. No labels activated."));
    assert_eq!(fs::read(&path).unwrap(), sample);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);

    let bad =
        String::from_utf8_lossy(sample).to_string() + "runtime_id = \"must-not-be-printed\"\n";
    fs::write(&path, &bad).unwrap();
    let rejected = Command::new(ctl())
        .arg("--check-semantic-aliases")
        .arg(&path)
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    let error = String::from_utf8_lossy(&rejected.stderr);
    assert!(error.contains("BadFormat"), "{error}");
    assert!(!error.contains("must-not-be-printed"));
    assert_eq!(fs::read_to_string(&path).unwrap(), bad);

    let conflicting = Command::new(ctl())
        .arg("--check-semantic-aliases")
        .arg(&path)
        .arg("--settings")
        .output()
        .unwrap();
    assert!(!conflicting.status.success());
    assert!(String::from_utf8_lossy(&conflicting.stderr).contains("Usage:"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn refuses_mixed_alias_preview_without_reading_the_native_desktop() {
    let bad = Command::new(ctl())
        .args(["--preview-semantic-aliases", "--settings"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(
        String::from_utf8_lossy(&bad.stderr)
            .contains("Usage: clicklessctl --preview-semantic-aliases")
    );
    assert!(bad.stdout.is_empty());
}

#[test]
fn alias_check_reports_original_rule_ordinals_without_echoing_contents() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "clickless-alias-locator-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("private-filename.toml");
    let inputs = [
        (
            r#"version = 1
[[labels]]
scope = { app = "OtherApp", profile = "lab", build = "Build" }
route = ["GoldenRoot", "DifferentAppControl"]
role = "button"
label = "a"
[[labels]]
scope = { app = "SecretApp", profile = "lab", build = "Build" }
route = ["PrivateRoot", "CustomerIdentifier"]
role = "button"
label = "d"
[[labels]]
scope = { app = "SecretApp", profile = "lab", build = "Build" }
route = ["PrivateRoot", "PrivateAction"]
role = "button"
label = "ds"
"#,
            "LabelConflict (rules 2 and 3)",
        ),
        (
            "version = 1\n# PrivateRoot\nlabels = [ { route = [\"CustomerIdentifier\" } ]\n",
            "BadFormat (line 3)",
        ),
    ];
    for (draft, expected) in inputs {
        std::fs::write(&path, draft).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_clicklessctl"))
            .arg("--check-semantic-aliases")
            .arg(&path)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let report = String::from_utf8(out.stderr).unwrap();
        assert!(report.contains(expected), "{report}");
        assert!(
            ![
                "private-filename",
                "SecretApp",
                "CustomerIdentifier",
                "PrivateRoot"
            ]
            .iter()
            .any(|secret| report.contains(secret)),
            "{report}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), draft.as_bytes());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
