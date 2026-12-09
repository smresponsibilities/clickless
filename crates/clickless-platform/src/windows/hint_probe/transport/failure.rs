//! Fixed allowlist of text-free provider failure codes. Never forward arbitrary errors.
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
];

pub(super) fn encode(reason: &str) -> [u8; 1] {
    let code = REASONS.iter().position(|value| *value == reason);
    [code.map_or(0, |index| (index + 1) as u8)]
}

pub(super) fn decode(bytes: &[u8]) -> &'static str {
    match bytes {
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
    }
}
