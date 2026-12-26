//! A bounded receipt-only history of foreground notifications. Ordinary
//! discovery and every pre-dispatch check still invalidate on any revision.

const LIMIT: usize = 8;
const WINDOW_OBJECT: i32 = 0; // OBJID_WINDOW
const SELF_CHILD: i32 = 0; // CHILDID_SELF

#[derive(Clone, Copy)]
pub(super) struct Event {
    pub(super) revision: u64,
    pub(super) hwnd: usize,
    pub(super) thread: u32,
    pub(super) object: i32,
    pub(super) child: i32,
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
    pub(super) fn same_scope(&self, start: u64, end: u64, hwnd: usize, thread: u32) -> bool {
        if hwnd == 0
            || thread == 0
            || start == 0
            || end == u64::MAX
            || !end
                .checked_sub(start)
                .is_some_and(|span| span <= LIMIT as u64)
        {
            return false;
        }
        ((start + 1)..=end).all(|revision| {
            self.events[revision as usize % LIMIT].is_some_and(|event| {
                event.revision == revision
                    && event.hwnd == hwnd
                    && event.thread == thread
                    && event.object == WINDOW_OBJECT
                    && event.child == SELF_CHILD
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(revision: u64, hwnd: usize) -> Event {
        Event {
            revision,
            hwnd,
            thread: 23,
            object: 0,
            child: 0,
        }
    }

    #[test]
    fn only_known_same_window_notifications_allow_terminal_receipt() {
        let mut journal = Journal::new();
        assert!(journal.same_scope(1, 1, 10, 23));
        journal.record(event(2, 10));
        journal.record(event(3, 10));
        assert!(journal.same_scope(1, 3, 10, 23));
        assert!(!journal.same_scope(1, 3, 10, 24));
    }

    #[test]
    fn away_and_back_or_null_never_authorizes_old_receipt() {
        for foreign in [0, 20] {
            let mut journal = Journal::new();
            journal.record(event(2, foreign));
            journal.record(event(3, 10));
            assert!(!journal.same_scope(1, 3, 10, 23));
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
        assert!(!journal.same_scope(1, 3, 10, 23));
        journal.record(Event {
            object: -4,
            ..event(4, 10)
        });
        assert!(!journal.same_scope(3, 4, 10, 23));
        journal.record(event(6, 10));
        assert!(!journal.same_scope(4, 6, 10, 23));
        for revision in 7..=15 {
            journal.record(event(revision, 10));
        }
        assert!(!journal.same_scope(6, 15, 10, 23));
        assert!(!journal.same_scope(5, 6, 10, 23));
        assert!(journal.same_scope(7, 15, 10, 23));
        assert!(!journal.same_scope(16, 15, 10, 23));
        assert!(!journal.same_scope(0, 0, 10, 23));
        assert!(!journal.same_scope(1, 1, 0, 23));
        assert!(!journal.same_scope(1, 1, 10, 0));
        assert!(!journal.same_scope(u64::MAX, u64::MAX, 10, 23));
    }
}
