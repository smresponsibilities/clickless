//! Pure lifecycle. No input dispatch or provider calls.
use super::snapshot::{DiscoverySnapshot, SelectionToken, WindowIdentity};
use super::{BuildError, Hint, HintSession, Outcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub worker_epoch: u64,
    pub window: WindowIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    generation: u64,
    scope: Scope,
    discovery_deadline_ms: u64,
    idle_ms: u64,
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

#[derive(Debug)]
struct Active {
    snapshot: DiscoverySnapshot,
    session: HintSession,
    idle_ms: u64,
    expires_ms: u64,
}

#[derive(Debug, Default)]
pub struct Controller {
    generation: u64,
    last_now_ms: Option<u64>,
    pending: Option<Request>,
    active: Option<Active>,
    selected: Option<(SelectionToken, u64)>,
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

    pub fn begin(
        &mut self,
        scope: Scope,
        now_ms: u64,
        discovery_ms: u64,
        idle_ms: u64,
    ) -> Result<Request, Failure> {
        self.cancel();
        self.observe_clock(now_ms)?;
        if scope.worker_epoch == 0
            || scope.window.token == 0
            || scope.window.process_id == 0
            || discovery_ms == 0
            || idle_ms == 0
        {
            return Err(Failure::InvalidScope);
        }
        self.generation = self.generation.checked_add(1).ok_or(Failure::Exhausted)?;
        let request = Request {
            generation: self.generation,
            scope,
            discovery_deadline_ms: now_ms.checked_add(discovery_ms).ok_or(Failure::Exhausted)?,
            idle_ms,
        };
        self.pending = Some(request);
        Ok(request)
    }

    fn scope_of(snapshot: &DiscoverySnapshot) -> Scope {
        Scope {
            worker_epoch: snapshot.worker_epoch(),
            window: snapshot.window(),
        }
    }

    pub fn accept(
        &mut self,
        request: Request,
        scope: Scope,
        now_ms: u64,
        snapshot: DiscoverySnapshot,
    ) -> Result<(), Failure> {
        self.accept_correlated(request, scope, scope, now_ms, snapshot)
    }

    /// The caller must independently validate the local native scope before
    /// correlating a worker reply. Process-local revision counters need not
    /// agree; identity, generation, epoch and the original local scope must.
    pub fn accept_correlated(
        &mut self,
        request: Request,
        local_scope: Scope,
        worker_scope: Scope,
        now_ms: u64,
        snapshot: DiscoverySnapshot,
    ) -> Result<(), Failure> {
        if self.pending != Some(request) {
            return Err(Failure::Stale);
        }
        self.pending = None;
        self.observe_clock(now_ms)?;
        let local = local_scope.window;
        let worker = worker_scope.window;
        if local_scope != request.scope
            || local_scope.worker_epoch != worker_scope.worker_epoch
            || local.token != worker.token
            || local.process_id != worker.process_id
            || local.process_creation != worker.process_creation
            || Self::scope_of(&snapshot) != worker_scope
            || snapshot.generation() != request.generation
        {
            return Err(Failure::Stale);
        }
        if now_ms >= request.discovery_deadline_ms {
            return Err(Failure::Expired);
        }
        let session = HintSession::new_ergonomic(
            request.generation,
            snapshot.candidates().iter().map(|c| c.target).collect(),
        )
        .map_err(Failure::InvalidSnapshot)?;
        self.active = Some(Active {
            snapshot,
            session,
            idle_ms: request.idle_ms,
            expires_ms: now_ms
                .checked_add(request.idle_ms)
                .ok_or(Failure::Exhausted)?,
        });
        Ok(())
    }

    /// Replace a live presentation, not its scope or action evidence.
    /// Unknown IDs, partial scans and stale replies cannot create a new board.
    pub fn open_saved_labels(
        &mut self,
        scope: Scope,
        now_ms: u64,
        labels: &[(u64, &str)],
    ) -> Result<(), Failure> {
        self.invalidate_if_changed(scope, now_ms);
        let active = self.active.as_mut().ok_or(Failure::Stale)?;
        if active.snapshot.truncated() || labels.len() > active.snapshot.candidates().len() {
            self.cancel();
            return Err(Failure::InvalidSnapshot(BuildError::InvalidAlias));
        }
        let targets = labels
            .iter()
            .filter_map(|(id, _)| {
                active
                    .snapshot
                    .candidates()
                    .iter()
                    .find(|c| c.target.id == *id && super::alias_book::can_label(c))
                    .map(|c| c.target)
            })
            .collect();
        match HintSession::saved_labels(active.snapshot.generation(), targets, labels) {
            Ok(session) => {
                active.session = session;
                Ok(())
            }
            Err(error) => {
                self.cancel();
                Err(Failure::InvalidSnapshot(error))
            }
        }
    }

    pub fn invalidate_if_changed(&mut self, scope: Scope, now_ms: u64) {
        if self.observe_clock(now_ms).is_err() {
            return;
        }
        let stale =
            self.pending
                .is_some_and(|r| r.scope != scope || now_ms >= r.discovery_deadline_ms)
                || self.active.as_ref().is_some_and(|a| {
                    Self::scope_of(&a.snapshot) != scope || now_ms >= a.expires_ms
                })
                || self.selected.is_some_and(|(token, expiry)| {
                    token.worker_epoch != scope.worker_epoch
                        || token.window != scope.window
                        || now_ms >= expiry
                });
        if stale {
            self.cancel();
        }
    }

    pub fn visible(&self) -> impl Iterator<Item = &Hint> {
        self.active.iter().flat_map(|a| a.session.visible())
    }

    pub fn filter(&mut self, ids: &[u64], scope: Scope, now_ms: u64) -> bool {
        self.invalidate_if_changed(scope, now_ms);
        let Some(active) = &mut self.active else {
            return false;
        };
        let Some(expiry) = now_ms.checked_add(active.idle_ms) else {
            self.cancel();
            return false;
        };
        if !active.session.filter(ids) {
            self.cancel();
            return false;
        }
        active.expires_ms = expiry;
        true
    }

    /// Refresh only the current active generation's idle deadline.
    /// No selection or new scope is authorized by typing a search query.
    pub fn touch(&mut self, scope: Scope, now_ms: u64) -> bool {
        self.invalidate_if_changed(scope, now_ms);
        let Some(active) = &mut self.active else {
            return false;
        };
        let Some(expiry) = now_ms.checked_add(active.idle_ms) else {
            self.cancel();
            return false;
        };
        active.expires_ms = expiry;
        true
    }

    /// Forget search filters, typed hint prefix, and any pending selection.
    /// The already-verified name-free layout stays in the same live scope.
    pub fn restore_ordinary_labels(&mut self, scope: Scope, now_ms: u64) -> Result<(), Failure> {
        self.selected = None;
        if !self.touch(scope, now_ms) {
            return Err(Failure::Stale);
        }
        let active = self.active.as_mut().ok_or(Failure::Stale)?;
        match HintSession::new_ergonomic(
            active.snapshot.generation(),
            active
                .snapshot
                .candidates()
                .iter()
                .map(|candidate| candidate.target)
                .collect(),
        ) {
            Ok(session) => {
                active.session = session;
                Ok(())
            }
            Err(error) => {
                self.cancel();
                Err(Failure::InvalidSnapshot(error))
            }
        }
    }

    pub fn snapshot(&self) -> Option<&DiscoverySnapshot> {
        self.active.as_ref().map(|a| &a.snapshot)
    }

    pub fn press(&mut self, key: char, scope: Scope, now_ms: u64) -> Outcome {
        self.invalidate_if_changed(scope, now_ms);
        let Some(active) = &mut self.active else {
            return Outcome::Closed;
        };
        let generation = active.snapshot.generation();
        let outcome = active.session.press(key, generation);
        self.record_outcome(outcome, scope, now_ms)
    }

    /// Select the explicitly focused result without replaying label keystrokes.
    /// The caller must first confirm this ID is visibly focused in the acknowledged
    /// frame. This independently enforces generation, filter, and prefix scope.
    pub fn select_focused(&mut self, id: u64, scope: Scope, now_ms: u64) -> Outcome {
        self.invalidate_if_changed(scope, now_ms);
        let Some(active) = &self.active else {
            return Outcome::Closed;
        };
        let Some(hint) = active.session.visible().find(|hint| hint.target.id == id) else {
            return Outcome::NoMatch;
        };
        self.record_outcome(
            Outcome::Selected {
                target: hint.target,
                generation: active.snapshot.generation(),
            },
            scope,
            now_ms,
        )
    }

    fn record_outcome(&mut self, outcome: Outcome, scope: Scope, now_ms: u64) -> Outcome {
        let Some(active) = &mut self.active else {
            return Outcome::Closed;
        };
        if matches!(outcome, Outcome::Pending | Outcome::Selected { .. }) {
            let Some(expiry) = now_ms.checked_add(active.idle_ms) else {
                self.cancel();
                return Outcome::Closed;
            };
            active.expires_ms = expiry;
        }
        if let Outcome::Selected { target, generation } = outcome {
            let candidate = active
                .snapshot
                .candidates()
                .iter()
                .find(|c| c.target == target)
                .copied();
            self.selected = candidate.map(|candidate| {
                (
                    SelectionToken {
                        worker_epoch: scope.worker_epoch,
                        generation,
                        window: scope.window,
                        candidate,
                    },
                    active.expires_ms,
                )
            });
            self.active = None;
        }
        outcome
    }

    pub fn backspace(&mut self, scope: Scope, now_ms: u64) -> Outcome {
        self.invalidate_if_changed(scope, now_ms);
        let Some(active) = &mut self.active else {
            return Outcome::Closed;
        };
        let Some(expiry) = now_ms.checked_add(active.idle_ms) else {
            self.cancel();
            return Outcome::Closed;
        };
        active.expires_ms = expiry;
        active.session.backspace()
    }

    pub fn selection(&self) -> Option<SelectionToken> {
        self.selected.map(|(token, _)| token)
    }

    /// Bind a point-resolution reply to the exact visible selection. An
    /// invalid reply consumes that selection; a late reply cannot consume a
    /// newer one. A receiving backend still needs its native verification.
    pub fn apply_provider_resolution(
        &mut self,
        requested: SelectionToken,
        resolved: SelectionToken,
        scope: Scope,
        now_ms: u64,
    ) -> bool {
        if self.selection() != Some(requested) {
            return false;
        }
        self.invalidate_if_changed(scope, now_ms);
        let Some((original, expiry)) = self.selected.take() else {
            return false;
        };
        if !original.matches_provider_resolution(resolved) {
            return false;
        }
        self.selected = Some((resolved, expiry));
        true
    }

    /// One-shot correlation of a native verifier response. The verifier
    /// must independently check the live target, scope, point and policy.
    /// Equality here alone is not authorization to dispatch input.
    pub fn take_verified(
        &mut self,
        requested: SelectionToken,
        scope: Scope,
        now_ms: u64,
        observed: Option<SelectionToken>,
    ) -> Option<SelectionToken> {
        if self.selection()? != requested {
            return None;
        }
        self.invalidate_if_changed(scope, now_ms);
        let (token, _) = self.selected.take()?;
        (token.candidate.point_origin != super::snapshot::PointOrigin::NeedsProviderPoint
            && observed == Some(token))
        .then_some(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rect;
    use crate::hints::Target;
    use crate::hints::snapshot::{Candidate, CoordinateSpace, Monitor, PointOrigin, SemanticRole};

    const SCOPE: Scope = Scope {
        worker_epoch: 3,
        window: WindowIdentity {
            token: 42,
            process_id: 8,
            process_creation: 12,
            revision: 1,
        },
    };
    const CANDIDATE: Candidate = Candidate {
        target: Target {
            id: 1,
            bounds: Rect {
                x: -100,
                y: 10,
                width: 20,
                height: 20,
            },
        },
        point: (-90, 20),
        point_origin: PointOrigin::InferredCenter,
        role: SemanticRole::Edit,
        is_password: true,
    };

    fn snapshot(request: Request, scope: Scope) -> DiscoverySnapshot {
        DiscoverySnapshot::new(
            scope.worker_epoch,
            request.generation(),
            scope.window,
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(-200, 0, 200, 200),
                scale_percent: 100,
            }],
            vec![CANDIDATE],
        )
        .unwrap()
    }

    fn saved_board_snapshot(
        request: Request,
        scope: Scope,
        id: u64,
        partial: bool,
    ) -> DiscoverySnapshot {
        let reference = snapshot(request, scope);
        let candidate = Candidate {
            target: Target {
                id,
                ..CANDIDATE.target
            },
            is_password: false,
            role: SemanticRole::Button,
            point_origin: PointOrigin::ProviderPoint,
            ..CANDIDATE
        };
        DiscoverySnapshot::new(
            scope.worker_epoch,
            request.generation(),
            scope.window,
            reference.coordinate_space(),
            reference.monitors().to_vec(),
            vec![candidate],
        )
        .unwrap()
        .with_truncated(partial)
    }

    #[test]
    fn spatial_keyboard_tour_still_needs_a_separate_current_selection() {
        use super::super::presentation::semantic_frame;
        let mut controller = Controller::default();
        let request = controller.begin(SCOPE, 0, 500, 10_000).unwrap();
        let first_snapshot = snapshot(request, SCOPE);
        controller
            .accept(request, SCOPE, 1, first_snapshot)
            .unwrap();
        let mut frame =
            semantic_frame(controller.visible(), &[Rect::new(-200, 0, 600, 400)], false).unwrap();

        let id = frame.step_spatial(false).unwrap();
        assert!(frame.focus(id));
        assert_eq!(frame.focused_target(), Some(CANDIDATE.target.id));
        assert!(controller.selection().is_none()); // Highlight is not an action.
        assert!(!frame.focus(999)); // An unpainted ID never replaces visible focus.
        assert_eq!(controller.select_focused(999, SCOPE, 2), Outcome::NoMatch);
        assert!(controller.selection().is_none());

        let mut changed = SCOPE;
        changed.window.revision += 1;
        assert_eq!(controller.select_focused(id, changed, 3), Outcome::Closed);
        assert!(controller.selection().is_none());

        let request = controller.begin(SCOPE, 4, 500, 10_000).unwrap();
        let new_snapshot = snapshot(request, SCOPE);
        controller.accept(request, SCOPE, 5, new_snapshot).unwrap();
        assert!(matches!(controller.select_focused(id, SCOPE, 6),
            Outcome::Selected { generation, target } if generation == request.generation() && target.id == id));
        assert_eq!(
            controller.selection().unwrap().generation,
            request.generation()
        );
    }

    #[test]
    fn restoring_ordinary_labels_clears_filters_and_previously_selected_token() {
        let mut controller = Controller::default();
        let request = controller.begin(SCOPE, 0, 500, 100).unwrap();
        let draft = snapshot(request, SCOPE);
        let mut candidates = vec![CANDIDATE];
        let mut other = CANDIDATE;
        other.target.id = 2;
        other.target.bounds.x += 40;
        other.point.0 += 40;
        candidates.push(other);
        let layout = DiscoverySnapshot::new(
            SCOPE.worker_epoch,
            request.generation(),
            SCOPE.window,
            draft.coordinate_space(),
            draft.monitors().to_vec(),
            candidates,
        )
        .unwrap();
        controller.accept(request, SCOPE, 1, layout).unwrap();
        let all: Vec<_> = controller.visible().map(|hint| hint.target.id).collect();
        assert_eq!(all.len(), 2);
        assert!(controller.filter(&[other.target.id], SCOPE, 2));
        assert_eq!(
            controller
                .visible()
                .map(|hint| hint.target.id)
                .collect::<Vec<_>>(),
            [other.target.id],
        );
        assert_eq!(
            controller.select_focused(CANDIDATE.target.id, SCOPE, 3),
            Outcome::NoMatch,
        );
        controller.restore_ordinary_labels(SCOPE, 4).unwrap();
        assert_eq!(
            controller
                .visible()
                .map(|hint| hint.target.id)
                .collect::<Vec<_>>(),
            all,
        );
        assert!(controller.selection().is_none());
        assert_eq!(
            controller.snapshot().unwrap().generation(),
            request.generation()
        );
        assert!(matches!(
            controller.select_focused(CANDIDATE.target.id, SCOPE, 5),
            Outcome::Selected { .. }
        ));
        assert!(controller.selection().is_some());
        // A selected generation has already been consumed. Do not recreate
        // it, even when the window is the same, or retain its one-shot token.
        assert_eq!(
            controller.restore_ordinary_labels(SCOPE, 6),
            Err(Failure::Stale)
        );
        assert!(controller.selection().is_none());
        assert_eq!(controller.visible().count(), 0);
    }

    #[test]
    fn restoring_labels_cannot_revive_an_expired_or_replaced_foreground() {
        let changed = Scope {
            window: WindowIdentity {
                revision: SCOPE.window.revision + 1,
                ..SCOPE.window
            },
            ..SCOPE
        };
        for (scope, when) in [(changed, 2), (SCOPE, 101)] {
            let mut controller = Controller::default();
            let request = controller.begin(SCOPE, 0, 50, 100).unwrap();
            controller
                .accept(request, SCOPE, 1, snapshot(request, SCOPE))
                .unwrap();
            assert_eq!(
                controller.restore_ordinary_labels(scope, when),
                Err(Failure::Stale)
            );
            assert!(controller.snapshot().is_none());
            assert!(controller.selection().is_none());
            assert_eq!(controller.visible().count(), 0);
        }
    }

    #[test]
    fn persisted_label_e2e_uses_only_current_id_after_relaunch_and_edit() {
        use crate::hints::alias_book::{
            AliasBook, AppScope, FreshGeneration, Observation, ObservedSelector, Survey,
        };

        let profile = tempfile::tempdir().unwrap();
        let path = profile.path().join("semantic-aliases.toml");
        let scope = AppScope::new(
            "Example.Editor_publisher!App",
            "windows-user",
            "Example.Editor_2.1.0.0_x64__publisher",
        )
        .unwrap();
        let document = |label: &str| {
            format!(
                r#"version = 1
[[labels]]
scope = {{ app = "Example.Editor_publisher!App", profile = "windows-user", build = "Example.Editor_2.1.0.0_x64__publisher" }}
route = ["MainPanel", "SaveButton"]
role = "button"
label = "{label}"
"#
            )
        };
        for (session_id, target, expected) in [(1, 7, "sd"), (2, 89, "sd"), (3, 211, "gl")] {
            if session_id != 2 {
                std::fs::write(&path, document(expected)).unwrap();
            }
            let saved = AliasBook::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let window = Scope {
                worker_epoch: session_id,
                window: WindowIdentity {
                    token: 500 + session_id,
                    process_creation: 12 + session_id,
                    ..SCOPE.window
                },
            };
            let mut controller = Controller::default();
            let request = controller.begin(window, 0, 10, 100).unwrap();
            let snapshot = saved_board_snapshot(request, window, target, false);
            let suggestions = saved
                .suggest(
                    FreshGeneration {
                        worker_epoch: window.worker_epoch,
                        generation: request.generation(),
                        window: window.window,
                    },
                    &Survey {
                        scope: &scope,
                        snapshot: &snapshot,
                        complete: true,
                        observations: &[Observation {
                            target_id: target,
                            selector: ObservedSelector::AppOwnedRoute(&["MainPanel", "SaveButton"]),
                            explicitly_unprotected: true,
                        }],
                    },
                )
                .unwrap();
            assert_eq!(suggestions.labels, [(target, expected)]);
            controller.accept(request, window, 1, snapshot).unwrap();
            assert_ne!(controller.visible().next().unwrap().label, expected);
            controller
                .open_saved_labels(window, 2, &suggestions.labels)
                .unwrap();
            assert!(controller.selection().is_none());
            assert_eq!(controller.visible().next().unwrap().label, expected);
            let mut keys = expected.chars();
            assert_eq!(
                controller.press(keys.next().unwrap(), window, 3),
                Outcome::Pending
            );
            assert!(matches!(controller.press(keys.next().unwrap(), window, 4),
                Outcome::Selected { target: selected, .. } if selected.id == target));
            let request_token = controller.selection().unwrap();
            assert_eq!(request_token.window, window.window);
            // Same saved label in a changed foreground never authorizes input.
            let foreign = Scope {
                window: WindowIdentity {
                    revision: window.window.revision + 1,
                    ..window.window
                },
                ..window
            };
            assert!(
                controller
                    .take_verified(request_token, foreign, 5, Some(request_token))
                    .is_none()
            );
            assert!(
                controller
                    .take_verified(request_token, window, 6, Some(request_token))
                    .is_none()
            );
        }
    }

    #[test]
    fn stale_incomplete_protected_and_extra_saved_labels_destroy_the_pending_board() {
        for scenario in 0..5 {
            let mut c = Controller::default();
            let request = c.begin(SCOPE, 0, 10, 100).unwrap();
            let snapshot = if scenario == 0 {
                snapshot(request, SCOPE) // protected/inferred point
            } else {
                saved_board_snapshot(request, SCOPE, 1, scenario == 1)
            };
            c.accept(request, SCOPE, 1, snapshot).unwrap();
            let scope = if scenario == 2 {
                Scope {
                    worker_epoch: SCOPE.worker_epoch + 1,
                    ..SCOPE
                }
            } else {
                SCOPE
            };
            let rule = if scenario == 3 {
                (42, "sd")
            } else if scenario == 4 {
                (1, "not-a-label")
            } else {
                (1, "sd")
            };
            assert!(
                c.open_saved_labels(scope, 2, &[rule]).is_err(),
                "{scenario}"
            );
            assert!(c.snapshot().is_none());
            assert!(c.selection().is_none());
        }
    }

    fn select(c: &mut Controller, time: u64) -> SelectionToken {
        let r = c.begin(SCOPE, time, 10, 100).unwrap();
        c.accept(r, SCOPE, time + 1, snapshot(r, SCOPE)).unwrap();
        assert!(matches!(
            c.press('a', SCOPE, time + 2),
            Outcome::Selected { .. }
        ));
        c.selection().unwrap()
    }

    #[test]
    fn empty_search_can_restore_existing_labels_but_not_in_a_new_scope() {
        let mut controller = Controller::default();
        let req = controller.begin(SCOPE, 0, 10, 100).unwrap();
        controller
            .accept(req, SCOPE, 1, snapshot(req, SCOPE))
            .unwrap();
        let initial = controller.visible().cloned().collect::<Vec<_>>();

        assert!(controller.filter(&[], SCOPE, 2));
        assert_eq!(controller.press('a', SCOPE, 3), Outcome::NoMatch);
        assert!(controller.selection().is_none());
        assert!(controller.filter(&[CANDIDATE.target.id], SCOPE, 4));
        assert_eq!(controller.visible().cloned().collect::<Vec<_>>(), initial);

        assert!(controller.filter(&[], SCOPE, 5));
        assert!(!controller.filter(
            &[CANDIDATE.target.id],
            Scope {
                worker_epoch: SCOPE.worker_epoch + 1,
                ..SCOPE
            },
            6
        ));
        assert!(controller.snapshot().is_none());
        assert!(controller.selection().is_none());
    }

    #[test]
    fn focused_selection_requires_filter_scope_and_matching_one_shot_native_reply() {
        let mut c = Controller::default();
        let request = c.begin(SCOPE, 0, 10, 100).unwrap();
        c.accept(request, SCOPE, 1, snapshot(request, SCOPE))
            .unwrap();
        assert!(c.filter(&[], SCOPE, 2));
        assert_eq!(
            c.select_focused(CANDIDATE.target.id, SCOPE, 3),
            Outcome::NoMatch
        );
        assert!(c.selection().is_none());
        assert!(c.filter(&[CANDIDATE.target.id], SCOPE, 4));
        assert_eq!(c.select_focused(901, SCOPE, 5), Outcome::NoMatch);
        assert!(matches!(
            c.select_focused(CANDIDATE.target.id, SCOPE, 6),
            Outcome::Selected { .. }
        ));
        let token = c.selection().unwrap();
        assert_eq!(token.candidate, CANDIDATE);
        assert_eq!(c.take_verified(token, SCOPE, 7, Some(token)), Some(token));
        assert_eq!(c.take_verified(token, SCOPE, 8, Some(token)), None);

        for (changed, began_at, choose_at) in [
            (
                Scope {
                    worker_epoch: SCOPE.worker_epoch + 1,
                    ..SCOPE
                },
                10,
                12,
            ),
            (SCOPE, 20, 200),
        ] {
            let request = c.begin(SCOPE, began_at, 10, 100).unwrap();
            c.accept(request, SCOPE, began_at + 1, snapshot(request, SCOPE))
                .unwrap();
            assert_eq!(
                c.select_focused(CANDIDATE.target.id, changed, choose_at),
                Outcome::Closed
            );
            assert!(c.selection().is_none());
        }
    }

    #[test]
    fn continuing_a_session_never_recovers_or_replays_a_consumed_label() {
        let mut control = Controller::default();
        let first = select(&mut control, 0);
        assert_eq!(
            control.take_verified(first, SCOPE, 3, Some(first)),
            Some(first)
        );
        let fresh = control.begin(SCOPE, 4, 10, 100).unwrap();
        assert_eq!(control.press('a', SCOPE, 5), Outcome::Closed);
        assert!(control.selection().is_none());
        control
            .accept(fresh, SCOPE, 6, snapshot(fresh, SCOPE))
            .unwrap();
        assert!(matches!(
            control.press('a', SCOPE, 7),
            Outcome::Selected { .. }
        ));
        let current = control.selection().unwrap();
        assert_ne!(current.generation, first.generation);
        assert_eq!(current.candidate, first.candidate);
        assert_eq!(control.take_verified(current, SCOPE, 8, Some(first)), None);
        assert!(control.selection().is_none());
    }

    #[test]
    fn late_scan_does_not_replace_new_generation() {
        let mut c = Controller::default();
        let old = c.begin(SCOPE, 0, 10, 100).unwrap();
        let new = c.begin(SCOPE, 1, 10, 100).unwrap();
        assert_eq!(
            c.accept(old, SCOPE, 2, snapshot(old, SCOPE)),
            Err(Failure::Stale)
        );
        c.accept(new, SCOPE, 3, snapshot(new, SCOPE)).unwrap();
        assert_eq!(c.visible().count(), 1);
    }

    #[test]
    fn independent_revision_correlation_rejects_changed_local_scope() {
        let mut c = Controller::default();
        let worker = Scope {
            window: WindowIdentity {
                revision: 42,
                ..SCOPE.window
            },
            ..SCOPE
        };
        let request = c.begin(SCOPE, 0, 10, 100).unwrap();
        c.accept_correlated(request, SCOPE, worker, 1, snapshot(request, worker))
            .unwrap();
        assert!(matches!(c.press('a', worker, 2), Outcome::Selected { .. }));
        assert_eq!(c.selection().unwrap().window, worker.window);
        let request = c.begin(SCOPE, 3, 10, 100).unwrap();
        let changed = Scope {
            window: WindowIdentity {
                revision: 2,
                ..SCOPE.window
            },
            ..SCOPE
        };
        assert_eq!(
            c.accept_correlated(request, changed, worker, 4, snapshot(request, worker)),
            Err(Failure::Stale)
        );
        assert_eq!(c.visible().count(), 0);
    }

    #[test]
    fn cancellation_and_discovery_deadline_discard_reply() {
        let mut c = Controller::default();
        let r = c.begin(SCOPE, 0, 10, 100).unwrap();
        c.cancel();
        assert_eq!(
            c.accept(r, SCOPE, 1, snapshot(r, SCOPE)),
            Err(Failure::Stale)
        );
        let r = c.begin(SCOPE, 1, 10, 100).unwrap();
        assert_eq!(
            c.accept(r, SCOPE, 11, snapshot(r, SCOPE)),
            Err(Failure::Expired)
        );
    }

    #[test]
    fn query_touch_renews_idle_but_never_revives_stale_scope() {
        let mut c = Controller::default();
        let request = c.begin(SCOPE, 0, 10, 100).unwrap();
        c.accept(request, SCOPE, 1, snapshot(request, SCOPE))
            .unwrap();
        assert!(c.touch(SCOPE, 90));
        assert!(c.touch(SCOPE, 180));
        assert!(c.selection().is_none());
        assert_eq!(c.visible().count(), 1);
        assert!(!c.touch(SCOPE, 280));
        assert!(c.snapshot().is_none());
        let request = c.begin(SCOPE, 281, 10, 100).unwrap();
        c.accept(request, SCOPE, 282, snapshot(request, SCOPE))
            .unwrap();
        let changed = Scope {
            worker_epoch: 4,
            ..SCOPE
        };
        assert!(!c.touch(changed, 283));
        assert!(c.snapshot().is_none());
    }

    #[test]
    fn human_selection_lasts_beyond_discovery_deadline() {
        let mut c = Controller::default();
        let r = c.begin(SCOPE, 0, 10, 100).unwrap();
        c.accept(r, SCOPE, 9, snapshot(r, SCOPE)).unwrap();
        assert!(matches!(c.press('a', SCOPE, 50), Outcome::Selected { .. }));
        assert_eq!(c.selection().unwrap().candidate, CANDIDATE);
    }

    #[test]
    fn scope_and_worker_epoch_invalidate_even_same_window() {
        let mut c = Controller::default();
        let r = c.begin(SCOPE, 0, 10, 100).unwrap();
        let other = Scope {
            worker_epoch: 4,
            ..SCOPE
        };
        assert_eq!(
            c.accept(r, SCOPE, 1, snapshot(r, other)),
            Err(Failure::Stale)
        );
        let token = select(&mut c, 2);
        let changed = Scope {
            window: WindowIdentity {
                revision: 2,
                ..SCOPE.window
            },
            ..SCOPE
        };
        assert_eq!(c.take_verified(token, changed, 5, Some(token)), None);
    }

    #[test]
    fn selection_is_one_shot_and_preserves_point_provenance() {
        let mut c = Controller::default();
        let token = select(&mut c, 0);
        assert_eq!(token.candidate, CANDIDATE);
        assert_eq!(c.take_verified(token, SCOPE, 3, Some(token)), Some(token));
        assert_eq!(c.take_verified(token, SCOPE, 4, Some(token)), None);
        let token = select(&mut c, 5);
        let changed = SelectionToken {
            candidate: Candidate {
                point: (-89, 20),
                ..token.candidate
            },
            ..token
        };
        assert_eq!(c.take_verified(token, SCOPE, 8, Some(changed)), None);
        assert_eq!(c.selection(), None);
    }

    fn select_unresolved(c: &mut Controller, now: u64) -> SelectionToken {
        let r = c.begin(SCOPE, now, 10, 100).unwrap();
        let snap = DiscoverySnapshot::new(
            SCOPE.worker_epoch,
            r.generation(),
            SCOPE.window,
            CoordinateSpace::WindowsPhysicalPixels,
            snapshot(r, SCOPE).monitors().to_vec(),
            vec![Candidate {
                point_origin: PointOrigin::NeedsProviderPoint,
                ..CANDIDATE
            }],
        )
        .unwrap();
        c.accept(r, SCOPE, now + 1, snap).unwrap();
        assert!(matches!(
            c.press('a', SCOPE, now + 2),
            Outcome::Selected { .. }
        ));
        c.selection().unwrap()
    }

    #[test]
    fn deferred_layout_cannot_verify_and_resolution_needs_a_fresh_exact_check() {
        let mut c = Controller::default();
        let layout = select_unresolved(&mut c, 0);
        assert_eq!(c.take_verified(layout, SCOPE, 3, Some(layout)), None);
        let layout = select_unresolved(&mut c, 4);
        let upgraded = layout.provider_resolution((-89, 21)).unwrap();
        assert!(c.apply_provider_resolution(layout, upgraded, SCOPE, 7));
        assert!(!c.apply_provider_resolution(layout, upgraded, SCOPE, 8));
        assert_eq!(c.take_verified(layout, SCOPE, 9, Some(layout)), None);
        assert_eq!(
            c.take_verified(upgraded, SCOPE, 9, Some(upgraded)),
            Some(upgraded)
        );
        assert_eq!(c.take_verified(upgraded, SCOPE, 10, Some(upgraded)), None);
    }

    #[test]
    fn deferred_resolution_rejects_scope_role_geometry_or_coordinate_changes() {
        let invalid: [fn(&mut SelectionToken); 9] = [
            |t: &mut SelectionToken| t.generation += 1,
            |t: &mut SelectionToken| t.worker_epoch += 1,
            |t: &mut SelectionToken| t.window.revision += 1,
            |t: &mut SelectionToken| t.candidate.target.id += 1,
            |t: &mut SelectionToken| t.candidate.role = SemanticRole::Button,
            |t: &mut SelectionToken| t.candidate.is_password = !t.candidate.is_password,
            |t: &mut SelectionToken| t.candidate.target.bounds.x -= 1,
            |t: &mut SelectionToken| t.candidate.point = (-101, 21),
            |t: &mut SelectionToken| t.candidate.point_origin = PointOrigin::InferredCenter,
        ];
        for bad in invalid {
            let mut c = Controller::default();
            let layout = select_unresolved(&mut c, 0);
            let mut upgraded = layout.provider_resolution((-89, 21)).unwrap();
            bad(&mut upgraded);
            assert!(!c.apply_provider_resolution(layout, upgraded, SCOPE, 3));
            assert_eq!(c.selection(), None);
        }
        let mut c = Controller::default();
        let layout = select_unresolved(&mut c, 0);
        let upgraded = layout.provider_resolution((-89, 21)).unwrap();
        let newer = select_unresolved(&mut c, 4);
        assert!(!c.apply_provider_resolution(layout, upgraded, SCOPE, 7));
        assert_eq!(c.selection(), Some(newer));
        let mut changed = SCOPE;
        changed.window.revision += 1;
        assert!(!c.apply_provider_resolution(
            newer,
            newer.provider_resolution((-89, 21)).unwrap(),
            changed,
            8
        ));
        assert_eq!(c.selection(), None);
    }

    #[test]
    fn partial_snapshot_remains_selectable_but_requires_matching_verification() {
        let mut c = Controller::default();
        for (start, verified) in [(0, false), (4, true)] {
            let r = c.begin(SCOPE, start, 10, 100).unwrap();
            c.accept(r, SCOPE, start + 1, snapshot(r, SCOPE).with_truncated(true))
                .unwrap();
            assert!(c.snapshot().unwrap().truncated());
            assert!(matches!(
                c.press('a', SCOPE, start + 2),
                Outcome::Selected { .. }
            ));
            let token = c.selection().unwrap();
            let expected = verified.then_some(token);
            assert_eq!(c.take_verified(token, SCOPE, start + 3, expected), expected);
            assert_eq!(c.selection(), None);
        }
    }

    #[test]
    fn cancellation_during_verification_rejects_late_matching_reply() {
        let mut c = Controller::default();
        let old = select(&mut c, 0);
        c.cancel();
        assert_eq!(c.take_verified(old, SCOPE, 3, Some(old)), None);
        assert_eq!(c.selection(), None);
        assert_eq!(c.visible().count(), 0);
        let fresh = select(&mut c, 4);
        assert_eq!(c.take_verified(old, SCOPE, 7, Some(old)), None);
        assert_eq!(c.selection(), Some(fresh));
        assert_eq!(c.take_verified(fresh, SCOPE, 8, Some(fresh)), Some(fresh));
    }

    #[test]
    fn old_validation_does_not_consume_new_selection() {
        let mut c = Controller::default();
        let old = select(&mut c, 0);
        let new = select(&mut c, 3);
        assert_eq!(c.take_verified(old, SCOPE, 6, Some(old)), None);
        assert_eq!(c.take_verified(new, SCOPE, 6, Some(new)), Some(new));
    }

    #[test]
    fn backwards_clock_and_idle_expiry_fail_closed() {
        let mut c = Controller::default();
        let token = select(&mut c, 0);
        assert_eq!(c.take_verified(token, SCOPE, 1, Some(token)), None);
        assert_eq!(c.begin(SCOPE, 1, 10, 100), Err(Failure::ClockReversed));
        let token = select(&mut c, 3);
        assert_eq!(c.take_verified(token, SCOPE, 105, Some(token)), None);
        assert_eq!(c.begin(SCOPE, u64::MAX, 1, 100), Err(Failure::Exhausted));
        assert_eq!(c.begin(SCOPE, u64::MAX, 1, 0), Err(Failure::InvalidScope));
    }
}
