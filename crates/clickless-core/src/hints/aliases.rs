//! Validate explicit aliases and allocate labels without prefix collisions.
//! This module accepts session-local resolved target IDs only. Persistent
//! identity resolution, storage, and editing belong outside the allocator.
use super::{ALPHABET, MAX_TARGETS};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasError {
    TooMany,
    DuplicateTarget,
    UnknownTarget,
    InvalidLabel,
    Conflict,
    Exhausted,
}

fn conflicts(a: &str, b: &str) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Use explicit aliases first. Fill remaining targets with deterministic
/// three-letter labels, excluding every prefix-conflicting reservation.
/// Never silently truncate or override an alias when capacity is exhausted.
pub fn allocate(
    target_ids: &[u64],
    aliases: &[(u64, &str)],
) -> Result<BTreeMap<u64, String>, AliasError> {
    if target_ids.len() > MAX_TARGETS || aliases.len() > MAX_TARGETS {
        return Err(AliasError::TooMany);
    }
    let ids: BTreeSet<_> = target_ids.iter().copied().collect();
    if ids.len() != target_ids.len() {
        return Err(AliasError::DuplicateTarget);
    }
    let mut labels = BTreeMap::<u64, String>::new();
    for &(id, label) in aliases {
        if !ids.contains(&id) {
            return Err(AliasError::UnknownTarget);
        }
        if label.is_empty() || label.len() > 3 || !label.bytes().all(|b| ALPHABET.contains(&b)) {
            return Err(AliasError::InvalidLabel);
        }
        if labels.contains_key(&id) || labels.values().any(|other| conflicts(label, other)) {
            return Err(AliasError::Conflict);
        }
        labels.insert(id, label.to_owned());
    }
    let mut pool = (0..MAX_TARGETS).map(|mut n| {
        let mut bytes = [ALPHABET[0]; 3];
        for digit in bytes.iter_mut().rev() {
            *digit = ALPHABET[n % ALPHABET.len()];
            n /= ALPHABET.len();
        }
        String::from_utf8(bytes.to_vec()).expect("ASCII alphabet")
    });
    for id in ids {
        if labels.contains_key(&id) {
            continue;
        }
        let label = pool
            .find(|candidate| !labels.values().any(|other| conflicts(candidate, other)))
            .ok_or(AliasError::Exhausted)?;
        labels.insert(id, label);
    }
    Ok(labels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_labels_remain_stable_and_prefix_free() {
        let first = allocate(&[3, 2, 1], &[(2, "a")]).unwrap();
        let reordered = allocate(&[1, 3, 2], &[(2, "a")]).unwrap();
        assert_eq!(first, reordered);
        assert_eq!(first[&2], "a");
        for (id, label) in &first {
            for (other_id, other_label) in &first {
                if id != other_id {
                    assert!(!conflicts(label, other_label));
                }
            }
        }
    }

    #[test]
    fn rejects_duplicate_conflicting_or_invalid_reservations() {
        assert_eq!(
            allocate(&[1, 2], &[(1, "a"), (2, "as")]),
            Err(AliasError::Conflict)
        );
        assert_eq!(
            allocate(&[1, 2], &[(1, "a"), (1, "s")]),
            Err(AliasError::Conflict)
        );
        assert_eq!(
            allocate(&[1], &[(2, "a")]),
            Err(AliasError::UnknownTarget)
        );
        assert_eq!(
            allocate(&[1], &[(1, "X")]),
            Err(AliasError::InvalidLabel)
        );
    }

    #[test]
    fn full_capacity_and_exhaustion_are_explicit() {
        let ids: Vec<_> = (0..MAX_TARGETS as u64).collect();
        assert_eq!(allocate(&ids, &[]).unwrap().len(), MAX_TARGETS);
        assert_eq!(
            allocate(&ids, &[(0, "a")]),
            Err(AliasError::Exhausted)
        );
    }
}
