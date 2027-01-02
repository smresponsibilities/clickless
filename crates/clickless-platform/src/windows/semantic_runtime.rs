//! Opt-in semantic runtime (move-only by default). The hook records bounded key intent;
//! worker IPC and layered-window presentation happen outside the callback.
#[cfg(feature = "test-fixture-target")]
use super::discover_evidence::{
    Counts as DiscoverCounts, Phase as DiscoverPhase, Trace as DiscoverTrace,
};
use super::hint_probe::daemon_scope::{ActivationPermit, DaemonScope, DaemonWatch};
use super::hint_probe::search_policy::load_activation_exclusions;
use super::hint_probe::transport::Worker;
use super::overlay::WindowsOverlay;
use crate::output_enigo::NativeClickModifier;
use clickless_core::backend::{Button, OutputBackend};
use clickless_core::config::SemanticHotkey;
use clickless_core::hints::Outcome;
use clickless_core::hints::action::SemanticAction as Action;
use clickless_core::hints::alias_book::ResolvedLabels;
use clickless_core::hints::key_ownership::{
    ControlClickKeys, ControlRelease, KeyOwnership, Owner, PhysicalKeyId,
};
use clickless_core::hints::lifecycle::{Controller, Request, Scope};
use clickless_core::hints::presentation::{
    SearchPanel, SemanticFrame, SemanticStatus, label_tutor_frame, search_edit_frame, search_frame,
    semantic_frame_with_status, status_frame, unicode_entry_frame,
};
use clickless_core::hints::scroll::{
    ScrollBlock, ScrollDirection, ScrollDiscovery, ScrollReceipt, ScrollResumeAnchor,
};
use clickless_core::hints::search::{
    PageTurn, QueryDraft, QueryEdit, SearchAnswer, SearchPage, SearchStep, UnicodeEntry,
    attest_swap,
};
use clickless_core::hints::snapshot::{
    DiscoverySnapshot, PointOrigin, SelectionToken, SemanticRole,
};
use std::collections::{HashSet, VecDeque};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::KBDLLHOOKSTRUCT;

#[cfg(test)]
const ACTIVATION: u32 = 0x77; // F8 fixture default.

fn activation_keys(hotkey: SemanticHotkey) -> (u32, Option<u32>) {
    const F8: u32 = 0x77;
    const F9: u32 = 0x78;
    // The first key is always the primary semantic shortcut. A search
    // binding can use that same key without activating twice.
    match hotkey {
        SemanticHotkey::F8 => (F8, None),
        SemanticHotkey::F9 => (F9, None),
        SemanticHotkey::F8HintsF9Search => (F8, Some(F9)),
        SemanticHotkey::F8Search => (F8, Some(F8)),
    }
}
use clickless_core::hints::search_policy::{POLICY_UNAVAILABLE, SEARCH_BLOCKED, SearchPolicy};
use clickless_core::hints::search_witness::NAME_CHANGED;
use clickless_core::hints::wire::payload::SelectionSource;

const ESC: u32 = 0x1b;
const BACKSPACE: u32 = 0x08;
const ENTER: u32 = 0x0d;
const LEFT_CONTROL: u32 = 0xa2;
const LEFT_ALT: u32 = 0xa4;
const LEFT_SHIFT: u32 = 0xa0;
const SPACE: u32 = 0x20;
const TAB: u32 = 0x09;
const FOCUS: u32 = 0x79; // F10 toggles Focus on a board, or returns from the editor.
const SAVED: u32 = 0x7a; // F11, explicitly open Windows saved labels.
const FOLLOW: u32 = 0x7b; // F12, continue ordinary same-window hints after a click.
const UP: u32 = 0x26;
const DOWN: u32 = 0x28;
const LEFT: u32 = 0x25;
const RIGHT: u32 = 0x27;
const HOME: u32 = 0x24;
const END: u32 = 0x23;
const DELETE: u32 = 0x2e;
const PRIMARY_ARM: u32 = 0x70; // F1, change mode only on an already focused hint.
const ERASE_WORD: u32 = 0x71; // F2: erase in the editor, double on a highlighted result.
const UNICODE: u32 = 0x72; // F3: Unicode in the editor, single/all in results.
const F4: u32 = 0x73; // Right click in hints; half page up in Scroll.
const F5: u32 = 0x74; // Middle click in hints; half page down in Scroll.
const SCROLL: u32 = 0x75; // F6, only while semantic labels are active.
const SEARCH: u32 = 0x76; // F7, only while semantic labels are active.
const QUEUE_CAP: usize = 16;
const IPC_BUDGET: Duration = Duration::from_millis(500);
const SESSION_BUDGET: Duration = Duration::from_secs(20);
const MAX_SCROLL_STEPS: u8 = 12;
const MAX_CLICK_FOLLOWUPS: u8 = 4;

fn scroll_followup_deadline(now: Instant, session_end: Instant, attempted: u8) -> Option<Instant> {
    // Do not create a sub-budget shorter than one normal discovery or
    // extend the original session. At the cap, close without a queued repeat.
    (attempted < MAX_SCROLL_STEPS)
        .then(|| now.checked_add(IPC_BUDGET))
        .flatten()
        .filter(|&until| until <= session_end)
}

#[derive(Default)]
struct ScrollChain {
    direction: Option<ScrollDirection>,
    blocked: Option<ScrollBlock>,
    resume_anchor: Option<ScrollResumeAnchor>,
    attempts: u8,
    jump_panel: bool,
    #[cfg(feature = "test-fixture-target")]
    applied: u8,
}

impl ScrollChain {
    fn choose(&mut self, direction: ScrollDirection) {
        self.direction = Some(direction);
        self.blocked = None;
    }

    fn clear_choice(&mut self) {
        self.jump_panel = false;
        self.direction = None;
        self.blocked = None;
        self.resume_anchor = None;
    }

    // Only after the matching one-shot token has been consumed, never on a
    // transport or provider error. A proved no-op still costs one attempt.
    fn record(&mut self, blocked: Option<ScrollBlock>) {
        self.attempts = self.attempts.saturating_add(1);
        self.blocked = blocked;
        self.resume_anchor = None;
        if blocked.is_some() {
            self.direction = None;
        }
        #[cfg(feature = "test-fixture-target")]
        if blocked.is_none() {
            self.applied = self.applied.saturating_add(1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Intent {
    Activate,
    ActivateSearch,
    Letter(char),
    Backspace,
    ToggleClick(Button),
    TogglePrimaryOnFocus,
    ToggleDoubleOnFocus,
    ToggleFocus,
    ToggleClickFollow,
    StartSearch,
    ReturnToLabels,
    OpenSavedLabels,
    QueryKey(u8),
    EditQuery(QueryEdit),
    UnicodeEntry,
    EraseWord,
    SubmitSearch,
    ApplySwapOffer,
    NavigateResults { backward: bool },
    ChangeSearchPage(PageTurn),
    ToggleSearchDensity,
    ToggleLabelTutor,
    ActivateResult,
    ControlClick,
    ShiftClick,
    AltClick,
    ToggleShiftClick,
    ControlReleasedBeforeConfirmation,
    StartScroll,
    ChooseScrollDirection,
    ScrollDirection(ScrollDirection),
    ToggleScrollJumpPanel,
    JumpScrollContainer(u8),
}

fn label(vk: u32) -> Option<char> {
    if !(0x41..=0x5a).contains(&vk) {
        return None;
    }
    let key = char::from_u32(vk)?.to_ascii_lowercase();
    "asdfghjkl".contains(key).then_some(key)
}

fn query_virtual_key(vk: u32) -> Option<u8> {
    match vk {
        0x20 | 0x30..=0x39 | 0x41..=0x5a | 0x60..=0x69 | 0xba..=0xc0 | 0xdb..=0xdf | 0xe2 => {
            Some(vk as u8)
        }
        _ => None,
    }
}

fn hex_virtual_key(vk: u8) -> char {
    match vk {
        b'0'..=b'9' => char::from(vk),
        0x60..=0x69 => char::from(vk - 0x60 + b'0'),
        b'A'..=b'F' => char::from(vk.to_ascii_lowercase()),
        _ => '!', // Invalid in UnicodeEntry; cannot submit an action.
    }
}

#[derive(Clone, Copy, Default)]
struct Modifiers {
    shift: bool,
    other: bool,
    left_control_only: bool,
    left_shift_only: bool,
    left_alt_only: bool,
}

impl Modifiers {
    fn any(self) -> bool {
        self.shift || self.other
    }
}

fn is_shift(vk: u32) -> bool {
    matches!(vk, 0x10 | 0xa0 | 0xa1)
}

#[derive(Clone, Copy)]
struct HookKey {
    id: PhysicalKeyId,
    vk: u32,
    down: bool,
    injected: bool,
}

struct Capture {
    activation: u32,
    search_activation: Option<u32>,
    owners: KeyOwnership,
    queue: VecDeque<Intent>,
    active: bool,
    ready: bool,
    cancelled: bool,
    query_mode: bool,
    query_swap_shown: bool,
    search_results: bool,
    search_paged: bool,
    search_density: bool,
    scroll_targets: bool,
    choose_scroll_direction: bool,
    scroll_jump_panel: bool,
    scroll_keys: clickless_core::hints::scroll::ScrollDirectionKeys,
    spatial_targets: bool,
    ordinary_targets: bool,
    tutor_ready: bool,
    tutor_open: bool,
    follow_targets: bool,
    layout_fallback: bool,
    result_focused: bool,
    scroll_mode: bool,
    // A suppressed physical Shift may not be visible to GetAsyncKeyState.
    // Keep its ownership through cancel until the matching real release.
    result_shifts: [Option<PhysicalKeyId>; 2],
    control_click_ready: bool,
    shift_click_ready: bool,
    shift_click_offer: bool,
    tracked_shift: bool,
    tracked_alt: bool,
    control_keys: ControlClickKeys,
}

impl Capture {
    fn new(activation: u32) -> Self {
        Self {
            activation,
            search_activation: None,
            owners: KeyOwnership::default(),
            queue: VecDeque::with_capacity(QUEUE_CAP),
            active: false,
            ready: false,
            cancelled: false,
            query_mode: false,
            query_swap_shown: false,
            search_results: false,
            search_paged: false,
            search_density: false,
            scroll_targets: false,
            choose_scroll_direction: false,
            scroll_jump_panel: false,
            scroll_keys: Default::default(),
            spatial_targets: false,
            ordinary_targets: false,
            tutor_ready: false,
            tutor_open: false,
            follow_targets: false,
            layout_fallback: false,
            result_focused: false,
            scroll_mode: false,
            result_shifts: [None; 2],
            control_click_ready: false,
            shift_click_ready: false,
            shift_click_offer: false,
            tracked_shift: false,
            tracked_alt: false,
            control_keys: ControlClickKeys::default(),
        }
    }

    fn is_activation_key(&self, vk: u32) -> bool {
        vk == self.activation || self.search_activation == Some(vk)
    }

    fn cancel(&mut self) {
        if self.active {
            self.cancelled = true;
        }
        self.active = false;
        self.ready = false;
        self.query_mode = false;
        self.tutor_open = false;
        self.clear_results();
        self.layout_fallback = false;
        self.scroll_mode = false;
        self.queue.clear();
        self.control_keys.clear_disarm();
    }

    fn clear_results(&mut self) {
        self.query_swap_shown = false;
        self.search_results = false;
        self.search_paged = false;
        self.search_density = false;
        self.scroll_targets = false;
        self.choose_scroll_direction = false;
        self.scroll_jump_panel = false;
        self.scroll_keys.clear();
        self.spatial_targets = false;
        self.ordinary_targets = false;
        self.tutor_ready = false;
        self.follow_targets = false;
        self.result_focused = false;
        self.control_click_ready = false;
        self.shift_click_ready = false;
        self.shift_click_offer = false;
    }

    fn pending_matches_presentation(&self, search_editor_open: bool) -> bool {
        self.queue.len() <= 1
            || (search_editor_open
                && self.active
                && self.ready
                && !self.cancelled
                && self.query_mode
                && !self.scroll_mode
                && self.queue.iter().all(|intent| {
                    matches!(
                        intent,
                        Intent::QueryKey(_)
                            | Intent::EditQuery(_)
                            | Intent::Backspace
                            | Intent::EraseWord
                    )
                }))
    }

    // An empty/unavailable result is informational, not an input mode.
    // Keep ownership of earlier captured key-ups but never capture a new
    // key because a status banner is visible.
    fn key_during_status(
        &mut self,
        key: HookKey,
        allowed: bool,
        modifiers: Modifiers,
    ) -> Option<bool> {
        if key.down && !key.injected {
            self.cancelled = true;
        }
        self.key_with_modifiers(key, allowed, false, modifiers)
    }

    #[cfg(test)]
    fn key(
        &mut self,
        key: HookKey,
        allowed: bool,
        can_start: bool,
        modifiers_held: bool,
    ) -> Option<bool> {
        self.key_with_modifiers(
            key,
            allowed,
            can_start,
            Modifiers {
                shift: false,
                other: modifiers_held,
                ..Modifiers::default()
            },
        )
    }

    // New key ownership must not outlive the foreground that painted
    // the board. The regular key path still drains prior captured
    // releases/repeats, but cannot claim new keys in the replacement app.
    fn key_scope_allows(
        &self,
        key: HookKey,
        origin: Option<(usize, u64)>,
        current: Option<(usize, u64)>,
    ) -> bool {
        key.injected || !key.down || !self.active || (origin.is_some() && origin == current)
    }

    // Enter on a still-presented selection belongs to the board, even
    // when a layout change means we can only discard it. Do not turn that
    // confirmation into a default-button press in the underlying app.
    fn discard_stale_confirmation(
        &mut self,
        key: HookKey,
        modifiers: Modifiers,
        same_foreground: bool,
    ) -> bool {
        if !same_foreground
            || !key.down
            || key.injected
            || key.vk != ENTER
            || (modifiers.any() && self.control_keys.held().is_none())
            || self.result_shifts.iter().any(Option::is_some)
            || !self.active
            || !self.ready
            || !self.result_focused
        {
            return false;
        }
        self.cancel();
        self.owners.down(key.id, Owner::Captured).owner == Owner::Captured
    }

    fn key_with_modifiers(
        &mut self,
        key: HookKey,
        allowed: bool,
        can_start: bool,
        modifiers: Modifiers,
    ) -> Option<bool> {
        if key.injected {
            if self.active {
                self.cancel();
                return Some(false);
            }
            return None;
        }
        if !allowed {
            self.cancel();
        }
        if !key.down {
            let unconfirmed = self.active
                && self.ready
                && (self.control_click_ready || self.shift_click_ready)
                && self.queue.is_empty()
                && !self.cancelled;
            let release = self.control_keys.release(key.id, unconfirmed);
            if release != ControlRelease::NotTracked {
                self.tracked_shift = false;
                self.tracked_alt = false;
            }
            match release {
                ControlRelease::NotTracked => {}
                ControlRelease::DisarmPaintedPrimary => {
                    self.owners.up(key.id);
                    self.control_click_ready = false;
                    self.shift_click_ready = false;
                    self.queue
                        .push_back(Intent::ControlReleasedBeforeConfirmation);
                    return Some(false);
                }
                ControlRelease::Retire => {
                    self.owners.up(key.id);
                    self.cancel();
                    return Some(false);
                }
            }
            for slot in &mut self.result_shifts {
                if *slot == Some(key.id) {
                    *slot = None;
                }
            }
            return (self.owners.up(key.id) == Owner::Captured).then_some(true);
        }
        if self.control_keys.held() == Some(key.id) {
            return Some(false); // Preserve the original physical Left Ctrl owner on repeats.
        }
        if self.active && self.control_keys.must_rearm() {
            if key.vk == ENTER {
                // Do not reinterpret a missed chord as a plain click or
                // leak Enter into the app's default button on this board.
                let decision = self.owners.down(key.id, Owner::Captured);
                if decision.owner == Owner::Captured && decision.fresh {
                    self.cancel();
                }
                return Some(decision.owner == Owner::Captured);
            }
            if key.vk == PRIMARY_ARM && !modifiers.any() && self.ready {
                if !self.queue.is_empty() {
                    // The disarmed frame has not been acknowledged yet.
                    // Do not change modes on top of the unpainted state.
                    return Some(
                        self.owners.down(key.id, Owner::Captured).owner == Owner::Captured,
                    );
                }
                self.control_keys.clear_disarm();
            }
        }
        if self.active && self.control_keys.held().is_some() {
            if key.vk == ENTER {
                let decision = self.owners.down(key.id, Owner::Captured);
                if decision.owner == Owner::Captured {
                    if decision.fresh {
                        let intent = if self.tracked_shift
                            && self.shift_click_ready
                            && modifiers.left_shift_only
                        {
                            Some(Intent::ShiftClick)
                        } else if self.tracked_alt
                            && self.control_click_ready
                            && modifiers.left_alt_only
                        {
                            Some(Intent::AltClick)
                        } else if !self.tracked_shift
                            && !self.tracked_alt
                            && self.control_click_ready
                            && modifiers.left_control_only
                        {
                            Some(Intent::ControlClick)
                        } else {
                            None
                        };
                        if let Some(intent) = intent.filter(|_| self.queue.is_empty()) {
                            self.control_click_ready = false;
                            self.shift_click_ready = false;
                            self.queue.push_back(intent);
                        } else {
                            self.cancel();
                        }
                    }
                    return Some(true);
                }
            }
            self.cancel();
            if key.vk == ESC {
                return Some(self.owners.down(key.id, Owner::Captured).owner == Owner::Captured);
            }
            return None; // Unrelated user chord retains its ordinary ownership.
        }
        if ((matches!(key.vk, LEFT_CONTROL | LEFT_ALT) && self.control_click_ready)
            || (key.vk == LEFT_SHIFT && self.shift_click_ready))
            && self.active
            && self.queue.is_empty()
            && self.owners.is_empty()
            && !modifiers.any()
        {
            let decision = self.owners.down(key.id, Owner::Passthrough);
            if decision.fresh {
                self.control_keys.track(key.id);
                self.tracked_shift = key.vk == LEFT_SHIFT;
                self.tracked_alt = key.vk == LEFT_ALT;
                return Some(false); // Preserve both native edges; synthesize no modifier.
            }
        }
        let owned_shift = self.result_shifts.iter().any(Option::is_some);
        let ready_results = allowed
            && self.active
            && self.ready
            && !self.cancelled
            && !self.query_mode
            && ((self.search_results || self.spatial_targets) && !self.scroll_mode
                || self.scroll_targets && self.scroll_mode)
            && self.queue.is_empty();
        let repeat_shift = self.result_shifts.contains(&Some(key.id));
        if is_shift(key.vk) && repeat_shift {
            return Some(true);
        }
        if is_shift(key.vk)
            && ready_results
            && !modifiers.other
            && ((self.owners.is_empty() && !modifiers.shift) || owned_shift)
            && let Some(slot) = self.result_shifts.iter_mut().find(|slot| slot.is_none())
            && self.owners.down(key.id, Owner::Captured).owner == Owner::Captured
        {
            *slot = Some(key.id);
            return Some(true);
        }
        let choosing_vim = self.scroll_mode
            && self.choose_scroll_direction
            && !self.scroll_jump_panel
            && self.scroll_targets
            && self.ready
            && !self.query_mode
            && !self.layout_fallback
            && !self.cancelled;
        if owned_shift {
            self.scroll_keys.clear();
            let decision = self.owners.down(key.id, Owner::Captured);
            let ours = decision.owner == Owner::Captured;
            let shifted_direction = char::from_u32(key.vk).filter(|c| "GHJKL".contains(*c));
            if let Some(letter) = shifted_direction
                && ours
                && (!decision.fresh || (choosing_vim && !modifiers.other))
            {
                if decision.fresh
                    && ready_results
                    && let Some(direction) = self.scroll_keys.press(letter)
                {
                    self.queue.push_back(Intent::ScrollDirection(direction));
                }
                return Some(true);
            }
            if key.vk == TAB && ours && !decision.fresh {
                return Some(true); // Held-Tab repeats cannot step twice or cancel the paint.
            }
            if key.vk == TAB && ours && ready_results && !modifiers.other {
                self.queue
                    .push_back(Intent::NavigateResults { backward: true });
                return Some(true);
            }
            // Never forward a transformed chord to the foreground app while
            // our suppressed Shift is held. Cancel and drain both releases.
            self.cancel();
            return Some(ours);
        }
        // A modifier chord never resolves a label or invokes a result.
        // Only our witnessed Shift+Tab above may navigate an acknowledged frame.
        if modifiers.any() {
            self.cancel();
        }
        if self.active && self.tutor_open {
            // No ordinary action, scrolling, or name command can be minted by
            // this panel. Leave system chords outside its modal key ownership.
            let is_hotkey = self.is_activation_key(key.vk);
            let tutor_key = is_hotkey
                || matches!(
                    key.vk,
                    ESC | UNICODE
                        | ENTER
                        | TAB
                        | BACKSPACE
                        | LEFT
                        | RIGHT
                        | UP
                        | DOWN
                        | HOME
                        | END
                        | DELETE
                        | PRIMARY_ARM
                        | ERASE_WORD
                        | F4
                        | F5
                        | SCROLL
                        | SEARCH
                        | FOCUS
                        | SAVED
                        | FOLLOW
                )
                || query_virtual_key(key.vk).is_some();
            let decision = self.owners.down(
                key.id,
                if tutor_key {
                    Owner::Captured
                } else {
                    Owner::Passthrough
                },
            );
            if decision.fresh {
                if decision.owner == Owner::Passthrough || key.vk == ESC || is_hotkey || !self.ready
                {
                    self.cancel();
                } else if key.vk == UNICODE {
                    if self.queue.is_empty() {
                        self.queue.push_back(Intent::ToggleLabelTutor);
                    } else {
                        self.cancel();
                    }
                }
            }
            return (decision.owner == Owner::Captured).then_some(true);
        }
        let activation = allowed
            && can_start
            && !self.active
            && !self.cancelled
            && self.is_activation_key(key.vk)
            && self.owners.is_empty()
            && !modifiers.any();
        // Only collect an owned virtual key. Text translation runs off
        // the hook, under the same visible draft and foreground scope.
        let query_key = if self.query_mode {
            query_virtual_key(key.vk)
        } else {
            None
        };
        let toggle_scroll_jump = self.scroll_mode && self.scroll_targets && key.vk == ERASE_WORD;
        let jump_digit = if self.scroll_jump_panel {
            match key.vk {
                0x30..=0x39 => u8::try_from(key.vk).ok(),
                0x60..=0x69 => u8::try_from(key.vk - 0x30).ok(),
                _ => None,
            }
        } else {
            None
        };
        let direction = if self.scroll_mode && !self.scroll_jump_panel {
            match key.vk {
                0x25 => Some(ScrollDirection::Left),
                0x26 => Some(ScrollDirection::Up),
                0x27 => Some(ScrollDirection::Right),
                0x28 => Some(ScrollDirection::Down),
                0x21 => Some(ScrollDirection::PageUp),
                0x22 => Some(ScrollDirection::PageDown),
                0x24 => Some(ScrollDirection::Top),
                0x23 => Some(ScrollDirection::Bottom),
                F4 => Some(ScrollDirection::HalfPageUp),
                F5 => Some(ScrollDirection::HalfPageDown),
                _ => None,
            }
        } else {
            None
        };
        let edit_query = if self.query_mode && !self.scroll_mode {
            match key.vk {
                LEFT => Some(QueryEdit::Left),
                RIGHT => Some(QueryEdit::Right),
                HOME => Some(QueryEdit::Start),
                END => Some(QueryEdit::End),
                DELETE => Some(QueryEdit::Delete),
                F4 => Some(QueryEdit::Undo),
                F5 => Some(QueryEdit::Redo),
                _ => None,
            }
        } else {
            None
        };
        let arm_on_focus = matches!(key.vk, PRIMARY_ARM | ERASE_WORD)
            && self.ready
            && self.result_focused
            && !self.query_mode
            && !self.scroll_mode
            && (self.ordinary_targets || self.search_results);
        let toggle_follow = key.vk == FOLLOW
            && self.ready
            && self.follow_targets
            && !self.query_mode
            && !self.scroll_mode;
        let alternate_button = if !self.query_mode && !self.scroll_mode {
            match key.vk {
                F4 => Some(Button::Right),
                F5 => Some(Button::Middle),
                _ => None,
            }
        } else {
            None
        };
        let open_tutor = self.tutor_ready
            && self.ready
            && !self.query_mode
            && !self.scroll_mode
            && key.vk == UNICODE;
        let change_density =
            self.search_density && !self.query_mode && !self.scroll_mode && key.vk == UNICODE;
        let turn_page = if self.search_paged && !self.query_mode && !self.scroll_mode {
            match key.vk {
                0x21 => Some(PageTurn::Previous),
                0x22 => Some(PageTurn::Next),
                HOME => Some(PageTurn::First),
                END => Some(PageTurn::Last),
                _ => None,
            }
        } else {
            None
        };
        let result_navigation = !self.query_mode
            && if self.scroll_mode {
                self.scroll_targets && key.vk == TAB
            } else {
                (self.search_results || self.spatial_targets) && matches!(key.vk, TAB | UP | DOWN)
            };
        // A layout without the exact unmodified keys may still browse
        // badges. Its ordinary letter events must never resolve a badge.
        let label_key = if self.query_mode || self.layout_fallback || self.scroll_jump_panel {
            None
        } else {
            label(key.vk)
        };
        let apply_swap = self.query_mode
            && self.query_swap_shown
            && !self.scroll_mode
            && self.queue.is_empty()
            && key.vk == TAB;
        let vim_letter = (choosing_vim && !modifiers.any())
            .then(|| {
                char::from_u32(key.vk)
                    .map(|c| c.to_ascii_lowercase())
                    .filter(|c| "hjkludg".contains(*c))
            })
            .flatten();
        // Reopen the direction chooser only from an explicitly highlighted,
        // already-directed scroll region. F3 elsewhere retains its existing meaning.
        let rechoose_scroll = key.vk == UNICODE
            && self.scroll_mode
            && !self.scroll_jump_panel
            && self.scroll_targets
            && self.result_focused
            && !self.query_mode
            && !self.layout_fallback;
        let semantic_key = self.active
            && (self.is_activation_key(key.vk)
                || matches!(key.vk, ESC | BACKSPACE | ENTER | SEARCH | SCROLL)
                || direction.is_some()
                || vim_letter.is_some()
                || rechoose_scroll
                || toggle_scroll_jump
                || jump_digit.is_some()
                || alternate_button.is_some()
                || arm_on_focus
                || (!self.query_mode && !self.scroll_mode && matches!(key.vk, FOCUS | SAVED))
                || result_navigation
                || toggle_follow
                || (key.vk == SPACE && self.shift_click_offer)
                || apply_swap
                || turn_page.is_some()
                || change_density
                || open_tutor
                || edit_query.is_some()
                || (self.query_mode && matches!(key.vk, UNICODE | ERASE_WORD | FOCUS))
                || if self.query_mode {
                    query_key.is_some()
                } else {
                    label_key.is_some()
                });
        let owner = if activation || semantic_key {
            Owner::Captured
        } else {
            Owner::Passthrough
        };
        let decision = self.owners.down(key.id, owner);
        if decision.owner == Owner::Passthrough {
            if decision.fresh && self.active {
                self.cancel();
            }
            return None;
        }
        if !decision.fresh {
            return Some(true);
        }
        if vim_letter.is_none() {
            self.scroll_keys.clear();
        }
        if activation {
            self.active = true;
            let intent = if self.search_activation == Some(key.vk) {
                Intent::ActivateSearch
            } else {
                Intent::Activate
            };
            self.queue.push_back(intent);
        } else if key.vk == ESC
            || self.is_activation_key(key.vk)
            || !self.ready
            || self.queue.len() >= QUEUE_CAP
        {
            self.cancel();
        } else {
            let intent = if toggle_scroll_jump {
                Intent::ToggleScrollJumpPanel
            } else if let Some(digit) = jump_digit {
                Intent::JumpScrollContainer(digit)
            } else if self.scroll_jump_panel && key.vk == ENTER {
                return Some(true); // A displayed number must be selected first.
            } else if key.vk == BACKSPACE {
                Intent::Backspace
            } else if key.vk == ERASE_WORD && self.query_mode {
                Intent::EraseWord
            } else if key.vk == UNICODE && self.query_mode {
                Intent::UnicodeEntry
            } else if key.vk == SCROLL {
                Intent::StartScroll
            } else if rechoose_scroll {
                Intent::ChooseScrollDirection
            } else if let Some(c) = vim_letter {
                if !self.queue.is_empty() {
                    self.cancel();
                    return Some(true);
                }
                let Some(direction) = self.scroll_keys.press(c) else {
                    return Some(true);
                };
                Intent::ScrollDirection(direction)
            } else if let Some(direction) = direction {
                Intent::ScrollDirection(direction)
            } else if key.vk == SEARCH {
                Intent::StartSearch
            } else if !self.query_mode && !self.scroll_mode && key.vk == SAVED {
                Intent::OpenSavedLabels
            } else if self.query_mode && !self.scroll_mode && key.vk == FOCUS {
                Intent::ReturnToLabels
            } else if !self.query_mode && !self.scroll_mode && key.vk == FOCUS {
                Intent::ToggleFocus
            } else if key.vk == SPACE && self.shift_click_offer {
                Intent::ToggleShiftClick
            } else if toggle_follow {
                Intent::ToggleClickFollow
            } else if arm_on_focus {
                if key.vk == ERASE_WORD {
                    Intent::ToggleDoubleOnFocus
                } else {
                    Intent::TogglePrimaryOnFocus
                }
            } else if let Some(button) = alternate_button {
                Intent::ToggleClick(button)
            } else if open_tutor {
                Intent::ToggleLabelTutor
            } else if change_density {
                Intent::ToggleSearchDensity
            } else if let Some(direction) = turn_page {
                Intent::ChangeSearchPage(direction)
            } else if result_navigation {
                Intent::NavigateResults {
                    backward: key.vk == UP,
                }
            } else if apply_swap {
                Intent::ApplySwapOffer
            } else if key.vk == ENTER {
                if self.query_mode {
                    Intent::SubmitSearch
                } else if self.result_focused
                    && (self.search_results || self.scroll_targets || self.spatial_targets)
                {
                    Intent::ActivateResult
                } else if self.scroll_mode {
                    // No currently painted, directed selection. Do not pass
                    // Enter to the app or accidentally arm a click.
                    return Some(true);
                } else {
                    Intent::ToggleClick(Button::Left)
                }
            } else if let Some(edit) = edit_query {
                Intent::EditQuery(edit)
            } else if let Some(vk) = query_key {
                Intent::QueryKey(vk)
            } else if let Some(letter) = label_key {
                Intent::Letter(letter)
            } else {
                self.cancel();
                return Some(true);
            };
            self.queue.push_back(intent);
        }
        Some(true)
    }
}

struct Discover {
    generation: u64,
    until: Instant,
}

struct WarmWorker {
    discover: SyncSender<Discover>,
    commands: SyncSender<Command>,
    replies: Receiver<Reply>,
    thread: JoinHandle<()>,
}

struct Verify {
    token: SelectionToken,
    source: SelectionSource,
    until: Instant,
}

enum Command {
    Verify {
        request: Verify,
        keep_for_follow: bool,
    },
    PrepareClick(Verify),
    VerifyFirstDouble(Verify),
    VerifySecondDouble(Verify),
    ResolvePoint {
        token: SelectionToken,
        until: Instant,
    },
    Focus(Verify),
    DiscoverOrdinary {
        generation: u64,
        until: Instant,
    },
    DiscoverScroll {
        generation: u64,
        previous: Option<u64>,
        until: Instant,
    },
    Scroll {
        token: SelectionToken,
        direction: ScrollDirection,
        until: Instant,
    },
    SavedLabels {
        generation: u64,
        until: Instant,
    },
    Search {
        generation: u64,
        query: String,
        until: Instant,
    },
}

// A successful post-hover verification may keep the worker alive just long
// enough to read one adjacent generation. It grants no action or desktop
// scope and cannot back an ordinary read before verification.
#[derive(Clone, Copy)]
struct FollowRefreshPermit {
    generation: u64,
    expires: Instant,
}

impl FollowRefreshPermit {
    fn new(previous: u64, now: Instant) -> Option<Self> {
        Some(Self {
            generation: previous.checked_add(1)?,
            expires: now.checked_add(IPC_BUDGET)?,
        })
    }

    fn permits(self, generation: u64, until: Instant, now: Instant) -> bool {
        generation == self.generation
            && now < self.expires
            && until > now
            && until.saturating_duration_since(now) <= IPC_BUDGET
    }
}

enum Reply {
    Discovered(Result<ScrollDiscovery, String>),
    Verified(Result<SelectionToken, String>),
    PointResolved(Result<SelectionToken, String>),
    ClickPrepared(Result<SelectionToken, String>),
    FirstDoubleVerified(Result<SelectionToken, String>),
    SecondDoubleVerified(Result<SelectionToken, String>),
    Searched(Result<SearchAnswer, String>),
    SavedLabels(Result<ResolvedLabels, String>),
    Scrolled(Result<ScrollReceipt, String>),
    Focused(Result<SelectionToken, String>),
}

// Check the exact boundary between UI presentation and worker replies.
// A reply never creates permission to dispatch just by arriving on a channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReplyPhase {
    Discovery,
    Verification,
}

#[derive(Clone, Copy)]
struct ReplyBoundary {
    active: bool,
    cancelled: bool,
    ready: bool,
    queued: bool,
    scoped: bool,
    presented: bool,
    verification_until: Option<Instant>,
    discovery_until: Instant,
    session_until: Instant,
}

impl ReplyBoundary {
    fn permits(self, phase: ReplyPhase, now: Instant) -> bool {
        if !self.active || self.cancelled || self.ready || self.queued || now >= self.session_until
        {
            return false;
        }
        match phase {
            ReplyPhase::Discovery => {
                !self.scoped
                    && !self.presented
                    && self.verification_until.is_none()
                    && now < self.discovery_until
            }
            ReplyPhase::Verification => {
                self.scoped
                    && !self.presented
                    && self.verification_until.is_some_and(|until| now < until)
            }
        }
    }
}

// Fault controls exist only in the separately compiled, scoped fixture.
// They delay a daemon observation, never grant an action or bypass a provider.
#[cfg(feature = "test-fixture-target")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FixtureFault {
    HoldDiscovery,
    HoldVerification,
    HoldLayoutRetirement,
    HideFailure,
}

#[cfg(feature = "test-fixture-target")]
fn take_fixture_fault() -> Result<Option<FixtureFault>, String> {
    let Some(path) = std::env::var_os("CLICKLESS_SEMANTIC_TEST_FAULT_FILE") else {
        return Ok(None);
    };
    let raw = match std::fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Cannot read fixture fault: {error}")),
    };
    std::fs::remove_file(&path)
        .map_err(|error| format!("Cannot consume fixture fault: {error}"))?;
    match raw.trim() {
        "hold-discovery" => Ok(Some(FixtureFault::HoldDiscovery)),
        "hold-verification" => Ok(Some(FixtureFault::HoldVerification)),
        "hold-layout-retirement" => Ok(Some(FixtureFault::HoldLayoutRetirement)),
        "hide-failure" => Ok(Some(FixtureFault::HideFailure)),
        _ => Err("Unknown fixture fault".into()),
    }
}

#[derive(Clone, Copy)]
struct DoubleContinuation {
    token: SelectionToken,
    deadline: Instant,
    swapped_buttons: bool,
}

impl DoubleContinuation {
    fn matches(self, observed: SelectionToken, now: Instant, swapped_buttons: bool) -> bool {
        now < self.deadline && observed == self.token && swapped_buttons == self.swapped_buttons
    }
}

fn click_modifiers_current(modifier: Option<NativeClickModifier>) -> bool {
    if let Some(modifier) = modifier {
        modifier.is_only_left_held()
    } else {
        [0x10, 0x11, 0x12, 0x5b, 0x5c]
            .iter()
            .all(|vk| unsafe { GetAsyncKeyState(*vk) } >= 0)
    }
}

fn swap_buttons() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    (unsafe { GetSystemMetrics(SM_SWAPBUTTON) }) != 0
}

struct Session {
    #[cfg(feature = "test-fixture-target")]
    fixture_fault: Option<FixtureFault>,
    local: DaemonScope,
    request: Request,
    open_search_after_discovery: bool,
    scope: Option<Scope>,
    presentation: Option<SemanticFrame>,
    commands: SyncSender<Command>,
    replies: Receiver<Reply>,
    thread: JoinHandle<()>,
    expires: Instant,
    discovery_until: Instant,
    last_check: Instant,
    verify_until: Option<Instant>,
    action: Action,
    // Frozen at selection, never inferred from a late worker reply.
    selected_action: Option<Action>,
    resolving_point: bool,
    // Daemon's independently verified native hit; terminal Focus only.
    focus_native_hit: Option<usize>,
    click_positioned: bool,
    double_second: Option<DoubleContinuation>,
    modified_primary: Option<NativeClickModifier>,
    shift_armed: bool,
    click_follow: bool,
    click_followups: u8,
    query: Option<QueryDraft>,
    unicode_entry: Option<UnicodeEntry>,
    submitted_query: Option<QueryDraft>,
    offered_swap: Option<u8>,
    ranked_matches: Vec<u64>,
    search_page: SearchPage,
    focused_match: Option<u64>,
    search_until: Option<Instant>,
    saved_until: Option<Instant>,
    saved_board: bool,
    scroll_mode: bool,
    scroll: ScrollChain,
}

impl Session {
    fn may_follow_click(&self, token: SelectionToken) -> bool {
        self.click_follow
            && !self.saved_board
            && !self.scroll_mode
            && self.query.is_none()
            && self.action.permits_click_followup(token.candidate)
    }

    fn selection_source(&self) -> SelectionSource {
        if self.submitted_query.is_some() {
            SelectionSource::Search
        } else {
            SelectionSource::Labels
        }
    }
}

// Passive notices are scoped to the foreground generation that produced
// them. They never retain the session or authorize input.
#[derive(Clone, Copy)]
struct StatusLease {
    origin: (usize, u64),
    until: Instant,
}

impl StatusLease {
    fn permits(self, current: Option<(usize, u64)>, now: Instant) -> bool {
        now < self.until && current == Some(self.origin)
    }
}

/// Exclusion lookup lives outside the hook. Until a new foreground's
/// executable is attested, semantic activation keys belong to the app.
struct AppBypass {
    policy: SearchPolicy,
    observed: Option<(usize, u64)>,
    permit: Option<ActivationPermit>,
}

impl AppBypass {
    fn refresh(&mut self, watch: &DaemonWatch) {
        let current = watch.activation_stamp().ok();
        if current != self.observed {
            self.observed = current;
            self.permit = current
                .and_then(|stamp| watch.attest_activation_app(stamp))
                .and_then(|(permit, image)| {
                    self.policy.permits(Some(&image)).ok().map(|()| permit)
                });
        }
    }

    fn allows(&self, current: Option<(usize, u64)>) -> bool {
        self.permit
            .is_some_and(|permit| current.is_some_and(|stamp| permit.matches_current_owner(stamp)))
    }
}

pub(super) struct Runtime {
    capture: Capture,
    app_bypass: Option<AppBypass>,
    controller: Controller,
    watch: DaemonWatch,
    overlay: Option<WindowsOverlay>,
    query_raster: Option<super::overlay_query::QueryRaster>,
    session: Option<Session>,
    retired: Option<JoinHandle<()>>,
    warm: Option<WarmWorker>,
    warm_retry_at: Instant,
    epoch: u64,
    status_lease: Option<StatusLease>,
    activation_stamp: Option<(usize, u64)>,
    #[cfg(feature = "test-fixture-target")]
    fixture_input: Option<(usize, usize)>,
    #[cfg(feature = "test-fixture-target")]
    hook_samples: Vec<u64>,
    #[cfg(feature = "test-fixture-target")]
    hook_consumed: usize,
    #[cfg(feature = "test-fixture-target")]
    hook_reported: bool,
    #[cfg(feature = "test-fixture-target")]
    fixture_discarded_layout_enter: bool,
}

impl Runtime {
    pub(super) fn from_config(configured: Option<SemanticHotkey>) -> Result<Option<Self>, String> {
        // Explicit environment override retained for existing fixture and
        // developer use. Invalid input fails closed, never picks a default.
        let hotkey = match std::env::var_os("CLICKLESS_SEMANTIC_HOTKEY") {
            Some(value) => {
                SemanticHotkey::parse(value.to_str().ok_or("Invalid semantic activation key")?)
                    .map_err(|error| error.to_string())?
            }
            None => configured,
        };
        let Some(hotkey) = hotkey else {
            return Ok(None);
        };
        let (activation, search_activation) = activation_keys(hotkey);
        if std::iter::once(activation)
            .chain(search_activation)
            .any(|key| super::scancode::vk_to_logical(key).is_some())
        {
            return Err("Semantic activation conflicts with a legacy key".into());
        }
        let mut capture = Capture::new(activation);
        capture.search_activation = search_activation;
        super::hint_probe::verify_startup_dpi()?;
        let policy = load_activation_exclusions()?;
        let app_bypass = policy.needs_identity().then_some(AppBypass {
            policy,
            observed: None,
            permit: None,
        });
        #[cfg(feature = "test-fixture-target")]
        let fixture_input = fixture_input()?;
        Ok(Some(Self {
            capture,
            app_bypass,
            controller: Controller::default(),
            watch: DaemonWatch::start()?,
            overlay: None,
            query_raster: super::overlay_query::QueryRaster::prepare(),
            session: None,
            retired: None,
            warm: None,
            warm_retry_at: Instant::now(),
            epoch: 0,
            status_lease: None,
            activation_stamp: None,
            #[cfg(feature = "test-fixture-target")]
            fixture_input,
            #[cfg(feature = "test-fixture-target")]
            hook_samples: Vec::with_capacity(1024),
            #[cfg(feature = "test-fixture-target")]
            hook_consumed: 0,
            #[cfg(feature = "test-fixture-target")]
            hook_reported: false,
            #[cfg(feature = "test-fixture-target")]
            fixture_discarded_layout_enter: false,
        }))
    }

    pub(super) fn key(&mut self, key: KBDLLHOOKSTRUCT, down: bool, allowed: bool) -> Option<bool> {
        let Ok(scan) = u16::try_from(key.scanCode) else {
            self.capture.cancel();
            return Some(false);
        };
        let modifiers =
            if down && (self.capture.active || self.capture.is_activation_key(key.vkCode)) {
                Modifiers {
                    shift: unsafe { GetAsyncKeyState(0x10) } < 0,
                    other: [0x11, 0x12, 0x5b, 0x5c]
                        .iter()
                        .any(|vk| unsafe { GetAsyncKeyState(*vk) } < 0),
                    // The hook precedes the update for its *current* key.
                    // For an Enter event we sample the already-held modifiers,
                    // never infer the transition of the Ctrl key being processed.
                    left_control_only: key.vkCode == ENTER
                        && self.capture.control_keys.held().is_some()
                        && !self.capture.tracked_shift
                        && !self.capture.tracked_alt
                        && NativeClickModifier::Control.is_only_left_held(),
                    left_shift_only: key.vkCode == ENTER
                        && self.capture.control_keys.held().is_some()
                        && self.capture.tracked_shift
                        && NativeClickModifier::Shift.is_only_left_held(),
                    left_alt_only: key.vkCode == ENTER
                        && self.capture.control_keys.held().is_some()
                        && self.capture.tracked_alt
                        && NativeClickModifier::Alt.is_only_left_held(),
                }
            } else {
                Modifiers::default()
            };
        let injected = key.flags & 0x10 != 0;
        // The separately compiled fixture binary can receive marked OS
        // synthetic key events ONLY while the exact fixture HWND is foreground.
        // No worker targeting or native point verification is bypassed.
        #[cfg(feature = "test-fixture-target")]
        let injected = injected
            && !self.fixture_input.is_some_and(|(hwnd, nonce)| {
                key.flags & 2 == 0
                    && key.dwExtraInfo == nonce
                    && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }
                        as usize
                        == hwnd
            });
        let was_active = self.capture.active;
        let hook_key = HookKey {
            id: PhysicalKeyId::from_windows(scan, key.flags & 1 != 0, key.vkCode),
            vk: key.vkCode,
            down,
            injected,
        };
        // A foreground change can beat the next full scope/layout poll.
        // Use only the cheap original HWND + event stamp in the hook.
        let (origin, current) = if allowed && down && was_active && !hook_key.injected {
            (
                self.session
                    .as_ref()
                    .map(|session| session.local.activation_stamp())
                    .or(self.activation_stamp),
                self.watch.activation_stamp().ok(),
            )
        } else {
            (None, None)
        };
        let allowed = allowed && self.capture.key_scope_allows(hook_key, origin, current);
        let layout_changed = allowed
            && down
            && was_active
            && !hook_key.injected
            && self
                .session
                .as_ref()
                .is_some_and(|session| !session.local.input_layout_current());
        if layout_changed
            && hook_key.vk == ENTER
            && self.capture.discard_stale_confirmation(
                hook_key,
                modifiers,
                self.watch.activation_stamp().ok() == origin,
            )
        {
            #[cfg(feature = "test-fixture-target")]
            {
                self.fixture_discarded_layout_enter = self.fixture_input.is_some();
            }
            return Some(true);
        }
        let allowed = allowed && !layout_changed;
        let attempted_activation = allowed
            && down
            && !hook_key.injected
            && !was_active
            && self.capture.is_activation_key(hook_key.vk);
        let attested_stamp = if attempted_activation && self.app_bypass.is_some() {
            self.watch.activation_stamp().ok()
        } else {
            None
        };
        let outcome = if self.status_lease.is_some() {
            self.capture.key_during_status(hook_key, allowed, modifiers)
        } else {
            self.capture.key_with_modifiers(
                hook_key,
                allowed,
                self.session.is_none()
                    && self.retired.is_none()
                    && self
                        .app_bypass
                        .as_ref()
                        .is_none_or(|bypass| bypass.allows(attested_stamp)),
                modifiers,
            )
        };
        if !was_active && self.capture.active {
            // In the configured case keep the exact authorized hook-time
            // stamp; re-sampling here could silently switch to another app.
            self.activation_stamp = if self.app_bypass.is_some() {
                attested_stamp
            } else {
                self.watch.activation_stamp().ok()
            };
            if self.activation_stamp.is_none() {
                self.capture.cancel();
            }
        }
        outcome
    }

    #[cfg(feature = "test-fixture-target")]
    pub(super) fn fixture_hook_start(&self, key: &KBDLLHOOKSTRUCT) -> Option<Instant> {
        if self.hook_samples.len() == 1024 {
            return None;
        }
        self.fixture_input
            .filter(|(hwnd, nonce)| {
                key.flags & 0x12 == 0x10
                    && key.dwExtraInfo == *nonce
                    && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }
                        as usize
                        == *hwnd
            })
            .map(|_| Instant::now())
    }

    #[cfg(feature = "test-fixture-target")]
    pub(super) fn fixture_hook_sample(&mut self, started: Instant, consumed: bool) {
        if self.hook_samples.len() < 1024 {
            self.hook_samples
                .push(u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX));
            self.hook_consumed += usize::from(consumed);
        }
    }

    #[cfg(feature = "test-fixture-target")]
    fn report_hook_samples(&mut self) {
        if self.hook_reported || self.hook_samples.len() != 1024 {
            return;
        }
        self.hook_reported = true;
        self.hook_samples.sort_unstable();
        let samples = &self.hook_samples;
        crate::gui_error::log_event(&format!(
            "semantic hook metrics: n=1024 consumed={} passthrough={} p50_ns={} p95_ns={} p99_ns={} max_ns={}",
            self.hook_consumed,
            1024 - self.hook_consumed,
            samples[511],
            samples[972],
            samples[1013],
            samples[1023]
        ));
    }

    pub(super) fn request_cancel(&mut self) {
        self.capture.cancel();
    }

    fn show(&mut self, frame: &SemanticFrame) -> Result<(), String> {
        if self.overlay.is_none() {
            self.overlay = Some(WindowsOverlay::new_semantic()?);
        }
        #[cfg(feature = "test-fixture-target")]
        let overlay_started = Instant::now();
        let result = self
            .overlay
            .as_mut()
            .unwrap()
            .show_semantic(frame, self.query_raster.as_mut());
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some() {
            crate::gui_error::log_event(&format!(
                "semantic presentation stage: overlay_show_us={}",
                overlay_started.elapsed().as_micros()
            ));
        }
        if result.is_err() {
            self.overlay = None;
        }
        result
    }

    fn hide(&mut self) -> Result<(), String> {
        if let Some(overlay) = self.overlay.as_mut() {
            let result = overlay.hide_semantic();
            if result.is_err() {
                self.overlay = None;
            }
            result?;
        }
        Ok(())
    }

    fn retire(&mut self) {
        if let Some(session) = self.session.take() {
            // Dropping channels cancels the generation; the thread owns the
            // authenticated job and has bounded IPC/idle deadlines.
            self.retired = Some(session.thread);
        }
    }

    fn reap(&mut self) {
        if self.warm.as_ref().is_some_and(|w| w.thread.is_finished())
            && let Some(warm) = self.warm.take()
        {
            let _ = warm.thread.join();
            self.warm_retry_at = Instant::now() + IPC_BUDGET;
        }
        if self.retired.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(thread) = self.retired.take()
        {
            let _ = thread.join();
        }
    }

    pub(super) fn stop(&mut self) {
        self.capture.cancel();
        self.capture.cancelled = false;
        self.controller.cancel();
        self.activation_stamp = None;
        self.status_lease = None;
        self.retire();
        if let Some(warm) = self.warm.take() {
            self.retired = Some(warm.thread);
        }
        let _ = self.hide();
    }

    fn status(&mut self, status: SemanticStatus, origin: (usize, u64)) -> Result<(), String> {
        let lease = StatusLease {
            origin,
            until: Instant::now() + Duration::from_secs(2),
        };
        let frame = status_frame(&crate::display::monitor_rects(), status)?;
        if !lease.permits(self.watch.activation_stamp().ok(), Instant::now()) {
            return Ok(());
        }
        self.show(&frame)?;
        // If rendering raced a foreground change, remove the notice
        // immediately; never roll the lease forward to the new window.
        if !lease.permits(self.watch.activation_stamp().ok(), Instant::now()) {
            return self.hide();
        }
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some() {
            crate::gui_error::log_event(&format!(
                "semantic fixture: non-interactive status presented ({status:?})"
            ));
        }
        self.capture.cancel();
        self.capture.cancelled = false;
        self.status_lease = Some(lease);
        Ok(())
    }

    // Keep at most one authenticated, idle worker. Warming does not scan
    // the desktop, and may never dispatch an action. Startup has its own
    // bounded preparation budget; discovery and verification still have
    // the original 500 ms action deadlines.
    fn warm_worker(&mut self) -> Result<(), String> {
        if self.warm.is_some() || self.session.is_some() || self.retired.is_some() {
            return Ok(());
        }
        if Instant::now() < self.warm_retry_at {
            return Ok(());
        }
        self.epoch = self.epoch.checked_add(1).ok_or("Worker epoch exhausted")?;
        let epoch = self.epoch;
        #[cfg(feature = "test-fixture-target")]
        let report_ready = self.fixture_input.is_some();
        let executable = std::env::current_exe().map_err(|_| "Worker executable unavailable")?;
        let (discover, discover_rx) = sync_channel::<Discover>(1);
        let (commands, command_rx) = sync_channel::<Command>(1);
        let (reply_tx, replies) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("clickless-semantic-session".into())
            .spawn(move || {
                let preparation = (|| {
                    let until = Instant::now() + Duration::from_secs(2);
                    let mut worker = Worker::spawn(&executable, epoch, until)?;
                    worker.prepare(until)?;
                    Ok::<_, String>(worker)
                })();
                let mut worker = match preparation {
                    Ok(worker) => worker,
                    Err(error) => {
                        let _ = reply_tx.send(Reply::Discovered(Err(error)));
                        return;
                    }
                };
                #[cfg(feature = "test-fixture-target")]
                if report_ready {
                    crate::gui_error::log_event("semantic fixture: worker prepared");
                }
                let Ok(discovery) = discover_rx.recv_timeout(Duration::from_secs(60)) else {
                    return;
                };
                let result = (|| {
                    if Instant::now() >= discovery.until {
                        return Err("Semantic discovery expired".into());
                    }
                    let snapshot = worker.discover(discovery.generation, discovery.until)?;
                    Ok((worker, snapshot))
                })();
                let (mut worker, snapshot) = match result {
                    Ok(pair) => pair,
                    Err(error) => {
                        let _ = reply_tx.send(Reply::Discovered(Err(error)));
                        return;
                    }
                };
                if reply_tx
                    .send(Reply::Discovered(Ok(ScrollDiscovery {
                        snapshot,
                        resume: None,
                    })))
                    .is_err()
                {
                    return;
                }
                let mut follow_permit: Option<FollowRefreshPermit> = None;
                loop {
                    let timeout = follow_permit.map_or(SESSION_BUDGET, |permit| {
                        permit.expires.saturating_duration_since(Instant::now())
                    });
                    let Ok(command) = command_rx.recv_timeout(timeout) else {
                        break;
                    };
                    match (follow_permit.take(), &command) {
                        (Some(permit), Command::DiscoverOrdinary { generation, until })
                            if permit.permits(*generation, *until, Instant::now()) => {}
                        (Some(_), _) | (None, Command::DiscoverOrdinary { .. }) => break,
                        (None, _) => {}
                    }
                    match command {
                        Command::DiscoverOrdinary { generation, until } => {
                            let result = worker.discover(generation, until).map(|snapshot| {
                                ScrollDiscovery {
                                    snapshot,
                                    resume: None,
                                }
                            });
                            let failed = result.is_err();
                            if reply_tx.send(Reply::Discovered(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::DiscoverScroll {
                            generation,
                            previous,
                            until,
                        } => {
                            let result = worker.discover_scroll_board(generation, previous, until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::Discovered(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::Scroll {
                            token,
                            direction,
                            until,
                        } => {
                            let result = worker.scroll(token, direction, until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::Scrolled(result)).is_err() || failed {
                                break;
                            }
                            // The authenticated channel is still scoped.
                            // An applied action may leave a read-only focus
                            // witness, never a reusable native selection.
                        }
                        Command::SavedLabels { generation, until } => {
                            let result = worker.saved_labels(generation, until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::SavedLabels(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::Search {
                            generation,
                            query,
                            until,
                        } => {
                            let result = worker.search(generation, &query, until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::Searched(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::ResolvePoint { token, until } => {
                            let result = worker.resolve_point(token, until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::PointResolved(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::PrepareClick(verify) => {
                            let result =
                                worker.prepare_click(verify.token, verify.source, verify.until);
                            let failed = result.is_err();
                            if reply_tx.send(Reply::ClickPrepared(result)).is_err() || failed {
                                break;
                            }
                        }
                        Command::VerifyFirstDouble(verify) => {
                            let result = worker.verify_first_double(
                                verify.token,
                                verify.source,
                                verify.until,
                            );
                            let failed = result.is_err();
                            if reply_tx.send(Reply::FirstDoubleVerified(result)).is_err() || failed
                            {
                                break;
                            }
                        }
                        Command::VerifySecondDouble(verify) => {
                            let result = worker.verify(verify.token, verify.source, verify.until);
                            let _ = reply_tx.send(Reply::SecondDoubleVerified(result));
                            break;
                        }
                        Command::Focus(verify) => {
                            let result = worker.focus(verify.token, verify.source, verify.until);
                            let _ = reply_tx.send(Reply::Focused(result));
                            break;
                        }
                        Command::Verify {
                            request,
                            keep_for_follow,
                        } => {
                            let result =
                                worker.verify(request.token, request.source, request.until);
                            if keep_for_follow && result.as_ref().ok() == Some(&request.token) {
                                follow_permit = FollowRefreshPermit::new(
                                    request.token.generation,
                                    Instant::now(),
                                );
                            }
                            if reply_tx.send(Reply::Verified(result)).is_err()
                                || follow_permit.is_none()
                            {
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|_| "Cannot start semantic supervisor")?;
        self.warm = Some(WarmWorker {
            discover,
            commands,
            replies,
            thread,
        });
        Ok(())
    }

    fn start(&mut self, clock: Instant, open_search: bool) -> Result<(), String> {
        let started = Instant::now();
        let local = self.watch.capture()?;
        if self.activation_stamp.take() != Some(local.activation_stamp()) {
            return Err("Foreground changed since semantic activation".into());
        }
        if self.app_bypass.as_ref().is_some_and(|bypass| {
            !bypass
                .permit
                .is_some_and(|permit| permit.still_matches(&local))
        }) {
            return Err("Semantic activation application changed or unavailable".into());
        }
        #[cfg(feature = "test-fixture-target")]
        if self
            .fixture_input
            .is_some_and(|(hwnd, _)| local.controller_scope(1).window.token != hwnd as u64)
        {
            return Err("Fixture foreground scope changed".into());
        }
        #[cfg(feature = "test-fixture-target")]
        let fixture_fault = if self.fixture_input.is_some() {
            take_fixture_fault()?
        } else {
            None
        };
        self.warm_worker()?;
        if self.warm.is_none() {
            return Err("Semantic worker unavailable".into());
        }
        let request = self
            .controller
            .begin(
                local.controller_scope(self.epoch),
                millis(clock),
                500,
                10_000,
            )
            .map_err(|_| "Cannot begin semantic generation")?;
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some() {
            crate::gui_error::log_event("semantic fixture: activation accepted");
        }
        self.capture.layout_fallback = !local.has_label_keys();
        let pending = status_frame(&local.monitor_rects(), SemanticStatus::Scanning)?;
        self.show(&pending)?;
        let until = started + IPC_BUDGET;
        let WarmWorker {
            discover,
            commands,
            replies,
            thread,
        } = self.warm.take().ok_or("Semantic worker unavailable")?;
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some()
            && let Some(trace) = DiscoverTrace::open(false, request.generation(), started)
        {
            trace.mark(DiscoverPhase::Dispatch, &DiscoverCounts::default());
        }
        let sent = discover.try_send(Discover {
            generation: request.generation(),
            until,
        });
        self.session = Some(Session {
            #[cfg(feature = "test-fixture-target")]
            fixture_fault,
            local,
            request,
            open_search_after_discovery: open_search,
            scope: None,
            presentation: None,
            commands,
            replies,
            thread,
            expires: started + SESSION_BUDGET,
            discovery_until: until,
            last_check: started,
            verify_until: None,
            action: Action::Move,
            selected_action: None,
            resolving_point: false,
            focus_native_hit: None,
            click_positioned: false,
            double_second: None,
            modified_primary: None,
            shift_armed: false,
            click_follow: false,
            click_followups: 0,
            query: None,
            unicode_entry: None,
            submitted_query: None,
            offered_swap: None,
            ranked_matches: Vec::new(),
            search_page: SearchPage::default(),
            focused_match: None,
            search_until: None,
            saved_until: None,
            saved_board: false,
            scroll_mode: false,
            scroll: ScrollChain::default(),
        });
        sent.map_err(|_| "Semantic discovery unavailable".to_string())?;
        #[cfg(feature = "test-fixture-target")]
        if fixture_fault == Some(FixtureFault::HoldDiscovery) {
            crate::gui_error::log_event("semantic fault: discovery dispatched; reply held");
        }
        Ok(())
    }

    fn redraw(&mut self) -> Result<(), String> {
        self.redraw_with_focus(None, None)
    }

    fn redraw_with_focus(
        &mut self,
        backward_edge: Option<bool>,
        scroll_offer: Option<u64>,
    ) -> Result<(), String> {
        #[cfg(feature = "test-fixture-target")]
        let layout_started = Instant::now();
        let snapshot = self
            .controller
            .snapshot()
            .ok_or("No active semantic snapshot")?;
        let monitors: Vec<_> = snapshot.monitors().iter().map(|m| m.bounds).collect();
        let session = self.session.as_ref().ok_or("No semantic session")?;
        let complete_layout = !snapshot.truncated();
        let search_density = !session.saved_board
            && !session.scroll_mode
            && session.submitted_query.is_some()
            && session.ranked_matches.len() > 1;
        let search_position = search_density
            .then(|| session.search_page.position(session.ranked_matches.len()))
            .flatten();
        let page_position = search_position.filter(|&(_, pages)| pages > 1);
        // Requesting the edge is not selecting a target: the renderer
        // establishes visibility for this new page before focus is chosen.
        let show_focus_action = session.focused_match.is_some() || backward_edge.is_some();
        let layout_fallback = !session.local.has_label_keys();
        // Ordinary and saved badges are navigable even when their letter
        // shortcuts are available. Ranked and scroll boards stay separate.
        let spatial_board = !session.scroll_mode && session.submitted_query.is_none();
        let spatial_help = if show_focus_action {
            "tab / enter"
        } else {
            "tab to highlight"
        };
        let ranked_status = |focused| {
            session
                .search_page
                .caption(
                    session.ranked_matches.len(),
                    session.action,
                    focused,
                    snapshot.truncated(),
                    session.click_follow,
                )
                .ok_or("Invalid ranked search caption")
        };
        let scroll_banner = |focused| {
            if session.scroll.jump_panel {
                return "1-0 highlight / f2 back / esc".to_string();
            }
            let direction = session.scroll.direction.map(ScrollDirection::name);
            let help = match (direction, focused) {
                (Some(_), true) if !layout_fallback => "enter / f3 dir / f2 nums",
                (Some(_), true) => "enter scrolls / f2 nums",
                (Some(_), false) if layout_fallback => "tab / f2 nums",
                (Some(_), false) => "tab or label / f2 nums",
                (None, _) if !layout_fallback => "hjkl / shift dash / ud / gg G / f2 nums",
                (None, true) => "choose direction / f2 nums",
                (None, false) => "tab / arrows / pgup pgdn / f2 nums",
            };
            let suffix = if snapshot.truncated() {
                " / partial"
            } else {
                ""
            };
            if let Some(blocked) = session.scroll.blocked {
                format!("{} / direction / f2 nums{suffix}", blocked.caption())
            } else {
                direction.map_or_else(
                    || format!("{help}{suffix}"),
                    |direction| format!("{direction} / {help}{suffix}"),
                )
            }
        };
        let mut frame = if session.saved_board {
            let status = format!("saved / move only / {spatial_help}");
            semantic_frame_with_status(self.controller.visible(), &monitors, false, Some(&status))?
        } else if session.scroll_mode {
            let status = scroll_banner(session.focused_match.is_some() || scroll_offer.is_some());
            semantic_frame_with_status(
                self.controller.visible(),
                &monitors,
                snapshot.truncated(),
                Some(&status),
            )?
        } else {
            let text = if self.capture.control_keys.must_rearm() {
                "modifier released / f1 rearm / enter closes".into()
            } else if session.shift_armed {
                "shift click / hold left shift + enter / esc".into()
            } else if spatial_board
                && show_focus_action
                && session.action == Action::Click(Button::Left)
                && !session.click_follow
                && complete_layout
            {
                "left click / ctrl+enter / space shift".into()
            } else if search_position.is_some() {
                ranked_status(show_focus_action)?
            } else if session.click_follow {
                session
                    .action
                    .click_follow_banner(show_focus_action, snapshot.truncated())
            } else if spatial_board && show_focus_action && session.action == Action::Move {
                let partial = if snapshot.truncated() {
                    " / partial"
                } else {
                    ""
                };
                format!("move / enter / tab / f1 f2 click / f3 tutor{partial}")
            } else if spatial_board && layout_fallback {
                let partial = if snapshot.truncated() {
                    " / partial"
                } else {
                    ""
                };
                let arm = if show_focus_action && session.action == Action::Move {
                    " / f1 left f2 dbl"
                } else {
                    ""
                };
                format!("{} / {spatial_help}{arm}{partial}", session.action.label())
            } else {
                session.action.banner(
                    session.submitted_query.is_some(),
                    show_focus_action,
                    snapshot.truncated(),
                )
            };
            semantic_frame_with_status(
                self.controller.visible(),
                &monitors,
                snapshot.truncated(),
                Some(&text),
            )?
        };
        let wanted_focus = match backward_edge {
            Some(backward) => frame.step_ranked(&session.ranked_matches, backward),
            None => session
                .focused_match
                .or_else(|| scroll_offer.filter(|&id| frame.directly_visible(id))),
        };
        if scroll_offer.is_some() && wanted_focus.is_none() {
            // An overflowed region cannot inherit focus. Paint the same
            // new snapshot unarmed, with no Enter hint.
            let status = scroll_banner(false);
            frame = semantic_frame_with_status(
                self.controller.visible(),
                &monitors,
                snapshot.truncated(),
                Some(&status),
            )?;
        }
        if backward_edge.is_some() && wanted_focus.is_none() {
            // No focus means the crowd cannot advertise Enter. Its existing
            // paging/navigation keys still let the user reach another page.
            page_position.ok_or("Search edge requested outside ranked pages")?;
            frame = semantic_frame_with_status(
                self.controller.visible(),
                &monitors,
                snapshot.truncated(),
                Some(&ranked_status(false)?),
            )?;
        }
        if session.scroll_mode && session.scroll.jump_panel {
            frame.number_scroll_stops();
        }
        if let Some(focused) = wanted_focus
            && ((!session.scroll_mode
                && !spatial_board
                && !session.ranked_matches.contains(&focused))
                || !frame.focus(focused))
        {
            return Err("Focused semantic result is no longer directly visible".into());
        }
        let ranked_targets = !session.scroll_mode
            && session.submitted_query.is_some()
            && frame.step_ranked(&session.ranked_matches, false).is_some();
        let search_results = !session.scroll_mode
            && session.submitted_query.is_some()
            && (page_position.is_some() || ranked_targets);
        let scroll_targets = session.scroll_mode && frame.step_spatial(false).is_some();
        let spatial_targets = spatial_board && frame.step_spatial(false).is_some();
        let result_focused = frame.focused_target().is_some()
            && (!session.scroll_mode || session.scroll.direction.is_some());
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some() {
            crate::gui_error::log_event(&format!(
                "semantic presentation stage: badge_layout_us={} frame_cells={} overflow={}",
                layout_started.elapsed().as_micros(),
                frame.frame().cells.len(),
                frame.overflow().len(),
            ));
        }
        // Until the new focus has actually painted, an action belongs to no
        // current results frame. Keep the hook's one-event boundary intact.
        self.capture.ready = false;
        self.show(&frame)?;
        if !self.capture.active || self.capture.cancelled {
            return Err("Semantic presentation interrupted".into());
        }
        let session = self.session.as_mut().ok_or("No semantic session")?;
        if backward_edge.is_some() || wanted_focus.is_some() {
            self.watch.still_current(&session.local)?;
        }
        session.focused_match = wanted_focus;
        session.presentation = Some(frame);
        self.capture.search_results = search_results;
        self.capture.search_paged = page_position.is_some();
        self.capture.search_density = search_density;
        self.capture.scroll_targets = scroll_targets;
        self.capture.scroll_jump_panel = scroll_targets && session.scroll.jump_panel;
        self.capture.choose_scroll_direction = scroll_targets && session.scroll.direction.is_none();
        self.capture.scroll_keys.clear();
        self.capture.spatial_targets = spatial_targets;
        self.capture.ordinary_targets = spatial_targets && !session.saved_board;
        self.capture.follow_targets = self.capture.ordinary_targets || ranked_targets;
        self.capture.tutor_ready = self.capture.ordinary_targets
            && result_focused
            && !self.capture.control_keys.must_rearm();
        self.capture.result_focused = result_focused;
        self.capture.shift_click_offer = result_focused
            && complete_layout
            && self.capture.ordinary_targets
            && !session.click_follow
            && session.action == Action::Click(Button::Left);
        self.capture.shift_click_ready = self.capture.shift_click_offer && session.shift_armed;
        self.capture.control_click_ready = result_focused
            && !session.saved_board
            && !session.scroll_mode
            && !session.click_follow
            && !session.shift_armed
            && session.action == Action::Click(Button::Left);
        self.capture.ready = true;
        #[cfg(feature = "test-fixture-target")]
        if self.fixture_input.is_some() {
            crate::gui_error::log_event("semantic fixture: labels presented");
        }
        Ok(())
    }

    fn handle_key(&mut self, intent: Intent, clock: Instant) -> Result<(), String> {
        let session = self.session.as_mut().ok_or("No semantic session")?;
        let scope = session.scope.ok_or("Semantic labels are not ready")?;
        self.watch.still_current(&session.local)?;
        let now = millis(clock);
        if self.capture.tutor_open && intent != Intent::ToggleLabelTutor {
            return Err("Read-only Tutor cannot dispatch a semantic action".into());
        }
        if intent == Intent::ToggleShiftClick {
            if !self.capture.ready
                || !self.capture.shift_click_offer
                || session.saved_board
                || session.scroll_mode
                || session.query.is_some()
                || session.submitted_query.is_some()
                || session.click_follow
                || session.action != Action::Click(Button::Left)
                || session.focused_match.is_none()
                || session
                    .presentation
                    .as_ref()
                    .and_then(SemanticFrame::focused_target)
                    != session.focused_match
                || !self.controller.touch(scope, now)
            {
                return Err("Shift-click requires a freshly armed ordinary primary target".into());
            }
            session.shift_armed = !session.shift_armed;
            self.redraw()?;
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event("semantic fixture: Shift-click mode changed");
            }
            return Ok(());
        }
        if session.shift_armed
            && !matches!(
                intent,
                Intent::ShiftClick | Intent::ControlReleasedBeforeConfirmation
            )
        {
            session.shift_armed = false;
            session.action = Action::Move;
            if matches!(
                intent,
                Intent::ActivateResult | Intent::Letter(_) | Intent::ControlClick
            ) {
                return Err("Shift-click cannot fall back to unmodified input".into());
            }
        }
        if intent == Intent::ToggleLabelTutor {
            if session.saved_board
                || session.scroll_mode
                || session.query.is_some()
                || session.submitted_query.is_some()
                || session.verify_until.is_some()
                || self.controller.selection().is_some()
                || !self.controller.touch(scope, now)
            {
                return Err("Tutor requires the current ordinary label board".into());
            }
            if self.capture.tutor_open {
                let ids: Vec<_> = self
                    .controller
                    .snapshot()
                    .ok_or("Ordinary label snapshot is missing")?
                    .candidates()
                    .iter()
                    .map(|candidate| candidate.target.id)
                    .collect();
                if !self.controller.filter(&ids, scope, now) {
                    return Err("Tutor cannot restore a stale label board".into());
                }
                self.capture.tutor_open = false;
                self.redraw()?;
                let session = self
                    .session
                    .as_ref()
                    .ok_or("Ordinary label session is missing")?;
                self.watch.still_current(&session.local)?;
                if Instant::now() >= session.expires {
                    return Err("Ordinary labels expired while leaving Tutor".into());
                }
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event(
                        "semantic fixture: Tutor returned to unarmed labels",
                    );
                }
                return Ok(());
            }
            let frame = session
                .presentation
                .as_ref()
                .ok_or("Tutor has no acknowledged frame")?;
            let target_id = session
                .focused_match
                .filter(|id| frame.focused_target() == Some(*id) && frame.directly_visible(*id))
                .ok_or("Tutor needs a visibly highlighted ordinary label")?;
            let candidate = self
                .controller
                .snapshot()
                .and_then(|snapshot| {
                    snapshot
                        .candidates()
                        .iter()
                        .find(|c| c.target.id == target_id)
                })
                .copied()
                .ok_or("Tutor target is stale")?;
            let frame = label_tutor_frame(&session.local.monitor_rects(), candidate)?;
            // Remove all action authority before this help panel is shown.
            session.presentation = None;
            session.focused_match = None;
            session.selected_action = None;
            session.action = Action::Move;
            session.click_follow = false;
            self.capture.ready = false;
            self.capture.clear_results();
            self.capture.tutor_open = true;
            self.show(&frame)?;
            let session = self.session.as_ref().ok_or("Tutor session missing")?;
            self.watch.still_current(&session.local)?;
            if !self.capture.active || self.capture.cancelled || Instant::now() >= session.expires {
                return Err("Tutor presentation interrupted".into());
            }
            self.capture.ready = true;
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event("semantic fixture: read-only Tutor presented");
            }
            return Ok(());
        }
        if session.saved_board
            && !(matches!(intent, Intent::Letter(_) | Intent::Backspace)
                || self.capture.spatial_targets
                    && matches!(
                        intent,
                        Intent::NavigateResults { .. } | Intent::ActivateResult
                    ))
        {
            return Err("Saved labels move only; reopen standard hints for actions".into());
        }
        // Double-click belongs to the already highlighted target and a
        // separate Enter. Typing a label, editing, or moving focus never
        // carries the armed action to another target.
        if session.action == Action::DoubleClick
            && !matches!(intent, Intent::ActivateResult | Intent::ToggleDoubleOnFocus)
        {
            session.action = Action::Move;
            if matches!(
                intent,
                Intent::Letter(_) | Intent::Backspace | Intent::ToggleClickFollow
            ) {
                return self.redraw();
            }
        }
        if intent == Intent::ControlReleasedBeforeConfirmation {
            if session.action != Action::Click(Button::Left)
                || !self.capture.control_keys.must_rearm()
                || !self.controller.touch(scope, now)
            {
                return Err(
                    "Released Control-click no longer belongs to the painted target".into(),
                );
            }
            let shift = session.shift_armed;
            session.shift_armed = false;
            session.action = Action::Move;
            session.click_follow = false;
            self.redraw()?;
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event(if shift {
                    "semantic fixture: released Shift before confirmation; primary disarmed"
                } else {
                    "semantic fixture: released Ctrl before confirmation; primary disarmed"
                });
            }
            #[cfg(not(feature = "test-fixture-target"))]
            let _ = shift;
            return Ok(());
        }
        if intent == Intent::ToggleClickFollow {
            if session.saved_board
                || session.scroll_mode
                || session.query.is_some()
                || !self.capture.ready
                || !self.capture.follow_targets
                || !session.presentation.as_ref().is_some_and(|frame| {
                    if session.submitted_query.is_some() {
                        frame.step_ranked(&session.ranked_matches, false).is_some()
                    } else {
                        frame.step_spatial(false).is_some()
                    }
                })
                || !self.controller.touch(scope, now)
            {
                return Err("Follow needs visible ordinary hints or ranked results".into());
            }
            session.click_follow =
                !session.click_follow && session.click_followups < MAX_CLICK_FOLLOWUPS;
            return self.redraw();
        }
        if intent == Intent::OpenSavedLabels {
            session.click_follow = false;
            if session.query.is_some() || session.scroll_mode || !self.controller.touch(scope, now)
            {
                return Err("Saved labels unavailable for this window".into());
            }
            let until = Instant::now() + IPC_BUDGET;
            session.saved_until = Some(until);
            session.presentation = None;
            session.action = Action::Move;
            session.selected_action = None;
            session.submitted_query = None;
            session.ranked_matches.clear();
            session.search_page = SearchPage::default();
            session.focused_match = None;
            self.capture.clear_results();
            self.capture.ready = false;
            session
                .commands
                .try_send(Command::SavedLabels {
                    generation: session.request.generation(),
                    until,
                })
                .map_err(|_| "Saved labels unavailable for this window")?;
            let frame = status_frame(&session.local.monitor_rects(), SemanticStatus::Scanning)?;
            self.show(&frame)?;
            return Ok(());
        }
        if intent == Intent::StartScroll {
            session.click_follow = false;
            if session.query.is_some() {
                return Err("Finish search before scrolling".into());
            }
            let request = self
                .controller
                .begin(session.local.controller_scope(self.epoch), now, 500, 10_000)
                .map_err(|_| "Cannot begin scroll generation")?;
            session.request = request;
            session.scope = None;
            session.presentation = None;
            session.action = Action::Move;
            session.selected_action = None;
            session.scroll_mode = true;
            session.submitted_query = None;
            session.ranked_matches.clear();
            session.search_page = SearchPage::default();
            session.focused_match = None;
            self.capture.clear_results();
            session.scroll.clear_choice();
            self.capture.scroll_mode = true;
            self.capture.ready = false;
            let until = Instant::now() + IPC_BUDGET;
            session.discovery_until = until;
            session
                .commands
                .try_send(Command::DiscoverScroll {
                    generation: request.generation(),
                    previous: None,
                    until,
                })
                .map_err(|_| "Semantic scroll discovery unavailable".to_string())?;
            let frame = status_frame(&session.local.monitor_rects(), SemanticStatus::Scanning)?;
            self.show(&frame)?;
            return Ok(());
        }
        if matches!(
            intent,
            Intent::ToggleScrollJumpPanel | Intent::JumpScrollContainer(_)
        ) {
            if !session.scroll_mode
                || !self.capture.scroll_targets
                || !self.controller.touch(scope, now)
            {
                return Err("No live scroll regions to number".into());
            }
            match intent {
                Intent::ToggleScrollJumpPanel => {
                    session.scroll.jump_panel = !session.scroll.jump_panel
                }
                Intent::JumpScrollContainer(digit) if session.scroll.jump_panel => {
                    let frame = session
                        .presentation
                        .as_ref()
                        .ok_or("Numbered regions not presented")?;
                    if !self.capture.scroll_jump_panel
                        || frame.focused_target() != session.focused_match
                    {
                        return Err("Numbered scroll presentation changed".into());
                    }
                    session.focused_match = frame.scroll_stop_for_digit(digit);
                    // A missing number must clear old focus; Enter cannot
                    // execute the previously highlighted region by accident.
                    if session.focused_match.is_some() {
                        session.scroll.jump_panel = false;
                    }
                }
                _ => return Err("Scroll jump outside a numbered frame".into()),
            }
            self.redraw()?;
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event(match intent {
                    Intent::ToggleScrollJumpPanel => {
                        "semantic fixture: scroll number panel toggled"
                    }
                    _ => "semantic fixture: scroll numbered focus repainted",
                });
            }
            return Ok(());
        }
        if intent == Intent::ChooseScrollDirection {
            if !session.scroll_mode
                || session.focused_match.is_none()
                || session.scroll.direction.is_none()
                || !self.controller.touch(scope, now)
            {
                return Err("No focused directed scroll region".into());
            }
            session.scroll.clear_choice();
            return self.redraw();
        }
        if let Intent::ScrollDirection(direction) = intent {
            if !session.scroll_mode {
                return Err("Scroll direction outside scroll mode".into());
            }
            if !self.controller.touch(scope, now) {
                return Err("Scroll generation expired".into());
            }
            session.scroll.choose(direction);
            return self.redraw();
        }
        if (session.scroll_mode || self.capture.spatial_targets)
            && let Intent::NavigateResults { backward } = intent
        {
            let frame = session
                .presentation
                .as_ref()
                .ok_or("Spatial badges not presented")?;
            if !(self.capture.scroll_targets || self.capture.spatial_targets)
                || !self.controller.touch(scope, now)
                || frame.focused_target() != session.focused_match
            {
                return Err("Spatial badges unavailable".into());
            }
            session.focused_match = Some(
                frame
                    .step_spatial(backward)
                    .ok_or("No directly visible spatial badge")?,
            );
            return self.redraw();
        }
        if session.scroll_mode
            && matches!(
                intent,
                Intent::StartSearch | Intent::ToggleClick(_) | Intent::ToggleFocus
            )
        {
            return Err("Scroll mode cannot search, focus or click".into());
        }
        if session.scroll_mode
            && session.scroll.direction.is_none()
            && matches!(intent, Intent::Letter(_))
        {
            return Err("Choose scroll direction before selecting a region".into());
        }
        if intent == Intent::ReturnToLabels {
            if session.scroll_mode
                || session.saved_board
                || session.query.is_none()
                || session.search_until.is_some()
                || session.verify_until.is_some()
                || !self.capture.query_mode
            {
                return Err("A settled search editor is required to return to labels".into());
            }
            self.controller
                .restore_ordinary_labels(scope, now)
                .map_err(|_| "The original label board is no longer current")?;
            // No command to the UIA name provider and no implicit focus or
            // selection. Discard query text, undo, composition and offers.
            session.query = None;
            session.unicode_entry = None;
            session.submitted_query = None;
            session.offered_swap = None;
            session.ranked_matches.clear();
            session.search_page = SearchPage::default();
            session.focused_match = None;
            session.action = Action::Move;
            session.selected_action = None;
            session.click_follow = false;
            session.presentation = None;
            self.capture.query_mode = false;
            self.capture.ready = false;
            self.capture.clear_results();
            self.redraw()?;
            let session = self
                .session
                .as_ref()
                .ok_or("Missing ordinary label session")?;
            self.watch.still_current(&session.local)?;
            if Instant::now() >= session.expires {
                return Err("Ordinary label session expired during mode switch".into());
            }
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event("semantic fixture: returned to ordinary labels");
            }
            return Ok(());
        }
        if intent == Intent::StartSearch {
            session.click_follow = false;
            if !self.controller.touch(scope, now) {
                return Err("Search generation expired".into());
            }
            session.action = Action::Move;
            session.selected_action = None;
            session.ranked_matches.clear();
            session.search_page = SearchPage::default();
            session.focused_match = None;
            self.capture.clear_results();
            session.presentation = None;
            // F7 opens the most recent query from results. In the editor,
            // F7 clears it without requiring repeated backspace presses.
            let query = if session.query.is_some() {
                QueryDraft::default()
            } else {
                session.submitted_query.take().unwrap_or_default()
            };
            let frame =
                search_edit_frame(&session.local.monitor_rects(), &query, SearchPanel::Edit)?;
            session.query = Some(query);
            session.offered_swap = None;
            session.unicode_entry = None;
            self.capture.ready = false;
            self.show(&frame)?;
            let session = self.session.as_ref().ok_or("No semantic session")?;
            self.watch.still_current(&session.local)?;
            if !self.capture.active || self.capture.cancelled || Instant::now() >= session.expires {
                return Err("Semantic search editor presentation interrupted".into());
            }
            self.capture.query_mode = true;
            self.capture.ready = true;
            #[cfg(feature = "test-fixture-target")]
            if self.fixture_input.is_some() {
                crate::gui_error::log_event("semantic fixture: search editor opened");
            }
            return Ok(());
        }
        if let Some(query) = session.query.as_mut() {
            if !self.controller.touch(scope, now) {
                return Err("Search generation expired".into());
            }
            // Any deliberate key consumes the offer. A queued edit or a
            // different editor cannot reuse an already-painted suggestion.
            let offer = session.offered_swap.take();
            self.capture.query_swap_shown = false;
            if intent == Intent::UnicodeEntry || session.unicode_entry.is_some() {
                match intent {
                    Intent::UnicodeEntry => {
                        // F3 a second time discards only the code-point
                        // entry, never the pending search query.
                        if session.unicode_entry.take().is_none() {
                            session.unicode_entry = Some(UnicodeEntry::default());
                        }
                    }
                    // The hex editor is not the name editor: F2 clears
                    // only hex input and can never change the query or submit.
                    Intent::EraseWord => session.unicode_entry = Some(UnicodeEntry::default()),
                    Intent::QueryKey(vk) => session
                        .unicode_entry
                        .as_mut()
                        .ok_or("Unicode editor unavailable")?
                        .push(hex_virtual_key(vk)),
                    Intent::Backspace => session
                        .unicode_entry
                        .as_mut()
                        .ok_or("Unicode editor unavailable")?
                        .backspace(),
                    Intent::SubmitSearch => {
                        if session
                            .unicode_entry
                            .as_mut()
                            .ok_or("Unicode editor unavailable")?
                            .insert_at_caret(query)
                        {
                            session.unicode_entry = None;
                        }
                    }
                    Intent::EditQuery(_) => {} // The hex composer edits digits at its end only.
                    _ => return Err("Unexpected Unicode editor intent".into()),
                }
                let frame = if let Some(entry) = session.unicode_entry.as_ref() {
                    unicode_entry_frame(&session.local.monitor_rects(), entry)?
                } else {
                    search_edit_frame(&session.local.monitor_rects(), query, SearchPanel::Edit)?
                };
                self.show(&frame)?;
                return Ok(());
            }
            let mut panel = SearchPanel::Edit;
            match intent {
                Intent::QueryKey(vk) => {
                    if let Some(ch) = session.local.search_character(vk)? {
                        query.insert(ch);
                    } else {
                        panel = SearchPanel::UnsupportedKey;
                    }
                }
                Intent::EditQuery(edit) => query.edit(edit),
                Intent::ApplySwapOffer => {
                    let at = offer.ok_or("No currently visible swap to apply")?;
                    if !query.apply_swap(at) {
                        return Err("Semantic swap offer no longer matches the draft".into());
                    }
                }
                Intent::EraseWord => query.erase_word(),
                Intent::Backspace => query.backspace(),
                Intent::SubmitSearch if !query.as_str().trim().is_empty() => {
                    let draft = session.query.take().ok_or("Search unavailable")?;
                    let query = draft.as_str().to_owned();
                    session.submitted_query = Some(draft);
                    self.capture.query_mode = false;
                    self.capture.ready = false;
                    session.presentation = None;
                    let frame =
                        search_frame(&session.local.monitor_rects(), "", SearchPanel::Pending)?;
                    let until = Instant::now() + IPC_BUDGET;
                    session.search_until = Some(until);
                    session
                        .commands
                        .try_send(Command::Search {
                            generation: session.request.generation(),
                            query,
                            until,
                        })
                        .map_err(|_| "Semantic search unavailable".to_string())?;
                    self.show(&frame)?;
                    return Ok(());
                }
                Intent::SubmitSearch => {
                    // No provider request: restore only labels from the
                    // exact current, previously validated discovery snapshot.
                    let ids: Vec<_> = self
                        .controller
                        .snapshot()
                        .ok_or("Semantic snapshot missing")?
                        .candidates()
                        .iter()
                        .map(|c| c.target.id)
                        .collect();
                    if !self.controller.filter(&ids, scope, now) {
                        return Err("Semantic search scope changed".into());
                    }
                    session.query = None;
                    session.submitted_query = None;
                    self.capture.query_mode = false;
                    return self.redraw();
                }
                _ => return Err("Unexpected semantic search intent".into()),
            }
            let frame = search_edit_frame(&session.local.monitor_rects(), query, panel)?;
            self.show(&frame)?;
            return Ok(());
        }
        let outcome = match intent {
            Intent::ChangeSearchPage(_)
            | Intent::NavigateResults { .. }
            | Intent::ToggleSearchDensity => {
                let frame = session
                    .presentation
                    .as_ref()
                    .ok_or("Results not presented")?;
                let (next, edge_focus) = match intent {
                    Intent::ToggleSearchDensity => {
                        if !self.capture.search_density
                            || session.submitted_query.is_none()
                            || session.scroll_mode
                            || session.saved_board
                            || frame.focused_target() != session.focused_match
                        {
                            return Err("Search density unavailable".into());
                        }
                        let next = session
                            .search_page
                            .toggle_density(&session.ranked_matches, frame.focused_target())
                            .ok_or("Search density anchor unavailable")?;
                        (next, None)
                    }
                    Intent::ChangeSearchPage(turn) => {
                        if !self.capture.search_paged {
                            return Err("Search pages unavailable".into());
                        }
                        let next = session
                            .search_page
                            .turn(session.ranked_matches.len(), turn)
                            .ok_or("Search page missing")?;
                        (next, None)
                    }
                    Intent::NavigateResults { backward } => {
                        if !self.capture.search_results
                            || !self.controller.touch(scope, now)
                            || frame.focused_target() != session.focused_match
                        {
                            return Err("Search results unavailable".into());
                        }
                        let step = session
                            .search_page
                            .navigate(
                                &session.ranked_matches,
                                frame.focused_target(),
                                backward,
                                |id| frame.directly_visible(id),
                            )
                            .ok_or("No directly visible search results")?;
                        match step {
                            SearchStep::Focus(id) => {
                                session.focused_match = Some(id);
                                return self.redraw();
                            }
                            SearchStep::Page(next) => (next, Some(backward)),
                        }
                    }
                    _ => unreachable!(),
                };
                if next == session.search_page {
                    return Ok(());
                }
                let ids = next
                    .visible(&session.ranked_matches)
                    .ok_or("Invalid search page")?;
                if !self.controller.filter(ids, scope, now) {
                    return Err("Semantic search scope changed".into());
                }
                session.search_page = next;
                // A different page or density starts move-only with no old
                // prefix, highlight, click authorization, or Follow choice.
                session.click_follow = false;
                session.action = Action::Move;
                session.selected_action = None;
                session.focused_match = None;
                self.capture.clear_results();
                return self.redraw_with_focus(edge_focus, None);
            }
            Intent::ActivateResult
            | Intent::ControlClick
            | Intent::ShiftClick
            | Intent::AltClick => {
                if let Some(modifier) = match intent {
                    Intent::ControlClick => Some(NativeClickModifier::Control),
                    Intent::ShiftClick => Some(NativeClickModifier::Shift),
                    Intent::AltClick => Some(NativeClickModifier::Alt),
                    _ => None,
                } {
                    let shift = modifier == NativeClickModifier::Shift;
                    if session.action != Action::Click(Button::Left)
                        || session.saved_board
                        || session.scroll_mode
                        || session.click_follow
                        || session.shift_armed != shift
                        || self.capture.tracked_shift != shift
                        || self.capture.tracked_alt != (modifier == NativeClickModifier::Alt)
                        || (shift && session.submitted_query.is_some())
                        || self.capture.control_keys.held().is_none()
                        || !modifier.is_only_left_held()
                    {
                        return Err(
                            "Modified click requires the same scoped physical modifier".into()
                        );
                    }
                    session.modified_primary = Some(modifier);
                }
                let focused = session
                    .presentation
                    .as_ref()
                    .and_then(SemanticFrame::focused_target)
                    .filter(|id| {
                        session.focused_match == Some(*id)
                            && if session.scroll_mode {
                                self.capture.scroll_targets
                                    && self.capture.result_focused
                                    && session.scroll.direction.is_some()
                            } else if self.capture.spatial_targets {
                                session.submitted_query.is_none() && self.capture.result_focused
                            } else {
                                self.capture.search_results
                                    && self.capture.result_focused
                                    && session.ranked_matches.contains(id)
                            }
                    })
                    .ok_or("Semantic result not visibly focused")?;
                self.controller.select_focused(focused, scope, now)
            }
            Intent::Letter(key) => {
                if !session.local.has_label_keys() {
                    return Err("Native letter-to-label mapping unavailable".into());
                }
                session.focused_match = None;
                self.controller.press(key, scope, now)
            }
            Intent::Backspace => {
                session.focused_match = None;
                self.controller.backspace(scope, now)
            }
            Intent::Activate
            | Intent::ActivateSearch
            | Intent::ControlReleasedBeforeConfirmation => {
                return Err("Unexpected semantic activation".into());
            }
            Intent::ToggleFocus => {
                session.action = session.action.toggle_focus();
                return self.redraw();
            }
            Intent::ToggleClick(button) => {
                session.action = session.action.toggle(button);
                return self.redraw();
            }
            Intent::TogglePrimaryOnFocus | Intent::ToggleDoubleOnFocus => {
                let Some(focused) = session.focused_match else {
                    return Err("Primary mode needs a currently focused result".into());
                };
                if !self.capture.result_focused
                    || !(self.capture.ordinary_targets || self.capture.search_results)
                    || session.scroll_mode
                    || session.saved_board
                    || !session.presentation.as_ref().is_some_and(|frame| {
                        frame.focused_target() == Some(focused) && frame.directly_visible(focused)
                    })
                    || !self.controller.touch(scope, now)
                {
                    return Err("Primary mode focus is no longer presented".into());
                }
                // Keep the exact visibly focused badge on the same page.
                // No token is created; only a separate Enter can select it.
                let double = intent == Intent::ToggleDoubleOnFocus;
                session.action = if double {
                    session.click_follow = false;
                    session.action.toggle_double()
                } else {
                    session.action.toggle(Button::Left)
                };
                self.redraw()?;
                if self.session.as_ref().and_then(|s| s.focused_match) != Some(focused)
                    || !self.capture.result_focused
                {
                    return Err("Primary mode focus changed while repainting".into());
                }
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event(if double {
                        "semantic fixture: double mode repainted same focus"
                    } else {
                        "semantic fixture: primary mode repainted same focus"
                    });
                }
                return Ok(());
            }
            Intent::StartSearch
            | Intent::ToggleLabelTutor
            | Intent::ToggleShiftClick
            | Intent::ReturnToLabels
            | Intent::OpenSavedLabels
            | Intent::QueryKey(_)
            | Intent::EditQuery(_)
            | Intent::ApplySwapOffer
            | Intent::UnicodeEntry
            | Intent::SubmitSearch
            | Intent::EraseWord
            | Intent::StartScroll
            | Intent::ChooseScrollDirection
            | Intent::ScrollDirection(_)
            | Intent::ToggleScrollJumpPanel
            | Intent::JumpScrollContainer(_)
            | Intent::ToggleClickFollow => {
                return Err("Unexpected semantic query intent".into());
            }
        };
        match outcome {
            Outcome::Pending | Outcome::NoMatch => self.redraw(),
            Outcome::Selected { target, .. } => {
                if !session
                    .presentation
                    .as_ref()
                    .is_some_and(|p| p.directly_visible(target.id))
                    || !self.capture.queue.is_empty()
                {
                    return Err(
                        "Semantic label not independently visible; narrow or use grid".into(),
                    );
                }
                let token = self
                    .controller
                    .selection()
                    .ok_or("Selection token missing")?;
                self.capture.ready = false;
                // Synchronous native presentation acknowledgment precedes
                // the verification request. A failed hide never dispatches.
                #[cfg(feature = "test-fixture-target")]
                if session.fixture_fault == Some(FixtureFault::HideFailure) {
                    return Err("semantic fault: simulated selection hide failure".into());
                }
                self.hide()?;
                let session = self.session.as_mut().ok_or("No semantic session")?;
                session.presentation = None;
                let until = Instant::now() + IPC_BUDGET;
                session.verify_until = Some(until);
                if session.scroll_mode {
                    session
                        .commands
                        .try_send(Command::Scroll {
                            token,
                            direction: session
                                .scroll
                                .direction
                                .ok_or("Scroll direction missing")?,
                            until,
                        })
                        .map_err(|_| "Semantic scroll unavailable")?;
                } else {
                    session.selected_action = Some(session.action);
                    if token.candidate.point_origin == PointOrigin::NeedsProviderPoint {
                        session.resolving_point = true;
                        session
                            .commands
                            .try_send(Command::ResolvePoint { token, until })
                            .map_err(|_| "Native point resolution unavailable")?;
                    } else {
                        self.verify_selected_point(token)?;
                    }
                }
                #[cfg(feature = "test-fixture-target")]
                if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.fixture_fault == Some(FixtureFault::HoldVerification))
                {
                    crate::gui_error::log_event(
                        "semantic fault: verification dispatched; reply held",
                    );
                }
                Ok(())
            }
            Outcome::Closed => Err("Semantic selection expired".into()),
        }
    }

    fn verify_selected_point(&mut self, token: SelectionToken) -> Result<(), String> {
        let session = self.session.as_mut().ok_or("No semantic session")?;
        let until = session.verify_until.ok_or("Selection deadline missing")?;
        if token.candidate.point_origin != PointOrigin::ProviderPoint
            || session.resolving_point
            || session.selected_action != Some(session.action)
            || Instant::now() >= until
            || !self.capture.active
            || self.capture.cancelled
            || !self.capture.queue.is_empty()
        {
            return Err("Semantic point verification interrupted".into());
        }
        let verify = Verify {
            token,
            until,
            source: session.selection_source(),
        };
        let command = match session.action {
            Action::Click(_) | Action::DoubleClick => {
                if (session.action == Action::DoubleClick || session.modified_primary.is_some())
                    && (token.candidate.is_password
                        || matches!(
                            token.candidate.role,
                            SemanticRole::Edit | SemanticRole::Document
                        ))
                {
                    return Err("Compound click unavailable on text or protected targets".into());
                }
                Command::PrepareClick(verify)
            }
            Action::Move => Command::Verify {
                request: verify,
                keep_for_follow: false,
            },
            Action::Focus => {
                // Daemon independently verifies the exact native hit before
                // dispatching a focus command against the resolved point.
                let hit = self.watch.checked_focus_hit(&session.local, token)?;
                if Instant::now() >= until
                    || !self.capture.active
                    || self.capture.cancelled
                    || !self.capture.queue.is_empty()
                {
                    return Err("Semantic focus interrupted before dispatch".into());
                }
                session.focus_native_hit = Some(hit);
                Command::Focus(verify)
            }
        };
        session
            .commands
            .try_send(command)
            .map_err(|_| "Semantic verification unavailable".to_string())
    }

    fn handle_reply(
        &mut self,
        reply: Reply,
        clock: Instant,
        out: &mut impl OutputBackend,
    ) -> Result<(), String> {
        if self.capture.tutor_open {
            return Err("Unexpected provider reply while read-only Tutor is open".into());
        }
        let session = self.session.as_mut().ok_or("No semantic session")?;
        if matches!(&reply, Reply::PointResolved(_)) != session.resolving_point {
            return Err("Unexpected point resolution phase".into());
        }
        if let Reply::SavedLabels(result) = reply {
            let until = session
                .saved_until
                .take()
                .ok_or("Unexpected saved label reply")?;
            if !self.capture.active
                || self.capture.cancelled
                || self.capture.ready
                || !self.capture.queue.is_empty()
                || session.presentation.is_some()
                || session.query.is_some()
                || session.verify_until.is_some()
                || session.scroll_mode
                || session.saved_board
                || Instant::now() >= until
                || Instant::now() >= session.expires
            {
                return Err("Expired saved label reply".into());
            }
            self.watch.still_current(&session.local)?;
            let scope = session.scope.ok_or("Semantic scope missing")?;
            let labels = result?;
            let labels: Vec<_> = labels
                .iter()
                .map(|(id, label)| (*id, label.as_str()))
                .collect();
            self.controller
                .open_saved_labels(scope, millis(clock), &labels)
                .map_err(|_| "Saved label reply does not match the live window")?;
            session.saved_board = true;
            return self.redraw();
        }
        if let Reply::Searched(result) = reply {
            let until = session
                .search_until
                .take()
                .ok_or("Unexpected search reply")?;
            if !self.capture.active
                || self.capture.cancelled
                || self.capture.ready
                || !self.capture.queue.is_empty()
                || session.presentation.is_some()
                || session.query.is_some()
                || session.unicode_entry.is_some()
                || session.verify_until.is_some()
                || Instant::now() >= until
                || Instant::now() >= session.expires
            {
                return Err("Semantic search reply expired".into());
            }
            self.watch.still_current(&session.local)?;
            let scope = session.scope.ok_or("Semantic scope missing")?;
            let answer = result?;
            // No reply can introduce a target outside the correlated
            // snapshot. A swap witness may only suggest editing the query.
            let snapshot = self
                .controller
                .snapshot()
                .ok_or("Semantic snapshot missing")?;
            let present: HashSet<_> = snapshot.candidates().iter().map(|c| c.target.id).collect();
            let (ids, offered): (Vec<u64>, Option<u8>) = match answer {
                SearchAnswer::Matches(ids) => (
                    ids.into_iter()
                        .filter(|id| present.contains(id))
                        .collect::<Vec<_>>(),
                    None,
                ),
                SearchAnswer::Swap { at, witness } => {
                    let query = session
                        .submitted_query
                        .as_ref()
                        .ok_or("Semantic query missing")?;
                    (
                        Vec::new(),
                        attest_swap(snapshot, query.as_str(), at, witness),
                    )
                }
            };
            session.search_page = SearchPage::default();
            let first = session
                .search_page
                .visible(&ids)
                .ok_or("Invalid first search page")?;
            if !self.controller.filter(first, scope, millis(clock)) {
                return Err("Semantic search scope changed".into());
            }
            if session.submitted_query.is_none() {
                return Err("Unexpected semantic search result".into());
            }
            session.ranked_matches = ids;
            session.focused_match = None;
            if session.ranked_matches.is_empty() {
                let query = session
                    .submitted_query
                    .take()
                    .ok_or("Semantic query missing")?;
                let frame = search_edit_frame(
                    &session.local.monitor_rects(),
                    &query,
                    offered.map_or(SearchPanel::NoMatches, SearchPanel::OfferSwap),
                )?;
                session.query = Some(query);
                session.offered_swap = offered;
                self.show(&frame)?;
                if offered.is_some() {
                    let session = self.session.as_ref().ok_or("No semantic session")?;
                    self.watch.still_current(&session.local)?;
                    if !self.capture.active || self.capture.cancelled || Instant::now() >= until {
                        return Err("Semantic swap offer expired while painting the editor".into());
                    }
                }
                self.capture.query_mode = true;
                self.capture.query_swap_shown = offered.is_some();
                self.capture.ready = true;
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event("semantic fixture: search retry presented");
                    if offered.is_some() {
                        crate::gui_error::log_event("semantic fixture: query swap offer presented");
                    }
                }
                return Ok(());
            }
            return self.redraw();
        }
        let phase = match &reply {
            Reply::Discovered(_) => ReplyPhase::Discovery,
            Reply::Verified(_)
            | Reply::PointResolved(_)
            | Reply::Scrolled(_)
            | Reply::ClickPrepared(_)
            | Reply::FirstDoubleVerified(_)
            | Reply::SecondDoubleVerified(_)
            | Reply::Focused(_) => ReplyPhase::Verification,
            Reply::Searched(_) | Reply::SavedLabels(_) => unreachable!(),
        };
        let boundary = ReplyBoundary {
            active: self.capture.active,
            cancelled: self.capture.cancelled,
            ready: self.capture.ready,
            queued: !self.capture.queue.is_empty(),
            scoped: session.scope.is_some(),
            presented: session.presentation.is_some(),
            verification_until: session.verify_until,
            discovery_until: session.discovery_until,
            session_until: session.expires,
        };
        if !boundary.permits(phase, Instant::now()) {
            return Err("Semantic reply arrived outside its presentation phase".into());
        }
        match reply {
            Reply::Discovered(result) => {
                #[cfg(feature = "test-fixture-target")]
                let trace = (self.fixture_input.is_some() && !session.scroll_mode)
                    .then(|| {
                        DiscoverTrace::open(
                            false,
                            session.request.generation(),
                            session.discovery_until.checked_sub(IPC_BUDGET)?,
                        )
                    })
                    .flatten();
                #[cfg(feature = "test-fixture-target")]
                if let Some(trace) = &trace {
                    trace.mark(
                        if result.is_ok() {
                            DiscoverPhase::Reply
                        } else {
                            DiscoverPhase::Rejected
                        },
                        &DiscoverCounts::default(),
                    );
                }
                let ScrollDiscovery { snapshot, resume } = result?;
                let scope = self.watch.correlate(
                    &session.local,
                    &snapshot,
                    self.epoch,
                    session.request.generation(),
                )?;
                let candidates: Vec<_> = snapshot
                    .candidates()
                    .iter()
                    .copied()
                    .filter(|c| {
                        if session.scroll_mode {
                            c.role == SemanticRole::Other
                                && c.point_origin == PointOrigin::InferredCenter
                        } else {
                            c.has_ordinary_layout()
                        }
                    })
                    .collect();
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event(&format!(
                        "semantic fixture: {} layout candidates, {} cached provider points, {} deferred points",
                        candidates.len(),
                        candidates
                            .iter()
                            .filter(|c| c.point_origin == PointOrigin::ProviderPoint)
                            .count(),
                        candidates
                            .iter()
                            .filter(|c| c.point_origin == PointOrigin::NeedsProviderPoint)
                            .count()
                    ));
                }
                if !boundary.permits(phase, Instant::now()) {
                    return Err("Semantic discovery expired before presentation".into());
                }
                if candidates.is_empty() {
                    let origin = session.local.activation_stamp();
                    self.stop();
                    return self.status(SemanticStatus::Empty, origin);
                }
                let partial =
                    snapshot.truncated() || candidates.len() != snapshot.candidates().len();
                let anchor = session.scroll.resume_anchor.take();
                let offer = if let Some(resume) = resume {
                    if !session.scroll_mode
                        || partial
                        || session.scroll.direction.is_none()
                        || session.scroll.blocked.is_some()
                        || !anchor.is_some_and(|anchor| anchor.accepts(&snapshot, resume))
                    {
                        return Err("Unexpected native scroll continuity".into());
                    }
                    Some(resume.target_id)
                } else {
                    None
                };
                let snapshot = DiscoverySnapshot::new(
                    snapshot.worker_epoch(),
                    snapshot.generation(),
                    snapshot.window(),
                    snapshot.coordinate_space(),
                    snapshot.monitors().to_vec(),
                    candidates,
                )
                .map_err(|_| "Invalid provider-point snapshot")?
                .with_truncated(partial);
                self.controller
                    .accept_correlated(
                        session.request,
                        session.local.controller_scope(self.epoch),
                        scope,
                        millis(clock),
                        snapshot,
                    )
                    .map_err(|_| "Semantic discovery expired or stale")?;
                session.scope = Some(scope);
                #[cfg(feature = "test-fixture-target")]
                let scroll_step = session.scroll_mode.then_some(session.scroll.applied);
                #[cfg(feature = "test-fixture-target")]
                let scroll_block = session
                    .scroll_mode
                    .then_some(session.scroll.blocked)
                    .flatten();
                if std::mem::take(&mut session.open_search_after_discovery) {
                    // The same name-free discovery and full scope correlation
                    // run before opening the editor. Only a later explicit
                    // query submit may request names from the worker.
                    if Instant::now() >= session.discovery_until {
                        return Err("Semantic discovery expired before direct search".into());
                    }
                    self.handle_key(Intent::StartSearch, clock)?;
                } else {
                    self.redraw_with_focus(None, offer)?;
                }
                #[cfg(feature = "test-fixture-target")]
                if let Some(trace) = &trace {
                    trace.mark(DiscoverPhase::Painted, &DiscoverCounts::default());
                }
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some()
                    && let Some(step) = scroll_step
                {
                    if let Some(blocked) = scroll_block {
                        crate::gui_error::log_event(&format!(
                            "semantic fixture: scroll blocked before dispatch: {}",
                            blocked.caption(),
                        ));
                    }
                    crate::gui_error::log_event(&format!(
                        "semantic fixture: new scroll labels presented step={step}"
                    ));
                }
                Ok(())
            }
            Reply::Searched(_) | Reply::SavedLabels(_) => unreachable!(),
            Reply::Scrolled(result) => {
                if !session.scroll_mode {
                    return Err("Unexpected native scroll receipt".into());
                }
                let observed = result?;
                let scope = session.scope.ok_or("Semantic scope missing")?;
                let requested = self
                    .controller
                    .selection()
                    .ok_or("Selection token missing")?;
                self.controller
                    .take_verified(requested, scope, millis(clock), Some(observed.token))
                    .ok_or("Native scroll receipt did not match")?;
                // Whether it scrolled or proved no action was possible,
                // never reuse the selected token or its painted focus.
                session.focused_match = None;
                self.capture.clear_results();
                session.scroll.record(observed.blocked);
                if observed.blocked.is_none() {
                    session.scroll.resume_anchor = Some(ScrollResumeAnchor::from_token(requested));
                }
                let now = Instant::now();
                let Some(until) =
                    scroll_followup_deadline(now, session.expires, session.scroll.attempts)
                else {
                    self.stop();
                    return Ok(());
                };
                self.watch.still_current(&session.local)?;
                let request = self
                    .controller
                    .begin(
                        session.local.controller_scope(self.epoch),
                        millis(clock),
                        500,
                        10_000,
                    )
                    .map_err(|_| "Cannot begin scroll generation")?;
                session.request = request;
                session.scope = None;
                session.verify_until = None;
                session.discovery_until = until;
                let frame = status_frame(&session.local.monitor_rects(), SemanticStatus::Scanning)?;
                self.show(&frame)?;
                let session = self.session.as_ref().ok_or("No semantic session")?;
                if !self.capture.active
                    || self.capture.cancelled
                    || !self.capture.queue.is_empty()
                    || Instant::now() >= until
                {
                    return Err("Scroll continuation interrupted".into());
                }
                session
                    .commands
                    .try_send(Command::DiscoverScroll {
                        generation: request.generation(),
                        previous: session.scroll.resume_anchor.map(|anchor| anchor.generation),
                        until,
                    })
                    .map_err(|_| "Semantic scroll discovery unavailable".to_string())?;
                Ok(())
            }
            Reply::Focused(result) => {
                if session.scroll_mode
                    || !session.action.accepts_focus_receipt(
                        session.selected_action.take(),
                        session.click_positioned,
                    )
                {
                    return Err("Unexpected native focus receipt".into());
                }
                let scope = session.scope.ok_or("Semantic scope missing")?;
                let requested = self
                    .controller
                    .selection()
                    .ok_or("Selection token missing")?;
                let native_hit = session
                    .focus_native_hit
                    .take()
                    .ok_or("Focus hit witness missing")?;
                let observed = match result {
                    Err(reason) if reason == super::hint_probe::FOCUS_TERMINAL_DELIVERED => {
                        self.watch
                            .still_current_after_terminal_focus(&session.local, native_hit)?;
                        // A separate terminal outcome, not take_verified:
                        // old scope remains invalid and can grant no output.
                        self.stop();
                        #[cfg(feature = "test-fixture-target")]
                        if self.fixture_input.is_some() {
                            crate::gui_error::log_event(
                                "semantic fixture: terminal native-child focus delivery observed",
                            );
                        }
                        return Ok(());
                    }
                    other => other?,
                };
                self.watch.still_current_after_focus(&session.local)?;
                self.controller
                    .take_verified(requested, scope, millis(clock), Some(observed))
                    .ok_or("Native focus receipt did not match")?;
                // No adapter output: UIA performed only the exact focus
                // above. Closing the modal owns no subsequent text.
                self.stop();
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event("semantic fixture: exact focus receipt accepted");
                }
                Ok(())
            }
            Reply::PointResolved(result) => {
                let original = self
                    .controller
                    .selection()
                    .ok_or("Point selection missing")?;
                let scope = session.scope.ok_or("Semantic scope missing")?;
                let resolved = result?;
                self.watch.still_current(&session.local)?;
                if !boundary.permits(phase, Instant::now())
                    || !self.controller.apply_provider_resolution(
                        original,
                        resolved,
                        scope,
                        millis(clock),
                    )
                {
                    return Err("Point resolution did not match live selection".into());
                }
                session.resolving_point = false;
                self.verify_selected_point(resolved)
            }
            Reply::ClickPrepared(result) => {
                if session.scroll_mode
                    || !session.action.requires_hover()
                    || session.selected_action != Some(session.action)
                    || session.click_positioned
                {
                    return Err("Unexpected click preparation".into());
                }
                let observed = result?;
                let token = self
                    .controller
                    .selection()
                    .ok_or("Selection token missing")?;
                if observed != token {
                    return Err("Click preparation did not match selection".into());
                }
                let until = session.verify_until.ok_or("Unexpected click preparation")?;
                let point = if session.action == Action::DoubleClick
                    || session.modified_primary.is_some()
                {
                    self.watch.checked_uncaptured_point(&session.local, token)?
                } else {
                    self.watch.checked_point(&session.local, token)?
                };
                if !boundary.permits(phase, Instant::now())
                    || !click_modifiers_current(session.modified_primary)
                {
                    return Err("Semantic click preparation interrupted".into());
                }
                out.move_abs_physical(point.0, point.1)?;
                self.watch.still_current(&session.local)?;
                if !boundary.permits(phase, Instant::now()) {
                    return Err("Semantic click preparation expired after the move".into());
                }
                session.click_positioned = true;
                // Same original deadline; a second UIA check after hover.
                let request = Verify {
                    token,
                    until,
                    source: session.selection_source(),
                };
                let command = if session.action == Action::DoubleClick {
                    Command::VerifyFirstDouble(request)
                } else {
                    Command::Verify {
                        request,
                        keep_for_follow: session.may_follow_click(token),
                    }
                };
                session
                    .commands
                    .try_send(command)
                    .map_err(|_| "Post-move click verification unavailable".to_string())?;
                Ok(())
            }
            Reply::FirstDoubleVerified(result) => {
                if session.scroll_mode
                    || session.saved_board
                    || session.double_second.is_some()
                    || session.action != Action::DoubleClick
                    || session
                        .action
                        .verified(session.selected_action, session.click_positioned)
                        != Ok(Action::DoubleClick)
                {
                    return Err("Unexpected first double-click receipt".into());
                }
                let observed = result?;
                let scope = session.scope.ok_or("Semantic scope missing")?;
                let until = session
                    .verify_until
                    .ok_or("Double-click deadline missing")?;
                let requested = self
                    .controller
                    .selection()
                    .ok_or("Double-click selection missing")?;
                let token = self
                    .controller
                    .take_verified(requested, scope, millis(clock), Some(observed))
                    .ok_or("First double-click verification did not match")?;
                let point = self.watch.checked_uncaptured_point(&session.local, token)?;
                use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
                let system_ms = unsafe { GetDoubleClickTime() };
                let swapped_buttons = swap_buttons();
                let first_started = Instant::now();
                let deadline = clickless_core::hints::action::double_click_deadline(
                    first_started,
                    until,
                    system_ms,
                )
                .ok_or("First double-click deadline expired")?;
                if !boundary.permits(phase, first_started) {
                    return Err("First double-click interrupted".into());
                }
                // Each tap uses the existing exact physical down/up path.
                // No held mouse state is carried between worker turns.
                out.click_verified_primary_until(point.0, point.1, swapped_buttons, deadline)?;
                session.double_second = Some(DoubleContinuation {
                    token,
                    deadline,
                    swapped_buttons,
                });
                session.verify_until = Some(deadline);
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event(
                        "semantic fixture: first double-click tap delivered",
                    );
                }
                let request = Verify {
                    token,
                    until: deadline,
                    source: session.selection_source(),
                };
                session
                    .commands
                    .try_send(Command::VerifySecondDouble(request))
                    .map_err(|_| "Second double-click verification unavailable".to_string())?;
                Ok(())
            }
            Reply::SecondDoubleVerified(result) => {
                let observed = result?;
                let continuation = session
                    .double_second
                    .ok_or("Second double-click was not armed")?;
                if session.action != Action::DoubleClick
                    || session.selected_action != Some(Action::DoubleClick)
                    || session.scroll_mode
                    || session.saved_board
                {
                    return Err("Unexpected second double-click receipt".into());
                }
                let point = self
                    .watch
                    .checked_uncaptured_point(&session.local, continuation.token)?;
                let now = Instant::now();
                if !boundary.permits(phase, now)
                    || !continuation.matches(observed, now, swap_buttons())
                {
                    return Err("Second double-click expired or target changed".into());
                }
                // Do not reposition, click elsewhere, or retry. The output
                // path requires the exact cursor and no held mouse/modifiers.
                out.click_verified_primary_until(
                    point.0,
                    point.1,
                    continuation.swapped_buttons,
                    continuation.deadline,
                )?;
                #[cfg(feature = "test-fixture-target")]
                if self.fixture_input.is_some() {
                    crate::gui_error::log_event(
                        "semantic fixture: second double-click tap delivered",
                    );
                }
                self.stop();
                Ok(())
            }
            Reply::Verified(result) => {
                if session.scroll_mode {
                    return Err("Unexpected move verification in scroll mode".into());
                }
                let observed = result?;
                let scope = session.scope.ok_or("Semantic scope missing")?;
                let until = session
                    .verify_until
                    .ok_or("Unexpected semantic verification")?;
                // The phase gate above requires successful hide and a live
                // verification deadline. Recheck time after the native oracle.
                let requested = self
                    .controller
                    .selection()
                    .ok_or("Selection token missing")?;
                let token = self
                    .controller
                    .take_verified(requested, scope, millis(clock), Some(observed))
                    .ok_or("Semantic verification did not match")?;
                let point = if session.modified_primary.is_some() {
                    self.watch.checked_uncaptured_point(&session.local, token)?
                } else {
                    self.watch.checked_point(&session.local, token)?
                };
                if Instant::now() >= until
                    || !boundary.permits(phase, Instant::now())
                    || !click_modifiers_current(session.modified_primary)
                {
                    return Err("Semantic point expired or interrupted before output".into());
                }
                // Only the button armed in the acknowledged frame can
                // dispatch, and only after the same post-hover verify.
                let action = session
                    .action
                    .verified(session.selected_action.take(), session.click_positioned)?;
                match action {
                    Action::Click(button) => {
                        // A failed or uncertain delivery must never start a new
                        // board. This call sends only the already verified click.
                        if let Some(modifier) = session.modified_primary {
                            if button != Button::Left
                                || self.capture.control_keys.held().is_none()
                                || self.capture.tracked_shift
                                    != (modifier == NativeClickModifier::Shift)
                                || self.capture.tracked_alt
                                    != (modifier == NativeClickModifier::Alt)
                            {
                                return Err("Modified click intent changed before delivery".into());
                            }
                            match modifier {
                                NativeClickModifier::Control => out.click_verified_control_until(
                                    point.0,
                                    point.1,
                                    swap_buttons(),
                                    until,
                                )?,
                                NativeClickModifier::Alt => out.click_verified_alt_until(
                                    point.0,
                                    point.1,
                                    swap_buttons(),
                                    until,
                                )?,
                                NativeClickModifier::Shift => out.click_verified_shift_until(
                                    point.0,
                                    point.1,
                                    swap_buttons(),
                                    until,
                                )?,
                            }
                            self.stop();
                            return Ok(());
                        }
                        out.click_verified_physical_button(point.0, point.1, button)?;
                        if session.may_follow_click(token) {
                            return self.continue_after_click(clock);
                        }
                    }
                    Action::Move => {
                        out.move_abs_physical(point.0, point.1)?;
                        self.watch.still_current(&session.local)?;
                        if !boundary.permits(phase, Instant::now()) {
                            return Err("Semantic move expired during native readback".into());
                        }
                    }
                    Action::Focus | Action::DoubleClick => {
                        return Err("Native focus or double-click needs its own receipt".into());
                    }
                }
                self.stop();
                Ok(())
            }
        }
    }

    fn continue_after_click(&mut self, clock: Instant) -> Result<(), String> {
        let session = self.session.as_mut().ok_or("No semantic session")?;
        let until = Instant::now() + IPC_BUDGET;
        if until > session.expires
            || session.click_followups >= MAX_CLICK_FOLLOWUPS
            || !self.capture.active
            || self.capture.cancelled
            || !self.capture.queue.is_empty()
            || self.watch.still_current(&session.local).is_err()
        {
            // The first click was delivered. Do not claim or recapture
            // any destination desktop, focus, layout, or window.
            self.stop();
            return Ok(());
        }
        let request = self
            .controller
            .begin(
                session.local.controller_scope(self.epoch),
                millis(clock),
                500,
                10_000,
            )
            .map_err(|_| "Cannot begin a fresh ordinary semantic generation")?;
        session.click_followups += 1;
        session.click_follow = session.click_followups < MAX_CLICK_FOLLOWUPS;
        // Follow starts a name-free ordinary generation, not a replay of
        // the previous query or selection. Drop query undo/redo and ranking
        // before the fresh discovery can be accepted or presented.
        session.query = None;
        session.unicode_entry = None;
        session.submitted_query = None;
        session.offered_swap = None;
        session.ranked_matches.clear();
        session.search_page = SearchPage::default();
        session.search_until = None;
        session.click_positioned = false;
        session.action = Action::Move;
        session.selected_action = None;
        session.request = request;
        session.scope = None;
        session.presentation = None;
        session.focused_match = None;
        session.verify_until = None;
        session.discovery_until = until;
        self.capture.ready = false;
        self.capture.clear_results();
        let frame = status_frame(&session.local.monitor_rects(), SemanticStatus::Scanning)?;
        self.show(&frame)?;
        let session = self.session.as_ref().ok_or("No semantic session")?;
        self.watch.still_current(&session.local)?;
        if !self.capture.active
            || self.capture.cancelled
            || !self.capture.queue.is_empty()
            || Instant::now() >= until
        {
            return Err("Next semantic board interrupted".into());
        }
        session
            .commands
            .try_send(Command::DiscoverOrdinary {
                generation: request.generation(),
                until,
            })
            .map_err(|_| "Next semantic board unavailable".to_string())
    }

    fn pump_inner(
        &mut self,
        clock: Instant,
        allowed: bool,
        out: &mut impl OutputBackend,
    ) -> Result<(), String> {
        self.reap();
        if !allowed {
            self.capture.cancel();
            if self.warm.is_some() || self.capture.cancelled || self.status_lease.is_some() {
                self.stop();
            }
            return Ok(());
        }
        // Cancellation wins over both worker warming and queued replies.
        if self.capture.cancelled {
            #[cfg(feature = "test-fixture-target")]
            if let Some(session) = self.session.as_ref() {
                let now = Instant::now();
                match session.fixture_fault {
                    Some(FixtureFault::HoldDiscovery)
                        if session.scope.is_none() && now < session.discovery_until =>
                    {
                        crate::gui_error::log_event(
                            "semantic fault: pending discovery cancelled before deadline",
                        );
                    }
                    Some(FixtureFault::HoldVerification)
                        if session.verify_until.is_some_and(|until| now < until) =>
                    {
                        crate::gui_error::log_event(
                            "semantic fault: pending verification cancelled before deadline",
                        );
                    }
                    _ => {}
                }
            }
            self.stop();
            return Ok(());
        }
        if let Some(bypass) = self.app_bypass.as_mut() {
            bypass.refresh(&self.watch);
        }
        if self.session.is_none()
            && self.status_lease.is_none()
            && !self.capture.active
            && self
                .app_bypass
                .as_ref()
                .is_none_or(|bypass| bypass.permit.is_some())
        {
            self.warm_worker()?;
        }
        if let Some(lease) = self.status_lease {
            if !lease.permits(self.watch.activation_stamp().ok(), Instant::now()) {
                self.stop();
            }
            return Ok(());
        }
        if !self.capture.active {
            return Ok(());
        }
        if let Some(session) = self.session.as_mut() {
            let now = Instant::now();
            if now >= session.expires {
                return Err("Semantic session lifetime expired".into());
            }
            if session.scope.is_none() && now >= session.discovery_until {
                return Err("Semantic discovery deadline expired".into());
            }
            if session.verify_until.is_some_and(|until| now >= until) {
                return Err("Semantic verification deadline expired".into());
            }
            if session.saved_until.is_some_and(|until| now >= until) {
                return Err("Saved label deadline expired".into());
            }
            if session.search_until.is_some_and(|until| now >= until) {
                return Err("Semantic search deadline expired".into());
            }
            #[cfg(feature = "test-fixture-target")]
            if session.fixture_fault == Some(FixtureFault::HoldLayoutRetirement)
                && self.capture.ready
                && self.capture.result_focused
                && session.verify_until.is_none()
                && session.saved_until.is_none()
                && session.search_until.is_none()
                && session.last_check.elapsed() < Duration::from_millis(600)
                && !session.local.input_layout_current()
            {
                // Hold only the painted board, not authority. This makes
                // the fixture's actual layout-change/key ordering deterministic
                // even if the periodic check wins the race with SendInput.
                // The above cancellation path wins, then this returns
                // before receiving a reply or processing any intent.
                self.watch
                    .still_current_except_layout_for_fixture(&session.local)?;
                return Ok(());
            }
            if session.last_check.elapsed() >= Duration::from_millis(100) {
                if session.verify_until.is_some() && session.selected_action == Some(Action::Focus)
                {
                    // No subsequent action can use the session while the
                    // already-enqueued strict worker operation is pending.
                    // Readback still independently validates this interval.
                    if let Err(error) = self.watch.still_current_after_focus(&session.local) {
                        let Some(native_hit) = session.focus_native_hit else {
                            return Err(error);
                        };
                        // Keep only a closing transaction pending here.
                        // This cannot reopen input or rebase the selection.
                        self.watch
                            .still_current_after_terminal_focus(&session.local, native_hit)?;
                    }
                } else {
                    self.watch.still_current(&session.local)?;
                }
                session.last_check = Instant::now();
            }
            if let Some(scope) = session.scope {
                self.controller.invalidate_if_changed(scope, millis(clock));
                if self.controller.snapshot().is_none()
                    && self.controller.selection().is_none()
                    && session.double_second.is_none()
                {
                    return Err("Semantic session expired".into());
                }
            }
        }
        // A visible search editor can accept burst typing and typo
        // corrections. Action or mode-changing intents still require
        // their own presentation boundary; only process one edit per pump.
        let search_editor_open = self
            .session
            .as_ref()
            .is_some_and(|session| session.query.is_some());
        if !self
            .capture
            .pending_matches_presentation(search_editor_open)
        {
            return Err("Semantic input arrived before presentation".into());
        }
        if let Some(intent) = self.capture.queue.pop_front() {
            match intent {
                Intent::Activate => self.start(clock, false)?,
                Intent::ActivateSearch => self.start(clock, true)?,
                _ => self.handle_key(intent, clock)?,
            }
        }
        #[cfg(feature = "test-fixture-target")]
        if self
            .session
            .as_ref()
            .is_some_and(|session| match session.fixture_fault {
                Some(FixtureFault::HoldDiscovery) => session.scope.is_none(),
                Some(FixtureFault::HoldVerification) => session.verify_until.is_some(),
                _ => false,
            })
        {
            // Keep the real reply in its bounded channel. The normal deadline
            // and cancellation checks above still run on every pump.
            return Ok(());
        }
        let reply = self
            .session
            .as_ref()
            .map(|session| session.replies.try_recv());
        match reply {
            Some(Ok(reply)) => self.handle_reply(reply, clock, out),
            Some(Err(TryRecvError::Disconnected)) => Err("Semantic worker disconnected".into()),
            _ => Ok(()),
        }
    }

    pub(super) fn pump(&mut self, clock: Instant, allowed: bool, out: &mut impl OutputBackend) {
        #[cfg(feature = "test-fixture-target")]
        {
            self.report_hook_samples();
            if std::mem::take(&mut self.fixture_discarded_layout_enter) {
                crate::gui_error::log_event(
                    "semantic fixture: stale layout confirmation discarded",
                );
            }
        }
        let notice_origin = self
            .session
            .as_ref()
            .map(|session| session.local.activation_stamp())
            .or(self.activation_stamp);
        if let Err(error) = self.pump_inner(clock, allowed, out) {
            let double_started = self
                .session
                .as_ref()
                .is_some_and(|session| session.double_second.is_some());
            self.stop();
            crate::gui_error::log_event(&format!("semantic session cancelled: {error}"));
            if allowed && let Some(origin) = notice_origin {
                let status = match error.as_str() {
                    NAME_CHANGED => SemanticStatus::SearchChanged,
                    SEARCH_BLOCKED => SemanticStatus::SearchExcluded,
                    POLICY_UNAVAILABLE => SemanticStatus::SearchPolicyUnavailable,
                    _ if double_started => SemanticStatus::SecondClickStopped,
                    _ => SemanticStatus::Unavailable,
                };
                let _ = self.status(status, origin);
            }
        }
    }
}

// This parser and the injected-event exception are absent from production
// semantic-hints builds. The test must still use the real foreground provider.
#[cfg(feature = "test-fixture-target")]
fn fixture_input() -> Result<Option<(usize, usize)>, String> {
    let Some(value) = std::env::var_os("CLICKLESS_SEMANTIC_TEST_INPUT") else {
        return Ok(None);
    };
    let (hwnd, nonce) = value
        .to_str()
        .and_then(|value| value.split_once(':'))
        .ok_or("Invalid fixture input scope")?;
    let hwnd = hwnd
        .parse::<usize>()
        .ok()
        .filter(|value| *value != 0)
        .ok_or("Invalid fixture window")?;
    let nonce = nonce
        .parse::<usize>()
        .ok()
        .filter(|value| *value != 0)
        .ok_or("Invalid fixture input nonce")?;
    Ok(Some((hwnd, nonce)))
}

fn millis(clock: Instant) -> u64 {
    clock.elapsed().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(vk: u32, down: bool, injected: bool) -> HookKey {
        HookKey {
            id: PhysicalKeyId::from_windows(0, false, vk),
            vk,
            down,
            injected,
        }
    }

    fn boundary(now: Instant) -> ReplyBoundary {
        ReplyBoundary {
            active: true,
            cancelled: false,
            ready: false,
            queued: false,
            scoped: false,
            presented: false,
            verification_until: None,
            discovery_until: now + IPC_BUDGET,
            session_until: now + SESSION_BUDGET,
        }
    }

    #[test]
    fn changed_foreground_allows_new_app_keys_but_drains_captured_release() {
        for current in [Some((57, 17)), Some((42, 19)), None] {
            let mut capture = Capture::new(ACTIVATION);
            let origin = Some((42, 17));
            capture.active = true;
            capture.ready = true;
            capture.search_results = true;
            capture.result_focused = true;
            let tab = key(TAB, true, false);
            assert!(capture.owners.down(tab.id, Owner::Captured).fresh);
            let enter = key(ENTER, true, false);
            let allowed = capture.key_scope_allows(enter, origin, current);
            assert!(!allowed);
            assert_eq!(
                capture.key(key(ENTER, true, false), false, false, false),
                None
            );
            assert!(!capture.active && capture.cancelled && capture.queue.is_empty());
            assert_eq!(
                capture.key(key(TAB, true, false), false, false, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(TAB, false, false), false, false, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(ENTER, false, false), false, false, false),
                None
            );
        }
    }

    #[test]
    fn current_key_scope_requires_a_witness_even_before_first_presentation() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        let typed = key(0x41, true, false);
        let origin = Some((42, 17));
        assert!(capture.key_scope_allows(typed, origin, origin));
        assert!(!capture.key_scope_allows(typed, None, None));
        assert!(!capture.key_scope_allows(typed, origin, Some((42, 18))));
        assert!(capture.key_scope_allows(key(0x41, false, false), origin, None));
        assert!(capture.key_scope_allows(key(0x41, true, true), origin, None));
        capture.cancel();
        assert!(capture.key_scope_allows(typed, None, None));
    }

    #[test]
    fn stale_layout_fences_only_the_armed_confirm_pair_in_the_same_scope() {
        let modifiers = Modifiers::default();
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.result_focused = true;

        // Old code passed this to WinForms as an ordinary dialog Enter.
        assert!(capture.discard_stale_confirmation(key(ENTER, true, false), modifiers, true));
        assert!(!capture.active && capture.cancelled && capture.queue.is_empty());
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            None
        );
        assert_eq!(
            capture.key(key(ENTER, false, false), true, false, false),
            None
        );
    }

    #[test]
    fn stale_layout_never_claims_unowned_or_foreign_keys() {
        let modifiers = Modifiers::default();
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.result_focused = true;
        assert!(!capture.discard_stale_confirmation(key(ENTER, true, false), modifiers, false));
        assert!(!capture.discard_stale_confirmation(key(ENTER, true, true), modifiers, true));
        assert!(!capture.discard_stale_confirmation(key(ENTER, false, false), modifiers, true));
        assert!(!capture.discard_stale_confirmation(key(0x41, true, false), modifiers, true));
        assert!(!capture.discard_stale_confirmation(
            key(ENTER, true, false),
            Modifiers {
                shift: false,
                other: true,
                ..Modifiers::default()
            },
            true
        ));

        let ordinary = key(ENTER, true, false);
        assert!(capture.owners.down(ordinary.id, Owner::Passthrough).fresh);
        assert!(!capture.discard_stale_confirmation(ordinary, modifiers, true));
        assert_eq!(capture.owners.up(ordinary.id), Owner::Passthrough);

        capture.active = true;
        capture.ready = true;
        assert!(!capture.discard_stale_confirmation(key(ENTER, true, false), modifiers, true));
    }

    #[test]
    fn passive_status_requires_the_original_foreground_generation() {
        let now = Instant::now();
        let until = now + Duration::from_secs(2);
        let lease = StatusLease {
            origin: (42, 17),
            until,
        };
        assert!(lease.permits(Some((42, 17)), now));
        assert!(!lease.permits(Some((57, 17)), now)); // Different HWND, even before its event.
        assert!(!lease.permits(Some((42, 19)), now)); // Away and back to the same HWND.
        assert!(!lease.permits(None, now)); // Foreground or event stream unavailable.
        assert!(!lease.permits(Some((42, 17)), until));
    }

    #[test]
    fn native_oem_query_keys_are_owned_only_by_a_live_editor() {
        const OEM: u32 = 0xba;
        for (inside, ready) in [(false, true), (true, false), (true, true)] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.query_mode = inside;
            capture.ready = ready;
            let expected = inside.then_some(true);
            assert_eq!(
                capture.key(key(OEM, true, false), true, false, false),
                expected
            );
            let intent = (inside && ready).then_some(Intent::QueryKey(OEM as u8));
            assert_eq!(capture.queue.pop_front(), intent);
            assert_eq!(
                capture.key(key(OEM, false, false), true, false, false),
                expected
            );
        }
        assert_eq!(hex_virtual_key(0x62), '2');
        assert_eq!(hex_virtual_key(b'F'), 'f');
        assert!(!hex_virtual_key(OEM as u8).is_ascii_hexdigit());
        assert_eq!(query_virtual_key(ENTER), None);
        assert_eq!(query_virtual_key(0xe7), None); // VK_PACKET
        assert_eq!(query_virtual_key(0xe5), None); // VK_PROCESSKEY
    }

    #[test]
    fn saved_board_key_needs_an_acknowledged_normal_hint_frame() {
        let key = HookKey {
            id: PhysicalKeyId::from_windows(0x57, false, SAVED),
            vk: SAVED,
            down: true,
            injected: false,
        };
        let mut outside = Capture::new(ACTIVATION);
        assert_eq!(outside.key(key, true, true, false), None);
        assert!(outside.queue.is_empty());

        let mut pending = Capture::new(ACTIVATION);
        pending.active = true;
        let key = HookKey {
            id: PhysicalKeyId::from_windows(0x57, false, SAVED),
            vk: SAVED,
            down: true,
            injected: false,
        };
        assert_eq!(pending.key(key, true, true, false), Some(true));
        assert!(pending.cancelled && pending.queue.is_empty());

        let mut visible = Capture::new(ACTIVATION);
        visible.active = true;
        visible.ready = true;
        let key = HookKey {
            id: PhysicalKeyId::from_windows(0x57, false, SAVED),
            vk: SAVED,
            down: true,
            injected: false,
        };
        assert_eq!(visible.key(key, true, true, false), Some(true));
        assert_eq!(visible.queue.pop_front(), Some(Intent::OpenSavedLabels));
        assert!(visible.queue.is_empty());
    }

    #[test]
    fn discovery_reply_requires_current_pending_phase() {
        let now = Instant::now();
        let pending = boundary(now);
        assert!(pending.permits(ReplyPhase::Discovery, now));
        assert!(!pending.permits(ReplyPhase::Verification, now));
        assert!(!pending.permits(ReplyPhase::Discovery, pending.discovery_until));
        for changed in [
            ReplyBoundary {
                cancelled: true,
                ..pending
            },
            ReplyBoundary {
                active: false,
                ..pending
            },
            ReplyBoundary {
                ready: true,
                ..pending
            },
            ReplyBoundary {
                queued: true,
                ..pending
            },
            ReplyBoundary {
                scoped: true,
                ..pending
            },
            ReplyBoundary {
                presented: true,
                ..pending
            },
        ] {
            assert!(!changed.permits(ReplyPhase::Discovery, now));
        }
    }

    #[test]
    fn blocked_attempts_clear_the_direction_and_never_reset_the_cap() {
        let mut chain = ScrollChain::default();
        chain.choose(ScrollDirection::Down);
        chain.record(None);
        assert_eq!(chain.direction, Some(ScrollDirection::Down));
        assert_eq!(chain.attempts, 1);

        for i in 2..=MAX_SCROLL_STEPS {
            chain.record(Some(ScrollBlock::ReachedEdge));
            assert_eq!(chain.direction, None);
            assert_eq!(chain.blocked, Some(ScrollBlock::ReachedEdge));
            assert_eq!(chain.attempts, i);
            chain.clear_choice(); // Reopening F6 may clear feedback, never its cap.
            assert_eq!(chain.attempts, i);
            chain.choose(ScrollDirection::Up);
            assert_eq!(chain.blocked, None);
        }
        let now = Instant::now();
        assert_eq!(
            scroll_followup_deadline(now, now + SESSION_BUDGET, chain.attempts),
            None
        );
    }

    #[test]
    fn scroll_followup_never_extends_the_session_or_exceeds_its_action_cap() {
        let now = Instant::now();
        let end = now + SESSION_BUDGET;
        assert_eq!(
            scroll_followup_deadline(now, end, 1),
            Some(now + IPC_BUDGET)
        );
        assert_eq!(
            scroll_followup_deadline(now, end, MAX_SCROLL_STEPS - 1),
            Some(now + IPC_BUDGET)
        );
        assert_eq!(scroll_followup_deadline(now, end, MAX_SCROLL_STEPS), None);
        assert_eq!(
            scroll_followup_deadline(end - IPC_BUDGET, end, 1),
            Some(end)
        );
        assert_eq!(
            scroll_followup_deadline(end - Duration::from_millis(499), end, 1),
            None
        );
        assert_eq!(scroll_followup_deadline(end, end, 1), None);
    }

    #[test]
    fn verification_reply_requires_hidden_presentation_and_live_deadline() {
        let now = Instant::now();
        let pending = ReplyBoundary {
            scoped: true,
            verification_until: Some(now + IPC_BUDGET),
            ..boundary(now)
        };
        assert!(pending.permits(ReplyPhase::Verification, now));
        assert!(!pending.permits(ReplyPhase::Discovery, now));
        assert!(!pending.permits(ReplyPhase::Verification, now + IPC_BUDGET));
        for changed in [
            ReplyBoundary {
                cancelled: true,
                ..pending
            },
            ReplyBoundary {
                active: false,
                ..pending
            },
            ReplyBoundary {
                ready: true,
                ..pending
            },
            ReplyBoundary {
                queued: true,
                ..pending
            },
            ReplyBoundary {
                scoped: false,
                ..pending
            },
            ReplyBoundary {
                presented: true,
                ..pending
            },
            ReplyBoundary {
                verification_until: None,
                ..pending
            },
            ReplyBoundary {
                session_until: now,
                ..pending
            },
        ] {
            assert!(!changed.permits(ReplyPhase::Verification, now));
        }
    }

    #[test]
    fn search_first_is_one_explicit_activation_and_keeps_existing_shortcuts() {
        use SemanticHotkey::{F8, F8HintsF9Search, F8Search, F9};
        for (mode, vk, expect) in [
            (F8, 0x77, Some(Intent::Activate)),
            (F9, 0x78, Some(Intent::Activate)),
            (F8HintsF9Search, 0x77, Some(Intent::Activate)),
            (F8HintsF9Search, 0x78, Some(Intent::ActivateSearch)),
            (F8Search, 0x77, Some(Intent::ActivateSearch)),
            (F8Search, 0x78, None),
        ] {
            let (primary, search) = activation_keys(mode);
            let mut capture = Capture::new(primary);
            capture.search_activation = search;
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, true, false),
                    expect.is_some().then_some(true)
                );
            }
            assert_eq!(capture.queue.pop_front(), expect);
            assert!(capture.queue.is_empty() && capture.owners.is_empty());
        }
    }

    #[test]
    fn app_bypass_keeps_both_activation_pairs_with_the_original_owner() {
        let search = 0x78;
        for (vk, expected) in [
            (ACTIVATION, Intent::Activate),
            (search, Intent::ActivateSearch),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.search_activation = Some(search);
            // The app owns the first press. A focus update between this and
            // a repeat must not turn the held key into a new activation.
            assert_eq!(capture.key(key(vk, true, false), true, false, false), None);
            assert_eq!(capture.key(key(vk, true, false), true, true, false), None);
            assert_eq!(capture.key(key(vk, false, false), true, true, false), None);
            assert!(capture.owners.is_empty());
            assert!(!capture.active);
            assert!(capture.queue.is_empty());
            assert_eq!(
                capture.key(key(vk, true, false), true, true, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(vk, false, false), true, false, false),
                Some(true)
            );
            assert_eq!(capture.queue.pop_front(), Some(expected));
        }
    }

    #[test]
    fn activation_repeat_cancel_and_release_are_balanced() {
        let mut capture = Capture::new(ACTIVATION);
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
        assert_eq!(capture.queue.len(), 1);
        assert_eq!(
            capture.key(key(ESC, true, false), true, false, false),
            Some(true)
        );
        assert!(capture.cancelled);
        assert_eq!(
            capture.key(key(ACTIVATION, false, false), false, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ESC, false, false), false, false, false),
            Some(true)
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn passive_status_restores_typing_and_balances_prior_keys() {
        let mut capture = Capture::new(ACTIVATION);
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
        // Stop the failed activation, retaining ownership until release.
        capture.cancel();
        capture.cancelled = false;
        assert!(!capture.active);
        assert_eq!(
            capture.key_during_status(key(ACTIVATION, false, false), true, Modifiers::default()),
            Some(true)
        );
        assert!(!capture.cancelled);
        // A home-row letter must reach the foreground on its first press.
        assert_eq!(
            capture.key_during_status(key(0x41, true, false), true, Modifiers::default()),
            None
        );
        assert!(capture.cancelled);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key_during_status(key(0x41, false, false), true, Modifiers::default()),
            None
        );
        assert!(capture.owners.is_empty());
        capture.cancelled = false;
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
        assert!(capture.active);
    }

    #[test]
    fn enter_is_explicit_click_intent_only_during_ready_capture() {
        let mut capture = Capture::new(ACTIVATION);
        assert_eq!(
            capture.key(key(ENTER, true, false), true, true, false),
            None
        );
        capture.key(key(ENTER, false, false), true, true, false);
        capture.key(key(ACTIVATION, true, false), true, true, false);
        capture.key(key(ACTIVATION, false, false), true, false, false);
        capture.queue.clear();
        capture.ready = true;
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::ToggleClick(Button::Left))
        );
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn result_navigation_consumes_only_ready_search_keys_and_requires_a_visible_focus() {
        for (result_focused, vk, expected) in [
            (false, TAB, Intent::NavigateResults { backward: false }),
            (false, DOWN, Intent::NavigateResults { backward: false }),
            (false, UP, Intent::NavigateResults { backward: true }),
            (false, ENTER, Intent::ToggleClick(Button::Left)),
            (true, ENTER, Intent::ActivateResult),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.search_results = true;
            capture.result_focused = result_focused;
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(capture.queue.pop_front(), Some(expected));
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());
        }

        for (active, query_mode) in [(false, false), (true, false), (true, true)] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = true;
            capture.query_mode = query_mode;
            assert_eq!(capture.key(key(TAB, true, false), true, false, false), None);
            assert_eq!(
                capture.key(key(TAB, false, false), true, false, false),
                None
            );
            assert!(capture.queue.is_empty());
        }
        // Do not act on a key queued ahead of the frame it depends on.
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.search_results = true;
        capture.result_focused = true;
        capture
            .queue
            .push_back(Intent::NavigateResults { backward: false });
        capture.queue.push_back(Intent::ActivateResult);
        assert!(!capture.pending_matches_presentation(false));
        // A Shift pressed while a different action is queued cannot
        // borrow the next frame or make a pending selection actionable.
        assert_eq!(
            capture.key(key(0xa0, true, false), true, false, false),
            None
        );
        assert_eq!(capture.key(key(TAB, true, false), true, false, true), None);
        assert!(capture.queue.is_empty());
        assert!(capture.cancelled);
        assert!(!capture.result_focused);
    }

    #[test]
    fn alternate_layout_browses_only_painted_spatial_stops_and_never_uses_letters_as_labels() {
        let setup = || {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.layout_fallback = true;
            capture.spatial_targets = true;
            capture
        };

        for letter in b"ASDFGHJKL" {
            let mut capture = setup();
            capture.result_focused = true;
            assert_eq!(
                capture.key(key(u32::from(*letter), true, false), true, false, false),
                None
            );
            assert_eq!(
                capture.key(key(u32::from(*letter), false, false), true, false, false),
                None
            );
            assert!(capture.cancelled);
            assert!(capture.queue.is_empty());
        }

        for (vk, expected) in [
            (TAB, Intent::NavigateResults { backward: false }),
            (DOWN, Intent::NavigateResults { backward: false }),
            (UP, Intent::NavigateResults { backward: true }),
        ] {
            let mut capture = setup();
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(capture.queue.pop_front(), Some(expected));
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());

            assert_eq!(
                capture.key(key(ENTER, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(
                capture.queue.pop_front(),
                Some(Intent::ToggleClick(Button::Left))
            );
            capture.key(key(ENTER, false, false), true, false, false);

            capture.result_focused = true;
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(ENTER, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(capture.queue.pop_front(), Some(Intent::ActivateResult));
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());
        }

        let mut capture = setup();
        capture.spatial_targets = false;
        capture.result_focused = true; // A stale focus bool cannot authorize Enter.
        capture.key(key(ENTER, true, false), true, false, false);
        assert_ne!(capture.queue.pop_front(), Some(Intent::ActivateResult));

        let mut capture = setup();
        capture.key(key(TAB, true, false), true, false, false);
        capture.key(key(ENTER, true, false), true, false, false);
        assert!(!capture.pending_matches_presentation(false));
    }

    #[test]
    fn verified_worker_only_accepts_the_adjacent_read_within_its_follow_lease() {
        let now = Instant::now();
        let permit = FollowRefreshPermit::new(41, now).unwrap();
        assert!(permit.permits(42, now + IPC_BUDGET, now));
        assert!(!permit.permits(41, now + IPC_BUDGET, now));
        assert!(!permit.permits(43, now + IPC_BUDGET, now));
        assert!(!permit.permits(42, now, now));
        assert!(!permit.permits(42, now + IPC_BUDGET + Duration::from_millis(1), now));
        assert!(!permit.permits(42, now + IPC_BUDGET * 2, now + IPC_BUDGET));
        assert!(FollowRefreshPermit::new(u64::MAX, now).is_none());
    }

    #[test]
    fn click_follow_toggle_requires_an_active_painted_hints_or_ranked_board() {
        for (active, ready, ordinary, ranked, visible, query, scroll) in [
            (false, true, true, false, true, false, false),
            (true, false, false, true, true, false, false),
            (true, true, false, false, false, false, false), // Saved labels.
            (true, true, false, true, false, false, false),  // Overflow, no visible badge.
            (true, true, true, false, true, true, false),
            (true, true, true, false, true, false, true),
            (true, true, true, false, true, false, false),
            (true, true, false, true, true, false, false),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = ready;
            capture.ordinary_targets = ordinary;
            capture.search_results = ranked;
            capture.follow_targets = visible;
            capture.query_mode = query;
            capture.scroll_mode = scroll;
            let expected = (active && ready && visible && !query && !scroll)
                .then_some(Intent::ToggleClickFollow);
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(FOLLOW, down, false), true, false, false),
                    expected.map(|_| true)
                );
            }
            assert_eq!(capture.queue.pop_front(), expected);
            assert!(capture.queue.is_empty() && capture.owners.is_empty());
        }
    }

    #[test]
    fn mapped_layout_browses_ordinary_badges_and_keeps_explicit_letter_actions() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.spatial_targets = true;
        for (vk, expected) in [
            (TAB, Intent::NavigateResults { backward: false }),
            (DOWN, Intent::NavigateResults { backward: false }),
            (UP, Intent::NavigateResults { backward: true }),
            (ENTER, Intent::ToggleClick(Button::Left)),
        ] {
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(capture.queue.pop_front(), Some(expected));
            assert!(capture.queue.is_empty());
        }
        capture.result_focused = true;
        for (vk, expected) in [(ENTER, Intent::ActivateResult), (0x41, Intent::Letter('a'))] {
            assert_eq!(
                capture.key(key(vk, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(capture.queue.pop_front(), Some(expected));
            assert_eq!(
                capture.key(key(vk, false, false), true, false, false),
                Some(true)
            );
        }
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn page_navigation_owns_one_ready_result_key_only_and_cannot_queue_a_selection() {
        for (vk, direction) in [
            (0x21, PageTurn::Previous),
            (0x22, PageTurn::Next),
            (HOME, PageTurn::First),
            (END, PageTurn::Last),
        ] {
            let mut c = Capture::new(ACTIVATION);
            c.active = true;
            c.ready = true;
            c.search_paged = true;
            for down in [true, true, false] {
                assert_eq!(c.key(key(vk, down, false), true, false, false), Some(true));
            }
            assert_eq!(
                c.queue.pop_front(),
                Some(Intent::ChangeSearchPage(direction))
            );
            assert!(c.queue.is_empty() && c.owners.is_empty());

            c.search_paged = false;
            assert_eq!(c.key(key(vk, true, false), true, false, false), None);
            assert!(c.queue.is_empty());
        }
        let mut c = Capture::new(ACTIVATION);
        c.active = true;
        c.ready = true;
        c.search_paged = true;
        c.search_results = true;
        c.result_focused = true;
        c.key(key(0x22, true, false), true, false, false);
        c.key(key(ENTER, true, false), true, false, false);
        assert!(!c.pending_matches_presentation(false));
    }

    #[test]
    fn tab_only_accepts_an_acknowledged_current_query_offer_without_submitting() {
        for (active, ready, shown, queued) in [
            (true, true, true, false),
            (true, false, true, false),
            (true, true, false, false),
            (true, true, true, true),
            (false, true, true, false),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = ready;
            capture.query_mode = true;
            capture.query_swap_shown = shown;
            if queued {
                capture.queue.push_back(Intent::QueryKey(b'X'));
            }
            let offered = active && ready && shown && !queued;
            let result = capture.key(key(TAB, true, false), true, false, false);
            if offered {
                assert_eq!(result, Some(true));
                assert_eq!(capture.queue.pop_front(), Some(Intent::ApplySwapOffer));
            }
            assert!(capture.queue.is_empty());
            assert_eq!(
                capture.key(key(TAB, false, false), true, false, false),
                result
            );
        }
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.query_mode = true;
        capture.query_swap_shown = true;
        assert_eq!(
            capture.key(key(TAB, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(capture.queue[0], Intent::ApplySwapOffer);
        assert_eq!(capture.queue[1], Intent::SubmitSearch);
        assert!(!capture.pending_matches_presentation(true));
    }

    #[test]
    fn enter_queued_with_navigation_cannot_confirm_unacknowledged_focus() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.search_results = true;
        capture.search_paged = true;
        capture.result_focused = true;
        assert_eq!(
            capture.key(key(DOWN, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert!(matches!(
            capture.queue[0],
            Intent::NavigateResults { backward: false }
        ));
        assert_eq!(capture.queue[1], Intent::ActivateResult);
        assert!(!capture.pending_matches_presentation(false));
    }

    #[test]
    fn owned_shift_tab_navigates_once_and_never_queues_an_activation() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.search_results = true;
        let mods = Modifiers::default();
        assert_eq!(
            capture.key_with_modifiers(key(0xa0, true, false), true, false, mods),
            Some(true)
        );
        // An earlier hook may suppress Shift before it reaches async key
        // state. The real owned press is sufficient, but only for Tab.
        for down in [true, true, false] {
            assert_eq!(
                capture.key_with_modifiers(key(TAB, down, false), true, false, mods),
                Some(true)
            );
        }
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::NavigateResults { backward: true })
        );
        assert_eq!(
            capture.key_with_modifiers(key(0xa0, false, false), true, false, mods),
            Some(true)
        );
        assert!(capture.owners.is_empty());
        assert!(capture.queue.is_empty());
    }

    #[test]
    fn no_shift_chord_can_approve_a_result_or_leak_an_unshifted_key() {
        for (trigger, other, allowed) in
            [(ENTER, false, true), (TAB, true, true), (TAB, false, false)]
        {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.search_results = true;
            capture.result_focused = true;
            let mods = Modifiers::default();
            assert_eq!(
                capture.key_with_modifiers(key(0xa1, true, false), true, false, mods),
                Some(true)
            );
            let chord = Modifiers {
                shift: false,
                other,
                ..Modifiers::default()
            };
            assert_eq!(
                capture.key_with_modifiers(key(trigger, true, false), allowed, false, chord),
                Some(true)
            );
            assert!(capture.cancelled && capture.queue.is_empty());
            assert_eq!(
                capture.key_with_modifiers(key(trigger, false, false), allowed, false, mods),
                Some(true)
            );
            assert_eq!(
                capture.key_with_modifiers(key(0xa1, false, false), allowed, false, mods),
                Some(true)
            );
            assert!(capture.owners.is_empty());
        }
        // Preheld/external Shift has no ownership witness and cannot turn
        // Tab into a Clickless command.
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.search_results = true;
        let external = Modifiers {
            shift: true,
            other: false,
            ..Modifiers::default()
        };
        assert_eq!(
            capture.key_with_modifiers(key(TAB, true, false), true, false, external),
            None
        );
        assert!(capture.cancelled && capture.queue.is_empty());
    }

    #[test]
    fn shift_click_requires_its_own_mode_and_retains_the_original_modifier_edges() {
        let ready = |shift| {
            let mut cap = Capture::new(ACTIVATION);
            cap.active = true;
            cap.ready = true;
            cap.shift_click_offer = true;
            cap.shift_click_ready = shift;
            cap
        };
        let mut cap = ready(false);
        for down in [true, true, false] {
            assert_eq!(
                cap.key(key(SPACE, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(cap.queue.pop_front(), Some(Intent::ToggleShiftClick));
        for native_shift in [true, false] {
            let mut cap = ready(true);
            for down in [true, true] {
                assert_eq!(
                    cap.key(key(LEFT_SHIFT, down, false), true, false, false),
                    Some(false)
                );
            }
            let modifiers = Modifiers {
                shift: true,
                left_shift_only: native_shift,
                left_alt_only: false,
                ..Modifiers::default()
            };
            assert_eq!(
                cap.key_with_modifiers(key(ENTER, true, false), true, false, modifiers),
                Some(true)
            );
            assert_eq!(
                cap.queue.pop_front(),
                native_shift.then_some(Intent::ShiftClick)
            );
            assert_eq!(
                cap.key(key(LEFT_SHIFT, false, false), true, false, false),
                Some(false)
            );
            assert!(cap.cancelled && cap.queue.is_empty() && !cap.tracked_shift);
            assert_eq!(
                cap.key(key(ENTER, false, false), true, false, false),
                Some(true)
            );
            assert!(cap.owners.is_empty());
        }
        let mut cap = ready(true);
        assert_eq!(
            cap.key(key(LEFT_SHIFT, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(LEFT_SHIFT, false, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.queue.pop_front(),
            Some(Intent::ControlReleasedBeforeConfirmation)
        );
        assert!(cap.control_keys.must_rearm());
        assert_eq!(
            cap.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert!(cap.cancelled && cap.queue.is_empty());
    }

    #[test]
    fn armed_control_click_passthrough_bypasses_legacy_tap_and_requires_exact_modifier() {
        let eligible = || {
            let mut cap = Capture::new(ACTIVATION);
            cap.active = true;
            cap.ready = true;
            cap.control_click_ready = true;
            cap
        };
        let sole_left = Modifiers {
            other: true,
            left_control_only: true,
            ..Modifiers::default()
        };
        let mut cap = eligible();
        assert_eq!(
            cap.key(key(LEFT_CONTROL, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(LEFT_CONTROL, true, false), true, false, true),
            Some(false)
        );
        for pressed in [true, true, false] {
            assert_eq!(
                cap.key_with_modifiers(key(ENTER, pressed, false), true, false, sole_left),
                Some(true)
            );
        }
        assert_eq!(cap.queue.pop_front(), Some(Intent::ControlClick));
        assert!(cap.queue.is_empty());
        assert_eq!(
            cap.key(key(LEFT_CONTROL, false, false), true, false, false),
            Some(false)
        );
        assert!(cap.cancelled && cap.owners.is_empty() && cap.control_keys.held().is_none());

        let mut cap = eligible();
        assert_eq!(
            cap.key(key(LEFT_CONTROL, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(ENTER, true, false), true, false, true),
            Some(true)
        );
        assert!(cap.cancelled && cap.queue.is_empty()); // right Ctrl/Alt/Win does not replace left
        assert_eq!(
            cap.key(key(LEFT_CONTROL, false, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
    }

    #[test]
    fn control_release_before_enter_disarms_and_cannot_click_or_leak_enter() {
        let mut cap = Capture::new(ACTIVATION);
        cap.active = true;
        cap.ready = true;
        cap.control_click_ready = true;
        assert_eq!(
            cap.key(key(LEFT_CONTROL, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(LEFT_CONTROL, false, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.queue.pop_front(),
            Some(Intent::ControlReleasedBeforeConfirmation)
        );
        assert!(cap.active && cap.control_keys.must_rearm());
        assert_eq!(
            cap.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            cap.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
        assert!(cap.cancelled && cap.queue.is_empty() && cap.owners.is_empty());
    }

    #[test]
    fn armed_alt_click_passthrough_bypasses_legacy_tap_and_requires_exact_modifier() {
        let eligible = || {
            let mut cap = Capture::new(ACTIVATION);
            cap.active = true;
            cap.ready = true;
            cap.control_click_ready = true;
            cap
        };
        let sole_left = Modifiers {
            other: true,
            left_alt_only: true,
            ..Modifiers::default()
        };
        let mut cap = eligible();
        assert_eq!(
            cap.key(key(LEFT_ALT, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(LEFT_ALT, true, false), true, false, true),
            Some(false)
        );
        for pressed in [true, true, false] {
            assert_eq!(
                cap.key_with_modifiers(key(ENTER, pressed, false), true, false, sole_left),
                Some(true)
            );
        }
        assert_eq!(cap.queue.pop_front(), Some(Intent::AltClick));
        assert!(cap.queue.is_empty());
        assert_eq!(
            cap.key(key(LEFT_ALT, false, false), true, false, false),
            Some(false)
        );
        assert!(cap.cancelled && cap.owners.is_empty() && cap.control_keys.held().is_none());

        let mut cap = eligible();
        assert_eq!(
            cap.key(key(LEFT_ALT, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(ENTER, true, false), true, false, true),
            Some(true)
        );
        assert!(cap.cancelled && cap.queue.is_empty()); // a competing modifier does not replace the owned left Alt
        assert_eq!(
            cap.key(key(LEFT_ALT, false, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
    }

    #[test]
    fn alt_release_before_enter_disarms_and_cannot_click_or_leak_enter() {
        let mut cap = Capture::new(ACTIVATION);
        cap.active = true;
        cap.ready = true;
        cap.control_click_ready = true;
        assert_eq!(
            cap.key(key(LEFT_ALT, true, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.key(key(LEFT_ALT, false, false), true, false, false),
            Some(false)
        );
        assert_eq!(
            cap.queue.pop_front(),
            Some(Intent::ControlReleasedBeforeConfirmation)
        );
        assert!(cap.active && cap.control_keys.must_rearm());
        assert_eq!(
            cap.key(key(ENTER, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            cap.key(key(ENTER, false, false), true, false, false),
            Some(true)
        );
        assert!(cap.cancelled && cap.queue.is_empty() && cap.owners.is_empty());
    }

    #[test]
    fn owned_shift_dash_queues_at_most_one_direction_and_drains_releases() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.scroll_mode = true;
        capture.scroll_targets = true;
        capture.choose_scroll_direction = true;
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            capture.key(key(0xa0, true, false), true, false, false),
            Some(true)
        );
        for down in [true, true, false] {
            assert_eq!(
                capture.key_with_modifiers(key(0x4a, down, false), true, false, shift),
                Some(true)
            );
        }
        assert_eq!(
            capture.key(key(0xa0, false, false), true, false, false),
            Some(true)
        );
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::ScrollDirection(ScrollDirection::DashDown))
        );
        assert!(capture.queue.is_empty() && capture.owners.is_empty());
    }

    #[test]
    fn numbered_scroll_owns_digits_and_enter_but_only_queues_a_visual_jump() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.scroll_mode = true;
        capture.scroll_targets = true;
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(ERASE_WORD, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::ToggleScrollJumpPanel)
        );
        capture.scroll_jump_panel = true; // acknowledged presentation
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(ENTER, down, false), true, false, false),
                Some(true)
            );
        }
        assert!(capture.queue.is_empty());
        for (keycode, digit) in [(0x31, b'1'), (0x60, b'0')] {
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(keycode, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(
                capture.queue.pop_front(),
                Some(Intent::JumpScrollContainer(digit))
            );
        }
        assert!(capture.queue.is_empty() && capture.owners.is_empty());
        capture.scroll_jump_panel = false;
        assert_eq!(
            capture.key(key(0x31, true, false), true, false, false),
            None
        );
        assert!(capture.cancelled && capture.queue.is_empty());
    }

    #[test]
    fn f2_uses_only_one_arm_then_leaves_confirmation_to_enter() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.result_focused = true;
        capture.spatial_targets = true;
        capture.ordinary_targets = true;
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(ERASE_WORD, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::ToggleDoubleOnFocus));
        assert!(capture.queue.is_empty());
        assert!(capture.owners.is_empty());
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(ENTER, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::ActivateResult));
        assert!(capture.queue.is_empty() && capture.owners.is_empty());
    }

    #[test]
    fn f1_only_arms_a_painted_ordinary_or_ranked_focus_and_never_selects() {
        for (active, ready, focused, ordinary, search, query, scroll, modified, injected) in [
            (true, true, true, false, true, false, false, false, false),
            (true, true, true, true, false, false, false, false, false),
            (false, true, true, true, false, false, false, false, false),
            (true, false, true, true, false, false, false, false, false),
            (true, true, false, true, false, false, false, false, false),
            (true, true, true, false, false, false, false, false, false), // saved
            (true, true, true, true, false, true, false, false, false),
            (true, true, true, true, false, false, true, false, false),
            (true, true, true, false, true, false, false, true, false),
            (true, true, true, false, true, false, false, false, true),
        ] {
            let eligible = active
                && ready
                && focused
                && (ordinary || search)
                && !query
                && !scroll
                && !modified
                && !injected;
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = ready;
            capture.result_focused = focused;
            capture.spatial_targets = ordinary || !search;
            capture.ordinary_targets = ordinary;
            capture.search_results = search;
            capture.query_mode = query;
            capture.scroll_mode = scroll;
            let down = capture.key(key(PRIMARY_ARM, true, injected), true, false, modified);
            assert_eq!(
                down,
                if eligible {
                    Some(true)
                } else if active && injected {
                    Some(false)
                } else {
                    None
                }
            );
            if eligible {
                assert_eq!(
                    capture.key(key(PRIMARY_ARM, true, false), true, false, false),
                    Some(true)
                );
            }
            let up = capture.key(key(PRIMARY_ARM, false, injected), true, false, modified);
            assert_eq!(up, eligible.then_some(true));
            assert_eq!(
                capture.queue.pop_front(),
                eligible.then_some(Intent::TogglePrimaryOnFocus)
            );
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());
        }
    }

    #[test]
    fn alternate_keys_arm_only_hints_and_keep_half_page_in_scroll() {
        for (vk, button, direction, edit) in [
            (
                F4,
                Button::Right,
                ScrollDirection::HalfPageUp,
                QueryEdit::Undo,
            ),
            (
                F5,
                Button::Middle,
                ScrollDirection::HalfPageDown,
                QueryEdit::Redo,
            ),
        ] {
            for (active, query, scroll, expected) in [
                (false, false, false, None),
                (true, true, false, Some(Intent::EditQuery(edit))),
                (true, false, true, Some(Intent::ScrollDirection(direction))),
                (true, false, false, Some(Intent::ToggleClick(button))),
            ] {
                let mut capture = Capture::new(ACTIVATION);
                capture.active = active;
                capture.ready = true;
                capture.query_mode = query;
                capture.scroll_mode = scroll;
                for down in [true, true, false] {
                    assert_eq!(
                        capture.key(key(vk, down, false), true, false, false),
                        expected.map(|_| true)
                    );
                }
                assert_eq!(capture.queue.pop_front(), expected);
                assert!(capture.queue.is_empty());
                assert!(capture.owners.is_empty());
            }
        }
    }

    #[test]
    fn focus_or_labels_key_is_context_bound_and_does_not_create_selection() {
        for (active, query, scroll, expected) in [
            (false, false, false, None),
            (true, true, false, Some(Intent::ReturnToLabels)),
            (true, false, true, None),
            (true, false, false, Some(Intent::ToggleFocus)),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = true;
            capture.query_mode = query;
            capture.scroll_mode = scroll;
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(FOCUS, down, false), true, false, false),
                    expected.map(|_| true)
                );
            }
            assert_eq!(capture.queue.pop_front(), expected);
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());
        }
        assert_eq!(Action::Move.toggle_focus(), Action::Focus);
        assert_eq!(Action::Focus.toggle_focus(), Action::Move);
        assert_eq!(Action::Click(Button::Left).toggle_focus(), Action::Focus);
    }

    #[test]
    fn tutor_owns_exact_modal_keys_without_turning_them_into_actions() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.tutor_ready = true;
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(UNICODE, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::ToggleLabelTutor));

        capture.clear_results();
        capture.tutor_open = true;
        for vk in [ENTER, TAB, PRIMARY_ARM, SEARCH, SCROLL, u32::from(b'S')] {
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
            assert!(capture.queue.is_empty());
            assert!(capture.tutor_open);
        }
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(UNICODE, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::ToggleLabelTutor));
        assert!(capture.owners.is_empty());

        assert_eq!(
            capture.key(key(ESC, true, false), true, false, false),
            Some(true)
        );
        assert!(capture.cancelled);
        assert!(!capture.tutor_open);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(ESC, false, false), true, false, false),
            Some(true)
        );
    }

    #[test]
    fn tutor_does_not_steal_f3_from_search_or_unfocused_labels() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.query_mode = true;
        capture.key(key(UNICODE, true, false), true, false, false);
        assert_eq!(capture.queue.pop_front(), Some(Intent::UnicodeEntry));

        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        assert_eq!(
            capture.key(key(UNICODE, true, false), true, false, false),
            None
        );
        assert!(capture.queue.is_empty());
    }

    #[test]
    fn return_to_labels_never_replays_a_queued_editor_edit_or_confirmation() {
        for prior_edit in [false, true] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.query_mode = true;
            if prior_edit {
                capture.queue.push_back(Intent::QueryKey(b'X'));
            }
            assert_eq!(
                capture.key(key(FOCUS, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(capture.queue.back(), Some(&Intent::ReturnToLabels));
            if !prior_edit {
                assert!(capture.pending_matches_presentation(true));
                capture.queue.push_back(Intent::SubmitSearch);
            }
            assert!(!capture.pending_matches_presentation(true));
            assert_eq!(
                capture.key(key(ESC, true, false), true, false, false),
                Some(true)
            );
            assert!(capture.queue.is_empty());
            assert!(capture.cancelled);
        }
    }

    #[test]
    fn caret_keys_are_balanced_only_in_search_and_never_submit() {
        let mut editor = Capture::new(ACTIVATION);
        editor.active = true;
        editor.ready = true;
        editor.query_mode = true;
        for (vk, expected) in [
            (LEFT, QueryEdit::Left),
            (RIGHT, QueryEdit::Right),
            (HOME, QueryEdit::Start),
            (END, QueryEdit::End),
            (DELETE, QueryEdit::Delete),
            (F4, QueryEdit::Undo),
            (F5, QueryEdit::Redo),
        ] {
            for down in [true, true, false] {
                assert_eq!(
                    editor.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
            assert_eq!(editor.queue.back(), Some(&Intent::EditQuery(expected)));
        }
        assert_eq!(editor.queue.len(), 7);
        assert!(editor.owners.is_empty());
        assert!(editor.pending_matches_presentation(true));
        editor.queue.push_back(Intent::SubmitSearch);
        assert!(!editor.pending_matches_presentation(true));

        // In Scroll mode Home/End and horizontal arrows keep their old
        // meanings. Delete cannot become a search operation there.
        for (vk, direction) in [
            (HOME, ScrollDirection::Top),
            (END, ScrollDirection::Bottom),
            (LEFT, ScrollDirection::Left),
            (RIGHT, ScrollDirection::Right),
            (F4, ScrollDirection::HalfPageUp),
            (F5, ScrollDirection::HalfPageDown),
        ] {
            let mut scroll = Capture::new(ACTIVATION);
            scroll.active = true;
            scroll.ready = true;
            scroll.scroll_mode = true;
            scroll.key(key(vk, true, false), true, false, false);
            assert_eq!(
                scroll.queue.pop_front(),
                Some(Intent::ScrollDirection(direction))
            );
        }
        for vk in [DELETE, F4, F5] {
            let mut passive = Capture::new(ACTIVATION);
            assert_eq!(passive.key(key(vk, true, false), true, true, false), None);
            assert!(passive.queue.is_empty());
        }
    }

    #[test]
    fn visible_search_accepts_edit_bursts_and_escape_discards_them() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.query_mode = true;
        for vk in [0x53, BACKSPACE, ERASE_WORD, 0x54] {
            assert_eq!(
                capture.key(key(vk, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(vk, false, false), true, false, false),
                Some(true)
            );
        }
        assert!(capture.pending_matches_presentation(true));
        assert!(!capture.pending_matches_presentation(false));
        assert_eq!(
            capture.queue.iter().copied().collect::<Vec<_>>(),
            [
                Intent::QueryKey(b'S'),
                Intent::Backspace,
                Intent::EraseWord,
                Intent::QueryKey(b'T')
            ]
        );

        assert_eq!(
            capture.key(key(ESC, true, false), true, false, false),
            Some(true)
        );
        assert!(!capture.active);
        assert!(capture.cancelled);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(ESC, false, false), true, false, false),
            Some(true)
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn f3_density_is_only_owned_by_ready_ranked_results() {
        for (search_density, query_mode, scroll_mode, expected) in [
            (false, false, false, None),
            (true, false, false, Some(Intent::ToggleSearchDensity)),
            (false, true, false, Some(Intent::UnicodeEntry)),
            (false, false, true, None),
        ] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.search_density = search_density;
            capture.query_mode = query_mode;
            capture.scroll_mode = scroll_mode;
            capture.key(key(UNICODE, true, false), true, false, false);
            assert_eq!(capture.queue.pop_front(), expected);
        }
    }

    #[test]
    fn f2_is_not_taken_from_an_application_or_scroll_mode() {
        for (active, scroll_mode) in [(false, false), (true, false), (true, true)] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = active;
            capture.ready = true;
            capture.scroll_mode = scroll_mode;
            assert_eq!(
                capture.key(key(ERASE_WORD, true, false), true, false, false),
                None
            );
            assert_eq!(
                capture.key(key(ERASE_WORD, false, false), true, false, false),
                None
            );
            assert!(capture.queue.is_empty());
            assert!(capture.owners.is_empty());
        }
    }

    #[test]
    fn action_or_mode_change_still_requires_a_separate_presentation() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.query_mode = true;
        capture.queue.push_back(Intent::QueryKey(b'T'));
        for intent in [
            Intent::ToggleClick(Button::Left),
            Intent::StartSearch,
            Intent::UnicodeEntry,
            Intent::SubmitSearch,
            Intent::StartScroll,
            Intent::ScrollDirection(ScrollDirection::Down),
            Intent::Letter('a'),
        ] {
            capture.queue.push_back(intent);
            assert!(!capture.pending_matches_presentation(true), "{intent:?}");
            assert_eq!(capture.queue.pop_back(), Some(intent));
        }

        capture.queue.push_back(Intent::Backspace);
        capture.ready = false;
        assert!(!capture.pending_matches_presentation(true));
        capture.ready = true;
        capture.scroll_mode = true;
        assert!(!capture.pending_matches_presentation(true));
        capture.scroll_mode = false;
        capture.query_mode = false;
        assert!(!capture.pending_matches_presentation(true));
    }

    #[test]
    fn unicode_key_is_owned_only_inside_search_and_balances_repeats() {
        for scroll_mode in [false, true] {
            let mut capture = Capture::new(ACTIVATION);
            capture.active = true;
            capture.ready = true;
            capture.scroll_mode = scroll_mode;
            assert_eq!(
                capture.key(key(UNICODE, true, false), true, false, false),
                None
            );
            assert_eq!(
                capture.key(key(UNICODE, false, false), true, false, false),
                None
            );
            assert!(capture.owners.is_empty());
            assert!(capture.queue.is_empty());
        }
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.query_mode = true;
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(UNICODE, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::UnicodeEntry));
        assert!(capture.queue.is_empty());
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn scroll_letters_choose_only_on_undirected_boards_and_never_dispatch() {
        let mut c = Capture::new(ACTIVATION);
        c.active = true;
        c.ready = true;
        c.scroll_mode = true;
        c.scroll_targets = true;
        c.choose_scroll_direction = true;
        for vk in [0x47, 0x47] {
            for down in [true, true, false] {
                assert_eq!(c.key(key(vk, down, false), true, false, false), Some(true));
            }
        }
        assert_eq!(
            c.queue.pop_front(),
            Some(Intent::ScrollDirection(ScrollDirection::Top))
        );
        assert!(c.queue.is_empty());
        c.choose_scroll_direction = false;
        c.result_focused = true;
        for down in [true, true, false] {
            assert_eq!(
                c.key(key(0x4a, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(c.queue.pop_front(), Some(Intent::Letter('j')));
        for down in [true, true, false] {
            assert_eq!(
                c.key(key(UNICODE, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(c.queue.pop_front(), Some(Intent::ChooseScrollDirection));
        assert!(c.queue.is_empty());
        assert!(c.owners.is_empty());
    }

    #[test]
    fn scroll_bottom_needs_owned_shift_and_a_fresh_g_press() {
        let mut c = Capture::new(ACTIVATION);
        c.active = true;
        c.ready = true;
        c.scroll_mode = true;
        c.scroll_targets = true;
        c.choose_scroll_direction = true;
        let plain = Modifiers::default();
        let shift = Modifiers {
            shift: true,
            other: false,
            ..Modifiers::default()
        };
        assert_eq!(
            c.key_with_modifiers(key(0xa0, true, false), true, false, plain),
            Some(true)
        );
        assert_eq!(
            c.key_with_modifiers(key(0x47, true, false), true, false, shift),
            Some(true)
        );
        assert_eq!(
            c.queue.pop_front(),
            Some(Intent::ScrollDirection(ScrollDirection::Bottom))
        );
        c.choose_scroll_direction = false;
        assert_eq!(
            c.key_with_modifiers(key(0x47, true, false), true, false, shift),
            Some(true)
        );
        assert_eq!(
            c.key_with_modifiers(key(0x47, false, false), true, false, shift),
            Some(true)
        );
        assert_eq!(
            c.key_with_modifiers(key(0xa0, false, false), true, false, plain),
            Some(true)
        );
        assert!(!c.cancelled);
        assert!(c.queue.is_empty());
        assert!(c.owners.is_empty());
    }

    #[test]
    fn scroll_mnemonics_do_not_claim_letters_on_non_label_layouts() {
        let mut c = Capture::new(ACTIVATION);
        c.active = true;
        c.ready = true;
        c.scroll_mode = true;
        c.scroll_targets = true;
        c.choose_scroll_direction = true;
        c.layout_fallback = true;
        assert_ne!(
            c.key(key(0x4a, true, false), true, false, false),
            Some(true)
        );
        assert!(c.queue.is_empty());
    }

    #[test]
    fn scroll_tab_and_enter_are_separate_owned_actions() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.scroll_mode = true;
        capture.scroll_targets = true;
        for vk in [ENTER, TAB, ENTER] {
            for down in [true, true, false] {
                assert_eq!(
                    capture.key(key(vk, down, false), true, false, false),
                    Some(true)
                );
            }
        }
        // No Enter in either the unselected or the not-yet-painted frame.
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::NavigateResults { backward: false })
        );
        assert!(capture.queue.is_empty());
        assert!(capture.owners.is_empty());

        capture.result_focused = true; // current frame and direction both acknowledged
        for down in [true, true, false] {
            assert_eq!(
                capture.key(key(ENTER, down, false), true, false, false),
                Some(true)
            );
        }
        assert_eq!(capture.queue.pop_front(), Some(Intent::ActivateResult));
        assert!(capture.queue.is_empty());
        assert!(capture.owners.is_empty());

        // Rediscovery/partial clears the Enter authority before other
        // input can be accepted in a new generation.
        capture.clear_results();
        capture.key(key(ENTER, true, false), true, false, false);
        capture.key(key(ENTER, false, false), true, false, false);
        assert!(capture.queue.is_empty());
    }

    #[test]
    fn scroll_shift_tab_only_navigates_and_does_not_forward_or_invoke() {
        let mut capture = Capture::new(ACTIVATION);
        capture.active = true;
        capture.ready = true;
        capture.scroll_mode = true;
        capture.scroll_targets = true;
        capture.result_focused = true;
        let shift = 0xa0;
        let unmodified = Modifiers {
            shift: false,
            other: false,
            ..Modifiers::default()
        };
        let shift_held = Modifiers {
            shift: true,
            other: false,
            ..Modifiers::default()
        };
        assert_eq!(
            capture.key_with_modifiers(key(shift, true, false), true, false, unmodified),
            Some(true)
        );
        assert_eq!(
            capture.key_with_modifiers(key(TAB, true, false), true, false, shift_held),
            Some(true)
        );
        assert_eq!(
            capture.key_with_modifiers(key(TAB, false, false), true, false, shift_held),
            Some(true)
        );
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::NavigateResults { backward: true })
        );
        // A present held, owned Shift cannot be desugared to plain Enter.
        assert_eq!(
            capture.key_with_modifiers(key(ENTER, true, false), true, false, shift_held),
            Some(true)
        );
        assert!(!capture.active);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key_with_modifiers(key(ENTER, false, false), true, false, shift_held),
            Some(true)
        );
        assert_eq!(
            capture.key_with_modifiers(key(shift, false, false), true, false, unmodified),
            Some(true)
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn search_and_scroll_keys_are_modal_and_balanced() {
        let mut capture = Capture::new(ACTIVATION);
        for vk in [SEARCH, SCROLL, 0x28, F4, F5] {
            assert_eq!(capture.key(key(vk, true, false), true, true, false), None);
            assert_eq!(capture.key(key(vk, false, false), true, true, false), None);
        }
        capture.key(key(ACTIVATION, true, false), true, true, false);
        capture.key(key(ACTIVATION, false, false), true, false, false);
        capture.queue.clear();
        capture.ready = true;
        assert_eq!(
            capture.key(key(SEARCH, true, false), true, false, false),
            Some(true)
        );
        capture.key(key(SEARCH, false, false), true, false, false);
        assert_eq!(capture.queue.pop_front(), Some(Intent::StartSearch));
        capture.query_mode = true;
        assert_eq!(
            capture.key(key(0x5a, true, false), true, false, false),
            Some(true)
        );
        capture.key(key(0x5a, false, false), true, false, false);
        assert_eq!(capture.queue.pop_front(), Some(Intent::QueryKey(b'Z')));
        capture.query_mode = false;
        capture.scroll_mode = true;
        assert_eq!(
            capture.key(key(0x28, true, false), true, false, false),
            Some(true)
        );
        capture.key(key(0x28, false, false), true, false, false);
        assert_eq!(
            capture.queue.pop_front(),
            Some(Intent::ScrollDirection(ScrollDirection::Down))
        );
        for (vk, dir) in [
            (F4, ScrollDirection::HalfPageUp),
            (F5, ScrollDirection::HalfPageDown),
        ] {
            assert_eq!(
                capture.key(key(vk, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(vk, true, false), true, false, false),
                Some(true)
            );
            assert_eq!(
                capture.key(key(vk, false, false), true, false, false),
                Some(true)
            );
            assert_eq!(
                capture.queue.pop_front(),
                Some(Intent::ScrollDirection(dir))
            );
            assert!(
                capture.queue.is_empty(),
                "held key repeated a scroll direction"
            );
        }
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn configured_f9_does_not_capture_f8() {
        let f9 = activation_keys(SemanticHotkey::F9).0;
        let mut capture = Capture::new(f9);
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            None
        );
        capture.key(key(ACTIVATION, false, false), true, true, false);
        assert_eq!(
            capture.key(key(f9, true, false), true, true, false),
            Some(true)
        );
        assert!(capture.active);
        assert_eq!(
            capture.key(key(f9, false, false), true, false, false),
            Some(true)
        );
    }

    #[test]
    fn combined_hotkeys_select_distinct_modes_without_replay_or_modified_activation() {
        let f9 = activation_keys(SemanticHotkey::F9).0;
        let mut ordinary = Capture::new(ACTIVATION);
        assert_eq!(ordinary.key(key(f9, true, false), true, true, false), None);
        assert!(!ordinary.active);
        assert!(ordinary.queue.is_empty());
        let mut pair = Capture::new(ACTIVATION);
        pair.search_activation = Some(f9);
        for (vk, expected) in [(ACTIVATION, Intent::Activate), (f9, Intent::ActivateSearch)] {
            assert_eq!(pair.key(key(vk, true, true), true, true, false), None);
            assert_eq!(pair.key(key(vk, true, false), true, true, true), None);
            assert_eq!(pair.key(key(vk, false, false), true, true, false), None);
            assert!(!pair.active);
            assert!(pair.queue.is_empty());
            assert_eq!(
                pair.key(key(vk, true, false), true, true, false),
                Some(true)
            );
            assert_eq!(
                pair.key(key(vk, true, false), true, true, false),
                Some(true)
            );
            assert_eq!(pair.queue.pop_front(), Some(expected));
            assert!(pair.queue.is_empty());
            assert_eq!(
                pair.key(key(vk, false, false), true, false, false),
                Some(true)
            );
            let other = if vk == f9 { ACTIVATION } else { f9 };
            assert_eq!(
                pair.key(key(other, true, false), true, false, false),
                Some(true)
            );
            assert!(!pair.active);
            assert!(pair.queue.is_empty());
            assert_eq!(
                pair.key(key(other, false, false), true, false, false),
                Some(true)
            );
            pair.cancelled = false;
        }
    }

    #[test]
    fn labels_accept_only_letter_virtual_keys() {
        assert_eq!(label(0x41), Some('a'));
        assert_eq!(label(0x4c), Some('l'));
        for vk in 0x60..=0x6f {
            assert_eq!(label(vk), None);
        }
    }

    #[test]
    fn injected_or_modified_activation_does_not_start() {
        let mut capture = Capture::new(ACTIVATION);
        assert_eq!(
            capture.key(key(ACTIVATION, true, true), true, true, false),
            None
        );
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, true),
            None
        );
        assert!(!capture.active);
    }

    #[test]
    fn modifier_held_without_observed_down_cancels_before_label() {
        let mut capture = Capture::new(ACTIVATION);
        capture.key(key(ACTIVATION, true, false), true, true, false);
        capture.key(key(ACTIVATION, false, false), true, true, false);
        capture.queue.clear();
        capture.ready = true;
        assert_eq!(capture.key(key(0x41, true, false), true, false, true), None);
        assert!(capture.cancelled);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(0x41, false, false), false, false, false),
            None
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn unknown_key_cancels_and_keeps_held_captured_key_owned() {
        let mut capture = Capture::new(ACTIVATION);
        capture.key(key(ACTIVATION, true, false), true, true, false);
        capture.queue.clear();
        capture.ready = true;
        assert_eq!(
            capture.key(key(0x41, true, false), true, false, false),
            Some(true)
        );
        assert_eq!(capture.queue.len(), 1);
        assert_eq!(
            capture.key(key(0x7b, true, false), true, false, false),
            None
        );
        assert!(capture.cancelled);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(0x41, true, false), false, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(0x7b, false, false), false, false, false),
            None
        );
        assert_eq!(
            capture.key(key(0x41, false, false), false, false, false),
            Some(true)
        );
        assert_eq!(
            capture.key(key(ACTIVATION, false, false), false, false, false),
            Some(true)
        );
        assert!(capture.owners.is_empty());
        // Model the pump completing cancellation; a new activation is allowed.
        capture.cancelled = false;
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
        assert_eq!(capture.queue.pop_front(), Some(Intent::Activate));
    }

    #[test]
    fn injected_release_does_not_clear_physical_ownership() {
        let mut capture = Capture::new(ACTIVATION);
        capture.key(key(ACTIVATION, true, false), true, true, false);
        assert_eq!(
            capture.key(key(ACTIVATION, false, true), true, false, false),
            Some(false)
        );
        assert!(capture.cancelled);
        assert!(!capture.owners.is_empty());
        assert_eq!(
            capture.key(key(ACTIVATION, false, false), false, false, false),
            Some(true)
        );
        assert!(capture.owners.is_empty());
    }

    #[test]
    fn ordinary_held_key_and_blocked_scope_prevent_activation() {
        let mut capture = Capture::new(ACTIVATION);
        capture.key(key(0x7b, true, false), true, true, false);
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            None
        );
        capture.key(key(0x7b, false, false), true, true, false);
        // A repeated F8 cannot switch ownership after F12 is released.
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            None
        );
        capture.key(key(ACTIVATION, false, false), true, true, false);
        assert!(capture.owners.is_empty());
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), false, true, false),
            None
        );
        capture.key(key(ACTIVATION, false, false), true, true, false);
        assert!(!capture.active);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(ACTIVATION, true, false), true, true, false),
            Some(true)
        );
    }

    #[test]
    fn typing_before_presentation_cancels_instead_of_selecting() {
        let mut capture = Capture::new(ACTIVATION);
        capture.key(key(ACTIVATION, true, false), true, true, false);
        capture.key(key(ACTIVATION, false, false), true, true, false);
        assert_eq!(
            capture.key(key(0x41, true, false), true, false, false),
            Some(true)
        );
        assert!(capture.cancelled);
        assert!(capture.queue.is_empty());
        assert_eq!(
            capture.key(key(0x41, false, false), false, false, false),
            Some(true)
        );
    }
}
