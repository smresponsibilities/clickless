//! Explicit one-shot semantic scrolling. No implicit pointer action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ScrollDirection {
    Up = 1,
    Down = 2,
    Left = 3,
    Right = 4,
}

impl ScrollDirection {
    pub fn decode(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Up),
            2 => Some(Self::Down),
            3 => Some(Self::Left),
            4 => Some(Self::Right),
            _ => None,
        }
    }

    pub fn horizontal(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    pub fn increasing(self) -> bool {
        matches!(self, Self::Down | Self::Right)
    }

    pub fn status(self) -> &'static str {
        match self {
            Self::Up => "scroll up / label / esc",
            Self::Down => "scroll down / label / esc",
            Self::Left => "scroll left / label / esc",
            Self::Right => "scroll right / label / esc",
        }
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
        ] {
            assert_eq!(ScrollDirection::decode(d as u8), Some(d));
        }
        assert_eq!(ScrollDirection::decode(0), None);
        assert_eq!(ScrollDirection::decode(255), None);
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
    }
}
