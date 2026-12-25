use clickless_core::config::Config;
use std::env;

mod profile_file;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod unix_lifecycle;

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn enable_grid_runtime(
    sm: &mut clickless_core::StateMachine,
    display: Option<(i32, i32)>,
    cursor: Option<(i32, i32)>,
    grid: clickless_core::grid::GridConfig,
    gui: bool,
) {
    if let (Some((w, h)), Some((x, y))) = (display, cursor) {
        sm.enable_grid_with_monitors(
            vec![clickless_core::grid::Rect::new(0, 0, w as i64, h as i64)],
            (x as i64, y as i64),
            grid,
        );
    } else {
        note(
            gui,
            "Grid mode disabled: display size or pointer position unavailable.",
        );
    }
}

/// Distance in pixels for each leg of the bounded output smoke path. Any
/// cursor movement stays within this offset of the starting position.
const SMOKE_OFFSET_PX: i32 = 40;

/// How the runtime must boot: which config, paused or live, and what to
/// tell the owner. A malformed file boots defaults paused with an
/// explanation; the file itself is never touched.
pub struct StartupPlan {
    pub config: Config,
    pub start_paused: bool,
    pub notice: Option<String>,
}

/// Resolves the boot config without side effects. Missing file means
/// defaults; malformed file means paused defaults plus a notice.
pub fn resolve_startup(config_path: Option<&std::path::Path>) -> StartupPlan {
    startup_plan(config_path.map_or(Ok(None), |path| {
        Config::load_from_file(path)
            .map(Some)
            .map_err(|err| format!("Config {} ignored: {err}", path.display()))
    }))
}

fn platform_defaults() -> Config {
    #[cfg(target_os = "macos")]
    {
        clickless_platform::macos::default_config()
    }
    #[cfg(not(target_os = "macos"))]
    Config::default()
}

fn read_optional_config(path: &std::path::Path) -> Result<Option<Config>, String> {
    profile_file::read_optional(path)
        .map_err(|err| format!("IO error: {}: {err}", path.display()))?
        .map(|text| {
            Config::parse(&text)
                .map_err(|err| format!("Invalid configuration {}: {err}", path.display()))
        })
        .transpose()
}

fn startup_plan(result: Result<Option<Config>, String>) -> StartupPlan {
    match result {
        Ok(config) => StartupPlan {
            config: config.unwrap_or_else(platform_defaults),
            start_paused: false,
            notice: None,
        },
        Err(err) => StartupPlan {
            config: platform_defaults(),
            start_paused: true,
            notice: Some(format!(
                "{err}. Running paused on defaults; no configuration was written."
            )),
        },
    }
}

fn default_startup_plan(
    path: Result<std::path::PathBuf, clickless_core::config::ConfigError>,
) -> StartupPlan {
    startup_plan(
        path.map_err(|e| e.to_string())
            .and_then(|p| read_optional_config(&p)),
    )
}

#[cfg(test)]
mod default_profile_tests {
    use super::*;
    use std::{fs, path::Path};

    #[test]
    fn no_default_location_pauses_instead_of_arming_pointer() {
        let plan = default_startup_plan(Err(clickless_core::config::ConfigError::IoError(
            "profile unavailable".into(),
        )));
        assert!(plan.start_paused);
        assert!(plan.notice.unwrap().contains("profile unavailable"));
    }

    #[test]
    fn implicit_first_run_and_unreadable_settings_are_not_the_same() {
        let root =
            std::env::temp_dir().join(format!("clickless-default-plan-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let cfg = root.join("clickless.toml");
        let choose = |p: &Path| default_startup_plan(Ok(p.to_path_buf()));
        assert!(!choose(&cfg).start_paused);
        assert!(!cfg.exists());
        fs::write(&cfg, "[settings]\nhold_ms = 350\n").unwrap();
        let valid = choose(&cfg);
        assert!(!valid.start_paused);
        assert_eq!(valid.config.settings.hold_ms, 350);
        assert!(choose(&cfg.join("file-is-not-a-directory")).start_paused);
        #[cfg(unix)]
        {
            let link = root.join("dangling");
            std::os::unix::fs::symlink(root.join("absent"), &link).unwrap();
            for path in [&link, &link.join("settings.toml")] {
                let rejected = choose(path);
                assert!(rejected.start_paused);
                assert!(rejected.notice.is_some());
            }
            assert!(fs::symlink_metadata(link).unwrap().is_symlink());
        }
        fs::remove_dir_all(root).unwrap();
    }
}

/// Bounded, explicitly invoked output smoke path. It moves the real pointer,
/// clicks the left button once and scrolls one notch down then back up, then
/// prints what it observed. It is never called by automated tests.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn smoke_output() -> Result<(), String> {
    use clickless_core::backend::{Button, Dir, OutputBackend};
    use clickless_platform::EnigoAdapter;

    let mut output = EnigoAdapter::new().map_err(|e| format!("Output adapter error: {e}"))?;
    let (x0, y0) = output.cursor_location()?;
    println!("smoke: start cursor ({x0}, {y0})");

    output.move_rel(SMOKE_OFFSET_PX, SMOKE_OFFSET_PX)?;
    let (x1, y1) = output.cursor_location()?;
    println!("smoke: relative move by ({SMOKE_OFFSET_PX}, {SMOKE_OFFSET_PX}) -> ({x1}, {y1})");

    output.move_abs(x0, y0)?;
    let (x2, y2) = output.cursor_location()?;
    println!("smoke: absolute restore -> ({x2}, {y2}), expected ({x0}, {y0})");

    output.button(Button::Left, Dir::Down)?;
    output.button(Button::Left, Dir::Up)?;
    println!("smoke: left button down then up released");

    output.scroll(0, 1)?;
    output.scroll(0, -1)?;
    println!("smoke: scrolled down one notch then back up");

    println!(
        "smoke: done. Movement stays within {SMOKE_OFFSET_PX}px of the start and the pointer is back at ({x2}, {y2})."
    );
    Ok(())
}

/// Shared runtime entry for both the GUI target (`clickless`) and the
/// console diagnostic target (`clicklessctl`). Parses args, runs config
/// checks or the platform hook loop, and returns a plain error string so
/// each binary can choose its own error surface (dialog vs stderr).
pub fn run() -> Result<(), String> {
    run_with_mode(false)
}

/// Console-free entry for the Windows GUI target: runtime-path notes go to
/// the local log instead of stderr. Explicit commands (--help, --version,
/// --check-config, --smoke-output) keep console output on both targets.
pub fn run_gui() -> Result<(), String> {
    run_with_mode(true)
}

/// Runtime-path note: log line under the GUI target, stderr otherwise.
fn note(gui: bool, message: &str) {
    #[cfg(windows)]
    if gui {
        clickless_platform::windows::gui_error::log_event(message);
        return;
    }
    let _ = gui;
    eprintln!("{message}");
}

/// Runtime-path announcement: log line under the GUI target, stdout otherwise.
fn announce(gui: bool, message: String) {
    #[cfg(windows)]
    if gui {
        clickless_platform::windows::gui_error::log_event(&message);
        return;
    }
    let _ = gui;
    println!("{message}");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaunchAction {
    Run,
    Help,
    Version,
    Settings,
    CheckConfig,
    SmokeOutput,
}

#[derive(Debug, PartialEq, Eq)]
struct LaunchOptions {
    action: LaunchAction,
    config_path: Option<std::path::PathBuf>,
    no_tray: bool,
}

fn parse_launch_options(args: impl IntoIterator<Item = String>) -> Result<LaunchOptions, String> {
    let mut args = args.into_iter();
    let mut action = None;
    let mut config_path = None;
    let mut no_tray = false;
    let mut help = false;
    let mut settings_presentation = false;
    while let Some(arg) = args.next() {
        let selected = match arg.as_str() {
            "--help" | "-h" => {
                help = true;
                continue;
            }
            "--version" | "-V" => LaunchAction::Version,
            "--settings" => LaunchAction::Settings,
            "--check-config" => LaunchAction::CheckConfig,
            "--smoke-output" => LaunchAction::SmokeOutput,
            "--home" | "--gpui" => {
                settings_presentation = true;
                continue;
            }
            "--no-tray" => {
                no_tray = true;
                continue;
            }
            "--config" | "-c" => {
                if config_path.is_some() {
                    return Err("--config may only be supplied once".into());
                }
                let path = args
                    .next()
                    .filter(|path| !path.is_empty() && !path.starts_with('-'))
                    .ok_or("--config requires a file path")?;
                config_path = Some(path.into());
                continue;
            }
            _ => return Err(format!("Unsupported argument: {arg}")),
        };
        if action.is_some() {
            return Err(
                "Choose only one of --check-config, --settings, --smoke-output or --version".into(),
            );
        }
        action = Some(selected);
    }

    if settings_presentation && action != Some(LaunchAction::Settings) {
        return Err("--home and --gpui require --settings".into());
    }
    let action = match (action, help) {
        (None, true) => LaunchAction::Help,
        (Some(LaunchAction::Settings), _) => LaunchAction::Settings,
        (Some(_), true) => {
            return Err("--help cannot be combined with another command except --settings".into());
        }
        (action, false) => action.unwrap_or(LaunchAction::Run),
    };
    Ok(LaunchOptions {
        action,
        config_path,
        no_tray,
    })
}

fn check_config_only(path: Option<&std::path::Path>) -> Result<(), String> {
    if let Some(path) = path {
        Config::load_from_file(path).map_err(|e| e.to_string())?;
    } else {
        let path = clickless_core::config::default_config_path().map_err(|e| e.to_string())?;
        read_optional_config(&path)?;
    }
    println!("Configuration valid. Pointer runtime is not started.");
    Ok(())
}

fn run_with_mode(gui: bool) -> Result<(), String> {
    let LaunchOptions {
        action,
        config_path,
        no_tray,
    } = parse_launch_options(env::args().skip(1))?;
    match action {
        LaunchAction::Help => {
            println!(
                "clickless - keyboard-driven pointer control\n\nUsage: clickless [OPTIONS]\n\n    --check-config        Validate TOML configuration only\n    --settings            Open the settings configuration window\n    --smoke-output        Move the cursor once, click left, scroll, then restore\n    --no-tray             Run without the tray icon and settings window\n    -c, --config FILE     Configuration file, otherwise defaults\n    -h, --help            Print help\n    -V, --version         Print version"
            );
            return Ok(());
        }
        LaunchAction::Version => {
            println!("clickless {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        LaunchAction::Settings => {
            #[cfg(feature = "gpui-settings")]
            return crate::ui_process::run_from_main_cli();
            #[cfg(not(feature = "gpui-settings"))]
            return Err("Settings UI is unavailable in this build".into());
        }
        LaunchAction::CheckConfig => return check_config_only(config_path.as_deref()),
        LaunchAction::SmokeOutput => {
            #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
            return smoke_output();
            #[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
            return Err("Output smoke path is not supported on this platform.".to_string());
        }
        LaunchAction::Run => {}
    }

    // The tray runtime is Windows-only today; elsewhere the flag is accepted
    // and ignored so scripts stay portable.
    #[cfg(not(windows))]
    {
        let _ = no_tray;
    }

    // Acquire before loading the startup config, so offline settings cannot
    // commit a newer config after this process has already read an old one.
    // Alternative commands returned before touching the runtime guard.
    #[cfg(windows)]
    let _single_instance = {
        use clickless_platform::windows::lifecycle;
        match lifecycle::SingleInstance::acquire() {
            Ok(instance) => Some(instance),
            Err(reason) => {
                lifecycle::notify_open_settings()?;
                note(gui, &format!("Clickless cannot start ({reason})."));
                return Ok(());
            }
        }
    };

    #[cfg(all(feature = "gpui-settings", not(windows)))]
    let selected_config_path = config_path.clone();
    let StartupPlan {
        config,
        start_paused,
        notice,
    } = if let Some(path) = config_path {
        resolve_startup(Some(&path))
    } else {
        default_startup_plan(clickless_core::config::default_config_path())
    };

    #[cfg(windows)]
    {
        use clickless_core::MotionConfig;
        use clickless_platform::EnigoAdapter;
        use clickless_platform::windows::lifecycle::SettingsRequest;
        use clickless_platform::windows::tray::TrayMenu;
        use clickless_platform::windows::{WindowsHook, run_event_loop};
        let settings_request = SettingsRequest::create()?;

        let output = EnigoAdapter::new().map_err(|e| format!("Output adapter error: {e}"))?;
        let display = output.main_display().ok();
        let cursor = output.cursor_location().ok();
        // Clone once up front: the hook constructor moves fields out of
        // `config`, and the hook still needs the whole config for the editor
        // seed.
        let boot_config = config.clone();
        let motion = MotionConfig {
            start_speed_px_s: config.settings.start_speed_px_s,
            max_speed_px_s: config.settings.max_speed_px_s,
            ramp_ms: config.settings.ramp_ms,
        };
        let mut hook = WindowsHook::with_config(
            output,
            config.settings.leader,
            config.mouse_bindings.clone(),
            motion,
        );
        hook.sm_mut().set_hold_ms(config.settings.hold_ms);
        hook.sm_mut()
            .set_shift_tap_grid(config.settings.shift_tap_grid);
        // Ticket 048: enumerate every monitor, not just the main display, so the
        // grid can follow the pointer onto a second screen and survive a display
        // change. Falls back to the main display when enumeration reports
        // nothing, which keeps headless and CI runs working.
        let monitors = clickless_platform::windows::display::monitor_rects();
        if !monitors.is_empty() {
            let cursor = cursor.map(|(x, y)| (x as i64, y as i64)).unwrap_or((0, 0));
            hook.sm_mut()
                .enable_grid_with_monitors(monitors.clone(), cursor, config.grid.clone());
            hook.set_monitors(monitors);
        } else {
            enable_grid_runtime(hook.sm_mut(), display, cursor, config.grid.clone(), gui);
        }
        match clickless_platform::windows::overlay::WindowsOverlay::new() {
            Ok(overlay) => hook.set_overlay(Box::new(
                overlay.with_theme(config.theme.to_overlay_theme()),
            )),
            Err(reason) => return Err(format!("Grid overlay startup failed: {reason}")),
        }
        let mut hook = hook.with_boot_config(boot_config);
        if start_paused || !config.enabled {
            hook.set_paused(true)?;
        }
        if let Some(notice) = notice {
            if gui {
                clickless_platform::windows::gui_error::gui_error(&notice);
            } else {
                note(gui, &notice);
            }
            settings_request.signal()?;
        }

        // Tray: optional so CI and headless runs keep working.
        let tray = if no_tray {
            None
        } else {
            match TrayMenu::new() {
                Ok(tray) => Some(tray),
                Err(reason) => {
                    note(
                        gui,
                        &format!("Tray unavailable, continuing without it: {reason}"),
                    );
                    None
                }
            }
        };

        announce(
            gui,
            "Clickless running on Windows. Hold leader key (default CapsLock) to open the grid; tap Left Ctrl for free movement."
                .to_string(),
        );

        // Cleanup on any exit path: unhook and overlay hide happen inside
        // run_event_loop; Quit releases app-held output there too.
        // First run opens practice; completion is stored in the config.
        // Read before the move into with_boot_config above borrows it.
        let first_run = hook.current_config().practice_completed_version
            < clickless_platform::windows::practice::PRACTICE_VERSION;
        // Ticket 049: a user who double-clicks Clickless must see that it
        // started. The home screen answers that, names the activation key, and
        // offers practice, Settings, pause and quit without the tray overflow.
        // The first-run practice dialog is no longer opened here: the home
        // screen's Start practice button raises it, and the first-run copy
        // explains that capture is suspended before anything global happens.
        let practice: Option<clickless_platform::windows::practice_dialog::PracticeWindow> = None;
        let home = if no_tray || clickless_platform::windows::settings_process::use_gpui() {
            None
        } else {
            match clickless_platform::windows::home_window::HomeWindow::new(
                !hook.is_paused(),
                config.settings.leader,
                !first_run,
            ) {
                Ok(window) => {
                    window.show();
                    Some(window)
                }
                Err(reason) => {
                    note(gui, &format!("Home screen unavailable: {reason}"));
                    None
                }
            }
        };
        run_event_loop(
            hook,
            tray,
            || true,
            || settings_request.poll(),
            practice,
            home,
        )?;
        return Ok(());
    }

    #[cfg(target_os = "linux")]
    {
        use clickless_core::MotionConfig;
        use clickless_platform::EnigoAdapter;
        use clickless_platform::linux::LinuxHook;
        #[cfg(not(feature = "gpui-settings"))]
        use clickless_platform::linux::run_event_loop;

        let mut single_instance = match crate::unix_lifecycle::SingleInstance::acquire() {
            Ok(instance) => instance,
            Err(reason) if reason.kind() == std::io::ErrorKind::AlreadyExists => {
                crate::unix_lifecycle::notify_open_settings()?;
                note(gui, &format!("Clickless is already running ({reason})."));
                return Ok(());
            }
            Err(reason) => return Err(format!("Runtime ownership failed: {reason}")),
        };
        let settings_request =
            crate::unix_lifecycle::SettingsRequest::create(&mut single_instance)?;

        let is_running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let r = is_running.clone();
        if let Err(e) = ctrlc::set_handler(move || {
            r.store(false, std::sync::atomic::Ordering::SeqCst);
        }) {
            return Err(format!("Failed to set signal handler: {e}"));
        }

        let output = EnigoAdapter::new().map_err(|e| format!("Output adapter error: {e}"))?;
        let display = output.main_display().ok();
        let cursor = output.cursor_location().ok();
        let motion = MotionConfig {
            start_speed_px_s: config.settings.start_speed_px_s,
            max_speed_px_s: config.settings.max_speed_px_s,
            ramp_ms: config.settings.ramp_ms,
        };
        let mut hook = LinuxHook::with_config(
            output,
            config.settings.leader,
            config.mouse_bindings.clone(),
            motion,
        );
        hook.sm_mut().set_hold_ms(config.settings.hold_ms);
        hook.sm_mut()
            .set_shift_tap_grid(config.settings.shift_tap_grid);
        hook.set_scroll_step(config.settings.scroll_step);
        enable_grid_runtime(hook.sm_mut(), display, cursor, config.grid.clone(), gui);
        match clickless_platform::linux::overlay::LinuxOverlay::new() {
            Ok(overlay) => hook.set_overlay(Box::new(
                overlay.with_theme(config.theme.to_overlay_theme()),
            )),
            Err(reason) => return Err(format!("Grid overlay startup failed: {reason}")),
        }

        announce(
            gui,
            "Starting Clickless on Linux. Hold configured leader to open the grid; tap Left Ctrl for free movement."
                .to_string(),
        );
        if start_paused || !config.enabled {
            hook.set_paused(true)?;
        }
        if let Some(notice) = notice {
            note(gui, &notice);
        }

        #[cfg(feature = "gpui-settings")]
        {
            let path = selected_config_path
                .clone()
                .map(Ok)
                .unwrap_or_else(clickless_core::config::default_config_path)
                .map_err(|e| e.to_string())?;
            let mut config = config;
            config.enabled = config.enabled && !start_paused;
            let mut ui = if gui && !no_tray {
                Some(crate::ui_process::UiProcess::spawn(&config, &path, true)?)
            } else {
                None
            };
            let mut focused = ui.is_some();
            let mut enabled = config.enabled;
            if focused {
                hook.set_paused(true)?;
            }
            let tray = if no_tray {
                None
            } else {
                match clickless_platform::linux::tray::Tray::new(enabled) {
                    Ok(tray) => Some(tray),
                    Err(reason) => {
                        note(
                            gui,
                            &format!("Tray unavailable, continuing without it: {reason}"),
                        );
                        None
                    }
                }
            };
            clickless_platform::linux::run_event_loop_with_ui(hook, move |hook| {
                let mut open_home = false;
                if let Some(action) = tray.as_ref().and_then(|tray| tray.poll()) {
                    match action {
                        clickless_platform::linux::tray::Action::Settings => open_home = true,
                        clickless_platform::linux::tray::Action::TogglePause => {
                            enabled = !enabled;
                            config.enabled = enabled;
                            hook.set_paused(focused || !enabled)?;
                            if let Some(tray) = tray.as_ref() {
                                tray.refresh(enabled)?;
                            }
                            if let Some(window) = ui.as_mut() {
                                let _ = window.sync(&config);
                            }
                        }
                        clickless_platform::linux::tray::Action::Quit => return Ok(false),
                    }
                }
                if settings_request.poll() || open_home {
                    let reuse = ui.as_mut().is_some_and(|window| {
                        !window.closed().unwrap_or(true) && window.show(open_home).is_ok()
                    });
                    if !reuse {
                        ui = None;
                        ui = Some(crate::ui_process::UiProcess::spawn(
                            &config, &path, open_home,
                        )?);
                    }
                }
                if let Some(window) = ui.as_mut() {
                    if let Some(request) = window.request() {
                        match request {
                            crate::ui_process::Request::Focus(active) => window.focused = active,
                            crate::ui_process::Request::Quit => return Ok(false),
                            crate::ui_process::Request::Apply(next) => {
                                let result =
                                    clickless_platform::linux::overlay::LinuxOverlay::new()
                                        .and_then(|overlay| {
                                            hook.apply_config(
                                                next.settings.leader,
                                                next.mouse_bindings.clone(),
                                                MotionConfig {
                                                    start_speed_px_s: next
                                                        .settings
                                                        .start_speed_px_s,
                                                    max_speed_px_s: next.settings.max_speed_px_s,
                                                    ramp_ms: next.settings.ramp_ms,
                                                },
                                                next.settings.hold_ms,
                                                next.settings.scroll_step,
                                            )?;
                                            hook.sm_mut()
                                                .set_shift_tap_grid(next.settings.shift_tap_grid);
                                            hook.set_paused(!next.enabled || window.focused)?;
                                            hook.set_overlay(Box::new(
                                                overlay.with_theme(next.theme.to_overlay_theme()),
                                            ));
                                            Ok(())
                                        });
                                if result.is_ok() {
                                    enable_grid_runtime(
                                        hook.sm_mut(),
                                        display,
                                        cursor,
                                        next.grid.clone(),
                                        gui,
                                    );
                                    enabled = next.enabled;
                                    config = *next;
                                }
                                let _ = window.reply(result);

                                if let Some(tray) = tray.as_ref() {
                                    tray.refresh(enabled)?;
                                }
                            }
                        }
                    }
                    if window.closed()? {
                        ui = None;
                    }
                }
                let active = ui.as_ref().is_some_and(|window| window.focused);
                if active != focused {
                    hook.set_paused(active || !enabled)?;
                    focused = active;
                }
                Ok(is_running.load(std::sync::atomic::Ordering::SeqCst))
            })?;
        }
        #[cfg(not(feature = "gpui-settings"))]
        run_event_loop(hook, move || {
            if settings_request.poll() {
                note(
                    gui,
                    "Settings requires a build with --features gpui-settings.",
                );
            }
            is_running.load(std::sync::atomic::Ordering::SeqCst)
        })?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        use clickless_core::MotionConfig;
        use clickless_platform::EnigoAdapter;
        use clickless_platform::macos::MacosHook;
        #[cfg(not(feature = "gpui-settings"))]
        use clickless_platform::macos::run_event_loop;

        let mut single_instance = match crate::unix_lifecycle::SingleInstance::acquire() {
            Ok(instance) => instance,
            Err(reason) if reason.kind() == std::io::ErrorKind::AlreadyExists => {
                crate::unix_lifecycle::notify_open_settings()?;
                note(gui, &format!("Clickless is already running ({reason})."));
                return Ok(());
            }
            Err(reason) => return Err(format!("Runtime ownership failed: {reason}")),
        };
        let settings_request =
            crate::unix_lifecycle::SettingsRequest::create(&mut single_instance)?;

        let is_running = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let r = is_running.clone();
        if let Err(e) = ctrlc::set_handler(move || {
            r.store(false, std::sync::atomic::Ordering::SeqCst);
        }) {
            return Err(format!("Failed to set signal handler: {e}"));
        }

        let output = EnigoAdapter::new().map_err(|e| format!("Output adapter error: {e}"))?;
        let display = output.main_display().ok();
        let cursor = output.cursor_location().ok();
        let motion = MotionConfig {
            start_speed_px_s: config.settings.start_speed_px_s,
            max_speed_px_s: config.settings.max_speed_px_s,
            ramp_ms: config.settings.ramp_ms,
        };
        let mut hook = MacosHook::with_config(
            output,
            config.settings.leader,
            config.mouse_bindings.clone(),
            motion,
        );
        hook.sm_mut().set_hold_ms(config.settings.hold_ms);
        hook.sm_mut()
            .set_shift_tap_grid(config.settings.shift_tap_grid);
        hook.set_scroll_step(config.settings.scroll_step);
        enable_grid_runtime(hook.sm_mut(), display, cursor, config.grid.clone(), gui);
        match clickless_platform::macos::overlay::MacosOverlay::new() {
            Ok(overlay) => hook.set_overlay(Box::new(
                overlay.with_theme(config.theme.to_overlay_theme()),
            )),
            Err(reason) => return Err(format!("Grid overlay startup failed: {reason}")),
        }

        announce(
            gui,
            "Starting Clickless on macOS. Hold configured ShiftLeft or ControlLeft leader to open the grid."
                .to_string(),
        );
        if start_paused || !config.enabled {
            hook.set_paused(true)?;
        }
        if let Some(notice) = notice {
            note(gui, &notice);
        }

        #[cfg(feature = "gpui-settings")]
        {
            let path = selected_config_path
                .clone()
                .map(Ok)
                .unwrap_or_else(clickless_core::config::default_config_path)
                .map_err(|e| e.to_string())?;
            let mut config = config;
            config.enabled = config.enabled && !start_paused;
            let mut ui = if gui && !no_tray {
                Some(crate::ui_process::UiProcess::spawn(&config, &path, true)?)
            } else {
                None
            };
            let mut focused = ui.is_some();
            let mut enabled = config.enabled;
            if focused {
                hook.set_paused(true)?;
            }
            let tray = if no_tray {
                None
            } else {
                Some(clickless_platform::macos::tray::Tray::new(enabled)?)
            };
            clickless_platform::macos::run_event_loop_with_ui(hook, move |hook| {
                let mut open_home = false;
                if let Some(action) = tray.as_ref().and_then(|tray| tray.poll()) {
                    match action {
                        clickless_platform::macos::tray::Action::Settings => open_home = true,
                        clickless_platform::macos::tray::Action::TogglePause => {
                            enabled = !enabled;
                            config.enabled = enabled;
                            hook.set_paused(focused || !enabled)?;
                            if let Some(tray) = tray.as_ref() {
                                tray.refresh(enabled)?;
                            }
                            if let Some(window) = ui.as_mut() {
                                let _ = window.sync(&config);
                            }
                        }
                        clickless_platform::macos::tray::Action::Quit => return Ok(false),
                    }
                }
                if settings_request.poll() || open_home {
                    let reuse = ui.as_mut().is_some_and(|window| {
                        !window.closed().unwrap_or(true) && window.show(open_home).is_ok()
                    });
                    if !reuse {
                        ui = None;
                        ui = Some(crate::ui_process::UiProcess::spawn(
                            &config, &path, open_home,
                        )?);
                    }
                }
                if let Some(window) = ui.as_mut() {
                    if let Some(request) = window.request() {
                        match request {
                            crate::ui_process::Request::Focus(active) => window.focused = active,
                            crate::ui_process::Request::Quit => return Ok(false),
                            crate::ui_process::Request::Apply(next) => {
                                let result =
                                    clickless_platform::macos::overlay::MacosOverlay::new()
                                        .and_then(|overlay| {
                                            hook.apply_config(
                                                next.settings.leader,
                                                next.mouse_bindings.clone(),
                                                MotionConfig {
                                                    start_speed_px_s: next
                                                        .settings
                                                        .start_speed_px_s,
                                                    max_speed_px_s: next.settings.max_speed_px_s,
                                                    ramp_ms: next.settings.ramp_ms,
                                                },
                                                next.settings.hold_ms,
                                                next.settings.scroll_step,
                                            )?;
                                            hook.sm_mut()
                                                .set_shift_tap_grid(next.settings.shift_tap_grid);
                                            hook.set_paused(!next.enabled || window.focused)?;
                                            hook.set_overlay(Box::new(
                                                overlay.with_theme(next.theme.to_overlay_theme()),
                                            ));
                                            Ok(())
                                        });
                                if result.is_ok() {
                                    enable_grid_runtime(
                                        hook.sm_mut(),
                                        display,
                                        cursor,
                                        next.grid.clone(),
                                        gui,
                                    );
                                    enabled = next.enabled;
                                    config = *next;
                                }
                                let _ = window.reply(result);

                                if let Some(tray) = tray.as_ref() {
                                    tray.refresh(enabled)?;
                                }
                            }
                        }
                    }
                    if window.closed()? {
                        ui = None;
                    }
                }
                let active = ui.as_ref().is_some_and(|window| window.focused);
                if active != focused {
                    hook.set_paused(active || !enabled)?;
                    focused = active;
                }
                Ok(is_running.load(std::sync::atomic::Ordering::SeqCst))
            })?;
        }
        #[cfg(not(feature = "gpui-settings"))]
        run_event_loop(hook, move || {
            if settings_request.poll() {
                note(
                    gui,
                    "Settings requires a build with --features gpui-settings.",
                );
            }
            is_running.load(std::sync::atomic::Ordering::SeqCst)
        })?;
        return Ok(());
    }

    #[cfg(all(not(windows), not(target_os = "linux"), not(target_os = "macos")))]
    {
        let _ = config;
        Err("Pointer runtime is not supported on this platform.".to_string())
    }

    // Every real OS arm above ends in `return`, so this line only exists to
    // give the function a tail value on platforms with a runtime. It is
    // unreachable, which the compiler cannot prove; the allow keeps clippy
    // honest without dead cfg gymnastics.
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[allow(unreachable_code)]
    {
        unreachable!("the per-OS arm above returned")
    }
}
#[cfg(feature = "gpui-settings")]
pub mod ui;
#[cfg(feature = "gpui-settings")]
pub mod ui_process;

#[cfg(test)]
mod launch_options_tests {
    use super::{LaunchAction, parse_launch_options};

    fn options(args: &[&str]) -> Result<super::LaunchOptions, String> {
        parse_launch_options(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn refuses_ambiguous_cli_actions_before_input_or_ui_dispatch() {
        for first in [
            "--check-config",
            "--settings",
            "--smoke-output",
            "--version",
        ] {
            for second in [
                "--check-config",
                "--settings",
                "--smoke-output",
                "--version",
            ] {
                if first != second {
                    assert!(
                        options(&[first, second]).is_err(),
                        "accepted {first} {second}"
                    );
                }
            }
        }
        for command in ["--check-config", "--smoke-output", "--version"] {
            assert!(options(&[command, "--help"]).is_err());
            assert!(options(&["--help", command]).is_err());
        }
        for flag in ["--version", "--smoke-output", "--settings"] {
            assert!(options(&["--check-config", "--config", flag]).is_err());
        }
        assert!(options(&["--config", "first.toml", "-c", "second.toml"]).is_err());
    }

    #[test]
    fn retains_disambiguated_runtime_and_settings_actions() {
        assert_eq!(options(&[]).unwrap().action, LaunchAction::Run);
        assert_eq!(
            options(&["--smoke-output"]).unwrap().action,
            LaunchAction::SmokeOutput
        );
        assert_eq!(
            options(&["--settings", "--help"]).unwrap().action,
            LaunchAction::Settings
        );
        assert_eq!(
            options(&["--gpui", "--settings"]).unwrap().action,
            LaunchAction::Settings
        );
        assert!(options(&["--gpui"]).is_err());
        let validation = options(&["--check-config", "-c", "a directory/config.toml"]).unwrap();
        assert_eq!(validation.action, LaunchAction::CheckConfig);
        assert_eq!(
            validation.config_path,
            Some("a directory/config.toml".into())
        );
        assert!(options(&["--config", "./-local.toml"]).is_ok());
    }
}
