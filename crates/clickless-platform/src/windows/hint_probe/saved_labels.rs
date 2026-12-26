//! Explicit Windows saved-label board. Routes are local metadata, not action permits.
use super::{
    IUIAutomationElement, RetainedCandidate, RetainedGeneration, WindowIdentity, live_runtime_id,
    password_status, semantic_role,
};
use ::windows::Win32::UI::Accessibility::{
    IUIAutomation2, IUIAutomationCacheRequest, TreeScope_Children, UIA_AutomationIdPropertyId,
    UIA_ComboBoxControlTypeId, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_IsPasswordPropertyId, UIA_ProcessIdPropertyId,
    UIA_WindowControlTypeId,
};
use clickless_core::hints::alias_book::{
    AliasBook, AliasPreview, AliasRouteRow, AliasRouteStatus, AppScope, MAX_ALIAS_FILE_BYTES,
    ResolvedLabels,
};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf, Prefix};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::Security::{
    EqualSid, GetTokenInformation, IsValidSid, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, GetDriveTypeW,
};
use windows_sys::Win32::Storage::Packaging::Appx::{
    GetApplicationUserModelId, GetPackageFamilyName, GetPackageFullName,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

const CHANGED: &str = "Stale native selection";
const MAX_SIBLINGS: usize = 128;
const MAX_UIA_ROWS: usize = 384;

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

fn current_user(process: HANDLE) -> Option<Vec<usize>> {
    let mut token = std::ptr::null_mut();
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return None;
    }
    let token = Handle(token);
    let mut bytes = 0;
    unsafe { GetTokenInformation(token.0, TokenUser, std::ptr::null_mut(), 0, &mut bytes) };
    if !(size_of::<TOKEN_USER>() as u32..=4096).contains(&bytes) {
        return None;
    }
    let mut buffer = vec![0_usize; (bytes as usize).div_ceil(size_of::<usize>())];
    let limit = bytes;
    let ok = unsafe {
        GetTokenInformation(
            token.0,
            TokenUser,
            buffer.as_mut_ptr().cast(),
            limit,
            &mut bytes,
        )
    };
    (ok != 0 && (size_of::<TOKEN_USER>() as u32..=limit).contains(&bytes)).then_some(buffer)
}

fn sid(buffer: &[usize]) -> Option<*mut core::ffi::c_void> {
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    let address = user.User.Sid as usize;
    let start = buffer.as_ptr() as usize;
    let end = start.checked_add(std::mem::size_of_val(buffer))?;
    if address < start || address.checked_add(8)? > end {
        return None;
    }
    let authorities = unsafe { *user.User.Sid.cast::<u8>().add(1) };
    if authorities > 15 || address.checked_add(8 + 4 * usize::from(authorities))? > end {
        return None;
    }
    (unsafe { IsValidSid(user.User.Sid) } != 0).then_some(user.User.Sid)
}

fn property(
    process: HANDLE,
    get: unsafe extern "system" fn(HANDLE, *mut u32, *mut u16) -> u32,
) -> Option<String> {
    let mut storage = [0_u16; 256];
    let mut size = storage.len() as u32;
    if unsafe { get(process, &mut size, storage.as_mut_ptr()) } != 0 {
        return None;
    }
    let value = storage.get(..size as usize)?.strip_suffix(&[0])?;
    String::from_utf16(value).ok()
}

fn attested_scope(identity: WindowIdentity) -> Option<AppScope> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, identity.pid) };
    if process.is_null() {
        return None;
    }
    let process = Handle(process);
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    if unsafe { GetProcessTimes(process.0, &mut creation, &mut exit, &mut kernel, &mut user) } == 0
        || ((u64::from(creation.dwHighDateTime) << 32) | u64::from(creation.dwLowDateTime))
            != identity.creation
    {
        return None;
    }
    let own_user = current_user(unsafe { GetCurrentProcess() })?;
    let target_user = current_user(process.0)?;
    if unsafe { EqualSid(sid(&own_user)?, sid(&target_user)?) } == 0 {
        return None;
    }
    let app = property(process.0, GetApplicationUserModelId)?;
    let build = property(process.0, GetPackageFullName)?;
    // Do not fall back to process names, window properties, AUMID-only apps,
    // or same-named packages from other Windows users.
    let (family, _) = app.split_once('!')?;
    if property(process.0, GetPackageFamilyName).as_deref() != Some(family) {
        return None;
    }
    AppScope::new(&app, "windows-user", &build)
}

fn local_path() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let mut components = base.components();
    let Component::Prefix(prefix) = components.next()? else {
        return None;
    };
    let Prefix::Disk(drive) = prefix.kind() else {
        return None;
    };
    if !matches!(components.next(), Some(Component::RootDir))
        || !components.all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let drive = format!("{}:\\", char::from(drive));
    let drive: Vec<_> = std::ffi::OsStr::new(&drive)
        .encode_wide()
        .chain([0])
        .collect();
    // DRIVE_FIXED. No network share, redirected store, removable disk or
    // special device endpoints are accepted by this optional reader.
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
        return None;
    }
    Some(base.join("clickless").join("semantic-aliases.toml"))
}

fn read_rules(path: &Path) -> Option<Vec<u8>> {
    for parent in path.ancestors().skip(1).filter(|part| part.has_root()) {
        let meta = fs::symlink_metadata(parent).ok()?;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 || !meta.is_dir() {
            return None;
        }
    }
    let handle = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = handle.metadata().ok()?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > MAX_ALIAS_FILE_BYTES as u64
    {
        return None;
    }
    let mut content = Vec::new();
    handle
        .take(MAX_ALIAS_FILE_BYTES as u64 + 1)
        .read_to_end(&mut content)
        .ok()?;
    (content.len() <= MAX_ALIAS_FILE_BYTES).then_some(content)
}

enum RouteLookup {
    Found(IUIAutomationElement),
    Unresolved(AliasRouteStatus),
}

struct RouteWalker<'a> {
    automation: &'a IUIAutomation2,
    root: IUIAutomationElement,
    root_id: Vec<u16>,
    cache: IUIAutomationCacheRequest,
    pid: i32,
    remaining: usize,
}

impl<'a> RouteWalker<'a> {
    fn new(automation: &'a IUIAutomation2, generation: &RetainedGeneration) -> Option<Self> {
        let pid = i32::try_from(generation.identity.pid).ok()?;
        if generation.identity.root != generation.window.0 as usize {
            return None;
        }
        unsafe {
            let root = automation.ElementFromHandle(generation.window).ok()?;
            if root.CurrentProcessId().ok()? != pid
                || root.CurrentControlType().ok()? != UIA_WindowControlTypeId
            {
                return None;
            }
            // A number of standard top-level windows expose no
            // AutomationId. Do not silently anchor to a title or child.
            let root_id = root.CurrentAutomationId().ok()?;
            if root_id.is_empty() || root_id.len() > 96 {
                return None;
            }
            let root_id = root_id.to_vec();
            let cache = automation.CreateCacheRequest().ok()?;
            cache.SetTreeScope(TreeScope_Children).ok()?;
            cache
                .SetTreeFilter(&automation.ControlViewCondition().ok()?)
                .ok()?;
            for property in [
                UIA_AutomationIdPropertyId,
                UIA_ControlTypePropertyId,
                UIA_ProcessIdPropertyId,
                UIA_IsPasswordPropertyId,
            ] {
                cache.AddProperty(property).ok()?;
            }
            Some(Self {
                automation,
                root,
                root_id,
                cache,
                pid,
                remaining: MAX_UIA_ROWS,
            })
        }
    }

    // Scan *all* direct control-view siblings before claiming uniqueness.
    // Never compress a missing ancestor and never match a provider behind a
    // document/edit subtree, different process, or unknown password status.
    fn resolve(
        &mut self,
        route: &[String],
        guard: &impl Fn() -> Result<(), String>,
    ) -> Result<RouteLookup, String> {
        use AliasRouteStatus::{Incomplete, IneligibleControl, MissingRoute, RepeatedSiblingId};
        use RouteLookup::{Found, Unresolved};
        guard()?;
        let Some((root_id, children)) = route.split_first() else {
            return Ok(Unresolved(MissingRoute));
        };
        if !self.root_id.iter().copied().eq(root_id.encode_utf16()) {
            return Ok(Unresolved(MissingRoute));
        }
        let mut parent = self.root.clone();
        for id in children {
            guard()?;
            let Ok(cached) = (unsafe { parent.BuildUpdatedCache(&self.cache) }) else {
                return Ok(Unresolved(Incomplete));
            };
            let children = match unsafe { cached.GetCachedChildren() } {
                Ok(children) => children,
                // UIA documents an S_OK/null array when child caching was
                // requested and there are no children.
                Err(error) if error.code().0 == 0 => return Ok(Unresolved(MissingRoute)),
                Err(_) => return Ok(Unresolved(Incomplete)),
            };
            let Some(count) = (unsafe { children.Length() })
                .ok()
                .and_then(|n| usize::try_from(n).ok())
            else {
                return Ok(Unresolved(Incomplete));
            };
            if count > MAX_SIBLINGS || count > self.remaining {
                return Ok(Unresolved(Incomplete));
            }
            self.remaining -= count;
            let mut matching = None;
            let expected: Vec<_> = id.encode_utf16().collect();
            for index in 0..count {
                guard()?;
                let Ok(child) = (unsafe { children.GetElement(index as i32) }) else {
                    return Ok(Unresolved(Incomplete));
                };
                let Ok(actual) = (unsafe { child.CachedAutomationId() }) else {
                    return Ok(Unresolved(Incomplete));
                };
                if &*actual == expected.as_slice() && matching.replace(child).is_some() {
                    return Ok(Unresolved(RepeatedSiblingId));
                }
            }
            let Some(matched) = matching else {
                return Ok(Unresolved(MissingRoute));
            };
            let (Ok(role), Ok(pid)) = (unsafe { matched.CachedControlType() }, unsafe {
                matched.CachedProcessId()
            }) else {
                return Ok(Unresolved(Incomplete));
            };
            if pid != self.pid
                || password_status(&matched) != Some(false)
                || [
                    UIA_DocumentControlTypeId,
                    UIA_EditControlTypeId,
                    UIA_ComboBoxControlTypeId,
                ]
                .contains(&role)
            {
                return Ok(Unresolved(IneligibleControl));
            }
            parent = matched;
        }
        Ok(Found(parent))
    }

    fn root_still_current(&self) -> bool {
        unsafe { self.root.CurrentAutomationId() }.is_ok_and(|id| &*id == self.root_id.as_slice())
    }

    fn same_target(
        &self,
        resolved: &IUIAutomationElement,
        retained: &RetainedCandidate,
    ) -> Option<bool> {
        let native_same = unsafe { self.automation.CompareElements(&retained.element, resolved) }
            .ok()?
            .as_bool();
        let runtime_id = live_runtime_id(resolved)?;
        let role = unsafe { resolved.CachedControlType() }.ok()?;
        Some(
            native_same
                && runtime_id == retained.runtime_id
                && semantic_role(role) == Some(retained.candidate.role),
        )
    }
}

pub(super) struct ActiveLabels {
    path: PathBuf,
    rules: Vec<u8>,
    scope: AppScope,
    routes: Vec<(u64, Vec<String>)>,
}

pub(super) enum Resolution {
    Rejected(AliasPreview),
    Resolved {
        board: ActiveLabels,
        labels: ResolvedLabels,
        rows: Vec<AliasRouteRow>,
    },
}

impl ActiveLabels {
    pub(super) fn resolve(
        automation: &IUIAutomation2,
        generation: &RetainedGeneration,
        guard: &impl Fn() -> Result<(), String>,
    ) -> Result<Resolution, String> {
        let Some(scope) = attested_scope(generation.identity) else {
            return Ok(Resolution::Rejected(AliasPreview::UnattestedApp));
        };
        let Some(path) = local_path() else {
            return Ok(Resolution::Rejected(AliasPreview::FileUnavailable));
        };
        let Some(rules) = read_rules(&path) else {
            return Ok(Resolution::Rejected(AliasPreview::FileUnavailable));
        };
        let Some(book) = std::str::from_utf8(&rules)
            .ok()
            .and_then(|text| AliasBook::parse(text).ok())
        else {
            return Ok(Resolution::Rejected(AliasPreview::InvalidRules));
        };
        let configured = book.scoped_rules(&scope).count() as u8;
        if configured == 0 {
            return Ok(Resolution::Rejected(AliasPreview::NoRulesForAppBuild));
        }
        let Some(mut walker) = RouteWalker::new(automation, generation) else {
            return Ok(Resolution::Rejected(AliasPreview::UnattestedRoot));
        };
        use AliasRouteStatus::{Incomplete, IneligibleControl, Ready};
        let mut resolved = Vec::new();
        let mut routes = Vec::new();
        let mut rows = Vec::with_capacity(usize::from(configured));
        let mut seen = std::collections::HashSet::with_capacity(usize::from(configured));
        for (number, rule) in book.scoped_numbered_rules(&scope) {
            let status = match walker.resolve(rule.route, guard)? {
                RouteLookup::Unresolved(reason) => reason,
                RouteLookup::Found(element) => {
                    let Some(runtime_id) = live_runtime_id(&element) else {
                        rows.push(AliasRouteRow {
                            number,
                            status: Incomplete,
                        });
                        guard()?;
                        continue;
                    };
                    // Build no candidate from file data; only match an
                    // existing, independently attested native snapshot row.
                    let mut matches = generation
                        .candidates
                        .values()
                        .filter(|row| row.runtime_id == runtime_id);
                    match (matches.next(), matches.next()) {
                        (_, Some(_)) => Incomplete,
                        (Some(retained), None) if rule.matches_candidate(&retained.candidate) => {
                            match walker.same_target(&element, retained) {
                                Some(true) => {
                                    let id = retained.candidate.target.id;
                                    if !seen.insert(id) {
                                        return Ok(Resolution::Rejected(
                                            AliasPreview::AmbiguousTarget,
                                        ));
                                    }
                                    resolved.push((id, rule.label.to_owned()));
                                    routes.push((id, rule.route.to_vec()));
                                    Ready
                                }
                                Some(false) => IneligibleControl,
                                None => Incomplete,
                            }
                        }
                        _ => IneligibleControl,
                    }
                }
            };
            rows.push(AliasRouteRow { number, status });
            guard()?;
        }
        if !walker.root_still_current() {
            return Err(CHANGED.into());
        }
        if read_rules(&path).as_deref() != Some(rules.as_slice()) {
            return Ok(Resolution::Rejected(AliasPreview::RulesChanged));
        }
        guard()?;
        Ok(Resolution::Resolved {
            board: Self {
                path,
                rules,
                scope,
                routes,
            },
            labels: resolved,
            rows,
        })
    }

    pub(super) fn verify(
        &self,
        automation: &IUIAutomation2,
        generation: &RetainedGeneration,
        retained: &RetainedCandidate,
        guard: &impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let route = self
            .routes
            .iter()
            .find(|(id, _)| *id == retained.candidate.target.id)
            .map(|(_, route)| route)
            .ok_or(CHANGED)?;
        if attested_scope(generation.identity).as_ref() != Some(&self.scope)
            || read_rules(&self.path).as_deref() != Some(self.rules.as_slice())
        {
            return Err(CHANGED.into());
        }
        let mut walker = RouteWalker::new(automation, generation).ok_or(CHANGED)?;
        let RouteLookup::Found(element) = walker.resolve(route, guard)? else {
            return Err(CHANGED.into());
        };
        if walker.same_target(&element, retained) != Some(true) || !walker.root_still_current() {
            return Err(CHANGED.into());
        }
        guard()?;
        // Reject edits observed during the live UIA walk as well as edits
        // between opening the board and starting this selection.
        if read_rules(&self.path).as_deref() != Some(self.rules.as_slice()) {
            return Err(CHANGED.into());
        }
        guard()
    }
}
