//! Explicit one-shot semantic scrolling. No implicit pointer action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollDirection {
    Up = 1,
    Down = 2,
    Left = 3,
    Right = 4,
    PageUp = 5,
    PageDown = 6,
    Top = 7,
    Bottom = 8,
    HalfPageUp = 9,
    HalfPageDown = 10,
    DashLeft = 11,
    DashDown = 12,
    DashUp = 13,
    DashRight = 14,
}

/// Vim direction selection on an acknowledged, undirected scroll board.
/// Callers own key down/up, reject modifiers except owned Shift+G/HJKL,
/// and clear a pending prefix on cancellation, other keys or new boards.
/// No direction here authorizes a scroll or chooses a region.
#[derive(Default, Debug)]
pub struct ScrollDirectionKeys {
    first_g: bool,
}

impl ScrollDirectionKeys {
    pub fn clear(&mut self) {
        self.first_g = false;
    }

    pub fn press(&mut self, key: char) -> Option<ScrollDirection> {
        use ScrollDirection::*;
        let was_g = self.first_g;
        self.first_g = key == 'g' && !was_g;
        match key {
            'h' => Some(Left),
            'j' => Some(Down),
            'k' => Some(Up),
            'l' => Some(Right),
            'u' => Some(HalfPageUp),
            'd' => Some(HalfPageDown),
            'g' if was_g => Some(Top),
            'G' => Some(Bottom),
            'H' => Some(DashLeft),
            'J' => Some(DashDown),
            'K' => Some(DashUp),
            'L' => Some(DashRight),
            _ => None,
        }
    }
}

/// Visual index: 1–9 then 0 for the tenth directly painted region.
pub fn scroll_digit_at(index: usize) -> Option<u8> {
    const DIGITS: &[u8; 10] = b"1234567890";
    DIGITS.get(index).copied()
}

pub fn scroll_digit_index(digit: u8) -> Option<usize> {
    match digit {
        b'1'..=b'9' => Some(usize::from(digit - b'1')),
        b'0' => Some(9),
        _ => None,
    }
}

#[cfg(test)]
mod keyboard_direction_tests {
    use super::*;
    #[test]
    fn direction_chords_select_only_one_direction_and_never_reuse_a_stale_g() {
        use ScrollDirection::*;
        let mut keys = ScrollDirectionKeys::default();
        for (k, dir) in [
            ('h', Left),
            ('j', Down),
            ('k', Up),
            ('l', Right),
            ('u', HalfPageUp),
            ('d', HalfPageDown),
            ('G', Bottom),
            ('H', DashLeft),
            ('J', DashDown),
            ('K', DashUp),
            ('L', DashRight),
        ] {
            assert_eq!(keys.press('g'), None);
            assert_eq!(keys.press(k), Some(dir));
        }
        assert_eq!(keys.press('g'), None);
        keys.clear();
        assert_eq!(keys.press('g'), None);
        assert_eq!(keys.press('x'), None);
        assert_eq!(keys.press('g'), None);
        assert_eq!(keys.press('g'), Some(Top));
        assert_eq!(keys.press('g'), None);
    }
}

/// A verified pre-dispatch no-op. Uncertainty and malformed provider
/// responses are never in this category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollBlock {
    AxisUnavailable = 1,
    ReachedEdge = 2,
}

impl ScrollBlock {
    pub(crate) fn decode(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::AxisUnavailable),
            2 => Some(Self::ReachedEdge),
            _ => None,
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::AxisUnavailable => "axis unavailable",
            Self::ReachedEdge => "region edge",
        }
    }
}

/// A correlated successful operation or a proved pre-dispatch no-op.
/// Native errors and uncertain effects are represented outside this type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollReceipt {
    pub token: super::snapshot::SelectionToken,
    pub blocked: Option<ScrollBlock>,
}

/// A proposed visual continuation, not a selection or action token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollResume {
    pub previous_generation: u64,
    pub target_id: u64,
}

impl ScrollResume {
    pub fn candidate(
        self,
        snapshot: &super::snapshot::DiscoverySnapshot,
    ) -> Option<&super::snapshot::Candidate> {
        use super::snapshot::{PointOrigin, SemanticRole};
        if self.previous_generation == 0
            || self.previous_generation.checked_add(1) != Some(snapshot.generation())
            || self.target_id == 0
            || snapshot.truncated()
        {
            return None;
        }
        snapshot.candidates().iter().find(|row| {
            row.target.id == self.target_id
                && row.role == SemanticRole::Other
                && row.point_origin == PointOrigin::InferredCenter
                && !row.is_password
        })
    }
}

/// Time reserved inside the existing supervisor deadline for the optional,
/// non-mutating native continuation checks. Integer ticks are shared across
/// Windows processes; the worker never grants a fresh 500 ms on receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollResumeBudget(u64);

impl ScrollResumeBudget {
    pub const DISCOVERY_MS: u64 = 500;
    // UIAutomationCore has been observed to reject timeouts below 50 ms.
    // The worker also verifies what the OS actually accepted before probing.
    pub const RPC_TIMEOUT_MS: u32 = 50;
    const PER_CHECK_MS: u64 = 2 * Self::RPC_TIMEOUT_MS as u64;
    const PRESENT_MS: u64 = 50;

    pub fn from_deadline(now: u64, deadline: u64) -> Option<Self> {
        (deadline > now && deadline - now <= Self::DISCOVERY_MS).then_some(Self(deadline))
    }

    pub fn has_room(self, now: u64, pending_checks: u8) -> bool {
        pending_checks <= 2
            && self.0.saturating_sub(now)
                > Self::PRESENT_MS + Self::PER_CHECK_MS * u64::from(pending_checks)
    }
}

pub struct ScrollDiscovery {
    pub snapshot: super::snapshot::DiscoverySnapshot,
    pub resume: Option<ScrollResume>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollResumeAnchor {
    pub worker_epoch: u64,
    pub generation: u64,
    pub window: super::snapshot::WindowIdentity,
    pub region: crate::grid::Rect,
}

impl ScrollResumeAnchor {
    pub fn from_token(token: super::snapshot::SelectionToken) -> Self {
        Self {
            worker_epoch: token.worker_epoch,
            generation: token.generation,
            window: token.window,
            region: token.candidate.target.bounds,
        }
    }

    pub fn accepts(
        self,
        snapshot: &super::snapshot::DiscoverySnapshot,
        resume: ScrollResume,
    ) -> bool {
        self.worker_epoch == snapshot.worker_epoch()
            && self.window == snapshot.window()
            && self.generation == resume.previous_generation
            && resume
                .candidate(snapshot)
                .is_some_and(|candidate| candidate.target.bounds == self.region)
    }
}

impl ScrollDirection {
    pub fn decode(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Up),
            2 => Some(Self::Down),
            3 => Some(Self::Left),
            4 => Some(Self::Right),
            5 => Some(Self::PageUp),
            6 => Some(Self::PageDown),
            7 => Some(Self::Top),
            8 => Some(Self::Bottom),
            9 => Some(Self::HalfPageUp),
            10 => Some(Self::HalfPageDown),
            11 => Some(Self::DashLeft),
            12 => Some(Self::DashDown),
            13 => Some(Self::DashUp),
            14 => Some(Self::DashRight),
            _ => None,
        }
    }

    pub fn horizontal(self) -> bool {
        matches!(
            self,
            Self::Left | Self::Right | Self::DashLeft | Self::DashRight
        )
    }

    pub fn increasing(self) -> bool {
        matches!(
            self,
            Self::Down
                | Self::Right
                | Self::PageDown
                | Self::Bottom
                | Self::HalfPageDown
                | Self::DashDown
                | Self::DashRight
        )
    }

    pub fn page(self) -> bool {
        matches!(
            self,
            Self::PageUp
                | Self::PageDown
                | Self::DashLeft
                | Self::DashDown
                | Self::DashUp
                | Self::DashRight
        )
    }

    pub fn half_page(self) -> bool {
        matches!(self, Self::HalfPageUp | Self::HalfPageDown)
    }

    /// UIA reports the viewport as a percent of the total extent, but its
    /// position is a percent of (extent minus viewport). Calculate a half
    /// viewport in that second coordinate system. No inferred dimensions.
    pub fn half_page_destination(self, percent: f64, viewport: f64) -> Option<f64> {
        if !self.half_page()
            || !self.can_scroll(true, percent)
            || !(viewport > 0.0 && viewport < 100.0)
        {
            return None;
        }
        let step = 50.0 * viewport / (100.0 - viewport);
        let result = if self.increasing() {
            (percent + step).min(100.0)
        } else {
            (percent - step).max(0.0)
        };
        (result != percent).then_some(result)
    }

    pub fn endpoint(self) -> Option<f64> {
        match self {
            Self::Top => Some(0.0),
            Self::Bottom => Some(100.0),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        self.captions().0
    }

    pub fn status(self) -> &'static str {
        self.captions().1
    }

    fn captions(self) -> (&'static str, &'static str) {
        macro_rules! caption {
            ($label:literal) => {
                ($label, concat!($label, " / label / esc"))
            };
        }
        match self {
            Self::Up => caption!("scroll up"),
            Self::Down => caption!("scroll down"),
            Self::Left => caption!("scroll left"),
            Self::Right => caption!("scroll right"),
            Self::PageUp => caption!("page up"),
            Self::PageDown => caption!("page down"),
            Self::Top => caption!("top"),
            Self::Bottom => caption!("bottom"),
            Self::HalfPageUp => caption!("half page up"),
            Self::HalfPageDown => caption!("half page down"),
            Self::DashLeft => caption!("dash left"),
            Self::DashDown => caption!("dash down"),
            Self::DashUp => caption!("dash up"),
            Self::DashRight => caption!("dash right"),
        }
    }

    pub fn availability(
        self,
        scrollable: bool,
        position: f64,
    ) -> Result<Option<ScrollBlock>, &'static str> {
        if !scrollable && position == -1.0 {
            return Ok(Some(ScrollBlock::AxisUnavailable));
        }
        if !scrollable || !(0.0..=100.0).contains(&position) {
            return Err("Scroll axis exhausted or unavailable");
        }
        Ok((!self.can_scroll(true, position)).then_some(ScrollBlock::ReachedEdge))
    }

    /// Unknown, unsupported, and exhausted axes never authorize scrolling.
    pub fn can_scroll(self, scrollable: bool, percent: f64) -> bool {
        scrollable
            && (0.0..=100.0).contains(&percent)
            && if self.increasing() {
                percent < 100.0
            } else {
                percent > 0.0
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_roundtrip_and_reject_unknown() {
        for d in [
            ScrollDirection::Up,
            ScrollDirection::Down,
            ScrollDirection::Left,
            ScrollDirection::Right,
            ScrollDirection::PageUp,
            ScrollDirection::PageDown,
            ScrollDirection::Top,
            ScrollDirection::Bottom,
            ScrollDirection::HalfPageUp,
            ScrollDirection::HalfPageDown,
            ScrollDirection::DashLeft,
            ScrollDirection::DashDown,
            ScrollDirection::DashUp,
            ScrollDirection::DashRight,
        ] {
            assert_eq!(ScrollDirection::decode(d as u8), Some(d));
        }
        assert_eq!(ScrollDirection::decode(0), None);
        assert_eq!(ScrollDirection::decode(255), None);
    }

    #[test]
    fn dash_directions_have_large_single_native_axis_units_and_kept_edges() {
        use ScrollDirection::*;
        for (direction, horizontal, increasing) in [
            (DashLeft, true, false),
            (DashDown, false, true),
            (DashUp, false, false),
            (DashRight, true, true),
        ] {
            assert!(direction.page());
            assert!(!direction.half_page());
            assert_eq!(direction.endpoint(), None);
            assert_eq!(direction.horizontal(), horizontal);
            assert_eq!(direction.increasing(), increasing);
            assert_eq!(
                direction.availability(false, -1.0),
                Ok(Some(ScrollBlock::AxisUnavailable))
            );
            assert_eq!(
                direction.availability(true, if increasing { 100.0 } else { 0.0 }),
                Ok(Some(ScrollBlock::ReachedEdge))
            );
        }
        for (index, digit) in b"1234567890".iter().copied().enumerate() {
            assert_eq!(scroll_digit_at(index), Some(digit));
            assert_eq!(scroll_digit_index(digit), Some(index));
        }
        assert_eq!(scroll_digit_at(10), None);
        assert_eq!(scroll_digit_index(b'a'), None);
    }

    #[test]
    fn half_page_uses_viewport_units_and_clamps_without_wrapping() {
        use ScrollDirection::*;
        // Extent 500, viewport 100: half a page is 50 of the 400 remaining.
        assert_eq!(HalfPageDown.half_page_destination(20.0, 20.0), Some(32.5));
        assert_eq!(HalfPageUp.half_page_destination(20.0, 20.0), Some(7.5));
        assert_eq!(HalfPageDown.half_page_destination(95.0, 20.0), Some(100.0));
        assert_eq!(HalfPageUp.half_page_destination(5.0, 20.0), Some(0.0));
        assert_eq!(HalfPageDown.half_page_destination(20.0, 90.0), Some(100.0));
        assert_eq!(HalfPageUp.half_page_destination(0.0, 20.0), None);
        assert_eq!(HalfPageDown.half_page_destination(100.0, 20.0), None);
        assert_eq!(PageDown.half_page_destination(20.0, 20.0), None);
        for invalid in [0.0, -1.0, 100.0, 101.0, f64::INFINITY, f64::NAN] {
            assert_eq!(HalfPageDown.half_page_destination(20.0, invalid), None);
        }
        for invalid in [-1.0, 101.0, f64::INFINITY, f64::NAN] {
            assert_eq!(HalfPageDown.half_page_destination(invalid, 30.0), None);
        }
    }

    #[test]
    fn scroll_continuation_budgets_optional_probes_against_the_original_deadline() {
        assert!(ScrollResumeBudget::from_deadline(1_000, 1_501).is_none());
        assert!(ScrollResumeBudget::from_deadline(1_000, 1_000).is_none());
        assert!(ScrollResumeBudget::from_deadline(1_000, 999).is_none());
        let budget = ScrollResumeBudget::from_deadline(1_000, 1_500).unwrap();
        // Exact WPF receipt: the ordinary refresh took 151.911 ms, so
        // the former "before 100 ms from start" gate discarded the offer.
        assert!(budget.has_room(1_152, 2));
        assert!(!budget.has_room(1_152, 3));
        assert!(budget.has_room(1_157, 2)); // Latest failed native scan: 157.289 ms.
        assert!(budget.has_room(1_249, 2));
        assert!(!budget.has_room(1_250, 2));
        assert!(budget.has_room(1_349, 1));
        assert!(!budget.has_room(1_350, 1));
        assert!(budget.has_room(1_449, 0));
        assert!(!budget.has_room(1_450, 0));
        assert!(!budget.has_room(1_501, 0));
    }

    #[test]
    fn scroll_continuation_needs_new_scope_correlated_candidate_and_exact_geometry() {
        use crate::grid::Rect;
        use crate::hints::{
            Target,
            snapshot::{
                Candidate, CoordinateSpace, DiscoverySnapshot, Monitor, PointOrigin, SemanticRole,
                WindowIdentity,
            },
        };
        let rect = Rect::new(8, 30, 40, 40);
        let window = WindowIdentity {
            token: 1,
            process_id: 4,
            process_creation: 2,
            revision: 3,
        };
        let anchor = ScrollResumeAnchor {
            worker_epoch: 7,
            generation: 9,
            window,
            region: rect,
        };
        let offer = ScrollResume {
            previous_generation: 9,
            target_id: 99,
        };
        let snapshot =
            |epoch, generation, window, bounds: Rect, role, point_origin, candidate_id| {
                DiscoverySnapshot::new(
                    epoch,
                    generation,
                    window,
                    CoordinateSpace::WindowsPhysicalPixels,
                    vec![Monitor {
                        bounds: Rect::new(0, 0, 180, 160),
                        scale_percent: 100,
                    }],
                    vec![Candidate {
                        target: Target {
                            id: candidate_id,
                            bounds,
                        },
                        point: (bounds.x + 2, bounds.y + 2),
                        point_origin,
                        role,
                        is_password: false,
                    }],
                )
                .unwrap()
            };
        let scroller = |epoch, generation, window, bounds, candidate_id| {
            snapshot(
                epoch,
                generation,
                window,
                bounds,
                SemanticRole::Other,
                PointOrigin::InferredCenter,
                candidate_id,
            )
        };
        let fresh = scroller(7, 10, window, rect, 99);
        assert!(anchor.accepts(&fresh, offer));
        assert!(!anchor.accepts(
            &fresh,
            ScrollResume {
                previous_generation: 8,
                ..offer
            }
        ));
        assert!(!anchor.accepts(
            &scroller(7, 10, window, rect, 99).with_truncated(true),
            offer
        ));
        assert!(!anchor.accepts(&scroller(7, 9, window, rect, 99), offer));
        assert!(!anchor.accepts(&scroller(7, 11, window, rect, 99), offer));
        assert!(!anchor.accepts(&scroller(8, 10, window, rect, 99), offer));
        assert!(!anchor.accepts(
            &scroller(
                7,
                10,
                WindowIdentity {
                    revision: 4,
                    ..window
                },
                rect,
                99
            ),
            offer
        ));
        assert!(!anchor.accepts(
            &scroller(7, 10, window, Rect::new(9, 30, 40, 40), 99),
            offer
        ));
        assert!(!anchor.accepts(&scroller(7, 10, window, rect, 3), offer));
        let non_scroll = snapshot(
            7,
            10,
            window,
            rect,
            SemanticRole::Button,
            PointOrigin::ProviderPoint,
            99,
        );
        assert!(!anchor.accepts(&non_scroll, offer));
    }

    #[test]
    fn scroll_recovery_accepts_only_exact_native_noop_evidence() {
        use ScrollBlock::*;
        use ScrollDirection::*;
        assert_eq!(Left.availability(false, -1.0), Ok(Some(AxisUnavailable)));
        assert_eq!(Up.availability(true, 0.0), Ok(Some(ReachedEdge)));
        assert_eq!(Bottom.availability(true, 100.0), Ok(Some(ReachedEdge)));
        assert_eq!(Down.availability(true, 0.0), Ok(None));
        assert_eq!(Left.availability(true, 100.0), Ok(None));
        for invalid in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0, 100.01] {
            assert!(Down.availability(true, invalid).is_err());
        }
        for invalid in [f64::NAN, f64::INFINITY, -1.01, 0.0, 100.0] {
            assert!(Left.availability(false, invalid).is_err());
        }
    }

    #[test]
    fn rejects_unsupported_axes_and_endpoints() {
        use ScrollDirection::*;
        assert!(Down.can_scroll(true, 0.0));
        assert!(!Down.can_scroll(true, 100.0));
        assert!(Up.can_scroll(true, 100.0));
        assert!(!Up.can_scroll(true, 0.0));
        assert!(!Left.can_scroll(false, 50.0));
        assert!(!Right.can_scroll(true, f64::NAN));
        assert!(!Right.can_scroll(true, -1.0));
        assert!(!Right.can_scroll(true, 101.0));
        assert!(PageDown.page());
        assert!(PageUp.page());
        assert!(!PageDown.horizontal());
        assert!(PageDown.can_scroll(true, 50.0));
        assert!(!PageDown.can_scroll(true, 100.0));
        assert!(Top.can_scroll(true, 50.0));
        assert!(!Top.can_scroll(true, 0.0));
        assert_eq!(Top.endpoint(), Some(0.0));
        assert_eq!(Bottom.endpoint(), Some(100.0));
        assert_eq!(PageUp.endpoint(), None);
        assert!(!Bottom.can_scroll(false, 0.0));
    }
}
