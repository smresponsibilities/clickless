//! Semantic badge presentation. Geometry only: never a pointer destination.
use super::geometry::{intersection, place_badge};
use super::search::{MAX_TYPED_QUERY, QueryDraft, UnicodeEntry, is_query_character};
use super::{Hint, MAX_TARGETS};
use crate::backend::overlay::frame_bounds;
use crate::grid::{OverlayCell, OverlayFrame, Rect};

const MAX_PIXELS: i64 = 16_777_216;
const BADGE_SIZE: (i64, i64) = (64, 36);

/// A label in the overflow list is not an actionable badge. The runtime
/// must narrow the prefix until its target has a directly visible badge.
#[derive(Debug)]
pub struct SemanticFrame {
    frame: OverlayFrame,
    direct: Vec<u64>,
    overflow: Vec<String>,
}

impl SemanticFrame {
    pub fn frame(&self) -> &OverlayFrame {
        &self.frame
    }

    pub fn directly_visible(&self, target_id: u64) -> bool {
        self.direct.contains(&target_id)
    }

    pub fn overflow(&self) -> &[String] {
        &self.overflow
    }

    /// Focus is a presentation property, not a selection or pointer target.
    /// Direct badges are placed first; the status and overflow cells never focus.
    pub fn focus(&mut self, target_id: u64) -> bool {
        let Some(index) = self.direct.iter().position(|id| *id == target_id) else {
            return false;
        };
        self.frame.highlight = Some(self.frame.cells[index].rect);
        true
    }

    pub fn focused_target(&self) -> Option<u64> {
        let highlighted = self.frame.highlight?;
        self.direct
            .iter()
            .zip(&self.frame.cells)
            .find_map(|(id, cell)| (cell.rect == highlighted).then_some(*id))
    }

    /// Step through only directly rendered, ranked matches, wrapping in either
    /// direction. An overflow label, stale ID, or previous prefix is not a focus.
    pub fn step_ranked(&self, ranked: &[u64], backward: bool) -> Option<u64> {
        let current = self
            .focused_target()
            .and_then(|id| ranked.iter().position(|&ranked_id| ranked_id == id));
        if backward {
            let (before, from) = ranked.split_at(current.unwrap_or(0));
            before
                .iter()
                .rev()
                .chain(from.iter().rev())
                .copied()
                .find(|&id| self.directly_visible(id))
        } else {
            let (through, after) = ranked.split_at(current.map_or(0, |i| i + 1));
            after
                .iter()
                .chain(through)
                .copied()
                .find(|&id| self.directly_visible(id))
        }
    }
}

fn valid_monitor(rect: Rect) -> bool {
    rect.width > 0
        && rect.height > 0
        && i32::try_from(rect.x).is_ok()
        && i32::try_from(rect.y).is_ok()
        && rect
            .x
            .checked_add(rect.width)
            .is_some_and(|x| i32::try_from(x).is_ok())
        && rect
            .y
            .checked_add(rect.height)
            .is_some_and(|y| i32::try_from(y).is_ok())
}

fn badges(
    hints: &[&Hint],
    monitors: &[Rect],
    reserved: &[Rect],
) -> (Vec<OverlayCell>, Vec<u64>, Vec<String>) {
    let mut occupied = reserved.to_vec();
    let mut cells = Vec::new();
    let mut direct = Vec::new();
    let mut overflow = Vec::new();
    for hint in hints {
        let badge = monitors
            .iter()
            .filter(|monitor| {
                intersection(hint.target.bounds, **monitor) == Some(hint.target.bounds)
            })
            .find_map(|monitor| place_badge(hint.target.bounds, *monitor, BADGE_SIZE, &occupied));
        if let Some(rect) = badge {
            occupied.push(rect);
            cells.push(OverlayCell {
                rect,
                label: hint.label.clone(),
            });
            direct.push(hint.target.id);
        } else {
            overflow.push(hint.label.clone());
        }
    }
    (cells, direct, overflow)
}

/// Use the existing badge placement and rasterizer. A crowded presentation
/// gets an explicit overflow strip, not stacked or silently dropped labels.
/// No frame is returned if every visible label cannot be represented.
pub fn semantic_frame<'a>(
    hints: impl Iterator<Item = &'a Hint>,
    monitors: &[Rect],
    partial: bool,
) -> Result<SemanticFrame, &'static str> {
    semantic_frame_with_click(hints, monitors, partial, false)
}

/// The armed click frame reserves a status row before placing any labels.
/// A user must see the action mode before a label can dispatch a click.
pub fn semantic_frame_with_click<'a>(
    hints: impl Iterator<Item = &'a Hint>,
    monitors: &[Rect],
    partial: bool,
    click: bool,
) -> Result<SemanticFrame, &'static str> {
    let status = if click {
        Some(if partial {
            "click / partial / esc"
        } else {
            "click / enter: move / esc"
        })
    } else {
        None
    };
    semantic_frame_with_status(hints, monitors, partial, status)
}

pub fn semantic_frame_with_status<'a>(
    hints: impl Iterator<Item = &'a Hint>,
    monitors: &[Rect],
    partial: bool,
    mode_status: Option<&str>,
) -> Result<SemanticFrame, &'static str> {
    if monitors.is_empty() || monitors.len() > 64 || !monitors.iter().copied().all(valid_monitor) {
        return Err("Semantic display unavailable");
    }
    let hints: Vec<_> = hints.take(MAX_TARGETS + 1).collect();
    if hints.len() > MAX_TARGETS
        || hints.iter().any(|hint| {
            hint.label.is_empty()
                || hint.label.len() > 3
                || !hint.label.bytes().all(|key| super::ALPHABET.contains(&key))
                || !monitors.iter().any(|monitor| {
                    intersection(hint.target.bounds, *monitor) == Some(hint.target.bounds)
                })
        })
    {
        return Err("Invalid semantic presentation");
    }
    let (mut cells, mut direct, mut overflow) = badges(&hints, monitors, &[]);
    if !overflow.is_empty() || partial || hints.is_empty() || mode_status.is_some() {
        // A stable status strip on a real monitor. Reserve it before badge
        // placement so no text can cover a directly selectable badge.
        let monitor = monitors[0];
        let columns = (monitor.width / 64).min(12);
        if columns < 5 || monitor.height < 72 {
            return Err("Semantic display too small; use grid");
        }
        // Grow only as needed. Every iteration reserves more rows, so
        // even pathological layouts are bounded by MAX_TARGETS.
        let mut rows = overflow.len().div_ceil(columns as usize);
        let panel = loop {
            let height = 36 * (rows as i64 + 1);
            if height > monitor.height / 2 {
                return Err("Semantic display crowded; use grid");
            }
            let panel = Rect::new(monitor.x, monitor.y, columns * 64, height);
            (cells, direct, overflow) = badges(&hints, monitors, &[panel]);
            let required = overflow.len().div_ceil(columns as usize);
            if required <= rows {
                break panel;
            }
            rows = required;
        };
        let status = if hints.is_empty() {
            "no targets / esc"
        } else if let Some(status) = mode_status {
            status
        } else if partial {
            "partial / esc"
        } else {
            "crowded / esc"
        };
        cells.push(OverlayCell {
            rect: Rect::new(panel.x, panel.y, panel.width, 36),
            label: status.into(),
        });
        for (i, label) in overflow.iter().enumerate() {
            let i = i as i64;
            cells.push(OverlayCell {
                rect: Rect::new(
                    panel.x + (i % columns) * 64,
                    panel.y + (i / columns + 1) * 36,
                    64,
                    36,
                ),
                label: label.clone(),
            });
        }
    }
    let frame = OverlayFrame {
        level: 1,
        cells,
        highlight: None,
        pointer: None,
        help: None,
    };
    let bounds = frame_bounds(&frame).ok_or("Empty semantic presentation")?;
    if bounds
        .width
        .checked_mul(bounds.height)
        .is_none_or(|n| n > MAX_PIXELS)
    {
        return Err("Semantic surface too large; use grid");
    }
    Ok(SemanticFrame {
        frame,
        direct,
        overflow,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPanel {
    Edit,
    NoMatches,
    Pending,
    UnsupportedKey,
}

const QUERY_PREVIEW_WIDTH: usize = 43;

fn query_preview(query: &str) -> String {
    // Status text uses the existing deterministic ASCII bitmap renderer.
    // Represent each non-ASCII scalar faithfully as a complete U+ token;
    // keep the most recent text visible on even the smallest allowed width.
    let tokens: Vec<_> = query.chars().map(query_token).collect();
    let total: usize = tokens.iter().map(String::len).sum();
    if total <= QUERY_PREVIEW_WIDTH {
        return tokens.concat();
    }
    let mut width = 4;
    let start = tokens
        .iter()
        .rposition(|token| {
            width += token.len();
            width > QUERY_PREVIEW_WIDTH
        })
        .map_or(0, |i| i + 1);
    format!("... {}", tokens[start..].concat())
}

fn query_token(ch: char) -> String {
    if ch.is_ascii() {
        ch.to_string()
    } else {
        format!(" u+{:04x} ", ch as u32)
    }
}

/// Crop from both ends rather than hiding the caret; within the compact
/// renderer, every visible code-point token stays intact.
fn query_at_caret(draft: &QueryDraft) -> String {
    let (before, after) = draft.around_caret();
    let left: Vec<_> = before.chars().map(query_token).collect();
    let right: Vec<_> = after.chars().map(query_token).collect();
    if left.iter().chain(&right).map(String::len).sum::<usize>() < QUERY_PREVIEW_WIDTH {
        return format!("{}|{}", left.concat(), right.concat());
    }
    let (mut first, mut last) = (left.len(), 0);
    let mut space = QUERY_PREVIEW_WIDTH - 9; // caret and up to two ellipses
    loop {
        let (old_first, old_last) = (first, last);
        if first > 0 && left[first - 1].len() <= space {
            first -= 1;
            space -= left[first].len();
        }
        if last < right.len() && right[last].len() <= space {
            space -= right[last].len();
            last += 1;
        }
        if (first, last) == (old_first, old_last) {
            break;
        }
    }
    format!(
        "{}{}|{}{}",
        if first > 0 { "... " } else { "" },
        left[first..].concat(),
        right[..last].concat(),
        if last < right.len() { " ..." } else { "" },
    )
}

fn search_rows(
    monitors: &[Rect],
    title: &str,
    body: Option<(&str, &str)>,
) -> Result<SemanticFrame, &'static str> {
    let mut frame = semantic_frame(std::iter::empty(), monitors, false)?;
    let row = frame.frame.cells[0].rect;
    frame.frame.cells[0].label = title.into();
    if let Some((query, help)) = body {
        if monitors[0].height < 108 {
            return Err("Semantic display too short for search");
        }
        for (i, label) in [query, help].into_iter().enumerate() {
            frame.frame.cells.push(OverlayCell {
                rect: Rect::new(row.x, row.y + 36 * (i as i64 + 1), row.width, 36),
                label: label.into(),
            });
        }
    }
    Ok(frame)
}

/// Text drawn here is limited to the user's explicit in-memory query. The
/// frames never contain provider names or selectable targets.
pub fn search_frame(
    monitors: &[Rect],
    query: &str,
    panel: SearchPanel,
) -> Result<SemanticFrame, &'static str> {
    if query.len() > MAX_TYPED_QUERY * 4
        || query.chars().count() > MAX_TYPED_QUERY
        || !query.chars().all(is_query_character)
    {
        return Err("Invalid semantic query");
    }
    if panel == SearchPanel::Pending {
        return search_rows(monitors, "searching / esc", None);
    }
    let title = if panel == SearchPanel::NoMatches {
        "no matches"
    } else {
        "search by name / words or initials"
    };
    let help = if query.trim().is_empty() {
        "enter shows all / f3 unicode / esc"
    } else {
        "enter finds / f2 undo word / f3 unicode / esc"
    };
    let preview = if query.is_empty() {
        "type a name, e.g. open tab or ot".into()
    } else {
        query_preview(query)
    };
    search_rows(monitors, title, Some((&preview, help)))
}

/// The edit and retry frames are text-only, even when a caret is shown.
pub fn search_edit_frame(
    monitors: &[Rect],
    draft: &QueryDraft,
    panel: SearchPanel,
) -> Result<SemanticFrame, &'static str> {
    if panel == SearchPanel::Pending {
        return search_rows(monitors, "searching / esc", None);
    }
    let title = if panel == SearchPanel::UnsupportedKey {
        "no direct letter / f3 unicode"
    } else if panel == SearchPanel::NoMatches {
        "no matches"
    } else {
        "search / left right home end del"
    };
    let help = if draft.as_str().trim().is_empty() {
        "enter shows all / f3 unicode / esc"
    } else {
        "enter finds / f2 undo word / f3 unicode / esc"
    };
    let preview = if draft.as_str().is_empty() {
        "| try open tab or ot".into()
    } else {
        query_at_caret(draft)
    };
    search_rows(monitors, title, Some((&preview, help)))
}

/// Scalar entry has no badges: Enter can insert but not query/click.
pub fn unicode_entry_frame(
    monitors: &[Rect],
    entry: &UnicodeEntry,
) -> Result<SemanticFrame, &'static str> {
    let title = if entry.invalid() {
        "cannot insert / edit hex"
    } else {
        "unicode character"
    };
    let text = if entry.digits().is_empty() {
        "type up to six hex digits".to_owned()
    } else {
        format!("u+{}", entry.digits())
    };
    search_rows(
        monitors,
        title,
        Some((&text, "enter inserts / f3 returns / esc closes")),
    )
}

#[derive(Debug, Clone, Copy)]
pub enum SemanticStatus {
    Scanning,
    Empty,
    Unavailable,
}

/// Status-only frames contain no selectable target.
pub fn status_frame(
    monitors: &[Rect],
    status: SemanticStatus,
) -> Result<SemanticFrame, &'static str> {
    let mut frame = semantic_frame(std::iter::empty(), monitors, false)?;
    frame.frame.cells[0].label = match status {
        SemanticStatus::Scanning => "scanning / esc",
        SemanticStatus::Empty => "no targets / esc",
        SemanticStatus::Unavailable => "unavailable / esc",
    }
    .into();
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::{HintSession, Target};

    #[test]
    fn unsupported_native_key_keeps_the_draft_visible_and_has_no_selectable_target() {
        let mut draft = QueryDraft::default();
        assert!(draft.insert('é'));
        let frame = search_edit_frame(
            &[Rect::new(0, 0, 320, 240)],
            &draft,
            SearchPanel::UnsupportedKey,
        )
        .unwrap();
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .any(|cell| cell.label.contains("f3 unicode"))
        );
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .any(|cell| cell.label.contains("u+00e9"))
        );
        assert!(frame.direct.is_empty());
        assert!(frame.focused_target().is_none());
        assert_eq!(draft.as_str(), "é");
    }

    #[test]
    fn search_panels_have_no_targets_and_fit_small_negative_origin_monitor() {
        let monitor = Rect::new(-320, -108, 320, 108);
        let frame = search_frame(&[monitor], "tesx", SearchPanel::NoMatches).unwrap();
        assert!(!frame.directly_visible(1));
        assert!(frame.overflow().is_empty());
        assert_eq!(frame.frame().cells[0].label, "no matches");
        assert_eq!(frame.frame().cells[1].label, "tesx");
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .all(|cell| intersection(monitor, cell.rect) == Some(cell.rect)
                    && cell.label.len() * 6 + 4 <= cell.rect.width as usize)
        );
        // Exercise the same rasterizer as the Windows layered window,
        // rather than inferring that laid-out strings become pixels.
        let render = crate::backend::overlay::render_frame(frame.frame()).unwrap();
        assert_eq!(render.origin, (-320, -108));
        assert_eq!((render.width, render.height), (320, 108));
        for row in render.pixels.as_chunks::<{ 320 * 36 * 4 }>().0 {
            assert!(
                row.as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[3] == 255 && p[0] > 170)
            );
        }
        let pending = search_frame(&[monitor], "tesx", SearchPanel::Pending).unwrap();
        assert_eq!(pending.frame().cells.len(), 1);
        assert_eq!(pending.frame().cells[0].label, "searching / esc");
        assert!(search_frame(&[monitor], "\u{202e}", SearchPanel::Edit).is_err());
        assert!(search_frame(&[monitor], &"x".repeat(25), SearchPanel::Edit).is_err());
    }

    #[test]
    fn search_caret_is_visible_in_a_narrow_text_only_editor() {
        use crate::hints::search::QueryEdit::*;
        let monitor = Rect::new(-320, 0, 320, 108);
        let mut draft = QueryDraft::default();
        for ch in "test target".chars() {
            draft.insert(ch);
        }
        draft.edit(Start);
        draft.edit(Right);
        let frame = search_edit_frame(&[monitor], &draft, SearchPanel::Edit).unwrap();
        assert_eq!(frame.frame().cells[1].label, "t|est target");
        assert!(!frame.directly_visible(1));
        assert!(crate::backend::overlay::glyph_rows('|').is_some());
        crate::backend::overlay::render_frame(frame.frame()).unwrap();

        let mut long = QueryDraft::default();
        for _ in 0..MAX_TYPED_QUERY {
            long.insert('\u{20000}');
        }
        for _ in 0..12 {
            long.edit(Left);
        }
        let cropped = search_edit_frame(&[monitor], &long, SearchPanel::NoMatches).unwrap();
        let label = &cropped.frame().cells[1].label;
        assert!(label.starts_with("... ") && label.ends_with(" ..."));
        assert_eq!(label.matches('|').count(), 1);
        assert_eq!(
            label.matches("u+").count(),
            label.matches("u+20000").count()
        );
        assert!(label.len() * 6 + 4 <= 320);
        assert!(!cropped.directly_visible(1));
    }

    #[test]
    fn unicode_search_preview_keeps_whole_codepoints_narrow_and_visible() {
        let monitor = Rect::new(-320, 0, 320, 108);
        let mut entry = UnicodeEntry::default();
        for key in "00e9".chars() {
            entry.push(key);
        }
        let compose = unicode_entry_frame(&[monitor], &entry).unwrap();
        assert_eq!(compose.frame().cells[1].label, "u+00e9");
        assert!(compose.overflow().is_empty());
        assert!(!compose.directly_visible(1));
        let frame = search_frame(
            &[monitor],
            &"\u{20000}".repeat(MAX_TYPED_QUERY),
            SearchPanel::Edit,
        )
        .unwrap();
        let text = &frame.frame().cells[1].label;
        assert!(text.starts_with("... "));
        assert!(text.ends_with(" u+20000 "));
        assert!(text.len() <= QUERY_PREVIEW_WIDTH);
        assert!(!frame.directly_visible(1));
    }

    #[test]
    fn negative_monitor_origin_and_no_pointer_marker() {
        let monitor = Rect::new(-1280, -200, 1280, 720);
        let session = HintSession::new(
            1,
            vec![Target {
                id: 42,
                bounds: Rect::new(-1000, 10, 100, 30),
            }],
        )
        .unwrap();
        let presentation = semantic_frame(session.visible(), &[monitor], false).unwrap();
        assert!(presentation.directly_visible(42));
        assert!(presentation.overflow().is_empty());
        assert!(presentation.frame().pointer.is_none());
        assert_eq!(presentation.frame().cells[0].label, "a");
        let rect = presentation.frame().cells[0].rect;
        assert_eq!(intersection(rect, monitor), Some(rect));
    }

    #[test]
    fn armed_click_frame_has_explicit_status_and_selectable_badge() {
        let monitor = Rect::new(0, 0, 1280, 720);
        let session = HintSession::new(
            1,
            vec![Target {
                id: 42,
                bounds: Rect::new(500, 200, 100, 30),
            }],
        )
        .unwrap();
        let frame = semantic_frame_with_click(session.visible(), &[monitor], false, true).unwrap();
        assert!(frame.directly_visible(42));
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .any(|c| c.label == "click / enter: move / esc")
        );
    }

    #[test]
    fn crowded_labels_are_explicit_and_not_directly_selectable() {
        let monitor = Rect::new(0, 0, 1280, 720);
        let targets = (0..24)
            .map(|id| Target {
                id,
                bounds: Rect::new(500, 300, 20, 20),
            })
            .collect();
        let session = HintSession::new(1, targets).unwrap();
        let presentation = semantic_frame(session.visible(), &[monitor], false).unwrap();
        assert!(!presentation.overflow().is_empty());
        for hint in session.visible() {
            assert_eq!(
                presentation.directly_visible(hint.target.id),
                !presentation.overflow().contains(&hint.label)
            );
        }
        for (i, cell) in presentation.frame().cells.iter().enumerate() {
            assert!(
                presentation.frame().cells[i + 1..]
                    .iter()
                    .all(|other| intersection(cell.rect, other.rect).is_none())
            );
        }
    }

    #[test]
    fn ranked_focus_wraps_with_exact_badge_pixels_and_skips_overflow() {
        let monitor = Rect::new(0, 0, 1280, 720);
        let session = HintSession::new(
            1,
            (1..=24)
                .map(|id| Target {
                    id,
                    bounds: Rect::new(500, 300, 20, 20),
                })
                .collect(),
        )
        .unwrap();
        let mut frame = semantic_frame(session.visible(), &[monitor], false).unwrap();
        let hidden = session
            .visible()
            .find(|hint| !frame.directly_visible(hint.target.id))
            .unwrap()
            .target
            .id;
        let mut direct = session
            .visible()
            .filter(|hint| frame.directly_visible(hint.target.id));
        let first = direct.next().unwrap().target.id;
        let second = direct.next().unwrap().target.id;
        // Reverse the spatial rank and insert a hidden/unknown ID.
        let rank = [hidden, second, 9000, first];
        assert_eq!(frame.focused_target(), None);
        assert!(!frame.focus(hidden));
        assert_eq!(frame.step_ranked(&[hidden, 9000], false), None);
        assert_eq!(frame.step_ranked(&rank, false), Some(second));
        assert_eq!(frame.step_ranked(&rank, true), Some(first));
        assert!(frame.focus(second));
        assert_eq!(frame.focused_target(), Some(second));
        assert_eq!(frame.step_ranked(&rank, false), Some(first));
        assert!(frame.focus(first));
        assert_eq!(frame.step_ranked(&rank, false), Some(second));
        assert_eq!(frame.step_ranked(&rank, true), Some(second));
        let highlight = frame.frame().highlight.unwrap();
        let rendered = crate::backend::overlay::render_frame(frame.frame()).unwrap();
        let i = ((highlight.y - rendered.origin.1) * i64::from(rendered.width) + highlight.x
            - rendered.origin.0) as usize
            * 4;
        assert_eq!(&rendered.pixels[i..i + 4], &[64, 196, 255, 255]);
        assert!(frame.frame().pointer.is_none());

        let edit = search_frame(&[monitor], "target", SearchPanel::Edit).unwrap();
        assert_eq!(edit.step_ranked(&rank, false), None);
    }

    #[test]
    fn empty_partial_and_unusable_displays_have_explicit_outcomes() {
        let monitor = Rect::new(0, 0, 1280, 720);
        let empty = semantic_frame(std::iter::empty(), &[monitor], false).unwrap();
        assert_eq!(empty.frame().cells[0].label, "no targets / esc");
        assert!(semantic_frame(std::iter::empty(), &[], false).is_err());
        assert!(semantic_frame(std::iter::empty(), &[Rect::new(0, 0, 20, 20)], false).is_err());
    }
}
