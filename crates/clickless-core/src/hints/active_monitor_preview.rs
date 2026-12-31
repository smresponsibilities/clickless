//! Opt-in monitor paint model. No OS access, input, image, or live overlay.
use super::MAX_TARGETS;
use super::geometry::intersection;
use super::lifecycle::Scope;
use super::snapshot::{CoordinateSpace, MAX_MONITORS};
use crate::grid::Rect;

const MAX_PREVIEW_AGE_MS: u64 = 20_000;

/// Evidence must be independently queried from the same native scope.
/// The ID is ephemeral, non-zero, and never matched by its display name,
/// current cursor, nearest monitor, DPI guess, or array position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayWitness {
    pub id: u64,
    pub bounds: Rect,
    pub scale_percent: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonitorPreviewWitness {
    pub enabled_and_permitted: bool,
    pub scope: Scope,
    pub board_generation: u64,
    pub topology_revision: u64,
    pub space: CoordinateSpace,
    pub active_display: u64,
    pub foreground_rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewDenied {
    NotEnabled,
    NativeScopeUnverified,
    DisplayMissing,
    DisplayLayoutInvalid,
    OutsideForeground,
    BoardTooLarge,
    Stale,
}

/// Distinct, inert bounds for paint. This cannot mint a selection token,
/// provide focus/click authority, or promote a two-target preview to drag.
///
/// ```compile_fail
/// use clickless_core::hints::{action::SemanticAction, active_monitor_preview::BadgePaint};
/// fn cannot_arm(badge: BadgePaint) -> SemanticAction { badge.into() }
/// ```
///
/// ```compile_fail
/// use clickless_core::hints::{action::SemanticAction, drag_preview::PreviewOnly};
/// fn cannot_arm_drag(pair: PreviewOnly) -> SemanticAction { pair.into() }
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadgePaint(Rect);

impl BadgePaint {
    pub fn bounds_for_paint(self) -> Rect {
        self.0
    }
}

fn is_native_rect(bounds: Rect) -> bool {
    let fits = |edge: i64| i32::try_from(edge).is_ok();
    bounds.width > 0
        && bounds.height > 0
        && fits(bounds.x)
        && fits(bounds.y)
        && bounds.x.checked_add(bounds.width).is_some_and(fits)
        && bounds.y.checked_add(bounds.height).is_some_and(fits)
}

fn fresh_plan(
    witness: MonitorPreviewWitness,
    topology: &[DisplayWitness],
) -> Result<(Vec<DisplayWitness>, Rect), PreviewDenied> {
    if !witness.enabled_and_permitted {
        return Err(PreviewDenied::NotEnabled);
    }
    if witness.space != CoordinateSpace::WindowsPhysicalPixels
        || witness.scope.worker_epoch == 0
        || witness.scope.window.token == 0
        || witness.scope.window.process_id == 0
        || witness.scope.window.process_creation == 0
        || witness.board_generation == 0
        || witness.topology_revision == 0
        || witness.active_display == 0
        || !is_native_rect(witness.foreground_rect)
    {
        return Err(PreviewDenied::NativeScopeUnverified);
    }
    if topology.is_empty()
        || topology.len() > MAX_MONITORS
        || topology.iter().any(|display| {
            display.id == 0 || display.scale_percent == 0 || !is_native_rect(display.bounds)
        })
    {
        return Err(PreviewDenied::DisplayLayoutInvalid);
    }
    let mut ordered = topology.to_vec();
    ordered.sort_unstable_by_key(|display| display.id);
    if ordered.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(PreviewDenied::DisplayLayoutInvalid);
    }
    let active = ordered
        .iter()
        .find(|display| display.id == witness.active_display)
        .ok_or(PreviewDenied::DisplayMissing)?;
    // Mirrored or contradictory geometry cannot select a unique native panel.
    if ordered
        .iter()
        .any(|other| other.id != active.id && intersection(other.bounds, active.bounds).is_some())
    {
        return Err(PreviewDenied::DisplayLayoutInvalid);
    }
    let clip = intersection(witness.foreground_rect, active.bounds)
        .ok_or(PreviewDenied::OutsideForeground)?;
    Ok((ordered, clip))
}

#[derive(Debug)]
pub struct ActiveMonitorPreview {
    witness: MonitorPreviewWitness,
    topology: Vec<DisplayWitness>,
    foreground_clip: Rect,
    last_observed_ms: u64,
    deadline_ms: u64,
    closed: bool,
}

impl ActiveMonitorPreview {
    pub fn open(
        witness: MonitorPreviewWitness,
        topology: &[DisplayWitness],
        now_ms: u64,
    ) -> Result<Self, PreviewDenied> {
        let (topology, foreground_clip) = fresh_plan(witness, topology)?;
        Ok(Self {
            witness,
            topology,
            foreground_clip,
            last_observed_ms: now_ms,
            deadline_ms: now_ms
                .checked_add(MAX_PREVIEW_AGE_MS)
                .ok_or(PreviewDenied::Stale)?,
            closed: false,
        })
    }

    pub fn cancel(&mut self) {
        self.closed = true;
    }

    /// Revalidate owner and the full topology before emitting a paint-only frame.
    /// An unchanged frame uses one witness for every badge; a stale one yields
    /// no draw list, even when its first rectangle previously painted.
    pub fn paint_frame(
        &mut self,
        current: MonitorPreviewWitness,
        topology: &[DisplayWitness],
        now_ms: u64,
        badges: &[Rect],
    ) -> Result<Vec<BadgePaint>, PreviewDenied> {
        self.revalidate(current, topology, now_ms)?;
        if badges.len() > MAX_TARGETS {
            self.cancel();
            return Err(PreviewDenied::BoardTooLarge);
        }
        Ok(badges
            .iter()
            .filter_map(|&badge| self.clip_badge(badge))
            .collect())
    }

    pub fn paint(
        &mut self,
        current: MonitorPreviewWitness,
        topology: &[DisplayWitness],
        now_ms: u64,
        badge: Rect,
    ) -> Result<Option<BadgePaint>, PreviewDenied> {
        self.revalidate(current, topology, now_ms)?;
        Ok(self.clip_badge(badge))
    }

    fn revalidate(
        &mut self,
        current: MonitorPreviewWitness,
        topology: &[DisplayWitness],
        now_ms: u64,
    ) -> Result<(), PreviewDenied> {
        if self.closed
            || current != self.witness
            || now_ms < self.last_observed_ms
            || now_ms >= self.deadline_ms
            || !matches!(fresh_plan(current, topology),
                Ok((ordered, clip)) if ordered == self.topology && clip == self.foreground_clip
            )
        {
            self.cancel();
            return Err(PreviewDenied::Stale);
        }
        self.last_observed_ms = now_ms;
        Ok(())
    }

    fn clip_badge(&self, badge: Rect) -> Option<BadgePaint> {
        (is_native_rect(badge) && intersection(self.foreground_clip, badge) == Some(badge))
            .then_some(BadgePaint(badge))
    }
}
