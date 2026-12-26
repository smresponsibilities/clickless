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
    pub(super) fn continuity(&self, start: u64, end: u64, hwnd: usize, owner: Owner) -> Continuity {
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
                return Continuity::DifferentWindow;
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
            journal.continuity(1, 1, 10, EXPECTED),
            Continuity::Unchanged
        );
        journal.record(event(2, 10));
        assert_eq!(
            journal.continuity(1, 2, 10, EXPECTED),
            Continuity::ExactWindow
        );
        journal.record(Event {
            generator_thread: 100,
            ..event(3, 10)
        });
        let evidence = journal.continuity(1, 3, 10, EXPECTED);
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
            let evidence = journal.continuity(1, 3, 10, EXPECTED);
            assert_eq!(evidence, Continuity::OwnerChanged);
            assert!(!evidence.preserved());
        }
        journal.record(Event {
            owner: Owner { thread: 0, pid: 0 },
            ..event(3, 10)
        });
        assert_eq!(
            journal.continuity(1, 3, 10, EXPECTED),
            Continuity::OwnerUnavailable
        );
    }

    #[test]
    fn same_process_foreground_away_and_back_or_null_never_passes() {
        for (foreign, reason) in [
            (0, Continuity::WindowUnavailable),
            (20, Continuity::DifferentWindow),
        ] {
            let mut journal = Journal::new();
            journal.record(event(2, foreign));
            journal.record(event(3, 10));
            let evidence = journal.continuity(1, 3, 10, EXPECTED);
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
            journal.continuity(1, 3, 10, EXPECTED),
            Continuity::InvalidWindowEvent
        );
        journal.record(Event {
            object: -4,
            ..event(4, 10)
        });
        assert_eq!(
            journal.continuity(3, 4, 10, EXPECTED),
            Continuity::InvalidWindowEvent
        );
        journal.record(event(6, 10));
        assert_eq!(
            journal.continuity(4, 6, 10, EXPECTED),
            Continuity::MissingEntry
        );
        for revision in 7..=15 {
            journal.record(event(revision, 10));
        }
        assert_eq!(
            journal.continuity(6, 15, 10, EXPECTED),
            Continuity::InvalidInterval
        );
        assert_eq!(
            journal.continuity(5, 6, 10, EXPECTED),
            Continuity::MissingEntry
        );
        assert!(journal.continuity(7, 15, 10, EXPECTED).preserved());
        assert!(!journal.continuity(16, 15, 10, EXPECTED).preserved());
        assert!(!journal.continuity(0, 0, 10, EXPECTED).preserved());
        assert!(!journal.continuity(1, 1, 0, EXPECTED).preserved());
        assert!(
            !journal
                .continuity(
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
                .continuity(u64::MAX, u64::MAX, 10, EXPECTED)
                .preserved()
        );
    }
}
