//! Native read-only fixture windows. Compiled only for explicit test builds.
mod faults;
pub use faults::{dense_and_moved_controls, hung_provider_recovery};

use super::{occlusion, verify_startup_dpi};
use clickless_core::grid::Rect;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, HWND_TOPMOST, LWA_ALPHA,
    RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetWindowPos, ShowWindow, WM_ACTIVATE, WNDCLASSW, WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

static ACTIVATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn overlay_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_ACTIVATE {
        ACTIVATIONS.fetch_add(1, Ordering::Relaxed);
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

unsafe extern "system" fn target_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

struct Window(HWND);

impl Drop for Window {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

fn make_window(class: &str, style: u32, x: i32) -> Result<Window, String> {
    let class = wide(class);
    let window = unsafe {
        CreateWindowExW(
            style,
            class.as_ptr(),
            class.as_ptr(),
            WS_POPUP,
            x,
            80,
            60,
            60,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    if window.is_null() {
        return Err("Cannot create native fixture window".into());
    }
    Ok(Window(window))
}

fn show(window: &Window, x: i32, width: i32) -> Result<(), String> {
    unsafe {
        ShowWindow(window.0, SW_SHOWNOACTIVATE);
        if SetWindowPos(
            window.0,
            HWND_TOPMOST,
            x,
            80,
            width,
            60,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        ) == 0
        {
            return Err("Cannot position native fixture window".into());
        }
    }
    Ok(())
}

/// Test actual Z order with the exact native style matrix. No UIA call is
/// made on the owner thread, and no synthetic keyboard or mouse input.
pub fn occlusion_and_nonactivation() -> Result<(), String> {
    verify_startup_dpi()?;
    let target_class = wide("ClicklessOcclusionTargetFixture");
    let overlay_class = wide("ClicklessOcclusionOverlayFixture");
    let classes: [(_, WNDPROC); 2] = [
        (target_class.as_ptr(), Some(target_proc)),
        (overlay_class.as_ptr(), Some(overlay_proc)),
    ];
    for (name, proc) in classes {
        let class = WNDCLASSW {
            lpfnWndProc: proc,
            lpszClassName: name,
            ..WNDCLASSW::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err("Cannot register native fixture window".into());
        }
    }
    let common = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
    let target = make_window("ClicklessOcclusionTargetFixture", common, 80)?;
    show(&target, 80, 240)?;
    let foreground = unsafe { GetForegroundWindow() };
    let a = make_window("ClicklessOcclusionOverlayFixture", common, 90)?;
    let b = make_window(
        "ClicklessOcclusionOverlayFixture",
        common | WS_EX_TRANSPARENT,
        170,
    )?;
    let c = make_window(
        "ClicklessOcclusionOverlayFixture",
        common | WS_EX_LAYERED | WS_EX_TRANSPARENT,
        250,
    )?;
    if unsafe { SetLayeredWindowAttributes(c.0, 0, 255, LWA_ALPHA) } == 0 {
        return Err("Cannot configure layered fixture".into());
    }
    ACTIVATIONS.store(0, Ordering::Relaxed);
    show(&a, 90, 60)?;
    show(&b, 170, 60)?;
    show(&c, 250, 60)?;
    if ACTIVATIONS.load(Ordering::Relaxed) != 0 || unsafe { GetForegroundWindow() } != foreground {
        return Err("Native no-activate overlay changed activation".into());
    }
    let bounds = occlusion::above(target.0)?;
    let covered = |x| bounds.iter().any(|rect: &Rect| rect.contains(x, 110));
    if !covered(120) || !covered(200) || covered(280) {
        return Err("Native occlusion style matrix mismatch".into());
    }
    Ok(())
}
