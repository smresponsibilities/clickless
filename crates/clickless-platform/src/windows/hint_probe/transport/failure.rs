//! Fixed allowlist of text-free provider failure codes. Never forward arbitrary errors.
use super::super::focus_scope::{
    AFTER_MISSING, AFTER_REVISION, AFTER_WINDOW, BEFORE_MISSING, BEFORE_REVISION, BEFORE_WINDOW,
    TERMINAL_DELIVERED,
};
const REASONS: &[&str] = &[
    "AccessDenied",
    "Candidate evidence changed",
    "Cannot configure UIA cache scope",
    "Cannot configure UIA cached property",
    "Cannot configure UIA connection timeout",
    "Cannot configure UIA transaction timeout",
    "Cannot create UIA cache request",
    "Cannot determine cached control role",
    "Cannot disable automatic UIA focus",
    "Cannot establish per-monitor DPI awareness.",
    "Cannot identify foreground window.",
    "Cannot initialize UI Automation 2",
    "Cannot install foreground event hook",
    "Cannot resolve UIA control view",
    "Cannot resolve foreground accessibility root",
    "Cannot resolve foreground root.",
    "Cannot resolve top-level occlusion root.",
    "Cannot start foreground message pump",
    "ElevatedWindow",
    "Foreground process identity changed or was unavailable.",
    "Foreground process is unavailable or protected.",
    "Foreground revision unavailable",
    "Foreground watcher already active",
    "Foreground watcher startup timed out",
    "Foreground window changed; discarded scan.",
    "Foreground window geometry unavailable.",
    "Foreground window has no visible bounds.",
    "Hint capacity reached; discarded scan.",
    "IdentityUnavailable",
    "Invalid discovery generation",
    "Invalid discovery request",
    "Invalid native discovery snapshot",
    "Invalid native point",
    "Invalid verification token",
    "Native bounds unavailable",
    "Native element changed",
    "Native element geometry, identity or visibility changed",
    "Native hit has no parent",
    "Native hit role unavailable",
    "Native identity comparison failed",
    "Native point belongs to another top-level window",
    "Native point does not resolve to selected control",
    "Native point hit test failed",
    "Native role unavailable",
    "Native state unavailable",
    "Native window or display identity changed",
    "No active discovery generation",
    "No foreground window available.",
    "No monitor geometry available.",
    "Occluding window geometry unavailable.",
    "Occlusion sampling limit exceeded.",
    "Provider unavailable",
    "Raw UIA view unavailable",
    "Semantic hints require effective PerMonitorV2 DPI awareness.",
    "Stale native selection",
    "Stale worker epoch",
    "Target disappeared during occlusion sampling.",
    "UIA COM initialization failed",
    "UIA scan exceeded its cooperative time budget.",
    "UIA traversal limit reached; discarded scan.",
    "UIA tree traversal failed.",
    "Unknown native candidate",
    "Window disappeared during occlusion sampling.",
    "Window identity or display geometry changed; discarded scan.",
    "Z-order changed during occlusion sampling.",
    "Invalid fixture window",
    "Fixture window identity changed",
    "Cannot cache foreground accessibility root",
    "Native clickable point unavailable",
    "Native clickable point changed",
    // Added 2026-12-10: reachable worker and provider failure reasons that were
    // missing from this allowlist. CI run 48334711316 reported code 0 ("Worker
    // rejected request (unknown provider failure)") because the real reason was
    // not allowlisted, which erased the diagnostic at the transport boundary.
    "Cannot allocate fixture teardown event",
    "Cannot allocate I/O event",
    "Cannot attach creation-time Job Object",
    "Cannot begin scroll generation",
    "Cannot begin semantic generation",
    "Cannot close worker job",
    "Cannot configure layered fixture",
    "Cannot configure private worker job",
    "Cannot configure scroll cache",
    "Cannot configure UIA child cache scope",
    "Cannot construct reply",
    "Cannot create contained worker",
    "Cannot create fault fixture",
    "Cannot create fixture button",
    "Cannot create native fixture window",
    "Cannot create private pipe DACL",
    "Cannot create private worker job",
    "Cannot format current user SID",
    "Cannot generate pipe name",
    "Cannot initialize process attributes",
    "Cannot obtain current user SID",
    "Cannot open current token",
    "Cannot open private pipe",
    "Cannot open worker exit witness",
    "Cannot open worker parent",
    "Cannot position native fixture window",
    "Cannot query parent handle count",
    "Cannot register fault fixture",
    "Cannot register native fixture window",
    "Cannot resolve worker executable",
    "Cannot start semantic supervisor",
    "Cannot verify and resume contained worker",
    "Choose scroll direction before selecting a region",
    "Click lacks post-move verification",
    "Click preparation did not match selection",
    "Expected dense fixture button absent",
    "Finish search before scrolling",
    "Fixture button move failed",
    "Fixture did not move by expected distance",
    "Fixture foreground scope changed",
    "Fixture move acknowledgement timed out",
    "Fixture move command failed",
    "Fixture receiver dropped",
    "Fixture rectangle unavailable",
    "Fixture startup timed out",
    "Foreground changed since semantic activation",
    "Healthy worker rediscovery failed",
    "Held button or modifier prevents semantic scroll",
    "Hung provider exceeded supervisor bound",
    "Hung provider unexpectedly returned a snapshot",
    "Invalid current SID",
    "Invalid fixture input nonce",
    "Invalid fixture input scope",
    "Invalid IPC header",
    "Invalid IPC payload",
    "Invalid local pipe name",
    "Invalid native scroll candidate",
    "Invalid parent identity",
    "Invalid parent PID",
    "Invalid pipe name",
    "Invalid pipe read count",
    "Invalid pipe write count",
    "Invalid process attribute allocation",
    "Invalid provider-point snapshot",
    "Invalid scroll direction",
    "Invalid scroll receipt",
    "Invalid scroll request",
    "Invalid scroll snapshot",
    "Invalid scroll token",
    "Invalid semantic activation key",
    "Invalid semantic search",
    "Invalid semantic search reply",
    "Invalid snapshot payload",
    "Invalid user SID allocation",
    "Invalid verification payload",
    "Invalid worker arguments",
    "Invalid worker epoch",
    "Invalid worker request",
    "Missing parent identity",
    "Missing parent PID",
    "Missing pipe name",
    "Moved fixture button absent",
    "Moved target was not strictly rejected",
    "Native no-activate overlay changed activation",
    "Native occlusion style matrix mismatch",
    "Native scroll delivery uncertain",
    "Native scroll element changed",
    "Native scroll hit outside region",
    "Native scroll hit test failed",
    "Native scroll pattern unavailable",
    "Native scroll point belongs to another top-level window",
    "Native scroll receipt did not match",
    "Native scroll region geometry changed",
    "No active semantic snapshot",
    "No semantic session",
    "Owned handle imbalance after first warmup",
    "Owned handle imbalance before measurement",
    "Owned handle imbalance during measured cycle",
    "Pipe operation timed out",
    "Pipe read deadline",
    "Pipe unavailable",
    "Pipe write deadline",
    "Post-move click verification unavailable",
    "Process creation identity unavailable",
    "Protected scroll region",
    "Read-only fixture scope cannot scroll",
    "RetirementSaturated",
    "Scroll axis exhausted or unavailable",
    "Scroll axis unavailable",
    "Scroll direction missing",
    "Scroll direction outside scroll mode",
    "Scroll generation expired",
    "Scroll mode cannot search or click",
    "Scroll position unavailable",
    "Search generation expired",
    "Search unavailable",
    "Selection token missing",
    "Semantic activation conflicts with a legacy key",
    "Semantic click preparation interrupted",
    "Semantic discovery deadline expired",
    "Semantic discovery expired",
    "Semantic discovery expired before presentation",
    "Semantic discovery expired or stale",
    "Semantic discovery unavailable",
    "semantic fault: simulated selection hide failure",
    "Semantic input arrived before presentation",
    "Semantic labels are not ready",
    "Semantic point expired or interrupted before output",
    "Semantic reply arrived outside its presentation phase",
    "Semantic scope missing",
    "Semantic scroll deadline expired",
    "Semantic scroll discovery unavailable",
    "Semantic search deadline expired",
    "Semantic search reply expired",
    "Semantic search scope changed",
    "Semantic search unavailable",
    "Semantic selection expired",
    "Semantic session expired",
    "Semantic session lifetime expired",
    "Semantic snapshot missing",
    "Semantic verification deadline expired",
    "Semantic verification did not match",
    "Semantic verification unavailable",
    "Semantic worker disconnected",
    "Semantic worker unavailable",
    "Stale discovery reply",
    "Stale native scroll selection",
    "Stale scroll discovery reply",
    "Stale scroll receipt",
    "Stale verification reply",
    "UIA tree traversal failed",
    "Unexpected click preparation",
    "Unexpected move verification in scroll mode",
    "Unexpected native scroll receipt",
    "Unexpected nonempty worker reply",
    "Unexpected search reply",
    "Unexpected semantic activation",
    "Unexpected semantic query intent",
    "Unexpected semantic search intent",
    "Unexpected semantic verification",
    "Unexpected worker message",
    "Unexpected worker reply",
    "Unknown fixture fault",
    "WM_GETOBJECT fault was not entered",
    "Worker client identity mismatch",
    "Worker epoch exhausted",
    "Worker executable unavailable",
    "Worker exit not confirmed",
    "Worker identity changed or process is not live",
    "Worker parent identity changed",
    "Worker request exhausted",
    "Worker server identity mismatch",
    "Worker unavailable",
    "Wrong dense fixture window",
    "Invalid focus request",
    "Invalid focus token",
    "Semantic focus deadline expired",
    "Read-only fixture scope cannot focus",
    "Native focus requires a provider point",
    "Selected control is not keyboard focusable",
    "Held button or modifier prevents semantic focus",
    "Native focus delivery uncertain",
    "Native focus readback unavailable",
    "Native focus did not resolve to selected control",
];

use clickless_core::hints::search_policy::{POLICY_UNAVAILABLE, SEARCH_BLOCKED};
use clickless_core::hints::search_witness::NAME_CHANGED;
const SEARCH_CHANGED: [u8; 2] = [255, 1];
const SEARCH_EXCLUDED: [u8; 2] = [255, 2];
const SEARCH_POLICY_UNAVAILABLE: [u8; 2] = [255, 3];
// Keep established single-byte failure codes stable. Focus scope has
// its own contiguous subtypes in the existing extended-code space.
const FIRST_FOCUS_SUBTYPE: u8 = 5;
const FOCUS_SCOPES: [&str; 7] = [
    BEFORE_MISSING,
    BEFORE_WINDOW,
    BEFORE_REVISION,
    AFTER_MISSING,
    AFTER_WINDOW,
    AFTER_REVISION,
    TERMINAL_DELIVERED,
];

// Code zero is the unknown failure; 255 has no standalone meaning. Prevent wraparound
// at compile time if another worker failure is added.
const _: () = assert!(REASONS.len() < u8::MAX as usize);

pub(super) fn encode(reason: &str) -> Vec<u8> {
    match reason {
        NAME_CHANGED => return SEARCH_CHANGED.to_vec(),
        SEARCH_BLOCKED => return SEARCH_EXCLUDED.to_vec(),
        POLICY_UNAVAILABLE => return SEARCH_POLICY_UNAVAILABLE.to_vec(),
        _ => {}
    }
    if let Some(index) = FOCUS_SCOPES.iter().position(|value| *value == reason) {
        return vec![255, FIRST_FOCUS_SUBTYPE + index as u8];
    }
    let code = REASONS.iter().position(|value| *value == reason);
    vec![code.map_or(0, |index| (index + 1) as u8)]
}

pub(super) fn decode(bytes: &[u8]) -> &'static str {
    match bytes {
        [255, 1] => NAME_CHANGED,
        [255, 2] => SEARCH_BLOCKED,
        [255, 3] => POLICY_UNAVAILABLE,
        [255, subtype] => subtype
            .checked_sub(FIRST_FOCUS_SUBTYPE)
            .and_then(|index| FOCUS_SCOPES.get(usize::from(index)))
            .copied()
            .unwrap_or("Invalid worker failure payload"),
        [0] => "Worker rejected request (unknown provider failure)",
        [code] => REASONS
            .get(usize::from(*code) - 1)
            .copied()
            .unwrap_or("Invalid worker failure code"),
        _ => "Invalid worker failure payload",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlisted_failures_roundtrip_and_unknown_text_is_not_forwarded() {
        assert!(REASONS.len() < 255);
        for reason in REASONS {
            assert_eq!(decode(&encode(reason)), *reason);
        }
        assert_eq!(encode("arbitrary provider text"), [0]);
        assert_eq!(decode(&[255]), "Invalid worker failure code");
        assert_eq!(decode(&[]), "Invalid worker failure payload");
        assert_eq!(decode(&[1, 2]), "Invalid worker failure payload");
        assert_eq!(encode(NAME_CHANGED), SEARCH_CHANGED);
        assert_eq!(decode(&SEARCH_CHANGED), NAME_CHANGED);
        assert_eq!(encode(SEARCH_BLOCKED), SEARCH_EXCLUDED);
        assert_eq!(decode(&SEARCH_EXCLUDED), SEARCH_BLOCKED);
        assert_eq!(encode(POLICY_UNAVAILABLE), SEARCH_POLICY_UNAVAILABLE);
        assert_eq!(decode(&SEARCH_POLICY_UNAVAILABLE), POLICY_UNAVAILABLE);
        assert_eq!(decode(&[255, 4]), "Invalid worker failure payload");
        assert_eq!(decode(&[255, 1, 0]), "Invalid worker failure payload");
    }

    #[test]
    fn focus_scope_phases_roundtrip_without_logging_handles_or_numbers() {
        for (i, reason) in FOCUS_SCOPES.into_iter().enumerate() {
            let wire = [255, FIRST_FOCUS_SUBTYPE + i as u8];
            assert_eq!(encode(reason), wire);
            assert_eq!(decode(&wire), reason);
        }
        assert_eq!(decode(&[255, 12]), "Invalid worker failure payload");
        assert_eq!(encode(TERMINAL_DELIVERED), [255, 11]);
        assert_eq!(encode("Native focus before dispatch: HWND 4711"), [0]);
    }
}
