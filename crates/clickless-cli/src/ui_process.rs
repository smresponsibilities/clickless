//! Separate desktop process. Runtime owns capture and acknowledges changes.
use clickless_core::config::{Config, ui_protocol};
use std::{
    io::{BufReader, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc,
};

pub enum Request {
    Apply(Box<Config>),
    Focus(bool),
    Quit,
}
pub struct UiProcess {
    child: Child,
    input: ui_protocol::UiWriter,
    requests: mpsc::Receiver<Request>,
    pub focused: bool,
    failed: bool,
}
impl UiProcess {
    pub fn spawn(config: &Config, path: &Path, home: bool) -> Result<Self, String> {
        let executable = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("clickless-settings");
        let mut command = Command::new(executable);
        command
            .args(["--runtime-unix", "--config"])
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        if home {
            command.arg("--home");
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("Cannot start desktop UI: {e}"))?;
        let pipe = child.stdin.take().ok_or("UI input pipe missing")?;
        let input = match ui_protocol::UiWriter::new(pipe) {
            Ok(input) => input,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let mut seed = Vec::new();
        if let Err(error) =
            ui_protocol::write_config(&mut seed, config).and_then(|()| input.send(seed))
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        let output = child.stdout.take().ok_or("UI output pipe missing")?;
        let (tx, requests) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut reader = BufReader::new(output);
            while let Ok(command) = ui_protocol::read_line(&mut reader) {
                let request = match command.as_str() {
                    "apply" => match ui_protocol::read_config(&mut reader) {
                        Ok(config) => Request::Apply(Box::new(config)),
                        Err(_) => break,
                    },
                    "quit" => Request::Quit,
                    "focus 1" => Request::Focus(true),
                    "focus 0" => Request::Focus(false),
                    _ => break,
                };
                if tx.send(request).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            requests,
            focused: true,
            failed: false,
        })
    }
    pub fn request(&self) -> Option<Request> {
        self.requests.try_recv().ok()
    }
    pub fn reply(&mut self, result: Result<(), String>) -> Result<(), String> {
        let text = match result {
            Ok(()) => "OK".to_string(),
            Err(e) => format!("ERR {}", e.replace(['\r', '\n'], " ")),
        };
        let result = self.input.send(format!("{text}\n").into_bytes());
        self.failed |= result.is_err();
        result
    }
    pub fn closed(&mut self) -> Result<bool, String> {
        if self.failed || self.input.is_closed() {
            return Ok(true);
        }
        self.child
            .try_wait()
            .map(|status| status.is_some())
            .map_err(|e| e.to_string())
    }
    pub fn sync(&mut self, config: &Config) -> Result<(), String> {
        let mut bytes = b"state\n".to_vec();
        let result =
            ui_protocol::write_config(&mut bytes, config).and_then(|()| self.input.send(bytes));
        self.failed |= result.is_err();
        result
    }
    pub fn show(&mut self, home: bool) -> Result<(), String> {
        let result = self.input.send(if home {
            b"show home\n".to_vec()
        } else {
            b"show\n".to_vec()
        });
        self.failed |= result.is_err();
        result
    }
}
impl Drop for UiProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(crate) struct SettingsLaunchArgs {
    pub config_path: Option<std::path::PathBuf>,
    pub connected: bool,
    pub help: bool,
}

pub(crate) fn parse_settings_args(
    args: impl IntoIterator<Item = String>,
    from_main_cli: bool,
) -> Result<SettingsLaunchArgs, String> {
    let mut parsed = SettingsLaunchArgs {
        config_path: None,
        connected: false,
        help: false,
    };
    let mut args = args.into_iter().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config" | "-c" => {
                parsed.config_path =
                    Some(args.next().ok_or("--config requires a file path")?.into());
            }
            "--home" | "--gpui" => {}
            // The public dispatcher forwards its marker, never a daemon IPC request.
            "--settings" if from_main_cli => {}
            "--runtime" | "--runtime-unix" if !from_main_cli => parsed.connected = true,
            "--help" | "-h" => {
                parsed.help = true;
                return Ok(parsed);
            }
            _ => return Err(format!("Unknown Settings argument: {arg}")),
        }
    }
    Ok(parsed)
}

pub fn run() -> Result<(), String> {
    run_settings(false)
}

pub(crate) fn run_from_main_cli() -> Result<(), String> {
    run_settings(true)
}

fn run_settings(from_main_cli: bool) -> Result<(), String> {
    let parsed = parse_settings_args(std::env::args(), from_main_cli)?;
    if parsed.help {
        println!("clickless-settings [--home] [--config FILE]");
        return Ok(());
    }
    let path = match parsed.config_path {
        Some(path) => path,
        None => clickless_core::config::default_config_path().map_err(|e| e.to_string())?,
    };
    let connected = parsed.connected;
    let mut input = BufReader::new(std::io::stdin());
    let seed = if connected {
        ui_protocol::read_config(&mut input)?
    } else if path.exists() {
        Config::load_from_file(&path).map_err(|e| e.to_string())?
    } else {
        #[cfg(target_os = "macos")]
        {
            clickless_platform::macos::default_config()
        }
        #[cfg(not(target_os = "macos"))]
        Config::default()
    };
    let replies = ui_protocol::read_replies(input);
    let responses = std::sync::Mutex::new(replies.responses);
    let mut usable = true;
    let apply: crate::ui::ApplyCallback = Box::new(move |config| {
        if !usable {
            return Err(
                "Previous Apply was not acknowledged. Reopen Settings before retrying.".into(),
            );
        }
        let mut output = std::io::stdout().lock();
        writeln!(output, "apply").map_err(|e| e.to_string())?;
        ui_protocol::write_config(&mut output, config)?;
        drop(output);
        let reply = responses
            .lock()
            .map_err(|e| e.to_string())?
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| {
                usable = false;
                format!("Apply acknowledgement failed: {e}. Reopen Settings before retrying.")
            })?;
        if reply == "OK" { Ok(()) } else { Err(reply) }
    });
    let connection = connected.then_some(crate::ui::RuntimeConnection {
        updates: replies.updates,
        alive: replies.alive,
        show: replies.show,
    });
    crate::ui::run_connected(seed, path, connected.then_some(apply), connection, {
        #[cfg(target_os = "macos")]
        {
            crate::ui::Defaults {
                config: clickless_platform::macos::default_config(),
                activation_keys: vec![
                    clickless_core::LogicalKey::Space,
                    clickless_core::LogicalKey::ControlLeft,
                    clickless_core::LogicalKey::ShiftLeft,
                ],
                ..Default::default()
            }
        }
        #[cfg(windows)]
        {
            crate::ui::Defaults {
                capslock_pressed: Some(clickless_platform::is_capslock_pressed),
                ..Default::default()
            }
        }
        #[cfg(all(not(target_os = "macos"), not(windows)))]
        {
            crate::ui::Defaults::default()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exited_companion_transport_is_retired_without_runtime_error() {
        #[cfg(windows)]
        let mut command = {
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", "exit 0"]);
            cmd
        };
        #[cfg(not(windows))]
        let mut command = {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", "exit 0"]);
            cmd
        };
        let mut child = command.stdin(Stdio::piped()).spawn().unwrap();
        let input = child.stdin.take().unwrap();
        child.wait().unwrap();
        let (_, requests) = mpsc::channel();
        let mut ui = UiProcess {
            child,
            input: ui_protocol::UiWriter::new(input).unwrap(),
            requests,
            focused: true,
            failed: false,
        };
        let _ = ui.sync(&Config::default());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !ui.input.is_closed() && std::time::Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(ui.closed().unwrap());
        assert!(ui.reply(Ok(())).is_err());
        assert!(ui.closed().unwrap());
    }

    #[test]
    fn main_cli_settings_marker_preserves_config_and_stays_disconnected() {
        let args = || {
            [
                "clicklessctl",
                "--settings",
                "--config",
                "settings path.toml",
            ]
            .into_iter()
            .map(String::from)
        };
        let parsed = parse_settings_args(args(), true).expect("documented --settings dispatch");
        assert_eq!(parsed.config_path, Some("settings path.toml".into()));
        assert!(!parsed.connected);
        assert!(parse_settings_args(args(), false).is_err());

        for option in ["--runtime", "--runtime-unix"] {
            let args = ["clicklessctl", "--settings", option]
                .into_iter()
                .map(String::from);
            assert!(parse_settings_args(args, true).is_err());
        }
    }

    #[test]
    fn settings_args_accept_windows_runtime_flag() {
        let args = [
            "clickless-settings",
            "--runtime",
            "--home",
            "--config",
            "clickless.toml",
        ]
        .into_iter()
        .map(String::from);
        let parsed = parse_settings_args(args, false).expect("--runtime must be accepted");
        assert!(parsed.connected);
        assert_eq!(
            parsed.config_path,
            Some(std::path::PathBuf::from("clickless.toml"))
        );
    }
}
