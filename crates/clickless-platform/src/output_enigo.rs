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
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClipCursor, SetCursorPos};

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
        // Enigo 0.6.1 normalizes against SM_CXSCREEN/SM_CYSCREEN without
        // VIRTUALDESK. SetCursorPos uses signed virtual-screen coordinates.
        // The daemon has already checked the input desktop and native hit.
        if unsafe { SetCursorPos(x, y) } == 0 {
            return Err("Physical pointer move failed".into());
        }
        Ok(())
    }

    #[cfg(all(windows, feature = "semantic-hints"))]
    fn click_verified_physical(&mut self, x: i32, y: i32) -> Result<(), String> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetAsyncKeyState, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_LEFTDOWN,
            MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) } == 0
            || (point.x, point.y) != (x, y)
            || [1, 2, 4, 5, 6, 0x10, 0x11, 0x12, 0x5b, 0x5c]
                .iter()
                .any(|vk| unsafe { GetAsyncKeyState(*vk) } < 0)
        {
            return Err("Verified click interrupted before injection".into());
        }
        let make = |flags| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let pair = [make(MOUSEEVENTF_LEFTDOWN), make(MOUSEEVENTF_LEFTUP)];
        let size = std::mem::size_of::<INPUT>() as i32;
        let sent = unsafe { SendInput(2, pair.as_ptr(), size) };
        if sent == 2 {
            return Ok(());
        }
        // Only release a down event known to have been inserted. Never
        // retry a click or substitute another action after partial delivery.
        if sent == 1 {
            let released = unsafe { SendInput(1, &pair[1], size) };
            if released != 1 {
                return Err("Semantic click partial delivery; release unconfirmed".into());
            }
            return Err("Semantic click partial delivery; release attempted successfully".into());
        }
        Err("Semantic click delivery failed".into())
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

#[cfg(test)]
mod tests {
    use super::*;
    use clickless_core::backend::OutputBackend;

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
