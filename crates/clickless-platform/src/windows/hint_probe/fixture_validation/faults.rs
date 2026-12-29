//! Real native windows owned by a dedicated message-pumping thread.
use super::super::transport::{Worker, WorkerExitWitness};
use super::{Window, wide};
use clickless_core::hints::snapshot::{SelectionToken, SemanticRole};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetWindowRect, MSG, MWMO_INPUTAVAILABLE,
    MoveWindow, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW,
    SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WM_GETOBJECT, WNDCLASSW, WS_CHILD,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

static ARM: AtomicBool = AtomicBool::new(false);
static ENTERED: AtomicBool = AtomicBool::new(false);
static RELEASE: AtomicPtr<c_void> = AtomicPtr::new(null_mut());

unsafe extern "system" fn fixture_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_GETOBJECT && ARM.load(Ordering::Acquire) {
        ENTERED.store(true, Ordering::Release);
        let event = RELEASE.load(Ordering::Acquire);
        if !event.is_null() {
            unsafe { WaitForSingleObject(event, 5_000) };
        }
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

enum Command {
    Move,
    Stop,
}

type Point = (i64, i64);
type Ready = (u64, Vec<Point>);

struct Fixture {
    command: Sender<Command>,
    moved: Receiver<Result<Point, String>>,
    thread: Option<JoinHandle<()>>,
    release: Event,
    hwnd: u64,
    points: Vec<Point>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        ARM.store(false, Ordering::Release);
        unsafe { SetEvent(self.release.0) };
        let _ = self.command.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        RELEASE.store(null_mut(), Ordering::Release);
    }
}

fn point(hwnd: HWND) -> Result<Point, String> {
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err("Fixture rectangle unavailable".into());
    }
    Ok((
        (i64::from(rect.left) + i64::from(rect.right)) / 2,
        (i64::from(rect.top) + i64::from(rect.bottom)) / 2,
    ))
}

fn owner(
    count: usize,
    ready: Sender<Result<Ready, String>>,
    commands: Receiver<Command>,
    moved: Sender<Result<Point, String>>,
) -> Result<(), String> {
    let module = unsafe { GetModuleHandleW(null()) };
    let class_name = wide("ClicklessNativeFaultFixture");
    let class = WNDCLASSW {
        lpfnWndProc: Some(fixture_proc),
        hInstance: module,
        lpszClassName: class_name.as_ptr(),
        ..WNDCLASSW::default()
    };
    let atom = unsafe { RegisterClassW(&class) };
    if atom == 0
        && unsafe { windows_sys::Win32::Foundation::GetLastError() }
            != windows_sys::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS
    {
        return Err("Cannot register fault fixture".into());
    }
    let root = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_POPUP,
            16,
            16,
            680,
            640,
            null_mut(),
            null_mut(),
            module,
            null_mut(),
        )
    };
    if root.is_null() {
        return Err("Cannot create fault fixture".into());
    }
    let root = Window(root);
    let button_class = wide("BUTTON");
    let label = wide("Fixture");
    // Seeded permutation of independent physical positions; leave a
    // separate strip for the moved target (x + 80 from first cell).
    let mut slots: Vec<usize> = (0..count).collect();
    let mut seed = 0x1357_2468_u32;
    for i in (1..slots.len()).rev() {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        slots.swap(i, seed as usize % (i + 1));
    }
    let mut buttons = Vec::with_capacity(count);
    let mut positions = Vec::with_capacity(count);
    for slot in slots {
        let x = 8 + (slot % 27) as i32 * 22;
        let y = 8 + (slot / 27) as i32 * 22;
        let child = unsafe {
            CreateWindowExW(
                0,
                button_class.as_ptr(),
                label.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                x,
                y,
                20,
                20,
                root.0,
                null_mut(),
                module,
                null_mut(),
            )
        };
        if child.is_null() {
            return Err("Cannot create fixture button".into());
        }
        buttons.push(child);
        positions.push((x, y));
    }
    unsafe { ShowWindow(root.0, SW_SHOWNOACTIVATE) };
    let points = buttons
        .iter()
        .map(|hwnd| point(*hwnd))
        .collect::<Result<Vec<_>, _>>()?;
    ready
        .send(Ok((root.0 as usize as u64, points)))
        .map_err(|_| "Fixture receiver dropped")?;
    let mut msg = MSG::default();
    loop {
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        match commands.try_recv() {
            Ok(Command::Stop) | Err(mpsc::TryRecvError::Disconnected) => break,
            Ok(Command::Move) => {
                let result = (|| {
                    let (x, y) = positions[0];
                    if unsafe { MoveWindow(buttons[0], x + 80, y, 20, 20, 1) } == 0 {
                        return Err("Fixture button move failed".into());
                    }
                    point(buttons[0])
                })();
                let _ = moved.send(result);
            }
            Err(mpsc::TryRecvError::Empty) => {
                // Wake immediately for synchronous UIA window messages.
                // Keep the two-millisecond command-channel polling bound.
                unsafe {
                    MsgWaitForMultipleObjectsEx(0, null(), 2, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                };
            }
        }
    }
    Ok(())
}

impl Fixture {
    fn start(count: usize) -> Result<Self, String> {
        super::verify_startup_dpi()?;
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err("Cannot allocate fixture teardown event".into());
        }
        let release = Event(event);
        let (ready_tx, ready) = mpsc::channel();
        let (command, commands) = mpsc::channel();
        let (moved_tx, moved) = mpsc::channel();
        let thread = thread::spawn(move || {
            if let Err(error) = owner(count, ready_tx.clone(), commands, moved_tx) {
                let _ = ready_tx.send(Err(error));
            }
        });
        let mut fixture = Self {
            command,
            moved,
            thread: Some(thread),
            release,
            hwnd: 0,
            points: Vec::new(),
        };
        let (hwnd, points) = ready
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "Fixture startup timed out")??;
        fixture.hwnd = hwnd;
        fixture.points = points;
        RELEASE.store(fixture.release.0, Ordering::Release);
        ENTERED.store(false, Ordering::Release);
        Ok(fixture)
    }

    fn worker(&self, executable: &Path, epoch: u64) -> Result<Worker, String> {
        Worker::spawn_fixture(
            executable,
            epoch,
            Instant::now() + Duration::from_secs(5),
            self.hwnd,
        )
    }
}

fn until() -> Instant {
    Instant::now() + Duration::from_secs(6)
}

pub fn hung_provider_recovery(executable: &Path) -> Result<(), String> {
    let fixture = Fixture::start(0)?;
    let mut worker = fixture.worker(executable, 1)?;
    worker.ping(until())?;
    let (pid, creation) = worker.process_identity()?;
    let witness = WorkerExitWitness::open(pid, creation)?;
    ARM.store(true, Ordering::Release);
    let started = Instant::now();
    let result = worker.discover(1, started + Duration::from_millis(500));
    let elapsed = started.elapsed();
    let entered = ENTERED.load(Ordering::Acquire);
    drop(fixture);
    if !entered {
        return Err("WM_GETOBJECT fault was not entered".into());
    }
    if elapsed > Duration::from_millis(750) {
        return Err("Hung provider exceeded supervisor bound".into());
    }
    match result {
        Err(error) if error == "Pipe operation timed out" || error == "Pipe read deadline" => {}
        Err(error) => {
            return Err(format!(
                "Hung provider returned before IPC timeout: {error}"
            ));
        }
        Ok(_) => return Err("Hung provider unexpectedly returned a snapshot".into()),
    }
    witness.wait(started + Duration::from_secs(1))?;
    let healthy = Fixture::start(10)?;
    let mut worker = healthy.worker(executable, 2)?;
    let snapshot = worker.discover(1, until())?;
    if snapshot.window().token != healthy.hwnd
        || !snapshot
            .candidates()
            .iter()
            .any(|c| c.role == SemanticRole::Button)
    {
        return Err("Healthy worker rediscovery failed".into());
    }
    worker.shutdown(until())?;
    eprintln!(
        "windows-latest CI runner: hung_provider_timeout_ms={}",
        elapsed.as_millis()
    );
    Ok(())
}

pub fn dense_and_moved_controls(executable: &Path) -> Result<(), String> {
    for count in [10, 256, 300] {
        let fixture = Fixture::start(count)?;
        let mut worker = fixture.worker(executable, count as u64)?;
        let started = Instant::now();
        let snapshot = worker.discover(1, until())?;
        let discovery_ms = started.elapsed().as_millis();
        if snapshot.window().token != fixture.hwnd {
            return Err("Wrong dense fixture window".into());
        }
        for &(x, y) in &fixture.points {
            if !snapshot
                .candidates()
                .iter()
                .any(|c| c.role == SemanticRole::Button && c.target.bounds.contains(x, y))
            {
                return Err("Expected dense fixture button absent".into());
            }
        }
        let (x, y) = fixture.points[0];
        let candidate = snapshot
            .candidates()
            .iter()
            .find(|c| c.role == SemanticRole::Button && c.target.bounds.contains(x, y))
            .copied()
            .ok_or("Moved fixture button absent")?;
        let token = SelectionToken {
            worker_epoch: snapshot.worker_epoch(),
            generation: snapshot.generation(),
            window: snapshot.window(),
            candidate,
        };
        fixture
            .command
            .send(Command::Move)
            .map_err(|_| "Fixture move command failed")?;
        let moved = fixture
            .moved
            .recv_timeout(Duration::from_secs(2))
            .map_err(|_| "Fixture move acknowledgement timed out")??;
        if moved != (x + 80, y) {
            return Err("Fixture did not move by expected distance".into());
        }
        match worker.verify(
            token,
            clickless_core::hints::wire::payload::SelectionSource::Labels,
            until(),
        ) {
            Err(error)
                if error == "Native element geometry, identity or visibility changed"
                    || error == "Native element changed" => {}
            _ => return Err("Moved target was not strictly rejected".into()),
        }
        eprintln!(
            "windows-latest CI runner: dense_count={count} discovery_ms={discovery_ms} moved_rejected=true"
        );
    }
    Ok(())
}
