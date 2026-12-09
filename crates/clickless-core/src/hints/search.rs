//! Bounded, ephemeral accessible-name ranking. No OS calls, persistence,
//! wire extension, or input dispatch. Callers must establish permission and
//! protection status before reading names from a provider.
use super::MAX_TARGETS;
use super::snapshot::Candidate;
use std::collections::HashSet;

pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_QUERY_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    TooMany,
    DuplicateTarget,
    QueryTooLong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchQuality {
    Exact,
    Prefix,
    WordPrefix,
    Substring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub target_id: u64,
    pub quality: MatchQuality,
}

/// Returns only target IDs and quality, never the input names. Unknown
/// protection must be rejected by the provider before constructing an entry.
/// Matching is Unicode lowercase, not locale-specific normalization.
pub fn rank(
    entries: &[(Candidate, &str)],
    query: &str,
) -> Result<Vec<SearchMatch>, SearchError> {
    if entries.len() > MAX_TARGETS {
        return Err(SearchError::TooMany);
    }
    if query.len() > MAX_QUERY_BYTES {
        return Err(SearchError::QueryTooLong);
    }
    let query = query.trim().to_lowercase();
    let mut seen = HashSet::new();
    let mut matches = Vec::new();
    for (candidate, name) in entries {
        if !seen.insert(candidate.target.id) {
            return Err(SearchError::DuplicateTarget);
        }
        if query.is_empty()
            || candidate.prohibits_future_name_index()
            || name.len() > MAX_NAME_BYTES
            || name.chars().any(char::is_control)
        {
            continue;
        }
        let name = name.trim().to_lowercase();
        let quality = if name == query {
            MatchQuality::Exact
        } else if name.starts_with(&query) {
            MatchQuality::Prefix
        } else if name
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word.starts_with(&query))
        {
            MatchQuality::WordPrefix
        } else if name.contains(&query) {
            MatchQuality::Substring
        } else {
            continue;
        };
        matches.push(SearchMatch {
            target_id: candidate.target.id,
            quality,
        });
    }
    matches.sort_unstable_by_key(|m| (m.quality, m.target_id));
    Ok(matches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rect;
    use crate::hints::Target;
    use crate::hints::snapshot::{PointOrigin, SemanticRole};

    fn candidate(id: u64, role: SemanticRole, protected: bool) -> Candidate {
        Candidate {
            target: Target {
                id,
                bounds: Rect::new(0, 0, 20, 20),
            },
            point: (10, 10),
            point_origin: PointOrigin::ProviderPoint,
            role,
            is_password: protected,
        }
    }

    #[test]
    fn ranks_exact_prefix_word_and_substring() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        let entries = [
            (button(4), "Autosave"),
            (button(3), "Quick save"),
            (button(2), "Save as"),
            (button(1), "SAVE"),
            (button(9), "Cancel"),
        ];
        let ids: Vec<_> = rank(&entries, "save")
            .unwrap()
            .into_iter()
            .map(|m| m.target_id)
            .collect();
        assert_eq!(ids, [1, 2, 3, 4]);
    }

    #[test]
    fn excludes_protected_roles_and_unbounded_names() {
        let long = "x".repeat(MAX_NAME_BYTES + 1);
        let entries = [
            (candidate(1, SemanticRole::Edit, false), "secret"),
            (candidate(2, SemanticRole::Button, true), "secret"),
            (candidate(3, SemanticRole::Document, false), "secret"),
            (candidate(4, SemanticRole::ComboBox, false), "secret"),
            (candidate(5, SemanticRole::Button, false), long.as_str()),
        ];
        assert!(rank(&entries, "secret").unwrap().is_empty());
        assert!(rank(&entries, "x").unwrap().is_empty());
    }

    #[test]
    fn handles_unicode_and_empty_query() {
        let entries = [(candidate(1, SemanticRole::Button, false), "Éditer")];
        assert_eq!(rank(&entries, "éD").unwrap()[0].target_id, 1);
        assert!(rank(&entries, " ").unwrap().is_empty());
        assert_eq!(
            rank(&entries, &"x".repeat(MAX_QUERY_BYTES + 1)),
            Err(SearchError::QueryTooLong)
        );
    }

    #[test]
    fn rejects_ambiguous_duplicate_id() {
        let c = candidate(1, SemanticRole::Button, false);
        assert_eq!(
            rank(&[(c, "A"), (c, "B")], "a"),
            Err(SearchError::DuplicateTarget)
        );
    }
}
