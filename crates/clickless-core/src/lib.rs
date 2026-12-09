pub const LEADER_HOLD_MS: u64 = 200;

pub mod backend;
pub mod config;
pub mod grid;
pub mod hints;
pub mod practice;

/// Home screen view model: a pure model for the native first-run window.
/// The native window renders this and sends back the chosen action, so wording,
/// state reporting, and button order are validated across platforms.
pub mod home {
    use crate::LogicalKey;

    /// What the home screen offers, in the order the buttons appear.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HomeAction {
        StartPractice,
        OpenSettings,
        TogglePause,
        Quit,
    }

    impl HomeAction {
        pub const ALL: [HomeAction; 4] = [
            HomeAction::StartPractice,
            HomeAction::OpenSettings,
            HomeAction::TogglePause,
            HomeAction::Quit,
        ];

        /// Button label. The pause button names the action it performs, not
        /// the current state, so it never lies about what a click will do.
        pub fn label(self, enabled: bool) -> &'static str {
            match self {
                HomeAction::StartPractice => "Start practice",
                HomeAction::OpenSettings => "Open Settings",
                HomeAction::TogglePause => {
                    if enabled {
                        "Pause pointer control"
                    } else {
                        "Resume pointer control"
                    }
                }
                HomeAction::Quit => "Quit",
            }
        }
    }

    /// User-facing name of an activation key, shared with the practice dialog
    /// so the two screens never spell the same key differently.
    pub fn key_name(key: LogicalKey) -> &'static str {
        match key {
            LogicalKey::CapsLock => "CapsLock",
            LogicalKey::Space => "Space",
            LogicalKey::ControlLeft => "Left Ctrl",
            LogicalKey::ShiftLeft => "Left Shift",
            _ => "the activation key",
        }
    }

    /// Everything the home screen shows. Built from live state so the status
    /// line and the pause label can never disagree with the runtime.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HomeView {
        pub title: String,
        /// One line saying whether pointer control is on, and naming the
        /// activation key so a first-time user knows what to hold.
        pub status: String,
        /// Longer line explaining what will happen, shown before the global
        /// capture starts.
        pub explanation: String,
        /// Whether this is the user's first run, which puts keyboard focus on
        /// Start practice.
        pub first_run: bool,
        pub enabled: bool,
    }

    impl HomeView {
        /// Builds the view from the enabled flag, the saved activation key and
        /// whether practice has been completed.
        pub fn build(enabled: bool, leader: LogicalKey, practice_completed: bool) -> Self {
            let key = key_name(leader);
            let status = if enabled {
                format!(
                    "Pointer control is ON. Hold {key} to open the grid. Tap Left Control for free pointer movement."
                )
            } else {
                format!("Pointer control is PAUSED. Hold {key} once it is resumed.")
            };
            let explanation = if practice_completed {
                "Change any setting in Settings. Practice can be run again at any time.".to_string()
            } else {
                format!(
                    "First run: Start practice walks through the activation key and the grid. \
                     Practice suspends keyboard capture, so it cannot move or click anything \
                     while you learn. Hold {key} afterwards to open the grid. Tap Left Control for free pointer movement."
                )
            };
            Self {
                title: "Clickless".to_string(),
                status,
                explanation,
                first_run: !practice_completed,
                enabled,
            }
        }

        /// Label of every button, in display order.
        pub fn button_labels(&self) -> Vec<&'static str> {
            HomeAction::ALL
                .iter()
                .map(|action| action.label(self.enabled))
                .collect()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn t01_status_states_on_and_names_the_activation_key() {
            let view = HomeView::build(true, LogicalKey::CapsLock, true);
            assert!(view.status.contains("ON"));
            assert!(view.status.contains("CapsLock"));
        }

        #[test]
        fn t02_status_reports_paused_without_claiming_the_pointer_is_live() {
            let view = HomeView::build(false, LogicalKey::Space, true);
            assert!(view.status.contains("PAUSED"));
            assert!(view.status.contains("Space"));
            assert!(!view.status.contains("is ON"));
        }

        #[test]
        fn t03_pause_button_names_the_action_and_follows_the_state() {
            let on = HomeView::build(true, LogicalKey::CapsLock, true);
            assert_eq!(
                on.button_labels(),
                vec![
                    "Start practice",
                    "Open Settings",
                    "Pause pointer control",
                    "Quit"
                ]
            );
            let off = HomeView::build(false, LogicalKey::CapsLock, true);
            assert_eq!(off.button_labels()[2], "Resume pointer control");
        }

        #[test]
        fn t04_first_run_explains_that_capture_is_suspended() {
            let first = HomeView::build(true, LogicalKey::CapsLock, false);
            assert!(first.first_run);
            assert!(first.explanation.contains("First run"));
            assert!(
                first.explanation.contains("suspends"),
                "a first-time user must learn that practice cannot click"
            );
            let returning = HomeView::build(true, LogicalKey::CapsLock, true);
            assert!(!returning.first_run);
            assert!(!returning.explanation.contains("First run"));
        }

        #[test]
        fn t05_every_activation_key_is_named_readably() {
            for key in [
                LogicalKey::CapsLock,
                LogicalKey::Space,
                LogicalKey::ControlLeft,
                LogicalKey::ShiftLeft,
            ] {
                let name = key_name(key);
                assert!(!name.is_empty());
                assert!(!name.contains('_'), "{name} is not a readable key name");
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Initial,
    Mouse,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogicalKey {
    A,
    B,
    C,
    E,
    G,
    N,
    P,
    Q,
    R,
    T,
    V,
    X,
    Y,
    Z,
    Semicolon,
    Slash,
    Backspace,
    CapsLock,
    ShiftLeft,
    ControlLeft,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    H,
    J,
    K,
    L,
    U,
    I,
    O,
    F,
    D,
    W,
    S,
    M,
    Comma,
    Dot,
    Space,
    Esc,
}

impl LogicalKey {
    fn is_passthrough_modifier(self) -> bool {
        matches!(self, Self::ShiftLeft | Self::ControlLeft)
    }

    /// Short overlay label for this key.
    pub fn label(&self) -> &'static str {
        match self {
            LogicalKey::CapsLock => "caps",
            LogicalKey::ShiftLeft => "shiftleft",
            LogicalKey::ControlLeft => "controlleft",
            LogicalKey::ArrowLeft => "left",
            LogicalKey::ArrowRight => "right",
            LogicalKey::ArrowUp => "up",
            LogicalKey::ArrowDown => "down",
            LogicalKey::A => "a",
            LogicalKey::B => "b",
            LogicalKey::C => "c",
            LogicalKey::E => "e",
            LogicalKey::G => "g",
            LogicalKey::N => "n",
            LogicalKey::P => "p",
            LogicalKey::Q => "q",
            LogicalKey::R => "r",
            LogicalKey::T => "t",
            LogicalKey::V => "v",
            LogicalKey::X => "x",
            LogicalKey::Y => "y",
            LogicalKey::Z => "z",
            LogicalKey::Semicolon => ";",
            LogicalKey::Slash => "/",
            LogicalKey::Backspace => "backspace",
            LogicalKey::H => "h",
            LogicalKey::J => "j",
            LogicalKey::K => "k",
            LogicalKey::L => "l",
            LogicalKey::U => "u",
            LogicalKey::I => "i",
            LogicalKey::O => "o",
            LogicalKey::F => "f",
            LogicalKey::D => "d",
            LogicalKey::W => "w",
            LogicalKey::S => "s",
            LogicalKey::M => "m",
            LogicalKey::Comma => ",",
            LogicalKey::Dot => ".",
            LogicalKey::Space => "space",
            LogicalKey::Esc => "esc",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: LogicalKey,
    pub phase: Phase,
}

impl KeyEvent {
    pub fn new(key: LogicalKey, phase: Phase) -> Self {
        Self { key, phase }
    }
}

/// What a hook must do with one keyboard event. The suppression decision is
/// per event, never inferred from the active layer: keys the engine did not
/// consume must reach the focused application unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// True when the engine handled the event and the hook must suppress it.
    pub consumed: bool,
    /// The action the event produced, if any.
    pub action: Option<Action>,
}

impl Outcome {
    /// The pass-through result: unconsumed, no action.
    pub const PASS: Outcome = Outcome {
        consumed: false,
        action: None,
    };

    /// Convenience for callers that only need the action.
    pub fn is_pass(&self) -> bool {
        !self.consumed && self.action.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    SpeedDown,
    SpeedUp,
    ClickLeft,
    ClickRight,
    ScrollUp,
    ScrollDown,
    EnterGrid,
    MoveTo(i64, i64),
    ClickAt(i64, i64),
    DragTo(i64, i64),
    DragEnd,
}

pub const START_SPEED_PX_S: u64 = 300;
pub const MAX_SPEED_PX_S: u64 = 3000;
pub const RAMP_MS: u64 = 500;
pub const MULT_MIN_PCT: u64 = 25;
pub const MULT_MAX_PCT: u64 = 800;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

fn direction_of(action: Action) -> Option<Direction> {
    match action {
        Action::MoveLeft => Some(Direction::Left),
        Action::MoveRight => Some(Direction::Right),
        Action::MoveUp => Some(Direction::Up),
        Action::MoveDown => Some(Direction::Down),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MotionConfig {
    pub start_speed_px_s: u64,
    pub max_speed_px_s: u64,
    pub ramp_ms: u64,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            start_speed_px_s: START_SPEED_PX_S,
            max_speed_px_s: MAX_SPEED_PX_S,
            ramp_ms: RAMP_MS,
        }
    }
}

#[derive(Debug)]
pub struct StateMachine {
    layer: Layer,
    leader_key: LogicalKey,
    bindings: std::collections::HashMap<LogicalKey, Action>,
    motion: MotionConfig,
    /// Leader hold time before Mouse capture. Defaults to LEADER_HOLD_MS;
    /// the Settings editor overrides it per config.
    hold_ms: u64,
    grid_nav: Option<grid::GridNavigator>,
    grid_returns_to_mouse: bool,
    grid_cursor: Option<(i64, i64)>,
    drag_active: bool,
    leader_pressed_at: Option<u64>,
    leader_tap_interrupted: bool,
    shift_tap_pressed_at: Option<u64>,
    shift_tap_interrupted: bool,
    free_key_pressed_at: Option<u64>,
    free_key_tap_interrupted: bool,
    held: Vec<(LogicalKey, Direction, u64)>,
    ramp_elapsed_ms: u64,
    mult_pct: u64,
    paused: bool,
    /// Count of invalid printable presses swallowed while Grid owns input.
    /// Renderers can flash on change; geometry never changes for feedback.
    invalid_presses: u64,
    shift_tap_grid: bool,
}

impl StateMachine {
    pub fn new() -> Self {
        Self::with_config(
            LogicalKey::CapsLock,
            default_bindings(),
            MotionConfig::default(),
        )
    }

    pub fn with_config(
        leader_key: LogicalKey,
        bindings: std::collections::HashMap<LogicalKey, Action>,
        motion: MotionConfig,
    ) -> Self {
        Self {
            layer: Layer::Initial,
            leader_key,
            bindings,
            motion,
            hold_ms: LEADER_HOLD_MS,
            grid_nav: None,
            grid_returns_to_mouse: false,
            grid_cursor: None,
            drag_active: false,
            leader_pressed_at: None,
            leader_tap_interrupted: false,
            shift_tap_pressed_at: None,
            shift_tap_interrupted: false,
            free_key_pressed_at: None,
            free_key_tap_interrupted: false,
            held: Vec::new(),
            ramp_elapsed_ms: 0,
            mult_pct: 100,
            paused: false,
            invalid_presses: 0,
            shift_tap_grid: true,
        }
    }

    pub fn enable_grid(&mut self, screen_width: i64, screen_height: i64, config: grid::GridConfig) {
        self.enable_grid_with_monitors(
            vec![grid::Rect::new(0, 0, screen_width, screen_height)],
            (0, 0),
            config,
        );
    }

    pub fn enable_grid_with_monitors(
        &mut self,
        monitors: Vec<grid::Rect>,
        cursor: (i64, i64),
        config: grid::GridConfig,
    ) {
        self.grid_nav = Some(grid::GridNavigator::with_monitors(monitors, cursor, config));
    }

    /// Re-points the grid at a new monitor list after a display change, as on
    /// a monitor attach, detach or resize. Any active grid is dropped first so
    /// a selection made against the old geometry cannot resolve against the
    /// new one. Returns whether a usable monitor is available afterwards.
    pub fn set_grid_monitors(&mut self, monitors: Vec<grid::Rect>, cursor: (i64, i64)) -> bool {
        let Some(nav) = self.grid_nav.as_mut() else {
            return !monitors.is_empty();
        };
        let usable = nav.set_monitors(monitors, cursor);
        if !usable || self.layer == Layer::Grid {
            // Leaving the Grid layer keeps the pointer out of a dead grid,
            // and drops an active grid whose cells were positioned for the old geometry.
            self.exit_to_initial();
        }
        usable
    }

    /// Whether the grid currently has a display it can aim at.
    pub fn grid_has_usable_monitor(&self) -> bool {
        self.grid_nav
            .as_ref()
            .is_some_and(grid::GridNavigator::has_usable_monitor)
    }

    /// Overlay description for the active grid level, if any.
    pub fn grid_overlay(&self) -> Option<grid::OverlayFrame> {
        let mut frame = self.grid_nav.as_ref().and_then(|nav| nav.overlay_frame())?;
        frame.pointer = self.grid_cursor;
        Some(frame)
    }

    pub fn layer(&self) -> Layer {
        self.layer
    }

    /// True while the leader is held in Initial but capture has not
    /// promoted yet. Observable so models can distinguish "tap" from "hold"
    /// without tracking wall time.
    pub fn is_leader_armed(&self) -> bool {
        self.layer == Layer::Initial && self.leader_pressed_at.is_some()
    }

    /// Cancels pending modifier taps when a platform receives an unmapped key.
    pub fn interrupt_pending_taps(&mut self) {
        self.leader_tap_interrupted = true;
        self.shift_tap_interrupted = true;
        self.free_key_tap_interrupted = true;
    }

    /// Milliseconds since the arming leader press at `now_ms`, if armed.
    /// Pure query for models and hold-progress UI.
    pub fn leader_hold_ms(&self, now_ms: u64) -> Option<u64> {
        if self.layer == Layer::Initial {
            self.leader_pressed_at
                .map(|start| now_ms.saturating_sub(start))
        } else {
            None
        }
    }

    /// Invalid presses swallowed in Grid so far. A renderer flash hook.
    pub fn invalid_presses(&self) -> u64 {
        self.invalid_presses
    }

    /// The running leader/motion configuration, for callers that need to
    /// re-seed an editor from live state.
    pub fn config(&self) -> &MotionConfig {
        &self.motion
    }

    pub fn leader_key(&self) -> LogicalKey {
        self.leader_key
    }

    pub fn bindings(&self) -> &std::collections::HashMap<LogicalKey, Action> {
        &self.bindings
    }

    pub fn grid_config(&self) -> Option<&grid::GridConfig> {
        self.grid_nav.as_ref().map(|nav| nav.config())
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Pauses capture. Pausing forces an exit from any active layer, ending a
    /// held drag first, so no button stays pressed while paused. Returns the
    /// action the caller must execute to release app-held output, if any.
    pub fn set_paused(&mut self, paused: bool) -> Option<Action> {
        self.paused = paused;
        if paused { self.force_exit() } else { None }
    }

    /// Tray-level grid toggle: shows the overlay grid without a leader hold.
    /// No-op while paused, without grid support, or already shown.
    pub fn show_grid(&mut self) -> Option<Action> {
        if self.paused || self.layer == Layer::Grid {
            return None;
        }
        self.enter_grid();
        None
    }

    /// Public escape hatch: full reset to the initial layer, releasing any
    /// app-held drag button. Used by pause and by the tray hide command.
    pub fn force_exit(&mut self) -> Option<Action> {
        self.exit_to_initial()
    }

    /// Applies a new configuration at a safe boundary: exits any active
    /// layer first (ending a held drag), then swaps leader, bindings and
    /// motion. Grid monitors are untouched; the hook re-arms them from the
    /// applied monitor list separately.
    pub fn reconfigure(
        &mut self,
        leader_key: LogicalKey,
        bindings: std::collections::HashMap<LogicalKey, Action>,
        motion: MotionConfig,
    ) {
        self.exit_to_initial();
        self.leader_key = leader_key;
        self.bindings = bindings;
        self.motion = motion;
    }

    pub fn poll(&mut self, now_ms: u64) {
        if self.layer == Layer::Initial
            && let Some(start) = self.leader_pressed_at
            && now_ms.saturating_sub(start) >= self.hold_ms
            && !self.enter_grid()
        {
            self.layer = Layer::Mouse;
        }
        // Built-in modifiers remain available for delayed OS chords.
        // Only short, unused taps activate Grid or free movement.
    }

    /// Overrides the leader-hold threshold from config. Zero never reaches
    /// here: `Config::validate` rejects it before Apply.
    pub fn set_hold_ms(&mut self, hold_ms: u64) {
        self.hold_ms = hold_ms.max(1);
    }

    pub fn hold_ms(&self) -> u64 {
        self.hold_ms
    }

    pub fn set_shift_tap_grid(&mut self, enabled: bool) {
        self.shift_tap_grid = enabled;
        if !enabled {
            self.shift_tap_pressed_at = None;
            self.shift_tap_interrupted = false;
        }
    }

    pub fn shift_tap_grid(&self) -> bool {
        self.shift_tap_grid
    }

    /// Event entry point for existing callers: returns only the action.
    pub fn on_event(&mut self, event: KeyEvent, now_ms: u64) -> Option<Action> {
        self.on_event_outcome(event, now_ms).action
    }

    /// Processes one event and reports whether the engine consumed it. The
    /// hook suppresses only consumed events; everything else passes through.
    pub fn on_event_outcome(&mut self, event: KeyEvent, now_ms: u64) -> Outcome {
        if self.paused {
            return Outcome::PASS;
        }
        self.poll(now_ms);
        let leader = self.leader_key;
        if event.phase == Phase::Press && event.key != leader && self.leader_pressed_at.is_some() {
            self.leader_tap_interrupted = true;
        }
        if event.phase == Phase::Press
            && event.key != LogicalKey::ShiftLeft
            && self.shift_tap_pressed_at.is_some()
        {
            self.shift_tap_interrupted = true;
        }
        if event.phase == Phase::Press
            && event.key != LogicalKey::ControlLeft
            && self.free_key_pressed_at.is_some()
        {
            self.free_key_tap_interrupted = true;
        }

        if self.shift_tap_grid
            && event.key == LogicalKey::ShiftLeft
            && leader != LogicalKey::ShiftLeft
            && matches!(self.layer, Layer::Initial | Layer::Grid)
        {
            match event.phase {
                Phase::Press => {
                    self.shift_tap_pressed_at = Some(now_ms);
                    self.shift_tap_interrupted = false;
                    // Grid shortcut presses are consumed inside an active grid.
                    if self.layer == Layer::Grid {
                        return self.event_outcome(None);
                    }
                }
                Phase::Release => {
                    let was_grid_open = self.layer == Layer::Grid;
                    let started_at = self.shift_tap_pressed_at.take();
                    if !was_grid_open
                        && !self.shift_tap_interrupted
                        && started_at
                            .is_some_and(|start| now_ms.saturating_sub(start) < self.hold_ms)
                    {
                        self.show_grid();
                    }
                }
            }
            return Outcome::PASS;
        }

        // Ctrl held: arrows/chars belong to the app (Ctrl+Arrow word jump,
        // Ctrl+letter shortcuts). Pass through so free-mode arrows never
        // steal OS chords while Ctrl is down.
        if self.free_key_pressed_at.is_some()
            && event.key != LogicalKey::ControlLeft
            && !(event.phase == Phase::Release
                && self.held.iter().any(|(key, _, _)| *key == event.key))
        {
            // Mark the tap interrupted, but still let the key through.
            if event.phase == Phase::Press {
                self.free_key_tap_interrupted = true;
            }
            return Outcome::PASS;
        }

        if event.key == LogicalKey::ControlLeft
            && leader != LogicalKey::ControlLeft
            && matches!(self.layer, Layer::Initial | Layer::Mouse)
        {
            match event.phase {
                Phase::Press => {
                    self.free_key_pressed_at = Some(now_ms);
                    self.free_key_tap_interrupted = false;
                }
                Phase::Release => {
                    let started_at = self.free_key_pressed_at.take();
                    // Tap-toggle only. A long hold does nothing on release,
                    // so Ctrl+Arrow / Ctrl+letter while held always reaches
                    // the app. Plain arrows move after tap-toggle into Mouse.
                    if started_at.is_some_and(|start| {
                        now_ms.saturating_sub(start) < self.hold_ms
                            && !self.free_key_tap_interrupted
                    }) {
                        if self.layer == Layer::Mouse {
                            self.exit_to_initial();
                        } else {
                            self.layer = Layer::Mouse;
                        }
                    }
                }
            }
            return Outcome::PASS;
        }

        if self.layer == Layer::Initial && event.key == leader && event.phase == Phase::Press {
            self.leader_pressed_at = Some(now_ms);
            self.leader_tap_interrupted = false;
            return if leader.is_passthrough_modifier() {
                Outcome::PASS
            } else {
                self.event_outcome(None)
            };
        }
        if self.layer == Layer::Initial && event.key == leader && event.phase == Phase::Release {
            self.leader_pressed_at = None;
            return if leader.is_passthrough_modifier() {
                Outcome::PASS
            } else {
                self.event_outcome(None)
            };
        }
        if (self.layer == Layer::Mouse || self.layer == Layer::Grid)
            && event.key == leader
            && event.phase == Phase::Release
        {
            let action = self
                .leader_pressed_at
                .take()
                .and_then(|_| self.exit_to_initial());
            return if leader.is_passthrough_modifier() {
                Outcome {
                    consumed: false,
                    action,
                }
            } else {
                self.event_outcome(action)
            };
        }
        if (self.layer == Layer::Mouse || self.layer == Layer::Grid)
            && event.key == leader
            && event.phase == Phase::Press
        {
            // The leader belongs to the engine while capture is active: hold
            // repeats and extra presses must never leak into the app.
            return if leader.is_passthrough_modifier() {
                Outcome::PASS
            } else {
                self.event_outcome(None)
            };
        }
        if (self.layer == Layer::Mouse || self.layer == Layer::Grid)
            && event.key == LogicalKey::Esc
            && event.phase == Phase::Press
        {
            let action = self.exit_to_initial();
            return self.event_outcome(action);
        }

        if self.layer == Layer::Grid {
            if let Some(nav) = self.grid_nav.as_mut() {
                let handled = match event.phase {
                    Phase::Press => nav.on_key_press(event.key),
                    Phase::Release => nav.on_key_release(event.key),
                };
                if let Some(act) = handled {
                    let action = self.map_grid_action(act);
                    return self.event_outcome(action);
                }
                // Repeats and releases of grid keys return None from the nav,
                // but the grid owns them: they must never leak into the app.
                if nav.is_grid_key(event.key) {
                    return self.event_outcome(None);
                }
                // Any other mapped key pressed while the overlay owns
                // attention is invalid input: swallow it so it never types
                // into the app beneath the grid. Unmapped OS keys (PrintScreen,
                // Win+Shift+S) never reach this arm; the hook passes those
                // through before translation. Releases stay swallowed to keep
                // press/release balanced from the app's view.
                if event.phase == Phase::Press && nav.overlay_frame().is_some() {
                    self.invalid_presses += 1;
                }
                return self.event_outcome(None);
            }
            return Outcome::PASS;
        }

        match (self.layer, event.phase) {
            (Layer::Mouse, Phase::Press) => {
                let Some(action) = self.bindings.get(&event.key).copied() else {
                    return Outcome::PASS;
                };
                if action == Action::EnterGrid {
                    let action = self.enter_grid().then_some(action);
                    return self.event_outcome(action);
                }
                if let Some(dir) = direction_of(action) {
                    if !self.held.iter().any(|(k, _, _)| *k == event.key) {
                        self.held.push((event.key, dir, 0));
                    }
                } else if action == Action::SpeedUp {
                    self.mult_pct = (self.mult_pct * 2).min(MULT_MAX_PCT);
                } else if action == Action::SpeedDown {
                    self.mult_pct = (self.mult_pct / 2).max(MULT_MIN_PCT);
                }
                self.event_outcome(Some(action))
            }
            (Layer::Mouse, Phase::Release) => {
                let was_bound = self.bindings.contains_key(&event.key);
                self.held.retain(|(k, _, _)| *k != event.key);
                if self.held.is_empty() {
                    self.ramp_elapsed_ms = 0;
                }
                if was_bound {
                    self.event_outcome(None)
                } else {
                    Outcome::PASS
                }
            }
            _ => Outcome::PASS,
        }
    }

    /// Wraps an optional action in an Outcome. Any event that reaches a
    /// bound path is consumed, even when it produces no action (repeat
    /// presses inside the grid, releases of bound direction keys).
    fn event_outcome(&self, action: Option<Action>) -> Outcome {
        Outcome {
            consumed: true,
            action,
        }
    }

    fn enter_grid(&mut self) -> bool {
        let Some(nav) = self.grid_nav.as_mut() else {
            return false;
        };
        if let Some(cursor) = self.grid_cursor {
            nav.activate_at(cursor);
        } else {
            nav.activate();
        }
        self.grid_returns_to_mouse = self.layer == Layer::Mouse;
        self.layer = Layer::Grid;
        true
    }

    fn map_grid_action(&mut self, act: grid::GridNavAction) -> Option<Action> {
        match act {
            grid::GridNavAction::MoveCursorTo(x, y) => {
                self.grid_cursor = Some((x, y));
                Some(Action::MoveTo(x, y))
            }
            grid::GridNavAction::Nudge(dx, dy) => {
                let (x, y) = self.grid_cursor.unwrap_or((0, 0));
                let target = (x + dx, y + dy);
                self.grid_cursor = Some(target);
                Some(Action::MoveTo(target.0, target.1))
            }
            grid::GridNavAction::ClickAt(x, y) => {
                self.grid_cursor = Some((x, y));
                if self.leader_pressed_at.is_some() {
                    if let Some(nav) = self.grid_nav.as_mut() {
                        nav.activate();
                    }
                } else if self.grid_returns_to_mouse {
                    self.layer = Layer::Mouse;
                } else {
                    self.layer = Layer::Initial;
                }
                Some(Action::ClickAt(x, y))
            }
            grid::GridNavAction::StartDrag(x, y) => {
                self.grid_cursor = Some((x, y));
                self.drag_active = true;
                self.layer = Layer::Mouse;
                Some(Action::DragTo(x, y))
            }
            grid::GridNavAction::EnterFreeMode(x, y) => {
                self.grid_cursor = Some((x, y));
                self.layer = Layer::Mouse;
                Some(Action::MoveTo(x, y))
            }
            grid::GridNavAction::HideOverlay => {
                self.layer = Layer::Mouse;
                None
            }
            grid::GridNavAction::ShowOverlayLevel1 | grid::GridNavAction::ShowOverlayLevel2(_) => {
                None
            }
        }
    }

    fn exit_to_initial(&mut self) -> Option<Action> {
        if let Some(nav) = self.grid_nav.as_mut() {
            nav.deactivate();
        }
        self.leader_pressed_at = None;
        self.leader_tap_interrupted = false;
        self.free_key_pressed_at = None;
        self.free_key_tap_interrupted = false;
        self.grid_cursor = None;
        self.grid_returns_to_mouse = false;
        self.held.clear();
        self.ramp_elapsed_ms = 0;
        self.mult_pct = 100;
        self.layer = Layer::Initial;
        let end_drag = self.drag_active.then_some(Action::DragEnd);
        self.drag_active = false;
        end_drag
    }

    pub fn current_speed_px_s(&self) -> u64 {
        if self.held.is_empty() {
            0
        } else {
            self.ramp_speed(self.ramp_elapsed_ms) * self.mult_pct / 100
        }
    }

    pub fn tick(&mut self, dt_ms: u64) -> Vec<(i64, i64)> {
        if self.paused || self.held.is_empty() {
            return Vec::new();
        }
        let speed = self.ramp_speed(self.ramp_elapsed_ms) * self.mult_pct / 100;
        self.ramp_elapsed_ms = (self.ramp_elapsed_ms + dt_ms).min(self.motion.ramp_ms);
        let mut moves = Vec::with_capacity(self.held.len());
        for entry in self.held.iter_mut() {
            let acc = entry.2 as u128 + speed as u128 * dt_ms as u128;
            let px = (acc / 1000).min(i64::MAX as u128) as i64;
            entry.2 = (acc % 1000) as u64;
            let disp = match entry.1 {
                Direction::Left => (-px, 0),
                Direction::Right => (px, 0),
                Direction::Up => (0, -px),
                Direction::Down => (0, px),
            };
            moves.push(disp);
        }
        moves
    }

    pub fn speed_px_s_at(elapsed_ms: u64) -> u64 {
        Self::speed_px_s_at_with_motion(&MotionConfig::default(), elapsed_ms)
    }

    pub fn speed_px_s_at_with_motion(motion: &MotionConfig, elapsed_ms: u64) -> u64 {
        let ramp = if motion.ramp_ms == 0 {
            1
        } else {
            motion.ramp_ms
        };
        motion.start_speed_px_s
            + (motion
                .max_speed_px_s
                .saturating_sub(motion.start_speed_px_s))
                * elapsed_ms.min(ramp)
                / ramp
    }

    fn ramp_speed(&self, elapsed_ms: u64) -> u64 {
        Self::speed_px_s_at_with_motion(&self.motion, elapsed_ms)
    }
}

pub fn default_bindings() -> std::collections::HashMap<LogicalKey, Action> {
    let mut map = std::collections::HashMap::new();
    map.insert(LogicalKey::H, Action::MoveLeft);
    map.insert(LogicalKey::J, Action::MoveRight);
    map.insert(LogicalKey::K, Action::MoveUp);
    map.insert(LogicalKey::L, Action::MoveDown);
    map.insert(LogicalKey::ArrowLeft, Action::MoveLeft);
    map.insert(LogicalKey::ArrowRight, Action::MoveRight);
    map.insert(LogicalKey::ArrowUp, Action::MoveUp);
    map.insert(LogicalKey::ArrowDown, Action::MoveDown);
    map.insert(LogicalKey::U, Action::SpeedDown);
    map.insert(LogicalKey::O, Action::SpeedUp);
    map.insert(LogicalKey::F, Action::ClickLeft);
    map.insert(LogicalKey::D, Action::ClickRight);
    map.insert(LogicalKey::W, Action::ScrollUp);
    map.insert(LogicalKey::S, Action::ScrollDown);
    map.insert(LogicalKey::Space, Action::EnterGrid);
    map
}

impl Default for StateMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use LogicalKey::*;
    use Phase::*;

    fn press(key: LogicalKey) -> KeyEvent {
        KeyEvent::new(key, Press)
    }

    fn release(key: LogicalKey) -> KeyEvent {
        KeyEvent::new(key, Release)
    }

    fn enter_mouse(sm: &mut StateMachine) {
        sm.on_event(press(CapsLock), 0);
        sm.poll(LEADER_HOLD_MS);
    }

    #[test]
    fn t42_grid_mode_activation_and_navigation() {
        let mut sm = StateMachine::new();
        let mut bindings = default_bindings();
        bindings.insert(LogicalKey::Space, Action::EnterGrid);
        sm.bindings = bindings;
        sm.enable_grid(1920, 1080, grid::GridConfig::default());

        enter_mouse(&mut sm);
        assert_eq!(sm.layer(), Layer::Grid);

        // Grid Level 1: press K (center cell)
        let _ = sm.on_event(press(LogicalKey::K), 400);
        assert_eq!(sm.layer(), Layer::Grid);

        // Grid Level 2: press K (center subcell)
        let act2 = sm.on_event(press(LogicalKey::K), 500);
        assert_eq!(act2, Some(Action::MoveTo(959, 540)));
    }

    fn grid_machine_with(config: grid::GridConfig) -> StateMachine {
        let mut bindings = default_bindings();
        bindings.insert(LogicalKey::Space, Action::EnterGrid);
        let mut sm =
            StateMachine::with_config(LogicalKey::CapsLock, bindings, MotionConfig::default());
        sm.enable_grid(1920, 1080, config);
        sm
    }

    fn grid_machine() -> StateMachine {
        grid_machine_with(grid::GridConfig::default())
    }

    fn enter_grid(sm: &mut StateMachine) {
        enter_mouse(sm);
        if sm.layer() == Layer::Mouse {
            sm.on_event(press(LogicalKey::Space), 300);
        }
    }

    #[test]
    fn t43_grid_release_after_subgrid_click() {
        let mut sm = grid_machine_with(grid::GridConfig {
            auto_free_mode_after_move: false,
            ..grid::GridConfig::default()
        });
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        assert_eq!(sm.on_event(press(K), 500), Some(Action::MoveTo(959, 540)));
        assert_eq!(
            sm.on_event(release(K), 600),
            Some(Action::ClickAt(959, 540))
        );
        assert_eq!(sm.layer(), Layer::Grid);
    }

    #[test]
    fn t44_grid_nudge_returns_absolute_moves() {
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        assert_eq!(sm.on_event(press(K), 500), Some(Action::MoveTo(959, 540)));
        assert_eq!(sm.on_event(press(J), 510), Some(Action::MoveTo(959, 545)));
        assert_eq!(sm.on_event(press(L), 520), Some(Action::MoveTo(964, 545)));
    }

    #[test]
    fn t45_grid_overlay_frames_follow_grid_state() {
        let mut sm = grid_machine();
        assert!(sm.grid_overlay().is_none());
        enter_grid(&mut sm);
        let level1 = sm.grid_overlay().unwrap();
        assert_eq!(level1.level, 1);
        assert_eq!(level1.cells.len(), 9);

        sm.on_event(press(K), 400);
        assert_eq!(sm.grid_overlay().unwrap().level, 2);

        sm.on_event(press(Esc), 500);
        assert_eq!(sm.layer(), Layer::Initial);
        assert!(sm.grid_overlay().is_none());
    }

    #[test]
    fn t51_grid_overlay_highlights_the_selected_cell_and_pointer() {
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        assert!(sm.grid_overlay().unwrap().highlight.is_none());
        assert!(sm.grid_overlay().unwrap().pointer.is_none());

        sm.on_event(press(K), 400);
        let level2 = sm.grid_overlay().unwrap();
        assert_eq!(level2.highlight, Some(grid::Rect::new(640, 360, 640, 360)));
        assert!(level2.pointer.is_none());

        sm.on_event(press(K), 500); // selects the centre subcell
        assert_eq!(sm.grid_overlay().unwrap().pointer, Some((959, 540)));
        assert_eq!(
            sm.grid_overlay().unwrap().highlight,
            Some(grid::Rect::new(853, 480, 213, 120))
        );

        sm.on_event(press(J), 600); // nudge down
        assert_eq!(sm.grid_overlay().unwrap().pointer, Some((959, 545)));
    }

    #[test]
    fn t47_default_bindings_enter_grid_on_space() {
        assert_eq!(
            default_bindings().get(&LogicalKey::Space),
            Some(&Action::EnterGrid)
        );
    }

    #[test]
    fn t48_grid_drag_after_select_starts_and_ends_drag() {
        let mut sm = grid_machine_with(grid::GridConfig {
            drag_after_select: true,
            auto_free_mode_after_move: false,
            ..grid::GridConfig::default()
        });
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        assert_eq!(sm.on_event(press(K), 500), Some(Action::MoveTo(959, 540)));

        // Release starts the drag instead of clicking.
        assert_eq!(sm.on_event(release(K), 600), Some(Action::DragTo(959, 540)));
        assert_eq!(sm.layer(), Layer::Mouse);

        // Flow keys now drag the selected target.
        sm.on_event(press(L), 700);
        assert_eq!(sm.tick(100), vec![(0, 30)]);
        sm.on_event(release(L), 800);

        assert_eq!(sm.on_event(release(CapsLock), 900), Some(Action::DragEnd));
        assert_eq!(sm.layer(), Layer::Initial);
        assert_eq!(sm.on_event(release(CapsLock), 910), None);
    }

    #[test]
    fn t49_grid_esc_during_drag_ends_drag() {
        let mut sm = grid_machine_with(grid::GridConfig {
            drag_after_select: true,
            auto_free_mode_after_move: false,
            ..grid::GridConfig::default()
        });
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        sm.on_event(press(K), 500);
        assert_eq!(sm.on_event(release(K), 600), Some(Action::DragTo(959, 540)));
        assert_eq!(sm.on_event(press(Esc), 700), Some(Action::DragEnd));
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t50_drag_is_opt_in_per_grid_config() {
        assert!(!grid::GridConfig::default().drag_after_select);
    }

    #[test]
    fn t46_grid_uses_monitor_under_cursor() {
        let mut bindings = default_bindings();
        bindings.insert(LogicalKey::Space, Action::EnterGrid);
        let mut sm =
            StateMachine::with_config(LogicalKey::CapsLock, bindings, MotionConfig::default());
        sm.enable_grid_with_monitors(
            vec![
                grid::Rect::new(0, 0, 1920, 1080),
                grid::Rect::new(1920, 0, 2560, 1440),
            ],
            (2500, 700),
            grid::GridConfig::default(),
        );
        enter_grid(&mut sm);
        assert_eq!(
            sm.grid_overlay().unwrap().cells[0].rect,
            grid::Rect::new(1920, 0, 853, 480)
        );
    }

    // state

    #[test]
    fn t01_starts_in_initial_layer() {
        let sm = StateMachine::new();
        assert_eq!(sm.layer(), Layer::Initial);
    }

    // tap-hold leader timing

    #[test]
    fn t02_leader_press_stays_initial_before_threshold() {
        let mut sm = StateMachine::new();
        sm.on_event(press(CapsLock), 0);
        sm.poll(LEADER_HOLD_MS - 1);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t03_leader_hold_enters_mouse_at_threshold() {
        let mut sm = StateMachine::new();
        sm.on_event(press(CapsLock), 0);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    #[test]
    fn t72_configured_hold_ms_moves_the_promotion_threshold() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.hold_ms(), LEADER_HOLD_MS);
        sm.set_hold_ms(350);
        sm.on_event(press(CapsLock), 0);
        sm.poll(349);
        assert_eq!(sm.layer(), Layer::Initial);
        sm.poll(350);
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    #[test]
    fn t04_leader_tap_within_threshold_emits_nothing() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.on_event(press(CapsLock), 0), None);
        assert_eq!(sm.on_event(release(CapsLock), 100), None);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t73_leader_hold_opens_grid_until_release() {
        let mut sm = grid_machine();
        assert_eq!(sm.on_event(press(CapsLock), 0), None);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Grid);
        assert_eq!(sm.on_event(release(CapsLock), 250), None);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t74_custom_shift_hold_opens_grid_without_swallowing_shift() {
        let mut sm =
            StateMachine::with_config(ShiftLeft, default_bindings(), MotionConfig::default());
        sm.enable_grid(1920, 1080, grid::GridConfig::simple());
        assert_eq!(sm.on_event_outcome(press(ShiftLeft), 0), Outcome::PASS);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Grid);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 250), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t75_control_tap_toggles_free_mode_without_swallowing_control() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.on_event_outcome(press(ControlLeft), 0), Outcome::PASS);
        assert_eq!(
            sm.on_event_outcome(release(ControlLeft), 100),
            Outcome::PASS
        );
        assert_eq!(sm.layer(), Layer::Mouse);
        sm.on_event(press(ControlLeft), 200);
        sm.on_event(release(ControlLeft), 300);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t76_modifier_tap_is_cancelled_by_another_key() {
        let mut sm =
            StateMachine::with_config(ShiftLeft, default_bindings(), MotionConfig::default());
        sm.enable_grid(1920, 1080, grid::GridConfig::simple());
        sm.on_event(press(ShiftLeft), 0);
        assert_eq!(sm.on_event_outcome(press(A), 50), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 100), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t77_grid_click_from_hold_stays_visible_until_release() {
        let mut sm =
            StateMachine::with_config(CapsLock, default_bindings(), MotionConfig::default());
        sm.enable_grid(1920, 1080, grid::GridConfig::simple());
        sm.on_event(press(CapsLock), 0);
        sm.poll(LEADER_HOLD_MS);
        sm.on_event(press(U), 250);
        assert!(matches!(
            sm.on_event(press(U), 300),
            Some(Action::ClickAt(_, _))
        ));
        assert_eq!(sm.layer(), Layer::Grid);
        sm.on_event(release(CapsLock), 350);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t78_shift_tap_opens_grid_but_shift_chord_does_not() {
        let mut sm = grid_machine();
        assert_eq!(sm.on_event_outcome(press(ShiftLeft), 0), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 100), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Grid);

        sm.exit_to_initial();
        sm.on_event(press(ShiftLeft), 200);
        sm.on_event(press(A), 250);
        sm.on_event(release(ShiftLeft), 300);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t78b_shift_tap_grid_disabled_leaves_shift_tap_in_initial() {
        let mut sm = grid_machine();
        sm.set_shift_tap_grid(false);
        assert_eq!(sm.on_event_outcome(press(ShiftLeft), 0), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 100), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t79_shift_hold_preserves_delayed_chords() {
        let mut sm = grid_machine();
        assert_eq!(sm.on_event_outcome(press(ShiftLeft), 0), Outcome::PASS);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Initial);
        assert_eq!(sm.on_event_outcome(press(A), 250), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(A), 270), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 300), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Initial);
        sm.on_event(press(ShiftLeft), 400);
        sm.poll(800);
        assert_eq!(sm.on_event_outcome(release(ShiftLeft), 900), Outcome::PASS);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t80_ctrl_hold_passes_chords_then_tap_toggle_moves_with_arrows() {
        let mut sm = grid_machine();
        // Hold Ctrl: nothing is promoted, every chord reaches the app so
        // Ctrl+Arrow / Ctrl+C keep their OS meaning.
        assert_eq!(sm.on_event_outcome(press(ControlLeft), 0), Outcome::PASS);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Initial);
        assert_eq!(sm.on_event_outcome(press(ArrowLeft), 250), Outcome::PASS);
        assert_eq!(
            sm.on_event_outcome(release(ControlLeft), 300),
            Outcome::PASS
        );
        assert_eq!(sm.layer(), Layer::Initial);

        // Quick Ctrl tap toggles free mode; plain arrows then move.
        assert_eq!(sm.on_event_outcome(press(ControlLeft), 400), Outcome::PASS);
        assert_eq!(
            sm.on_event_outcome(release(ControlLeft), 450),
            Outcome::PASS
        );
        assert_eq!(sm.layer(), Layer::Mouse);
        assert_eq!(
            sm.on_event_outcome(press(ArrowLeft), 500),
            Outcome {
                consumed: true,
                action: Some(Action::MoveLeft),
            }
        );
        assert!(sm.on_event_outcome(release(ArrowLeft), 550).consumed);
        // Ctrl held again inside free mode: arrows go to the app again.
        sm.on_event(press(ControlLeft), 600);
        assert_eq!(sm.on_event_outcome(press(ArrowLeft), 650), Outcome::PASS);
        // Second clean tap exits.
        sm.on_event(release(ControlLeft), 700);
        sm.on_event(press(ControlLeft), 800);
        sm.on_event(release(ControlLeft), 850);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t05_leader_release_after_hold_exits_mouse() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(release(CapsLock), 400);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t06_key_before_leader_hold_passes_through() {
        let mut sm = StateMachine::new();
        sm.on_event(press(CapsLock), 0);
        assert_eq!(sm.on_event(press(J), LEADER_HOLD_MS - 50), None);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t07_leader_still_held_long_term_stays_in_mouse() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.poll(10_000);
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    // mouse-layer default bindings

    #[test]
    fn t08_j_yields_move_right() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(J), 300), Some(Action::MoveRight));
    }

    #[test]
    fn t09_h_yields_move_left() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(H), 300), Some(Action::MoveLeft));
    }

    #[test]
    fn t10_k_yields_move_up() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(K), 300), Some(Action::MoveUp));
    }

    #[test]
    fn t11_l_yields_move_down() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(L), 300), Some(Action::MoveDown));
    }

    #[test]
    fn t12_u_yields_speed_down() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(U), 300), Some(Action::SpeedDown));
    }

    #[test]
    fn t13_o_yields_speed_up() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(O), 300), Some(Action::SpeedUp));
    }

    #[test]
    fn t14_f_yields_click_left() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(F), 300), Some(Action::ClickLeft));
    }

    #[test]
    fn t15_d_yields_click_right() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(D), 300), Some(Action::ClickRight));
    }

    #[test]
    fn t16_w_yields_scroll_up() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(W), 300), Some(Action::ScrollUp));
    }

    #[test]
    fn t17_s_yields_scroll_down() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(S), 300), Some(Action::ScrollDown));
    }

    #[test]
    fn t18_direction_key_release_yields_none() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        assert_eq!(sm.on_event(release(J), 320), None);
    }

    #[test]
    fn t19_repeat_press_yields_action_again() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(J), 300), Some(Action::MoveRight));
        sm.on_event(release(J), 320);
        assert_eq!(sm.on_event(press(J), 400), Some(Action::MoveRight));
    }

    // esc returns to initial

    #[test]
    fn t20_esc_in_mouse_returns_to_initial() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(Esc), 300);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t21_esc_in_initial_yields_nothing() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.on_event(press(Esc), 0), None);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    // exit semantics stop bindings

    #[test]
    fn t22_j_inert_after_leader_release() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(release(CapsLock), 400);
        assert_eq!(sm.on_event(press(J), 420), None);
    }

    #[test]
    fn t23_j_while_leader_held_processes_binding() {
        let mut sm = StateMachine::new();
        sm.on_event(press(CapsLock), 0);
        assert_eq!(sm.on_event(press(J), 500), Some(Action::MoveRight));
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    #[test]
    fn t24_capslock_press_inside_mouse_yields_nothing() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event(press(CapsLock), 300), None);
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    #[test]
    fn t25_esc_exit_then_new_hold_reenters_mouse() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(Esc), 300);
        sm.on_event(press(CapsLock), 1000);
        sm.poll(1000 + LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Mouse);
    }

    #[test]
    fn t26_second_tap_after_first_does_not_stick() {
        let mut sm = StateMachine::new();
        sm.on_event(press(CapsLock), 0);
        sm.on_event(release(CapsLock), 50);
        sm.on_event(press(CapsLock), 100);
        sm.on_event(release(CapsLock), 150);
        sm.poll(10_000);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    // movement physics: ramp, multiplier, tick, drift

    #[test]
    fn t27_tick_without_directions_is_empty() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert_eq!(sm.tick(16), Vec::new());
    }

    #[test]
    fn t28_first_tick_right_moves_at_start_speed() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        assert_eq!(sm.tick(100), vec![(30, 0)]);
    }

    #[test]
    fn t29_held_h_moves_left_negative_x() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(H), 300);
        assert_eq!(sm.tick(100), vec![(-30, 0)]);
    }

    #[test]
    fn t30_k_and_l_move_on_y_axis_screen_down_positive() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(K), 300);
        assert_eq!(sm.tick(100), vec![(0, -30)]);
        sm.on_event(release(K), 400);
        sm.on_event(press(L), 410);
        assert_eq!(sm.tick(100), vec![(0, 30)]);
    }

    #[test]
    fn t31_ramp_midpoint_speed_after_250ms() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(250);
        assert_eq!(sm.current_speed_px_s(), 1650);
    }

    #[test]
    fn t32_ramp_reaches_max_speed_at_500ms_cumulative() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(250);
        sm.tick(250);
        assert_eq!(sm.current_speed_px_s(), MAX_SPEED_PX_S);
    }

    #[test]
    fn t33_ramp_stops_growing_past_window() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(250);
        sm.tick(5000);
        assert_eq!(sm.current_speed_px_s(), MAX_SPEED_PX_S);
        assert_eq!(sm.tick(100), vec![(300, 0)]);
    }

    #[test]
    fn t34_speedup_doubles_current_velocity() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(250);
        sm.on_event(press(O), 600);
        assert_eq!(sm.current_speed_px_s(), 3300);
        assert_eq!(sm.tick(100), vec![(330, 0)]);
    }

    #[test]
    fn t35_speeddown_halves_current_velocity() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.on_event(press(U), 310);
        assert_eq!(sm.current_speed_px_s(), 150);
        assert_eq!(sm.tick(100), vec![(15, 0)]);
    }

    #[test]
    fn t36_multiplier_clamped_to_bounds() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        for _ in 0..5 {
            sm.on_event(press(O), 400);
            sm.on_event(release(O), 401);
        }
        assert_eq!(sm.current_speed_px_s(), 2400);
        for _ in 0..6 {
            sm.on_event(press(U), 500);
            sm.on_event(release(U), 501);
        }
        assert_eq!(sm.current_speed_px_s(), 75);
    }

    #[test]
    fn t37_no_drift_after_all_direction_keys_release() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(200);
        sm.on_event(release(J), 600);
        assert_eq!(sm.tick(100), Vec::new());
        assert_eq!(sm.current_speed_px_s(), 0);
    }

    #[test]
    fn t38_ramp_resets_on_fresh_hold_after_release() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.tick(500);
        sm.on_event(release(J), 900);
        sm.on_event(press(J), 950);
        assert_eq!(sm.current_speed_px_s(), START_SPEED_PX_S);
    }

    #[test]
    fn t39_diagonal_returns_one_displacement_per_direction() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(H), 300);
        sm.on_event(press(K), 310);
        assert_eq!(sm.tick(100), vec![(-30, 0), (0, -30)]);
    }

    #[test]
    fn t40_subpixel_carry_prevents_slow_speed_starvation() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        let total_x: i64 = (0..4).map(|_| sm.tick(3)[0].0).sum();
        assert_eq!(total_x, 3);
    }

    // tray lifecycle: pause, show_grid, force_exit

    #[test]
    fn t52_set_paused_forces_exit_and_releases_drag() {
        let mut sm = grid_machine_with(grid::GridConfig {
            drag_after_select: true,
            auto_free_mode_after_move: false,
            ..grid::GridConfig::default()
        });
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        sm.on_event(press(K), 500);
        assert_eq!(sm.on_event(release(K), 600), Some(Action::DragTo(959, 540)));

        assert_eq!(sm.set_paused(true), Some(Action::DragEnd));
        assert!(sm.is_paused());
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t53_paused_ignores_keys_and_ticks() {
        let mut sm = grid_machine();
        sm.set_paused(true);
        assert_eq!(sm.on_event(press(CapsLock), 0), None);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Initial);
        assert_eq!(sm.tick(100), Vec::new());
    }

    #[test]
    fn t54_resume_allows_leader_hold_again() {
        let mut sm = grid_machine();
        sm.set_paused(true);
        sm.set_paused(false);
        assert!(!sm.is_paused());
        sm.on_event(press(CapsLock), 0);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Grid);
    }

    #[test]
    fn t55_show_grid_enters_grid_layer_without_leader() {
        let mut sm = grid_machine();
        assert_eq!(sm.show_grid(), None);
        assert_eq!(sm.layer(), Layer::Grid);
        assert!(sm.grid_overlay().is_some());
    }

    #[test]
    fn t56_show_grid_is_noop_when_paused_or_gridless() {
        let mut sm = StateMachine::new(); // no grid_nav
        assert_eq!(sm.show_grid(), None);
        assert_eq!(sm.layer(), Layer::Initial);

        let mut sm = grid_machine();
        sm.set_paused(true);
        assert_eq!(sm.show_grid(), None);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t57_force_exit_resets_everything_and_emits_drag_end() {
        let mut sm = grid_machine_with(grid::GridConfig {
            drag_after_select: true,
            auto_free_mode_after_move: false,
            ..grid::GridConfig::default()
        });
        enter_grid(&mut sm);
        sm.on_event(press(K), 400);
        sm.on_event(press(K), 500);
        sm.on_event(release(K), 600);
        assert_eq!(sm.force_exit(), Some(Action::DragEnd));
        assert_eq!(sm.layer(), Layer::Initial);
        assert!(sm.grid_overlay().is_none());
        assert_eq!(sm.force_exit(), None); // idempotent
    }

    #[test]
    fn t58_pause_inside_grid_hides_overlay_and_stops_selection() {
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        assert_eq!(sm.set_paused(true), None);
        assert!(sm.grid_overlay().is_none());
        // a grid key while paused must not select anything
        sm.set_paused(false);
        assert_eq!(sm.layer(), Layer::Initial);
        assert_eq!(sm.on_event(press(K), 400), None);
    }

    #[test]
    fn t41_motion_resets_when_layer_exits_then_reenters() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        sm.on_event(press(J), 300);
        sm.on_event(press(O), 310);
        sm.on_event(press(Esc), 320);
        assert_eq!(sm.layer(), Layer::Initial);
        sm.on_event(press(CapsLock), 1000);
        sm.poll(1000 + LEADER_HOLD_MS);
        sm.on_event(press(J), 1210);
        assert_eq!(sm.current_speed_px_s(), START_SPEED_PX_S);
    }

    // consumed-event outcomes (Prompt 1)

    #[test]
    fn t59_initial_layer_key_reports_pass_through() {
        let mut sm = StateMachine::new();
        assert_eq!(sm.on_event_outcome(press(A), 0), Outcome::PASS);
    }

    #[test]
    fn t60_unbound_key_in_mouse_reports_pass_through() {
        let mut bindings = std::collections::HashMap::new();
        bindings.insert(H, Action::ClickLeft);
        let mut sm = StateMachine::with_config(CapsLock, bindings, MotionConfig::default());
        enter_mouse(&mut sm);
        assert_eq!(sm.on_event_outcome(press(J), 300), Outcome::PASS);
        assert_eq!(sm.on_event_outcome(release(J), 320), Outcome::PASS);
    }

    #[test]
    fn t61_bound_key_in_mouse_reports_consumed() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        let outcome = sm.on_event_outcome(press(J), 300);
        assert!(outcome.consumed);
        assert_eq!(outcome.action, Some(Action::MoveRight));
    }

    #[test]
    fn t62_leader_press_and_tap_release_are_consumed() {
        let mut sm = StateMachine::new();
        assert!(sm.on_event_outcome(press(CapsLock), 0).consumed);
        assert!(sm.on_event_outcome(release(CapsLock), 100).consumed);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t63_esc_in_mouse_is_consumed_and_exits() {
        let mut sm = StateMachine::new();
        enter_mouse(&mut sm);
        assert!(sm.on_event_outcome(press(Esc), 300).consumed);
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t64_grid_unbound_key_is_swallowed_not_typed() {
        // Audit 18: while the overlay owns attention, an invalid printable
        // must be consumed so it never types into the app beneath the grid.
        // Unmapped OS keys never reach this arm; the hook passes those
        // through before translation.
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        let before = sm.grid_overlay();
        let outcome = sm.on_event_outcome(press(F), 350);
        assert!(outcome.consumed);
        assert_eq!(outcome.action, None);
        assert_eq!(sm.invalid_presses(), 1);
        let held = sm.on_event_outcome(release(F), 360);
        assert!(held.consumed);
        assert_eq!(held.action, None);
        assert_eq!(sm.layer(), Layer::Grid);
        assert_eq!(sm.grid_overlay(), before);
    }

    #[test]
    fn t65_grid_handled_key_is_consumed() {
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        // First K changes the overlay level: consumed, no pointer action.
        let level = sm.on_event_outcome(press(K), 400);
        assert!(level.consumed);
        assert_eq!(level.action, None);
        // Second K moves the pointer to the subcell centre.
        let outcome = sm.on_event_outcome(press(K), 500);
        assert!(outcome.consumed);
        assert_eq!(outcome.action, Some(Action::MoveTo(959, 540)));
    }

    #[test]
    fn t66_grid_key_repeat_stays_consumed() {
        let mut sm = grid_machine();
        enter_grid(&mut sm);
        sm.on_event_outcome(press(K), 400);
        sm.on_event_outcome(press(K), 500);
        // Holding K repeats as extra presses; the grid owns K, so repeats must
        // stay consumed instead of leaking into the focused app.
        assert!(sm.on_event_outcome(press(K), 510).consumed);
    }

    #[test]
    fn t67_paused_reports_pass_through() {
        let mut sm = grid_machine();
        sm.set_paused(true);
        assert_eq!(sm.on_event_outcome(press(CapsLock), 0), Outcome::PASS);
    }

    // dense-grid sequence composition (Prompt 2 state proof)

    /// Dense selection requires releasing each selection key before typing
    /// it again (README rule, enforced by the repeat guard).
    fn type_dense_kk(sm: &mut StateMachine) {
        sm.on_event(press(K), 400);
        sm.on_event(release(K), 410);
        sm.on_event(press(K), 420);
        sm.on_event(release(K), 430);
    }

    #[test]
    fn t68_dense_sequence_composition_matches_spec() {
        let mut sm = grid_machine_with(grid::GridConfig::dense());
        enter_grid(&mut sm);
        let l1 = sm.grid_overlay().unwrap();
        assert_eq!(l1.level, 1);
        assert_eq!(l1.cells.len(), 300);
        assert!(l1.cells.iter().all(|c| c.label.chars().count() == 2));

        sm.on_event(press(K), 400); // first outer key: one column bank
        let bank = sm.grid_overlay().unwrap();
        assert_eq!(bank.level, 1);
        assert_eq!(bank.cells.len(), 30);
        assert!(bank.cells.iter().all(|c| c.label.chars().count() == 2));
        sm.on_event(release(K), 410);

        sm.on_event(press(K), 420); // second outer key: nested grid
        let l2 = sm.grid_overlay().unwrap();
        assert_eq!(l2.level, 2);
        let two = l2
            .cells
            .iter()
            .filter(|c| c.label.chars().count() == 2)
            .count();
        let one = l2
            .cells
            .iter()
            .filter(|c| c.label.chars().count() == 1)
            .count();
        // The 192x36 level-1 cell cannot carry 3 rows of 18 px, so the
        // subgrid clamps to 2x10 and every nested label reaches glyph scale 2.
        assert_eq!((two, one), (0, 20));
        assert_eq!(l2.pointer, Some((1440, 630)));
        sm.on_event(release(K), 430);

        sm.on_event(press(K), 440); // nested press positions the pointer
        assert_eq!(sm.grid_overlay().unwrap().pointer, Some((1486, 639)));
        let click = sm.on_event(release(K), 450); // release clicks; CapsLock keeps grid visible
        assert_eq!(click, Some(Action::ClickAt(1486, 639)));
        assert!(sm.grid_overlay().is_some());
        sm.on_event(release(CapsLock), 460);
        assert!(sm.grid_overlay().is_none());
    }

    #[test]
    fn t69_backspace_returns_one_level_and_esc_cancels() {
        let mut sm = grid_machine_with(grid::GridConfig::dense());
        enter_grid(&mut sm);
        type_dense_kk(&mut sm);
        assert_eq!(sm.grid_overlay().unwrap().level, 2);

        sm.on_event(press(Backspace), 510);
        sm.on_event(release(Backspace), 515);
        let bank = sm.grid_overlay().unwrap();
        assert_eq!(bank.level, 1);
        assert_eq!(bank.cells.len(), 30); // prefix kept: same column bank

        sm.on_event(press(Esc), 520);
        assert!(sm.grid_overlay().is_none());
        assert_eq!(sm.layer(), Layer::Initial);
    }

    #[test]
    fn t71_reconfigure_swaps_leader_bindings_and_motion() {
        let mut sm = grid_machine();
        enter_mouse(&mut sm);
        let mut bindings = std::collections::HashMap::new();
        bindings.insert(H, Action::ClickLeft);
        let motion = MotionConfig {
            start_speed_px_s: 100,
            max_speed_px_s: 900,
            ramp_ms: 250,
        };
        sm.reconfigure(LogicalKey::Space, bindings, motion);
        // Applying a configuration exits any active layer first.
        assert_eq!(sm.layer(), Layer::Initial);
        // The new leader arms capture.
        sm.on_event(press(Space), 0);
        sm.poll(LEADER_HOLD_MS);
        assert_eq!(sm.layer(), Layer::Grid);
        // Grid support survives the swap.
        assert_eq!(sm.show_grid(), None);
        assert!(sm.grid_overlay().is_some());
    }

    #[test]
    fn t70_dense_composition_holds_at_higher_dpi_sizes() {
        for (width, height) in [(2880i64, 1620i64), (3840, 2160)] {
            let mut bindings = default_bindings();
            bindings.insert(Space, Action::EnterGrid);
            let mut sm = StateMachine::with_config(CapsLock, bindings, MotionConfig::default());
            sm.enable_grid(width, height, grid::GridConfig::dense());
            enter_mouse(&mut sm);
            sm.on_event(press(Space), 300);
            assert_eq!(sm.grid_overlay().unwrap().cells.len(), 300);
            type_dense_kk(&mut sm);
            let l2 = sm.grid_overlay().unwrap();
            let two = l2
                .cells
                .iter()
                .filter(|c| c.label.chars().count() == 2)
                .count();
            let one = l2
                .cells
                .iter()
                .filter(|c| c.label.chars().count() == 1)
                .count();
            assert_eq!((two, one), (0, 30));
            // Larger level-1 cells keep the full 3x10 subgrid, and every
            // nested cell still clears the scale-2 legible minimum.
            for cell in l2.cells.iter().filter(|c| c.label.chars().count() == 1) {
                assert!(
                    cell.rect.width >= grid::MIN_NESTED_CELL_W
                        && cell.rect.height >= grid::MIN_NESTED_CELL_H,
                    "nested cell {:?} is below the legible minimum at {width}x{height}",
                    cell.rect
                );
            }
        }
    }

    #[test]
    fn t71_set_grid_monitors_drops_active_grid_and_updates_monitors() {
        let mut sm = StateMachine::with_config(
            LogicalKey::CapsLock,
            default_bindings(),
            MotionConfig::default(),
        );
        let m1 = grid::Rect::new(0, 0, 1920, 1080);
        let m2 = grid::Rect::new(1920, 0, 1920, 1080);
        sm.enable_grid_with_monitors(vec![m1, m2], (100, 100), grid::GridConfig::default());
        assert!(sm.grid_has_usable_monitor());

        // Enter Grid layer
        sm.show_grid();
        assert_eq!(sm.layer(), Layer::Grid);
        assert!(sm.grid_overlay().is_some());

        // Mid-session display change: monitor detached, cursor now at (500, 500)
        let usable = sm.set_grid_monitors(vec![m1], (500, 500));
        assert!(usable);
        // Active grid dropped, layer reset to Initial
        assert_eq!(sm.layer(), Layer::Initial);
        assert!(sm.grid_overlay().is_none());

        // Detach all displays
        let usable_none = sm.set_grid_monitors(vec![], (0, 0));
        assert!(!usable_none);
        assert!(!sm.grid_has_usable_monitor());
    }
}
