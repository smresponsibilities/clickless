//! Experimental, platform-independent element hint selection.
//! Does not scan a desktop, capture input, or dispatch clicks.
use crate::grid::Rect;
use std::collections::HashSet;

// Bounded, UI-independent lifecycle for asynchronous discovery. A caller
// owns the clock and invalidates scope on foreground, permission or display
// changes. The native provider must still revalidate at dispatch time.
pub mod action;
pub mod active_monitor_preview;
pub mod alias_book;
pub mod aliases;
pub mod allocator;
pub mod drag_preview;
pub mod geometry;
pub mod key_ownership;
pub mod lifecycle;
pub mod modifier_gate;
pub mod presentation;
pub mod scroll;
pub mod search;
pub mod search_policy;
pub mod search_witness;
pub mod snapshot;
pub mod wire;

const ALPHABET: &[u8] = b"asdfghjkl";
pub const MAX_TARGETS: usize = 729;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// Opaque identifier scoped to the provider's snapshot.
    pub id: u64,
    /// Validated, visible bounds in the existing overlay coordinate system.
    pub bounds: Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub target: Target,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    Empty,
    TooMany,
    InvalidBounds,
    DuplicateId,
    InvalidAlias,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pending,
    NoMatch,
    Selected { generation: u64, target: Target },
    Closed,
}

#[derive(Debug)]
pub struct HintSession {
    generation: u64,
    hints: Vec<Hint>,
    prefix: String,
    active: bool,
    filtered: Option<HashSet<u64>>,
}

impl HintSession {
    /// Provider must supply only enabled, actionable, visible elements in the
    /// active window. A new snapshot must have a new generation. Labels remain
    /// fixed during the session; selection is not permission to dispatch input.
    pub fn new(generation: u64, mut targets: Vec<Target>) -> Result<Self, BuildError> {
        if targets.is_empty() {
            return Err(BuildError::Empty);
        }
        if targets.len() > MAX_TARGETS {
            return Err(BuildError::TooMany);
        }
        let mut ids = HashSet::new();
        for target in &targets {
            let r = target.bounds;
            if r.width <= 0
                || r.height <= 0
                || r.x.checked_add(r.width).is_none()
                || r.y.checked_add(r.height).is_none()
            {
                return Err(BuildError::InvalidBounds);
            }
            if !ids.insert(target.id) {
                return Err(BuildError::DuplicateId);
            }
        }
        targets.sort_unstable_by_key(|t| (t.bounds.y, t.bounds.x, t.id));
        let mut width = 1;
        let mut capacity = ALPHABET.len();
        while capacity < targets.len() {
            width += 1;
            capacity *= ALPHABET.len();
        }
        let hints = targets
            .into_iter()
            .enumerate()
            .map(|(mut index, target)| {
                let mut label = vec![ALPHABET[0]; width];
                for digit in label.iter_mut().rev() {
                    *digit = ALPHABET[index % ALPHABET.len()];
                    index /= ALPHABET.len();
                }
                Hint {
                    target,
                    label: String::from_utf8(label).expect("ASCII alphabet"),
                }
            })
            .collect();
        Ok(Self {
            generation,
            hints,
            prefix: String::new(),
            active: true,
            filtered: None,
        })
    }

    /// Experimental mixed-length labels, in deterministic spatial order.
    /// Retains the same validated target set and immutable session labels.
    pub fn new_ergonomic(generation: u64, targets: Vec<Target>) -> Result<Self, BuildError> {
        let mut session = Self::new(generation, targets)?;
        let labels = allocator::labels(session.hints.len())?;
        for (hint, label) in session.hints.iter_mut().zip(labels) {
            hint.label = label;
        }
        Ok(session)
    }

    /// An explicitly opened saved-label board contains only independently
    /// resolved candidates; never transfer a typed prefix from another board.
    pub(crate) fn saved_labels(
        generation: u64,
        targets: Vec<Target>,
        reservations: &[(u64, &str)],
    ) -> Result<Self, BuildError> {
        if targets.len() != reservations.len() {
            return Err(BuildError::InvalidAlias);
        }
        let mut session = Self::new(generation, targets)?;
        let ids: Vec<_> = session.hints.iter().map(|hint| hint.target.id).collect();
        let assigned =
            aliases::allocate(&ids, reservations).map_err(|_| BuildError::InvalidAlias)?;
        for hint in &mut session.hints {
            hint.label.clone_from(&assigned[&hint.target.id]);
        }
        Ok(session)
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn visible(&self) -> impl Iterator<Item = &Hint> {
        self.hints.iter().filter(move |h| {
            self.active
                && h.label.starts_with(&self.prefix)
                && self
                    .filtered
                    .as_ref()
                    .is_none_or(|ids| ids.contains(&h.target.id))
        })
    }

    /// Keep the immutable labels; a search can only narrow the current
    /// snapshot. Unknown or duplicate IDs invalidate the request.
    pub fn filter(&mut self, ids: &[u64]) -> bool {
        if !self.active || ids.len() > self.hints.len() {
            return false;
        }
        let set: HashSet<_> = ids.iter().copied().collect();
        if set.len() != ids.len()
            || self
                .hints
                .iter()
                .filter(|h| set.contains(&h.target.id))
                .count()
                != set.len()
        {
            return false;
        }
        self.prefix.clear();
        self.filtered = Some(set);
        true
    }

    /// Call on cancel, focus change, permission loss, or snapshot invalidation.
    pub fn cancel(&mut self) {
        self.active = false;
        self.prefix.clear();
    }

    pub fn backspace(&mut self) -> Outcome {
        if !self.active {
            return Outcome::Closed;
        }
        self.prefix.pop();
        Outcome::Pending
    }

    /// A fresh non-repeating key press only. Hook integration must separately
    /// balance consumed press/release events and handle cancellation.
    pub fn press(&mut self, key: char, generation: u64) -> Outcome {
        if !self.active || generation != self.generation {
            self.cancel();
            return Outcome::Closed;
        }
        if !key.is_ascii() || !ALPHABET.contains(&(key as u8)) {
            return Outcome::NoMatch;
        }
        self.prefix.push(key);
        let exact = self
            .hints
            .iter()
            .find(|h| {
                h.label == self.prefix
                    && self
                        .filtered
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&h.target.id))
            })
            .map(|h| h.target);
        if let Some(target) = exact {
            self.cancel();
            return Outcome::Selected { generation, target };
        }
        if self.visible().next().is_none() {
            self.prefix.pop();
            return Outcome::NoMatch;
        }
        Outcome::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(n: usize) -> Vec<Target> {
        (0..n)
            .map(|i| Target {
                id: i as u64,
                bounds: Rect::new(i as i64 * 20 - 200, -50, 15, 15),
            })
            .collect()
    }

    #[test]
    fn dense_filter_accepts_only_the_existing_semantic_target_set() {
        let candidates: Vec<_> = (1..=MAX_TARGETS as u64)
            .map(|id| Target {
                id,
                bounds: Rect::new(id as i64 * 2, 1, 1, 1),
            })
            .collect();
        let mut session = HintSession::new_ergonomic(1, candidates).unwrap();
        let reverse: Vec<_> = (1..=MAX_TARGETS as u64).rev().collect();
        assert!(session.filter(&reverse));
        assert_eq!(session.visible().count(), MAX_TARGETS);
        assert!(!session.filter(&[1, 1]));
        assert!(!session.filter(&[1, MAX_TARGETS as u64 + 1]));
        assert!(session.filter(&[1, 4, 100, 729]));
        assert_eq!(
            session.visible().map(|h| h.target.id).collect::<Vec<_>>(),
            [1, 4, 100, 729]
        );
    }

    #[test]
    fn labels_are_unique_prefix_free_and_capacity_bounded() {
        for n in [1, 9, 10, 81, 82, MAX_TARGETS] {
            let session = HintSession::new(1, targets(n)).unwrap();
            let labels: Vec<_> = session.visible().map(|h| h.label.as_str()).collect();
            assert_eq!(labels.len(), n);
            assert_eq!(labels.iter().copied().collect::<HashSet<_>>().len(), n);
            assert!(labels.iter().all(|l| l.len() == labels[0].len()));
        }
        assert_eq!(
            HintSession::new(1, targets(MAX_TARGETS + 1)).unwrap_err(),
            BuildError::TooMany
        );
    }

    #[test]
    fn sorting_is_independent_of_provider_iteration_order() {
        let a = targets(10);
        let mut b = a.clone();
        b.reverse();
        let first = HintSession::new(1, a).unwrap();
        let second = HintSession::new(1, b).unwrap();
        assert_eq!(
            first.visible().collect::<Vec<_>>(),
            second.visible().collect::<Vec<_>>()
        );
    }

    #[test]
    fn narrowing_backspace_and_one_shot_selection() {
        let mut session = HintSession::new(7, targets(10)).unwrap();
        assert_eq!(session.press('a', 7), Outcome::Pending);
        assert_eq!(session.visible().count(), 9);
        assert_eq!(session.backspace(), Outcome::Pending);
        assert_eq!(session.visible().count(), 10);
        assert_eq!(session.press('s', 7), Outcome::Pending);
        assert_eq!(session.press('s', 7), Outcome::NoMatch);
        assert_eq!(session.prefix(), "s");
        assert_eq!(
            session.press('a', 7),
            Outcome::Selected {
                generation: 7,
                target: targets(10)[9],
            }
        );
        assert_eq!(session.visible().count(), 0);
        assert_eq!(session.press('a', 7), Outcome::Closed);
    }

    #[test]
    fn search_keeps_original_labels_and_rejects_hidden_targets() {
        let mut session = HintSession::new(7, targets(3)).unwrap();
        assert!(!session.filter(&[1, 1]));
        assert!(!session.filter(&[99]));
        assert!(session.filter(&[2]));
        assert_eq!(
            session
                .visible()
                .map(|h| h.label.as_str())
                .collect::<Vec<_>>(),
            ["d"]
        );
        assert_eq!(session.press('a', 7), Outcome::NoMatch);
        assert_eq!(session.press('s', 7), Outcome::NoMatch);
        assert_eq!(
            session.press('d', 7),
            Outcome::Selected {
                generation: 7,
                target: targets(3)[2],
            }
        );
        assert_eq!(session.press('d', 7), Outcome::Closed);
    }

    #[test]
    fn stale_generation_and_cancel_never_select() {
        let mut session = HintSession::new(7, targets(1)).unwrap();
        assert_eq!(session.press('a', 8), Outcome::Closed);
        assert_eq!(session.press('a', 7), Outcome::Closed);
        let mut session = HintSession::new(7, targets(1)).unwrap();
        session.cancel();
        assert_eq!(session.press('a', 7), Outcome::Closed);
    }

    #[test]
    fn invalid_and_duplicate_provider_records_are_rejected() {
        assert_eq!(HintSession::new(1, vec![]).unwrap_err(), BuildError::Empty);
        let mut invalid = targets(2);
        invalid[0].bounds.width = 0;
        assert_eq!(
            HintSession::new(1, invalid).unwrap_err(),
            BuildError::InvalidBounds
        );
        let mut invalid = targets(1);
        invalid[0].bounds.x = i64::MAX;
        assert_eq!(
            HintSession::new(1, invalid).unwrap_err(),
            BuildError::InvalidBounds
        );
        let mut duplicates = targets(2);
        duplicates[1].id = duplicates[0].id;
        assert_eq!(
            HintSession::new(1, duplicates).unwrap_err(),
            BuildError::DuplicateId
        );
    }
}
