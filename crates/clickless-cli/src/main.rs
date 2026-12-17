#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
//! Normal Windows launch: no console window. Failures surface through a
//! concise dialog plus a local log line; see `clickless_platform::windows::gui_error`.

use std::process;

fn main() {
    #[cfg(all(windows, feature = "semantic-hints"))]
    if let Some(result) = clickless_platform::windows::hint_probe::transport::worker_entry() {
        process::exit(if result.is_ok() { 0 } else { 1 });
    }
    #[cfg(all(windows, feature = "semantic-hints"))]
    let _ = clickless_platform::windows::hint_probe::verify_startup_dpi();
    let result = clickless_cli::run_gui();
    if let Err(err) = result {
        #[cfg(windows)]
        {
            clickless_platform::windows::gui_error::gui_error(&err);
        }
        #[cfg(not(windows))]
        {
            eprintln!("{err}");
        }
        process::exit(1);
    }
}
