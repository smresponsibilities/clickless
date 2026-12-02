//! First-run practice: a pure guidance flow over the real StateMachine.
//!
//! No output backend exists in this module, so practice can never move the
//! real pointer, click, or scroll. The practice dialog feeds it dialog-local
//! keys while global capture is suspended, and reports step changes as text.
//!
//! Practice teaches the leader key and grid style that are actually saved.
//! `new` is the first-run chooser; `with_setup` is the returning flow, so a
//! CapsLock-only lesson is never shown to a user who saved a different
//! activation key.

use crate::grid::GridConfig;
use crate::{
    Action, KeyEvent, Layer, LogicalKey, MotionConfig, Phase, StateMachine, default_bindings,
};

/// Completion value stored in `practice_completed_version`. Bump when the
/// steps change so owners re-run once.
pub const PRACTICE_VERSION: u32 = 8;

/// Activation keys a new user can pick from. CapsLock stays the default so an
/// owner who is happy with it keeps the current setup; the modifiers are
/// non-toggle keys that never flip a lock state.
pub const ACTIVATION_KEYS: [LogicalKey; 4] = [
    LogicalKey::CapsLock,
    LogicalKey::Space,
    LogicalKey::ControlLeft,
    LogicalKey::ShiftLeft,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DrillKind {
    /// Drill 1: Outer-grid coarse jump (hold CapsLock / tap Left Shift).
    CoarseJump,
    /// Drill 2: Subgrid refinement + Backspace step-back + 1px nudge.
    SubgridRefine,
    /// Drill 3: Free mode (Left Ctrl tap) + Vim HJKL glide + F/D clicks.
    FreeVimGlide,
    /// Drill 4: Drag-after-select clean start & release.
    DragSelect,
}

impl DrillKind {
    pub const ALL: [DrillKind; 4] = [
        DrillKind::CoarseJump,
        DrillKind::SubgridRefine,
        DrillKind::FreeVimGlide,
        DrillKind::DragSelect,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::CoarseJump => "Drill 1: Coarse Jump",
            Self::SubgridRefine => "Drill 2: Subgrid & Nudge",
            Self::FreeVimGlide => "Drill 3: Vim HJKL Glide",
            Self::DragSelect => "Drill 4: Drag & Select",
        }
    }

    pub fn target_time_ms(self) -> u64 {
        match self {
            Self::CoarseJump => 3000,
            Self::SubgridRefine => 4000,
            Self::FreeVimGlide => 5000,
            Self::DragSelect => 4500,
        }
    }
}

/// Generates helpful directional guidance when a user presses an opposite or wrong movement key.
pub fn wrong_direction_hint(pressed: LogicalKey, expected: LogicalKey) -> Option<&'static str> {
    match (pressed, expected) {
        (LogicalKey::J, LogicalKey::L) => Some("J moves down; press L for right"),
        (LogicalKey::L, LogicalKey::J) => Some("L moves right; press J for down"),
        (LogicalKey::K, LogicalKey::J) => Some("K moves up; press J for down"),
        (LogicalKey::J, LogicalKey::K) => Some("J moves down; press K for up"),
        (LogicalKey::H, LogicalKey::L) => Some("H moves left; press L for right"),
        (LogicalKey::L, LogicalKey::H) => Some("L moves right; press H for left"),
        (LogicalKey::K, LogicalKey::H) => Some("K moves up; press H for left"),
        (LogicalKey::H, LogicalKey::K) => Some("H moves left; press K for up"),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PracticeMetrics {
    pub last_key: Option<LogicalKey>,
    pub wrong_direction_hint: Option<String>,
    pub target_completion_time_ms: u64,
    pub total_keystrokes: u32,
    pub correct_keystrokes: u32,
}

impl PracticeMetrics {
    pub fn accuracy_percentage(&self) -> u32 {
        if self.total_keystrokes == 0 {
            100
        } else {
            ((self.correct_keystrokes as u64 * 100) / self.total_keystrokes as u64) as u32
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    SelectActivationKey,
    HoldLeader,
    GridPick,
    Done,
}

pub struct Practice {
    sm: StateMachine,
    grid: GridConfig,
    activation_keys: Vec<LogicalKey>,
    step: Step,
    chosen_leader: LogicalKey,
    dense: bool,
    opening_pressed_at: Option<u64>,
    sampled_activation_held: bool,
    early_release_hint: Option<String>,
    cancelled: bool,
    drill: DrillKind,
    metrics: PracticeMetrics,
    free_cursor: (i64, i64),
    free_target: (i64, i64),
    free_clicks: u32,
    free_hits: u32,
    free_scrolls: i32,
    free_hint: Option<String>,
}

impl Default for Practice {
    fn default() -> Self {
        Self::new()
    }
}

impl Practice {
    /// First run: start by choosing the activation key.
    pub fn new() -> Self {
        let mut lesson = Self::with_grid(LogicalKey::CapsLock, GridConfig::simple());
        lesson.choose_activation_key(&ACTIVATION_KEYS);
        lesson
    }

    /// Returning flow: teach the leader key and grid style that are saved.
    pub fn with_setup(leader: LogicalKey, dense: bool) -> Self {
        Self::with_grid(
            leader,
            if dense {
                GridConfig::dense()
            } else {
                GridConfig::simple()
            },
        )
    }

    /// Uses saved target keys on a simulated display without output access.
    pub fn with_grid(leader: LogicalKey, grid: GridConfig) -> Self {
        let drill = DrillKind::CoarseJump;
        Self {
            sm: machine(leader, grid.clone()),
            dense: grid.dense,
            grid,
            activation_keys: ACTIVATION_KEYS.to_vec(),
            step: Step::HoldLeader,
            chosen_leader: leader,
            opening_pressed_at: None,
            sampled_activation_held: false,
            early_release_hint: None,
            cancelled: false,
            drill,
            metrics: PracticeMetrics {
                target_completion_time_ms: drill.target_time_ms(),
                ..Default::default()
            },
            free_cursor: (140, 80),
            free_target: (220, 44),
            free_clicks: 0,
            free_hits: 0,
            free_scrolls: 0,
            free_hint: None,
        }
    }

    pub fn drill(&self) -> DrillKind {
        self.drill
    }

    pub fn set_drill(&mut self, drill: DrillKind) {
        self.drill = drill;
        self.metrics.target_completion_time_ms = drill.target_time_ms();
        self.metrics.wrong_direction_hint = None;
    }

    pub fn metrics(&self) -> &PracticeMetrics {
        &self.metrics
    }

    pub fn reset_drill(&mut self) {
        self.metrics = PracticeMetrics {
            target_completion_time_ms: self.drill.target_time_ms(),
            ..Default::default()
        };
        self.sm = machine(self.chosen_leader, self.grid.clone());
        self.step = Step::HoldLeader;
        self.opening_pressed_at = None;
        self.sampled_activation_held = false;
        self.early_release_hint = None;
        self.cancelled = false;
    }

    pub fn select_activation_key(&mut self, key: LogicalKey) -> bool {
        if self.step == Step::SelectActivationKey && self.activation_keys.contains(&key) {
            self.chosen_leader = key;
            self.sm = machine(self.chosen_leader, self.grid.clone());
            self.step = Step::HoldLeader;
            self.early_release_hint = None;
            true
        } else {
            false
        }
    }

    pub fn hold_progress_pct(&self, now_ms: u64) -> Option<u8> {
        if self.step != Step::HoldLeader {
            return None;
        }
        let start = self.opening_pressed_at?;
        Some(((now_ms.saturating_sub(start) * 100) / 200).min(100) as u8)
    }

    pub fn hint(&self) -> Option<&str> {
        self.early_release_hint
            .as_deref()
            .or(self.metrics.wrong_direction_hint.as_deref())
    }

    pub fn free_cursor(&self) -> (i64, i64) {
        self.free_cursor
    }

    pub fn free_target(&self) -> (i64, i64) {
        self.free_target
    }

    pub fn free_clicks(&self) -> u32 {
        self.free_clicks
    }

    pub fn free_hits(&self) -> u32 {
        self.free_hits
    }

    pub fn free_scrolls(&self) -> i32 {
        self.free_scrolls
    }

    pub fn free_hint(&self) -> Option<&str> {
        self.free_hint.as_deref()
    }

    pub fn reset_free_drill(&mut self) {
        self.free_cursor = (140, 80);
        self.free_target = (220, 44);
        self.free_clicks = 0;
        self.free_hits = 0;
        self.free_scrolls = 0;
        self.free_hint = None;
    }

    /// Drives the safe Free-mode sandbox drill (`H/J/K/L` move, `F/D` click, `W/S` scroll).
    pub fn free_key(&mut self, key: LogicalKey) {
        const W: i64 = 280;
        const H: i64 = 160;
        const STEP: i64 = 16;
        let expected = if (self.free_target.0 - self.free_cursor.0).abs()
            >= (self.free_target.1 - self.free_cursor.1).abs()
        {
            if self.free_target.0 >= self.free_cursor.0 {
                LogicalKey::L
            } else {
                LogicalKey::H
            }
        } else if self.free_target.1 >= self.free_cursor.1 {
            LogicalKey::J
        } else {
            LogicalKey::K
        };
        let (dx, dy) = match key {
            LogicalKey::H | LogicalKey::ArrowLeft => (-STEP, 0),
            LogicalKey::L | LogicalKey::ArrowRight => (STEP, 0),
            LogicalKey::K | LogicalKey::ArrowUp => (0, -STEP),
            LogicalKey::J | LogicalKey::ArrowDown => (0, STEP),
            LogicalKey::F => {
                self.free_clicks += 1;
                let dist_sq = (self.free_cursor.0 - self.free_target.0).pow(2)
                    + (self.free_cursor.1 - self.free_target.1).pow(2);
                if dist_sq <= 22 * 22 {
                    self.free_hits += 1;
                    self.free_target = match self.free_hits % 4 {
                        0 => (220, 44),
                        1 => (60, 120),
                        2 => (220, 124),
                        _ => (64, 42),
                    };
                    self.free_hint = Some("Target hit. Move to the next target.".to_string());
                } else {
                    self.free_hint = Some(
                        "Left click missed. Glide closer to the target circle with H/J/K/L."
                            .to_string(),
                    );
                }
                return;
            }
            LogicalKey::D => {
                self.free_clicks += 1;
                self.free_hint = Some("Right click practiced. Use F to click targets.".to_string());
                return;
            }
            LogicalKey::W => {
                self.free_scrolls += 1;
                self.free_hint = Some("Scrolled up.".to_string());
                return;
            }
            LogicalKey::S => {
                self.free_scrolls -= 1;
                self.free_hint = Some("Scrolled down.".to_string());
                return;
            }
            _ => return,
        };
        self.free_cursor.0 = (self.free_cursor.0 + dx).clamp(12, W - 12);
        self.free_cursor.1 = (self.free_cursor.1 + dy).clamp(12, H - 12);
        self.free_hint = wrong_direction_hint(key, expected).map(str::to_string);
    }

    pub fn choose_activation_key(&mut self, keys: &[LogicalKey]) {
        self.activation_keys = keys.to_vec();
        self.step = Step::SelectActivationKey;
    }

    /// Converts physical key samples into edges when a UI toolkit omits them.
    pub fn sample_activation_key(&mut self, key: LogicalKey, held: bool, now_ms: u64) {
        if held != self.sampled_activation_held {
            self.sampled_activation_held = held;
            self.key(
                KeyEvent::new(key, if held { Phase::Press } else { Phase::Release }),
                now_ms,
            );
        }
    }

    /// The activation key the lesson teaches (the saved key, or the choice).
    pub fn opening_key(&self) -> LogicalKey {
        self.chosen_leader
    }

    /// The activation key the user picked (or the CapsLock default).
    pub fn chosen_leader(&self) -> LogicalKey {
        self.chosen_leader
    }

    /// True when the lesson uses the dense grid style.
    pub fn dense(&self) -> bool {
        self.dense
    }

    /// Readable name of an activation key. Lives here so the lesson copy and
    /// the home screen can never spell the same key differently.
    pub fn key_name(key: LogicalKey) -> &'static str {
        crate::home::key_name(key)
    }

    /// The keys the user can press right now, in the order they are shown.
    /// Read from the live overlay, so the list is never a guess: it is exactly
    /// the labels on screen. Empty before the grid opens.
    pub fn visible_keys(&self) -> Vec<String> {
        self.sm
            .grid_overlay()
            .map(|frame| frame.cells.iter().map(|cell| cell.label.clone()).collect())
            .unwrap_or_default()
    }

    /// The exact instruction for the current step. Each step names the key to
    /// press next and how to recover, so a user never has to guess.
    pub fn instruction(&self) -> String {
        if self.cancelled {
            return "Practice cancelled. Start begins again; Esc closes.".to_string();
        }
        match self.step {
            Step::SelectActivationKey => format!(
                "Step 1 of 3: choose your activation key.\n\n\
                 Press the key you want to hold to open the grid: {}. Now press {}.\n\
                 Esc cancels.",
                self.activation_keys
                    .iter()
                    .map(|key| Self::key_name(*key))
                    .collect::<Vec<_>>()
                    .join(", "),
                Self::key_name(self.chosen_leader)
            ),
            Step::HoldLeader => format!(
                "Step 2 of 3: hold {} to open the grid.\n\n\
                 In this safe lesson, hold for 200 ms, then release to keep the grid open. Outside practice, releasing the activation key closes its grid.\n\
                 Esc cancels.",
                Self::key_name(self.opening_key())
            ),
            Step::GridPick => {
                let keys = self.visible_keys();
                if keys.is_empty() {
                    return "Step 3 of 3: the grid is closed.\n\n\
                            Hold the activation key again to reopen it.\n\
                            Esc cancels."
                        .to_string();
                }
                let listed = keys
                    .iter()
                    .take(12)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join(" ");
                let more = keys.len().saturating_sub(12);
                let tail = if more > 0 {
                    format!(" and {more} more")
                } else {
                    String::new()
                };
                if self.dense {
                    format!(
                        "Step 3 of 3: choose a target.\n\n\
                         Press two letters of a cell: {listed}{tail}.\n\
                         Then press Space to click the center, or a subcell letter to refine.\n\
                         Esc cancels the grid; Backspace goes back one level."
                    )
                } else {
                    format!(
                        "Step 3 of 3: choose a target.\n\n\
                         Press one of these labels: {listed}{tail}.\n\
                         The first press moves the pointer. Press the same label again to click it.\n\
                         Esc cancels the grid; Backspace goes back one level."
                    )
                }
            }
            Step::Done => "Done. You moved, chose a target and clicked it.\n\n\
                           Finish saves completion and closes. Practice again is in Settings."
                .to_string(),
        }
    }

    /// Short status line: the live overlay progress, or the step number.
    pub fn status(&self) -> String {
        if self.cancelled {
            return "Start begins again; Esc closes.".to_string();
        }
        match self.step {
            Step::SelectActivationKey => format!("Now: {}", Self::key_name(self.chosen_leader)),
            Step::HoldLeader => format!("Now: hold {}", Self::key_name(self.opening_key())),
            Step::GridPick => {
                let open = self.sm.grid_overlay().is_some();
                let count = self.visible_keys().len();
                if open {
                    format!("Grid open. {count} labels on screen. Pick one.")
                } else {
                    format!("Nested targets so far: {}", self.nested_count())
                }
            }
            Step::Done => "Lesson complete.".to_string(),
        }
    }

    pub fn step(&self) -> Step {
        self.step
    }

    pub fn cancelled(&self) -> bool {
        self.cancelled
    }

    /// Nested one-char label count in the current overlay, for UI progress.
    pub fn nested_count(&self) -> usize {
        self.sm
            .grid_overlay()
            .map(|frame| {
                frame
                    .cells
                    .iter()
                    .filter(|cell| cell.label.chars().count() == 1)
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn grid_overlay(&self) -> Option<crate::grid::OverlayFrame> {
        self.sm.grid_overlay()
    }

    /// Feeds one dialog-local key to the real engine and advances the step.
    /// Esc cancels from any step; keys after Done or cancel are ignored.
    ///
    /// In `SelectActivationKey` the user presses the key they want to use, so
    /// no config token names are needed. Only offered keys advance the flow.
    pub fn key(&mut self, event: KeyEvent, now_ms: u64) {
        if event.phase == Phase::Press {
            self.metrics.total_keystrokes += 1;
            self.metrics.last_key = Some(event.key);
        }
        if self.cancelled || self.step == Step::Done {
            return;
        }
        if event.key == LogicalKey::Esc && event.phase == Phase::Press {
            self.cancelled = true;
            return;
        }
        let previous_step = self.step;
        if self.step == Step::SelectActivationKey {
            if event.phase == Phase::Press && self.activation_keys.contains(&event.key) {
                self.chosen_leader = event.key;
                self.sm = machine(self.chosen_leader, self.grid.clone());
                self.step = Step::HoldLeader;
                self.metrics.correct_keystrokes += 1;
            }
            return;
        }
        let key = self.opening_key();
        let opens_grid = if self.step == Step::HoldLeader && event.key == key {
            match event.phase {
                Phase::Press => {
                    self.opening_pressed_at.get_or_insert(now_ms);
                    self.early_release_hint = None;
                    false
                }
                Phase::Release => {
                    if let Some(start) = self.opening_pressed_at.take() {
                        let held_ms = now_ms.saturating_sub(start);
                        if held_ms >= 200 {
                            self.early_release_hint = None;
                            true
                        } else {
                            self.early_release_hint = Some(format!(
                                "Released after {held_ms} ms. Hold for at least 200 ms before releasing."
                            ));
                            false
                        }
                    } else {
                        false
                    }
                }
            }
        } else {
            false
        };
        let action = if opens_grid {
            self.sm.show_grid()
        } else if self.step == Step::HoldLeader && event.key == key {
            None
        } else {
            self.sm.on_event(event, now_ms)
        };
        for _ in 0..2 {
            match self.step {
                Step::SelectActivationKey => {}
                Step::HoldLeader => {
                    if self.sm.layer() == Layer::Grid {
                        self.step = Step::GridPick;
                    }
                }
                Step::GridPick => {
                    if matches!(action, Some(Action::ClickAt(_, _))) {
                        self.step = Step::Done;
                    }
                }
                Step::Done => {}
            }
        }
        if self.step != previous_step || action.is_some() {
            if event.phase == Phase::Press {
                self.metrics.correct_keystrokes += 1;
            }
            self.metrics.wrong_direction_hint = None;
        } else if event.phase == Phase::Press {
            // Check for directional hints if navigation was attempted
            if let Some(hint) = wrong_direction_hint(event.key, LogicalKey::L)
                .or_else(|| wrong_direction_hint(event.key, LogicalKey::J))
            {
                self.metrics.wrong_direction_hint = Some(hint.to_string());
            }
        }
    }

    /// Cancels practice (Esc key, focus loss, Skip). Never touches output.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }
}

fn machine(leader: LogicalKey, grid: GridConfig) -> StateMachine {
    let mut sm = StateMachine::with_config(leader, default_bindings(), MotionConfig::default());
    sm.enable_grid(1920, 1080, grid);
    sm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampled_capslock_advances_after_one_hold_without_repeat_events() {
        let mut lesson = Practice::new();
        lesson.sample_activation_key(LogicalKey::CapsLock, true, 0);
        lesson.sample_activation_key(LogicalKey::CapsLock, false, 10);
        assert_eq!(lesson.step(), Step::HoldLeader);
        lesson.sample_activation_key(LogicalKey::CapsLock, true, 20);
        lesson.sample_activation_key(LogicalKey::CapsLock, true, 100);
        lesson.sample_activation_key(LogicalKey::CapsLock, false, 230);
        assert_eq!(lesson.step(), Step::GridPick);
    }

    fn press(practice: &mut Practice, key: LogicalKey, now: u64) {
        practice.key(KeyEvent::new(key, Phase::Press), now);
    }

    fn hold(practice: &mut Practice, key: LogicalKey, now: u64) {
        press(practice, key, now);
        press(practice, key, now + 220);
        practice.key(KeyEvent::new(key, Phase::Release), now + 250);
    }

    #[test]
    fn new_practice_starts_at_activation_key_choice() {
        let practice = Practice::new();
        assert_eq!(practice.step(), Step::SelectActivationKey);
        assert_eq!(practice.chosen_leader(), LogicalKey::CapsLock);
    }

    #[test]
    fn saved_grid_keys_reach_the_lesson() {
        let mut grid = GridConfig::simple();
        grid.rows = 1;
        grid.cols = 2;
        grid.keys = vec![LogicalKey::A, LogicalKey::S];
        let mut lesson = Practice::with_grid(LogicalKey::Space, grid);
        lesson.choose_activation_key(&[LogicalKey::Space]);
        press(&mut lesson, LogicalKey::CapsLock, 0);
        assert_eq!(lesson.step(), Step::SelectActivationKey);
        press(&mut lesson, LogicalKey::Space, 0);
        hold(&mut lesson, LogicalKey::Space, 0);
        assert_eq!(lesson.visible_keys(), vec!["a", "s"]);
    }

    #[test]
    fn offered_key_selects_leader_and_starts_practice() {
        let mut practice = Practice::new();
        press(&mut practice, LogicalKey::Space, 0);
        assert_eq!(practice.chosen_leader(), LogicalKey::Space);
        assert_eq!(practice.opening_key(), LogicalKey::Space);
        assert_eq!(practice.step(), Step::HoldLeader);
    }

    #[test]
    fn unrelated_key_does_not_advance_selection() {
        let mut practice = Practice::new();
        press(&mut practice, LogicalKey::J, 0);
        assert_eq!(practice.step(), Step::SelectActivationKey);
    }

    #[test]
    fn returning_setup_skips_the_chooser_and_teaches_saved_key() {
        let practice = Practice::with_setup(LogicalKey::Space, true);
        assert_eq!(practice.step(), Step::HoldLeader);
        assert_eq!(practice.opening_key(), LogicalKey::Space);
        assert!(practice.dense());
    }

    #[test]
    fn saved_leader_hold_opens_the_grid() {
        let mut practice = Practice::with_setup(LogicalKey::ControlLeft, false);
        hold(&mut practice, LogicalKey::ControlLeft, 0);
        assert_eq!(practice.step(), Step::GridPick);
        assert!(practice.grid_overlay().is_some());
    }

    // Every step names the exact key to press next.

    #[test]
    fn t05_each_step_names_the_exact_key_and_a_recovery_path() {
        let mut practice = Practice::new();
        // Step 1 names the key to press and the alternatives.
        let step1 = practice.instruction();
        assert!(step1.contains("CapsLock"), "{step1}");
        assert!(step1.contains("Space"), "{step1}");
        assert!(step1.contains("Esc"), "every step must offer a way out");
        assert!(
            practice.status().contains("CapsLock"),
            "{}",
            practice.status()
        );

        // Step 2 names the saved key to hold.
        press(&mut practice, LogicalKey::Space, 0);
        let step2 = practice.instruction();
        assert!(
            step2.contains("Space"),
            "step 2 must name the chosen key: {step2}"
        );
        assert!(
            !step2.contains("CapsLock"),
            "a Space user must not be told CapsLock"
        );
        assert!(
            practice.status().contains("hold Space"),
            "{}",
            practice.status()
        );

        // Step 3 names the labels that are actually on screen.
        hold(&mut practice, LogicalKey::Space, 100);
        assert_eq!(practice.step(), Step::GridPick);
        let step3 = practice.instruction();
        let visible = practice.visible_keys();
        assert!(!visible.is_empty(), "the grid must be open");
        for key in visible.iter().take(12) {
            assert!(
                step3.contains(key.as_str()),
                "step 3 must offer the on-screen key {key}: {step3}"
            );
        }
        assert!(step3.contains("Backspace"), "recovery: {step3}");
        assert!(step3.contains("Esc"), "recovery: {step3}");
    }

    #[test]
    fn t06_step_three_lists_labels_from_the_overlay_not_a_fixed_list() {
        // Simple grid: 9 labels. Dense: many more, summarised with a count.
        let mut simple = Practice::with_setup(LogicalKey::CapsLock, false);
        hold(&mut simple, LogicalKey::CapsLock, 0);
        assert_eq!(simple.visible_keys().len(), 9);
        assert!(!simple.instruction().contains("more"));

        let mut dense = Practice::with_setup(LogicalKey::CapsLock, true);
        hold(&mut dense, LogicalKey::CapsLock, 0);
        let keys = dense.visible_keys();
        assert!(keys.len() > 12, "the dense lesson must have many labels");
        let text = dense.instruction();
        assert!(
            text.contains(&format!("{} more", keys.len() - 12)),
            "the tail must report the real remaining count: {text}"
        );
    }

    #[test]
    fn t07_done_and_cancelled_steps_say_what_happens_next() {
        let mut practice = Practice::with_setup(LogicalKey::CapsLock, false);
        hold(&mut practice, LogicalKey::CapsLock, 0);
        press(&mut practice, LogicalKey::U, 400);
        press(&mut practice, LogicalKey::U, 500);
        assert_eq!(practice.step(), Step::Done);
        let done = practice.instruction();
        assert!(done.contains("Finish"), "{done}");
        assert!(
            done.contains("moved"),
            "the lesson confirms what was learned: {done}"
        );

        let mut cancelled = Practice::new();
        cancelled.cancel();
        assert!(cancelled.instruction().contains("cancelled"));
        assert!(cancelled.status().contains("Start begins again"));
    }

    #[test]
    fn t08_key_names_match_the_home_screen() {
        // One spelling per key, shared with the home screen.
        for key in ACTIVATION_KEYS {
            assert_eq!(
                Practice::key_name(key),
                crate::home::key_name(key),
                "the lesson and the home screen must spell {:?} the same way",
                key
            );
        }
    }

    #[test]
    fn t09_drills_metrics_and_directional_hints() {
        for drill in DrillKind::ALL {
            assert!(!drill.title().is_empty());
            assert!(drill.target_time_ms() > 0);
        }

        // Directional hint checks
        assert_eq!(
            wrong_direction_hint(LogicalKey::J, LogicalKey::L),
            Some("J moves down; press L for right")
        );
        assert_eq!(
            wrong_direction_hint(LogicalKey::K, LogicalKey::J),
            Some("K moves up; press J for down")
        );
        assert_eq!(
            wrong_direction_hint(LogicalKey::H, LogicalKey::L),
            Some("H moves left; press L for right")
        );
        assert_eq!(wrong_direction_hint(LogicalKey::A, LogicalKey::B), None);

        // Practice drill switching and metric resets
        let mut practice = Practice::with_setup(LogicalKey::CapsLock, false);
        assert_eq!(practice.drill(), DrillKind::CoarseJump);
        assert_eq!(practice.metrics().accuracy_percentage(), 100);

        practice.set_drill(DrillKind::SubgridRefine);
        assert_eq!(practice.drill(), DrillKind::SubgridRefine);
        assert_eq!(
            practice.metrics().target_completion_time_ms,
            DrillKind::SubgridRefine.target_time_ms()
        );

        // Feed key and verify metrics tracking
        hold(&mut practice, LogicalKey::CapsLock, 0);
        assert!(practice.metrics().total_keystrokes > 0);

        // Reset drill clears metrics
        practice.reset_drill();
        assert_eq!(practice.metrics().total_keystrokes, 0);
        assert_eq!(practice.metrics().accuracy_percentage(), 100);
    }

    #[test]
    fn t10_early_release_hint_hold_progress_and_free_drill() {
        let mut practice = Practice::new();
        assert!(practice.select_activation_key(LogicalKey::Space));
        assert_eq!(practice.step(), Step::HoldLeader);
        practice.key(KeyEvent::new(LogicalKey::Space, Phase::Press), 100);
        assert_eq!(practice.hold_progress_pct(200), Some(50));
        practice.key(KeyEvent::new(LogicalKey::Space, Phase::Release), 180);
        assert_eq!(practice.step(), Step::HoldLeader);
        assert!(practice.hint().unwrap().contains("200 ms"));

        // Free drill moves and tracks hits
        let start = practice.free_cursor();
        practice.free_key(LogicalKey::L);
        assert!(practice.free_cursor().0 > start.0);
        practice.free_key(LogicalKey::W);
        assert_eq!(practice.free_scrolls(), 1);
    }
}
