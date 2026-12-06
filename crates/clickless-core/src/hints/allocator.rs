//! Bounded prefix-free experimental address allocation.
use super::{ALPHABET, BuildError, MAX_TARGETS};

// Basic home-row hand alternation; this is a heuristic, not a measured
// ergonomic ranking. Actual keyboard-layout support remains a platform task.
fn effort(code: &[u8]) -> (usize, usize, usize) {
    let hand = |key: u8| matches!(key, b'h' | b'j' | b'k' | b'l');
    let repeats = code.windows(2).filter(|pair| pair[0] == pair[1]).count();
    let same_hand = code
        .windows(2)
        .filter(|pair| hand(pair[0]) == hand(pair[1]))
        .count();
    (code.len(), repeats, same_hand)
}

/// Expand a shallow leaf until there are exactly count leaves. Unexpanded
/// leaves remain short; no returned code is a prefix of another. Spatial
/// priority is assigned by the caller; never change codes during selection.
pub fn labels(count: usize) -> Result<Vec<String>, BuildError> {
    if count == 0 {
        return Err(BuildError::Empty);
    }
    if count > MAX_TARGETS {
        return Err(BuildError::TooMany);
    }
    let mut leaves: Vec<Vec<u8>> = ALPHABET
        .iter()
        .take(count)
        .map(|key| vec![*key])
        .collect();
    while leaves.len() < count {
        // Prefer expanding a shallow, less comfortable leaf. Reverse
        // index gives deterministic ties while preserving earlier keys.
        let index = (0..leaves.len())
            .min_by_key(|&i| {
                let (len, repeat, same) = effort(&leaves[i]);
                (len, usize::MAX - repeat, usize::MAX - same, usize::MAX - i)
            })
            .expect("nonempty tree");
        let prefix = leaves.remove(index);
        let children = (count - leaves.len()).min(ALPHABET.len());
        for key in ALPHABET.iter().take(children) {
            let mut next = prefix.clone();
            next.push(*key);
            leaves.push(next);
        }
    }
    leaves.sort_by(|a, b| effort(a).cmp(&effort(b)).then_with(|| a.cmp(b)));
    // Keep the single-target legacy label 'a'.
    Ok(leaves
        .into_iter()
        .map(|code| String::from_utf8(code).expect("ASCII alphabet"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_supported_capacity_is_prefix_free_and_bounded() {
        for count in 1..=MAX_TARGETS {
            let mut codes = labels(count).unwrap();
            assert_eq!(codes.len(), count);
            assert!(codes.iter().all(|c| {
                !c.is_empty()
                    && c.len() <= 3
                    && c.bytes().all(|key| ALPHABET.contains(&key))
            }));
            codes.sort_unstable();
            assert!(codes.windows(2).all(|p| !p[1].starts_with(&p[0])));
        }
    }

    #[test]
    fn preserves_short_codes_when_possible() {
        let codes = labels(10).unwrap();
        assert_eq!(codes.iter().filter(|c| c.len() == 1).count(), 8);
        assert_eq!(codes, labels(10).unwrap());
        assert_eq!(labels(0), Err(BuildError::Empty));
        assert_eq!(labels(MAX_TARGETS + 1), Err(BuildError::TooMany));
    }
}
