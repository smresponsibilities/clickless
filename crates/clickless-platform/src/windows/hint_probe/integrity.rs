//! Query only token integrity; never request elevation or UIAccess.
use std::fmt;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, GetLastError, HANDLE, HWND,
};
use windows_sys::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, IsValidSid,
    TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryBlocked {
    ElevatedWindow,
    AccessDenied,
    IdentityUnavailable,
}

impl fmt::Display for DiscoveryBlocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ElevatedWindow => f.write_str("ElevatedWindow"),
            Self::AccessDenied => f.write_str("AccessDenied"),
            Self::IdentityUnavailable => f.write_str("IdentityUnavailable"),
        }
    }
}

fn last_error() -> DiscoveryBlocked {
    if unsafe { GetLastError() } == ERROR_ACCESS_DENIED {
        DiscoveryBlocked::AccessDenied
    } else {
        DiscoveryBlocked::IdentityUnavailable
    }
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn integrity(process: HANDLE) -> Result<u32, DiscoveryBlocked> {
    let mut token = null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(last_error());
    }
    let token = OwnedHandle(token);
    let mut bytes = 0;
    unsafe {
        GetTokenInformation(token.0, TokenIntegrityLevel, null_mut(), 0, &mut bytes);
    }
    if bytes < size_of::<TOKEN_MANDATORY_LABEL>() as u32 || bytes > 4096 {
        return Err(DiscoveryBlocked::IdentityUnavailable);
    }
    // usize storage gives the header its required pointer alignment.
    let mut storage = vec![0_usize; (bytes as usize).div_ceil(size_of::<usize>())];
    let capacity = bytes;
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenIntegrityLevel,
            storage.as_mut_ptr().cast(),
            capacity,
            &mut bytes,
        )
    } == 0
    {
        return Err(last_error());
    }
    if bytes < size_of::<TOKEN_MANDATORY_LABEL>() as u32 || bytes > capacity {
        return Err(DiscoveryBlocked::IdentityUnavailable);
    }
    let label = unsafe { &*storage.as_ptr().cast::<TOKEN_MANDATORY_LABEL>() };
    let sid = label.Label.Sid;
    let start = storage.as_ptr() as usize;
    let end = start + bytes as usize;
    let address = sid as usize;
    if address < start || address.checked_add(8).is_none_or(|n| n > end) {
        return Err(DiscoveryBlocked::IdentityUnavailable);
    }
    let count = unsafe { *GetSidSubAuthorityCount(sid) };
    if count == 0
        || count > 15
        || address
            .checked_add(8 + usize::from(count) * 4)
            .is_none_or(|n| n > end)
        || unsafe { IsValidSid(sid) } == 0
    {
        return Err(DiscoveryBlocked::IdentityUnavailable);
    }
    Ok(unsafe { *GetSidSubAuthority(sid, u32::from(count - 1)) })
}

pub(super) fn check_window(window: HWND) -> Result<(), DiscoveryBlocked> {
    let mut pid = 0;
    if unsafe { GetWindowThreadProcessId(window, &mut pid) } == 0 || pid == 0 {
        return Err(DiscoveryBlocked::IdentityUnavailable);
    }
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return Err(last_error());
    }
    let process = OwnedHandle(process);
    let local = integrity(unsafe { GetCurrentProcess() })?;
    let target = integrity(process.0)?;
    compare_integrity(local, target)
}

fn compare_integrity(local: u32, target: u32) -> Result<(), DiscoveryBlocked> {
    if target > local {
        Err(DiscoveryBlocked::ElevatedWindow)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn higher_integrity_is_blocked_not_inferred_from_access_denial() {
        assert_eq!(
            compare_integrity(0x2000, 0x3000),
            Err(DiscoveryBlocked::ElevatedWindow)
        );
        assert_eq!(compare_integrity(0x2000, 0x2000), Ok(()));
        assert_eq!(compare_integrity(0x2000, 0x1000), Ok(()));
        assert_ne!(
            DiscoveryBlocked::ElevatedWindow,
            DiscoveryBlocked::AccessDenied
        );
    }
}
