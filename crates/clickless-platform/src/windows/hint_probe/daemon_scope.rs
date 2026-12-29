//! Daemon-owned foreground evidence. Worker and daemon revisions are
//! process-local counters, never interchangeable.
use super::{
    DpiContext, WindowIdentity, foreground, foreground_journal::Owner, integrity,
    keyboard_layout::HintKeyboardLayout, occlusion, search_policy::verified_executable,
    window_bounds,
};
use crate::display::{Display, displays};
use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use clickless_core::grid::Rect;
use clickless_core::hints::lifecycle::Scope;
use clickless_core::hints::snapshot::{
    CoordinateSpace, DiscoverySnapshot, PointOrigin, SelectionToken, WindowIdentity as WorkerWindow,
};
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::System::StationsAndDesktops::{
    GetThreadDesktop, GetUserObjectInformationW, UOI_IO,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetWindowThreadProcessId, IsIconic, IsWindowVisible, WindowFromPoint,
};

/// Keep the watch alive across discovery, presentation and verification.
pub struct DaemonWatch {
    watch: foreground::Watch,
}

/// Receives no window title, accessible property, or keyboard state.
#[derive(Clone, Copy)]
pub(in crate::windows) struct ActivationPermit {
    stamp: (usize, u64),
    identity: WindowIdentity,
}

impl ActivationPermit {
    /// Cheap USER32 read only; no process handle or file access in the hook.
    pub(in crate::windows) fn matches_current_owner(self, stamp: (usize, u64)) -> bool {
        if self.stamp != stamp {
            return false;
        }
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(stamp.0 as _, &mut pid) };
        thread != 0 && thread == self.identity.thread && pid == self.identity.pid
    }

    pub(in crate::windows) fn still_matches(self, scope: &DaemonScope) -> bool {
        self.stamp == scope.activation_stamp() && self.identity == scope.identity
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DaemonScope {
    hwnd: usize,
    identity: WindowIdentity,
    local_revision: u64,
    keyboard_layout: HintKeyboardLayout,
    bounds: Rect,
    displays: Vec<Display>,
}

fn input_desktop(thread: u32) -> bool {
    let desktop = unsafe { GetThreadDesktop(thread) };
    if desktop.is_null() {
        return false;
    }
    let mut receiving = 0_i32;
    let mut needed = 0_u32;
    let bytes = size_of::<i32>() as u32;
    // The returned desktop handle is borrowed, not closed.
    unsafe {
        GetUserObjectInformationW(
            desktop,
            UOI_IO,
            (&mut receiving as *mut i32).cast(),
            bytes,
            &mut needed,
        ) != 0
            && needed == bytes
            && receiving != 0
    }
}

impl DaemonWatch {
    /// Start off the keyboard callback. No COM or provider activity.
    pub fn start() -> Result<Self, String> {
        Ok(Self {
            watch: foreground::Watch::start()?,
        })
    }

    /// Bounded hook-time witness: no COM, process queries or IPC.
    pub fn activation_stamp(&self) -> Result<(usize, u64), String> {
        let revision = self.watch.revision()?;
        let hwnd = unsafe { GetForegroundWindow() }.0 as usize;
        if hwnd == 0 || self.watch.revision()? != revision {
            return Err("Foreground activation unavailable".into());
        }
        Ok((hwnd, revision))
    }

    /// Off-hook only. Bind the executable to the already observed foreground,
    /// including process creation, instead of authorizing a reused HWND/PID.
    pub(in crate::windows) fn attest_activation_app(
        &self,
        stamp: (usize, u64),
    ) -> Option<(ActivationPermit, String)> {
        if self.activation_stamp().ok()? != stamp {
            return None;
        }
        let window = HWND(stamp.0 as _);
        let identity = WindowIdentity::capture(window).ok()?;
        let image = verified_executable(identity)?;
        if WindowIdentity::capture(window).ok()? != identity
            || self.activation_stamp().ok()? != stamp
        {
            return None;
        }
        Some((ActivationPermit { stamp, identity }, image))
    }

    /// Capture before requesting discovery, then independently recapture
    /// when a reply is received and immediately before output.
    pub fn capture(&self) -> Result<DaemonScope, String> {
        let _dpi = DpiContext::enter()?;
        let local_revision = self.watch.revision()?;
        let window = unsafe { GetForegroundWindow() };
        if window.0.is_null()
            || unsafe { IsWindowVisible(window.0) } == 0
            || unsafe { IsIconic(window.0) } != 0
        {
            return Err("Foreground window unavailable".into());
        }
        let identity = WindowIdentity::capture(window)?;
        let keyboard_layout = HintKeyboardLayout::capture(identity.thread)
            .ok_or("Semantic hints require a stable native keyboard layout")?;
        if !input_desktop(unsafe { GetCurrentThreadId() }) || !input_desktop(identity.thread) {
            return Err("Input desktop changed or unavailable".into());
        }
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        let bounds = window_bounds(window)?;
        let displays = displays();
        if displays.is_empty()
            || identity.pid == std::process::id()
            || identity.creation == 0
            || self.watch.revision()? != local_revision
            || unsafe { GetForegroundWindow() } != window
            || WindowIdentity::capture(window)? != identity
            || !keyboard_layout.matches_thread(identity.thread)
        {
            return Err("Foreground scope changed".into());
        }
        Ok(DaemonScope {
            hwnd: window.0 as usize,
            identity,
            local_revision,
            keyboard_layout,
            bounds,
            displays,
        })
    }

    pub fn still_current(&self, expected: &DaemonScope) -> Result<(), String> {
        if &self.capture()? != expected {
            return Err("Daemon scope changed".into());
        }
        Ok(())
    }

    /// Fixture-only visual barrier. Every native field except the changed
    /// layout is still checked. The caller may not handle an intent or a
    /// worker response while the barrier is active.
    #[cfg(feature = "test-fixture-target")]
    pub fn still_current_except_layout_for_fixture(
        &self,
        expected: &DaemonScope,
    ) -> Result<(), String> {
        let mut current = self.capture()?;
        if current.keyboard_layout == expected.keyboard_layout {
            return Err("Fixture performed no keyboard layout change".into());
        }
        current.keyboard_layout = expected.keyboard_layout;
        if &current != expected {
            return Err("Daemon scope changed".into());
        }
        Ok(())
    }

    /// Just a terminal Focus receipt. Discovery, pre-dispatch, and all
    /// mouse/scroll actions still require exact raw revision equality.
    pub fn still_current_after_focus(&self, expected: &DaemonScope) -> Result<(), String> {
        let mut current = self.capture()?;
        let latest = current.local_revision;
        current.local_revision = expected.local_revision;
        if &current != expected
            || !self
                .watch
                .focus_event_history(
                    expected.hwnd,
                    Owner {
                        thread: expected.identity.thread,
                        pid: expected.identity.pid,
                    },
                    expected.local_revision,
                    latest,
                    None,
                )?
                .preserved()
            || unsafe { GetForegroundWindow() }.0 as usize != expected.hwnd
            || self.watch.revision()? != latest
        {
            return Err("Daemon scope changed after native focus".into());
        }
        Ok(())
    }

    /// Independent check for closure of a one-use Focus transaction.
    /// This cannot be used to check a point or resume a session.
    pub fn still_current_after_terminal_focus(
        &self,
        expected: &DaemonScope,
        hit: usize,
    ) -> Result<(), String> {
        let mut current = self.capture()?;
        let latest = current.local_revision;
        current.local_revision = expected.local_revision;
        let owner = Owner {
            thread: expected.identity.thread,
            pid: expected.identity.pid,
        };
        if &current != expected
            || !foreground::owned_focus_hit(expected.hwnd as _, hit as _, owner)
            || !self.watch.terminal_focus_history(
                expected.hwnd,
                hit,
                owner,
                expected.local_revision,
                latest,
                false,
            )?
            || unsafe { GetForegroundWindow() }.0 as usize != expected.hwnd
            || self.watch.revision()? != latest
        {
            return Err("Daemon could not independently close delivered focus".into());
        }
        Ok(())
    }

    /// Pair the independently captured daemon scope with the worker's
    /// snapshot identity. The controller uses the worker's revision only
    /// as a correlation token; still_current checks our own event counter.
    pub fn correlate(
        &self,
        expected: &DaemonScope,
        snapshot: &DiscoverySnapshot,
        epoch: u64,
        generation: u64,
    ) -> Result<Scope, String> {
        self.still_current(expected)?;
        if !expected.matches_worker(snapshot.window())
            || snapshot.worker_epoch() != epoch
            || snapshot.generation() != generation
            || snapshot.coordinate_space() != CoordinateSpace::WindowsPhysicalPixels
            || snapshot.monitors().len() != expected.displays.len()
            || !snapshot
                .monitors()
                .iter()
                .zip(&expected.displays)
                .all(|(monitor, display)| {
                    monitor.bounds == display.rect && monitor.scale_percent == display.scale_percent
                })
        {
            return Err("Worker discovery scope mismatch".into());
        }
        Ok(Scope {
            worker_epoch: epoch,
            window: snapshot.window(),
        })
    }

    /// Final independent native point gate, after a matched worker verify.
    /// This is not atomic with subsequent pointer dispatch; the caller
    /// must use the returned physical point immediately, once only.
    pub fn checked_point(
        &self,
        expected: &DaemonScope,
        token: SelectionToken,
    ) -> Result<(i32, i32), String> {
        let (x, y, _) = self.checked_native_point(expected, token)?;
        Ok((x, y))
    }

    /// A native mouse-capture owner can redirect an otherwise valid point.
    /// Never try to clear that user's/app's capture to complete a gesture.
    pub fn checked_uncaptured_point(
        &self,
        expected: &DaemonScope,
        token: SelectionToken,
    ) -> Result<(i32, i32), String> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetGUIThreadInfo};

        let point = self.checked_point(expected, token)?;
        let mut gui: GUITHREADINFO = unsafe { std::mem::zeroed() };
        gui.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
        if unsafe { GetGUIThreadInfo(expected.identity.thread, &mut gui) } == 0
            || !gui.hwndCapture.is_null()
        {
            return Err("Native mouse is captured or its capture owner is unavailable".into());
        }
        self.still_current(expected)?;
        Ok(point)
    }

    pub fn checked_focus_hit(
        &self,
        expected: &DaemonScope,
        token: SelectionToken,
    ) -> Result<usize, String> {
        let (_, _, hwnd) = self.checked_native_point(expected, token)?;
        Ok(hwnd)
    }

    fn checked_native_point(
        &self,
        expected: &DaemonScope,
        token: SelectionToken,
    ) -> Result<(i32, i32, usize), String> {
        let _dpi = DpiContext::enter()?;
        self.still_current(expected)?;
        let (x, y) = token.candidate.point;
        if !expected.matches_worker(token.window)
            || token.candidate.point_origin != PointOrigin::ProviderPoint
            || !expected.bounds.contains(x, y)
            || !token.candidate.target.bounds.contains(x, y)
            || !expected.displays.iter().any(|d| d.rect.contains(x, y))
        {
            return Err("Semantic point is not authorized".into());
        }
        let point = POINT {
            x: i32::try_from(x).map_err(|_| "Invalid physical point")?,
            y: i32::try_from(y).map_err(|_| "Invalid physical point")?,
        };
        let window = HWND(expected.hwnd as _);
        if occlusion::above(window.0)?.iter().any(|r| r.contains(x, y)) {
            return Err("Semantic point is occluded".into());
        }
        let hit = unsafe { WindowFromPoint(point) };
        if hit.is_null() || unsafe { GetAncestor(hit, GA_ROOT) } as usize != expected.identity.root
        {
            return Err("Semantic point belongs to another window".into());
        }
        self.still_current(expected)?;
        Ok((point.x, point.y, hit as usize))
    }
}

impl DaemonScope {
    pub fn activation_stamp(&self) -> (usize, u64) {
        (self.hwnd, self.local_revision)
    }

    pub fn controller_scope(&self, epoch: u64) -> Scope {
        Scope {
            worker_epoch: epoch,
            window: WorkerWindow {
                token: self.hwnd as u64,
                process_id: self.identity.pid,
                process_creation: self.identity.creation,
                revision: self.local_revision,
            },
        }
    }

    /// Check only the already witnessed thread's layout on key down. No
    /// translation, provider queries or input queue attachment in the hook.
    pub fn input_layout_current(&self) -> bool {
        self.keyboard_layout.matches_thread(self.identity.thread)
    }

    pub fn has_label_keys(&self) -> bool {
        self.keyboard_layout.label_keys()
    }

    pub fn search_character(&self, vk: u8) -> Result<Option<char>, String> {
        if !self.input_layout_current() {
            return Err("Semantic input layout changed".into());
        }
        let translated = self.keyboard_layout.query_character(vk);
        if !self.input_layout_current() {
            return Err("Semantic input layout changed".into());
        }
        Ok(translated)
    }

    pub fn monitor_rects(&self) -> Vec<Rect> {
        self.displays.iter().map(|display| display.rect).collect()
    }

    fn matches_worker(&self, window: WorkerWindow) -> bool {
        window.token == self.hwnd as u64
            && window.process_id == self.identity.pid
            && window.process_creation == self.identity.creation
            && window.revision != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_revision_is_not_the_daemon_revision() {
        let scope = DaemonScope {
            hwnd: 100,
            identity: WindowIdentity {
                pid: 42,
                thread: 43,
                creation: 50,
                root: 100,
            },
            local_revision: 99,
            keyboard_layout: HintKeyboardLayout::synthetic(0x409),
            bounds: Rect::new(0, 0, 100, 100),
            displays: vec![],
        };
        let mut worker = WorkerWindow {
            token: 100,
            process_id: 42,
            process_creation: 50,
            revision: 2,
        };
        assert!(scope.matches_worker(worker));
        worker.revision = 0;
        assert!(!scope.matches_worker(worker));
        worker.revision = 99;
        worker.process_creation += 1;
        assert!(!scope.matches_worker(worker));
    }
}
