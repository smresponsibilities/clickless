//! Present and correlate explicit modal actions. Native dispatch still
//! requires its own scope, target, geometry and deadline checks.
use crate::backend::Button;
use std::time::{Duration, Instant};

/// The second tap cannot extend either the original selection budget or
/// Windows' actual double-click interval measured before the first tap.
pub fn double_click_deadline(
    first_started: Instant,
    original: Instant,
    system_ms: u32,
) -> Option<Instant> {
    if !(1..=5000).contains(&system_ms) {
        return None;
    }
    let system_end = first_started.checked_add(Duration::from_millis(u64::from(system_ms)))?;
    let deadline = original.min(system_end);
    (deadline > first_started).then_some(deadline)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticAction {
    Move,
    Click(Button),
    DoubleClick,
    Focus,
}

impl SemanticAction {
    pub fn toggle(self, button: Button) -> Self {
        let requested = Self::Click(button);
        if self == requested {
            Self::Move
        } else {
            requested
        }
    }

    pub fn toggle_double(self) -> Self {
        if self == Self::DoubleClick {
            Self::Move
        } else {
            Self::DoubleClick
        }
    }

    pub fn requires_hover(self) -> bool {
        matches!(self, Self::Click(_) | Self::DoubleClick)
    }

    pub fn toggle_focus(self) -> Self {
        if self == Self::Focus {
            Self::Move
        } else {
            Self::Focus
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Focus => "focus",
            Self::Move => "move",
            Self::DoubleClick => "double click",
            Self::Click(Button::Left) => "left click",
            Self::Click(Button::Right) => "right click",
            Self::Click(Button::Middle) => "middle click",
        }
    }

    pub fn banner(self, filtered: bool, focused: bool, partial: bool) -> String {
        let qualifier = if partial { " / partial" } else { "" };
        let help = match (self, filtered, focused) {
            (Self::Move, _, true) => " / enter acts / tab / f1 left f2 dbl",
            (Self::DoubleClick, _, true) => " / enter acts / tab / f2 move",
            (Self::Click(Button::Left), _, true) => " / enter acts / ctrl+enter tab",
            (_, _, true) => " / enter acts / shift-tab / f7",
            (Self::Move, true, false) => " / tab / enter left / f10 focus",
            (Self::Move, false, false) if partial => " / tab / enter / f4 f5 / f10 focus",
            (Self::Move, false, false) => " / tab / enter left / f4 f5 / f10 focus / f7",
            (Self::Focus, _, false) => " / tab or label / f10 move",
            (Self::DoubleClick, _, false) => " / tab to highlight",
            (Self::Click(Button::Left), _, false) => " / tab or label / enter move",
            (Self::Click(Button::Right), _, false) => " / tab or label / f4 move",
            (Self::Click(Button::Middle), _, false) => " / tab or label / f5 move",
        };
        format!("{}{qualifier}{help}", self.label())
    }

    pub fn verified(self, selected: Option<Self>, post_hover: bool) -> Result<Self, &'static str> {
        if self != Self::Focus && selected == Some(self) && post_hover == self.requires_hover() {
            Ok(self)
        } else {
            Err("Semantic action did not match its verified phase")
        }
    }

    pub fn click_follow_banner(self, focused: bool, partial: bool) -> String {
        let next = if focused { "enter acts" } else { "tab" };
        let partial = if partial { " / partial" } else { "" };
        format!("{} / follow / {next}{partial} / f12", self.label())
    }

    /// An advisory refresh only, after a delivered, explicitly armed click.
    /// Never carry the hint session into text entry or password surfaces.
    pub fn permits_click_followup(self, candidate: super::snapshot::Candidate) -> bool {
        use super::snapshot::{PointOrigin, SemanticRole};
        self == Self::Click(Button::Left)
            && !candidate.is_password
            && candidate.point_origin == PointOrigin::ProviderPoint
            && matches!(
                candidate.role,
                SemanticRole::Button
                    | SemanticRole::Link
                    | SemanticRole::Toggle
                    | SemanticRole::MenuItem
                    | SemanticRole::Tab
                    | SemanticRole::ListItem
                    | SemanticRole::TreeItem
            )
    }

    pub fn accepts_focus_receipt(self, selected: Option<Self>, post_hover: bool) -> bool {
        self == Self::Focus && selected == Some(Self::Focus) && !post_hover
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_click_never_extends_system_or_original_budget() {
        let now = Instant::now();
        let original = now + Duration::from_millis(200);
        assert_eq!(double_click_deadline(now, original, 500), Some(original));
        assert_eq!(
            double_click_deadline(now, original, 85),
            Some(now + Duration::from_millis(85))
        );
        assert_eq!(double_click_deadline(now, now, 500), None);
        assert_eq!(double_click_deadline(now, original, 0), None);
        assert_eq!(double_click_deadline(now, original, 5001), None);
    }

    #[test]
    fn double_click_requires_its_own_post_hover_phase() {
        let double = SemanticAction::Move.toggle_double();
        assert_eq!(double, SemanticAction::DoubleClick);
        assert_eq!(double.toggle_double(), SemanticAction::Move);
        assert_eq!(double.verified(Some(double), true), Ok(double));
        assert!(double.verified(Some(double), false).is_err());
        assert!(
            double
                .verified(Some(SemanticAction::Click(Button::Left)), true)
                .is_err()
        );
        assert!(double.verified(None, true).is_err());
    }

    #[test]
    fn refresh_is_only_for_verified_primary_non_text_candidates() {
        use super::super::{
            Target,
            snapshot::{Candidate, PointOrigin, SemanticRole},
        };
        let candidate = Candidate {
            target: Target {
                id: 1,
                bounds: crate::grid::Rect::new(0, 0, 40, 40),
            },
            point: (10, 10),
            point_origin: PointOrigin::ProviderPoint,
            role: SemanticRole::Button,
            is_password: false,
        };
        let action = SemanticAction::Click(Button::Left);
        assert!(action.permits_click_followup(candidate));
        for never in [
            SemanticAction::Move,
            SemanticAction::Focus,
            SemanticAction::Click(Button::Right),
            SemanticAction::Click(Button::Middle),
        ] {
            assert!(!never.permits_click_followup(candidate));
        }
        for role in [
            SemanticRole::Edit,
            SemanticRole::Document,
            SemanticRole::ComboBox,
            SemanticRole::Other,
        ] {
            assert!(!action.permits_click_followup(Candidate { role, ..candidate }));
        }
        assert!(!action.permits_click_followup(Candidate {
            is_password: true,
            ..candidate
        }));
        assert!(!action.permits_click_followup(Candidate {
            point_origin: PointOrigin::InferredCenter,
            ..candidate
        }));
    }

    #[test]
    fn only_the_armed_post_hover_button_may_dispatch_and_each_badge_banner_fits() {
        let actions = [
            SemanticAction::Move,
            SemanticAction::Focus,
            SemanticAction::Click(Button::Left),
            SemanticAction::Click(Button::Right),
            SemanticAction::Click(Button::Middle),
            SemanticAction::DoubleClick,
        ];
        for action in actions {
            for choice in [Button::Left, Button::Right, Button::Middle] {
                let requested = SemanticAction::Click(choice);
                assert_eq!(
                    action.toggle(choice),
                    if action == requested {
                        SemanticAction::Move
                    } else {
                        requested
                    }
                );
            }
            for selected in [None].into_iter().chain(actions.into_iter().map(Some)) {
                for hovered in [false, true] {
                    let correct = action != SemanticAction::Focus
                        && selected == Some(action)
                        && hovered == action.requires_hover();
                    assert_eq!(
                        action.accepts_focus_receipt(selected, hovered),
                        action == SemanticAction::Focus
                            && selected == Some(SemanticAction::Focus)
                            && !hovered
                    );
                    assert_eq!(
                        action.verified(selected, hovered).ok(),
                        correct.then_some(action)
                    );
                }
            }
            for (filtered, focused) in [(false, false), (false, true), (true, false), (true, true)]
            {
                for partial in [false, true] {
                    let banner = action.banner(filtered, focused, partial);
                    assert!(banner.starts_with(action.label()));
                    assert_eq!(banner.contains("partial"), partial);
                    assert!(banner.contains("tab"), "{banner}");
                    assert_eq!(banner.contains("enter acts"), focused);
                    assert_eq!(
                        banner.contains("f1 left"),
                        focused && action == SemanticAction::Move
                    );
                    assert_eq!(
                        banner.contains("f2"),
                        focused
                            && matches!(action, SemanticAction::Move | SemanticAction::DoubleClick)
                    );
                    // Test the actual minimum supported semantic surface,
                    // not just an assumed monitor size in a Windows-only test.
                    let monitor = crate::grid::Rect::new(-320, 0, 320, 180);
                    let hint = crate::hints::Hint {
                        target: crate::hints::Target {
                            id: 1,
                            bounds: crate::grid::Rect::new(-310, 48, 80, 40),
                        },
                        label: "a".into(),
                    };
                    let frame = crate::hints::presentation::semantic_frame_with_status(
                        std::iter::once(&hint),
                        &[monitor],
                        partial,
                        Some(&banner),
                    )
                    .unwrap();
                    let status = frame
                        .frame()
                        .cells
                        .iter()
                        .find(|cell| cell.label == banner)
                        .unwrap();
                    assert_eq!(status.rect.width, 320);
                    assert!(
                        banner.len() * 6 + 4 <= status.rect.width as usize,
                        "{banner}"
                    );
                    assert!(frame.directly_visible(1));
                    let follow = action.click_follow_banner(focused, partial);
                    assert!(
                        follow.len() * 6 + 4 <= status.rect.width as usize,
                        "{follow}"
                    );
                    assert_eq!(follow.contains("enter acts"), focused);
                    assert_eq!(follow.contains("partial"), partial);
                    assert!(follow.contains("f12"));
                }
            }
        }
    }
}
