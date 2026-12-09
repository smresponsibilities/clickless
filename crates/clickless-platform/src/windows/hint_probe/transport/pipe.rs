//! Private local pipe with overlapped I/O. One operation at a time.
//! A timed-out kernel buffer is never freed until completion is observed.
use super::job::{Handle, remaining, verify_parent};
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
    WAIT_OBJECT_0,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
};
use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ,
    FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, ReadFile,
    SECURITY_ANONYMOUS, SECURITY_SQOS_PRESENT, SYNCHRONIZE, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeClientSessionId,
    GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE,
    PIPE_WAIT,
};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, OpenProcessToken, WaitForSingleObject,
};

const RIGHTS: u32 = FILE_GENERIC_READ | FILE_WRITE_DATA | FILE_WRITE_ATTRIBUTES | SYNCHRONIZE;
const CHUNK: usize = 65_536;

struct Local(*mut core::ffi::c_void);

impl Drop for Local {
    fn drop(&mut self) {
        unsafe { LocalFree(self.0) };
    }
}

fn security_descriptor() -> Result<Local, String> {
    let mut token = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err("Cannot open current token".into());
    }
    let token = Handle::new(token);
    let mut bytes = 0;
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut bytes) };
    if bytes < size_of::<TOKEN_USER>() as u32 || bytes > 4096 {
        return Err("Invalid user SID allocation".into());
    }
    let mut buffer = vec![0_usize; (bytes as usize).div_ceil(size_of::<usize>())];
    if unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            bytes,
            &mut bytes,
        )
    } == 0
    {
        return Err("Cannot obtain current user SID".into());
    }
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let mut sid = null_mut();
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut sid) } == 0 {
        return Err("Cannot format current user SID".into());
    }
    let _sid = Local(sid.cast());
    let mut length = 0;
    while length < 256 && unsafe { *sid.add(length) } != 0 {
        length += 1;
    }
    if length == 256 {
        return Err("Invalid current SID".into());
    }
    let sid = String::from_utf16(unsafe { std::slice::from_raw_parts(sid, length) })
        .map_err(|_| "Invalid current SID")?;
    // The client ACE explicitly excludes append/create-instance rights.
    // Native tests must verify first-instance creation with this DACL.
    let sddl: Vec<u16> = format!("D:P(A;;0x{RIGHTS:08x};;;{sid})")
        .encode_utf16()
        .chain([0])
        .collect();
    let mut descriptor = null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            null_mut(),
        )
    } == 0
    {
        return Err("Cannot create private pipe DACL".into());
    }
    Ok(Local(descriptor))
}

struct Operation {
    ov: OVERLAPPED,
    event: Handle,
    bytes: [u8; CHUNK],
    transferred: usize,
}

impl Operation {
    fn new() -> Result<Box<Self>, String> {
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err("Cannot allocate I/O event".into());
        }
        let event = Handle::new(event);
        let ov = OVERLAPPED {
            hEvent: event.0,
            ..OVERLAPPED::default()
        };
        Ok(Box::new(Self {
            ov,
            event,
            bytes: [0; CHUNK],
            transferred: 0,
        }))
    }
}

// Each connection reserves a slot before issuing any I/O. Timed-out
// operations keep the reservation until kernel completion. A dead reaper
// fails closed, rather than letting restart loops leak unbounded buffers.
const MAX_SLOTS: usize = 4;
static SLOTS: AtomicUsize = AtomicUsize::new(0);
static REAPER: OnceLock<Option<SyncSender<Retired>>> = OnceLock::new();

struct Retired {
    handle: Handle,
    op: Box<Operation>,
}

// SAFETY: the handle and boxed operation have a unique owner. Moving
// the box pointer does not move the OVERLAPPED, event, or data buffer.
// The new owner only observes completion; it never mutates pending bytes.
unsafe impl Send for Retired {}

fn reserve() -> Result<(), String> {
    SLOTS
        .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
            (n < MAX_SLOTS).then_some(n + 1)
        })
        .map(|_| ())
        .map_err(|_| "RetirementSaturated".into())
}

fn release() {
    SLOTS.fetch_sub(1, Ordering::AcqRel);
}

fn terminal(handle: HANDLE, op: &Operation) -> bool {
    let mut count = 0;
    if unsafe { GetOverlappedResult(handle, &op.ov, &mut count, 0) } != 0 {
        return true;
    }
    (unsafe { GetLastError() }) != windows_sys::Win32::Foundation::ERROR_IO_INCOMPLETE
}

fn reap(rx: Receiver<Retired>) {
    let mut active = Vec::<Retired>::new();
    loop {
        if let Ok(item) = rx.recv_timeout(Duration::from_millis(25)) {
            active.push(item);
        }
        while let Ok(item) = rx.try_recv() {
            active.push(item);
        }
        active.retain(|item| {
            if terminal(item.handle.0, &item.op) {
                release();
                false
            } else {
                true
            }
        });
    }
}

fn retire(item: Retired) {
    let sender = REAPER.get_or_init(|| {
        let (tx, rx) = sync_channel(MAX_SLOTS);
        std::thread::Builder::new()
            .name("clickless-a11y-reaper".into())
            .spawn(move || reap(rx))
            .ok()
            .map(|_| tx)
    });
    if let Some(sender) = sender {
        match sender.try_send(item) {
            Ok(()) => (),
            Err(TrySendError::Full(item) | TrySendError::Disconnected(item)) => {
                // Keep the reservation permanently if no cleanup owner
                // can be established. At most four such allocations.
                std::mem::forget(item);
            }
        }
    } else {
        std::mem::forget(item);
    }
}

pub(super) struct Pipe {
    handle: Option<Handle>,
    // A terminally failed connection must never start another operation.
    retired: Option<Box<Operation>>,
    _parent: Option<Handle>,
}

impl Pipe {
    fn new(handle: HANDLE) -> Result<Self, String> {
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err("Cannot open private pipe".into());
        }
        let handle = Handle::new(handle);
        reserve()?;
        Ok(Self {
            handle: Some(handle),
            retired: None,
            _parent: None,
        })
    }

    fn raw(&self) -> Result<HANDLE, String> {
        self.handle
            .as_ref()
            .map(|h| h.0)
            .ok_or_else(|| "Pipe unavailable".into())
    }

    pub(super) fn server() -> Result<(OsString, Self), String> {
        let mut random = [0_u8; 16];
        if unsafe {
            BCryptGenRandom(
                null_mut(),
                random.as_mut_ptr(),
                16,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        } < 0
        {
            return Err("Cannot generate pipe name".into());
        }
        let suffix = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let name = OsString::from(format!(
            r"\\.\pipe\clickless-a11y-{}-{suffix}",
            std::process::id()
        ));
        let wide: Vec<u16> = name.encode_wide().chain([0]).collect();
        let descriptor = security_descriptor()?;
        let attrs = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor.0,
            bInheritHandle: 0,
        };
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                CHUNK as u32,
                CHUNK as u32,
                0,
                &attrs,
            )
        };
        Ok((name, Self::new(handle)?))
    }

    pub(super) fn client(name: &OsStr, parent: u32, creation: u64) -> Result<Self, String> {
        let name = name.to_str().ok_or("Invalid pipe name")?;
        if !name.starts_with(r"\\.\pipe\clickless-a11y-") || name.contains('\0') {
            return Err("Invalid local pipe name".into());
        }
        let parent_handle = verify_parent(parent, creation)?;
        let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let mut pipe = Self::new(unsafe {
            CreateFileW(
                wide.as_ptr(),
                RIGHTS,
                0,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS,
                null_mut(),
            )
        })?;
        let mut server = 0;
        if unsafe { GetNamedPipeServerProcessId(pipe.raw()?, &mut server) } == 0 || server != parent
        {
            return Err("Worker server identity mismatch".into());
        }
        pipe._parent = Some(parent_handle);
        Ok(pipe)
    }

    pub(super) fn authenticate_client(&self, expected: u32) -> Result<(), String> {
        let mut client = 0;
        let mut session = 0;
        let mut local = 0;
        let handle = self.raw()?;
        if unsafe { GetNamedPipeClientProcessId(handle, &mut client) } == 0
            || client != expected
            || unsafe { GetNamedPipeClientSessionId(handle, &mut session) } == 0
            || unsafe { ProcessIdToSessionId(std::process::id(), &mut local) } == 0
            || session != local
        {
            return Err("Worker client identity mismatch".into());
        }
        Ok(())
    }

    fn complete(
        &mut self,
        mut op: Box<Operation>,
        immediate: i32,
        until: Instant,
    ) -> Result<Box<Operation>, String> {
        let handle = self.raw()?;
        if immediate == 0 {
            let error = unsafe { GetLastError() };
            if error != ERROR_IO_PENDING {
                return Err(format!("Pipe operation failed: {error}"));
            }
            if unsafe { WaitForSingleObject(op.event.0, remaining(until)) } != WAIT_OBJECT_0 {
                unsafe { CancelIoEx(handle, &op.ov) };
                // Do not drop the operation on cancellation alone. This
                // preliminary transport retains it until connection Drop.
                self.retired = Some(op);
                return Err("Pipe operation timed out".into());
            }
        }
        // Signal or immediate completion: verify terminal status.
        let mut transferred = 0;
        if unsafe { GetOverlappedResult(handle, &op.ov, &mut transferred, 0) } == 0 {
            let error = unsafe { GetLastError() };
            if error == windows_sys::Win32::Foundation::ERROR_IO_INCOMPLETE {
                unsafe { CancelIoEx(handle, &op.ov) };
                self.retired = Some(op);
            }
            return Err(format!("Pipe completion failed: {error}"));
        }
        // Store the exact count separately from any data bytes.
        op.transferred = transferred as usize;
        Ok(op)
    }

    fn available(&self) -> Result<HANDLE, String> {
        if self.retired.is_some() {
            return Err("RetirementSaturated".into());
        }
        self.raw()
    }

    pub(super) fn connect(&mut self, until: Instant) -> Result<(), String> {
        let handle = self.available()?;
        let mut op = Operation::new()?;
        let result = unsafe { ConnectNamedPipe(handle, &mut op.ov) };
        if result != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED {
            return Ok(());
        }
        self.complete(op, result, until).map(|_| ())
    }

    pub(super) fn read_exact(
        &mut self,
        mut output: &mut [u8],
        until: Instant,
    ) -> Result<(), String> {
        while !output.is_empty() {
            if Instant::now() >= until {
                return Err("Pipe read deadline".into());
            }
            let handle = self.available()?;
            let mut op = Operation::new()?;
            let size = output.len().min(CHUNK);
            let result = unsafe {
                ReadFile(
                    handle,
                    op.bytes.as_mut_ptr(),
                    size as u32,
                    null_mut(),
                    &mut op.ov,
                )
            };
            let op = self.complete(op, result, until)?;
            let count = op.transferred;
            if count == 0 || count > size {
                return Err("Invalid pipe read count".into());
            }
            output[..count].copy_from_slice(&op.bytes[..count]);
            output = &mut output[count..];
        }
        Ok(())
    }

    pub(super) fn write_all(&mut self, mut input: &[u8], until: Instant) -> Result<(), String> {
        while !input.is_empty() {
            if Instant::now() >= until {
                return Err("Pipe write deadline".into());
            }
            let handle = self.available()?;
            let mut op = Operation::new()?;
            let size = input.len().min(CHUNK);
            op.bytes[..size].copy_from_slice(&input[..size]);
            let result = unsafe {
                WriteFile(
                    handle,
                    op.bytes.as_ptr(),
                    size as u32,
                    null_mut(),
                    &mut op.ov,
                )
            };
            let op = self.complete(op, result, until)?;
            let count = op.transferred;
            if count == 0 || count > size {
                return Err("Invalid pipe write count".into());
            }
            input = &input[count..];
        }
        Ok(())
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        if let Some(op) = self.retired.take()
            && let Some(handle) = self.handle.take()
        {
            unsafe { CancelIoEx(handle.0, &op.ov) };
            if !terminal(handle.0, &op) {
                retire(Retired { handle, op });
                return;
            }
        }
        release();
    }
}
