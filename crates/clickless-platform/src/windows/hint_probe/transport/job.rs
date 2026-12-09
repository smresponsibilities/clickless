//! Process creation and private kill-on-close Job Object ownership.
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_SUSPENDED, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
    GetCurrentProcess, GetProcessHandleCount, GetProcessTimes, InitializeProcThreadAttributeList,
    OpenProcess, PROC_THREAD_ATTRIBUTE_JOB_LIST, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, ResumeThread, STARTUPINFOEXW,
    TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

static OWNED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub(super) fn owned_handle_count() -> usize {
    OWNED.load(std::sync::atomic::Ordering::SeqCst)
}

pub(super) struct Handle(pub(super) HANDLE);

impl Handle {
    pub(super) fn new(raw: HANDLE) -> Self {
        OWNED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Self(raw)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0) };
        }
        OWNED.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(super) fn creation(process: HANDLE) -> Result<u64, String> {
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    if unsafe { GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) } == 0 {
        return Err("Process creation identity unavailable".into());
    }
    Ok((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

pub(super) fn handle_count() -> Result<u32, String> {
    let mut count = 0;
    if unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) } == 0 {
        return Err("Cannot query parent handle count".into());
    }
    Ok(count)
}

pub(super) fn current_creation() -> Result<u64, String> {
    creation(unsafe { GetCurrentProcess() })
}

pub(super) fn verify_parent(pid: u32, expected: u64) -> Result<Handle, String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return Err("Cannot open worker parent".into());
    }
    let process = Handle::new(process);
    if creation(process.0)? != expected {
        return Err("Worker parent identity changed".into());
    }
    Ok(process)
}

pub(super) fn open_live_process(pid: u32, expected: u64) -> Result<Handle, String> {
    let raw = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if raw.is_null() {
        return Err("Cannot open worker exit witness".into());
    }
    let handle = Handle::new(raw);
    if creation(handle.0)? != expected
        || unsafe { WaitForSingleObject(handle.0, 0) }
            != windows_sys::Win32::Foundation::WAIT_TIMEOUT
    {
        return Err("Worker identity changed or process is not live".into());
    }
    Ok(handle)
}

pub(super) fn wait_for_exit(process: &Handle, until: Instant) -> Result<(), String> {
    if unsafe { WaitForSingleObject(process.0, remaining(until)) } != WAIT_OBJECT_0 {
        return Err("Worker exit not confirmed".into());
    }
    Ok(())
}

pub(super) fn remaining(until: Instant) -> u32 {
    until
        .saturating_duration_since(Instant::now())
        .as_millis()
        .min(u128::from(u32::MAX - 1)) as u32
}

struct Attributes {
    // Both allocations stay alive until DeleteProcThreadAttributeList.
    storage: Vec<usize>,
    jobs: Box<[HANDLE; 1]>,
}

impl Attributes {
    fn new(job: HANDLE) -> Result<Self, String> {
        let mut bytes = 0;
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut bytes) };
        if bytes == 0 || bytes > 65_536 {
            return Err("Invalid process attribute allocation".into());
        }
        let mut storage = vec![0_usize; bytes.div_ceil(size_of::<usize>())];
        let ptr = storage.as_mut_ptr().cast();
        if unsafe { InitializeProcThreadAttributeList(ptr, 1, 0, &mut bytes) } == 0 {
            return Err("Cannot initialize process attributes".into());
        }
        let mut result = Self {
            storage,
            jobs: Box::new([job]),
        };
        if unsafe {
            UpdateProcThreadAttribute(
                result.storage.as_mut_ptr().cast(),
                0,
                PROC_THREAD_ATTRIBUTE_JOB_LIST as usize,
                result.jobs.as_ptr().cast(),
                size_of::<HANDLE>(),
                null_mut(),
                null(),
            )
        } == 0
        {
            return Err("Cannot attach creation-time Job Object".into());
        }
        Ok(result)
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.storage.as_mut_ptr().cast()) };
    }
}

pub(super) struct Child {
    job: Handle,
    process: Handle,
    pid: u32,
}

impl Child {
    pub(super) fn spawn(
        exe: &Path,
        name: &std::ffi::OsStr,
        fixture: Option<u64>,
    ) -> Result<Self, String> {
        let exe = exe
            .canonicalize()
            .map_err(|_| "Cannot resolve worker executable")?;
        let exe_wide: Vec<u16> = exe.as_os_str().encode_wide().chain([0]).collect();
        let name = name.to_str().ok_or("Invalid pipe name")?;
        // Pipe names are generated locally from ASCII hex; no user input.
        let mut command = format!(
            "clickless --a11y-worker {} {} {}",
            name,
            std::process::id(),
            current_creation()?
        );
        if let Some(hwnd) = fixture {
            command.push_str(&format!(" --fixture-hwnd={hwnd}"));
        }
        let mut command: Vec<u16> = command.encode_utf16().chain([0]).collect();
        let job = unsafe { CreateJobObjectW(null(), null()) };
        if job.is_null() {
            return Err("Cannot create private worker job".into());
        }
        let job = Handle::new(job);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        } == 0
        {
            return Err("Cannot configure private worker job".into());
        }
        let mut attributes = Attributes::new(job.0)?;
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.lpAttributeList = attributes.storage.as_mut_ptr().cast();
        let mut info = PROCESS_INFORMATION::default();
        if unsafe {
            CreateProcessW(
                exe_wide.as_ptr(),
                command.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_SUSPENDED,
                null(),
                null(),
                &startup.StartupInfo,
                &mut info,
            )
        } == 0
        {
            return Err("Cannot create contained worker".into());
        }
        drop(attributes);
        let process = Handle::new(info.hProcess);
        let thread = Handle::new(info.hThread);
        let mut contained = 0;
        if unsafe { IsProcessInJob(process.0, job.0, &mut contained) } == 0
            || contained == 0
            || unsafe { ResumeThread(thread.0) } != 1
        {
            unsafe { TerminateProcess(process.0, 1) };
            return Err("Cannot verify and resume contained worker".into());
        }
        Ok(Self {
            job,
            process,
            pid: info.dwProcessId,
        })
    }

    pub(super) fn close_job_and_wait(mut self, until: Instant) -> Result<(), String> {
        if unsafe { CloseHandle(self.job.0) } == 0 {
            return Err("Cannot close worker job".into());
        }
        self.job.0 = null_mut();
        let result = self.wait(until);
        if result.is_err() {
            // Cleanup only after the independent kill-on-close assertion fails.
            unsafe { TerminateProcess(self.process.0, 1) };
        }
        result
    }

    pub(super) fn pid(&self) -> u32 {
        self.pid
    }

    pub(super) fn creation(&self) -> Result<u64, String> {
        creation(self.process.0)
    }

    pub(super) fn wait(&self, until: Instant) -> Result<(), String> {
        wait_for_exit(&self.process, until)
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        if !self.job.0.is_null() {
            unsafe { TerminateJobObject(self.job.0, 1) };
        }
        // Closing the last job handle is a second containment boundary.
    }
}
