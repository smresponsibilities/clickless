//! Pure checked geometry for candidate clipping and badge placement.
//! Badge geometry is never a pointer destination.
use crate::grid::Rect;

fn edges(rect: Rect) -> Option<(i64, i64)> {
    if rect.width <= 0 || rect.height <= 0 {
        return None;
    }
    Some((
        rect.x.checked_add(rect.width)?,
        rect.y.checked_add(rect.height)?,
    ))
}

pub fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let (ar, ab) = edges(a)?;
    let (br, bb) = edges(b)?;
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let width = ar.min(br).checked_sub(x)?;
    let height = ab.min(bb).checked_sub(y)?;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(Rect::new(x, y, width, height))
}

/// Keep only the visible monitor segment containing the provider's point.
/// Do not invent a replacement point or assume that a rectangle center
/// is clickable. Caller must validate occlusion and native identity.
pub fn visible_bounds(
    bounds: Rect,
    window: Rect,
    monitors: &[Rect],
    point: (i64, i64),
) -> Option<Rect> {
    let clipped = intersection(bounds, window)?;
    monitors
        .iter()
        .filter_map(|monitor| intersection(clipped, *monitor))
        .find(|rect| rect.contains(point.0, point.1))
}

/// Bound a provider-reported point to the actual visible monitor segment.
/// The input bounds are the original control rectangle, not a provisional
/// center's segment. This does not replace a native hit test or live receipt.
pub fn reported_point_bounds(
    control: Rect,
    window: Rect,
    monitors: &[Rect],
    occluders: &[Rect],
    point: (i64, i64),
) -> Option<Rect> {
    if occluders.iter().any(|rect| rect.contains(point.0, point.1)) {
        return None;
    }
    visible_bounds(control, window, monitors, point)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementStatus {
    Clear,
    OverlappedFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgePlacement {
    pub bounds: Rect,
    pub status: PlacementStatus,
}

/// Preserve selection on crowded toolbars. The renderer must expose an
/// explicit readable overflow list for overlapping labels; an overlapped
/// badge alone is not an accessibility or click-safety guarantee.
pub fn place_badge_with_fallback(
    target: Rect,
    monitor: Rect,
    size: (i64, i64),
    occupied: &[Rect],
) -> Option<BadgePlacement> {
    if let Some(bounds) = place_badge(target, monitor, size, occupied) {
        return Some(BadgePlacement {
            bounds,
            status: PlacementStatus::Clear,
        });
    }
    let bounds = place_badge(target, monitor, size, &[])?;
    Some(BadgePlacement {
        bounds,
        status: PlacementStatus::OverlappedFallback,
    })
}

/// A provisional center of the largest visible monitor segment.
/// No inferred point is authorization for a native action.
pub fn provisional_center(bounds: Rect, window: Rect, monitors: &[Rect]) -> Option<(i64, i64)> {
    let clipped = intersection(bounds, window)?;
    let segment = monitors
        .iter()
        .filter_map(|monitor| intersection(clipped, *monitor))
        .max_by_key(|r| i128::from(r.width) * i128::from(r.height))?;
    Some(segment.center())
}

/// Choose a non-overlapping label in the visible monitor. If no safe
/// placement exists, report None instead of hiding a collision. Caller
/// must present an explicit overflow or alternative selection path.
pub fn place_badge(
    target: Rect,
    monitor: Rect,
    size: (i64, i64),
    occupied: &[Rect],
) -> Option<Rect> {
    place_badge_with(target, monitor, size, |badge| {
        occupied
            .iter()
            .any(|other| intersection(badge, *other).is_some())
    })
}

// Keep the same candidate order and exact geometry when an index is used
// to narrow the rectangles that could overlap.
pub(super) fn place_badge_with(
    target: Rect,
    monitor: Rect,
    size: (i64, i64),
    mut collides: impl FnMut(Rect) -> bool,
) -> Option<Rect> {
    let clipped = intersection(target, monitor)?;
    let (right, bottom) = edges(clipped)?;
    let (mr, mb) = edges(monitor)?;
    let (w, h) = size;
    if w <= 0 || h <= 0 || w > monitor.width || h > monitor.height {
        return None;
    }
    let max_x = mr.checked_sub(w)?;
    let max_y = mb.checked_sub(h)?;
    let right_anchor = right.checked_sub(w).unwrap_or(monitor.x);
    let bottom_anchor = bottom.checked_sub(h).unwrap_or(monitor.y);
    let anchors = [
        (clipped.x, clipped.y),
        (right_anchor, clipped.y),
        (clipped.x, bottom_anchor),
        (right_anchor, bottom_anchor),
        (right, clipped.y),
        (clipped.x, bottom),
        (clipped.x, clipped.y.saturating_sub(h)),
        (right_anchor, bottom.saturating_add(h)),
    ];
    for (x, y) in anchors {
        let badge = Rect::new(x.clamp(monitor.x, max_x), y.clamp(monitor.y, max_y), w, h);
        if !collides(badge) {
            return Some(badge);
        }
    }
    None
}

/// Layout is recomputed from the current prefix-filtered hints. Unplaced
/// labels are preserved as explicit overflow rows, not stacked unreadably.
/// A native renderer must display the rows before enabling this mode.
#[derive(Debug, Default)]
pub struct BadgeLayout {
    pub badges: Vec<(super::Hint, Rect)>,
    pub overflow: Vec<super::Hint>,
}

pub fn layout_hints<'a>(
    hints: impl Iterator<Item = &'a super::Hint>,
    monitor: Rect,
    size: (i64, i64),
) -> BadgeLayout {
    let mut layout = BadgeLayout::default();
    let mut occupied = Vec::new();
    for hint in hints {
        if let Some(bounds) = place_badge(hint.target.bounds, monitor, size, &occupied) {
            occupied.push(bounds);
            layout.badges.push((hint.clone(), bounds));
        } else {
            layout.overflow.push(hint.clone());
        }
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_point_uses_its_own_physical_segment_not_the_inferred_centers_monitor() {
        // Offsets model a split desktop with a monitor gap and negative
        // origin. No logical-DPI scaling or coordinate conversion occurs.
        let monitors = [Rect::new(-200, 0, 112, 100), Rect::new(0, 0, 100, 100)];
        let raw = Rect::new(-96, 0, 176, 50);
        let window = Rect::new(-94, 0, 170, 70);
        let provisional = provisional_center(raw, window, &monitors).unwrap();
        assert!(provisional.0 >= 0);
        let old_clip = visible_bounds(raw, window, &monitors, provisional).unwrap();
        let provider = (-92, 5);
        assert!(!old_clip.contains(provider.0, provider.1));
        assert_eq!(
            reported_point_bounds(raw, window, &monitors, &[], provider),
            Some(Rect::new(-94, 0, 6, 50))
        );
        for invalid in [(-95, 5), (-60, 5), (-92, 51), (77, 5)] {
            assert_eq!(
                reported_point_bounds(raw, window, &monitors, &[], invalid),
                None
            );
        }
        assert_eq!(
            reported_point_bounds(raw, window, &monitors, &[Rect::new(-93, 0, 4, 7)], provider),
            None
        );
    }

    #[test]
    fn negative_origin_and_clipping_preserve_only_verified_point() {
        let monitor = Rect::new(-1920, -200, 1920, 1080);
        let window = Rect::new(-1900, 0, 300, 200);
        let target = Rect::new(-1950, -10, 100, 40);
        assert_eq!(
            visible_bounds(target, window, &[monitor], (-1870, 10)),
            Some(Rect::new(-1900, 0, 50, 30))
        );
        assert_eq!(
            visible_bounds(target, window, &[monitor], (-1930, 10)),
            None
        );
    }

    #[test]
    fn provisional_center_is_on_a_real_monitor_not_in_gap() {
        let bounds = Rect::new(-100, 0, 300, 100);
        let monitors = [Rect::new(-100, 0, 100, 100), Rect::new(100, 0, 100, 100)];
        let point = provisional_center(bounds, bounds, &monitors).unwrap();
        assert!(monitors.iter().any(|r| r.contains(point.0, point.1)));
        assert_eq!(provisional_center(bounds, bounds, &[]), None);
    }

    #[test]
    fn malformed_and_touching_rectangles_are_not_intersections() {
        let base = Rect::new(0, 0, 10, 10);
        assert_eq!(intersection(base, Rect::new(i64::MAX, 0, 5, 5)), None);
        assert_eq!(intersection(base, Rect::new(10, 0, 5, 5)), None);
        assert_eq!(intersection(base, Rect::new(0, 0, 0, 1)), None);
    }

    #[test]
    fn dense_badges_preserve_selectability_and_report_overlap() {
        let monitor = Rect::new(0, 0, 32, 32);
        let target = Rect::new(8, 8, 16, 16);
        let badge = place_badge_with_fallback(target, monitor, (22, 16), &[monitor]).unwrap();
        assert_eq!(badge.status, PlacementStatus::OverlappedFallback);
        assert_eq!(intersection(badge.bounds, monitor), Some(badge.bounds));
        assert!(
            place_badge_with_fallback(Rect::new(99, 99, 1, 1), monitor, (22, 16), &[]).is_none()
        );
    }

    #[test]
    fn dense_layout_preserves_every_hint_and_reflows_after_prefix() {
        use crate::hints::{HintSession, Target};

        let monitor = Rect::new(0, 0, 384, 64);
        let targets = (0..24)
            .map(|i| Target {
                id: i,
                bounds: Rect::new(i as i64 * 16, 0, 16, 16),
            })
            .collect();
        let mut session = HintSession::new(1, targets).unwrap();
        let full = layout_hints(session.visible(), monitor, (32, 24));
        assert_eq!(full.badges.len() + full.overflow.len(), 24);
        assert_eq!(session.press('a', 1), crate::hints::Outcome::Pending);
        let narrowed = layout_hints(session.visible(), monitor, (32, 24));
        assert_eq!(narrowed.badges.len() + narrowed.overflow.len(), 9);
        for (i, (_, a)) in narrowed.badges.iter().enumerate() {
            assert!(
                narrowed.badges[i + 1..]
                    .iter()
                    .all(|(_, b)| intersection(*a, *b).is_none())
            );
        }
    }

    #[test]
    fn badges_are_inside_monitor_and_do_not_overlap() {
        let monitor = Rect::new(-100, 0, 100, 100);
        let target = Rect::new(-20, 10, 20, 20);
        let first = place_badge(target, monitor, (16, 12), &[]).unwrap();
        let second = place_badge(target, monitor, (16, 12), &[first]).unwrap();
        assert_eq!(intersection(first, monitor), Some(first));
        assert_eq!(intersection(second, monitor), Some(second));
        assert_eq!(intersection(first, second), None);
        assert_eq!(place_badge(target, monitor, (16, 12), &[monitor]), None);
    }
}
