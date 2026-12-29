//! Semantic badge presentation. Geometry only: never a pointer destination.
use super::geometry::{intersection, place_badge_with};
use super::search::{MAX_TYPED_QUERY, QueryDraft, UnicodeEntry, is_query_character, swap_preview};
use super::snapshot::{Candidate, SemanticRole};
use super::{Hint, MAX_TARGETS};
use crate::backend::overlay::{LABEL_RGB, PANEL_RGB, RenderTarget, frame_bounds};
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
    native_query: Option<NativeQuery>,
    numbered_scroll: [Option<u64>; 10],
}

/// Presentation-only text from the user's explicit F7 draft. It cannot
/// produce labels or enter a provider, selection, or diagnostics.
pub struct NativeQuery {
    rect: Rect,
    text: String,
}

impl std::fmt::Debug for NativeQuery {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("NativeQuery")
            .field("rect", &self.rect)
            .finish_non_exhaustive()
    }
}

impl NativeQuery {
    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replace only an opaque, inset query row with a proved grayscale
    /// coverage mask. Validate the entire mask before changing a pixel.
    /// Reject ClearType color fringing, blank/missing text, stale geometry,
    /// out-of-bounds bytes and forged sizes without losing the raster fallback.
    pub fn apply_grayscale_mask(&self, target: &mut RenderTarget, pixels: &[u8]) -> bool {
        let Some((left, top, width, height)) = self.pixel_geometry(target) else {
            return false;
        };
        let grayscale = |px: &[u8; 4]| px[0] == px[1] && px[0] == px[2];
        if pixels.len() != width * height * 4
            || !pixels.as_chunks::<4>().0.iter().all(grayscale)
            || !pixels.as_chunks::<4>().0.iter().any(|px| px[0] >= 128)
        {
            return false;
        }
        let blend = |lo: u8, hi: u8, coverage: u16| {
            ((u16::from(lo) * (255 - coverage) + u16::from(hi) * coverage + 127) / 255) as u8
        };
        let stride = target.width as usize * 4;
        let row_start = |row| (top + row) * stride + left * 4;
        if (0..height).any(|row| {
            let start = row_start(row);
            target.pixels[start..start + width * 4]
                .as_chunks::<4>()
                .0
                .iter()
                .any(|px| px[3] != 255)
        }) {
            return false;
        }
        for (row, mask) in pixels.chunks_exact(width * 4).enumerate() {
            let start = row_start(row);
            let dest = &mut target.pixels[start..start + width * 4];
            for (to, from) in dest
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(mask.as_chunks::<4>().0)
            {
                let coverage = u16::from(from[0]); // The GDI alpha byte is unspecified.
                to.copy_from_slice(&[
                    blend(PANEL_RGB.2, LABEL_RGB.2, coverage),
                    blend(PANEL_RGB.1, LABEL_RGB.1, coverage),
                    blend(PANEL_RGB.0, LABEL_RGB.0, coverage),
                    255,
                ]);
            }
        }
        true
    }

    fn pixel_geometry(&self, target: &RenderTarget) -> Option<(usize, usize, usize, usize)> {
        let left = usize::try_from(self.rect.x.checked_sub(target.origin.0)?).ok()?;
        let top = usize::try_from(self.rect.y.checked_sub(target.origin.1)?).ok()?;
        let width = usize::try_from(self.rect.width).ok()?;
        let height = usize::try_from(self.rect.height).ok()?;
        let w = target.width as usize;
        let h = target.height as usize;
        (width > 0
            && width <= 768
            && height > 0
            && height <= 36
            && left.checked_add(width)? <= w
            && top.checked_add(height)? <= h
            && w.checked_mul(h)?.checked_mul(4)? == target.pixels.len())
        .then_some((left, top, width, height))
    }
}

impl SemanticFrame {
    pub fn frame(&self) -> &OverlayFrame {
        &self.frame
    }

    pub fn native_query(&self) -> Option<&NativeQuery> {
        self.native_query.as_ref()
    }

    pub fn directly_visible(&self, target_id: u64) -> bool {
        self.direct.contains(&target_id)
    }

    /// Decorate only directly painted badges in the current spatial order.
    /// Keeping overflow rows unnumbered prevents hidden target selection.
    pub fn number_scroll_stops(&mut self) {
        let mut stops: Vec<_> = self
            .direct
            .iter()
            .zip(&self.frame.cells)
            .enumerate()
            .map(|(index, (&id, cell))| (cell.rect.y, cell.rect.x, id, index))
            .collect();
        stops.sort_unstable();
        for (rank, &(_, _, id, index)) in stops.iter().take(10).enumerate() {
            let digit = super::scroll::scroll_digit_at(rank).expect("at most ten scroll stops");
            self.numbered_scroll[rank] = Some(id);
            let label = &mut self.frame.cells[index].label;
            label.clear();
            label.push(char::from(digit));
        }
    }

    pub fn scroll_stop_for_digit(&self, digit: u8) -> Option<u64> {
        super::scroll::scroll_digit_index(digit)
            .and_then(|index| self.numbered_scroll[index])
            .filter(|id| self.directly_visible(*id))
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

    /// Traverse scroll badges in painted top-to-bottom, left-to-right
    /// order. Status, overflow cells and unpainted targets are not stops.
    pub fn step_spatial(&self, backward: bool) -> Option<u64> {
        let stops = self
            .direct
            .iter()
            .zip(&self.frame.cells)
            .map(|(&id, cell)| (cell.rect.y, cell.rect.x, id));
        let focused = self.focused_target();
        let here = stops.clone().find(|&(_, _, id)| Some(id) == focused);
        if backward {
            stops
                .clone()
                .filter(|stop| here.is_none_or(|here| *stop < here))
                .max()
                .or_else(|| stops.max())
                .map(|(_, _, id)| id)
        } else {
            stops
                .clone()
                .filter(|stop| here.is_none_or(|here| *stop > here))
                .min()
                .or_else(|| stops.min())
                .map(|(_, _, id)| id)
        }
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

const INDEXED_LAYOUT_MIN_TARGETS: usize = 150;
const MAX_BADGE_TILE_SLOTS: usize = 32_768;

enum OccupiedBadges {
    Linear(Vec<Rect>),
    Tiled(BadgeTiles),
}

struct TileEntry {
    rectangle: usize,
    next: usize,
}

struct BadgeTiles {
    left: i64,
    top: i64,
    columns: usize,
    heads: Vec<usize>,
    entries: Vec<TileEntry>,
    rectangles: Vec<Rect>,
    complete: bool,
}

// Match the fixed badge size. Each placed badge touches at most four
// tiles, including at negative desktop origins. A tile hit is only a
// broad-phase test; always check real geometric overlap.
fn badge_tiles(badge: Rect) -> impl Iterator<Item = (i64, i64)> {
    let (w, h) = BADGE_SIZE;
    let left = badge.x.div_euclid(w);
    let right = badge.x.saturating_add(w - 1).div_euclid(w);
    let top = badge.y.div_euclid(h);
    let bottom = badge.y.saturating_add(h - 1).div_euclid(h);
    (top..=bottom).flat_map(move |y| (left..=right).map(move |x| (x, y)))
}

impl BadgeTiles {
    fn new(monitors: &[Rect], expected: usize) -> Option<Self> {
        let (w, h) = BADGE_SIZE;
        let left = monitors.iter().map(|r| r.x.div_euclid(w)).min()?;
        let top = monitors.iter().map(|r| r.y.div_euclid(h)).min()?;
        let right = monitors
            .iter()
            .map(|r| r.x.saturating_add(r.width - 1).div_euclid(w))
            .max()?;
        let bottom = monitors
            .iter()
            .map(|r| r.y.saturating_add(r.height - 1).div_euclid(h))
            .max()?;
        let columns = usize::try_from(right.checked_sub(left)?.checked_add(1)?).ok()?;
        let rows = usize::try_from(bottom.checked_sub(top)?.checked_add(1)?).ok()?;
        let slots = columns.checked_mul(rows)?;
        if !(1..=MAX_BADGE_TILE_SLOTS).contains(&slots) {
            return None; // Unusually wide or gapped desktops stay linear.
        }
        Some(Self {
            left,
            top,
            columns,
            // Entry zero is the end of a bin. The pool avoids allocating a
            // Vec per tile while keeping the exact original rectangles.
            heads: vec![0; slots],
            entries: vec![TileEntry {
                rectangle: 0,
                next: 0,
            }],
            rectangles: Vec::with_capacity(expected),
            complete: true,
        })
    }

    fn slot(&self, x: i64, y: i64) -> Option<usize> {
        let dx = usize::try_from(x.checked_sub(self.left)?).ok()?;
        let dy = usize::try_from(y.checked_sub(self.top)?).ok()?;
        if dx >= self.columns {
            return None;
        }
        let slot = dy.checked_mul(self.columns)?.checked_add(dx)?;
        (slot < self.heads.len()).then_some(slot)
    }

    fn overlaps(&self, badge: Rect) -> bool {
        let overlaps = |other: &Rect| intersection(badge, *other).is_some();
        if !self.complete {
            return self.rectangles.iter().any(overlaps);
        }
        for (x, y) in badge_tiles(badge) {
            let Some(slot) = self.slot(x, y) else {
                return self.rectangles.iter().any(overlaps);
            };
            let mut id = self.heads[slot];
            while id != 0 {
                let entry = &self.entries[id];
                if overlaps(&self.rectangles[entry.rectangle]) {
                    return true;
                }
                id = entry.next;
            }
        }
        false
    }

    fn add(&mut self, badge: Rect) {
        let index = self.rectangles.len();
        self.rectangles.push(badge);
        if self.complete {
            for (x, y) in badge_tiles(badge) {
                let Some(slot) = self.slot(x, y) else {
                    self.complete = false;
                    return;
                };
                self.entries.push(TileEntry {
                    rectangle: index,
                    next: self.heads[slot],
                });
                self.heads[slot] = self.entries.len() - 1;
            }
        }
    }
}

impl OccupiedBadges {
    fn new(indexed: bool, expected: usize, monitors: &[Rect]) -> Self {
        if indexed && let Some(tiles) = BadgeTiles::new(monitors, expected) {
            Self::Tiled(tiles)
        } else {
            Self::Linear(Vec::with_capacity(expected))
        }
    }

    fn overlaps(&self, badge: Rect) -> bool {
        match self {
            Self::Linear(rects) => rects
                .iter()
                .any(|other| intersection(badge, *other).is_some()),
            Self::Tiled(tiles) => tiles.overlaps(badge),
        }
    }

    fn add(&mut self, badge: Rect) {
        debug_assert_eq!((badge.width, badge.height), BADGE_SIZE);
        match self {
            Self::Linear(rects) => rects.push(badge),
            Self::Tiled(tiles) => tiles.add(badge),
        }
    }
}

fn badges(
    hints: &[&Hint],
    monitors: &[Rect],
    reserved: &[Rect],
) -> (Vec<OverlayCell>, Vec<u64>, Vec<String>) {
    badges_with_strategy(
        hints,
        monitors,
        reserved,
        hints.len() >= INDEXED_LAYOUT_MIN_TARGETS,
    )
}

fn badges_with_strategy(
    hints: &[&Hint],
    monitors: &[Rect],
    reserved: &[Rect],
    indexed: bool,
) -> (Vec<OverlayCell>, Vec<u64>, Vec<String>) {
    let mut occupied = OccupiedBadges::new(indexed, hints.len(), monitors);
    let mut cells = Vec::new();
    let mut direct = Vec::new();
    let mut overflow = Vec::new();
    for hint in hints {
        let badge = monitors
            .iter()
            .filter(|monitor| {
                intersection(hint.target.bounds, **monitor) == Some(hint.target.bounds)
            })
            .find_map(|monitor| {
                place_badge_with(hint.target.bounds, *monitor, BADGE_SIZE, |test| {
                    reserved
                        .iter()
                        .any(|panel| intersection(test, *panel).is_some())
                        || occupied.overlaps(test)
                })
            });
        if let Some(rect) = badge {
            occupied.add(rect);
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
        native_query: None,
        numbered_scroll: [None; 10],
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPanel {
    Edit,
    NoMatches,
    Pending,
    UnsupportedKey,
    OfferSwap(u8),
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

/// A read-only tooltip for a label already visible in the current board.
/// Only the closed role enum and protection bit may reach the panel.
pub fn label_tutor_frame(
    monitors: &[Rect],
    candidate: Candidate,
) -> Result<SemanticFrame, &'static str> {
    if !candidate.has_ordinary_layout() {
        return Err("Tutor requires an ordinary label");
    }
    let category = if candidate.is_password {
        "protected field"
    } else {
        match candidate.role {
            SemanticRole::Button => "button",
            SemanticRole::Link => "link",
            SemanticRole::Toggle => "toggle",
            SemanticRole::ComboBox => "choice",
            SemanticRole::MenuItem => "menu item",
            SemanticRole::Tab => "tab",
            SemanticRole::ListItem => "list item",
            SemanticRole::TreeItem => "tree item",
            SemanticRole::Edit => "text field",
            SemanticRole::Document => "document",
            SemanticRole::Other => return Err("Tutor requires a recognized role"),
        }
    };
    search_rows(
        monitors,
        "label tutor / read only",
        Some((category, "f3 returns to labels / esc cancels")),
    )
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
    if let SearchPanel::OfferSwap(at) = panel {
        let corrected = swap_preview(draft.as_str(), at).ok_or("Invalid semantic swap offer")?;
        if !corrected.is_ascii() {
            let preview = query_preview(&corrected);
            let mut frame = search_rows(
                monitors,
                "possible swap / f10 labels / esc",
                Some((&preview, "tab edits draft / then enter")),
            )?;
            let row = frame.frame.cells[1].rect;
            frame.native_query = Some(NativeQuery {
                rect: Rect::new(row.x + 2, row.y + 1, row.width - 4, row.height - 2),
                text: corrected,
            });
            return Ok(frame);
        }
        let help = format!("tab uses {corrected} / then enter");
        return search_rows(
            monitors,
            "possible swap / f10 labels / esc",
            Some((&query_at_caret(draft), &help)),
        );
    }
    let title = if panel == SearchPanel::UnsupportedKey {
        "no direct letter / f10 labels / esc"
    } else if panel == SearchPanel::NoMatches {
        "no matches / f10 labels / esc"
    } else {
        "search / f10 labels / esc"
    };
    let help = if draft.as_str().trim().is_empty() {
        "enter shows all / f4 undo f5 redo / f3 unicode"
    } else {
        "enter finds / f4 undo f5 redo / f2 word f3 unicode"
    };
    let preview = if draft.as_str().is_empty() {
        "| try open tab or ot".into()
    } else {
        query_at_caret(draft)
    };
    let mut frame = search_rows(monitors, title, Some((&preview, help)))?;
    // A bounded left-to-right first version. Never substitute complex
    // scripts or supplementary characters with unproven fallback glyphs.
    // Their existing code-point preview remains available.
    let allow_simple = |ch: char| {
        ch.is_ascii()
            || matches!(ch, '\u{00c0}'..='\u{024f}' | '\u{0300}'..='\u{052f}' | '\u{1e00}'..='\u{1eff}')
    };
    if !draft.as_str().is_ascii() && draft.as_str().chars().all(allow_simple) {
        let (before, after) = draft.around_caret();
        let row = frame.frame.cells[1].rect;
        frame.native_query = Some(NativeQuery {
            rect: Rect::new(row.x + 2, row.y + 1, row.width - 4, row.height - 2),
            text: format!("{before}|{after}"),
        });
    }
    Ok(frame)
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
        Some((&text, "enter inserts / f3 edit / f10 labels / esc")),
    )
}

#[derive(Debug, Clone, Copy)]
pub enum SemanticStatus {
    Scanning,
    Empty,
    Unavailable,
    SecondClickStopped,
    SearchChanged,
    SearchExcluded,
    SearchPolicyUnavailable,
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
        SemanticStatus::SecondClickStopped => "second click stopped / esc",
        SemanticStatus::SearchChanged => "result changed / reopen hints",
        SemanticStatus::SearchExcluded => "name search excluded / labels still work",
        SemanticStatus::SearchPolicyUnavailable => {
            "name search unavailable / check privacy settings"
        }
    }
    .into();
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hints::{HintSession, Target, search::QueryEdit};

    #[test]
    fn label_tutor_only_discloses_role_or_protection_and_never_targets() {
        use crate::hints::{Target, snapshot::PointOrigin};
        let monitor = Rect::new(0, 0, 640, 320);
        let mut candidate = Candidate {
            target: Target {
                id: 912,
                bounds: Rect::new(111, 115, 42, 25),
            },
            point: (128, 128),
            point_origin: PointOrigin::NeedsProviderPoint,
            role: SemanticRole::Button,
            is_password: false,
        };
        for (role, title) in [
            (SemanticRole::Button, "button"),
            (SemanticRole::Link, "link"),
            (SemanticRole::Edit, "text field"),
        ] {
            candidate.role = role;
            let frame = label_tutor_frame(&[monitor], candidate).unwrap();
            assert_eq!(frame.frame().cells[1].label, title);
            assert!(frame.direct.is_empty());
            assert!(!frame.directly_visible(candidate.target.id));
            assert!(frame.native_query.is_none());
        }
        candidate.is_password = true;
        let protected = label_tutor_frame(&[monitor], candidate).unwrap();
        assert_eq!(protected.frame().cells[1].label, "protected field");
        assert!(protected.direct.is_empty());
        candidate.role = SemanticRole::Other;
        assert!(label_tutor_frame(&[monitor], candidate).is_err());
        candidate.role = SemanticRole::Button;
        candidate.point_origin = PointOrigin::InferredCenter;
        assert!(label_tutor_frame(&[monitor], candidate).is_err());
    }

    #[test]
    fn settled_search_routes_to_labels_without_painting_dispatchable_badges() {
        let monitor = Rect::new(0, 0, 800, 320);
        let mut draft = QueryDraft::default();
        for letter in "wrold".chars() {
            draft.insert(letter);
        }
        for panel in [
            SearchPanel::Edit,
            SearchPanel::UnsupportedKey,
            SearchPanel::NoMatches,
            SearchPanel::OfferSwap(1),
        ] {
            let frame = search_edit_frame(&[monitor], &draft, panel).unwrap();
            assert!(frame.direct.is_empty());
            assert!(
                frame
                    .frame()
                    .cells
                    .iter()
                    .any(|cell| cell.label.contains("f10 labels"))
            );
        }
        let pending = search_edit_frame(&[monitor], &draft, SearchPanel::Pending).unwrap();
        assert!(pending.direct.is_empty());
        assert!(
            pending
                .frame()
                .cells
                .iter()
                .all(|cell| !cell.label.contains("f10 labels"))
        );
        let unicode = unicode_entry_frame(&[monitor], &UnicodeEntry::default()).unwrap();
        assert!(unicode.direct.is_empty());
        assert!(
            unicode
                .frame()
                .cells
                .iter()
                .any(|cell| cell.label.contains("f10 labels"))
        );
    }

    #[test]
    fn scroll_numbers_follow_painted_order_and_never_create_target_authority() {
        use super::*;
        let monitor = Rect::new(0, 0, 1200, 400);
        let targets: Vec<_> = (1..=12)
            .rev()
            .map(|id| Hint {
                target: crate::hints::Target {
                    id,
                    bounds: Rect::new(12 + id as i64 * 80, 75, 72, 60),
                },
                label: "a".into(),
            })
            .collect();
        let mut frame =
            semantic_frame_with_status(targets.iter(), &[monitor], false, Some("scroll")).unwrap();
        let original: Vec<_> = frame.frame().cells.iter().map(|cell| cell.rect).collect();
        assert!(frame.scroll_stop_for_digit(b'1').is_none());
        frame.number_scroll_stops();
        for (digit, id) in b"1234567890".iter().copied().zip(1..=10) {
            assert_eq!(frame.scroll_stop_for_digit(digit), Some(id));
            let index = frame
                .direct
                .iter()
                .position(|&candidate| candidate == id)
                .unwrap();
            assert_eq!(
                frame.frame().cells[index].label,
                char::from(digit).to_string()
            );
        }
        assert!(frame.scroll_stop_for_digit(b'a').is_none());
        assert_eq!(frame.focused_target(), None);
        assert_eq!(
            frame
                .frame()
                .cells
                .iter()
                .map(|c| c.rect)
                .collect::<Vec<_>>(),
            original
        );
        assert!(frame.directly_visible(11));
        assert!(frame.frame().cells.iter().any(|c| c.label == "a"));
    }

    #[test]
    fn overflow_and_missing_digits_never_jump() {
        use super::*;
        let monitor = Rect::new(0, 0, 640, 500);
        let targets: Vec<_> = (1..=6)
            .map(|id| Hint {
                target: crate::hints::Target {
                    id,
                    bounds: Rect::new(100, 150, 20, 20),
                },
                label: "a".into(),
            })
            .collect();
        let mut frame =
            semantic_frame_with_status(targets.iter(), &[monitor], false, Some("scroll")).unwrap();
        assert!(!frame.overflow().is_empty());
        let count = frame.direct.len();
        frame.number_scroll_stops();
        let assumed = super::super::scroll::scroll_digit_at(count).unwrap();
        assert!(frame.scroll_stop_for_digit(assumed).is_none());
        assert_eq!(frame.focused_target(), None);
    }

    #[test]
    fn search_privacy_status_never_draws_eligible_buttons() {
        for (status, expected) in [
            (
                SemanticStatus::SearchExcluded,
                "name search excluded / labels still work",
            ),
            (
                SemanticStatus::SearchPolicyUnavailable,
                "name search unavailable / check privacy settings",
            ),
        ] {
            let frame = status_frame(&[Rect::new(-320, 0, 320, 400)], status).unwrap();
            assert!(frame.direct.is_empty());
            assert!(frame.overflow.is_empty());
            assert_eq!(frame.step_spatial(false), None);
            assert_eq!(frame.frame.cells[0].label, expected);
        }
    }

    #[test]
    fn scroll_tab_orders_painted_cells_and_never_visits_overflow() {
        let bounds = |x, y| Rect::new(x, y, 64, 36);
        let cell = |x, y, label: &str| OverlayCell {
            rect: bounds(x, y),
            label: label.into(),
        };
        let mut frame =
            status_frame(&[Rect::new(-320, -100, 640, 360)], SemanticStatus::Empty).unwrap();
        frame.frame.cells = vec![
            cell(-75, 90, "a"),
            cell(10, 30, "s"),
            cell(-150, 30, "d"),
            cell(-320, -100, "scroll"),
            cell(-320, -64, "f"),
        ];
        frame.direct = vec![9, 4, 7];
        frame.overflow = vec!["f".into()];
        assert_eq!(frame.step_spatial(false), Some(7));
        assert_eq!(frame.step_spatial(true), Some(9));
        assert!(frame.focus(7));
        assert_eq!(frame.step_spatial(false), Some(4));
        assert_eq!(frame.step_spatial(true), Some(9));
        assert!(frame.focus(9));
        assert_eq!(frame.step_spatial(false), Some(7));
        assert_eq!(frame.step_spatial(true), Some(4));
        assert!(!frame.focus(6));
        frame.direct.clear();
        assert_eq!(frame.step_spatial(false), None);
        assert_eq!(frame.step_spatial(true), None);
    }

    fn fixture_targets(monitors: &[Rect], count: usize, seed: u64, crowded: bool) -> Vec<Hint> {
        let mut random = seed;
        (0..count)
            .map(|id| {
                random = random
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                let monitor = monitors[id % monitors.len()];
                let spread = if crowded {
                    (monitor.width.min(720), monitor.height.min(280))
                } else {
                    (monitor.width, monitor.height)
                };
                let x = monitor.x + ((random >> 32) as i64).rem_euclid(spread.0 - 42);
                let y = monitor.y + ((random >> 9) as i64).rem_euclid(spread.1 - 23);
                let mut label = [b'a'; 3];
                let mut n = id;
                for digit in label.iter_mut().rev() {
                    *digit = super::super::ALPHABET[n % 9];
                    n /= 9;
                }
                Hint {
                    target: super::super::Target {
                        id: id as u64 + 1,
                        bounds: Rect::new(x, y, 42, 23),
                    },
                    label: String::from_utf8(label.to_vec()).unwrap(),
                }
            })
            .collect()
    }

    #[test]
    fn scroll_keyboard_tour_matches_independent_visual_order_on_dense_frames() {
        let monitors = [
            Rect::new(-1920, -170, 1920, 1080),
            Rect::new(50, 90, 1600, 900),
        ];
        for seed in 1..=4 {
            let crowded = seed % 2 == 0;
            // Still test crowded overlap, but leave room for the status
            // panel. Pathological crowd refusal has its own tests.
            let candidates =
                fixture_targets(&monitors, if crowded { 88 } else { 250 }, seed, crowded);
            for backward in [false, true] {
                let mut frame = semantic_frame_with_status(
                    candidates.iter(),
                    &monitors,
                    false,
                    Some("scroll down / tab"),
                )
                .unwrap();
                let mut ordered: Vec<_> = frame
                    .direct
                    .iter()
                    .copied()
                    .zip(&frame.frame.cells)
                    .map(|(id, cell)| (cell.rect.y, cell.rect.x, id))
                    .collect();
                ordered.sort_unstable();
                if backward {
                    ordered.reverse();
                }
                assert!(ordered.len() > 8);
                for &(_, _, expected) in ordered.iter().chain(&ordered[..1]) {
                    assert_eq!(frame.step_spatial(backward), Some(expected));
                    assert!(frame.focus(expected));
                    assert_eq!(frame.focused_target(), Some(expected));
                }
            }
        }
    }

    #[test]
    fn tiled_badges_match_linear_at_negative_origins_and_next_to_status_panels() {
        let monitors = [
            Rect::new(-1920, -200, 1920, 1080),
            Rect::new(100, 40, 1600, 900),
        ];
        for n in [50, 95, 96, 150, 340, 729] {
            for seed in 1..=6 {
                let hints = fixture_targets(&monitors, n, seed, seed % 2 == 0);
                let refs: Vec<_> = hints.iter().collect();
                for panel in [Vec::new(), vec![Rect::new(-1920, -200, 768, 36 * 7)]] {
                    let (flat, flat_direct, flat_overflow) =
                        badges_with_strategy(&refs, &monitors, &panel, false);
                    let (bins, bins_direct, bins_overflow) =
                        badges_with_strategy(&refs, &monitors, &panel, true);
                    assert_eq!(flat_direct, bins_direct);
                    assert_eq!(flat_overflow, bins_overflow);
                    assert!(
                        flat.iter()
                            .map(|r| (r.rect, &r.label))
                            .eq(bins.iter().map(|r| (r.rect, &r.label)))
                    );
                }
            }
        }
    }

    #[test]
    fn tile_space_is_bounded_and_outside_insert_falls_back_to_exact_scan() {
        let monitors = [
            Rect::new(-600_000, 0, 1920, 1080),
            Rect::new(0, 0, 1920, 1080),
        ];
        assert!(matches!(
            OccupiedBadges::new(true, 600, &monitors),
            OccupiedBadges::Linear(_)
        ));
        let mut tiles = BadgeTiles::new(&[Rect::new(-100, -70, 200, 150)], 10).unwrap();
        let outside = Rect::new(150, 40, 64, 36);
        tiles.add(outside);
        assert!(!tiles.complete);
        assert!(tiles.overlaps(Rect::new(151, 49, 64, 36)));
        assert!(!tiles.overlaps(Rect::new(-60, -30, 64, 36)));
    }

    #[test]
    #[ignore = "opt-in microbenchmark; reports paired measurements without a timing assertion"]
    fn compare_badge_layout_strategies() {
        use std::hint::black_box;
        use std::time::Instant;

        let monitors = [
            Rect::new(-1920, -200, 1920, 1080),
            Rect::new(100, 40, 1600, 900),
        ];
        let panel = [Rect::new(-1920, -200, 768, 36 * 4)];
        for crowded in [false, true] {
            for n in [50, 96, 150, 340, 729] {
                let hints = fixture_targets(&monitors, n, 2718, crowded);
                let refs: Vec<_> = hints.iter().collect();
                let mut samples = [Vec::new(), Vec::new()];
                for batched in 0..21 {
                    for indexed in [batched % 2 == 1, batched % 2 == 0] {
                        let start = Instant::now();
                        for _ in 0..20 {
                            black_box(badges_with_strategy(
                                black_box(&refs),
                                &monitors,
                                &panel,
                                indexed,
                            ));
                        }
                        samples[usize::from(indexed)]
                            .push(start.elapsed().as_secs_f64() * 1e6 / 20.0);
                    }
                }
                for series in &mut samples {
                    series.sort_by(f64::total_cmp);
                }
                println!(
                    "badge layout crowded={crowded} targets={n}: linear p50={:.2}us p95={:.2}us tiled p50={:.2}us p95={:.2}us",
                    samples[0][10], samples[0][19], samples[1][10], samples[1][19]
                );
            }
        }
    }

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
    fn readable_non_ascii_preview_is_query_only_with_exact_grapheme_caret_and_safe_fallback() {
        let monitor = Rect::new(-640, -108, 640, 108);
        let mut draft = QueryDraft::default();
        for ch in "те\u{0301}ст".chars() {
            assert!(draft.insert(ch));
        }
        draft.edit(QueryEdit::Start);
        draft.edit(QueryEdit::Right);
        draft.edit(QueryEdit::Right);
        let frame = search_edit_frame(&[monitor], &draft, SearchPanel::Edit).unwrap();
        let native = frame.native_query().unwrap();
        assert_eq!(native.text(), "те\u{0301}|ст");
        assert_eq!(native.rect(), Rect::new(-638, -71, 636, 34));
        assert!(frame.frame.cells[1].label.contains("u+0442"));
        assert!(frame.direct.is_empty() && frame.overflow.is_empty());
        assert!(!format!("{native:?}").contains("те"));
        assert!(!frame.directly_visible(1));
        assert!(frame.focused_target().is_none());

        let pending = search_edit_frame(&[monitor], &draft, SearchPanel::Pending).unwrap();
        assert!(pending.native_query().is_none());
        for query in ["plain", "परीक्षा", "测试", "בדיקה"] {
            let mut draft = QueryDraft::default();
            for ch in query.chars().filter(|&ch| is_query_character(ch)) {
                assert!(draft.insert(ch));
            }
            let frame = search_edit_frame(&[monitor], &draft, SearchPanel::Edit).unwrap();
            assert!(frame.native_query().is_none());
        }
    }

    #[test]
    fn native_mask_changes_only_the_expected_opaque_row_and_rejects_invalid_masks() {
        use crate::backend::overlay::{OverlayTheme, render_frame_with_theme};
        let monitor = Rect::new(-320, -108, 320, 108);
        let mut draft = QueryDraft::default();
        assert!(draft.insert('т'));
        let frame = search_edit_frame(&[monitor], &draft, SearchPanel::Edit).unwrap();
        let native = frame.native_query().unwrap();
        let theme = OverlayTheme {
            panel_alpha: 255,
            ..OverlayTheme::default()
        };
        let orig = render_frame_with_theme(frame.frame(), &theme).unwrap();
        let mut target = orig.clone();
        let rect = native.rect();
        let mut mask = vec![0; (rect.width * rect.height * 4) as usize];
        assert!(!native.apply_grayscale_mask(&mut target, &mask));
        assert_eq!(target, orig);
        mask[..4].copy_from_slice(&[255, 127, 255, 0]);
        assert!(!native.apply_grayscale_mask(&mut target, &mask));
        assert_eq!(target, orig);
        mask[..4].copy_from_slice(&[255, 255, 255, 0]);
        assert!(!native.apply_grayscale_mask(&mut target, &mask[4..]));
        assert_eq!(target, orig);
        let alpha = (37 * target.width as usize + 2) * 4 + 3;
        target.pixels[alpha] = 0;
        let forged = target.clone();
        assert!(!native.apply_grayscale_mask(&mut target, &mask));
        assert_eq!(target, forged);
        target = orig.clone();
        assert!(native.apply_grayscale_mask(&mut target, &mask));
        assert_eq!(target.pixel(rect.x, rect.y), Some([255, 246, 240, 255]));
        assert_eq!(target.pixel(rect.x + 1, rect.y), Some([38, 28, 24, 255]));
        for y in monitor.y..monitor.y + monitor.height {
            for x in monitor.x..monitor.x + monitor.width {
                if !rect.contains(x, y) {
                    assert_eq!(target.pixel(x, y), orig.pixel(x, y));
                }
            }
        }
        let mut mismatched = orig;
        mismatched.origin.0 += 4;
        let unchanged = mismatched.clone();
        assert!(!native.apply_grayscale_mask(&mut mismatched, &mask));
        assert_eq!(mismatched, unchanged);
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
        assert!(frame.frame().cells[2].label.contains("f4 undo f5 redo"));
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .all(|cell| cell.label.len() * 6 + 4 <= 320)
        );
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
    fn a_swap_offer_is_text_only_at_the_minimum_width() {
        let monitor = Rect::new(-320, 0, 320, 108);
        let mut draft = QueryDraft::default();
        for ch in "tset".chars() {
            assert!(draft.insert(ch));
        }
        let frame = search_edit_frame(&[monitor], &draft, SearchPanel::OfferSwap(1)).unwrap();
        assert_eq!(frame.frame().cells[1].label, "tset|");
        assert_eq!(frame.frame().cells[2].label, "tab uses test / then enter");
        assert!(frame.overflow().is_empty());
        assert!(!frame.directly_visible(1));
        assert!(
            frame
                .frame()
                .cells
                .iter()
                .all(|cell| cell.label.len() * 6 + 4 <= 320)
        );
        crate::backend::overlay::render_frame(frame.frame()).unwrap();
        assert!(search_edit_frame(&[monitor], &draft, SearchPanel::OfferSwap(3)).is_err());
        let mut localized = QueryDraft::default();
        for ch in "тсет".chars() {
            assert!(localized.insert(ch));
        }
        let frame = search_edit_frame(&[monitor], &localized, SearchPanel::OfferSwap(1)).unwrap();
        assert_eq!(frame.native_query().unwrap().text, "тест");
        assert_eq!(frame.frame().cells[2].label, "tab edits draft / then enter");
        assert!(!frame.directly_visible(1));
        assert_eq!(localized.as_str(), "тсет");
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
    fn isolated_rank_paints_a_badge_that_was_unreachable_in_the_crowd() {
        use crate::hints::search::{PageTurn, SearchPage};
        let monitor = Rect::new(0, 0, 1280, 720);
        let ranked: Vec<_> = (1..=14).collect();
        let mut hints = HintSession::new(
            1,
            ranked
                .iter()
                .map(|&id| Target {
                    id,
                    bounds: Rect::new(500, 300, 20, 20),
                })
                .collect(),
        )
        .unwrap();
        let page = SearchPage::default();
        assert!(hints.filter(page.visible(&ranked).unwrap()));
        let crowded =
            semantic_frame_with_status(hints.visible(), &[monitor], false, Some("move / f3 one"))
                .unwrap();
        let hidden = page
            .visible(&ranked)
            .unwrap()
            .iter()
            .copied()
            .find(|&id| !crowded.directly_visible(id))
            .expect("test has nonactionable overflow");
        let mut single = page.toggle_density(&ranked, None).unwrap();
        while single.visible(&ranked).unwrap() != [hidden] {
            let next = single.turn(ranked.len(), PageTurn::Next).unwrap();
            assert_ne!(next, single);
            single = next;
        }
        assert!(hints.filter(single.visible(&ranked).unwrap()));
        let mut isolated =
            semantic_frame_with_status(hints.visible(), &[monitor], false, Some("move / f3 all"))
                .unwrap();
        assert!(isolated.directly_visible(hidden));
        assert_eq!(isolated.focused_target(), None);
        assert_eq!(isolated.step_ranked(&ranked, false), Some(hidden));
        assert!(isolated.focus(hidden));
        assert_eq!(isolated.focused_target(), Some(hidden));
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
