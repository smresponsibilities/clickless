//! Process-local foreground revision, with a real Win32 message pump.
//! No COM, input injection, or application names in the callback.
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetMessageW, MSG, PM_NOREMOVE, PeekMessageW,
    PostThreadMessageW, WINEVENT_OUTOFCONTEXT, WM_QUIT,
};

static ACTIVE: AtomicBool = AtomicBool::new(false);
static REVISION: AtomicU64 = AtomicU64::new(1);

unsafe extern "system" fn changed(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    let _ = REVISION.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |r| {
        Some(r.saturating_add(1))
    });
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
