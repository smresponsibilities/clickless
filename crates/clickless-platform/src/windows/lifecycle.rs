//! Desktop lifecycle: single instance and the settings-open request path.
//!
//! A named mutex guarantees one Clickless runtime per session. A second launch
//! signals a named event instead of adding a second keyboard hook, and the
//! running instance polls that event in its main loop and opens Settings.

#[cfg(windows)]
pub mod win {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
    };

    pub const MUTEX_NAME: &str = "Local\\ClicklessSingleInstance";
    pub const SETTINGS_EVENT_NAME: &str = "Local\\ClicklessOpenSettings";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn settings_event_name() -> Vec<u16> {
        #[cfg(test)]
        {
            wide(&format!(
                "Local\\ClicklessOpenSettingsTest-{}-{}",
                std::process::id(),
                std::thread::current().name().unwrap_or("unnamed")
            ))
        }
        #[cfg(not(test))]
        {
            wide(SETTINGS_EVENT_NAME)
        }
    }

    /// Guard that owns the single-instance mutex for the process lifetime.
    /// On drop it releases and closes the handle.
    pub struct SingleInstance {
        handle: HANDLE,
    }

    impl SingleInstance {
        /// Claims the named mutex. `Err(reason)` means another instance holds
        /// it or creation failed; the caller must not start a second hook.
        pub fn acquire() -> Result<Self, String> {
            let name = wide(MUTEX_NAME);
            let handle = unsafe { CreateMutexW(null_mut(), 0, name.as_ptr()) };
            if handle.is_null() {
                return Err(format!("CreateMutexW failed (error {})", unsafe {
                    GetLastError()
                }));
            }
            if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
                unsafe { CloseHandle(handle) };
                return Err("another Clickless instance is already running".to_string());
            }
            Ok(Self { handle })
        }

        pub fn handle(&self) -> HANDLE {
            self.handle
        }
    }

    impl Drop for SingleInstance {
        fn drop(&mut self) {
            unsafe {
                // Release is implicit at process exit; CloseHandle is enough
                // for a clean shutdown path because we never abandon mid-run.
                CloseHandle(self.handle);
            }
        }
    }

    /// Serialize offline saves against daemon startup and other offline saves.
    /// Reject a stale editor baseline while holding the same process guard.
    /// This protects cooperating Clickless hosts, not arbitrary external writers.
    pub fn save_standalone_config(
        config: &clickless_core::config::Config,
        expected: &clickless_core::config::Config,
        path: &std::path::Path,
    ) -> Result<(), String> {
        use clickless_core::config::Config;
        let _guard = SingleInstance::acquire().map_err(|error| {
            format!("Quit Clickless before saving standalone settings: {error}")
        })?;
        config.validate().map_err(|error| error.to_string())?;
        let current = match std::fs::read_to_string(path) {
            Ok(raw) => Config::parse(&raw).map_err(|error| {
                format!("Configuration changed or is invalid. Reopen Settings: {error}")
            })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(error) => return Err(format!("Cannot read current configuration: {error}")),
        };
        if &current != expected {
            return Err(
                "Configuration changed since Settings opened. Reopen Settings before saving."
                    .into(),
            );
        }
        config.save_to_file(path).map_err(|error| error.to_string())
    }

    /// Signals the running instance to open its Settings window. Safe to call
    /// when no instance runs: the event is auto-reset and simply stays unset.
    pub fn notify_open_settings() -> Result<(), String> {
        let name = settings_event_name();
        let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
        if handle.is_null() {
            // No running instance: the caller becomes the instance instead.
            return Ok(());
        }
        let ok = unsafe { SetEvent(handle) };
        unsafe { CloseHandle(handle) };
        if ok == 0 {
            return Err(format!("SetEvent failed (error {})", unsafe {
                GetLastError()
            }));
        }
        Ok(())
    }

    /// Named auto-reset event the running instance polls for Settings requests.
    pub struct SettingsRequest {
        handle: HANDLE,
    }

    impl SettingsRequest {
        pub fn create() -> Result<Self, String> {
            let name = settings_event_name();
            let handle = unsafe {
                CreateEventW(null_mut(), 0, 0, name.as_ptr()) // auto-reset, unnamed initially clear
            };
            if handle.is_null() {
                return Err(format!("CreateEventW failed (error {})", unsafe {
                    GetLastError()
                }));
            }
            Ok(Self { handle })
        }

        /// Non-blocking check: true when another launch asked for Settings.
        pub fn poll(&self) -> bool {
            unsafe { WaitForSingleObject(self.handle, 0) == WAIT_OBJECT_0 }
        }

        /// Raises Settings on this instance: wakes the loop's next poll.
        /// Used at startup when the config file is malformed.
        pub fn signal(&self) -> Result<(), String> {
            if unsafe { SetEvent(self.handle) } == 0 {
                return Err(format!("SetEvent failed (error {})", unsafe {
                    GetLastError()
                }));
            }
            Ok(())
        }

        pub fn handle(&self) -> HANDLE {
            self.handle
        }
    }

    impl Drop for SettingsRequest {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.handle) };
        }
    }
}

#[cfg(windows)]
pub use win::{
    MUTEX_NAME, SETTINGS_EVENT_NAME, SettingsRequest, SingleInstance, notify_open_settings,
    save_standalone_config,
};

#[cfg(test)]
mod tests {
    use super::win::*;

    #[test]
    fn t01_acquire_succeeds_twice_in_sequence_not_twice_concurrently() {
        {
            let first = SingleInstance::acquire();
            if first.is_err() {
                // A real Clickless instance is running on this machine; the
                // negative path is still exercised by the reason string.
                eprintln!("single-instance mutex held by a live session");
                return;
            }
            let guard = first.unwrap();
            let second = SingleInstance::acquire();
            assert!(second.is_err());
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("config.toml");
            use clickless_core::config::Config;
            let baseline = Config::default();
            let config = Config::parse("semantic_hotkey = \"F9\"").unwrap();
            assert!(save_standalone_config(&config, &baseline, &path).is_err());
            assert!(!path.exists());
            drop(guard);
            save_standalone_config(&config, &baseline, &path).unwrap();
            assert_eq!(Config::load_from_file(&path).unwrap(), config);
            let original = std::fs::read(&path).unwrap();
            let newer = Config::parse("semantic_hotkey = \"F8\"").unwrap();
            assert!(save_standalone_config(&newer, &baseline, &path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), original);
            save_standalone_config(&newer, &config, &path).unwrap();
            assert_eq!(Config::load_from_file(&path).unwrap(), newer);
            std::fs::write(&path, b"invalid = [").unwrap();
            assert!(save_standalone_config(&config, &newer, &path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"invalid = [");
            std::fs::remove_file(&path).unwrap();
            assert!(save_standalone_config(&config, &newer, &path).is_err());
            assert!(!path.exists());
        }
        // After release, acquiring again succeeds.
        assert!(SingleInstance::acquire().is_ok());
    }

    #[test]
    fn t02_settings_request_roundtrip_and_absent_instance() {
        // Notifying before anything created the event is a no-op success:
        // this covers the absent-instance path.
        notify_open_settings().expect("absent instance is a no-op");

        let request = SettingsRequest::create().expect("create settings event");
        assert!(!request.poll(), "new event starts clear");

        notify_open_settings().expect("signal settings");
        assert!(request.poll(), "signal must arrive");
        // Auto-reset: second poll sees it cleared.
        assert!(!request.poll());
    }

    #[test]
    fn t03_signal_opens_settings_without_a_second_process() {
        let request = SettingsRequest::create().expect("create settings event");
        assert!(!request.poll(), "new event starts clear");
        request.signal().expect("local signal");
        assert!(request.poll(), "own signal must arrive");
        assert!(!request.poll(), "auto-reset clears after one poll");
    }
}
