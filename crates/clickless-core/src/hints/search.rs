//! Bounded, ephemeral accessible-name ranking. No OS calls, persistence,
//! wire extension, or input dispatch. Callers must establish permission and
//! protection status before reading names from a provider.
use super::MAX_TARGETS;
use super::snapshot::Candidate;
use std::collections::HashSet;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_QUERY_BYTES: usize = 128;

pub const MAX_TYPED_QUERY: usize = 24;
const MAX_HEX_DIGITS: usize = 6;

pub fn is_query_character(ch: char) -> bool {
    ch == ' '
        || ch.is_alphanumeric()
        || unicode_normalization::char::canonical_combining_class(ch) > 0
}

/// Explicit keyboard fallback. It cannot select a control or submit a
/// search. Keep digits and errors in the current modal editor only.
#[derive(Default)]
pub struct UnicodeEntry {
    digits: String,
    invalid: bool,
}

impl UnicodeEntry {
    pub fn digits(&self) -> &str {
        &self.digits
    }

    pub fn invalid(&self) -> bool {
        self.invalid
    }

    pub fn push(&mut self, key: char) {
        if key.is_ascii_hexdigit() && self.digits.len() < MAX_HEX_DIGITS {
            self.digits.push(key.to_ascii_lowercase());
            self.invalid = false;
        } else {
            self.invalid = true;
        }
    }

    pub fn backspace(&mut self) {
        self.digits.pop();
        self.invalid = false;
    }

    /// A malformed/unsafe scalar or overlong draft must leave the user's
    /// existing text intact. Appends one scalar at most, never a surrogate.
    pub fn insert_once(&mut self, draft: &mut String) -> bool {
        let scalar = u32::from_str_radix(&self.digits, 16)
            .ok()
            .and_then(char::from_u32)
            .filter(|ch| is_query_character(*ch))
            .filter(|_| !self.invalid && draft.chars().count() < MAX_TYPED_QUERY);
        if let Some(ch) = scalar {
            draft.push(ch);
            self.digits.clear();
            true
        } else {
            self.invalid = true;
            false
        }
    }
}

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
    OrderedWords,
    Initials,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchMatch {
    pub target_id: u64,
    pub quality: MatchQuality,
}

fn canonical_lower(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.nfc().flat_map(char::to_lowercase).nfc().collect()
}

/// Basic Latin diacritics are useful keyboard fallbacks, not equivalences
/// across scripts. Do not transliterate letters, remove variation selectors,
/// or silently strip marks from a non-Latin base.
fn latin_keyboard_fold(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut latin_base = false;
    for ch in text.nfd() {
        if latin_base && ('\u{0300}'..='\u{036f}').contains(&ch) && is_combining_mark(ch) {
            continue;
        }
        latin_base = ch.is_ascii_alphabetic();
        output.push(ch);
    }
    output
}

fn name_words(text: &str) -> impl Iterator<Item = &str> + Clone {
    text.split(|ch: char| !ch.is_alphanumeric() && !is_combining_mark(ch))
        .filter(|word| !word.is_empty())
}

/// A typed space marks a new word. Distinct name words must satisfy the
/// fragments from left to right; a single name word cannot satisfy both.
fn ordered_words(name: &str, query: &str) -> bool {
    let mut fragments = query.split_whitespace();
    let Some(first) = fragments.next() else {
        return false;
    };
    let Some(second) = fragments.next() else {
        return false;
    };
    let mut words = name_words(name);
    [first, second]
        .into_iter()
        .chain(fragments)
        .all(|fragment| words.any(|word| word.starts_with(fragment)))
}

/// Consecutive word initials, NOT an arbitrary fuzzy subsequence. Restrict
/// this shorthand to the physical keyboard alphabet to avoid surprising
/// cross-script matches. No single-letter expansion.
fn initials(name: &str, query: &str) -> bool {
    if query.len() < 2 || !query.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    let mut words = name_words(name);
    let q = query.as_bytes();
    while let Some(word) = words.next() {
        if word.as_bytes()[0] == q[0]
            && words
                .clone()
                .map(|w| w.as_bytes()[0])
                .take(q.len() - 1)
                .eq(q[1..].iter().copied())
        {
            return true;
        }
    }
    false
}

/// Remove the last query term (and trailing spaces), preserving the space
/// after any preceding term so the next keystroke starts its replacement.
pub fn erase_query_word(query: &mut String) {
    let without_padding = query.trim_end_matches(' ');
    let new_len = without_padding.rfind(' ').map_or(0, |i| i + 1);
    query.truncate(new_len);
}

fn match_quality(name: &str, query: &str) -> Option<MatchQuality> {
    if name == query {
        Some(MatchQuality::Exact)
    } else if name.starts_with(query) {
        Some(MatchQuality::Prefix)
    } else if name
        .split(|ch: char| !ch.is_alphanumeric() && !is_combining_mark(ch))
        .any(|word| word.starts_with(query))
    {
        Some(MatchQuality::WordPrefix)
    } else if name.contains(query) {
        Some(MatchQuality::Substring)
    } else if ordered_words(name, query) {
        Some(MatchQuality::OrderedWords)
    } else if initials(name, query) {
        Some(MatchQuality::Initials)
    } else {
        None
    }
}

fn rank_key(folded: bool, quality: MatchQuality) -> (bool, bool, MatchQuality) {
    (
        matches!(quality, MatchQuality::OrderedWords | MatchQuality::Initials),
        folded,
        quality,
    )
}

/// Returns only target IDs and quality, never the input names. Unknown
/// protection must be rejected by the provider before constructing an entry.
/// Canonical and case matches rank above optional ASCII keyboard fallbacks.
/// Ranking never grants selection or changes the original snapshot labels.
pub fn rank(entries: &[(Candidate, &str)], query: &str) -> Result<Vec<SearchMatch>, SearchError> {
    if entries.len() > MAX_TARGETS {
        return Err(SearchError::TooMany);
    }
    if query.len() > MAX_QUERY_BYTES {
        return Err(SearchError::QueryTooLong);
    }
    let query = canonical_lower(query.trim());
    let allow_fallback = query.is_ascii() && query.bytes().any(|ch| ch.is_ascii_alphabetic());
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
        let name = canonical_lower(name.trim());
        let matched = match_quality(&name, &query).map(|quality| rank_key(false, quality));
        let fallback = || {
            (allow_fallback && !name.is_ascii())
                .then(|| latin_keyboard_fold(&name))
                .and_then(|folded| match_quality(&folded, &query))
                .map(|quality| rank_key(true, quality))
        };
        // No accent-folding pass can outrank an ordinary direct match.
        // For shorthand, a folded literal can still be a better result.
        let best = match matched {
            Some(direct @ (false, _, _)) => Some(direct),
            Some(shorthand) => Some(fallback().map_or(shorthand, |key| key.min(shorthand))),
            None => fallback(),
        };
        if let Some(key @ (_, _, quality)) = best {
            matches.push((
                key,
                SearchMatch {
                    target_id: candidate.target.id,
                    quality,
                },
            ));
        }
    }
    matches.sort_unstable_by_key(|(key, m)| (*key, m.target_id));
    Ok(matches.into_iter().map(|(_, matched)| matched).collect())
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
    fn unicode_entry_inserts_one_bmp_or_supplementary_scalar_only() {
        let mut draft = String::from("t");
        let mut entry = UnicodeEntry::default();
        for key in "00E9".chars() {
            entry.push(key);
        }
        assert!(entry.insert_once(&mut draft));
        assert_eq!(draft, "t\u{00e9}");
        assert!(
            !entry.insert_once(&mut draft),
            "consumed text cannot be inserted twice"
        );
        entry.backspace();
        for key in "20000".chars() {
            entry.push(key);
        }
        assert!(entry.insert_once(&mut draft));
        assert_eq!(draft, "t\u{00e9}\u{20000}");
    }

    #[test]
    fn unicode_entry_rejects_controls_surrogates_overflow_and_unsafe_text() {
        for hex in [
            "", "0", "d800", "110000", "202e", "fe0f", "1f600", "0e9x", "00000e9",
        ] {
            let mut draft = String::from("unchanged");
            let mut entry = UnicodeEntry::default();
            for key in hex.chars() {
                entry.push(key);
            }
            assert!(
                !entry.insert_once(&mut draft),
                "unexpected valid input {hex}"
            );
            assert!(entry.invalid());
            assert_eq!(draft, "unchanged");
        }
        let mut full = "a".repeat(MAX_TYPED_QUERY);
        let mut entry = UnicodeEntry::default();
        for key in "00e9".chars() {
            entry.push(key);
        }
        assert!(!entry.insert_once(&mut full));
        assert_eq!(full.chars().count(), MAX_TYPED_QUERY);
    }

    #[test]
    fn ascii_keyboard_finds_accented_names_without_cross_script_folding() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        let entries = [
            (button(2), "te\u{301}st"),
            (button(1), "T\u{e9}st target"),
            (button(6), "Quick TEST"),
            (button(4), "T\u{0435}st"), // Cyrillic e is not a Latin accent.
            (button(5), "Test"),
            (candidate(9, SemanticRole::Edit, true), "T\u{e9}st Password"),
        ];
        let ids: Vec<_> = rank(&entries, "test")
            .unwrap()
            .into_iter()
            .map(|m| m.target_id)
            .collect();
        assert_eq!(ids, [5, 6, 2, 1]);
    }

    #[test]
    fn composed_and_decomposed_queries_are_equal_without_blanket_mark_removal() {
        let c = candidate(7, SemanticRole::Button, false);
        assert_eq!(
            rank(&[(c, "E\u{301}diter")], "\u{c9}diter").unwrap()[0].quality,
            MatchQuality::Exact
        );
        assert_eq!(
            rank(&[(c, "E\u{301}diter")], "e\u{301}diter").unwrap()[0].quality,
            MatchQuality::Exact
        );
        assert!(rank(&[(c, "Strasse")], "Stra\u{df}e").unwrap().is_empty());
        assert_eq!(latin_keyboard_fold("a\u{fe0f}"), "a\u{fe0f}");
        assert_eq!(latin_keyboard_fold("\u{430}\u{301}"), "\u{430}\u{301}");
    }

    #[test]
    fn ordered_word_fragments_and_initials_only_filter_candidates() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        let entries = [
            (button(1), "Open workspace settings"),
            (button(2), "Settings for workspace"),
            (button(3), "Workspace-setting defaults"),
            (button(4), "WS"),
            (button(5), "Common WSDL"),
            (button(6), "Workspaces"),
            (button(7), "Save as"),
            (button(8), "Save all as"),
        ];
        let ids = |q| {
            rank(&entries, q)
                .unwrap()
                .into_iter()
                .map(|m| m.target_id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids("wor set"), [1, 3]);
        assert_eq!(ids("ws"), [4, 5, 1, 3]);
        assert_eq!(ids("set wor"), [2]);
        assert_eq!(ids("sav  as"), [7, 8]);
        assert!(ids("wor wor").is_empty()); // cannot reuse a word
        assert!(ids("wd").is_empty()); // no arbitrary subsequences
        assert!(ids("wsa").is_empty()); // no nonadjacent initial jumps
    }

    #[test]
    fn abbreviation_keeps_the_name_and_script_boundaries() {
        let entries = [
            (
                candidate(9, SemanticRole::Button, true),
                "Edit résumé title",
            ),
            (candidate(8, SemanticRole::Edit, false), "Edit résumé title"),
            (
                candidate(7, SemanticRole::Button, false),
                "Edit résumé title",
            ),
            (
                candidate(1, SemanticRole::Button, false),
                "Edit rеsume title",
            ), // Cyrillic е
            (
                candidate(6, SemanticRole::Button, false),
                "Edit\nresume title",
            ),
        ];
        let ids = rank(&entries, "re ti")
            .unwrap()
            .into_iter()
            .map(|m| m.target_id)
            .collect::<Vec<_>>();
        assert_eq!(ids, [7]);
        let same = candidate(1, SemanticRole::Button, false);
        assert_eq!(
            rank(&[(same, "Open tab"), (same, "Open top")], "ot"),
            Err(SearchError::DuplicateTarget)
        );
    }

    #[test]
    fn accent_folded_literals_precede_shortcuts() {
        let entries = [
            (candidate(1, SemanticRole::Button, false), "Two steps"),
            (candidate(9, SemanticRole::Button, false), "Tś"),
        ];
        let hits = rank(&entries, "ts").unwrap();
        assert_eq!(
            hits,
            [
                SearchMatch {
                    target_id: 9,
                    quality: MatchQuality::Exact
                },
                SearchMatch {
                    target_id: 1,
                    quality: MatchQuality::Initials
                },
            ]
        );
    }

    #[test]
    fn word_correction_preserves_unicode_and_never_submits() {
        for (source, result) in [
            ("", ""),
            ("  ", ""),
            ("word", ""),
            ("wor wrong  ", "wor "),
            ("re\u{301}  名", "re\u{301}  "),
        ] {
            let mut draft = source.to_string();
            erase_query_word(&mut draft);
            assert_eq!(draft, result);
        }
    }

    #[test]
    fn abbreviations_respect_existing_bounds_and_deterministic_order() {
        let mut entries: Vec<_> = (1..=MAX_TARGETS)
            .rev()
            .map(|id| {
                (
                    candidate(id as u64, SemanticRole::Button, false),
                    "Open file dialog",
                )
            })
            .collect();
        let hits = rank(&entries, "of").unwrap();
        assert_eq!(hits.len(), MAX_TARGETS);
        assert!(hits.iter().all(|m| m.quality == MatchQuality::Initials));
        assert!(
            hits.windows(2)
                .all(|pair| pair[0].target_id < pair[1].target_id)
        );
        assert!(rank(&entries, "od").unwrap().is_empty()); // not adjacent initials
        assert_eq!(rank(&entries, "op di").unwrap().len(), MAX_TARGETS); // explicitly spaced skips words
        entries.push((
            candidate(1000, SemanticRole::Button, false),
            "Open file dialog",
        ));
        assert_eq!(rank(&entries, "of"), Err(SearchError::TooMany));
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
