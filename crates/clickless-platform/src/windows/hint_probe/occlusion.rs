//! Conservative rectangular occlusion sampling, not proof of clickability.
//! This is run once before and once after discovery, never per candidate.
use clickless_core::grid::Rect;
use std::collections::HashSet;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GW_HWNDPREV, GWL_EXSTYLE, GetAncestor, GetLayeredWindowAttributes, GetWindow,
    GetWindowLongW, GetWindowRect, IsIconic, IsWindow, IsWindowVisible, LWA_ALPHA, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

const MAX_WINDOWS: usize = 512;

fn frame(hwnd: HWND) -> Result<Option<Rect>, String> {
    if unsafe { IsWindow(hwnd) } == 0 {
        return Err("Window disappeared during occlusion sampling.".into());
    }
    if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 {
        return Ok(None);
    }
    let mut cloaked = 0_u32;
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        )
    };
    if result >= 0 && cloaked != 0 {
        return Ok(None);
    }
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    if style & WS_EX_LAYERED != 0 {
        if style & WS_EX_TRANSPARENT != 0 {
            return Ok(None);
        }
        let mut alpha = 255;
        let mut flags = 0;
        if unsafe { GetLayeredWindowAttributes(hwnd, std::ptr::null_mut(), &mut alpha, &mut flags) }
            != 0
            && flags & LWA_ALPHA != 0
            && alpha == 0
        {
            return Ok(None);
        }
    }
    let mut rect = RECT::default();
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut rect as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    };
    if result < 0 && unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
        return Err("Occluding window geometry unavailable.".into());
    }
    let width = i64::from(rect.right) - i64::from(rect.left);
    let height = i64::from(rect.bottom) - i64::from(rect.top);
    Ok((width > 0 && height > 0)
        .then(|| Rect::new(i64::from(rect.left), i64::from(rect.top), width, height)))
}

/// EnumWindows documentation does not promise Z-order. Use explicit
/// predecessor traversal with a visited set and hard cap instead; any
/// invalid handle or incomplete enumeration discards the diagnostic.
pub(super) fn above(target: HWND) -> Result<Vec<Rect>, String> {
    let root = unsafe { GetAncestor(target, GA_ROOT) };
    if root.is_null() {
        return Err("Cannot resolve top-level occlusion root.".into());
    }
    let target = root;
    let mut seen = HashSet::new();
    seen.insert(target);
    let mut hwnd = target;
    let mut rects = Vec::new();
    for _ in 0..MAX_WINDOWS {
        hwnd = unsafe { GetWindow(hwnd, GW_HWNDPREV) };
        if hwnd.is_null() {
            if unsafe { IsWindow(target) } == 0 {
                return Err("Target disappeared during occlusion sampling.".into());
            }
            return Ok(rects);
        }
        if !seen.insert(hwnd) {
            return Err("Z-order changed during occlusion sampling.".into());
        }
        if let Some(rect) = frame(hwnd)? {
            rects.push(rect);
        }
    }
    Err("Occlusion sampling limit exceeded.".into())
}
