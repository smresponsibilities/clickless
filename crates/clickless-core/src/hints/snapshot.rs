//! Immutable, text-free discovery boundary. No live OS objects, names,
//! values, automation IDs, screenshots, or serialized process handles.
//! Provider identities are session-local evidence, never click permission.
use super::geometry::intersection;
use super::{MAX_TARGETS, Target};
use crate::grid::Rect;
use std::collections::HashSet;

pub const MAX_MONITORS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateSpace {
    WindowsPhysicalPixels,
    QuartzLogicalPoints,
    X11RootPixels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowIdentity {
    pub token: u64,
    pub process_id: u32,
    pub process_creation: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub bounds: Rect,
    pub scale_percent: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticRole {
    Button,
    Link,
    Toggle,
    ComboBox,
    MenuItem,
    Tab,
    ListItem,
    TreeItem,
    Edit,
    Document,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointOrigin {
    ProviderPoint,
    InferredCenter,
    /// Geometry for the label only. Resolve against the selected native element before any action.
    NeedsProviderPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub target: Target,
    pub point: (i64, i64),
    pub point_origin: PointOrigin,
    pub role: SemanticRole,
    /// Protected geometry is allowed; no accessible text or aliases.
    pub is_password: bool,
}

impl Candidate {
    /// Eligibility for an ordinary UIA label, not for input dispatch.
    pub fn has_ordinary_layout(self) -> bool {
        self.role != SemanticRole::Other
            && matches!(
                self.point_origin,
                PointOrigin::ProviderPoint | PointOrigin::NeedsProviderPoint
            )
    }

    /// Even non-protected roles may expose user content via Name.
    /// Search is not implemented; no names may enter this DTO.
    pub fn prohibits_future_name_index(self) -> bool {
        self.is_password
            || matches!(
                self.role,
                SemanticRole::Edit | SemanticRole::Document | SemanticRole::ComboBox
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    InvalidIdentity,
    InvalidMonitor,
    TooManyTargets,
    DuplicateTarget,
    InvalidCandidate,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DiscoverySnapshot {
    worker_epoch: u64,
    generation: u64,
    window: WindowIdentity,
    space: CoordinateSpace,
    monitors: Vec<Monitor>,
    candidates: Vec<Candidate>,
    truncated: bool,
}

impl DiscoverySnapshot {
    pub fn new(
        worker_epoch: u64,
        generation: u64,
        window: WindowIdentity,
        space: CoordinateSpace,
        monitors: Vec<Monitor>,
        candidates: Vec<Candidate>,
    ) -> Result<Self, SnapshotError> {
        if worker_epoch == 0 || generation == 0 || window.token == 0 || window.process_id == 0 {
            return Err(SnapshotError::InvalidIdentity);
        }
        if monitors.is_empty()
            || monitors.len() > MAX_MONITORS
            || monitors
                .iter()
                .any(|m| m.scale_percent == 0 || intersection(m.bounds, m.bounds).is_none())
        {
            return Err(SnapshotError::InvalidMonitor);
        }
        if candidates.len() > MAX_TARGETS {
            return Err(SnapshotError::TooManyTargets);
        }
        let mut ids = HashSet::new();
        for candidate in &candidates {
            if !ids.insert(candidate.target.id) {
                return Err(SnapshotError::DuplicateTarget);
            }
            if candidate.point_origin == PointOrigin::NeedsProviderPoint
                && !candidate.has_ordinary_layout()
            {
                return Err(SnapshotError::InvalidCandidate);
            }
            let bounds = candidate.target.bounds;
            if !monitors
                .iter()
                .any(|m| intersection(bounds, m.bounds) == Some(bounds))
                || !bounds.contains(candidate.point.0, candidate.point.1)
            {
                return Err(SnapshotError::InvalidCandidate);
            }
        }
        Ok(Self {
            worker_epoch,
            generation,
            window,
            space,
            monitors,
            candidates,
            truncated: false,
        })
    }

    /// A partial discovery is never proof that omitted targets are absent.
    pub fn with_truncated(mut self, truncated: bool) -> Self {
        self.truncated = truncated;
        self
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn worker_epoch(&self) -> u64 {
        self.worker_epoch
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn window(&self) -> WindowIdentity {
        self.window
    }

    pub fn coordinate_space(&self) -> CoordinateSpace {
        self.space
    }

    pub fn monitors(&self) -> &[Monitor] {
        &self.monitors
    }

    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }
}

/// Snapshot-scoped selection, not authority to inject input.
/// A native verifier must check every field and fresh OS evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionToken {
    pub worker_epoch: u64,
    pub generation: u64,
    pub window: WindowIdentity,
    pub candidate: Candidate,
}

impl SelectionToken {
    /// This is only a shape check for a phase change. The caller must
    /// independently verify live Windows identity, geometry and occlusion.
    pub fn provider_resolution(self, point: (i64, i64)) -> Option<Self> {
        if self.candidate.point_origin != PointOrigin::NeedsProviderPoint
            || !self.candidate.has_ordinary_layout()
            || !self.candidate.target.bounds.contains(point.0, point.1)
        {
            return None;
        }
        Some(Self {
            candidate: Candidate {
                point,
                point_origin: PointOrigin::ProviderPoint,
                ..self.candidate
            },
            ..self
        })
    }

    pub fn matches_provider_resolution(self, resolved: Self) -> bool {
        self.provider_resolution(resolved.candidate.point) == Some(resolved)
    }
}

/// All entries must have the same point. Only choose the innermost member
/// of a single ancestor chain; unrelated siblings are ambiguous even if
/// a common ancestor is also present. This is not a native hit-test proof.
pub fn resolve_point_conflict(group: &[(Candidate, Vec<u64>)]) -> Option<Candidate> {
    let (deepest, ancestors) = group.iter().max_by_key(|(_, path)| path.len())?;
    if group.iter().all(|(item, path)| {
        item.point == deepest.point
            && (item.target.id == deepest.target.id && path == ancestors
                || ancestors.starts_with(path)
                    && ancestors.get(path.len()) == Some(&item.target.id))
    }) {
        Some(*deepest)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(candidates: Vec<Candidate>) -> Result<DiscoverySnapshot, SnapshotError> {
        DiscoverySnapshot::new(
            1,
            1,
            WindowIdentity {
                token: 1,
                process_id: 7,
                process_creation: 42,
                revision: 1,
            },
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(-100, 0, 100, 100),
                scale_percent: 150,
            }],
            candidates,
        )
    }

    fn candidate() -> Candidate {
        Candidate {
            target: Target {
                id: 1,
                bounds: Rect::new(-20, 10, 10, 10),
            },
            point: (-15, 15),
            point_origin: PointOrigin::ProviderPoint,
            role: SemanticRole::Button,
            is_password: false,
        }
    }

    #[test]
    fn nested_interactive_conflict_prefers_child_but_siblings_are_ambiguous() {
        let parent = Candidate {
            role: SemanticRole::Tab,
            ..candidate()
        };
        let child = Candidate {
            target: Target {
                id: 2,
                ..parent.target
            },
            role: SemanticRole::Button,
            ..parent
        };
        let sibling = Candidate {
            target: Target {
                id: 3,
                ..parent.target
            },
            ..child
        };
        assert_eq!(
            resolve_point_conflict(&[(parent, vec![]), (child, vec![1])]),
            Some(child)
        );
        assert_eq!(
            resolve_point_conflict(&[(child, vec![1]), (parent, vec![]), (sibling, vec![1])]),
            None
        );
    }

    #[test]
    fn validates_geometry_and_unique_ids() {
        let item = candidate();
        let valid = make(vec![item]).unwrap();
        assert_eq!(valid.candidates(), &[item]);
        assert_eq!(valid.monitors()[0].scale_percent, 150);
        assert_eq!(make(vec![item, item]), Err(SnapshotError::DuplicateTarget));
        let outside = Candidate {
            point: (0, 0),
            ..item
        };
        assert_eq!(make(vec![outside]), Err(SnapshotError::InvalidCandidate));
    }

    #[test]
    fn protected_fields_remain_targetable_without_content() {
        let protected = Candidate {
            is_password: true,
            ..candidate()
        };
        assert!(protected.prohibits_future_name_index());
        let snapshot = make(vec![protected]).unwrap();
        assert_eq!(snapshot.candidates(), &[protected]);
        let mut session =
            super::super::HintSession::new_ergonomic(snapshot.generation(), vec![protected.target])
                .unwrap();
        assert!(matches!(
            session.press('a', snapshot.generation()),
            super::super::Outcome::Selected { target, .. } if target == protected.target
        ));
        for role in [
            SemanticRole::Edit,
            SemanticRole::Document,
            SemanticRole::ComboBox,
        ] {
            assert!(
                Candidate {
                    role,
                    ..candidate()
                }
                .prohibits_future_name_index()
            );
        }
    }
}
