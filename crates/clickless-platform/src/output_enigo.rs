use clickless_core::backend::{Button, Dir, OutputBackend};
use enigo::{
    Axis, Button as EnigoButton, Coordinate, Direction as EnigoDirection, Enigo, Mouse, Settings,
};

pub struct EnigoAdapter {
    enigo: Enigo,
}

impl EnigoAdapter {
    pub fn new() -> Result<Self, String> {
        let enigo = Enigo::new(&Settings::default()).map_err(|e| format!("{e}"))?;
        Ok(Self { enigo })
    }

    /// Main display size in pixels, `(width, height)`.
    pub fn main_display(&self) -> Result<(i32, i32), String> {
        self.enigo.main_display().map_err(|e| format!("{e}"))
    }

    /// Current pointer position in screen coordinates.
    pub fn cursor_location(&self) -> Result<(i32, i32), String> {
        self.enigo.location().map_err(|e| format!("{e}"))
    }
}

fn map_button(b: Button) -> EnigoButton {
    match b {
        Button::Left => EnigoButton::Left,
        Button::Right => EnigoButton::Right,
        Button::Middle => EnigoButton::Middle,
    }
}

fn map_dir(d: Dir) -> EnigoDirection {
    match d {
        Dir::Down => EnigoDirection::Press,
        Dir::Up => EnigoDirection::Release,
    }
}

#[cfg(any(test, all(windows, feature = "semantic-hints")))]
fn physical_mouse_button(logical: Button, swapped: bool) -> Button {
    match (logical, swapped) {
        (Button::Left, true) => Button::Right,
        (Button::Right, true) => Button::Left,
        _ => logical,
    }
}

#[cfg(any(test, all(windows, feature = "semantic-hints")))]
fn submit_verified_pair<T>(pair: [T; 2], mut send: impl FnMut(&[T]) -> u32) -> Result<(), String> {
    match send(&pair) {
        2 => Ok(()),
        // Only release the exact button known to have gone down. Never
        // retry the down event or send another button, even on failure.
        1 if send(&pair[1..]) == 1 => {
            Err("Semantic click partial delivery; release attempted successfully".into())
        }
        1 => Err("Semantic click partial delivery; release unconfirmed".into()),
        _ => Err("Semantic click delivery failed".into()),
    }
}

#[cfg(any(test, all(windows, feature = "semantic-hints")))]
fn submit_verified_move(
    target: (i32, i32),
    move_once: impl FnOnce() -> Result<(), i32>,
    read_once: impl FnOnce() -> Result<(i32, i32), i32>,
) -> Result<(), String> {
    move_once().map_err(|code| format!("Physical pointer move failed (Win32 {code})"))?;
    // A different observed point can mean clipping or intervening user input.
    // Do not overwrite it, retry the move, or authorize a follow-up click.
    match read_once() {
        Ok(observed) if observed == target => Ok(()),
        Ok(observed) => Err(format!(
            "Physical pointer did not reach the verified point (expected={target:?}, actual={observed:?})"
        )),
        Err(code) => Err(format!("Physical pointer readback failed (Win32 {code})")),
    }
}

#[cfg(all(windows, feature = "semantic-hints"))]
fn read_physical_pointer() -> Result<(i32, i32), i32> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetPhysicalCursorPos;

    let mut point = POINT::default();
    if unsafe { GetPhysicalCursorPos(&mut point) } != 0 {
        Ok((point.x, point.y))
    } else {
        Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
    }
}

impl OutputBackend for EnigoAdapter {
    fn move_rel(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        self.enigo
            .move_mouse(dx, dy, Coordinate::Rel)
            .map_err(|e| format!("{e}"))
    }

    fn move_abs(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.enigo
            .move_mouse(x, y, Coordinate::Abs)
            .map_err(|e| format!("{e}"))
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn move_abs_physical(&mut self, x: i32, y: i32) -> Result<(), String> {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetClipCursor, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
            SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetPhysicalCursorPos,
        };

        // A move while any physical mouse button is down can be a drag.
        // Reject clipped points rather than letting Windows clamp them.
        let mut clip = RECT::default();
        if unsafe { GetClipCursor(&mut clip) } == 0
            || x < clip.left
            || x >= clip.right
            || y < clip.top
            || y >= clip.bottom
            || [1, 2, 4, 5, 6]
                .iter()
                .any(|vk| unsafe { GetAsyncKeyState(*vk) } < 0)
        {
            return Err("Physical pointer is clipped or a button is held".into());
        }
        // UIA verification produces signed, physical screen coordinates.
        // Keep the same coordinate space at the actual Windows API boundary
        // rather than depending on the caller's effective awareness context.
        submit_verified_move(
            (x, y),
            || {
                if unsafe { SetPhysicalCursorPos(x, y) } != 0 {
                    Ok(())
                } else {
                    Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0))
                }
            },
            read_physical_pointer,
        )
        .map_err(|error| {
            let (left, top, width, height) = unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            };
            format!(
                "{error}; virtual_screen=({left},{top},{width}x{height}), clip=({},{},{},{})",
                clip.left, clip.top, clip.right, clip.bottom
            )
        })
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_physical(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.click_verified_physical_button(x, y, Button::Left)
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_physical_button(
        &mut self,
        x: i32,
        y: i32,
        button: Button,
    ) -> Result<(), String> {
        verified_mouse_pair(x, y, button, None, None)
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_primary_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        verified_mouse_pair(x, y, Button::Left, Some((expected_swapped, deadline)), None)
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_control_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        verified_mouse_pair(
            x,
            y,
            Button::Left,
            Some((expected_swapped, deadline)),
            Some(NativeClickModifier::Control),
        )
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_shift_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        verified_mouse_pair(
            x,
            y,
            Button::Left,
            Some((expected_swapped, deadline)),
            Some(NativeClickModifier::Shift),
        )
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_alt_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        verified_mouse_pair(
            x,
            y,
            Button::Left,
            Some((expected_swapped, deadline)),
            Some(NativeClickModifier::Alt),
        )
    }

    fn button(&mut self, b: Button, d: Dir) -> Result<(), String> {
        self.enigo
            .button(map_button(b), map_dir(d))
            .map_err(|e| format!("{e}"))
    }

    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        if dy != 0 {
            self.enigo
                .scroll(dy, Axis::Vertical)
                .map_err(|e| format!("{e}"))?;
        }
        if dx != 0 {
            self.enigo
                .scroll(dx, Axis::Horizontal)
                .map_err(|e| format!("{e}"))?;
        }
        Ok(())
    }
}

#[cfg(all(windows, feature = "semantic-hints"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativeClickModifier {
    Control,
    Shift,
    Alt,
}

#[cfg(all(windows, feature = "semantic-hints"))]
impl NativeClickModifier {
    pub(crate) fn is_only_left_held(self) -> bool {
        use clickless_core::hints::modifier_gate::{PhysicalModifier, only_armed_modifier_held};
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
        let modifier = match self {
            Self::Control => PhysicalModifier::Control,
            Self::Shift => PhysicalModifier::Shift,
            Self::Alt => PhysicalModifier::Alt,
        };
        only_armed_modifier_held(modifier, |vk| unsafe { GetAsyncKeyState(vk) < 0 })
    }
}

#[cfg(all(windows, feature = "semantic-hints"))]
fn verified_mouse_pair(
    x: i32,
    y: i32,
    button: Button,
    limit: Option<(bool, std::time::Instant)>,
    modifier: Option<NativeClickModifier>,
) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
        MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
        MOUSEINPUT, SendInput,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    let (down, up) = match physical_mouse_button(button, swapped) {
        Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        Button::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
    };
    let make = |flags| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let pair = [make(down), make(up)];
    if read_physical_pointer() != Ok((x, y))
        || [1, 2, 4, 5, 6]
            .iter()
            .any(|vk| unsafe { GetAsyncKeyState(*vk) } < 0)
        || (unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0) != swapped
        || limit.is_some_and(|(expected_swapped, deadline)| {
            expected_swapped != swapped || std::time::Instant::now() >= deadline
        })
    {
        return Err("Verified click interrupted before injection".into());
    }
    if if let Some(modifier) = modifier {
        !modifier.is_only_left_held()
    } else {
        [0x10, 0x11, 0x12, 0x5b, 0x5c]
            .iter()
            .any(|vk| unsafe { GetAsyncKeyState(*vk) } < 0)
    } {
        return Err("Verified click modifier state changed before injection".into());
    }
    if limit.is_some_and(|(_, deadline)| std::time::Instant::now() >= deadline) {
        return Err("Verified click expired before injection".into());
    }
    let size = std::mem::size_of::<INPUT>() as i32;
    submit_verified_pair(pair, |events| unsafe {
        SendInput(events.len() as u32, events.as_ptr(), size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clickless_core::backend::OutputBackend;

    #[test]
    fn semantic_move_does_not_replay_or_authorize_an_unobserved_destination() {
        for (set, observation, expected) in [
            (Ok(()), Ok((-200, 50)), Ok(())),
            (
                Ok(()),
                Ok((-199, 50)),
                Err("Physical pointer did not reach the verified point (expected=(-200, 50), actual=(-199, 50))".into()),
            ),
            (
                Ok(()),
                Err(5),
                Err("Physical pointer readback failed (Win32 5)".into()),
            ),
            (
                Err(5),
                Ok((-200, 50)),
                Err("Physical pointer move failed (Win32 5)".into()),
            ),
        ] {
            let (mut moves, mut reads) = (0, 0);
            let actual = submit_verified_move(
                (-200, 50),
                || {
                    moves += 1;
                    set
                },
                || {
                    reads += 1;
                    observation
                },
            );
            assert_eq!(actual, expected);
            assert_eq!(moves, 1);
            assert_eq!(reads, u8::from(set.is_ok()));
        }
    }

    #[test]
    fn semantic_move_never_uses_a_later_target_read_to_override_failure() {
        use std::cell::Cell;

        let reads = Cell::new(0);
        let result = submit_verified_move(
            (-200, 50),
            || Ok(()),
            || {
                reads.set(reads.get() + 1);
                if reads.get() == 1 {
                    Ok((-199, 50))
                } else {
                    Ok((-200, 50))
                }
            },
        );
        assert!(result.is_err());
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn semantic_click_respects_logical_primary_secondary_and_middle() {
        for (button, when_swapped) in [
            (Button::Left, Button::Right),
            (Button::Right, Button::Left),
            (Button::Middle, Button::Middle),
        ] {
            assert_eq!(physical_mouse_button(button, false), button);
            assert_eq!(physical_mouse_button(button, true), when_swapped);
        }
    }

    #[test]
    fn semantic_click_only_repairs_the_exact_partially_sent_pair() {
        for (first, repair, expected) in [
            (2, 0, None),
            (0, 0, Some("delivery failed")),
            (1, 1, Some("release attempted successfully")),
            (1, 0, Some("release unconfirmed")),
        ] {
            let mut sent = Vec::new();
            let result = submit_verified_pair(
                [(Button::Right, Dir::Down), (Button::Right, Dir::Up)],
                |batch| {
                    sent.push(batch.to_vec());
                    if sent.len() == 1 { first } else { repair }
                },
            );
            assert_eq!(
                sent[0],
                [(Button::Right, Dir::Down), (Button::Right, Dir::Up)]
            );
            assert_eq!(sent.len(), if first == 1 { 2 } else { 1 });
            if first == 1 {
                assert_eq!(sent[1], [(Button::Right, Dir::Up)]);
            }
            if let Some(expected) = expected {
                assert!(result.unwrap_err().contains(expected));
            } else {
                assert_eq!(result, Ok(()));
            }
        }
    }

    #[test]
    fn t01_adapter_compiles_with_trait() {
        fn assert_output_backend<T: OutputBackend>() {}
        assert_output_backend::<EnigoAdapter>();
    }

    #[test]
    fn t02_new_returns_ok_or_headless_error() {
        let result = EnigoAdapter::new();
        match result {
            Ok(_) => {}
            Err(e) => {
                assert!(e.contains("connection") || e.contains("display") || e.contains("init"));
            }
        }
    }

    #[test]
    fn t03_move_rel_method_exists() {
        fn assert_impl<T: OutputBackend>() {}
        assert_impl::<EnigoAdapter>();
    }

    #[test]
    fn t04_map_button_covers_all_variants() {
        assert_eq!(map_button(Button::Left), EnigoButton::Left);
        assert_eq!(map_button(Button::Right), EnigoButton::Right);
        assert_eq!(map_button(Button::Middle), EnigoButton::Middle);
    }

    #[test]
    fn t06_main_display_returns_size_or_headless_error() {
        let Ok(adapter) = EnigoAdapter::new() else {
            return;
        };
        match adapter.main_display() {
            Ok((w, h)) => assert!(w > 0 && h > 0),
            Err(message) => assert!(!message.is_empty()),
        }
    }

    #[test]
    fn t07_cursor_location_returns_point_or_headless_error() {
        let Ok(adapter) = EnigoAdapter::new() else {
            return;
        };
        match adapter.cursor_location() {
            Ok((_x, _y)) => {}
            Err(message) => assert!(!message.is_empty()),
        }
    }

    #[test]
    fn t05_map_dir_covers_all_variants() {
        assert_eq!(map_dir(Dir::Down), EnigoDirection::Press);
        assert_eq!(map_dir(Dir::Up), EnigoDirection::Release);
    }
}
