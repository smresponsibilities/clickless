//! Resolve the real foreground process, not a UIA name/window title or a
//! user-supplied path. Only this opt-in lane opens the privacy configuration.
use super::{WindowIdentity, profile_file};
use clickless_core::hints::search_policy::{MAX_POLICY_BYTES, POLICY_UNAVAILABLE, SearchPolicy};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

fn load_file(filename: &str) -> Result<SearchPolicy, &'static str> {
    let path = profile_file::path(filename).ok_or(POLICY_UNAVAILABLE)?;
    let bytes = profile_file::read(&path, MAX_POLICY_BYTES).map_err(|_| POLICY_UNAVAILABLE)?;
    SearchPolicy::parse(bytes.as_deref())
}

pub(super) fn load() -> Result<SearchPolicy, &'static str> {
    load_file("semantic-search-privacy.toml")
}

pub(in crate::windows) fn load_activation_exclusions() -> Result<SearchPolicy, &'static str> {
    load_file("semantic-activation-ignore.toml").map_err(
        |_| "Semantic activation exclusions unavailable; check semantic-activation-ignore.toml",
    )
}

struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub(super) fn verified_executable(identity: WindowIdentity) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, identity.pid) };
    if handle.is_null() {
        return None;
    }
    let process = Process(handle);
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    let found =
        unsafe { GetProcessTimes(process.0, &mut creation, &mut exit, &mut kernel, &mut user) };
    let birth = (u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime);
    if found == 0 || birth == 0 || birth != identity.creation {
        return None;
    }
    // Explicitly bounded; oversized or unsupported paths do not match by
    // truncation, normalization, or PID alone.
    let mut image = vec![0u16; 32_768];
    let mut count = image.len() as u32;
    if unsafe { QueryFullProcessImageNameW(process.0, 0, image.as_mut_ptr(), &mut count) } == 0 {
        return None;
    }
    let image = image.get(..usize::try_from(count).ok()?)?;
    // The API was asked for a DOS/Win32 pathname. Require an actual last
    // component rather than granting from an unqualified result.
    let slash = image.iter().rposition(|unit| *unit == u16::from(b'\\'))?;
    String::from_utf16(&image[slash + 1..]).ok()
}

pub(super) fn authorize(identity: WindowIdentity) -> Result<SearchPolicy, &'static str> {
    let policy = load()?;
    if policy.needs_identity() {
        policy.permits(verified_executable(identity).as_deref())?;
    }
    Ok(policy)
}
