//! Support direct layout keys without borrowing another app's input queue
//! or interpreting dead keys/IME composition in a global keyboard hook.
use clickless_core::hints::search::is_query_character;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, MAPVK_VK_TO_CHAR, MAPVK_VK_TO_VSC, MapVirtualKeyExW, ToUnicodeEx,
    VkKeyScanExW,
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

/// The native translator can report prior dead-key state, ligatures and
/// defaults. Accept exactly one supported BMP character, and prove on the
/// same HKL that it independently maps back to this VK with no modifiers.
fn direct_letter_from_native(
    vk: u8,
    count: i32,
    units: [u16; 4],
    reverse: impl FnOnce(u16) -> i16,
) -> Option<char> {
    if !vk.is_ascii_uppercase() || count != 1 {
        return None;
    }
    let unit = units[0];
    let ch = char::from_u32(u32::from(unit)).filter(|&ch| is_query_character(ch))?;
    (reverse(unit) == i16::from(vk)).then_some(ch)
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
        let reverse = |ch| unsafe { VkKeyScanExW(ch, layout) };
        if let Some(ch) = direct_query_character(vk, reverse, |key| unsafe {
            MapVirtualKeyExW(u32::from(key), MAPVK_VK_TO_CHAR, layout)
        }) {
            return Some(ch);
        }
        // For A-Z only, MapVirtualKeyEx can return uppercase ASCII on a
        // layout whose direct keys really produce other letters. Translate
        // off the hook, with a zeroed local key state and without mutating
        // the system keyboard buffer. Never borrow another app's input queue.
        if !vk.is_ascii_uppercase() {
            return None;
        }
        let sc = unsafe { MapVirtualKeyExW(u32::from(vk), MAPVK_VK_TO_VSC, layout) };
        if !(1..=0x7f).contains(&sc) {
            return None;
        }
        let mut units = [0; 4];
        let key_state = [0u8; 256];
        // Bit 2 is supported from Windows 10 1607. The semantic runtime
        // already requires effective PerMonitorV2, introduced in 1703.
        const DO_NOT_CHANGE_KEYBOARD_STATE: u32 = 1 << 2;
        let count = unsafe {
            ToUnicodeEx(
                u32::from(vk),
                sc,
                key_state.as_ptr(),
                units.as_mut_ptr(),
                units.len() as i32,
                DO_NOT_CHANGE_KEYBOARD_STATE,
                layout,
            )
        };
        direct_letter_from_native(vk, count, units, reverse)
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
    fn direct_foreign_letter_must_roundtrip_without_modifiers_and_ignores_buffer_tail() {
        let units = [0x0442, 0x041d, 0xffff, 0];
        assert_eq!(
            direct_letter_from_native(b'N', 1, units, |ch| {
                assert_eq!(ch, 0x0442);
                i16::from(b'N')
            }),
            Some('т')
        );
        for wrong in [
            -1_i16,
            i16::from(b'B'),
            i16::from(b'N') | 0x100,
            i16::from(b'N') | 0x600,
            i16::from(b'N') | 0x800,
        ] {
            assert_eq!(direct_letter_from_native(b'N', 1, units, |_| wrong), None);
        }
    }

    #[test]
    fn dead_keys_ligatures_controls_and_invalid_scalars_do_not_become_search_text() {
        for count in [-3, -1, 0, 2, 4, i32::MAX] {
            assert_eq!(
                direct_letter_from_native(b'A', count, [0x0442, 0, 0, 0], |_| unreachable!()),
                None
            );
        }
        for unit in [0, 0xd800, 0xdfff, 0x202e, u16::from(b'^'), 10, 0xffff] {
            assert_eq!(
                direct_letter_from_native(b'A', 1, [unit, 0, 0, 0], |_| unreachable!()),
                None
            );
        }
        assert_eq!(
            direct_letter_from_native(0xba, 1, [0x0442, 0, 0, 0], |_| unreachable!()),
            None
        );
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
