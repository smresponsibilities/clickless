//! Semantic badge presentation. Geometry only: never a pointer destination.
use super::geometry::{intersection, place_badge};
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

pub const MAX_TYPED_QUERY: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchPanel {
    Edit,
    NoMatches,
    Pending,
}

/// Text drawn here is limited to the user's explicit in-memory query. The
/// frames never contain provider names or selectable targets.
pub fn search_frame(
    monitors: &[Rect],
    query: &str,
    panel: SearchPanel,
) -> Result<SemanticFrame, &'static str> {
    if query.len() > MAX_TYPED_QUERY
        || !query
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b' ')
    {
        return Err("Invalid semantic query");
    }
    let mut frame = semantic_frame(std::iter::empty(), monitors, false)?;
    let row = frame.frame.cells[0].rect;
    if panel == SearchPanel::Pending {
        frame.frame.cells[0].label = "searching / esc".into();
        return Ok(frame);
    }
    if monitors[0].height < 108 {
        return Err("Semantic display too short for search");
    }
    let title = if panel == SearchPanel::NoMatches {
        "no matches"
    } else {
        "search by name / accents optional"
    };
    let help = if query.trim().is_empty() {
        "enter shows all / esc closes"
    } else {
        "edit and enter / f7 clears / esc closes"
    };
    frame.frame.cells[0].label = title.into();
    for (i, label) in [
        if query.is_empty() {
            "type a name"
        } else {
            query
        },
        help,
    ]
    .into_iter()
    .enumerate()
    {
        frame.frame.cells.push(OverlayCell {
            rect: Rect::new(row.x, row.y + 36 * (i as i64 + 1), row.width, 36),
            label: label.into(),
        });
    }
    Ok(frame)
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
        for row in render.pixels.chunks_exact(320 * 36 * 4) {
            assert!(row.chunks_exact(4).any(|p| p[3] == 255 && p[0] > 170));
        }
        let pending = search_frame(&[monitor], "tesx", SearchPanel::Pending).unwrap();
        assert_eq!(pending.frame().cells.len(), 1);
        assert_eq!(pending.frame().cells[0].label, "searching / esc");
        assert!(search_frame(&[monitor], "é", SearchPanel::Edit).is_err());
        assert!(search_frame(&[monitor], &"x".repeat(25), SearchPanel::Edit).is_err());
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
    fn empty_partial_and_unusable_displays_have_explicit_outcomes() {
        let monitor = Rect::new(0, 0, 1280, 720);
        let empty = semantic_frame(std::iter::empty(), &[monitor], false).unwrap();
        assert_eq!(empty.frame().cells[0].label, "no targets / esc");
        assert!(semantic_frame(std::iter::empty(), &[], false).is_err());
        assert!(semantic_frame(std::iter::empty(), &[Rect::new(0, 0, 20, 20)], false).is_err());
    }
}
