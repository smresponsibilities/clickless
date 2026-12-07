//! Explicit read-only UI Automation diagnostic. No hooks, names, values,
//! screenshots, invocation, pointer output, or persistent identifiers.
use ::windows::Win32::Foundation::HWND;
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use ::windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation2, IUIAutomationElement, TreeScope_Element,
    UIA_BoundingRectanglePropertyId, UIA_ButtonControlTypeId, UIA_CheckBoxControlTypeId,
    UIA_ClickablePointPropertyId, UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId, UIA_IsPasswordPropertyId,
    UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId, UIA_RadioButtonControlTypeId,
    UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};
use ::windows::Win32::System::Ole::SafeArrayGetDim;
use ::windows::Win32::System::Variant::{
    VARIANT, VT_ARRAY, VT_BOOL, VT_R8, VariantToDoubleArray,
};
use ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use clickless_core::grid::Rect;
use clickless_core::hints::geometry::{provisional_center, visible_bounds};
use clickless_core::hints::snapshot::{Candidate, SemanticRole};
use clickless_core::hints::{HintSession, MAX_TARGETS, Target};
use std::collections::HashMap;
mod occlusion;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, RECT};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::{
    AreDpiAwarenessContextsEqual, DPI_AWARENESS_CONTEXT,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetThreadDpiAwarenessContext,
    SetProcessDpiAwarenessContext, SetThreadDpiAwarenessContext,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowThreadProcessId};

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

/// Call before creating UI or initializing COM in feature-enabled binaries.
/// A manifest may already have fixed the process context; verify the
/// effective context rather than treating any access-denied as success.
pub fn verify_startup_dpi() -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if AreDpiAwarenessContextsEqual(
            GetThreadDpiAwarenessContext(),
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        ) == 0
        {
            return Err("Semantic hints require effective PerMonitorV2 DPI awareness.".into());
        }
    }
    Ok(())
}

// Keep physical screen coordinates consistent with UIA for this diagnostic.
struct DpiContext(DPI_AWARENESS_CONTEXT);

impl DpiContext {
    fn enter() -> Result<Self, String> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if previous.is_null() {
            return Err("Cannot establish per-monitor DPI awareness.".into());
        }
        Ok(Self(previous))
    }
}

impl Drop for DpiContext {
    fn drop(&mut self) {
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

// This identity is sampled before and after the scan. It is not an event
// revision: away-and-back focus or same-process HWND reuse can still evade it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WindowIdentity {
    pid: u32,
    thread: u32,
    creation: u64,
}

impl WindowIdentity {
    fn capture(window: HWND) -> Result<Self, String> {
        let mut pid = 0;
        let thread = unsafe { GetWindowThreadProcessId(window.0, &mut pid) };
        if thread == 0 || pid == 0 {
            return Err("Cannot identify foreground window.".into());
        }
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return Err("Foreground process is unavailable or protected.".into());
        }
        let mut creation = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let ok =
            unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
        unsafe { CloseHandle(process) };
        let mut current_pid = 0;
        let current_thread = unsafe { GetWindowThreadProcessId(window.0, &mut current_pid) };
        if ok == 0 || current_pid != pid || current_thread != thread {
            return Err("Foreground process identity changed or was unavailable.".into());
        }
        Ok(Self {
            pid,
            thread,
            creation: (u64::from(creation.dwHighDateTime) << 32)
                | u64::from(creation.dwLowDateTime),
        })
    }
}

fn window_bounds(window: HWND) -> Result<Rect, String> {
    let mut rect = RECT::default();
    if unsafe { GetWindowRect(window.0, &mut rect) } == 0 {
        return Err("Foreground window geometry unavailable.".into());
    }
    let bounds = Rect::new(
        i64::from(rect.left),
        i64::from(rect.top),
        i64::from(rect.right) - i64::from(rect.left),
        i64::from(rect.bottom) - i64::from(rect.top),
    );
    if bounds.width <= 0 || bounds.height <= 0 {
        return Err("Foreground window has no visible bounds.".into());
    }
    Ok(bounds)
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

fn decode_point(value: &VARIANT) -> Option<(i64, i64)> {
    if value.vt().0 != (VT_ARRAY.0 | VT_R8.0) {
        return None;
    }
    // SAFETY: exact non-BYREF VT_ARRAY | VT_R8 checked above. The
    // VARIANT owns the array and remains alive throughout conversion.
    let array = unsafe { value.Anonymous.Anonymous.Anonymous.parray };
    if array.is_null() || unsafe { SafeArrayGetDim(array) } != 1 {
        return None;
    }
    let mut coords = [0.0_f64; 2];
    let mut count = 0;
    unsafe { VariantToDoubleArray(value, &mut coords, &mut count) }.ok()?;
    if count != 2
        || coords.iter().any(|v| {
            !v.is_finite() || *v < f64::from(i32::MIN) || *v > f64::from(i32::MAX)
        })
    {
        return None;
    }
    Some((coords[0].round() as i64, coords[1].round() as i64))
}

fn password_status(element: &IUIAutomationElement) -> Option<bool> {
    let value =
        unsafe { element.GetCachedPropertyValueEx(UIA_IsPasswordPropertyId, true) }.ok()?;
    if value.vt() != VT_BOOL {
        return None;
    }
    bool::try_from(&value).ok()
}

fn candidate(
    element: &IUIAutomationElement,
    window: Rect,
    monitors: &[Rect],
    occluders: &[Rect],
    id: u64,
    is_password: bool,
) -> Option<Candidate> {
    // All untrusted provider failures here mean omission, not permission
    // to dispatch an action. Only conservative control types are sampled.
    unsafe {
        let role = element.CachedControlType().ok()?;
        let roles = [
            (UIA_ButtonControlTypeId, SemanticRole::Button),
            (UIA_CheckBoxControlTypeId, SemanticRole::Toggle),
            (UIA_ComboBoxControlTypeId, SemanticRole::ComboBox),
            (UIA_EditControlTypeId, SemanticRole::Edit),
            (UIA_HyperlinkControlTypeId, SemanticRole::Link),
            (UIA_ListItemControlTypeId, SemanticRole::ListItem),
            (UIA_MenuItemControlTypeId, SemanticRole::MenuItem),
            (UIA_RadioButtonControlTypeId, SemanticRole::Toggle),
            (UIA_TabItemControlTypeId, SemanticRole::Tab),
            (UIA_TreeItemControlTypeId, SemanticRole::TreeItem),
        ];
        let role = roles.iter().find(|(kind, _)| *kind == role)?.1;
        if !element.CachedIsEnabled().ok()?.as_bool() || element.CachedIsOffscreen().ok()?.as_bool()
        {
            return None;
        }
        let rect = element.CachedBoundingRectangle().ok()?;
        let bounds = Rect::new(
            i64::from(rect.left),
            i64::from(rect.top),
            i64::from(rect.right) - i64::from(rect.left),
            i64::from(rect.bottom) - i64::from(rect.top),
        );
        if bounds.width <= 0 || bounds.height <= 0 {
            return None;
        }
        let value = element
            .GetCachedPropertyValueEx(UIA_ClickablePointPropertyId, true)
            .ok()?;
        let (x, y) = decode_point(&value)
            .filter(|&(x, y)| visible_bounds(bounds, window, monitors, (x, y)).is_some())
            .or_else(|| provisional_center(bounds, window, monitors))?;
        let bounds = visible_bounds(bounds, window, monitors, (x, y))?;
        // Provisional discovery only. Do not issue per-target hit-test RPCs.
        if occluders.iter().any(|rect| rect.contains(x, y)) {
            return None;
        }
        Some(Candidate {
            target: Target { id, bounds },
            point: (x, y),
            role,
            is_password,
        })
    }
}

/// Run on a dedicated diagnostic process/thread with no application UI.
/// A cooperative deadline cannot interrupt an individual COM call: the
/// CLI supervisor additionally imposes an outer process timeout.
pub fn inspect() -> Result<ProbeStats, String> {
    let started = Instant::now();
    let _dpi = DpiContext::enter()?;
    let _apartment = Apartment::initialize()?;
    let window = unsafe { GetForegroundWindow() };
    if window.0.is_null() {
        return Err("No foreground window available.".into());
    }
    let identity = WindowIdentity::capture(window)?;
    let bounds = window_bounds(window)?;
    let occluders = occlusion::above(window.0)?;
    let displays = super::display::displays();
    let monitors: Vec<_> = displays.iter().map(|display| display.rect).collect();
    if monitors.is_empty() {
        return Err("No monitor geometry available.".into());
    }
    let automation: IUIAutomation2 =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "Cannot initialize UI Automation 2")?;
    // These are per-call limits, not a hard overall deadline.
    unsafe {
        automation
            .SetConnectionTimeout(200)
            .map_err(|_| "Cannot configure UIA connection timeout")?;
        automation
            .SetTransactionTimeout(350)
            .map_err(|_| "Cannot configure UIA transaction timeout")?;
        automation
            .SetAutoSetFocus(false)
            .map_err(|_| "Cannot disable automatic UIA focus")?;
    }
    let cache = unsafe { automation.CreateCacheRequest() }
        .map_err(|_| "Cannot create UIA cache request")?;
    // Element-only caching retains the bounded walker. No unrestricted
    // subtree query, names, values, or patterns. Live references remain
    // local to this apartment for traversal and strict hit testing.
    unsafe {
        cache
            .SetTreeScope(TreeScope_Element)
            .map_err(|_| "Cannot configure UIA cache scope")?;
        for property in [
            UIA_ControlTypePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_ClickablePointPropertyId,
        ] {
            cache
                .AddProperty(property)
                .map_err(|_| "Cannot configure UIA cached property")?;
        }
    }
    let root = unsafe { automation.ElementFromHandleBuildCache(window, &cache) }
        .map_err(|_| "Cannot resolve foreground accessibility root")?;
    let walker =
        unsafe { automation.ControlViewWalker() }.map_err(|_| "Cannot resolve UIA control view")?;
    // Stack entries visit one node and optionally its sibling. Never
    // traverse the foreground root's siblings (other windows).
    let mut stack = vec![(root, 0, false, Vec::<u64>::new())];
    let mut visited = 0;
    let mut points = HashMap::new();
    let mut found = 0;
    while let Some((element, depth, sibling, ancestors)) = stack.pop() {
        guard(window, started)?;
        if visited >= MAX_NODES || depth > MAX_DEPTH {
            return Err("UIA traversal limit reached; discarded scan.".into());
        }
        visited += 1;
        if sibling
            && let Some(next) = optional_element(unsafe {
                walker.GetNextSiblingElementBuildCache(&element, &cache)
            })?
        {
            stack.push((next, depth, true, ancestors.clone()));
        }
        // Geometry of a password field is targetable; never descend into
        // protected content or collect names/values. Unknown status fails closed.
        let Some(is_password) = password_status(&element) else {
            continue;
        };
        if let Some(candidate) = candidate(
            &element,
            bounds,
            &monitors,
            &occluders,
            visited as u64,
            is_password,
        ) {
            if found >= MAX_TARGETS {
                return Err("Hint capacity reached; discarded scan.".into());
            }
            found += 1;
            points
                .entry(candidate.point)
                .or_insert_with(Vec::new)
                .push((candidate, ancestors.clone()));
        }
        guard(window, started)?;
        if is_password {
            continue;
        }
        if let Some(child) =
            optional_element(unsafe { walker.GetFirstChildElementBuildCache(&element, &cache) })?
        {
            let mut path = ancestors;
            path.push(visited as u64);
            stack.push((child, depth + 1, true, path));
        }
    }
    guard(window, started)?;
    if super::display::displays() != displays
        || WindowIdentity::capture(window)? != identity
        || window_bounds(window)? != bounds
        || occlusion::above(window.0)? != occluders
    {
        return Err("Window identity or display geometry changed; discarded scan.".into());
    }
    guard(window, started)?;
    let targets: Vec<_> = points
        .into_values()
        .filter_map(|group| {
            clickless_core::hints::snapshot::resolve_point_conflict(&group)
                .map(|candidate| candidate.target)
        })
        .collect();
    let candidates = if targets.is_empty() {
        0
    } else {
        HintSession::new_ergonomic(1, targets)
            .map_err(|_| "Invalid hint snapshot")?
            .visible()
            .count()
    };
    Ok(ProbeStats {
        visited,
        candidates,
    })
}
