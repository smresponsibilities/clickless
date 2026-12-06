//! Pure lifecycle for asynchronous discovery; does not dispatch input.
use super::{BuildError, Hint, HintSession, Outcome, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub window: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    generation: u64,
    scope: Scope,
    expires_ms: u64,
}

impl Request {
    pub fn generation(self) -> u64 {
        self.generation
    }

    pub fn scope(self) -> Scope {
        self.scope
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    InvalidScope,
    ClockReversed,
    Exhausted,
    Stale,
    Expired,
    InvalidSnapshot(BuildError),
}

#[derive(Debug, Default)]
pub struct Controller {
    generation: u64,
    last_now_ms: Option<u64>,
    pending: Option<Request>,
    active: Option<(Request, HintSession)>,
    selected: Option<(Request, Target)>,
}

impl Controller {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.active = None;
        self.selected = None;
    }

    fn observe_clock(&mut self, now_ms: u64) -> Result<(), Failure> {
        if self.last_now_ms.is_some_and(|last| now_ms < last) {
            self.cancel();
            return Err(Failure::ClockReversed);
        }
        self.last_now_ms = Some(now_ms);
        Ok(())
    }

    pub fn begin(&mut self, scope: Scope, now_ms: u64, ttl_ms: u64) -> Result<Request, Failure> {
        self.cancel();
        self.observe_clock(now_ms)?;
        if scope.window == 0 || ttl_ms == 0 {
            return Err(Failure::InvalidScope);
        }
        self.generation = self.generation.checked_add(1).ok_or(Failure::Exhausted)?;
        let request = Request {
            generation: self.generation,
            scope,
            expires_ms: now_ms.checked_add(ttl_ms).ok_or(Failure::Exhausted)?,
        };
        self.pending = Some(request);
        Ok(request)
    }

    fn check(request: Request, scope: Scope, now_ms: u64) -> Result<(), Failure> {
        if scope != request.scope {
            return Err(Failure::Stale);
        }
        if now_ms >= request.expires_ms {
            return Err(Failure::Expired);
        }
        Ok(())
    }

    pub fn accept(
        &mut self,
        request: Request,
        scope: Scope,
        now_ms: u64,
        targets: Vec<Target>,
    ) -> Result<(), Failure> {
        // A late response cannot replace or cancel a newer session.
        if self.pending != Some(request) {
            return Err(Failure::Stale);
        }
        self.pending = None;
        self.observe_clock(now_ms)?;
        Self::check(request, scope, now_ms)?;
        let session = HintSession::new_ergonomic(request.generation, targets)
            .map_err(Failure::InvalidSnapshot)?;
        self.active = Some((request, session));
        Ok(())
    }

    pub fn invalidate_if_changed(&mut self, scope: Scope, now_ms: u64) {
        if self.observe_clock(now_ms).is_err() {
            return;
        }
        let request = self
            .pending
            .or_else(|| self.active.as_ref().map(|(r, _)| *r))
            .or_else(|| self.selected.map(|(r, _)| r));
        if request.is_some_and(|r| Self::check(r, scope, now_ms).is_err()) {
            self.cancel();
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = &Hint> {
        self.active
            .iter()
            .flat_map(|(_, session)| session.visible())
    }

    pub fn press(&mut self, key: char, scope: Scope, now_ms: u64) -> Outcome {
        self.invalidate_if_changed(scope, now_ms);
        let Some((request, session)) = &mut self.active else {
            return Outcome::Closed;
        };
        let result = session.press(key, request.generation);
        if let Outcome::Selected { target, .. } = result {
            self.selected = Some((*request, target));
            self.active = None;
        }
        result
    }

    pub fn backspace(&mut self, scope: Scope, now_ms: u64) -> Outcome {
        self.invalidate_if_changed(scope, now_ms);
        match &mut self.active {
            Some((_, session)) => session.backspace(),
            None => Outcome::Closed,
        }
    }

    /// Consumes the pending selection even on validation failure. Equality
    /// only checks caller-supplied snapshot evidence. The actual platform
    /// must resolve identity, visibility, foreground and hit-test again;
    /// this function is not authorization to inject a click.
    pub fn take_revalidated_candidate(
        &mut self,
        generation: u64,
        scope: Scope,
        now_ms: u64,
        observed: Option<Target>,
    ) -> Option<Target> {
        // Ignore a response for an older generation, rather than consuming
        // the newer selection.
        if self.selected.as_ref()?.0.generation != generation {
            return None;
        }
        self.observe_clock(now_ms).ok()?;
        let (request, target) = self.selected.take()?;
        Self::check(request, scope, now_ms).ok()?;
        (observed == Some(target)).then_some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rect;

    const SCOPE: Scope = Scope {
        window: 42,
        revision: 1,
    };
    const TARGET: Target = Target {
        id: 1,
        bounds: Rect {
            x: -100,
            y: 10,
            width: 20,
            height: 20,
        },
    };

    fn select(controller: &mut Controller) -> Request {
        let request = controller.begin(SCOPE, 0, 100).unwrap();
        controller.accept(request, SCOPE, 1, vec![TARGET]).unwrap();
        assert!(matches!(
            controller.press('a', SCOPE, 2),
            Outcome::Selected { .. }
        ));
        request
    }

    #[test]
    fn late_scan_does_not_replace_new_generation() {
        let mut c = Controller::default();
        let old = c.begin(SCOPE, 0, 100).unwrap();
        let new = c.begin(SCOPE, 1, 100).unwrap();
        assert_eq!(c.accept(old, SCOPE, 2, vec![TARGET]), Err(Failure::Stale));
        c.accept(new, SCOPE, 3, vec![TARGET]).unwrap();
        assert_eq!(c.visible().count(), 1);
    }

    #[test]
    fn cancellation_and_deadline_discard_discovery() {
        let mut c = Controller::default();
        let request = c.begin(SCOPE, 0, 10).unwrap();
        c.cancel();
        assert_eq!(
            c.accept(request, SCOPE, 1, vec![TARGET]),
            Err(Failure::Stale)
        );
        let request = c.begin(SCOPE, 0, 10).unwrap();
        assert_eq!(
            c.accept(request, SCOPE, 10, vec![TARGET]),
            Err(Failure::Expired)
        );
        assert_eq!(c.visible().count(), 0);
    }

    #[test]
    fn scope_change_invalidates_active_selection() {
        let mut c = Controller::default();
        let request = c.begin(SCOPE, 0, 100).unwrap();
        c.accept(request, SCOPE, 1, vec![TARGET]).unwrap();
        let changed = Scope {
            revision: 2,
            ..SCOPE
        };
        assert_eq!(c.press('a', changed, 2), Outcome::Closed);
        assert_eq!(c.visible().count(), 0);
    }

    #[test]
    fn candidate_is_one_shot_and_requires_exact_fresh_evidence() {
        let mut c = Controller::default();
        let request = select(&mut c);
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 3, Some(TARGET)),
            Some(TARGET)
        );
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 4, Some(TARGET)),
            None
        );
        let request = c.begin(SCOPE, 5, 100).unwrap();
        c.accept(request, SCOPE, 6, vec![TARGET]).unwrap();
        assert!(matches!(
            c.press('a', SCOPE, 7),
            Outcome::Selected { .. }
        ));
        let moved = Target {
            bounds: Rect::new(-99, 10, 20, 20),
            ..TARGET
        };
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 8, Some(moved)),
            None
        );
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 9, Some(TARGET)),
            None
        );
    }

    #[test]
    fn old_validation_does_not_consume_new_selection() {
        let mut c = Controller::default();
        let old = select(&mut c);
        let new = c.begin(SCOPE, 3, 100).unwrap();
        c.accept(new, SCOPE, 4, vec![TARGET]).unwrap();
        assert!(matches!(
            c.press('a', SCOPE, 5),
            Outcome::Selected { .. }
        ));
        assert_eq!(
            c.take_revalidated_candidate(old.generation(), SCOPE, 3, Some(TARGET)),
            None
        );
        assert_eq!(
            c.take_revalidated_candidate(new.generation(), SCOPE, 6, Some(TARGET)),
            Some(TARGET)
        );
    }

    #[test]
    fn backwards_clock_cancels_without_resurrecting_selection() {
        let mut c = Controller::default();
        let request = select(&mut c);
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 1, Some(TARGET)),
            None
        );
        assert_eq!(c.begin(SCOPE, 1, 100), Err(Failure::ClockReversed));
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 3, Some(TARGET)),
            None
        );
    }

    #[test]
    fn selected_candidate_expires_and_invalid_scope_fails_closed() {
        let mut c = Controller::default();
        let request = select(&mut c);
        assert_eq!(
            c.take_revalidated_candidate(request.generation(), SCOPE, 100, Some(TARGET)),
            None
        );
        assert_eq!(c.begin(SCOPE, u64::MAX, 1), Err(Failure::Exhausted));
        assert_eq!(c.begin(SCOPE, u64::MAX, 0), Err(Failure::InvalidScope));
    }
}
