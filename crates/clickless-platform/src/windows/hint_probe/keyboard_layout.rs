//! Support direct layout keys without borrowing another app's input queue
//! or interpreting dead keys/IME composition in a global keyboard hook.
use clickless_core::hints::search::is_query_character;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MAPVK_VK_TO_CHAR, MapVirtualKeyExW, VkKeyScanExW,
};

const LATIN_LABELS: &[u8; 9] = b"asdfghjkl";

fn label_alphabet_available(scan: impl Fn(u16) -> i16) -> bool {
    // Match the exact virtual keys the existing visible labels consume.
    // No modifier bits, missing mapping (-1), or physical-position guesses.
    LATIN_LABELS
        .iter()
        .all(|b| scan(u16::from(*b)) == i16::from(b.to_ascii_uppercase()))
}

fn direct_query_character(
    vk: u8,
    scan: impl Fn(u16) -> i16,
    unshifted: impl Fn(u8) -> u32,
) -> Option<char> {
    match vk {
        b'A'..=b'Z' => {
            // MAPVK_VK_TO_CHAR returns ASCII A..Z even in some different
            // layouts. Prove the intended lowercase letter independently.
            let lower = vk.to_ascii_lowercase();
            (scan(u16::from(lower)) == i16::from(vk)).then_some(char::from(lower))
        }
        0x60..=0x69 => Some(char::from(vk - 0x60 + b'0')),
        0x20 => Some(' '),
        _ => {
            let mapped = unshifted(vk);
            // MAPVK_VK_TO_CHAR's high bit marks a dead key. Other high bits,
            // NUL, surrogates and non-query symbols are rejected, not clipped.
            let scalar = u16::try_from(mapped).ok()?;
            char::from_u32(u32::from(scalar)).filter(|&ch| is_query_character(ch))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HintKeyboardLayout {
    handle: usize,
    label_keys: bool,
}

impl HintKeyboardLayout {
    #[cfg(test)]
    pub(super) fn synthetic(layout: usize) -> Self {
        Self {
            handle: layout,
            label_keys: true,
        }
    }

    pub(super) fn capture(thread: u32) -> Option<Self> {
        let layout = unsafe { GetKeyboardLayout(thread) };
        if layout.is_null() {
            return None;
        }
        let label_keys = label_alphabet_available(|ch| unsafe { VkKeyScanExW(ch, layout) });
        // A layout change while reading mappings is not accepted. A real
        // stable layout without these letters can only tour painted badges
        // using the named Tab/arrow keys, never guessed letter mappings.
        (unsafe { GetKeyboardLayout(thread) } == layout).then_some(Self {
            handle: layout as usize,
            label_keys,
        })
    }

    pub(super) fn matches_thread(self, thread: u32) -> bool {
        (unsafe { GetKeyboardLayout(thread) }) as usize == self.handle
    }

    pub(super) fn label_keys(self) -> bool {
        self.label_keys
    }

    pub(super) fn query_character(self, vk: u8) -> Option<char> {
        let layout = self.handle as _;
        direct_query_character(
            vk,
            |ch| unsafe { VkKeyScanExW(ch, layout) },
            |key| unsafe { MapVirtualKeyExW(u32::from(key), MAPVK_VK_TO_CHAR, layout) },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn latin(ch: u16) -> i16 {
        i16::from((ch as u8).to_ascii_uppercase())
    }

    #[test]
    fn only_exact_unmodified_latin_label_keys_allow_typed_badge_selection() {
        assert!(label_alphabet_available(latin));
        for invalid in [-1, i16::from(b'S') | 0x100, i16::from(b'T')] {
            assert!(!label_alphabet_available(|ch| if ch == u16::from(b's') {
                invalid
            } else {
                latin(ch)
            }));
        }
    }

    #[test]
    fn unshifted_oem_and_digit_mappings_drive_search_but_dead_keys_do_not() {
        assert_eq!(
            direct_query_character(b'2', latin, |_| u32::from('é')),
            Some('é')
        );
        assert_eq!(
            direct_query_character(0xba, latin, |_| u32::from('ö')),
            Some('ö')
        );
        assert_eq!(
            direct_query_character(0x62, latin, |_| unreachable!()),
            Some('2')
        );
        assert_eq!(
            direct_query_character(b'A', latin, |_| unreachable!()),
            Some('a')
        );
        assert_eq!(
            direct_query_character(b'A', |_| -1, |_| u32::from(b'A')),
            None
        );
        for invalid in [0, u32::from('^'), 0x8000_005e, 0xd800, 0x202e, 0x1_00e9] {
            assert_eq!(
                direct_query_character(b'2', latin, |_| invalid),
                None,
                "{invalid}"
            );
        }
    }
}
