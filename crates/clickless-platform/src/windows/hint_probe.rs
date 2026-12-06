//! Explicit read-only UI Automation diagnostic. No hooks, names, values,
//! screenshots, invocation, pointer output, or persistent identifiers.
use ::windows::Win32::Foundation::{HWND, POINT};
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use ::windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId, UIA_ComboBoxControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId,
    UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};
use ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use clickless_core::grid::Rect;
use clickless_core::hints::{HintSession, MAX_TARGETS, Target};
use std::time::{Duration, Instant};

const MAX_NODES: usize = 2048;
const MAX_DEPTH: usize = 40;
const BUDGET: Duration = Duration::from_secs(5);

#[derive(Debug)]
pub struct ProbeStats {
    pub visited: usize,
    pub candidates: usize,
}

struct Apartment;

impl Apartment {
    fn initialize() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|_| "UIA COM initialization failed")?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn guard(window: HWND, started: Instant) -> Result<(), String> {
    if started.elapsed() >= BUDGET {
        return Err("UIA scan exceeded its cooperative time budget.".into());
    }
    if unsafe { GetForegroundWindow() } != window {
        return Err("Foreground window changed; discarded scan.".into());
    }
    Ok(())
}

// The bindings report a null interface as E_POINTER. This diagnostic
// treats it as end-of-branch; other provider errors discard the scan.
// Validate this behavior on native fixtures before production use.
fn optional_element(
    result: ::windows::core::Result<IUIAutomationElement>,
) -> Result<Option<IUIAutomationElement>, String> {
    match result {
        Ok(element) => Ok(Some(element)),
        Err(error) if error.code().0 == 0x80004003_u32 as i32 => Ok(None),
        Err(_) => Err("UIA tree traversal failed.".into()),
    }
}

fn candidate(
    automation: &IUIAutomation,
    element: &IUIAutomationElement,
    monitors: &[Rect],
    id: u64,
) -> Option<Target> {
    // All untrusted provider failures here mean omission, not permission
    // to dispatch an action. Only conservative control types are sampled.
    unsafe {
        let role = element.CurrentControlType().ok()?;
        if ![
            UIA_ButtonControlTypeId,
            UIA_CheckBoxControlTypeId,
            UIA_ComboBoxControlTypeId,
            UIA_HyperlinkControlTypeId,
            UIA_ListItemControlTypeId,
            UIA_MenuItemControlTypeId,
            UIA_RadioButtonControlTypeId,
            UIA_TabItemControlTypeId,
            UIA_TreeItemControlTypeId,
        ]
        .contains(&role)
            || !element.CurrentIsEnabled().ok()?.as_bool()
            || element.CurrentIsOffscreen().ok()?.as_bool()
        {
            return None;
        }
        let rect = element.CurrentBoundingRectangle().ok()?;
        let bounds = Rect::new(
            i64::from(rect.left),
            i64::from(rect.top),
            i64::from(rect.right) - i64::from(rect.left),
            i64::from(rect.bottom) - i64::from(rect.top),
        );
        if bounds.width <= 0 || bounds.height <= 0 {
            return None;
        }
        let mut point = POINT::default();
        if !element.GetClickablePoint(&mut point).ok()?.as_bool() {
            return None;
        }
        let (x, y) = (i64::from(point.x), i64::from(point.y));
        if !bounds.contains(x, y) || !monitors.iter().any(|monitor| monitor.contains(x, y)) {
            return None;
        }
        let hit = automation.ElementFromPoint(point).ok()?;
        if !automation.CompareElements(element, &hit).ok()?.as_bool() {
            return None;
        }
        Some(Target { id, bounds })
    }
}

/// Run on a dedicated diagnostic process/thread with no application UI.
/// A cooperative deadline cannot interrupt an individual COM call: the
/// CLI supervisor additionally imposes an outer process timeout.
pub fn inspect() -> Result<ProbeStats, String> {
    let started = Instant::now();
    let _apartment = Apartment::initialize()?;
    let window = unsafe { GetForegroundWindow() };
    if window.0.is_null() {
        return Err("No foreground window available.".into());
    }
    let monitors = super::display::monitor_rects();
    if monitors.is_empty() {
        return Err("No monitor geometry available.".into());
    }
    let automation: IUIAutomation =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "Cannot initialize UI Automation")?;
    let root = unsafe { automation.ElementFromHandle(window) }
        .map_err(|_| "Cannot resolve foreground accessibility root")?;
    let walker =
        unsafe { automation.ControlViewWalker() }.map_err(|_| "Cannot resolve UIA control view")?;
    // Stack entries visit one node and optionally its sibling. Never
    // traverse the foreground root's siblings (other windows).
    let mut stack = vec![(root, 0, false)];
    let mut visited = 0;
    let mut targets = Vec::new();
    while let Some((element, depth, sibling)) = stack.pop() {
        guard(window, started)?;
        if visited >= MAX_NODES || depth > MAX_DEPTH {
            return Err("UIA traversal limit reached; discarded scan.".into());
        }
        visited += 1;
        if sibling {
            if let Some(next) =
                optional_element(unsafe { walker.GetNextSiblingElement(&element) })?
            {
                stack.push((next, depth, true));
            }
        }
        // Never inspect text or descend into a password subtree; unknown
        // password status is treated conservatively too.
        if unsafe { element.CurrentIsPassword() }
            .map_or(true, |value| value.as_bool())
        {
            continue;
        }
        if let Some(target) = candidate(&automation, &element, &monitors, visited as u64) {
            if targets.len() >= MAX_TARGETS {
                return Err("Hint capacity reached; discarded scan.".into());
            }
            targets.push(target);
        }
        guard(window, started)?;
        if let Some(child) = optional_element(unsafe { walker.GetFirstChildElement(&element) })? {
            stack.push((child, depth + 1, true));
        }
    }
    guard(window, started)?;
    if super::display::monitor_rects() != monitors {
        return Err("Monitor geometry changed; discarded scan.".into());
    }
    let candidates = if targets.is_empty() {
        0
    } else {
        HintSession::new(1, targets)
            .map_err(|_| "Invalid hint snapshot")?
            .visible()
            .count()
    };
    Ok(ProbeStats {
        visited,
        candidates,
    })
}
