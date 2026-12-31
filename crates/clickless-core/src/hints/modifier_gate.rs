//! A read-only, testable pre-dispatch check. The hook remains responsible for
//! tracking which physical edge armed the operation and refusing released keys.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicalModifier {
    Control,
    Shift,
    Alt,
}

pub fn only_armed_modifier_held(modifier: PhysicalModifier, down: impl Fn(i32) -> bool) -> bool {
    // Check the armed left key first, then refuse its right counterpart,
    // the other modifier families, and either Windows key.
    let (left, forbidden) = match modifier {
        PhysicalModifier::Control => (0xa2, [0xa3, 0x10, 0x12, 0x5b, 0x5c]),
        PhysicalModifier::Shift => (0xa0, [0xa1, 0x11, 0x12, 0x5b, 0x5c]),
        PhysicalModifier::Alt => (0xa4, [0xa5, 0x10, 0x11, 0x5b, 0x5c]),
    };
    down(left) && forbidden.into_iter().all(|key| !down(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_released_left_key_or_any_competing_key_refuses_modified_dispatch() {
        for (modifier, left, blocked) in [
            (
                PhysicalModifier::Control,
                0xa2,
                [0xa3, 0x10, 0x12, 0x5b, 0x5c],
            ),
            (
                PhysicalModifier::Shift,
                0xa0,
                [0xa1, 0x11, 0x12, 0x5b, 0x5c],
            ),
            (PhysicalModifier::Alt, 0xa4, [0xa5, 0x10, 0x11, 0x5b, 0x5c]),
        ] {
            assert!(only_armed_modifier_held(modifier, |key| key == left));
            assert!(!only_armed_modifier_held(modifier, |_| false));
            for forbidden in blocked {
                assert!(!only_armed_modifier_held(modifier, |key| key == forbidden));
                assert!(!only_armed_modifier_held(modifier, |key| key == forbidden || key == left));
            }
        }
    }
}
