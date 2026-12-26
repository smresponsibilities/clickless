//! Process-local foreground revision, with a real Win32 message pump.
//! No COM, input injection, or application names in the callback.
use super::foreground_journal::{Continuity, Event, Journal, Owner};
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GA_ROOT, GetAncestor, GetMessageW,
    GetWindowThreadProcessId, IsWindowVisible, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW,
    WINEVENT_OUTOFCONTEXT, WM_QUIT,
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(1);
static JOURNAL: Mutex<Journal> = Mutex::new(Journal::new());

unsafe extern "system" fn changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    object: i32,
    child: i32,
    generator_thread: u32,
    _time: u32,
) {
    // Preserve the immediate, lock-free invalidation used by every
    // pre-dispatch check. A reader who sees the revision before its
    // corresponding entry must treat the receipt as incomplete.
    let Ok(previous) = REVISION.try_update(Ordering::SeqCst, Ordering::SeqCst, |value| {
        Some(value.saturating_add(1))
    }) else {
        return;
    };
    // WINEVENTPROC gives the generating thread, not the HWND owner.
    // Read the owning thread/PID before locking. These are retained only
    // in the bounded process-local journal, never in the receipt/log.
    let mut pid = 0;
    let thread = if window.is_null() {
        0
    } else {
        unsafe { GetWindowThreadProcessId(window, &mut pid) }
    };
    // Dedicated event pump, never the low-level input callback. No
    // Win32/UIA calls while holding the small terminal-receipt journal.
    let Ok(mut journal) = JOURNAL.lock() else {
        REVISION.store(u64::MAX, Ordering::SeqCst);
        return;
    };
    journal.record(Event {
        revision: previous.saturating_add(1),
        hwnd: window as usize,
        owner: Owner { thread, pid },
        generator_thread,
        object,
        child,
    });
}

pub(super) fn owned_focus_hit(root: HWND, hit: HWND, owner: Owner) -> bool {
    let mut pid = 0;
    !root.is_null()
        && !hit.is_null()
        && hit != root
        && unsafe {
            IsWindowVisible(hit) != 0
                && GetAncestor(hit, GA_ROOT) == root
                && GetWindowThreadProcessId(hit, &mut pid) == owner.thread
                && pid == owner.pid
        }
}

pub(super) struct Watch {
    thread_id: u32,
    done: Receiver<()>,
    join: Option<JoinHandle<()>>,
}

impl Watch {
    pub(super) fn start() -> Result<Self, String> {
        if ACTIVE.swap(true, Ordering::SeqCst) {
            return Err("Foreground watcher already active".into());
        }
        let (ready_tx, ready_rx) = sync_channel(0);
        let (done_tx, done) = sync_channel(1);
        let spawn = std::thread::Builder::new()
            .name("clickless-foreground-events".into())
            .spawn(move || {
                let mut message = MSG::default();
                // Force creation of the queue before publishing the thread ID.
                unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE) };
                let hook = unsafe {
                    SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        null_mut(),
                        Some(changed),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT,
                    )
                };
                if !hook.is_null() {
                    let id = unsafe { GetCurrentThreadId() };
                    if ready_tx.send(id).is_ok() {
                        while unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } > 0 {
                            unsafe { DispatchMessageW(&message) };
                        }
                    }
                    unsafe { UnhookWinEvent(hook) };
                } else {
                    let _ = ready_tx.send(0);
                }
                ACTIVE.store(false, Ordering::SeqCst);
                let _ = done_tx.send(());
            });
        let join = match spawn {
            Ok(join) => join,
            Err(_) => {
                ACTIVE.store(false, Ordering::SeqCst);
                return Err("Cannot start foreground message pump".into());
            }
        };
        let thread_id = ready_rx
            .recv_timeout(Duration::from_millis(500))
            .map_err(|_| "Foreground watcher startup timed out")?;
        if thread_id == 0 {
            return Err("Cannot install foreground event hook".into());
        }
        Ok(Self {
            thread_id,
            done,
            join: Some(join),
        })
    }

    pub(super) fn revision(&self) -> Result<u64, String> {
        let revision = REVISION.load(Ordering::SeqCst);
        if !ACTIVE.load(Ordering::SeqCst) || revision == u64::MAX {
            return Err("Foreground revision unavailable".into());
        }
        Ok(revision)
    }

    /// Allow only exact scope notifications in the interval after a
    /// previously strict Focus check. No gap, overflow or foreign event.
    pub(super) fn focus_event_history(
        &self,
        hwnd: usize,
        owner: Owner,
        start: u64,
        end: u64,
        selected_hit: Option<usize>,
    ) -> Result<Continuity, String> {
        let journal = JOURNAL
            .lock()
            .map_err(|_| "Foreground revision unavailable")?;
        if self.revision()? != end {
            return Ok(Continuity::InvalidInterval);
        }
        Ok(journal.continuity(start, end, hwnd, owner, selected_hit))
    }
    pub(super) fn terminal_focus_history(
        &self,
        root: usize,
        hit: usize,
        owner: Owner,
        start: u64,
        end: u64,
        require_hit: bool,
    ) -> Result<bool, String> {
        let journal = JOURNAL
            .lock()
            .map_err(|_| "Foreground revision unavailable")?;
        Ok(self.revision()? == end
            && journal.terminal_focus_history(start, end, root, hit, owner, require_hit))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // Bounded teardown: the isolated worker process is the final
        // containment boundary if the message thread cannot exit.
        if self.join.as_ref().is_some_and(|join| !join.is_finished()) {
            unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) };
        }
        // Join only after the thread acknowledges unhooking.
        if self.done.recv_timeout(Duration::from_millis(200)).is_ok()
            && let Some(join) = self.join.take()
        {
            let _ = join.join();
        }
    }
}
