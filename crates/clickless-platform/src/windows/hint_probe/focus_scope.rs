//! Fixed focus-guard reasons. No process or window values leave this check.

#[derive(Clone, Copy)]
pub(super) enum Phase {
    BeforeDispatch,
    AfterReadback,
}

pub(super) const BEFORE_MISSING: &str = "Native focus before dispatch: no foreground window";
pub(super) const BEFORE_WINDOW: &str = "Native focus before dispatch: foreground window changed";
pub(super) const BEFORE_REVISION: &str =
    "Native focus before dispatch: foreground revision changed";
pub(super) const AFTER_MISSING: &str = "Native focus after readback: no foreground window";
pub(super) const AFTER_WINDOW: &str = "Native focus after readback: foreground window changed";
pub(super) const AFTER_REVISION: &str = "Native focus after readback: foreground revision changed";
pub(super) const TERMINAL_DELIVERED: &str =
    "Native focus delivered to exact child; old scope retired";
const CHANGED: &str = "Foreground window changed; discarded scan.";

pub(super) fn check_window(
    expected: usize,
    actual: usize,
    focus_phase: Option<Phase>,
) -> Result<(), String> {
    if actual != expected || actual == 0 {
        return Err(match (focus_phase, actual == 0) {
            (Some(Phase::BeforeDispatch), true) => BEFORE_MISSING,
            (Some(Phase::BeforeDispatch), false) => BEFORE_WINDOW,
            (Some(Phase::AfterReadback), true) => AFTER_MISSING,
            (Some(Phase::AfterReadback), false) => AFTER_WINDOW,
            (None, _) => CHANGED,
        }
        .into());
    }
    Ok(())
}

pub(super) fn check(
    expected: usize,
    actual: usize,
    revision: u64,
    read_revision: impl FnOnce() -> Result<u64, String>,
    focus_phase: Option<Phase>,
) -> Result<(), String> {
    check_window(expected, actual, focus_phase)?;
    if read_revision()? != revision {
        return Err(match focus_phase {
            Some(Phase::BeforeDispatch) => BEFORE_REVISION,
            Some(Phase::AfterReadback) => AFTER_REVISION,
            None => CHANGED,
        }
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_different_window_never_checks_revision_or_authorizes() {
        for (phase, missing, other) in [
            (Phase::BeforeDispatch, BEFORE_MISSING, BEFORE_WINDOW),
            (Phase::AfterReadback, AFTER_MISSING, AFTER_WINDOW),
        ] {
            assert_eq!(
                check(10, 0, 8, || panic!(), Some(phase)),
                Err(missing.into())
            );
            assert_eq!(
                check(10, 11, 8, || panic!(), Some(phase)),
                Err(other.into())
            );
        }
        assert!(check(0, 0, 8, || panic!(), Some(Phase::BeforeDispatch)).is_err());
    }

    #[test]
    fn same_window_with_intervening_event_still_fails_in_both_phases() {
        for (phase, reason) in [
            (Phase::BeforeDispatch, BEFORE_REVISION),
            (Phase::AfterReadback, AFTER_REVISION),
        ] {
            assert_eq!(check(10, 10, 8, || Ok(10), Some(phase)), Err(reason.into()));
            assert!(check(10, 10, 8, || Ok(8), Some(phase)).is_ok());
            assert_eq!(
                check(10, 10, 8, || Err("watch unavailable".into()), Some(phase)),
                Err("watch unavailable".into())
            );
        }
    }

    #[test]
    fn other_actions_keep_their_existing_generic_rejection() {
        assert_eq!(check(10, 11, 8, || panic!(), None), Err(CHANGED.into()));
        assert_eq!(check(10, 10, 8, || Ok(9), None), Err(CHANGED.into()));
        assert!(check(10, 10, 8, || Ok(8), None).is_ok());
    }
}
