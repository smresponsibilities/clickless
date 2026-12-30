//! UI Automation discovery and verification. Diagnostic discovery remains read-only.
//! Explicit search reads bounded transient names; only scoped scroll and focus may call native provider actions.
#[cfg(feature = "test-fixture-target")]
use super::discover_evidence::{Counts, Phase, Trace, sampled_call};
use ::windows::Win32::Foundation::{HWND, POINT};
use ::windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    SAFEARRAY,
};
use ::windows::Win32::System::Ole::{
    SafeArrayDestroy, SafeArrayGetDim, SafeArrayGetElement, SafeArrayGetElemsize,
    SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayGetVartype,
};
use ::windows::Win32::System::Variant::{
    VARIANT, VT_ARRAY, VT_BOOL, VT_I4, VT_R8, VariantToDoubleArray,
};
use ::windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationScrollPattern,
    ScrollAmount_LargeDecrement, ScrollAmount_LargeIncrement, ScrollAmount_NoAmount,
    ScrollAmount_SmallDecrement, ScrollAmount_SmallIncrement, TreeScope_Children,
    TreeScope_Element, UIA_BoundingRectanglePropertyId, UIA_ButtonControlTypeId,
    UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId, UIA_ClickablePointPropertyId,
    UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_GroupControlTypeId, UIA_HyperlinkControlTypeId,
    UIA_ImageControlTypeId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId,
    UIA_IsPasswordPropertyId, UIA_IsScrollPatternAvailablePropertyId, UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId, UIA_PROPERTY_ID, UIA_ProcessIdPropertyId,
    UIA_RadioButtonControlTypeId, UIA_RuntimeIdPropertyId, UIA_ScrollPatternId,
    UIA_TabItemControlTypeId, UIA_TextControlTypeId, UIA_TreeItemControlTypeId,
};
use ::windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use clickless_core::grid::Rect;
use clickless_core::hints::alias_book::{
    AliasPreview, AliasPreviewReport, AliasRouteStatus, ResolvedLabels,
};
use clickless_core::hints::geometry::{provisional_center, reported_point_bounds, visible_bounds};
use clickless_core::hints::scroll::{
    ScrollDirection, ScrollDiscovery, ScrollReceipt, ScrollResume, ScrollResumeAnchor,
    ScrollResumeBudget,
};
use clickless_core::hints::search::{MAX_NAME_BYTES, SearchAnswer};
use clickless_core::hints::search_policy::{POLICY_UNAVAILABLE, SearchPolicy};
use clickless_core::hints::search_witness::{NAME_CHANGED, SearchWitnesses};
use clickless_core::hints::snapshot::{
    Candidate, CoordinateSpace, DiscoverySnapshot, Monitor, PointOrigin, SelectionToken,
    SemanticRole, WindowIdentity as SnapshotWindow,
};
use clickless_core::hints::wire::{action_tick_is_current, payload::SelectionSource};
use clickless_core::hints::{MAX_TARGETS, Target};
use std::collections::{HashMap, HashSet};
pub mod daemon_scope;
#[cfg(feature = "test-fixture-target")]
#[doc(hidden)]
pub mod fixture_validation;
mod focus_scope;
mod foreground;
mod foreground_journal;
mod integrity;
mod keyboard_layout;
mod occlusion;
mod profile_file;
mod saved_labels;
pub(super) mod search_policy;
pub mod transport;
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
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, WindowFromPoint,
};

const MAX_NODES: usize = 2048;
const MAX_PROVIDER_CHILDREN: usize = 20_000;
const MAX_DEPTH: usize = 40;
// The native foreground root commonly represents a Window or Pane, not
// an action target. Retain protection and role before walking descendants
// but avoid opening unnecessary root geometry/point/identity properties.
const ORDINARY_ROOT_PROBE: [UIA_PROPERTY_ID; 2] =
    [UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId];
const CANDIDATE_PROPERTIES: [UIA_PROPERTY_ID; 7] = [
    UIA_ControlTypePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_IsOffscreenPropertyId,
    UIA_IsPasswordPropertyId,
    UIA_BoundingRectanglePropertyId,
    UIA_ClickablePointPropertyId,
    UIA_RuntimeIdPropertyId,
];
const BUDGET: Duration = Duration::from_secs(5);
pub(super) const FOCUS_TERMINAL_DELIVERED: &str = focus_scope::TERMINAL_DELIVERED;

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
    root: usize,
}

impl WindowIdentity {
    fn capture(window: HWND) -> Result<Self, String> {
        let root = unsafe { GetAncestor(window.0, GA_ROOT) };
        if root.is_null() {
            return Err("Cannot resolve foreground root.".into());
        }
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
            root: root as usize,
            creation: (u64::from(creation.dwHighDateTime) << 32)
                | u64::from(creation.dwLowDateTime),
        })
    }
}

fn current_element_bounds(element: &IUIAutomationElement) -> Result<Rect, String> {
    let live =
        unsafe { element.CurrentBoundingRectangle() }.map_err(|_| "Native bounds unavailable")?;
    Ok(Rect::new(
        i64::from(live.left),
        i64::from(live.top),
        i64::from(live.right) - i64::from(live.left),
        i64::from(live.bottom) - i64::from(live.top),
    ))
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

fn guard(
    window: HWND,
    started: Instant,
    watch: &foreground::Watch,
    revision: u64,
    focus_phase: Option<focus_scope::Phase>,
) -> Result<(), String> {
    if started.elapsed() >= BUDGET {
        return Err("UIA scan exceeded its cooperative time budget.".into());
    }
    focus_scope::check(
        window.0 as usize,
        unsafe { GetForegroundWindow() }.0 as usize,
        revision,
        || watch.revision(),
        focus_phase,
    )
}

// UIA returns S_OK plus NULL at a leaf or final sibling. windows-core
// 0.62 maps that null interface to Error::empty(), not E_POINTER.
// Actual failing HRESULTs (including E_POINTER) must discard the scan.
fn optional_element(
    result: ::windows::core::Result<IUIAutomationElement>,
) -> Result<Option<IUIAutomationElement>, String> {
    match result {
        Ok(element) => Ok(Some(element)),
        Err(error) if error.code() == ::windows::core::Error::empty().code() => Ok(None),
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
    // Use the OS conversion routine rather than borrowing raw pvData.
    // No manual array lock or borrowed kernel/provider pointer escapes.
    if unsafe { SafeArrayGetVartype(array) }.ok()? != VT_R8
        || unsafe { SafeArrayGetElemsize(array) } != 8
    {
        return None;
    }
    let lower = unsafe { SafeArrayGetLBound(array, 1) }.ok()?;
    let upper = unsafe { SafeArrayGetUBound(array, 1) }.ok()?;
    if i64::from(upper) - i64::from(lower) + 1 != 2 {
        return None;
    }
    let mut coords = [0.0_f64; 2];
    let mut count = 0;
    unsafe { VariantToDoubleArray(value, &mut coords, &mut count) }.ok()?;
    if count != 2
        || coords
            .iter()
            .any(|v| !v.is_finite() || *v < f64::from(i32::MIN) || *v > f64::from(i32::MAX))
    {
        return None;
    }
    Some((coords[0].round() as i64, coords[1].round() as i64))
}

// Some native controls omit the cached ClickablePoint property even when
// UIA can return an actionable point through its dedicated live API.
// A TRUE result is UIA evidence, not a locally inferred rectangle center.
fn live_clickable_point(element: &IUIAutomationElement) -> Option<(i64, i64)> {
    let mut point = POINT::default();
    if !unsafe { element.GetClickablePoint(&mut point) }
        .ok()?
        .as_bool()
    {
        return None;
    }
    Some((i64::from(point.x), i64::from(point.y)))
}

// A bounded cache read avoids one GetRuntimeId RPC per discovered element.
fn runtime_id(array: *const SAFEARRAY) -> Option<Vec<i32>> {
    if array.is_null()
        || unsafe { SafeArrayGetDim(array) } != 1
        || unsafe { SafeArrayGetVartype(array) }.ok()? != VT_I4
        || unsafe { SafeArrayGetElemsize(array) } != 4
    {
        return None;
    }
    let lo = unsafe { SafeArrayGetLBound(array, 1) }.ok()?;
    let hi = unsafe { SafeArrayGetUBound(array, 1) }.ok()?;
    let count = i64::from(hi) - i64::from(lo) + 1;
    if !(1..=64).contains(&count) {
        return None;
    }
    let mut values = Vec::with_capacity(count as usize);
    for index in lo..=hi {
        let mut value = 0_i32;
        unsafe { SafeArrayGetElement(array, &index, (&mut value as *mut i32).cast()) }.ok()?;
        values.push(value);
    }
    Some(values)
}

fn cached_runtime_id(element: &IUIAutomationElement) -> Option<Vec<i32>> {
    let value = unsafe { element.GetCachedPropertyValueEx(UIA_RuntimeIdPropertyId, true) }.ok()?;
    if value.vt().0 != (VT_ARRAY.0 | VT_I4.0) {
        return None;
    }
    runtime_id(unsafe { value.Anonymous.Anonymous.Anonymous.parray })
}

struct OwnedRuntimeId(*mut SAFEARRAY);

impl Drop for OwnedRuntimeId {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { SafeArrayDestroy(self.0) };
        }
    }
}

fn live_runtime_id(element: &IUIAutomationElement) -> Option<Vec<i32>> {
    let array = OwnedRuntimeId(unsafe { element.GetRuntimeId() }.ok()?);
    runtime_id(array.0)
}

fn password_status(element: &IUIAutomationElement) -> Option<bool> {
    let value = unsafe { element.GetCachedPropertyValueEx(UIA_IsPasswordPropertyId, true) }.ok()?;
    if value.vt() != VT_BOOL {
        return None;
    }
    bool::try_from(&value).ok()
}

fn live_password_status(element: &IUIAutomationElement) -> Option<bool> {
    let value =
        unsafe { element.GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true) }.ok()?;
    if value.vt() != VT_BOOL {
        return None;
    }
    bool::try_from(&value).ok()
}

fn live_search_name(element: &IUIAutomationElement) -> Option<String> {
    // Reject lossy conversion: different provider strings must not compare
    // equal because a malformed UTF-16 sequence became a replacement glyph.
    // The supervisor still bounds the RPC before BSTR size can be checked.
    let name = unsafe { element.CurrentName() }.ok()?;
    if name.is_empty() || name.len() > MAX_NAME_BYTES {
        return None;
    }
    String::try_from(&name)
        .ok()
        .filter(|text| text.len() <= MAX_NAME_BYTES)
}

fn cached_search_eligibility(parts: [Option<bool>; 4]) -> Option<bool> {
    if parts.contains(&Some(false)) {
        Some(false)
    } else if parts.into_iter().all(|part| part == Some(true)) {
        Some(true)
    } else {
        None // Unsupported/incomplete. Only this case gets current-property fallback.
    }
}

fn with_unprotected_search_name<T>(
    current: impl Fn() -> Result<(), String>,
    protected: impl FnOnce() -> Option<bool>,
    name: impl FnOnce() -> Option<T>,
) -> Result<Option<T>, String> {
    current()?;
    if protected() != Some(false) {
        return Ok(None);
    }
    current()?;
    Ok(name())
}

fn semantic_role(role: UIA_CONTROLTYPE_ID) -> Option<SemanticRole> {
    let roles = [
        (UIA_ButtonControlTypeId, SemanticRole::Button),
        (UIA_CheckBoxControlTypeId, SemanticRole::Toggle),
        (UIA_ComboBoxControlTypeId, SemanticRole::ComboBox),
        (UIA_EditControlTypeId, SemanticRole::Edit),
        (UIA_DocumentControlTypeId, SemanticRole::Document),
        (UIA_HyperlinkControlTypeId, SemanticRole::Link),
        (UIA_ListItemControlTypeId, SemanticRole::ListItem),
        (UIA_MenuItemControlTypeId, SemanticRole::MenuItem),
        (UIA_RadioButtonControlTypeId, SemanticRole::Toggle),
        (UIA_TabItemControlTypeId, SemanticRole::Tab),
        (UIA_TreeItemControlTypeId, SemanticRole::TreeItem),
    ];
    roles
        .iter()
        .find(|(kind, _)| *kind == role)
        .map(|(_, role)| *role)
}

fn ordinary_root_needs_candidate_cache(role: UIA_CONTROLTYPE_ID) -> bool {
    semantic_role(role).is_some()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CandidateMode {
    Ordinary,
    Scroll,
    Diagnostic,
}

fn candidate(
    element: &IUIAutomationElement,
    window: Rect,
    monitors: &[Rect],
    occluders: &[Rect],
    id: u64,
    is_password: bool,
    mode: CandidateMode,
) -> Option<(Candidate, Rect)> {
    // All untrusted provider failures here mean omission, not permission
    // to dispatch an action. Only conservative control types are sampled.
    unsafe {
        let role = element.CachedControlType().ok()?;
        let role = if mode == CandidateMode::Scroll {
            if is_password || [UIA_EditControlTypeId, UIA_ComboBoxControlTypeId].contains(&role) {
                return None;
            }
            let available = element
                .GetCachedPropertyValueEx(UIA_IsScrollPatternAvailablePropertyId, true)
                .ok()?;
            if available.vt() != VT_BOOL || bool::try_from(&available).ok() != Some(true) {
                return None;
            }
            SemanticRole::Other
        } else {
            semantic_role(role)?
        };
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
        let provider_point = if mode == CandidateMode::Scroll {
            None // Geometry for a badge only, never pointer output.
        } else {
            element
                .GetCachedPropertyValueEx(UIA_ClickablePointPropertyId, true)
                .ok()
                .and_then(|value| decode_point(&value))
                .filter(|&(x, y)| visible_bounds(bounds, window, monitors, (x, y)).is_some())
        };
        let ((x, y), point_origin) = match provider_point {
            Some(point) => (point, PointOrigin::ProviderPoint),
            None => (
                provisional_center(bounds, window, monitors)?,
                if mode == CandidateMode::Ordinary {
                    PointOrigin::NeedsProviderPoint
                } else {
                    PointOrigin::InferredCenter
                },
            ),
        };
        let visible = visible_bounds(bounds, window, monitors, (x, y))?;
        // Provisional discovery only. Do not issue per-target hit-test RPCs.
        if occluders.iter().any(|rect| rect.contains(x, y)) {
            return None;
        }
        Some((
            Candidate {
                target: Target {
                    id,
                    bounds: visible,
                },
                point: (x, y),
                point_origin,
                role,
                is_password,
            },
            // Preserve the original control extent if the provider's
            // later physical point belongs to another monitor segment.
            bounds,
        ))
    }
}

// UIA has already materialized the direct-child array at this point.
// Limit local traversal separately from pathological provider fanout.
fn bounded_child_count(count: usize, remaining: usize, depth: usize) -> Result<usize, String> {
    if count > MAX_PROVIDER_CHILDREN {
        return Err("UIA traversal limit reached; discarded scan.".into());
    }
    Ok(if depth >= MAX_DEPTH {
        0
    } else {
        count.min(remaining)
    })
}

struct RetainedCandidate {
    candidate: Candidate,
    element: IUIAutomationElement,
    runtime_id: Vec<i32>,
    deferred_bounds: Option<Rect>,
    protection: Option<bool>,
}

// Short-lived, local evidence of an applied one-shot scroll. Carries no
// selection token, can never act, and is spent on the next discovery only.
struct ScrollWitness {
    anchor: ScrollResumeAnchor,
    element: IUIAutomationElement,
    runtime_id: Vec<i32>,
    native_role: ::windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
    live_rect: Rect,
    window_bounds: Rect,
    displays: Vec<super::display::Display>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollResumeOutcome {
    MissingWitness,
    ChangedScope,
    NoTime,
    AmbiguousIdentity,
    ChangedRoleOrBounds,
    DeadlineSetting,
    OldBounds,
    ElementCompare,
    Offered,
}

/// Set both UIA timeouts for just the optional calls. If this Windows build
/// rejects or silently clamps a value above the reserved budget, decline
/// continuation. On restore failure no subsequent action uses this worker.
fn with_scroll_resume_timeouts<T>(
    automation: &IUIAutomation2,
    probe: impl FnOnce() -> T,
) -> Result<Option<T>, String> {
    let (Ok(connection), Ok(transaction)) = (unsafe { automation.ConnectionTimeout() }, unsafe {
        automation.TransactionTimeout()
    }) else {
        return Ok(None);
    };
    let cap = ScrollResumeBudget::RPC_TIMEOUT_MS;
    let configure = || unsafe {
        automation.SetConnectionTimeout(connection.min(cap))?;
        automation.SetTransactionTimeout(transaction.min(cap))?;
        Ok::<_, ::windows::core::Error>((
            automation.ConnectionTimeout()?,
            automation.TransactionTimeout()?,
        ))
    };
    let result = configure()
        .ok()
        .filter(|&(connect, transaction)| {
            (1..=cap).contains(&connect) && (1..=cap).contains(&transaction)
        })
        .map(|_| probe());
    // Attempt both restores even after partial setup or a read error.
    let restored_connection = unsafe { automation.SetConnectionTimeout(connection) };
    let restored_transaction = unsafe { automation.SetTransactionTimeout(transaction) };
    if restored_connection.is_err()
        || restored_transaction.is_err()
        || unsafe { automation.ConnectionTimeout() }.ok() != Some(connection)
        || unsafe { automation.TransactionTimeout() }.ok() != Some(transaction)
    {
        return Err("Cannot restore native provider timeouts".into());
    }
    Ok(result)
}

struct RetainedGeneration {
    epoch: u64,
    generation: u64,
    window: HWND,
    identity: WindowIdentity,
    snapshot_window: SnapshotWindow,
    window_bounds: Rect,
    displays: Vec<super::display::Display>,
    candidates: HashMap<u64, RetainedCandidate>,
    scroll_mode: bool,
    truncated: bool,
    saved_labels: Option<saved_labels::ActiveLabels>,
    click_prepared: Option<(SelectionToken, SelectionSource)>,
    first_double_verified: bool,
    resolved_point: Option<SelectionToken>,
    search_witnesses: SearchWitnesses,
    search_policy: Option<SearchPolicy>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VerifyMode {
    ReadOnly,
    PrepareClick,
    FirstDouble,
    Focus(u64),
}

/// Thread-affine provider session. COM references are dropped before the
/// apartment. No method can inject pointer or keyboard input.
pub struct ProbeSession {
    retained: Option<RetainedGeneration>,
    last_scroll: Option<ScrollWitness>,
    fixture: Option<(HWND, WindowIdentity)>,
    automation: IUIAutomation2,
    watch: foreground::Watch,
    _apartment: Apartment,
    _dpi: DpiContext,
    _thread_affine: std::marker::PhantomData<std::rc::Rc<()>>,
}

impl ProbeSession {
    pub fn new() -> Result<Self, String> {
        Self::new_scoped(None)
    }

    #[cfg(feature = "test-fixture-target")]
    pub(super) fn new_fixture(raw: u64) -> Result<Self, String> {
        let address = usize::try_from(raw).map_err(|_| "Invalid fixture window")?;
        let window = HWND(address as *mut core::ffi::c_void);
        let identity = Self::fixture_identity(window)?;
        Self::new_scoped(Some((window, identity)))
    }

    fn new_scoped(fixture: Option<(HWND, WindowIdentity)>) -> Result<Self, String> {
        let dpi = DpiContext::enter()?;
        let apartment = Apartment::initialize()?;
        let watch = foreground::Watch::start()?;
        let automation: IUIAutomation2 =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }
                .map_err(|_| "Cannot initialize UI Automation 2")?;
        // Fixture RPC budgets deliberately exceed the 500 ms supervisor
        // fault-test deadline, to exercise actual process containment.
        // Production uses the original shorter provider timeouts.
        let (connection_ms, transaction_ms) = if fixture.is_some() {
            (1_000, 1_000)
        } else {
            (200, 350)
        };
        unsafe {
            automation
                .SetConnectionTimeout(connection_ms)
                .map_err(|_| "Cannot configure UIA connection timeout")?;
            automation
                .SetTransactionTimeout(transaction_ms)
                .map_err(|_| "Cannot configure UIA transaction timeout")?;
            automation
                .SetAutoSetFocus(false)
                .map_err(|_| "Cannot disable automatic UIA focus")?;
        }
        Ok(Self {
            retained: None,
            last_scroll: None,
            fixture,
            automation,
            watch,
            _apartment: apartment,
            _dpi: dpi,
            _thread_affine: std::marker::PhantomData,
        })
    }

    fn fixture_identity(window: HWND) -> Result<WindowIdentity, String> {
        if window.0.is_null()
            || unsafe { IsWindow(window.0) } == 0
            || unsafe { IsWindowVisible(window.0) } == 0
            || unsafe { IsIconic(window.0) } != 0
        {
            return Err("Invalid fixture window".into());
        }
        let identity = WindowIdentity::capture(window)?;
        if identity.root != window.0 as usize {
            return Err("Invalid fixture window".into());
        }
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        Ok(identity)
    }

    fn guard(&self, window: HWND, started: Instant, revision: u64) -> Result<(), String> {
        if let Some((target, _)) = self.fixture {
            if started.elapsed() >= BUDGET {
                return Err("UIA scan exceeded its cooperative time budget.".into());
            }
            if target != window || unsafe { IsWindow(window.0) } == 0 {
                return Err("Fixture window identity changed".into());
            }
            return Ok(());
        }
        guard(window, started, &self.watch, revision, None)
    }

    fn check_fixture_scope(&self, window: HWND) -> Result<(), String> {
        if let Some((target, identity)) = self.fixture
            && (window != target || Self::fixture_identity(window)? != identity)
        {
            return Err("Fixture window identity changed".into());
        }
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.retained = None;
        self.last_scroll = None;
    }

    pub fn discover(
        &mut self,
        epoch: u64,
        generation: u64,
    ) -> Result<(DiscoverySnapshot, usize), String> {
        self.last_scroll = None;
        self.discover_mode(epoch, generation, false)
    }

    pub fn discover_scroll(
        &mut self,
        epoch: u64,
        generation: u64,
        request: Option<(u64, u64)>,
    ) -> Result<ScrollDiscovery, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        let budget = request.and_then(|(_, deadline)| {
            ScrollResumeBudget::from_deadline(unsafe { GetTickCount64() }, deadline)
        });
        let witness = self.last_scroll.take();
        let started = Instant::now();
        let (snapshot, _) = self.discover_mode(epoch, generation, true)?;
        let mut resume = None;
        if let Some((previous, _)) = request {
            let mut outcome = ScrollResumeOutcome::MissingWitness;
            if let Some((witness, fresh)) = witness.as_ref().zip(self.retained.as_ref()) {
                let support = witness.anchor;
                let revision = fresh.snapshot_window.revision;
                if snapshot.truncated()
                    || previous != support.generation
                    || support.worker_epoch != epoch
                    || support.window != snapshot.window()
                    || support.generation.checked_add(1) != Some(generation)
                    || witness.window_bounds != fresh.window_bounds
                    || witness.displays != fresh.displays
                {
                    outcome = ScrollResumeOutcome::ChangedScope;
                } else if let Some(budget) =
                    budget.filter(|budget| budget.has_room(unsafe { GetTickCount64() }, 2))
                {
                    let mut matched = fresh
                        .candidates
                        .values()
                        .filter(|candidate| candidate.runtime_id == witness.runtime_id);
                    outcome = ScrollResumeOutcome::AmbiguousIdentity;
                    if let (Some(candidate), None) = (matched.next(), matched.next()) {
                        let offered = ScrollResume {
                            previous_generation: support.generation,
                            target_id: candidate.candidate.target.id,
                        };
                        outcome = ScrollResumeOutcome::ChangedRoleOrBounds;
                        if support.accepts(&snapshot, offered)
                            && unsafe { candidate.element.CachedControlType() }.ok()
                                == Some(witness.native_role)
                        {
                            self.guard(fresh.window, started, revision)?;
                            outcome = self.confirm_scroll_resume(witness, candidate, budget)?;
                            if outcome == ScrollResumeOutcome::Offered {
                                resume = Some(offered);
                            }
                            self.guard(fresh.window, started, revision)?;
                            if WindowIdentity::capture(fresh.window)? != fresh.identity
                                || window_bounds(fresh.window)? != fresh.window_bounds
                                || super::display::displays() != fresh.displays
                            {
                                return Err("Native window or display identity changed".into());
                            }
                        }
                    }
                } else {
                    outcome = ScrollResumeOutcome::NoTime;
                }
            }
            #[cfg(feature = "test-fixture-target")]
            if std::env::var_os("CLICKLESS_SEMANTIC_TEST_INPUT").is_some() {
                crate::gui_error::log_event(&format!(
                    "semantic fixture: scroll continuation {outcome:?}"
                ));
            }
            #[cfg(not(feature = "test-fixture-target"))]
            let _ = outcome;
        }
        Ok(ScrollDiscovery { snapshot, resume })
    }

    fn confirm_scroll_resume(
        &self,
        witness: &ScrollWitness,
        candidate: &RetainedCandidate,
        budget: ScrollResumeBudget,
    ) -> Result<ScrollResumeOutcome, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        let tick = || unsafe { GetTickCount64() };
        if !budget.has_room(tick(), 2) {
            return Ok(ScrollResumeOutcome::NoTime);
        }
        Ok(with_scroll_resume_timeouts(&self.automation, || {
            if !budget.has_room(tick(), 2) {
                return ScrollResumeOutcome::NoTime;
            }
            // The old provider object must still answer for this exact
            // rectangle. A recycled RuntimeId is not enough.
            let old_live = unsafe { witness.element.CurrentBoundingRectangle() }
                .ok()
                .map(|rect| {
                    Rect::new(
                        i64::from(rect.left),
                        i64::from(rect.top),
                        i64::from(rect.right) - i64::from(rect.left),
                        i64::from(rect.bottom) - i64::from(rect.top),
                    )
                });
            if old_live != Some(witness.live_rect) {
                return ScrollResumeOutcome::OldBounds;
            }
            if !budget.has_room(tick(), 1) {
                return ScrollResumeOutcome::NoTime;
            }
            if !unsafe {
                self.automation
                    .CompareElements(&witness.element, &candidate.element)
            }
            .is_ok_and(|same| same.as_bool())
            {
                return ScrollResumeOutcome::ElementCompare;
            }
            ScrollResumeOutcome::Offered
        })?
        .map_or(ScrollResumeOutcome::DeadlineSetting, |outcome| {
            if budget.has_room(tick(), 0) {
                outcome
            } else {
                ScrollResumeOutcome::NoTime
            }
        }))
    }

    fn discover_mode(
        &mut self,
        epoch: u64,
        generation: u64,
        scroll_mode: bool,
    ) -> Result<(DiscoverySnapshot, usize), String> {
        self.cancel();
        let started = Instant::now();
        #[cfg(feature = "test-fixture-target")]
        let trace = (!scroll_mode
            && self.fixture.is_none()
            && std::env::var_os("CLICKLESS_SEMANTIC_TEST_INPUT").is_some())
        .then(|| Trace::open(true, generation, started))
        .flatten();
        #[cfg(feature = "test-fixture-target")]
        if let Some(trace) = &trace {
            trace.mark(Phase::Scope, &Counts::default());
        }
        let (window, revision) = if let Some((window, _)) = self.fixture {
            (window, 1)
        } else {
            let revision = self.watch.revision()?;
            (unsafe { GetForegroundWindow() }, revision)
        };
        if window.0.is_null() {
            return Err("No foreground window available.".into());
        }
        self.check_fixture_scope(window)?;
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        let identity = WindowIdentity::capture(window)?;
        let bounds = window_bounds(window)?;
        let occluders = occlusion::above(window.0)?;
        let displays = super::display::displays();
        let monitors: Vec<_> = displays.iter().map(|display| display.rect).collect();
        if monitors.is_empty() {
            return Err("No monitor geometry available.".into());
        }
        let automation = &self.automation;
        let cache = unsafe { automation.CreateCacheRequest() }
            .map_err(|_| "Cannot create UIA cache request")?;
        // Fetch direct children in batches. No subtree query, names,
        // values, or patterns. Live references remain local to this
        // apartment for strict hit testing.
        unsafe {
            cache
                .SetTreeScope(TreeScope_Element)
                .map_err(|_| "Cannot configure UIA cache scope")?;
            for property in CANDIDATE_PROPERTIES {
                cache
                    .AddProperty(property)
                    .map_err(|_| "Cannot configure UIA cached property")?;
            }
            if scroll_mode {
                cache
                    .AddProperty(UIA_IsScrollPatternAvailablePropertyId)
                    .map_err(|_| "Cannot configure scroll cache")?;
            }
        }
        let ordinary_root_cache = (!scroll_mode)
            .then(|| {
                let root = unsafe { automation.CreateCacheRequest() }
                    .map_err(|_| "Cannot create native root cache")?;
                unsafe {
                    root.SetTreeScope(TreeScope_Element)
                        .map_err(|_| "Cannot configure native root cache scope")?;
                    for property in ORDINARY_ROOT_PROBE {
                        root.AddProperty(property)
                            .map_err(|_| "Cannot configure native root metadata")?;
                    }
                }
                Ok::<_, &str>(root)
            })
            .transpose()?;
        let initial_cache = ordinary_root_cache.as_ref().unwrap_or(&cache);
        // Scroll roots might themselves be regions and still use the
        // unchanged full scroll request. Every child still has the full
        // candidate cache, as does any actionable ordinary root.
        // Some UIA providers fail the combined cache request, or resolve the
        // element but fail its cache build, while the foreground window is
        // still registering its provider. Retry the identical same-HWND
        // resolution within the existing cooperative budget; guard rejects
        // every stale or over-budget attempt, so no deadline or identity
        // assertion is weakened.
        #[cfg(feature = "test-fixture-target")]
        let mut root_lookup_us = 0_u128;
        #[cfg(feature = "test-fixture-target")]
        let mut cache_update_us = 0_u128;
        #[cfg(feature = "test-fixture-target")]
        let mut root_attempts = 0_u64;
        #[cfg(feature = "test-fixture-target")]
        if let Some(trace) = &trace {
            trace.mark(Phase::Root, &Counts::default());
        }
        let root = loop {
            #[cfg(feature = "test-fixture-target")]
            {
                root_attempts += 1;
            }
            self.guard(window, started, revision)?;
            #[cfg(feature = "test-fixture-target")]
            let root_started = Instant::now();
            match unsafe { automation.ElementFromHandleBuildCache(window, initial_cache) } {
                Ok(cached) => {
                    #[cfg(feature = "test-fixture-target")]
                    {
                        root_lookup_us += root_started.elapsed().as_micros();
                    }
                    break cached;
                }
                Err(_) => match unsafe { automation.ElementFromHandle(window) } {
                    Ok(element) => {
                        #[cfg(feature = "test-fixture-target")]
                        {
                            root_lookup_us += root_started.elapsed().as_micros();
                        }
                        self.guard(window, started, revision)?;
                        #[cfg(feature = "test-fixture-target")]
                        let cache_started = Instant::now();
                        let cache_result = unsafe { element.BuildUpdatedCache(initial_cache) };
                        #[cfg(feature = "test-fixture-target")]
                        {
                            cache_update_us += cache_started.elapsed().as_micros();
                        }
                        match cache_result {
                            Ok(cached) => break cached,
                            Err(_) => {
                                std::thread::sleep(Duration::from_millis(25));
                                continue;
                            }
                        }
                    }
                    Err(_) => {
                        #[cfg(feature = "test-fixture-target")]
                        {
                            root_lookup_us += root_started.elapsed().as_micros();
                        }
                        std::thread::sleep(Duration::from_millis(25));
                        continue;
                    }
                },
            }
        };
        let root = if ordinary_root_cache.is_some() {
            self.guard(window, started, revision)?;
            let role = unsafe { root.CachedControlType() }
                .map_err(|_| "Cannot determine native root control role")?;
            if ordinary_root_needs_candidate_cache(role) {
                let protection = password_status(&root);
                #[cfg(feature = "test-fixture-target")]
                let cache_started = Instant::now();
                let expanded = unsafe { root.BuildUpdatedCache(&cache) }
                    .map_err(|_| "Cannot cache actionable root evidence")?;
                #[cfg(feature = "test-fixture-target")]
                {
                    cache_update_us += cache_started.elapsed().as_micros();
                }
                self.guard(window, started, revision)?;
                if unsafe { expanded.CachedControlType() }.ok() != Some(role)
                    || password_status(&expanded) != protection
                {
                    return Err("Native root role or protection changed during discovery".into());
                }
                expanded
            } else {
                root
            }
        } else {
            root
        };
        unsafe {
            cache
                .SetTreeScope(TreeScope_Children)
                .map_err(|_| "Cannot configure UIA child cache scope")?;
        }
        // The default cache filter is the control view. Never enumerate
        // the root's siblings, and never ask for an entire subtree.
        #[cfg(feature = "test-fixture-target")]
        let traversal_started = Instant::now();
        let mut stack = vec![(root, 0, Vec::<u64>::new())];
        let mut visited = 0;
        let mut points = HashMap::new();
        let mut retained = HashMap::new();
        let mut found = 0;
        #[cfg(feature = "test-fixture-target")]
        let mut missing_id = 0_usize;
        let mut truncated = false;
        #[cfg(feature = "test-fixture-target")]
        let mut child_fetches = 0_usize;
        #[cfg(feature = "test-fixture-target")]
        let mut child_cache_us = 0_u128;
        #[cfg(feature = "test-fixture-target")]
        macro_rules! mark_discover {
            ($phase:ident) => {
                if let Some(trace) = &trace {
                    trace.mark(
                        Phase::$phase,
                        &Counts {
                            visited,
                            point_calls: 0,
                            point_us: 0,
                            child_calls: child_fetches,
                            child_us: child_cache_us,
                            root_us: root_lookup_us,
                            root_cache_us: cache_update_us,
                        },
                    );
                }
            };
        }
        #[cfg(feature = "test-fixture-target")]
        mark_discover!(Walk);
        while let Some((element, depth, ancestors)) = stack.pop() {
            self.guard(window, started, revision)?;
            if visited >= MAX_NODES || depth > MAX_DEPTH {
                return Err("UIA traversal limit reached; discarded scan.".into());
            }
            visited += 1;
            // Unknown status never authorizes text collection. Structural
            // containers must remain traversable; known protected fields and
            // unknown text-bearing leaves are geometry-only and not descended.
            let role = unsafe { element.CachedControlType() }
                .map_err(|_| "Cannot determine cached control role")?;
            let status = password_status(&element);
            let text_bearing = [
                UIA_EditControlTypeId,
                UIA_DocumentControlTypeId,
                UIA_ComboBoxControlTypeId,
            ]
            .contains(&role);
            let is_password = status.unwrap_or(text_bearing);
            if let Some((candidate, original_bounds)) = candidate(
                &element,
                bounds,
                &monitors,
                &occluders,
                visited as u64,
                is_password,
                if scroll_mode {
                    CandidateMode::Scroll
                } else if self.fixture.is_none() {
                    CandidateMode::Ordinary
                } else {
                    CandidateMode::Diagnostic
                },
            ) {
                if found >= MAX_TARGETS {
                    truncated = true;
                    break;
                }
                found += 1;
                let runtime_id = cached_runtime_id(&element);
                if runtime_id.is_none() {
                    truncated = true;
                    #[cfg(feature = "test-fixture-target")]
                    {
                        missing_id += 1;
                    }
                }
                if let Some(runtime_id) = runtime_id {
                    retained.insert(
                        candidate.target.id,
                        RetainedCandidate {
                            candidate,
                            element: element.clone(),
                            runtime_id,
                            deferred_bounds: (candidate.point_origin
                                == PointOrigin::NeedsProviderPoint)
                                .then_some(original_bounds),
                            protection: status,
                        },
                    );
                    points
                        .entry(candidate.point)
                        .or_insert_with(Vec::new)
                        .push((candidate, ancestors.clone()));
                }
            }
            self.guard(window, started, revision)?;
            if status == Some(true)
                || (status.is_none() && text_bearing)
                || role == UIA_ButtonControlTypeId
            {
                // UIA's Button control-view contract permits only passive
                // Image/Text children. They cannot supply another supported
                // target, so avoid a remote child-cache fetch per button.
                // Container roles (including tree items, tabs and menus)
                // must still be traversed; verification still hit-tests
                // passive descendants against the exact selected identity.
                continue;
            }
            // UIA does not offer a provider-side maximum child count.
            // Cap normal fanout before materializing local stack entries;
            // the existing supervisor deadline bounds blocked provider calls.
            #[cfg(feature = "test-fixture-target")]
            {
                child_fetches += 1;
                if trace.is_some() && sampled_call(child_fetches) {
                    mark_discover!(ChildCache);
                    self.guard(window, started, revision)?;
                }
            }
            #[cfg(feature = "test-fixture-target")]
            let child_started = trace.as_ref().map(|_| Instant::now());
            let parent = unsafe { element.BuildUpdatedCache(&cache) };
            #[cfg(feature = "test-fixture-target")]
            if let Some(child_started) = child_started {
                child_cache_us += child_started.elapsed().as_micros();
            }
            let parent = parent.map_err(|_| "UIA tree traversal failed")?;
            self.guard(window, started, revision)?;
            let children = match unsafe { parent.GetCachedChildren() } {
                Ok(children) => children,
                Err(error) if error == ::windows::core::Error::empty() => continue,
                Err(_) => return Err("UIA tree traversal failed".into()),
            };
            let count = usize::try_from(
                unsafe { children.Length() }.map_err(|_| "UIA tree traversal failed")?,
            )
            .map_err(|_| "UIA tree traversal failed")?;
            let remaining = MAX_NODES - visited - stack.len();
            let accepted = bounded_child_count(count, remaining, depth)?;
            truncated |= accepted < count;
            let mut path = ancestors;
            path.push(visited as u64);
            for index in (0..accepted).rev() {
                self.guard(window, started, revision)?;
                let child = unsafe { children.GetElement(index as i32) }
                    .map_err(|_| "UIA tree traversal failed")?;
                stack.push((child, depth + 1, path.clone()));
            }
        }
        #[cfg(feature = "test-fixture-target")]
        mark_discover!(Validate);
        self.guard(window, started, revision)?;
        if super::display::displays() != displays
            || WindowIdentity::capture(window)? != identity
            || window_bounds(window)? != bounds
            || occlusion::above(window.0)? != occluders
        {
            return Err("Window identity or display geometry changed; discarded scan.".into());
        }
        self.guard(window, started, revision)?;
        self.check_fixture_scope(window)?;
        // Different nested scroll regions can share a center; they have
        // separate native identities and are not pointer destinations.
        let mut candidates: Vec<_> = if scroll_mode {
            retained.values().map(|r| r.candidate).collect()
        } else {
            points
                .into_values()
                .filter_map(|group| clickless_core::hints::snapshot::resolve_point_conflict(&group))
                .collect()
        };
        candidates.sort_unstable_by_key(|c| c.target.id);
        let accepted: HashSet<_> = candidates.iter().map(|c| c.target.id).collect();
        retained.retain(|id, _| accepted.contains(id));
        let snapshot_window = SnapshotWindow {
            token: window.0 as usize as u64,
            process_id: identity.pid,
            process_creation: identity.creation,
            revision,
        };
        let snapshot = DiscoverySnapshot::new(
            epoch,
            generation,
            snapshot_window,
            CoordinateSpace::WindowsPhysicalPixels,
            displays
                .iter()
                .map(|d| Monitor {
                    bounds: d.rect,
                    scale_percent: d.scale_percent,
                })
                .collect(),
            candidates,
        )
        .map_err(|_| "Invalid native discovery snapshot")?
        .with_truncated(truncated);
        #[cfg(feature = "test-fixture-target")]
        if std::env::var_os("CLICKLESS_SEMANTIC_TEST_INPUT").is_some() {
            crate::gui_error::log_event(&format!(
                "semantic provider metrics: visited={visited} child_fetches={child_fetches} live_point_calls=0 skipped_missing_runtime_id={missing_id} root_lookup_us={root_lookup_us} cache_update_us={cache_update_us} root_attempts={root_attempts} traversal_us={} live_point_rpc_us=0 elapsed_us={}",
                traversal_started.elapsed().as_micros(),
                started.elapsed().as_micros()
            ));
        }
        #[cfg(feature = "test-fixture-target")]
        mark_discover!(Complete);
        self.retained = Some(RetainedGeneration {
            epoch,
            generation,
            window,
            identity,
            snapshot_window,
            window_bounds: bounds,
            displays,
            candidates: retained,
            scroll_mode,
            truncated,
            saved_labels: None,
            click_prepared: None,
            first_double_verified: false,
            resolved_point: None,
            search_witnesses: SearchWitnesses::default(),
            search_policy: None,
        });
        Ok((snapshot, visited))
    }

    fn take_label_generation(&mut self, epoch: u64, id: u64) -> Result<RetainedGeneration, String> {
        let generation = self
            .retained
            .take()
            .ok_or("No active discovery generation")?;
        if generation.scroll_mode
            || generation.click_prepared.is_some()
            || generation.resolved_point.is_some()
            || generation.saved_labels.is_some()
            || generation.epoch != epoch
            || generation.generation != id
            || self.fixture.is_some()
        {
            return Err("Provider unavailable".into());
        }
        Ok(generation)
    }

    fn resolve_saved_labels(
        &self,
        generation: &RetainedGeneration,
    ) -> Result<saved_labels::Resolution, String> {
        let started = Instant::now();
        let current = || {
            self.guard(
                generation.window,
                started,
                generation.snapshot_window.revision,
            )
        };
        let scope = || -> Result<(), String> {
            current()?;
            if WindowIdentity::capture(generation.window)? != generation.identity {
                return Err("Stale native selection".into());
            }
            Ok(())
        };
        integrity::check_window(generation.window.0).map_err(|error| error.to_string())?;
        scope()?;
        let result = if generation.truncated {
            saved_labels::Resolution::Rejected(AliasPreview::IncompleteDiscovery)
        } else {
            saved_labels::ActiveLabels::resolve(&self.automation, generation, &current)?
        };
        scope()?;
        Ok(result)
    }

    pub fn open_saved_labels(&mut self, epoch: u64, id: u64) -> Result<ResolvedLabels, String> {
        let mut generation = self.take_label_generation(epoch, id)?;
        match self.resolve_saved_labels(&generation)? {
            saved_labels::Resolution::Resolved {
                board,
                labels,
                rows,
            } if !labels.is_empty()
                && !rows
                    .iter()
                    .any(|row| row.status == AliasRouteStatus::Incomplete) =>
            {
                generation.saved_labels = Some(board);
                self.retained = Some(generation);
                Ok(labels)
            }
            _ => Err("Provider unavailable".into()),
        }
    }

    /// The dedicated preview permanently consumes its native generation.
    /// A query reply never retains an action or the resolved control IDs.
    pub fn preview_saved_labels(
        &mut self,
        epoch: u64,
        id: u64,
    ) -> Result<AliasPreviewReport, String> {
        let generation = self.take_label_generation(epoch, id)?;
        match self.resolve_saved_labels(&generation)? {
            saved_labels::Resolution::Rejected(reason) => {
                Ok(AliasPreviewReport::summary_only(reason))
            }
            saved_labels::Resolution::Resolved { rows, .. } => AliasPreviewReport::from_rows(rows)
                .ok_or_else(|| "Invalid saved label preview".into()),
        }
    }

    /// Explicit query only: names stay inside the authenticated worker.
    /// Default discovery still reads no names. Unknown protection is denied
    /// before calling CurrentName, and text-bearing roles are excluded.
    pub fn search(
        &mut self,
        epoch: u64,
        generation_id: u64,
        query: &str,
    ) -> Result<SearchAnswer, String> {
        use clickless_core::hints::search::{MAX_QUERY_BYTES, rank_or_offer};

        if query.trim().is_empty() || query.len() > MAX_QUERY_BYTES {
            return Err("Invalid semantic search".into());
        }
        let generation = self
            .retained
            .as_mut()
            .ok_or("No active discovery generation")?;
        // Invalidate any previous results before starting a new query, even
        // when collection stops early or produces only a text-only suggestion.
        generation.search_witnesses = SearchWitnesses::default();
        generation.search_policy = None;
        if generation.scroll_mode
            || generation.click_prepared.is_some()
            || generation.resolved_point.is_some()
            || generation.saved_labels.is_some()
            || generation.epoch != epoch
            || generation.generation != generation_id
        {
            return Err("Stale native selection".into());
        }
        let generation = self
            .retained
            .as_ref()
            .ok_or("No active discovery generation")?;
        let started = Instant::now();
        let window = generation.window;
        let revision = generation.snapshot_window.revision;
        self.check_fixture_scope(window)?;
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        self.guard(window, started, revision)?;
        if WindowIdentity::capture(window)? != generation.identity {
            return Err("Native window or display identity changed".into());
        }
        // The first name (including an eventual typo witness) is forbidden
        // until this independent worker has accepted the live app policy.
        let policy = search_policy::authorize(generation.identity)?;
        self.guard(window, started, revision)?;
        // Fresh single-element batch for non-sensitive eligibility only.
        // Names and values are never cached, including on default discovery.
        let cache = unsafe { self.automation.CreateCacheRequest() }
            .map_err(|_| "Cannot create UIA cache request")?;
        unsafe {
            cache
                .SetTreeScope(TreeScope_Element)
                .map_err(|_| "Cannot configure UIA cache scope")?;
            for property in [
                UIA_RuntimeIdPropertyId,
                UIA_ControlTypePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsOffscreenPropertyId,
            ] {
                cache
                    .AddProperty(property)
                    .map_err(|_| "Cannot configure UIA cached property")?;
            }
            if policy.needs_identity() {
                cache
                    .AddProperty(UIA_ProcessIdPropertyId)
                    .map_err(|_| "Cannot configure UIA cached property")?;
            }
        }
        let current = || self.guard(window, started, revision);
        let mut names = Vec::new();
        #[cfg(feature = "test-fixture-target")]
        let (mut metadata_batches, mut metadata_fallbacks, mut protection_checks, mut name_reads) =
            (0, 0, 0, 0);
        for retained in generation.candidates.values() {
            current()?;
            let c = retained.candidate;
            if !clickless_core::hints::alias_book::can_label(&c) {
                continue;
            }
            let element = &retained.element;
            #[cfg(feature = "test-fixture-target")]
            {
                metadata_batches += 1;
            }
            let cached = unsafe { element.BuildUpdatedCache(&cache) }.ok();
            let cached_flag = |fresh: &IUIAutomationElement, property| {
                let value = unsafe { fresh.GetCachedPropertyValueEx(property, true) }.ok()?;
                if value.vt() != VT_BOOL {
                    return None;
                }
                bool::try_from(&value).ok()
            };
            let evidence = cached.as_ref().and_then(|fresh| {
                cached_search_eligibility([
                    cached_runtime_id(fresh).map(|id| id == retained.runtime_id),
                    cached_flag(fresh, UIA_IsEnabledPropertyId),
                    cached_flag(fresh, UIA_IsOffscreenPropertyId).map(|v| !v),
                    unsafe { fresh.CachedControlType() }
                        .ok()
                        .map(|role| semantic_role(role) == Some(c.role)),
                ])
            });
            let eligible = if let Some(eligible) = evidence {
                eligible // Contradictory evidence is final, even when another field is missing.
            } else {
                // Some providers cannot construct a fresh cache for an
                // existing element. Keep the old current-metadata checks,
                // never rely on stale discovery values or read Name earlier.
                #[cfg(feature = "test-fixture-target")]
                {
                    metadata_fallbacks += 1;
                }
                current()?;
                live_runtime_id(element).as_ref() == Some(&retained.runtime_id)
                    && unsafe { element.CurrentIsEnabled() }.is_ok_and(|v| v.as_bool())
                    && unsafe { element.CurrentIsOffscreen() }.is_ok_and(|v| !v.as_bool())
                    && unsafe { element.CurrentControlType() }
                        .ok()
                        .and_then(semantic_role)
                        == Some(c.role)
            };
            if !eligible {
                continue;
            }
            // With exclusions configured, an embedded foreign provider
            // cannot inherit the foreground process' authorization.
            if policy.needs_identity() {
                // Reuse the same freshly read cache rather than add an
                // eager provider RPC per element. Never retry a contradictory
                // cached PID as though it were just missing.
                let process_id = cached
                    .as_ref()
                    .and_then(|fresh| unsafe { fresh.CachedProcessId() }.ok())
                    .or_else(|| unsafe { element.CurrentProcessId() }.ok());
                if process_id.and_then(|pid| u32::try_from(pid).ok())
                    != Some(generation.identity.pid)
                {
                    continue;
                }
            }
            if let Some(name) = with_unprotected_search_name(
                current,
                || {
                    #[cfg(feature = "test-fixture-target")]
                    {
                        protection_checks += 1;
                    }
                    live_password_status(element)
                },
                || {
                    #[cfg(feature = "test-fixture-target")]
                    {
                        name_reads += 1;
                    }
                    live_search_name(element)
                },
            )? {
                names.push((c, name));
            }
        }
        self.guard(window, started, revision)?;
        self.check_fixture_scope(window)?;
        if WindowIdentity::capture(window)? != generation.identity
            || window_bounds(window)? != generation.window_bounds
            || super::display::displays() != generation.displays
        {
            return Err("Native window or display identity changed".into());
        }
        // Refuse to present results when an edit was observed in flight.
        // A concurrent edit is not a transaction with provider reads.
        if search_policy::load()? != policy {
            return Err(POLICY_UNAVAILABLE.into());
        }
        self.guard(window, started, revision)?;
        #[cfg(feature = "test-fixture-target")]
        if std::env::var_os("CLICKLESS_SEMANTIC_TEST_INPUT").is_some() {
            crate::gui_error::log_event(&format!(
                "semantic search provider metrics: metadata_batches={metadata_batches} metadata_fallbacks={metadata_fallbacks} protection_checks={protection_checks} name_reads={name_reads} elapsed_us={}",
                started.elapsed().as_micros(),
            ));
        }
        let entries: Vec<_> = names.iter().map(|(c, text)| (*c, text.as_str())).collect();
        // Optional correction must not use the tail of the supervisor's
        // existing 500 ms contract when native name collection ran slow.
        let permit_offer = !generation.truncated && started.elapsed() < Duration::from_millis(350);
        let answer =
            rank_or_offer(&entries, query, permit_offer).map_err(|_| "Invalid semantic search")?;
        if let SearchAnswer::Matches(ids) = &answer {
            let matched: HashSet<_> = ids.iter().copied().collect();
            let generation = self
                .retained
                .as_mut()
                .ok_or("No active discovery generation")?;
            generation.search_policy = Some(policy);
            let witnesses = &mut generation.search_witnesses;
            for (candidate, name) in names {
                if matched.contains(&candidate.target.id) {
                    witnesses.record(candidate.target.id, &name);
                }
            }
        }
        Ok(answer)
    }

    /// One deliberate native scroll. A scroll token cannot authorize a
    /// click or move, and is consumed even when the provider rejects it.
    /// Once the provider RPC begins, cancellation cannot prove no effect.
    pub fn scroll(
        &mut self,
        token: SelectionToken,
        direction: ScrollDirection,
        deadline: u64,
    ) -> Result<ScrollReceipt, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        self.last_scroll = None;
        if self.fixture.is_some() {
            return Err("Read-only fixture scope cannot scroll".into());
        }
        let check_deadline = || {
            let now = unsafe { GetTickCount64() };
            if deadline <= now || deadline - now > 500 {
                Err("Semantic scroll deadline expired".to_string())
            } else {
                Ok(())
            }
        };
        let generation = self
            .retained
            .take()
            .ok_or("No active discovery generation")?;
        check_deadline()?;
        if !generation.scroll_mode
            || token.worker_epoch != generation.epoch
            || token.generation != generation.generation
            || token.window != generation.snapshot_window
        {
            return Err("Stale native scroll selection".into());
        }
        let retained = generation
            .candidates
            .get(&token.candidate.target.id)
            .ok_or("Unknown native candidate")?;
        if retained.candidate != token.candidate
            || token.candidate.role != SemanticRole::Other
            || token.candidate.point_origin != PointOrigin::InferredCenter
        {
            return Err("Invalid native scroll candidate".into());
        }
        let started = Instant::now();
        let window = generation.window;
        let revision = generation.snapshot_window.revision;
        self.check_fixture_scope(window)?;
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        self.guard(window, started, revision)?;
        let element = &retained.element;
        let role =
            unsafe { element.CurrentControlType() }.map_err(|_| "Native role unavailable")?;
        if [UIA_EditControlTypeId, UIA_ComboBoxControlTypeId].contains(&role)
            || unsafe { element.CachedControlType() }.ok() != Some(role)
            || !unsafe { element.CurrentIsEnabled() }.is_ok_and(|v| v.as_bool())
            || !unsafe { element.CurrentIsOffscreen() }.is_ok_and(|v| !v.as_bool())
            || live_runtime_id(element).as_ref() != Some(&retained.runtime_id)
        {
            return Err("Native scroll element changed".into());
        }
        let protected =
            unsafe { element.GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true) }.ok();
        if protected.is_some_and(|v| v.vt() == VT_BOOL && bool::try_from(&v).ok() == Some(true)) {
            return Err("Protected scroll region".into());
        }
        let live = unsafe { element.CurrentBoundingRectangle() }
            .map_err(|_| "Native bounds unavailable")?;
        let bounds = Rect::new(
            i64::from(live.left),
            i64::from(live.top),
            i64::from(live.right) - i64::from(live.left),
            i64::from(live.bottom) - i64::from(live.top),
        );
        let (x, y) = token.candidate.point;
        let monitors: Vec<_> = generation.displays.iter().map(|d| d.rect).collect();
        if visible_bounds(bounds, generation.window_bounds, &monitors, (x, y))
            != Some(token.candidate.target.bounds)
            || occlusion::above(window.0)?.iter().any(|r| r.contains(x, y))
        {
            return Err("Native scroll region geometry changed".into());
        }
        let point = POINT {
            x: i32::try_from(x).map_err(|_| "Invalid native point")?,
            y: i32::try_from(y).map_err(|_| "Invalid native point")?,
        };
        let hit_window = unsafe {
            WindowFromPoint(windows_sys::Win32::Foundation::POINT {
                x: point.x,
                y: point.y,
            })
        };
        if hit_window.is_null()
            || unsafe { GetAncestor(hit_window, GA_ROOT) } as usize != generation.identity.root
        {
            return Err("Native scroll point belongs to another top-level window".into());
        }
        let mut hit = unsafe { self.automation.ElementFromPoint(point) }
            .map_err(|_| "Native scroll hit test failed")?;
        let walker =
            unsafe { self.automation.RawViewWalker() }.map_err(|_| "Raw UIA view unavailable")?;
        let mut matched = false;
        for _ in 0..=16 {
            check_deadline()?;
            self.guard(window, started, revision)?;
            if unsafe { self.automation.CompareElements(element, &hit) }
                .map_err(|_| "Native identity comparison failed")?
                .as_bool()
            {
                matched = true;
                break;
            }
            let Some(parent) = optional_element(unsafe { walker.GetParentElement(&hit) })? else {
                break;
            };
            hit = parent;
        }
        if !matched {
            return Err("Native scroll hit outside region".into());
        }
        let pattern: IUIAutomationScrollPattern =
            unsafe { element.GetCurrentPatternAs(UIA_ScrollPatternId) }
                .map_err(|_| "Native scroll pattern unavailable")?;
        let (scrollable, percent) = unsafe {
            if direction.horizontal() {
                (
                    pattern.CurrentHorizontallyScrollable(),
                    pattern.CurrentHorizontalScrollPercent(),
                )
            } else {
                (
                    pattern.CurrentVerticallyScrollable(),
                    pattern.CurrentVerticalScrollPercent(),
                )
            }
        };
        let percent = percent.map_err(|_| "Scroll position unavailable")?;
        let blocked = direction.availability(
            scrollable.map_err(|_| "Scroll axis unavailable")?.as_bool(),
            percent,
        )?;
        let destination = if blocked.is_some() {
            None
        } else if direction.half_page() {
            check_deadline()?;
            let viewport = unsafe { pattern.CurrentVerticalViewSize() }
                .map_err(|_| "Native vertical viewport unavailable")?;
            Some(
                direction
                    .half_page_destination(percent, viewport)
                    .ok_or("Native vertical viewport or step invalid")?,
            )
        } else {
            direction.endpoint()
        };
        if WindowIdentity::capture(window)? != generation.identity
            || window_bounds(window)? != generation.window_bounds
            || super::display::displays() != generation.displays
        {
            return Err("Native window or display identity changed".into());
        }
        self.guard(window, started, revision)?;
        self.check_fixture_scope(window)?;
        check_deadline()?;
        for vk in [0x01, 0x02, 0x04, 0x05, 0x06, 0x10, 0x11, 0x12, 0x5b, 0x5c] {
            if unsafe { GetAsyncKeyState(vk) } < 0 {
                return Err("Held button or modifier prevents semantic scroll".into());
            }
        }
        // Same fresh checks as an action, but this explicit receipt is
        // minted before either mutating provider method can run.
        if blocked.is_some() {
            return Ok(ScrollReceipt { token, blocked });
        }
        if let Some(percent) = destination {
            // UIA_ScrollPatternNoScroll is -1.0; preserve the other axis
            // even if it becomes scrollable between validation and action.
            unsafe { pattern.SetScrollPercent(-1.0, percent) }
                .map_err(|_| "Native scroll delivery uncertain")?;
        } else {
            let amount = match (direction.page(), direction.increasing()) {
                (true, true) => ScrollAmount_LargeIncrement,
                (true, false) => ScrollAmount_LargeDecrement,
                (false, true) => ScrollAmount_SmallIncrement,
                (false, false) => ScrollAmount_SmallDecrement,
            };
            let (horizontal, vertical) = if direction.horizontal() {
                (amount, ScrollAmount_NoAmount)
            } else {
                (ScrollAmount_NoAmount, amount)
            };
            unsafe { pattern.Scroll(horizontal, vertical) }
                .map_err(|_| "Native scroll delivery uncertain")?;
        }
        self.last_scroll = Some(ScrollWitness {
            anchor: ScrollResumeAnchor::from_token(token),
            element: element.clone(),
            runtime_id: retained.runtime_id.clone(),
            native_role: role,
            live_rect: bounds,
            window_bounds: generation.window_bounds,
            displays: generation.displays,
        });
        Ok(ScrollReceipt {
            token,
            blocked: None,
        })
    }

    /// Resolve the single chosen badge without moving, clicking or focusing.
    /// The retained row is upgraded once. Other tokens cannot acquire that
    /// authority, and the normal independent Verify/Focus checks still run.
    pub fn resolve_point(&mut self, original: SelectionToken) -> Result<SelectionToken, String> {
        let mut generation = self
            .retained
            .take()
            .ok_or("No active discovery generation")?;
        let window = generation.window;
        self.check_fixture_scope(window)?;
        if self.fixture.is_some()
            || generation.scroll_mode
            || generation.click_prepared.is_some()
            || generation.resolved_point.is_some()
            || original.worker_epoch != generation.epoch
            || original.generation != generation.generation
            || original.window != generation.snapshot_window
            || original.candidate.point_origin != PointOrigin::NeedsProviderPoint
        {
            return Err("Invalid native point resolution".into());
        }
        let retained = generation
            .candidates
            .get_mut(&original.candidate.target.id)
            .ok_or("Unknown native candidate")?;
        if retained.candidate != original.candidate {
            return Err("Candidate evidence changed".into());
        }
        let started = Instant::now();
        let revision = original.window.revision;
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        self.guard(window, started, revision)?;
        let bounds = retained
            .deferred_bounds
            .ok_or("Original native bounds unavailable")?;
        if WindowIdentity::capture(window)? != generation.identity
            || window_bounds(window)? != generation.window_bounds
            || super::display::displays() != generation.displays
            || current_element_bounds(&retained.element)? != bounds
            || live_runtime_id(&retained.element).as_ref() != Some(&retained.runtime_id)
        {
            return Err("Native point target changed before resolution".into());
        }
        self.guard(window, started, revision)?;
        // This is the only fallback call; do not scan or pick a different row.
        let point = live_clickable_point(&retained.element).ok_or("No actionable native point")?;
        let resolved = original
            .provider_resolution(point)
            .ok_or("Native point left the visible badge segment")?;
        let monitors: Vec<_> = generation
            .displays
            .iter()
            .map(|display| display.rect)
            .collect();
        if reported_point_bounds(
            bounds,
            generation.window_bounds,
            &monitors,
            &occlusion::above(window.0)?,
            point,
        ) != Some(original.candidate.target.bounds)
        {
            return Err("Native point is no longer visible".into());
        }
        self.guard(window, started, revision)?;
        retained.candidate = resolved.candidate;
        generation.resolved_point = Some(resolved);
        self.retained = Some(generation);
        Ok(resolved)
    }

    /// Consumes the generation on any verification attempt. Returns
    /// evidence only, not dispatch authority. The supervisor must also
    /// enforce a cumulative request deadline and daemon-side scope.
    pub fn verify(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
    ) -> Result<SelectionToken, String> {
        self.verify_mode(token, source, VerifyMode::ReadOnly)
    }

    /// First click check retains the generation only on success. The
    /// second check is the normal one-shot verify, after pointer movement.
    pub fn prepare_click(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
    ) -> Result<SelectionToken, String> {
        self.verify_mode(token, source, VerifyMode::PrepareClick)
    }

    /// One post-hover read before the first member of a double click.
    /// Only a later normal Verify of this same token can consume it.
    pub fn verify_first_double(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
    ) -> Result<SelectionToken, String> {
        self.verify_mode(token, source, VerifyMode::FirstDouble)
    }

    /// One UIA focus action on the exact visible, live target. Never type
    /// for the user, click, retry, or substitute a neighboring control.
    pub fn focus(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        deadline: u64,
    ) -> Result<SelectionToken, String> {
        self.verify_mode(token, source, VerifyMode::Focus(deadline))
    }

    fn check_focus_completion(
        &self,
        window: HWND,
        started: Instant,
        revision: u64,
        identity: WindowIdentity,
        selected_hit: HWND,
    ) -> Result<(), String> {
        if started.elapsed() >= BUDGET {
            return Err("UIA scan exceeded its cooperative time budget.".into());
        }
        // Keep the raw HWND check even with a classified event interval.
        let actual = || unsafe { GetForegroundWindow() }.0 as usize;
        let target = window.0 as usize;
        let phase = Some(focus_scope::Phase::AfterReadback);
        focus_scope::check_window(target, actual(), phase)?;
        let latest = self.watch.revision()?;
        if latest != revision {
            let owner = foreground_journal::Owner {
                thread: identity.thread,
                pid: identity.pid,
            };
            let evidence = self.watch.focus_event_history(
                target,
                owner,
                revision,
                latest,
                (!selected_hit.0.is_null()).then_some(selected_hit.0 as usize),
            )?;
            #[cfg(feature = "test-fixture-target")]
            crate::gui_error::log_event(&format!(
                "semantic focus completion: {}",
                evidence.label()
            ));
            if !evidence.preserved() {
                if evidence == foreground_journal::Continuity::DifferentWindowHit
                    && foreground::owned_focus_hit(window.0, selected_hit.0, owner)
                    && self.watch.terminal_focus_history(
                        target,
                        selected_hit.0 as usize,
                        owner,
                        revision,
                        latest,
                        true,
                    )?
                {
                    focus_scope::check_window(target, actual(), phase)?;
                    if self.watch.revision()? == latest {
                        // Still a rejected scope, not a successful token.
                        // The exact focus already happened; retire only.
                        return Err(FOCUS_TERMINAL_DELIVERED.into());
                    }
                }
                return Err(focus_scope::AFTER_REVISION.into());
            }
        }
        focus_scope::check_window(target, actual(), phase)?;
        if self.watch.revision()? != latest {
            return Err(focus_scope::AFTER_REVISION.into());
        }
        Ok(())
    }

    fn verify_mode(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        mode: VerifyMode,
    ) -> Result<SelectionToken, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        let check_focus_deadline = || {
            if let VerifyMode::Focus(deadline) = mode
                && !action_tick_is_current(unsafe { GetTickCount64() }, deadline)
            {
                return Err("Semantic focus deadline expired");
            }
            Ok(())
        };
        let mut generation = self
            .retained
            .take()
            .ok_or("No active discovery generation")?;
        check_focus_deadline()?;
        if let VerifyMode::Focus(_) = mode {
            if self.fixture.is_some() {
                return Err("Read-only fixture scope cannot focus".into());
            }
            if token.candidate.point_origin != PointOrigin::ProviderPoint {
                return Err("Native focus requires a provider point".into());
            }
        }
        if token.candidate.point_origin == PointOrigin::NeedsProviderPoint
            || generation
                .resolved_point
                .is_some_and(|resolved| resolved != token)
            || generation.scroll_mode
            || (mode != VerifyMode::ReadOnly && generation.saved_labels.is_some())
            || (mode == VerifyMode::FirstDouble
                && (generation.first_double_verified
                    || generation.click_prepared != Some((token, source))
                    || token.candidate.point_origin != PointOrigin::ProviderPoint))
            || generation.click_prepared.is_some_and(|prepared| {
                !matches!(mode, VerifyMode::ReadOnly | VerifyMode::FirstDouble)
                    || (token, source) != prepared
            })
            || token.worker_epoch != generation.epoch
            || token.generation != generation.generation
            || token.window != generation.snapshot_window
        {
            return Err("Stale native selection".into());
        }
        let retained = generation
            .candidates
            .get(&token.candidate.target.id)
            .ok_or("Unknown native candidate")?;
        if retained.candidate != token.candidate {
            return Err("Candidate evidence changed".into());
        }
        let id = token.candidate.target.id;
        let from_search = source == SelectionSource::Search;
        if from_search
            && (generation.saved_labels.is_some()
                || !clickless_core::hints::alias_book::can_label(&retained.candidate)
                || !generation.search_witnesses.includes(id))
        {
            return Err(NAME_CHANGED.into());
        }
        let started = Instant::now();
        let window = generation.window;
        self.check_fixture_scope(window)?;
        integrity::check_window(window.0).map_err(|error| error.to_string())?;
        let revision = token.window.revision;
        let check_scope = || {
            if let VerifyMode::Focus(_) = mode {
                guard(
                    window,
                    started,
                    &self.watch,
                    revision,
                    Some(focus_scope::Phase::BeforeDispatch),
                )
            } else {
                self.guard(window, started, revision)
            }
        };
        check_scope()?;
        if WindowIdentity::capture(window)? != generation.identity
            || window_bounds(window)? != generation.window_bounds
            || super::display::displays() != generation.displays
        {
            return Err("Native window or display identity changed".into());
        }
        if let Some(board) = &generation.saved_labels {
            board.verify(&self.automation, &generation, retained, &check_scope)?;
        }
        let element = &retained.element;
        if let VerifyMode::Focus(_) = mode
            && !unsafe { element.CurrentIsKeyboardFocusable() }.is_ok_and(|v| v.as_bool())
        {
            return Err("Selected control is not keyboard focusable".into());
        }
        let (x, y) = token.candidate.point;
        let point = POINT {
            x: i32::try_from(x).map_err(|_| "Invalid native point")?,
            y: i32::try_from(y).map_err(|_| "Invalid native point")?,
        };
        let monitors: Vec<_> = generation.displays.iter().map(|d| d.rect).collect();
        unsafe {
            if !element
                .CurrentIsEnabled()
                .map_err(|_| "Native state unavailable")?
                .as_bool()
                || element
                    .CurrentIsOffscreen()
                    .map_err(|_| "Native state unavailable")?
                    .as_bool()
                || semantic_role(
                    element
                        .CurrentControlType()
                        .map_err(|_| "Native role unavailable")?,
                ) != Some(token.candidate.role)
            {
                return Err("Native element changed".into());
            }
        }
        // Recheck type and identity before reading one result name, then
        // perform the final geometry/point/hit checks. Click repeats it
        // after hover. Default labels and aliases stay name-free here.
        if from_search {
            let policy = search_policy::authorize(generation.identity)?;
            if generation.search_policy.as_ref() != Some(&policy) {
                return Err(POLICY_UNAVAILABLE.into());
            }
            check_scope()?;
            if policy.needs_identity()
                && !unsafe { element.CurrentProcessId() }
                    .is_ok_and(|pid| u32::try_from(pid).ok() == Some(generation.identity.pid))
            {
                return Err(NAME_CHANGED.into());
            }
            if live_runtime_id(element).as_ref() != Some(&retained.runtime_id) {
                return Err(NAME_CHANGED.into());
            }
            check_focus_deadline()?;
            let live_name = with_unprotected_search_name(
                check_scope,
                || live_password_status(element),
                || live_search_name(element),
            )?;
            check_scope()?;
            if search_policy::load()? != policy {
                return Err(POLICY_UNAVAILABLE.into());
            }
            if !generation
                .search_witnesses
                .matches(id, live_name.as_deref())
            {
                return Err(NAME_CHANGED.into());
            }
        }
        let live = current_element_bounds(element)?;
        if let Some(original) = retained.deferred_bounds
            && (live != original || live_password_status(element) != retained.protection)
        {
            return Err("Native point target changed after resolution".into());
        }
        if visible_bounds(live, generation.window_bounds, &monitors, (x, y))
            != Some(token.candidate.target.bounds)
            || live_runtime_id(element).as_ref() != Some(&retained.runtime_id)
            || occlusion::above(window.0)?.iter().any(|r| r.contains(x, y))
        {
            return Err("Native element geometry, identity or visibility changed".into());
        }
        if token.candidate.point_origin == PointOrigin::ProviderPoint {
            // A live hit at the old point is not sufficient if the provider's
            // actionable point has changed since discovery. Do not substitute
            // a newly reported point: it was not the selected evidence.
            let current = if retained.deferred_bounds.is_some() {
                live_clickable_point(element)
            } else {
                unsafe { element.GetCurrentPropertyValueEx(UIA_ClickablePointPropertyId, true) }
                    .ok()
                    .and_then(|value| decode_point(&value))
                    .or_else(|| live_clickable_point(element))
            };
            if current != Some((x, y)) {
                return Err("Native clickable point changed".into());
            }
        }
        // Native HWND hit test also works for virtual DOM descendants whose
        // UIA CurrentNativeWindowHandle is zero.
        let hit_window = unsafe {
            WindowFromPoint(windows_sys::Win32::Foundation::POINT {
                x: point.x,
                y: point.y,
            })
        };
        if hit_window.is_null()
            || unsafe { GetAncestor(hit_window, GA_ROOT) } as usize != generation.identity.root
        {
            return Err("Native point belongs to another top-level window".into());
        }
        let mut hit = unsafe { self.automation.ElementFromPoint(point) }
            .map_err(|_| "Native point hit test failed")?;
        let walker =
            unsafe { self.automation.RawViewWalker() }.map_err(|_| "Raw UIA view unavailable")?;
        for hop in 0..=8 {
            check_focus_deadline()?;
            check_scope()?;
            if unsafe { self.automation.CompareElements(element, &hit) }
                .map_err(|_| "Native identity comparison failed")?
                .as_bool()
            {
                check_scope()?;
                self.check_fixture_scope(window)?;
                if generation.saved_labels.is_some()
                    && !unsafe { element.GetCurrentPropertyValueEx(UIA_IsPasswordPropertyId, true) }
                        .is_ok_and(|value| {
                            value.vt() == VT_BOOL && bool::try_from(&value).ok() == Some(false)
                        })
                {
                    return Err("Stale native selection".into());
                }
                check_scope()?;
                match mode {
                    VerifyMode::ReadOnly => {}
                    VerifyMode::FirstDouble => {
                        generation.first_double_verified = true;
                        self.retained = Some(generation);
                    }
                    VerifyMode::PrepareClick => {
                        generation.click_prepared = Some((token, source));
                        self.retained = Some(generation);
                    }
                    VerifyMode::Focus(_) => {
                        check_focus_deadline()?;
                        if [1, 2, 4, 5, 6, 0x10, 0x11, 0x12, 0x5b, 0x5c]
                            .iter()
                            .any(|&vk| unsafe { GetAsyncKeyState(vk) } < 0)
                        {
                            return Err("Held button or modifier prevents semantic focus".into());
                        }
                        check_scope()?;
                        check_focus_deadline()?;
                        // An in-flight UIA call cannot be recalled. No
                        // retries, and an unmatched receipt fails closed.
                        unsafe { element.SetFocus() }
                            .map_err(|_| "Native focus delivery uncertain")?;
                        let focused = unsafe { self.automation.GetFocusedElement() }
                            .map_err(|_| "Native focus readback unavailable")?;
                        if !unsafe { self.automation.CompareElements(element, &focused) }
                            .is_ok_and(|v| v.as_bool())
                            || live_runtime_id(&focused).as_ref() != Some(&retained.runtime_id)
                        {
                            return Err("Native focus did not resolve to selected control".into());
                        }
                        check_focus_deadline()?;
                        if WindowIdentity::capture(window)? != generation.identity
                            || window_bounds(window)? != generation.window_bounds
                            || super::display::displays() != generation.displays
                        {
                            return Err("Native window or display identity changed".into());
                        }
                        let completion = self.check_focus_completion(
                            window,
                            started,
                            revision,
                            generation.identity,
                            HWND(hit_window),
                        );
                        check_focus_deadline()?;
                        completion?;
                    }
                }
                return Ok(token);
            }
            let role =
                unsafe { hit.CurrentControlType() }.map_err(|_| "Native hit role unavailable")?;
            if hop == 8
                || ![
                    UIA_TextControlTypeId,
                    UIA_ImageControlTypeId,
                    UIA_GroupControlTypeId,
                ]
                .contains(&role)
            {
                break;
            }
            hit = optional_element(unsafe { walker.GetParentElement(&hit) })?
                .ok_or("Native hit has no parent")?;
        }
        Err("Native point does not resolve to selected control".into())
    }
}

/// Existing diagnostic stays read-only and aggregate-only.
pub fn inspect() -> Result<ProbeStats, String> {
    verify_startup_dpi()?;
    let mut session = ProbeSession::new()?;
    let (snapshot, visited) = session.discover(1, 1)?;
    Ok(ProbeStats {
        visited,
        candidates: snapshot.candidates().len(),
    })
}

#[cfg(test)]
mod walker_boundary_tests {
    #[test]
    fn ordinary_window_root_fetches_only_role_and_protection_but_actions_keep_full_evidence() {
        use ::windows::Win32::UI::Accessibility::{UIA_PaneControlTypeId, UIA_WindowControlTypeId};
        assert_eq!(
            ORDINARY_ROOT_PROBE,
            [UIA_ControlTypePropertyId, UIA_IsPasswordPropertyId]
        );
        for class in [
            UIA_WindowControlTypeId,
            UIA_PaneControlTypeId,
            UIA_GroupControlTypeId,
        ] {
            assert!(!ordinary_root_needs_candidate_cache(class));
        }
        for class in [
            UIA_ButtonControlTypeId,
            UIA_EditControlTypeId,
            UIA_DocumentControlTypeId,
        ] {
            assert!(ordinary_root_needs_candidate_cache(class));
        }
        for property in ORDINARY_ROOT_PROBE.into_iter().chain([
            UIA_BoundingRectanglePropertyId,
            UIA_ClickablePointPropertyId,
            UIA_RuntimeIdPropertyId,
        ]) {
            assert!(CANDIDATE_PROPERTIES.contains(&property));
        }
    }

    use super::*;

    #[test]
    fn normal_fanout_truncates_but_pathological_fanout_fails() {
        assert_eq!(bounded_child_count(729, 100, 1).unwrap(), 100);
        assert_eq!(bounded_child_count(729, 729, 1).unwrap(), 729);
        assert_eq!(bounded_child_count(1, 0, 1).unwrap(), 0);
        assert_eq!(bounded_child_count(1, 1, MAX_DEPTH).unwrap(), 0);
        assert!(bounded_child_count(MAX_PROVIDER_CHILDREN + 1, 1, 1).is_err());
    }

    #[test]
    fn null_interface_ends_branch_but_real_hresult_fails_closed() {
        use ::windows::core::{Error, HRESULT};

        assert!(optional_element(Err(Error::empty())).unwrap().is_none());
        assert!(optional_element(Err(Error::from_hresult(HRESULT(-2147467261)))).is_err());
        assert!(optional_element(Err(Error::from_hresult(HRESULT(-2147467259)))).is_err());
    }
}

#[cfg(test)]
mod private_search_name_tests {
    use super::{cached_search_eligibility, with_unprotected_search_name};
    use std::cell::Cell;

    #[test]
    fn contradictory_cache_never_falls_back_even_with_missing_metadata() {
        assert_eq!(cached_search_eligibility([Some(true); 4]), Some(true));
        assert_eq!(
            cached_search_eligibility([Some(true), None, Some(false), None]),
            Some(false)
        );
        assert_eq!(
            cached_search_eligibility([None, Some(true), Some(true), None]),
            None
        );
    }

    #[test]
    fn unknown_or_protected_name_and_scope_change_do_not_issue_the_name_read() {
        for password in [None, Some(true)] {
            assert_eq!(
                with_unprotected_search_name(
                    || Ok(()),
                    || password,
                    || -> Option<()> { panic!("protected or unknown name was read") }
                )
                .unwrap(),
                None
            );
        }
        let checks = Cell::new(0);
        let changed = || {
            let count = checks.get();
            checks.set(count + 1);
            if count == 0 {
                Ok(())
            } else {
                Err("focus changed".into())
            }
        };
        assert!(
            with_unprotected_search_name(
                changed,
                || Some(false),
                || -> Option<()> { panic!("name was read after focus changed") }
            )
            .is_err()
        );
        assert_eq!(checks.get(), 2);
    }

    #[test]
    fn current_explicitly_unprotected_name_read_occurs_after_checks() {
        let checks = Cell::new(0);
        let output = with_unprotected_search_name(
            || {
                checks.set(checks.get() + 1);
                Ok(())
            },
            || {
                assert_eq!(checks.get(), 1);
                Some(false)
            },
            || {
                assert_eq!(checks.get(), 2);
                Some("fixture")
            },
        )
        .unwrap();
        assert_eq!(output, Some("fixture"));
    }
}

#[cfg(test)]
mod scroll_resume_native_tests {
    use super::*;

    #[test]
    fn optional_scroll_settings_are_accepted_and_restored_by_native_uia() {
        let _apartment = Apartment::initialize().unwrap();
        let automation: IUIAutomation2 =
            unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER) }.unwrap();
        unsafe {
            automation.SetConnectionTimeout(200).unwrap();
            automation.SetTransactionTimeout(350).unwrap();
            // Report the preceding failed version's setting without forcing
            // a specific rejection mode on every supported Windows build.
            let old_connection = automation.SetConnectionTimeout(40).is_ok();
            let old_transaction = automation.SetTransactionTimeout(40).is_ok();
            let prior_connection_readback = automation.ConnectionTimeout().unwrap();
            let prior_transaction_readback = automation.TransactionTimeout().unwrap();
            eprintln!(
                "UIA 40ms check: connection_ok={old_connection} transaction_ok={old_transaction} connection_readback={prior_connection_readback} transaction_readback={prior_transaction_readback}"
            );
            automation.SetConnectionTimeout(200).unwrap();
            automation.SetTransactionTimeout(350).unwrap();
        }
        let readback = with_scroll_resume_timeouts(&automation, || unsafe {
            (
                automation.ConnectionTimeout().unwrap(),
                automation.TransactionTimeout().unwrap(),
            )
        })
        .unwrap();
        assert_eq!(readback, Some((50, 50)));
        assert_eq!(unsafe { automation.ConnectionTimeout() }.unwrap(), 200);
        assert_eq!(unsafe { automation.TransactionTimeout() }.unwrap(), 350);
    }
}
