//! Present and correlate explicit modal actions. Native dispatch still
//! requires its own scope, target, geometry and deadline checks.
use crate::backend::Button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemanticAction {
    Move,
    Click(Button),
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
            Self::Click(Button::Left) => "left click",
            Self::Click(Button::Right) => "right click",
            Self::Click(Button::Middle) => "middle click",
        }
    }

    pub fn banner(self, filtered: bool, focused: bool, partial: bool) -> String {
        let qualifier = if partial { " / partial" } else { "" };
        let help = match (self, filtered, focused) {
            (_, _, true) => " / enter acts / shift-tab / f7",
            (Self::Move, true, false) => " / tab / enter left / f10 focus",
            (Self::Move, false, false) if partial => " / tab / enter / f4 f5 / f10 focus",
            (Self::Move, false, false) => " / tab / enter left / f4 f5 / f10 focus / f7",
            (Self::Focus, _, false) => " / tab or label / f10 move",
            (Self::Click(Button::Left), _, false) => " / tab or label / enter move",
            (Self::Click(Button::Right), _, false) => " / tab or label / f4 move",
            (Self::Click(Button::Middle), _, false) => " / tab or label / f5 move",
        };
        format!("{}{qualifier}{help}", self.label())
    }

    pub fn verified(self, selected: Option<Self>, post_hover: bool) -> Result<Self, &'static str> {
        if self != Self::Focus
            && selected == Some(self)
            && post_hover == matches!(self, Self::Click(_))
        {
            Ok(self)
        } else {
            Err("Semantic action did not match its verified phase")
        }
    }

    pub fn accepts_focus_receipt(self, selected: Option<Self>, post_hover: bool) -> bool {
        self == Self::Focus && selected == Some(Self::Focus) && !post_hover
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_armed_post_hover_button_may_dispatch_and_each_badge_banner_fits() {
        let actions = [
            SemanticAction::Move,
            SemanticAction::Focus,
            SemanticAction::Click(Button::Left),
            SemanticAction::Click(Button::Right),
            SemanticAction::Click(Button::Middle),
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
                        && hovered == matches!(action, SemanticAction::Click(_));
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
                }
            }
        }
    }
}
