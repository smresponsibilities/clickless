pub mod overlay;

use crate::grid::OverlayFrame;

/// Renderer interface for grid overlays. Core produces pure frames; a backend
/// draws them. `NullOverlay` is the default when no renderer is installed.
pub trait OverlayBackend {
    fn show(&mut self, frame: &OverlayFrame) -> Result<(), String>;
    fn hide(&mut self) -> Result<(), String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NullOverlay;

impl OverlayBackend for NullOverlay {
    fn show(&mut self, _frame: &OverlayFrame) -> Result<(), String> {
        Ok(())
    }

    fn hide(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Down,
    Up,
}

pub trait OutputBackend {
    fn move_rel(&mut self, dx: i32, dy: i32) -> Result<(), String>;
    fn move_abs(&mut self, _x: i32, _y: i32) -> Result<(), String> {
        Ok(())
    }
    /// Exact physical virtual-desktop coordinates, with no button action.
    /// Backends must opt in; the legacy absolute operation may normalize
    /// coordinates against only the primary monitor.
    fn move_abs_physical(&mut self, _x: i32, _y: i32) -> Result<(), String> {
        Err("Physical pointer output unavailable".into())
    }
    /// Explicit semantic click at an already positioned, independently
    /// verified physical point. No legacy fallback or automatic retry.
    fn click_verified_physical(&mut self, _x: i32, _y: i32) -> Result<(), String> {
        Err("Verified physical click unavailable".into())
    }
    /// One explicitly armed semantic button pair. Backends that only know
    /// the original primary-click operation must reject other buttons;
    /// ordinary click() cannot be used as a fallback.
    fn click_verified_physical_button(&mut self, x: i32, y: i32, b: Button) -> Result<(), String> {
        match b {
            Button::Left => self.click_verified_physical(x, y),
            Button::Right | Button::Middle => Err("Verified alternate button unavailable".into()),
        }
    }
    /// A single logical-primary tap in a previously witnessed double
    /// gesture. Implementations must preserve the pinned physical mapping
    /// and reject an expired deadline at the actual output boundary.
    fn click_verified_primary_until(
        &mut self,
        _x: i32,
        _y: i32,
        _expected_swapped: bool,
        _deadline: std::time::Instant,
    ) -> Result<(), String> {
        Err("Deadline-bound verified primary tap unavailable".into())
    }

    /// Click while the user's left Ctrl remains held. Never inject Ctrl or
    /// degrade to an ordinary click on unsupported backends.
    fn click_verified_control_until(
        &mut self,
        _x: i32,
        _y: i32,
        _expected_swapped: bool,
        _deadline: std::time::Instant,
    ) -> Result<(), String> {
        Err("Verified Control-click unsupported".into())
    }

    fn click_verified_shift_until(
        &mut self,
        _x: i32,
        _y: i32,
        _expected_swapped: bool,
        _deadline: std::time::Instant,
    ) -> Result<(), String> {
        Err("Verified Shift-click unsupported".into())
    }

    fn click_verified_alt_until(
        &mut self,
        _x: i32,
        _y: i32,
        _expected_swapped: bool,
        _deadline: std::time::Instant,
    ) -> Result<(), String> {
        Err("Verified Alt-click unsupported".into())
    }

    fn button(&mut self, b: Button, d: Dir) -> Result<(), String>;
    fn click(&mut self, b: Button) -> Result<(), String> {
        self.button(b, Dir::Down)?;
        self.button(b, Dir::Up)
    }
    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String>;
}

impl<T: OutputBackend + ?Sized> OutputBackend for Box<T> {
    fn move_rel(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        (**self).move_rel(dx, dy)
    }

    fn move_abs(&mut self, x: i32, y: i32) -> Result<(), String> {
        (**self).move_abs(x, y)
    }

    fn move_abs_physical(&mut self, x: i32, y: i32) -> Result<(), String> {
        (**self).move_abs_physical(x, y)
    }

    fn click_verified_physical(&mut self, x: i32, y: i32) -> Result<(), String> {
        (**self).click_verified_physical(x, y)
    }

    fn click_verified_physical_button(&mut self, x: i32, y: i32, b: Button) -> Result<(), String> {
        (**self).click_verified_physical_button(x, y, b)
    }

    fn click_verified_primary_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        (**self).click_verified_primary_until(x, y, expected_swapped, deadline)
    }

    fn click_verified_control_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        (**self).click_verified_control_until(x, y, expected_swapped, deadline)
    }

    fn click_verified_shift_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        (**self).click_verified_shift_until(x, y, expected_swapped, deadline)
    }

    fn click_verified_alt_until(
        &mut self,
        x: i32,
        y: i32,
        expected_swapped: bool,
        deadline: std::time::Instant,
    ) -> Result<(), String> {
        (**self).click_verified_alt_until(x, y, expected_swapped, deadline)
    }

    fn button(&mut self, b: Button, d: Dir) -> Result<(), String> {
        (**self).button(b, d)
    }

    fn click(&mut self, b: Button) -> Result<(), String> {
        (**self).click(b)
    }

    fn scroll(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        (**self).scroll(dx, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{OverlayCell, Rect};

    fn sample_frame() -> OverlayFrame {
        OverlayFrame {
            level: 1,
            cells: vec![OverlayCell {
                rect: Rect::new(0, 0, 10, 10),
                label: "u".to_string(),
            }],
            highlight: None,
            pointer: None,
            help: None,
        }
    }

    struct MockBackend {
        last_move: Option<(i32, i32)>,
        move_count: usize,
        buttons: Vec<(Button, Dir)>,
        fail_on_up: bool,
        fail_on_down: bool,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                last_move: None,
                move_count: 0,
                buttons: Vec::new(),
                fail_on_up: false,
                fail_on_down: false,
            }
        }
    }

    impl OutputBackend for MockBackend {
        fn move_rel(&mut self, dx: i32, dy: i32) -> Result<(), String> {
            self.last_move = Some((dx, dy));
            self.move_count += 1;
            Ok(())
        }

        fn button(&mut self, b: Button, d: Dir) -> Result<(), String> {
            if self.fail_on_up && d == Dir::Up {
                return Err("button release failure".to_string());
            }
            if self.fail_on_down && d == Dir::Down {
                return Err("button press failure".to_string());
            }
            self.buttons.push((b, d));
            Ok(())
        }

        fn scroll(&mut self, _dx: i32, _dy: i32) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn physical_move_fails_closed_on_legacy_backend() {
        let mut backend: Box<dyn OutputBackend> = Box::new(MockBackend::new());
        assert!(backend.move_abs_physical(-10, 20).is_err());
        assert!(backend.click_verified_physical(-10, 20).is_err());
        assert!(
            backend
                .click_verified_primary_until(-10, 20, false, std::time::Instant::now())
                .is_err()
        );
        assert!(
            backend
                .click_verified_control_until(-10, 20, false, std::time::Instant::now())
                .is_err()
        );
        for b in [Button::Left, Button::Right, Button::Middle] {
            assert!(backend.click_verified_physical_button(-10, 20, b).is_err());
        }
        let mut legacy = Box::new(MockBackend::new());
        assert!(
            legacy
                .click_verified_physical_button(-10, 20, Button::Right)
                .is_err()
        );
        assert!(legacy.buttons.is_empty());
    }

    #[test]
    fn t01_move_rel_records_displacement() {
        let mut b = MockBackend::new();
        b.move_rel(10, -5).unwrap();
        assert_eq!(b.last_move, Some((10, -5)));
        assert_eq!(b.move_count, 1);
    }

    #[test]
    fn t02_move_rel_chain_accumulates() {
        let mut b = MockBackend::new();
        b.move_rel(10, 0).unwrap();
        b.move_rel(5, 3).unwrap();
        assert_eq!(b.last_move, Some((5, 3)));
        assert_eq!(b.move_count, 2);
    }

    #[test]
    fn t03_button_succeeds() {
        let mut b = MockBackend::new();
        assert!(b.button(Button::Left, Dir::Down).is_ok());
        assert!(b.button(Button::Right, Dir::Up).is_ok());
    }

    #[test]
    fn t04_scroll_succeeds() {
        let mut b = MockBackend::new();
        assert!(b.scroll(0, 1).is_ok());
        assert!(b.scroll(-1, 0).is_ok());
    }

    #[test]
    fn t05_click_dispatches_balanced_down_and_up() {
        let mut b = MockBackend::new();
        b.click(Button::Left).unwrap();
        assert_eq!(
            b.buttons,
            vec![(Button::Left, Dir::Down), (Button::Left, Dir::Up)]
        );
    }

    #[test]
    fn t07_null_overlay_accepts_frames_and_hide() {
        let mut overlay = NullOverlay;
        assert!(overlay.show(&sample_frame()).is_ok());
        assert!(overlay.hide().is_ok());
    }

    #[test]
    fn t08_overlay_backend_is_object_safe() {
        let mut renderers: Vec<Box<dyn OverlayBackend>> = vec![Box::new(NullOverlay)];
        renderers[0].show(&sample_frame()).unwrap();
        renderers[0].hide().unwrap();
    }

    #[test]
    fn t09_failed_press_aborts_before_release() {
        let mut b = MockBackend::new();
        b.fail_on_down = true;
        let res = b.click(Button::Left);
        assert_eq!(res.unwrap_err(), "button press failure");
        assert!(
            b.buttons.is_empty(),
            "a failed press must not be followed by a release"
        );
    }

    #[test]
    fn t06_click_propagates_error_on_failure() {
        let mut b = MockBackend::new();
        b.fail_on_up = true;
        let res = b.click(Button::Right);
        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), "button release failure");
    }
}
