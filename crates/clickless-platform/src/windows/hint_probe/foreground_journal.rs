//! A bounded receipt-only history of foreground notifications. Ordinary
//! discovery and every pre-dispatch check still invalidate on any revision.

const LIMIT: usize = 8;
const WINDOW_OBJECT: i32 = 0; // OBJID_WINDOW
const SELF_CHILD: i32 = 0; // CHILDID_SELF

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Owner {
    pub(super) thread: u32,
    pub(super) pid: u32,
}

impl Owner {
    fn known(self) -> bool {
        self.thread != 0 && self.pid != 0
    }
}

#[derive(Clone, Copy)]
pub(super) struct Event {
    pub(super) revision: u64,
    pub(super) hwnd: usize,
    pub(super) owner: Owner,
    pub(super) generator_thread: u32,
    pub(super) object: i32,
    pub(super) child: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Continuity {
    Unchanged,
    ExactWindow,
    ExactWindowOtherGenerator,
    InvalidInterval,
    MissingEntry,
    WindowUnavailable,
    DifferentWindow,
    DifferentWindowHit,
    DifferentWindowSameThread,
    DifferentWindowSameProcess,
    DifferentWindowForeignProcess,
    InvalidWindowEvent,
    OwnerUnavailable,
    OwnerChanged,
}

impl Continuity {
    pub(super) fn preserved(self) -> bool {
        matches!(
            self,
            Self::Unchanged | Self::ExactWindow | Self::ExactWindowOtherGenerator
        )
    }

    #[cfg(any(feature = "test-fixture-target", test))]
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::ExactWindow => "exact-window",
            Self::ExactWindowOtherGenerator => "exact-window-other-generator",
            Self::InvalidInterval => "invalid-interval",
            Self::MissingEntry => "missing-entry",
            Self::WindowUnavailable => "window-unavailable",
            Self::DifferentWindow => "different-window",
            Self::DifferentWindowHit => "different-window-native-hit",
            Self::DifferentWindowSameThread => "different-window-same-thread",
            Self::DifferentWindowSameProcess => "different-window-same-process",
            Self::DifferentWindowForeignProcess => "different-window-foreign-process",
            Self::InvalidWindowEvent => "invalid-window-event",
            Self::OwnerUnavailable => "owner-unavailable",
            Self::OwnerChanged => "owner-changed",
        }
    }
}

pub(super) struct Journal {
    events: [Option<Event>; LIMIT],
}

impl Journal {
    pub(super) const fn new() -> Self {
        Self {
            events: [None; LIMIT],
        }
    }

    pub(super) fn record(&mut self, event: Event) {
        self.events[event.revision as usize % LIMIT] = Some(event);
    }

    /// Only a terminal, already-dispatched Focus receipt can consume this
    /// history. It cannot authorize any further input or rebase a session.
    pub(super) fn continuity(
        &self,
        start: u64,
        end: u64,
        hwnd: usize,
        owner: Owner,
        selected_hit: Option<usize>,
    ) -> Continuity {
        if hwnd == 0
            || !owner.known()
            || start == 0
            || end == u64::MAX
            || !end
                .checked_sub(start)
                .is_some_and(|span| span <= LIMIT as u64)
        {
            return Continuity::InvalidInterval;
        }
        if start == end {
            return Continuity::Unchanged;
        }
        let mut other_generator = false;
        for revision in (start + 1)..=end {
            let Some(event) =
                self.events[revision as usize % LIMIT].filter(|event| event.revision == revision)
            else {
                return Continuity::MissingEntry;
            };
            if event.hwnd == 0 {
                return Continuity::WindowUnavailable;
            }
            if event.hwnd != hwnd {
                // Identify the other HWND without authorizing it, even
                // when it is the already-hit child of the exact window.
                return if selected_hit == Some(event.hwnd) && event.owner == owner {
                    Continuity::DifferentWindowHit
                } else if event.owner == owner {
                    Continuity::DifferentWindowSameThread
                } else if event.owner.pid == owner.pid && event.owner.known() {
                    Continuity::DifferentWindowSameProcess
                } else if event.owner.known() {
                    Continuity::DifferentWindowForeignProcess
                } else {
                    Continuity::DifferentWindow
                };
            }
            if event.object != WINDOW_OBJECT || event.child != SELF_CHILD {
                return Continuity::InvalidWindowEvent;
            }
            if !event.owner.known() {
                return Continuity::OwnerUnavailable;
            }
            if event.owner != owner {
                return Continuity::OwnerChanged;
            }
            // WinEvent identifies the generator, not necessarily the
            // owning GUI thread. It is never used as ownership evidence.
            other_generator |= event.generator_thread != owner.thread;
        }
        if other_generator {
            Continuity::ExactWindowOtherGenerator
        } else {
            Continuity::ExactWindow
        }
    }
    /// This is not unchanged focus scope. It attests that an already
    /// authorized action reached its exact native child without any other
    /// event, solely to report terminal delivery and discard the session.
    pub(super) fn terminal_focus_history(
        &self,
        start: u64,
        end: u64,
        root: usize,
        hit: usize,
        owner: Owner,
        require_hit: bool,
    ) -> bool {
        if root == 0
            || hit == 0
            || root == hit
            || !owner.known()
            || start == 0
            || end == u64::MAX
            || !end
                .checked_sub(start)
                .is_some_and(|span| span <= LIMIT as u64)
        {
            return false;
        }
        let mut saw_hit = false;
        for revision in (start + 1)..=end {
            let Some(event) =
                self.events[revision as usize % LIMIT].filter(|event| event.revision == revision)
            else {
                return false;
            };
            if event.owner != owner
                || event.object != WINDOW_OBJECT
                || event.child != SELF_CHILD
                || (event.hwnd != root && event.hwnd != hit)
            {
                return false;
            }
            saw_hit |= event.hwnd == hit;
        }
        saw_hit || !require_hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Journal {
        fn test_continuity(&self, start: u64, end: u64, hwnd: usize, owner: Owner) -> Continuity {
            self.continuity(start, end, hwnd, owner, None)
        }
    }

    const EXPECTED: Owner = Owner {
        thread: 23,
        pid: 42,
    };

    fn event(revision: u64, hwnd: usize) -> Event {
        Event {
            revision,
            hwnd,
            owner: EXPECTED,
            generator_thread: EXPECTED.thread,
            object: 0,
            child: 0,
        }
    }

    #[test]
    fn exact_owner_comes_from_the_hwnd_not_the_callback_generator() {
        let mut journal = Journal::new();
        assert_eq!(
            journal.test_continuity(1, 1, 10, EXPECTED),
            Continuity::Unchanged
        );
        journal.record(event(2, 10));
        assert_eq!(
            journal.test_continuity(1, 2, 10, EXPECTED),
            Continuity::ExactWindow
        );
        journal.record(Event {
            generator_thread: 100,
            ..event(3, 10)
        });
        let evidence = journal.test_continuity(1, 3, 10, EXPECTED);
        assert_eq!(evidence, Continuity::ExactWindowOtherGenerator);
        assert_eq!(evidence.label(), "exact-window-other-generator");
        assert!(evidence.preserved());
        for owner in [
            Owner {
                pid: 72,
                ..EXPECTED
            },
            Owner {
                thread: 100,
                ..EXPECTED
            },
        ] {
            journal.record(Event {
                owner,
                ..event(3, 10)
            });
            let evidence = journal.test_continuity(1, 3, 10, EXPECTED);
            assert_eq!(evidence, Continuity::OwnerChanged);
            assert!(!evidence.preserved());
        }
        journal.record(Event {
            owner: Owner { thread: 0, pid: 0 },
            ..event(3, 10)
        });
        assert_eq!(
            journal.test_continuity(1, 3, 10, EXPECTED),
            Continuity::OwnerUnavailable
        );
    }

    #[test]
    fn same_process_foreground_away_and_back_or_null_never_passes() {
        for (foreign, reason) in [
            (0, Continuity::WindowUnavailable),
            (20, Continuity::DifferentWindowSameThread),
        ] {
            let mut journal = Journal::new();
            journal.record(event(2, foreign));
            journal.record(event(3, 10));
            let evidence = journal.test_continuity(1, 3, 10, EXPECTED);
            assert_eq!(evidence, reason);
            assert!(!evidence.preserved());
        }
    }

    #[test]
    fn invalid_notification_shape_gaps_and_overwrite_fail_closed() {
        let mut journal = Journal::new();
        journal.record(Event {
            child: 1,
            ..event(2, 10)
        });
        journal.record(event(3, 10));
        assert_eq!(
            journal.test_continuity(1, 3, 10, EXPECTED),
            Continuity::InvalidWindowEvent
        );
        journal.record(Event {
            object: -4,
            ..event(4, 10)
        });
        assert_eq!(
            journal.test_continuity(3, 4, 10, EXPECTED),
            Continuity::InvalidWindowEvent
        );
        journal.record(event(6, 10));
        assert_eq!(
            journal.test_continuity(4, 6, 10, EXPECTED),
            Continuity::MissingEntry
        );
        for revision in 7..=15 {
            journal.record(event(revision, 10));
        }
        assert_eq!(
            journal.test_continuity(6, 15, 10, EXPECTED),
            Continuity::InvalidInterval
        );
        assert_eq!(
            journal.test_continuity(5, 6, 10, EXPECTED),
            Continuity::MissingEntry
        );
        assert!(journal.test_continuity(7, 15, 10, EXPECTED).preserved());
        assert!(!journal.test_continuity(16, 15, 10, EXPECTED).preserved());
        assert!(!journal.test_continuity(0, 0, 10, EXPECTED).preserved());
        assert!(!journal.test_continuity(1, 1, 0, EXPECTED).preserved());
        assert!(
            !journal
                .test_continuity(
                    1,
                    1,
                    10,
                    Owner {
                        thread: 0,
                        ..EXPECTED
                    }
                )
                .preserved()
        );
        assert!(
            !journal
                .test_continuity(u64::MAX, u64::MAX, 10, EXPECTED)
                .preserved()
        );
    }

    #[test]
    fn classify_the_observed_other_window_without_accepting_any_kind() {
        let mut journal = Journal::new();
        journal.record(event(2, 30));
        let hit = journal.continuity(1, 2, 10, EXPECTED, Some(30));
        assert_eq!(hit.label(), "different-window-native-hit");
        assert!(!hit.preserved());
        let same_thread = journal.continuity(1, 2, 10, EXPECTED, Some(31));
        assert_eq!(same_thread, Continuity::DifferentWindowSameThread);
        assert!(!same_thread.preserved());
        for (owner, class) in [
            (
                Owner {
                    thread: 44,
                    pid: EXPECTED.pid,
                },
                Continuity::DifferentWindowSameProcess,
            ),
            (
                Owner {
                    thread: 44,
                    pid: 999,
                },
                Continuity::DifferentWindowForeignProcess,
            ),
            (Owner { thread: 0, pid: 0 }, Continuity::DifferentWindow),
        ] {
            journal.record(Event {
                owner,
                ..event(2, 30)
            });
            let evidence = journal.continuity(1, 2, 10, EXPECTED, Some(30));
            assert_eq!(evidence, class);
            assert!(!evidence.preserved());
        }
    }

    #[test]
    fn exact_native_hit_is_terminal_evidence_never_unchanged_authority() {
        let mut journal = Journal::new();
        journal.record(event(2, 10));
        journal.record(event(3, 30));
        journal.record(event(4, 10));
        assert!(journal.terminal_focus_history(1, 4, 10, 30, EXPECTED, true));
        assert!(!journal.continuity(1, 4, 10, EXPECTED, Some(30)).preserved());
        assert!(!journal.terminal_focus_history(1, 2, 10, 30, EXPECTED, true));
        assert!(journal.terminal_focus_history(1, 2, 10, 30, EXPECTED, false));
        assert!(!journal.terminal_focus_history(1, 4, 10, 31, EXPECTED, false));
        assert!(!journal.terminal_focus_history(1, 4, 10, 10, EXPECTED, false));
        assert!(!journal.terminal_focus_history(1, 5, 10, 30, EXPECTED, false));
    }

    #[test]
    fn terminal_history_never_ignores_later_foreign_or_malformed_events() {
        for event in [
            event(4, 0),
            event(4, 31),
            Event {
                owner: Owner {
                    pid: 99,
                    ..EXPECTED
                },
                ..event(4, 30)
            },
            Event {
                owner: Owner {
                    thread: 999,
                    ..EXPECTED
                },
                ..event(4, 30)
            },
            Event {
                child: 1,
                ..event(4, 30)
            },
            Event {
                object: -4,
                ..event(4, 10)
            },
        ] {
            let mut journal = Journal::new();
            journal.record(self::event(2, 30));
            journal.record(self::event(3, 10));
            journal.record(event);
            journal.record(self::event(5, 10));
            assert!(!journal.terminal_focus_history(1, 5, 10, 30, EXPECTED, true));
        }
    }
}
