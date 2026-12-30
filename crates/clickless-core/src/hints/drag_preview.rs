//! Select both visible targets before any native work. This module is a
//! read-only preview boundary and deliberately cannot produce mouse actions.
use super::lifecycle::{Controller, Scope};
use super::snapshot::{CoordinateSpace, PointOrigin, SelectionToken};

const SELECTION_BUDGET_MS: u64 = 20_000;
const VERIFICATION_BUDGET_MS: u64 = 500;
const MAX_PREVIEW_SPAN_PX: u64 = 4096;

/// The native caller must independently obtain these observations. An input
/// revision includes pointer motion and physical button transitions, so
/// movement away and back or a down/up between samples is detectable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewObservation {
    pub scope: Scope,
    pub now_ms: u64,
    pub pointer: (i64, i64),
    pub input_revision: u64,
    pub buttons_clear: bool,
    pub overlay_visible: bool,
}

/// Testable contract for a freshly checked target. Equality or an inferred
/// coordinate alone is not the required native hit and occlusion evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetWitness {
    pub preview_id: u64,
    pub token: SelectionToken,
    pub checked_ms: u64,
    pub exact_visible_native_hit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PairVerificationRequest {
    pub preview_id: u64,
    pub origin: SelectionToken,
    pub destination: SelectionToken,
    pub fresh_after_ms: u64,
    pub deadline_ms: u64,
}

/// Intentional terminal result: IDs only, no pointer path or output authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewOnly {
    pub origin_id: u64,
    pub destination_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewError {
    WrongStage,
    UnavailableBoard,
    IdentityChanged,
    InputChanged,
    OverlayState,
    Expired,
    Unverified,
    OutOfRange,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Origin,
    Destination(SelectionToken),
    Confirm(SelectionToken, SelectionToken),
    AwaitHide(SelectionToken, SelectionToken, u64),
    Verify(PairVerificationRequest),
    Closed,
}

/// This draft never consumes or creates Controller's real selection. It
/// must NOT be connected to the input backend; it has no release guard.
#[derive(Debug)]
pub struct DragPreview {
    stage: Stage,
    initial: PreviewObservation,
    generation: u64,
    preview_id: u64,
    now_ms: u64,
    expires_ms: u64,
}

impl DragPreview {
    /// A future native coordinator must issue a non-reused ID per preview,
    /// even when it reopens the same painted generation after Escape.
    pub fn start(
        controller: &mut Controller,
        preview_id: u64,
        obs: PreviewObservation,
    ) -> Result<Self, PreviewError> {
        controller.invalidate_if_changed(obs.scope, obs.now_ms);
        let snapshot = controller
            .snapshot()
            .ok_or(PreviewError::UnavailableBoard)?;
        if preview_id == 0
            || snapshot.coordinate_space() != CoordinateSpace::WindowsPhysicalPixels
            || snapshot.worker_epoch() != obs.scope.worker_epoch
            || snapshot.window() != obs.scope.window
            || snapshot.truncated()
            || controller.selection().is_some()
        {
            return Err(PreviewError::UnavailableBoard);
        }
        if !obs.overlay_visible || !obs.buttons_clear {
            return Err(PreviewError::InputChanged);
        }
        Ok(Self {
            stage: Stage::Origin,
            initial: obs,
            generation: snapshot.generation(),
            preview_id,
            now_ms: obs.now_ms,
            expires_ms: obs
                .now_ms
                .checked_add(SELECTION_BUDGET_MS)
                .ok_or(PreviewError::Expired)?,
        })
    }

    pub fn cancel(&mut self) {
        self.stage = Stage::Closed;
    }

    fn checked(
        &mut self,
        obs: PreviewObservation,
        overlay_visible: bool,
    ) -> Result<(), PreviewError> {
        let error = if matches!(self.stage, Stage::Closed) {
            Some(PreviewError::WrongStage)
        } else if obs.scope != self.initial.scope {
            Some(PreviewError::IdentityChanged)
        } else if obs.now_ms < self.now_ms || obs.now_ms >= self.expires_ms {
            Some(PreviewError::Expired)
        } else if !obs.buttons_clear
            || (obs.pointer, obs.input_revision)
                != (self.initial.pointer, self.initial.input_revision)
        {
            Some(PreviewError::InputChanged)
        } else if obs.overlay_visible != overlay_visible {
            Some(PreviewError::OverlayState)
        } else {
            None
        };
        if let Some(error) = error {
            self.cancel();
            return Err(error);
        }
        self.now_ms = obs.now_ms;
        Ok(())
    }

    /// Caller supplies the acknowledged frame's *focused* ID, never an
    /// arbitrary cursor coordinate. This rechecks that the ID is still on
    /// the same filtered board without overwriting Controller's selection.
    pub fn record_focused(
        &mut self,
        controller: &mut Controller,
        focused: u64,
        obs: PreviewObservation,
    ) -> Result<(), PreviewError> {
        self.checked(obs, true)?;
        let result = (|| {
            controller.invalidate_if_changed(obs.scope, obs.now_ms);
            let snapshot = controller
                .snapshot()
                .ok_or(PreviewError::UnavailableBoard)?;
            let candidate = snapshot
                .candidates()
                .iter()
                .copied()
                .find(|candidate| {
                    snapshot.generation() == self.generation
                        && candidate.target.id == focused
                        && controller
                            .visible()
                            .any(|hint| hint.target == candidate.target)
                        && candidate.has_ordinary_layout()
                        && !candidate.prohibits_future_name_index()
                })
                .ok_or(PreviewError::UnavailableBoard)?;
            let picked = SelectionToken {
                worker_epoch: obs.scope.worker_epoch,
                generation: self.generation,
                window: obs.scope.window,
                candidate,
            };
            self.stage = match self.stage {
                Stage::Origin => Stage::Destination(picked),
                Stage::Destination(origin) if origin.candidate.target.id != focused => {
                    Stage::Confirm(origin, picked)
                }
                _ => return Err(PreviewError::WrongStage),
            };
            Ok(())
        })();
        if result.is_err() {
            self.cancel();
        }
        result
    }

    /// Explicit confirmation after both selections. Caller must hide the
    /// actual overlay successfully before requesting any fresh native proof.
    pub fn confirm(&mut self, obs: PreviewObservation) -> Result<(), PreviewError> {
        self.checked(obs, true)?;
        let Stage::Confirm(origin, destination) = self.stage else {
            self.cancel();
            return Err(PreviewError::WrongStage);
        };
        let Some(until) = obs.now_ms.checked_add(VERIFICATION_BUDGET_MS) else {
            self.cancel();
            return Err(PreviewError::Expired);
        };
        self.stage = Stage::AwaitHide(origin, destination, until.min(self.expires_ms));
        Ok(())
    }

    pub fn after_hidden(
        &mut self,
        obs: PreviewObservation,
    ) -> Result<PairVerificationRequest, PreviewError> {
        self.checked(obs, false)?;
        let Stage::AwaitHide(origin, destination, deadline_ms) = self.stage else {
            self.cancel();
            return Err(PreviewError::WrongStage);
        };
        if obs.now_ms >= deadline_ms {
            self.cancel();
            return Err(PreviewError::Expired);
        }
        let request = PairVerificationRequest {
            preview_id: self.preview_id,
            origin,
            destination,
            fresh_after_ms: obs.now_ms,
            deadline_ms,
        };
        self.stage = Stage::Verify(request);
        Ok(request)
    }

    /// One-shot completion. Refused, stale, clipped, ambiguous or missing
    /// evidence cannot be retried under the same preview. No pointer output.
    pub fn finish(
        &mut self,
        request: PairVerificationRequest,
        obs: PreviewObservation,
        origin: Option<TargetWitness>,
        destination: Option<TargetWitness>,
        min_span_px: u64,
    ) -> Result<PreviewOnly, PreviewError> {
        self.checked(obs, false)?;
        let stage = self.stage;
        self.cancel();
        if !matches!(stage, Stage::Verify(expected) if request == expected) {
            return Err(PreviewError::WrongStage);
        }
        if obs.now_ms >= request.deadline_ms {
            return Err(PreviewError::Expired);
        }
        let checked = |expected: SelectionToken, reported: Option<TargetWitness>| {
            let reported = reported.ok_or(PreviewError::Unverified)?;
            if reported.preview_id != request.preview_id
                || !reported.exact_visible_native_hit
                || !(request.fresh_after_ms..=obs.now_ms).contains(&reported.checked_ms)
                || reported.token.candidate.point_origin != PointOrigin::ProviderPoint
                || !(reported.token == expected
                    || expected.matches_provider_resolution(reported.token))
            {
                return Err(PreviewError::Unverified);
            }
            Ok(reported.token.candidate.point)
        };
        let from = checked(request.origin, origin)?;
        let to = checked(request.destination, destination)?;
        let dx = from.0.abs_diff(to.0);
        let dy = from.1.abs_diff(to.1);
        if !(1..=MAX_PREVIEW_SPAN_PX).contains(&min_span_px)
            || dx.max(dy) < min_span_px
            || dx
                .checked_add(dy)
                .is_none_or(|span| span > MAX_PREVIEW_SPAN_PX)
        {
            return Err(PreviewError::OutOfRange);
        }
        Ok(PreviewOnly {
            origin_id: request.origin.candidate.target.id,
            destination_id: request.destination.candidate.target.id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rect;
    use crate::hints::Target;
    use crate::hints::snapshot::{
        Candidate, DiscoverySnapshot, Monitor, SemanticRole, WindowIdentity,
    };

    const SCOPE: Scope = Scope {
        worker_epoch: 3,
        window: WindowIdentity {
            token: 1,
            process_id: 22,
            process_creation: 33,
            revision: 4,
        },
    };

    fn obs(now_ms: u64, overlay_visible: bool) -> PreviewObservation {
        PreviewObservation {
            scope: SCOPE,
            now_ms,
            overlay_visible,
            buttons_clear: true,
            pointer: (5, 7),
            input_revision: 15,
        }
    }

    fn candidate(id: u64, x: i64, origin: PointOrigin) -> Candidate {
        Candidate {
            target: Target {
                id,
                bounds: Rect::new(x, 30, 16, 20),
            },
            point: (x + 8, 40),
            point_origin: origin,
            role: SemanticRole::Button,
            is_password: false,
        }
    }

    fn board(destination_x: i64) -> Controller {
        let mut controller = Controller::default();
        let request = controller.begin(SCOPE, 0, 500, 30_000).unwrap();
        let snapshot = DiscoverySnapshot::new(
            SCOPE.worker_epoch,
            request.generation(),
            SCOPE.window,
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(-10, 0, 9000, 100),
                scale_percent: 100,
            }],
            vec![
                candidate(1, 20, PointOrigin::ProviderPoint),
                candidate(2, destination_x, PointOrigin::NeedsProviderPoint),
                Candidate {
                    is_password: true,
                    ..candidate(3, 150, PointOrigin::ProviderPoint)
                },
                candidate(4, 180, PointOrigin::InferredCenter),
            ],
        )
        .unwrap();
        controller.accept(request, SCOPE, 1, snapshot).unwrap();
        controller
    }

    fn selected(destination_x: i64) -> (Controller, DragPreview) {
        let mut controller = board(destination_x);
        let mut preview = DragPreview::start(&mut controller, 100, obs(2, true)).unwrap();
        preview
            .record_focused(&mut controller, 1, obs(3, true))
            .unwrap();
        preview
            .record_focused(&mut controller, 2, obs(4, true))
            .unwrap();
        assert!(controller.selection().is_none());
        assert_eq!(controller.visible().count(), 4);
        (controller, preview)
    }

    fn requested(destination_x: i64) -> (DragPreview, PairVerificationRequest) {
        let (_, mut preview) = selected(destination_x);
        preview.confirm(obs(5, true)).unwrap();
        let request = preview.after_hidden(obs(6, false)).unwrap();
        assert_eq!((request.fresh_after_ms, request.deadline_ms), (6, 505));
        (preview, request)
    }

    fn verified(token: SelectionToken, checked_ms: u64) -> Option<TargetWitness> {
        let token = if token.candidate.point_origin == PointOrigin::ProviderPoint {
            token
        } else {
            token.provider_resolution(token.candidate.point).unwrap()
        };
        Some(TargetWitness {
            preview_id: 100,
            token,
            checked_ms,
            exact_visible_native_hit: true,
        })
    }

    #[test]
    fn both_choices_do_not_arm_controller_and_completion_only_returns_ids() {
        let (mut preview, request) = requested(92);
        assert_eq!(
            preview.finish(
                request,
                obs(10, false),
                verified(request.origin, 7),
                verified(request.destination, 9),
                4
            ),
            Ok(PreviewOnly {
                origin_id: 1,
                destination_id: 2
            })
        );
        assert_eq!(
            preview.finish(
                request,
                obs(11, false),
                verified(request.origin, 7),
                verified(request.destination, 9),
                4
            ),
            Err(PreviewError::WrongStage)
        );
    }

    #[test]
    fn no_second_selection_means_no_confirmation_or_overlay_receipt() {
        let mut controller = board(94);
        let mut preview = DragPreview::start(&mut controller, 100, obs(2, true)).unwrap();
        preview
            .record_focused(&mut controller, 1, obs(3, true))
            .unwrap();
        assert_eq!(preview.confirm(obs(4, true)), Err(PreviewError::WrongStage));
        assert_eq!(
            preview.after_hidden(obs(5, false)),
            Err(PreviewError::WrongStage)
        );
        assert!(controller.selection().is_none());
        let (_, mut preview) = selected(94);
        assert_eq!(
            preview.after_hidden(obs(5, false)),
            Err(PreviewError::WrongStage)
        );
    }

    #[test]
    fn duplicated_filtered_protected_or_inferred_choices_are_rejected() {
        for id in [1, 2, 3, 4] {
            let mut controller = board(92);
            let mut preview = DragPreview::start(&mut controller, 100, obs(2, true)).unwrap();
            preview
                .record_focused(&mut controller, 1, obs(3, true))
                .unwrap();
            if id == 2 {
                assert!(controller.filter(&[1, 3, 4], SCOPE, 4));
            }
            assert!(
                preview
                    .record_focused(&mut controller, id, obs(5, true))
                    .is_err()
            );
            assert_eq!(preview.confirm(obs(6, true)), Err(PreviewError::WrongStage));
            assert!(controller.selection().is_none());
        }
    }

    #[test]
    fn escape_reversal_and_real_pointer_ownership_changes_retire_pair() {
        for failure in [
            PreviewError::WrongStage,
            PreviewError::Expired,
            PreviewError::OverlayState,
            PreviewError::InputChanged,
            PreviewError::IdentityChanged,
        ] {
            let (mut preview, request) = requested(92);
            let mut now = obs(10, false);
            match failure {
                PreviewError::WrongStage => preview.cancel(),
                PreviewError::Expired => now.now_ms = 5,
                PreviewError::OverlayState => now.overlay_visible = true,
                PreviewError::InputChanged => now.input_revision += 1, // motion away and back
                PreviewError::IdentityChanged => now.scope.window.revision += 1,
                _ => unreachable!(),
            }
            assert_eq!(
                preview.finish(
                    request,
                    now,
                    verified(request.origin, 7),
                    verified(request.destination, 9),
                    4
                ),
                Err(failure)
            );
        }
        let (_, mut preview) = selected(92);
        assert_eq!(
            preview.confirm(PreviewObservation {
                buttons_clear: false,
                ..obs(5, true)
            }),
            Err(PreviewError::InputChanged)
        );
    }

    #[test]
    fn overlay_hide_must_complete_before_the_original_confirmation_deadline() {
        let (_, mut preview) = selected(92);
        preview.confirm(obs(5, true)).unwrap();
        assert_eq!(
            preview.after_hidden(obs(505, false)),
            Err(PreviewError::Expired)
        );
        assert_eq!(
            preview.after_hidden(obs(506, false)),
            Err(PreviewError::WrongStage)
        );
        let (_, mut preview) = selected(92);
        preview.confirm(obs(5, true)).unwrap();
        let request = preview.after_hidden(obs(504, false)).unwrap();
        assert_eq!(request.deadline_ms, 505);
        assert_eq!(
            preview.finish(
                request,
                obs(505, false),
                verified(request.origin, 504),
                verified(request.destination, 504),
                4
            ),
            Err(PreviewError::Expired)
        );
    }

    #[test]
    fn both_live_target_witnesses_checked_after_hide_are_required() {
        for index in 0..7 {
            let (mut preview, request) = requested(92);
            let origin = verified(request.origin, 7);
            let mut dest = verified(request.destination, 9).unwrap();
            match index {
                0 => dest.exact_visible_native_hit = false, // obscured or hit is a decoy
                1 => dest.checked_ms = 5,                   // cache from before overlay hid
                2 => dest.checked_ms = 11,                  // clocks disagree
                3 => dest.token.candidate.point_origin = PointOrigin::InferredCenter,
                4 => dest.token.generation += 1, // stale worker/new board
                5 => dest.token.candidate.target.bounds.y += 1, // moved layout
                6 => dest.preview_id -= 1,       // reply from a previously canceled preview
                _ => unreachable!(),
            }
            assert_eq!(
                preview.finish(request, obs(10, false), origin, Some(dest), 4),
                Err(PreviewError::Unverified)
            );
        }
        let (mut preview, request) = requested(92);
        assert_eq!(
            preview.finish(
                request,
                obs(10, false),
                verified(request.origin, 7),
                None,
                4
            ),
            Err(PreviewError::Unverified)
        );
    }

    #[test]
    fn initial_board_rejects_expiry_and_empty_preview_identity() {
        let mut stale = board(92);
        assert!(matches!(
            DragPreview::start(&mut stale, 100, obs(30_001, true)),
            Err(PreviewError::UnavailableBoard)
        ));
        assert!(stale.snapshot().is_none());
        let mut current = board(92);
        assert!(matches!(
            DragPreview::start(&mut current, 0, obs(2, true)),
            Err(PreviewError::UnavailableBoard)
        ));
    }

    #[test]
    fn preview_rejects_same_point_and_work_beyond_bounded_span() {
        for x in [20, 21, 5000] {
            let (mut preview, request) = requested(x);
            assert_eq!(
                preview.finish(
                    request,
                    obs(10, false),
                    verified(request.origin, 7),
                    verified(request.destination, 9),
                    4
                ),
                Err(PreviewError::OutOfRange)
            );
        }
    }
}
