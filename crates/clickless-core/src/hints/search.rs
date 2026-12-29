//! Bounded, ephemeral accessible-name ranking. No OS calls, persistence,
//! wire extension, or input dispatch. Callers must establish permission and
//! protection status before reading names from a provider.
use super::MAX_TARGETS;
use super::action::SemanticAction;
use super::snapshot::{Candidate, DiscoverySnapshot};
use std::collections::{HashMap, HashSet, VecDeque};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
use unicode_segmentation::UnicodeSegmentation;

pub const MAX_NAME_BYTES: usize = 256;
pub const MAX_QUERY_BYTES: usize = 128;

pub const MAX_TYPED_QUERY: usize = 24;
const MAX_HEX_DIGITS: usize = 6;
const MAX_QUERY_HISTORY: usize = 16;

/// A ranked result view, never an authorization to select or move.
pub const SEARCH_PAGE_SIZE: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTurn {
    Previous,
    Next,
    First,
    Last,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SearchPage {
    index: usize,
    single: bool,
}

/// Navigation either highlights a currently painted target or requests a
/// new page. A page request includes no target or activation authority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchStep {
    Focus(u64),
    Page(SearchPage),
}

impl SearchPage {
    pub fn is_single(self) -> bool {
        self.single
    }

    pub fn caption(
        self,
        count: usize,
        action: SemanticAction,
        focused: bool,
        partial: bool,
        follow: bool,
    ) -> Option<String> {
        let (page, pages) = self.position(count)?;
        (count > 1).then(|| {
            if follow {
                let key = if focused { "enter" } else { "tab" };
                let partial = if partial { " / partial" } else { "" };
                return format!(
                    "{} {page}/{pages} / {key}{arm} / follow f12{partial}",
                    action.label(),
                    arm = if focused && action == SemanticAction::Move {
                        " f1"
                    } else {
                        ""
                    },
                );
            }
            format!(
                "{} {page}/{pages} / {}{} / f3 {}{}{}",
                action.label(),
                if pages > 1 { "pg " } else { "" },
                if focused { "enter" } else { "tab" },
                if self.single { "all" } else { "one" },
                match (focused, action, partial) {
                    (true, SemanticAction::Move, true) => " / f1 left",
                    (true, SemanticAction::Move, false) => " / f1 left f2 dbl",
                    (true, SemanticAction::DoubleClick, false) => " / f2 move",
                    (true, SemanticAction::Click(crate::backend::Button::Left), false) =>
                        " / ctrl+enter",
                    _ => "",
                },
                if partial { " / partial" } else { "" },
            )
        })
    }

    fn page_size(self) -> usize {
        if self.single { 1 } else { SEARCH_PAGE_SIZE }
    }

    /// Change density around a visible rank witness, or the page's first
    /// rank when nothing was highlighted. This carries no focus or action.
    pub fn toggle_density(self, ranked: &[u64], focused: Option<u64>) -> Option<Self> {
        self.position(ranked.len())?;
        if ranked.len() < 2 {
            return None;
        }
        let page_start = self.index * self.page_size();
        let offset = match focused {
            Some(id) => self
                .visible(ranked)?
                .iter()
                .position(|&candidate| candidate == id)?,
            None => 0,
        };
        let mut next = Self {
            index: 0,
            single: !self.single,
        };
        next.index = (page_start + offset) / next.page_size();
        Some(next)
    }

    pub fn position(self, count: usize) -> Option<(usize, usize)> {
        let pages = count.div_ceil(self.page_size());
        (count <= MAX_TARGETS && self.index < pages).then_some((self.index + 1, pages))
    }

    pub fn visible(self, ranked: &[u64]) -> Option<&[u64]> {
        if ranked.is_empty() {
            return (self.index == 0).then_some(ranked);
        }
        self.position(ranked.len())?;
        let size = self.page_size();
        let start = self.index * size;
        Some(&ranked[start..(start + size).min(ranked.len())])
    }

    /// Walk the full ranked list while considering only the active page's
    /// painted badges. The next page must render before selecting its edge.
    pub fn navigate(
        self,
        ranked: &[u64],
        focused: Option<u64>,
        backward: bool,
        is_visible: impl Fn(u64) -> bool,
    ) -> Option<SearchStep> {
        let (_, pages) = self.position(ranked.len())?;
        let page = self.visible(ranked)?;
        let edge = || {
            if backward {
                page.iter().copied().rev().find(|&id| is_visible(id))
            } else {
                page.iter().copied().find(|&id| is_visible(id))
            }
        };
        let next = if let Some(focused) = focused {
            let pos = page
                .iter()
                .position(|&id| id == focused && is_visible(id))?;
            if backward {
                page[..pos].iter().copied().rev().find(|&id| is_visible(id))
            } else {
                page[pos + 1..].iter().copied().find(|&id| is_visible(id))
            }
        } else {
            edge()
        };
        if let Some(id) = next {
            return Some(SearchStep::Focus(id));
        }
        if pages == 1 {
            return edge().map(SearchStep::Focus);
        }
        let index = if backward {
            self.index.checked_sub(1).unwrap_or(pages - 1)
        } else {
            (self.index + 1) % pages
        };
        Some(SearchStep::Page(Self { index, ..self }))
    }

    pub fn turn(self, count: usize, direction: PageTurn) -> Option<Self> {
        let (_, pages) = self.position(count)?;
        let last = pages - 1;
        Some(Self {
            index: match direction {
                PageTurn::Previous => self.index.saturating_sub(1),
                PageTurn::Next => (self.index + 1).min(last),
                PageTurn::First => 0,
                PageTurn::Last => last,
            },
            ..self
        })
    }
}

pub fn is_query_character(ch: char) -> bool {
    ch == ' '
        || ch.is_alphanumeric()
        || unicode_normalization::char::canonical_combining_class(ch) > 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryEdit {
    Left,
    Right,
    Start,
    End,
    Delete,
    Undo,
    Redo,
}

struct QueryCheckpoint {
    text: String,
    caret: usize,
}

/// Ephemeral, bounded query text. The byte caret is always on a whole
/// extended grapheme boundary, including after an edit that joins clusters.
#[derive(Default)]
pub struct QueryDraft {
    text: String,
    caret: usize,
    // The combined stacks have at most MAX_QUERY_HISTORY checkpoints.
    // They belong only to this explicit search draft, not to a provider.
    undo: VecDeque<QueryCheckpoint>,
    redo: Vec<QueryCheckpoint>,
}

impl QueryDraft {
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn around_caret(&self) -> (&str, &str) {
        self.text.split_at(self.caret)
    }

    fn positions(&self) -> impl Iterator<Item = usize> + '_ {
        self.text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain(std::iter::once(self.text.len()))
    }

    fn left(&self) -> usize {
        self.positions()
            .take_while(|&i| i < self.caret)
            .last()
            .unwrap_or(0)
    }

    fn right(&self) -> usize {
        self.positions()
            .find(|&i| i > self.caret)
            .unwrap_or(self.text.len())
    }

    fn remember_edit(&mut self) {
        if self.undo.len() == MAX_QUERY_HISTORY {
            self.undo.pop_front();
        }
        self.undo.push_back(QueryCheckpoint {
            text: self.text.clone(),
            caret: self.caret,
        });
        self.redo.clear();
    }

    fn restore(&mut self, old: QueryCheckpoint) -> QueryCheckpoint {
        QueryCheckpoint {
            text: std::mem::replace(&mut self.text, old.text),
            caret: std::mem::replace(&mut self.caret, old.caret),
        }
    }

    pub fn insert(&mut self, ch: char) -> bool {
        if !is_query_character(ch) || self.text.chars().count() >= MAX_TYPED_QUERY {
            return false;
        }
        self.remember_edit();
        self.text.insert(self.caret, ch);
        let next = self.caret + ch.len_utf8();
        let caret = self
            .positions()
            .find(|&i| i >= next)
            .unwrap_or(self.text.len());
        self.caret = caret;
        true
    }

    fn erase_range(&mut self, start: usize, end: usize) {
        if start == end {
            return;
        }
        self.remember_edit();
        self.text.replace_range(start..end, "");
        let caret = self
            .positions()
            .take_while(|&i| i <= start)
            .last()
            .unwrap_or(0);
        self.caret = caret;
    }

    pub fn backspace(&mut self) {
        self.erase_range(self.left(), self.caret);
    }

    pub fn erase_word(&mut self) {
        let left = &self.text[..self.caret];
        self.erase_range(previous_word_boundary(left), self.caret);
    }

    /// Apply one explicitly accepted, locally reconstructed correction.
    pub fn apply_swap(&mut self, at: u8) -> bool {
        let Some(corrected) = swap_preview(&self.text, at) else {
            return false;
        };
        self.remember_edit();
        self.text = corrected;
        self.caret = self
            .text
            .char_indices()
            .nth(usize::from(at) + 2)
            .map_or(self.text.len(), |(byte, _)| byte);
        true
    }

    pub fn edit(&mut self, op: QueryEdit) {
        match op {
            QueryEdit::Left => self.caret = self.left(),
            QueryEdit::Right => self.caret = self.right(),
            QueryEdit::Start => self.caret = 0,
            QueryEdit::End => self.caret = self.text.len(),
            QueryEdit::Delete => self.erase_range(self.caret, self.right()),
            QueryEdit::Undo => {
                if let Some(previous) = self.undo.pop_back() {
                    let current = self.restore(previous);
                    self.redo.push(current);
                }
            }
            QueryEdit::Redo => {
                if let Some(restored) = self.redo.pop() {
                    let current = self.restore(restored);
                    self.undo.push_back(current);
                }
            }
        }
    }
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
        self.insert_validated(|ch| {
            if draft.chars().count() >= MAX_TYPED_QUERY {
                return false;
            }
            draft.push(ch);
            true
        })
    }

    pub fn insert_at_caret(&mut self, draft: &mut QueryDraft) -> bool {
        self.insert_validated(|ch| draft.insert(ch))
    }

    fn insert_validated(&mut self, insert: impl FnOnce(char) -> bool) -> bool {
        let scalar = u32::from_str_radix(&self.digits, 16)
            .ok()
            .and_then(char::from_u32)
            .filter(|ch| is_query_character(*ch))
            .filter(|_| !self.invalid);
        if scalar.is_some_and(insert) {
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

/// IDs are returned only for ordinary matches. A swap is a draft-edit
/// offer; its sole witness is used to check membership, never selection.
#[derive(Debug, PartialEq, Eq)]
pub enum SearchAnswer {
    Matches(Vec<u64>),
    Swap { at: u8, witness: u64 },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SwapAlphabet {
    PlainLatin,
    RussianCyrillic,
}

fn swap_alphabet(query: &str) -> Option<SwapAlphabet> {
    let mut letters = query.chars();
    let classify = |ch: char| match ch {
        'a'..='z' | 'A'..='Z' => Some(SwapAlphabet::PlainLatin),
        'А'..='я' | 'Ё' | 'ё' => Some(SwapAlphabet::RussianCyrillic),
        _ => None,
    };
    let first = classify(letters.next()?)?;
    ((4..=MAX_TYPED_QUERY).contains(&query.chars().count())
        && letters.all(|letter| classify(letter) == Some(first)))
    .then_some(first)
}

/// A peer may describe only a legal adjacent swap of user-supplied text.
/// The index is a scalar ordinal. For existing ASCII offers it is identical
/// to the original byte index; a mixed-alphabet or combining sequence has
/// no correction.
pub fn swap_preview(query: &str, at: u8) -> Option<String> {
    swap_alphabet(query)?;
    let left = usize::from(at);
    let mut letters: Vec<char> = query.chars().collect();
    if left + 1 >= letters.len()
        || letters[left]
            .to_lowercase()
            .eq(letters[left + 1].to_lowercase())
    {
        return None;
    }
    letters.swap(left, left + 1);
    Some(letters.into_iter().collect())
}

/// Admit a displayed edit offer only for an eligible witness in the
/// daemon's correlated complete snapshot, and never before checking the
/// proposed offset against this exact submitted draft.
pub fn attest_swap(snapshot: &DiscoverySnapshot, query: &str, at: u8, witness: u64) -> Option<u8> {
    if snapshot.truncated()
        || !snapshot.candidates().iter().any(|candidate| {
            candidate.target.id == witness && super::alias_book::can_label(candidate)
        })
    {
        return None;
    }
    swap_preview(query, at).map(|_| at)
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
    query.truncate(previous_word_boundary(query));
}

fn previous_word_boundary(text: &str) -> usize {
    text.trim_end_matches(' ').rfind(' ').map_or(0, |i| i + 1)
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

/// Normal ranking always wins. On a complete, otherwise empty search,
/// offer at most one adjacent transposition and one eligible target. The
/// corrected input must equal a whole accessible word, never a substring,
/// prefix or initials. Standard Latin accent fallback is allowed.
pub fn rank_or_offer(
    entries: &[(Candidate, &str)],
    query: &str,
    complete: bool,
) -> Result<SearchAnswer, SearchError> {
    let matches = rank(entries, query)?;
    let Some(alphabet) = swap_alphabet(query).filter(|_| matches.is_empty() && complete) else {
        return Ok(SearchAnswer::Matches(
            matches.into_iter().map(|m| m.target_id).collect(),
        ));
    };
    let swaps: HashMap<_, _> = (0..query.chars().count() - 1)
        .filter_map(|at| {
            let at = at as u8;
            swap_preview(query, at).map(|text| (canonical_lower(&text), at))
        })
        .collect();
    let mut answer = None;
    for (candidate, name) in entries {
        if !super::alias_book::can_label(candidate)
            || name.len() > MAX_NAME_BYTES
            || name.chars().any(char::is_control)
        {
            continue;
        }
        let name = canonical_lower(name);
        for word in name_words(&name) {
            let at = match alphabet {
                SwapAlphabet::PlainLatin if !word.is_ascii() => {
                    swaps.get(&latin_keyboard_fold(word))
                }
                _ => swaps.get(word),
            };
            if let Some(&at) = at {
                let witness = (at, candidate.target.id);
                if answer.is_some_and(|earlier| earlier != witness) {
                    return Ok(SearchAnswer::Matches(Vec::new()));
                }
                answer = Some(witness);
            }
        }
    }
    Ok(match answer {
        Some((at, witness)) => SearchAnswer::Swap { at, witness },
        None => SearchAnswer::Matches(Vec::new()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::Rect;
    use crate::hints::Target;
    use crate::hints::snapshot::{PointOrigin, SemanticRole};

    fn draft(s: &str) -> QueryDraft {
        let mut draft = QueryDraft::default();
        for ch in s.chars() {
            assert!(draft.insert(ch));
        }
        draft
    }

    #[test]
    fn undo_and_redo_restore_text_and_the_exact_grapheme_caret() {
        use QueryEdit::*;
        let mut d = draft("a\u{301}b");
        d.edit(Start);
        d.edit(Right);
        assert!(d.insert('x'));
        d.edit(Left);
        d.edit(Delete);
        assert_eq!(d.around_caret(), ("a\u{301}", "b"));
        d.edit(Undo);
        assert_eq!(d.around_caret(), ("a\u{301}", "xb"));
        d.edit(Redo);
        assert_eq!(d.around_caret(), ("a\u{301}", "b"));
    }

    #[test]
    fn no_op_edit_keeps_redo_but_a_new_text_change_branches_history() {
        use QueryEdit::*;
        let mut d = draft("one two");
        d.erase_word();
        assert_eq!(d.as_str(), "one ");
        d.edit(Undo);
        d.edit(End);
        d.edit(Delete);
        assert!(!d.insert('\u{202e}'));
        d.edit(Redo);
        assert_eq!(d.as_str(), "one ");
        d.edit(Undo);
        assert!(d.insert('x'));
        d.edit(Redo);
        assert_eq!(d.as_str(), "one twox");
    }

    #[test]
    fn query_history_caps_old_edits_without_losing_the_latest_redo() {
        use QueryEdit::*;
        let mut d = QueryDraft::default();
        for _ in 0..MAX_QUERY_HISTORY * 3 {
            assert!(d.insert('a'));
            d.backspace();
        }
        assert_eq!(d.undo.len(), MAX_QUERY_HISTORY);
        for _ in 0..MAX_QUERY_HISTORY {
            d.edit(Undo);
        }
        assert_eq!(d.redo.len(), MAX_QUERY_HISTORY);
        let before = d.as_str().to_owned();
        d.edit(Undo);
        assert_eq!(d.as_str(), before);
        for _ in 0..MAX_QUERY_HISTORY {
            d.edit(Redo);
        }
        assert!(d.as_str().is_empty());
        assert!(d.redo.is_empty());
        assert_eq!(d.undo.len(), MAX_QUERY_HISTORY);
    }

    #[test]
    fn accepting_a_hex_scalar_is_one_undoable_edit() {
        use QueryEdit::*;
        let mut d = draft("ab");
        d.edit(Left);
        let mut entry = UnicodeEntry::default();
        for ch in "e9".chars() {
            entry.push(ch);
        }
        assert!(entry.insert_at_caret(&mut d));
        assert_eq!(d.around_caret(), ("aé", "b"));
        d.edit(Undo);
        assert_eq!(d.around_caret(), ("a", "b"));
        d.edit(Redo);
        assert_eq!(d.around_caret(), ("aé", "b"));
    }

    #[test]
    fn ranked_navigation_walks_visible_edges_of_the_whole_query() {
        let ranked: Vec<_> = (1..=27).collect();
        let first = SearchPage::default();
        let middle = first.turn(ranked.len(), PageTurn::Next).unwrap();
        let last = first.turn(ranked.len(), PageTurn::Last).unwrap();
        let visible = |id| [2, 7, 10, 13, 19, 24, 26].contains(&id);
        assert_eq!(
            first.navigate(&ranked, None, false, visible),
            Some(SearchStep::Focus(2))
        );
        assert_eq!(
            first.navigate(&ranked, None, true, visible),
            Some(SearchStep::Focus(10))
        );
        assert_eq!(
            first.navigate(&ranked, Some(2), false, visible),
            Some(SearchStep::Focus(7))
        );
        assert_eq!(
            first.navigate(&ranked, Some(10), false, visible),
            Some(SearchStep::Page(middle))
        );
        assert_eq!(
            middle.navigate(&ranked, Some(13), true, visible),
            Some(SearchStep::Page(first))
        );
        assert_eq!(
            middle.navigate(&ranked, Some(24), false, visible),
            Some(SearchStep::Page(last))
        );
        assert_eq!(
            first.navigate(&ranked, Some(2), true, visible),
            Some(SearchStep::Page(last))
        );
        assert_eq!(
            last.navigate(&ranked, Some(26), false, visible),
            Some(SearchStep::Page(first))
        );
    }

    #[test]
    fn navigation_never_focuses_unpainted_or_cross_page_ids() {
        let ranked: Vec<_> = (1..=14).collect();
        let first = SearchPage::default();
        let last = first.turn(ranked.len(), PageTurn::Last).unwrap();
        assert_eq!(
            first.navigate(&ranked, None, false, |id| id > 12),
            Some(SearchStep::Page(last))
        );
        assert_eq!(first.navigate(&ranked, Some(1), false, |id| id == 3), None);
        assert_eq!(first.navigate(&ranked, Some(13), true, |_| true), None);
        assert_eq!(
            first.navigate(&ranked[..12], Some(3), false, |id| [2, 3].contains(&id)),
            Some(SearchStep::Focus(2))
        );
        assert_eq!(first.navigate(&ranked[..12], None, false, |_| false), None);
        assert_eq!(first.navigate(&[], None, false, |_| true), None);
    }

    #[test]
    fn full_capacity_stepping_remains_ranked_across_empty_and_crowded_pages() {
        let ranked: Vec<_> = (1..=MAX_TARGETS as u64).rev().collect();
        let visible = |id: u64| {
            let position = MAX_TARGETS - id as usize;
            (position / SEARCH_PAGE_SIZE) % 5 != 2 && position % 7 != 3
        };
        let forward: Vec<_> = ranked.iter().copied().filter(|&id| visible(id)).collect();
        for backward in [false, true] {
            let mut expected = forward.clone();
            if backward {
                expected.reverse();
            }
            expected.push(expected[0]);
            let mut page = SearchPage::default();
            if backward {
                page = page.turn(MAX_TARGETS, PageTurn::Last).unwrap();
            }
            let mut focus = None;
            let mut actual = Vec::new();
            for _ in 0..MAX_TARGETS * 2 {
                match page.navigate(&ranked, focus, backward, visible).unwrap() {
                    SearchStep::Focus(id) => focus = Some(id),
                    SearchStep::Page(next) => {
                        page = next;
                        let mut painted = page.visible(&ranked).unwrap().iter().copied();
                        focus = if backward {
                            painted.rev().find(|&id| visible(id))
                        } else {
                            painted.find(|&id| visible(id))
                        };
                    }
                }
                if let Some(id) = focus {
                    assert!(visible(id) && page.visible(&ranked).unwrap().contains(&id));
                    actual.push(id);
                    if actual.len() == expected.len() {
                        break;
                    }
                }
            }
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn changing_pages_clears_the_label_prefix_and_excludes_previous_targets() {
        use crate::grid::Rect;
        use crate::hints::{HintSession, Outcome, Target};

        let ranked: Vec<_> = (1..=29).collect();
        let targets = ranked
            .iter()
            .map(|&id| Target {
                id,
                bounds: Rect::new(id as i64 * 64, 10, 48, 20),
            })
            .collect();
        let mut hints = HintSession::new(1, targets).unwrap();
        let first = SearchPage::default();
        assert!(hints.filter(first.visible(&ranked).unwrap()));
        let old = hints.visible().next().unwrap().label.clone();
        assert_eq!(
            hints.press(old.chars().next().unwrap(), 1),
            Outcome::Pending
        );
        assert!(!hints.prefix().is_empty());

        let last = first.turn(ranked.len(), PageTurn::Last).unwrap();
        assert!(hints.filter(last.visible(&ranked).unwrap()));
        assert!(hints.prefix().is_empty());
        for ch in old.chars() {
            assert!(!matches!(hints.press(ch, 1), Outcome::Selected { .. }));
        }
        assert!(hints.filter(last.visible(&ranked).unwrap()));
        let fresh = hints.visible().next().unwrap().clone();
        let chosen = fresh
            .label
            .chars()
            .fold(Outcome::Pending, |_, ch| hints.press(ch, 1));
        assert_eq!(
            chosen,
            Outcome::Selected {
                generation: 1,
                target: fresh.target
            }
        );
    }

    #[test]
    fn dense_results_keep_rank_and_never_wrap_or_include_hidden_ids() {
        let ranked: Vec<_> = (1..=29).rev().collect();
        let first = SearchPage::default();
        assert_eq!(first.position(ranked.len()), Some((1, 3)));
        assert_eq!(first.visible(&ranked).unwrap(), &ranked[..12]);
        let second = first.turn(ranked.len(), PageTurn::Next).unwrap();
        assert_eq!(second.visible(&ranked).unwrap(), &ranked[12..24]);
        let last = second.turn(ranked.len(), PageTurn::Last).unwrap();
        assert_eq!(last.visible(&ranked).unwrap(), &ranked[24..]);
        assert_eq!(last.turn(ranked.len(), PageTurn::Next), Some(last));
        assert_eq!(last.turn(ranked.len(), PageTurn::First), Some(first));
        assert_eq!(first.turn(ranked.len(), PageTurn::Previous), Some(first));
        assert_eq!(last.visible(&[1, 2]), None);
        assert_eq!(first.position(MAX_TARGETS + 1), None);
    }

    #[test]
    fn one_at_a_time_keeps_rank_anchor_without_reusing_focus() {
        let ranked: Vec<_> = (1..=26).collect();
        let second = SearchPage::default()
            .turn(ranked.len(), PageTurn::Next)
            .unwrap();
        assert_eq!(second.visible(&ranked).unwrap(), &ranked[12..24]);
        let isolated = second.toggle_density(&ranked, Some(17)).unwrap();
        assert!(isolated.is_single());
        assert_eq!(isolated.position(ranked.len()), Some((17, 26)));
        assert_eq!(isolated.visible(&ranked), Some(&[17][..]));
        assert!(second.toggle_density(&ranked, Some(3)).is_none());
        assert_eq!(isolated.toggle_density(&ranked, None), Some(second));
        let SearchStep::Page(next) = isolated
            .navigate(&ranked, Some(17), false, |id| id == 17)
            .unwrap()
        else {
            panic!("one-at-a-time navigation must request another page");
        };
        assert!(next.is_single());
        assert_eq!(next.visible(&ranked), Some(&[18][..]));
        let tiny = SearchPage::default();
        assert!(tiny.toggle_density(&[1], None).is_none());
        assert!(tiny.toggle_density(&[], None).is_none());
    }

    #[test]
    fn densest_rank_caption_keeps_visible_action_and_density_controls_at_320_pixels() {
        use crate::backend::Button;
        let ranks: Vec<_> = (1..=MAX_TARGETS as u64).collect();
        let ordinary = SearchPage::default()
            .turn(ranks.len(), PageTurn::Last)
            .unwrap();
        let single = ordinary
            .toggle_density(&ranks, ranks.last().copied())
            .unwrap();
        for (page, cue) in [(ordinary, "f3 one"), (single, "f3 all")] {
            for action in [
                SemanticAction::Move,
                SemanticAction::Focus,
                SemanticAction::Click(Button::Middle),
                SemanticAction::Click(Button::Left),
                SemanticAction::DoubleClick,
            ] {
                let caption = page
                    .caption(ranks.len(), action, true, true, false)
                    .unwrap();
                assert!((caption.len() * 6 + 4) <= 320, "{caption}");
                assert!(caption.starts_with(action.label()));
                assert_eq!(caption.contains("f1 left"), action == SemanticAction::Move);
                assert!(
                    caption.contains(cue)
                        && caption.contains("pg enter")
                        && caption.ends_with("partial")
                );
                let complete = page
                    .caption(ranks.len(), action, true, false, false)
                    .unwrap();
                assert!((complete.len() * 6 + 4) <= 320, "{complete}");
                assert_eq!(
                    complete.contains("f2"),
                    matches!(action, SemanticAction::Move | SemanticAction::DoubleClick)
                );
                assert_eq!(
                    complete.contains("ctrl+enter"),
                    action == SemanticAction::Click(Button::Left)
                );
                for focused in [false, true] {
                    let follow = page
                        .caption(ranks.len(), action, focused, true, true)
                        .unwrap();
                    assert!((follow.len() * 6 + 4) <= 320, "{follow}");
                    assert!(follow.starts_with(action.label()));
                    assert!(follow.contains("follow f12") && follow.ends_with("partial"));
                    assert_eq!(follow.contains("enter"), focused);
                    assert_eq!(
                        follow.contains(" f1 /"),
                        focused && action == SemanticAction::Move
                    );
                }
            }
        }
    }

    #[test]
    fn caret_edits_inside_a_query_and_keeps_the_untouched_suffix() {
        use QueryEdit::*;
        let mut input = draft("texst target");
        input.edit(Start);
        input.edit(Right);
        input.edit(Right);
        input.edit(Delete);
        assert_eq!(input.around_caret(), ("te", "st target"));
        input.edit(End);
        for _ in 0..7 {
            input.edit(Left);
        }
        input.erase_word();
        assert_eq!(input.around_caret(), ("", " target"));
        for ch in "draft".chars() {
            input.insert(ch);
        }
        assert_eq!(input.as_str(), "draft target");
    }

    #[test]
    fn joining_or_removing_clusters_keeps_caret_on_a_valid_boundary() {
        use QueryEdit::*;
        let mut accented = draft("ce\u{0301}d");
        accented.edit(Left);
        assert_eq!(accented.around_caret(), ("ce\u{0301}", "d"));
        accented.edit(Left);
        assert_eq!(accented.around_caret(), ("c", "e\u{0301}d"));
        accented.edit(Delete);
        assert_eq!(accented.around_caret(), ("c", "d"));
        accented.backspace();
        assert_eq!(accented.around_caret(), ("", "d"));

        let mut hangul = draft("\u{1100}x\u{1161}");
        hangul.edit(Start);
        hangul.edit(Right);
        hangul.edit(Delete);
        assert_eq!(hangul.around_caret(), ("", "\u{1100}\u{1161}"));
        hangul.edit(Right);
        hangul.backspace();
        assert!(hangul.as_str().is_empty());
    }

    #[test]
    fn scalar_insertion_at_caret_cannot_exceed_bounds_or_admit_controls() {
        use QueryEdit::*;
        let mut draft = draft("caf menu");
        for _ in 0..5 {
            draft.edit(Left);
        }
        let mut entry = UnicodeEntry::default();
        for digit in "00e9".chars() {
            entry.push(digit);
        }
        assert!(entry.insert_at_caret(&mut draft));
        assert_eq!(draft.around_caret(), ("café", " menu"));
        assert!(!draft.insert('\u{202e}'));
        while draft.as_str().chars().count() < MAX_TYPED_QUERY {
            assert!(draft.insert('z'));
        }
        assert!(!draft.insert('q'));
        assert_eq!(draft.as_str().chars().count(), MAX_TYPED_QUERY);
    }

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
    fn undo_and_redo_keep_the_search_filters_for_protected_and_cross_script_names() {
        use QueryEdit::*;
        let entries = [
            (candidate(1, SemanticRole::Button, false), "Tést target"),
            (candidate(2, SemanticRole::Button, false), "Tеst decoy"),
            (candidate(3, SemanticRole::Edit, false), "tesx"),
            (candidate(4, SemanticRole::Button, true), "test"),
        ];
        let mut query = draft("tesx");
        query.backspace();
        assert!(query.insert('t'));
        for step in [Undo, Undo] {
            query.edit(step);
        }
        assert_eq!(query.as_str(), "tesx");
        assert!(rank(&entries, query.as_str()).unwrap().is_empty());
        for step in [Redo, Redo] {
            query.edit(step);
        }
        assert_eq!(query.as_str(), "test");
        let result = rank(&entries, query.as_str()).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].target_id, 1);
    }

    #[test]
    fn a_unique_swap_is_only_an_edit_offer_for_a_whole_eligible_word() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        let entries = [
            (button(1), "Tést target"),
            (button(2), "Tеst decoy"),
            (button(3), "Tester"),
            (candidate(4, SemanticRole::Edit, false), "Test"),
            (candidate(5, SemanticRole::Button, true), "Test"),
        ];
        assert_eq!(
            rank_or_offer(&entries, "tSet", true),
            Ok(SearchAnswer::Swap { at: 1, witness: 1 })
        );
        assert_eq!(
            rank_or_offer(&entries, "tset", false),
            Ok(SearchAnswer::Matches(vec![]))
        );
        assert_eq!(
            rank_or_offer(&entries, "tse", true),
            Ok(SearchAnswer::Matches(vec![]))
        );
        assert_eq!(
            rank_or_offer(&entries, "tset target", true),
            Ok(SearchAnswer::Matches(vec![]))
        );
        let mut draft = draft("tSet");
        assert!(draft.apply_swap(1));
        assert_eq!(draft.around_caret(), ("teS", "t"));
        draft.edit(QueryEdit::Undo);
        assert_eq!(draft.as_str(), "tSet");
        assert!(!draft.apply_swap(3));
        assert_eq!(draft.as_str(), "tSet");
    }

    #[test]
    fn russian_typo_offers_are_scalar_safe_private_and_never_cross_alphabets() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        let entries = [
            (button(1), "Тест окно"),
            (button(2), "Tect lookalike"),
            (button(3), "теcт mixed"),
            (candidate(4, SemanticRole::Button, true), "тсет"),
        ];
        assert_eq!(
            rank_or_offer(&entries, "тСет", true),
            Ok(SearchAnswer::Swap { at: 1, witness: 1 })
        );
        assert_eq!(
            rank_or_offer(&entries, "тсет", false),
            Ok(SearchAnswer::Matches(vec![]))
        );
        assert_eq!(
            rank_or_offer(
                &[(button(1), "Тест"), (button(2), "Тест ещё")],
                "тсет",
                true
            ),
            Ok(SearchAnswer::Matches(vec![]))
        );
        for unsupported in ["тcет", "тсе́т", "тсе т", "тсет2", "σητα"] {
            assert!(swap_preview(unsupported, 1).is_none(), "{unsupported}");
        }
        assert!(swap_preview("тсет", 6).is_none()); // UTF-8 byte offset, not a legal ordinal.
        let mut draft = draft("тСет");
        assert!(draft.apply_swap(1));
        assert_eq!(draft.around_caret(), ("теС", "т"));
        draft.edit(QueryEdit::Undo);
        assert_eq!(draft.as_str(), "тСет");
        assert_eq!(swap_preview("тсеё", 2).as_deref(), Some("тсёе"));
    }

    #[test]
    fn daemon_rejects_an_unseen_protected_stale_or_partial_swap_witness() {
        use crate::hints::snapshot::{CoordinateSpace, Monitor, WindowIdentity};
        let snapshot = DiscoverySnapshot::new(
            7,
            11,
            WindowIdentity {
                token: 1,
                process_id: 2,
                process_creation: 3,
                revision: 4,
            },
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(0, 0, 800, 600),
                scale_percent: 100,
            }],
            vec![
                candidate(1, SemanticRole::Button, false),
                candidate(2, SemanticRole::Button, true),
            ],
        )
        .unwrap();
        assert_eq!(attest_swap(&snapshot, "tset", 1, 1), Some(1));
        assert_eq!(attest_swap(&snapshot, "tset", 1, 2), None);
        assert_eq!(attest_swap(&snapshot, "tset", 1, 3), None);
        assert_eq!(attest_swap(&snapshot, "tes", 1, 1), None);
        assert_eq!(attest_swap(&snapshot, "tset", 4, 1), None);
        assert_eq!(
            attest_swap(&snapshot.with_truncated(true), "tset", 1, 1),
            None
        );
    }

    #[test]
    fn a_normal_match_or_uncertain_correction_never_produces_a_swap() {
        let button = |id| candidate(id, SemanticRole::Button, false);
        assert_eq!(
            rank_or_offer(&[(button(1), "Abcd"), (button(2), "Acbd")], "acbd", true),
            Ok(SearchAnswer::Matches(vec![2]))
        );
        assert_eq!(
            rank_or_offer(
                &[(button(1), "Test"), (button(2), "Test another")],
                "tset",
                true
            ),
            Ok(SearchAnswer::Matches(vec![]))
        );
        assert_eq!(
            rank_or_offer(&[(button(1), "Abdc"), (button(2), "Acbd")], "abcd", true),
            Ok(SearchAnswer::Matches(vec![]))
        );
        assert_eq!(
            rank_or_offer(
                &[(button(1), "Tester"), (button(2), "other test")],
                "tset",
                true
            ),
            Ok(SearchAnswer::Swap { at: 1, witness: 2 })
        );
        assert!(swap_preview("sétt", 1).is_none());
        assert!(swap_preview("ttest", 0).is_none());
        assert!(swap_preview("tset", 255).is_none());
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
    fn direct_cyrillic_draft_matches_same_script_and_keeps_name_eligibility() {
        let entries = [
            (candidate(1, SemanticRole::Button, false), "ТЕСТ"),
            (candidate(2, SemanticRole::Button, false), "Test"),
            (candidate(3, SemanticRole::Button, true), "тест"),
            (candidate(4, SemanticRole::Edit, false), "тест"),
            (candidate(5, SemanticRole::Button, false), "Теcт"), // Latin c.
        ];
        let mut query = draft("те");
        for ch in ['с', 'т'] {
            assert!(query.insert(ch));
        }
        assert_eq!(
            rank_or_offer(&entries, query.as_str(), true),
            Ok(SearchAnswer::Matches(vec![1]))
        );
        assert_eq!(
            rank_or_offer(&entries, "тестт", true),
            Ok(SearchAnswer::Matches(vec![]))
        );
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
