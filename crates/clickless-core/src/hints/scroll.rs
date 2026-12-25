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
            _ => None,
        }
    }

    pub fn horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    pub fn increasing(self) -> bool {
        matches!(
            self,
            Self::Down | Self::Right | Self::PageDown | Self::Bottom | Self::HalfPageDown
        )
    }

    pub fn page(self) -> bool {
        matches!(self, Self::PageUp | Self::PageDown)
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
        ] {
            assert_eq!(ScrollDirection::decode(d as u8), Some(d));
        }
        assert_eq!(ScrollDirection::decode(0), None);
        assert_eq!(ScrollDirection::decode(255), None);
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
