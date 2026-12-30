//! Read-only discovery and recheck contract for eventual macOS AX/X11 AT-SPI providers.
//! No trusted native adapter or dispatch authority is supplied by this module.
use clickless_core::grid::Rect;
use std::collections::HashSet;
use std::num::{NonZeroU32, NonZeroU64};
use std::time::{Duration, Instant};

pub mod atspi_identity;

const MAX_NODES: usize = 128;
const MAX_CHILDREN: usize = 32;
const MAX_DEPTH: usize = 12;
const DISCOVERY_BUDGET: Duration = Duration::from_millis(750);
const RECHECK_BUDGET: Duration = Duration::from_millis(250);
const MAX_LEASE: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Coordinates {
    AxGlobalPoints,
    AtSpiX11ScreenPixels,
}

/// A provider-interned *object* identity, never a child offset or bounding box.
/// A macOS adapter needs exact opaque AX element identity; an AT-SPI adapter
/// needs the unique bus owner plus object path on the same bus connection.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ObjectToken(pub NonZeroU64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scope {
    pub connection: NonZeroU64,
    pub process: NonZeroU32,
    pub process_instance: NonZeroU64,
    pub foreground_window: ObjectToken,
    pub foreground_revision: NonZeroU64,
    pub layout_revision: NonZeroU64,
    pub coordinates: Coordinates,
    pub foreground_bounds: Rect,
    /// Explicit one-shot permission, permitted app/window and known desktop.
    pub allowed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NodeState {
    /// Safe to walk children; never listed as a candidate.
    Container,
    /// Verified generic non-sensitive control; only geometry is read.
    Control,
    /// Unknown, protected, offscreen, or otherwise ineligible. Prune subtree.
    Refused,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Node {
    pub token: ObjectToken,
    pub scope: Scope,
    pub state: NodeState,
    pub bounds: Option<Rect>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hit {
    /// Independent, screen-wide foreground/z-order verification, not an
    /// app- or component-local getAccessibleAtPoint result on its own.
    GloballyTopmost {
        token: ObjectToken,
        scope: Scope,
    },
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    PermissionOrScope,
    ProviderUnavailable,
    MalformedTree,
    Limit,
    Deadline,
    Changed,
    HitUnverified,
}

/// Adapters must impose the absolute deadline on each operation, never issue
/// unbounded synchronous IPC, and obtain foreground independently of a
/// candidate. This contract does not guarantee termination of a broken adapter.
/// It deliberately has no action, accessibility name, or capture method.
pub trait ReadOnlyProvider {
    fn foreground(&mut self, deadline: Instant) -> Result<Scope, Refusal>;
    fn read_node(&mut self, token: ObjectToken, deadline: Instant) -> Result<Node, Refusal>;
    fn children(
        &mut self,
        token: ObjectToken,
        remaining: usize,
        deadline: Instant,
    ) -> Result<Vec<ObjectToken>, Refusal>;
    fn global_hit(&mut self, x: i32, y: i32, deadline: Instant) -> Result<Hit, Refusal>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Candidate {
    token: ObjectToken,
    bounds: Rect,
}

/// Inert geometry only, not a Windows semantic action, selector, or click.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReviewedGeometry(Rect);

impl ReviewedGeometry {
    pub fn bounds(self) -> Rect {
        self.0
    }
}

#[derive(Debug)]
pub struct ReviewBoard {
    scope: Scope,
    candidates: Vec<Candidate>,
    deadline: Instant,
}

fn native_rect(rect: Rect) -> bool {
    let endpoint = |origin: i64, length: i64| {
        length > 0
            && i32::try_from(origin).is_ok()
            && origin
                .checked_add(length)
                .is_some_and(|v| i32::try_from(v).is_ok())
    };
    endpoint(rect.x, rect.width) && endpoint(rect.y, rect.height)
}

fn inside(outer: Rect, inner: Rect) -> bool {
    native_rect(outer)
        && native_rect(inner)
        && inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

fn check_time(deadline: Instant) -> Result<(), Refusal> {
    if Instant::now() >= deadline {
        return Err(Refusal::Deadline);
    }
    Ok(())
}

fn query<T>(
    deadline: Instant,
    work: impl FnOnce(Instant) -> Result<T, Refusal>,
) -> Result<T, Refusal> {
    check_time(deadline)?;
    let result = work(deadline);
    check_time(deadline)?;
    result
}

fn check_scope(scope: Scope, expected: Scope) -> Result<(), Refusal> {
    if !scope.allowed {
        return Err(Refusal::PermissionOrScope);
    }
    if scope != expected {
        return Err(Refusal::Changed);
    }
    Ok(())
}

impl ReviewBoard {
    pub fn discover(provider: &mut impl ReadOnlyProvider) -> Result<Self, Refusal> {
        let deadline = Instant::now() + DISCOVERY_BUDGET;
        let scope = query(deadline, |until| provider.foreground(until))?;
        if !scope.allowed || !native_rect(scope.foreground_bounds) {
            return Err(Refusal::PermissionOrScope);
        }
        let mut stack = vec![(scope.foreground_window, 0)];
        let mut seen = HashSet::from([scope.foreground_window]);
        let mut candidates = Vec::new();
        while let Some((token, depth)) = stack.pop() {
            let node = query(deadline, |until| provider.read_node(token, until))?;
            if node.scope != scope || node.token != token {
                return Err(Refusal::Changed);
            }
            match node.state {
                NodeState::Refused => {}
                NodeState::Control => {
                    if let Some(bounds) =
                        node.bounds.filter(|&r| inside(scope.foreground_bounds, r))
                    {
                        candidates.push(Candidate { token, bounds });
                    }
                }
                NodeState::Container => {
                    let max = (MAX_NODES - seen.len()).min(MAX_CHILDREN);
                    let children = query(deadline, |until| provider.children(token, max, until))?;
                    if children.len() > max || (depth >= MAX_DEPTH && !children.is_empty()) {
                        return Err(Refusal::Limit);
                    }
                    for child in children.into_iter().rev() {
                        if !seen.insert(child) {
                            return Err(Refusal::MalformedTree);
                        }
                        stack.push((child, depth + 1));
                    }
                }
            }
        }
        check_scope(query(deadline, |until| provider.foreground(until))?, scope)?;
        Ok(Self {
            scope,
            candidates,
            deadline: Instant::now() + MAX_LEASE,
        })
    }

    /// Only emit the initial geometry while the provider reports a fresh,
    /// unchanged foreground and layout. Geometry remains provisional until
    /// the exact object is independently rechecked.
    pub fn candidates_for_paint(
        &mut self,
        provider: &mut impl ReadOnlyProvider,
    ) -> Result<impl Iterator<Item = ReviewedGeometry> + '_, Refusal> {
        let deadline = (Instant::now() + RECHECK_BUDGET).min(self.deadline);
        let current = query(deadline, |until| provider.foreground(until));
        if let Err(reason) = current.and_then(|scope| check_scope(scope, self.scope)) {
            // Do not revive an old frame after focus moves away and returns.
            self.deadline = Instant::now();
            return Err(reason);
        }
        Ok(self.candidates.iter().map(|c| ReviewedGeometry(c.bounds)))
    }

    /// Recheck a board row once. Its row number addresses the private in-memory
    /// board, not a current native list index. Identical bounds alone never
    /// identify a replacement, and a moved control requires rediscovery.
    pub fn recheck_row(
        self,
        provider: &mut impl ReadOnlyProvider,
        row: usize,
    ) -> Result<ReviewedGeometry, Refusal> {
        let deadline = (Instant::now() + RECHECK_BUDGET).min(self.deadline);
        check_time(deadline)?;
        let Candidate { token, bounds } = *self.candidates.get(row).ok_or(Refusal::Changed)?;
        check_scope(
            query(deadline, |until| provider.foreground(until))?,
            self.scope,
        )?;
        let fresh = query(deadline, |until| provider.read_node(token, until))?;
        if fresh.state != NodeState::Control
            || fresh.scope != self.scope
            || fresh.token != token
            || fresh.bounds != Some(bounds)
        {
            return Err(Refusal::Changed);
        }
        let x = i32::try_from(bounds.x + bounds.width / 2).map_err(|_| Refusal::Changed)?;
        let y = i32::try_from(bounds.y + bounds.height / 2).map_err(|_| Refusal::Changed)?;
        match query(deadline, |until| provider.global_hit(x, y, until))? {
            Hit::GloballyTopmost { token: hit, scope } if hit == token && scope == self.scope => {}
            _ => return Err(Refusal::HitUnverified),
        }
        check_scope(
            query(deadline, |until| provider.foreground(until))?,
            self.scope,
        )?;
        Ok(ReviewedGeometry(bounds))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn tok(n: u64) -> ObjectToken {
        ObjectToken(NonZeroU64::new(n).unwrap())
    }

    struct Fixture {
        scope: Scope,
        nodes: HashMap<ObjectToken, Node>,
        links: HashMap<ObjectToken, Vec<ObjectToken>>,
        hits: usize,
        reads: usize,
        scope_reads: usize,
        change_on_scope_read: Option<usize>,
        hit: Hit,
    }
    impl Fixture {
        fn new(coordinates: Coordinates) -> Self {
            let scope = Scope {
                connection: tok(1).0,
                process: NonZeroU32::new(7).unwrap(),
                process_instance: tok(21).0,
                foreground_window: tok(1),
                foreground_revision: tok(100).0,
                layout_revision: tok(200).0,
                coordinates,
                foreground_bounds: Rect::new(-100, -20, 150, 100),
                allowed: true,
            };
            let mk = |id, state, bounds| Node {
                token: tok(id),
                state,
                bounds,
                scope,
            };
            let bounds = Rect::new(-80, -10, 20, 10);
            Self {
                scope,
                nodes: HashMap::from([
                    (tok(1), mk(1, NodeState::Container, None)),
                    (tok(2), mk(2, NodeState::Control, Some(bounds))),
                    (tok(3), mk(3, NodeState::Refused, Some(bounds))),
                ]),
                links: HashMap::from([(tok(1), vec![tok(2), tok(3)]), (tok(3), vec![tok(4)])]),
                hits: 0,
                reads: 0,
                scope_reads: 0,
                change_on_scope_read: None,
                hit: Hit::GloballyTopmost {
                    token: tok(2),
                    scope,
                },
            }
        }
    }
    impl ReadOnlyProvider for Fixture {
        fn foreground(&mut self, _: Instant) -> Result<Scope, Refusal> {
            self.scope_reads += 1;
            if self.change_on_scope_read == Some(self.scope_reads) {
                return Ok(Scope {
                    foreground_revision: tok(110).0,
                    ..self.scope
                });
            }
            Ok(self.scope)
        }
        fn read_node(&mut self, token: ObjectToken, _: Instant) -> Result<Node, Refusal> {
            self.reads += 1;
            self.nodes
                .get(&token)
                .copied()
                .ok_or(Refusal::ProviderUnavailable)
        }
        fn children(
            &mut self,
            token: ObjectToken,
            _: usize,
            _: Instant,
        ) -> Result<Vec<ObjectToken>, Refusal> {
            Ok(self.links.get(&token).cloned().unwrap_or_default())
        }
        fn global_hit(&mut self, x: i32, y: i32, _: Instant) -> Result<Hit, Refusal> {
            self.hits += 1;
            assert_eq!((x, y), (-70, -5));
            Ok(self.hit)
        }
    }

    #[test]
    fn bounded_discovery_prunes_sensitive_children_and_rechecks_two_coordinate_spaces() {
        for space in [
            Coordinates::AxGlobalPoints,
            Coordinates::AtSpiX11ScreenPixels,
        ] {
            let mut p = Fixture::new(space);
            let mut board = ReviewBoard::discover(&mut p).unwrap();
            assert_eq!(p.reads, 3); // token 4 below a refused node was never read
            assert_eq!(p.hits, 0);
            let first = board.candidates_for_paint(&mut p).unwrap().next().unwrap();
            assert_eq!(board.recheck_row(&mut p, 0).unwrap(), first);
            assert_eq!(p.hits, 1);
        }
    }

    #[test]
    fn denied_scope_reads_no_nodes_and_cycle_or_child_budget_fails_closed() {
        let mut p = Fixture::new(Coordinates::AtSpiX11ScreenPixels);
        p.scope.allowed = false;
        assert_eq!(
            ReviewBoard::discover(&mut p).unwrap_err(),
            Refusal::PermissionOrScope
        );
        assert_eq!(p.reads, 0);
        p.scope.allowed = true;
        p.links.insert(tok(1), vec![tok(1)]);
        assert_eq!(
            ReviewBoard::discover(&mut p).unwrap_err(),
            Refusal::MalformedTree
        );
        p.links
            .insert(tok(1), (2..=(2 + MAX_CHILDREN as u64)).map(tok).collect());
        assert_eq!(ReviewBoard::discover(&mut p).unwrap_err(), Refusal::Limit);
    }

    #[test]
    fn equal_bounds_cannot_replace_native_identity_and_local_hit_is_not_global() {
        let mut p = Fixture::new(Coordinates::AxGlobalPoints);
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.nodes.get_mut(&tok(2)).unwrap().token = tok(7);
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::Changed));
        assert_eq!(p.hits, 0);
        p.nodes.get_mut(&tok(2)).unwrap().token = tok(2);
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.hit = Hit::Unverified;
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::HitUnverified));
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.hit = Hit::GloballyTopmost {
            token: tok(9),
            scope: p.scope,
        };
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::HitUnverified));
    }

    #[test]
    fn after_hit_foreground_and_connection_are_rechecked_before_any_geometry() {
        let mut p = Fixture::new(Coordinates::AxGlobalPoints);
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.change_on_scope_read = Some(4); // after hit, not just before
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::Changed));
        assert_eq!(p.hits, 1);
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.scope.connection = tok(9).0;
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::Changed));
        assert_eq!(p.hits, 1);
    }

    #[test]
    fn no_geometry_for_moved_or_out_of_bounds_target_or_expired_board() {
        let mut p = Fixture::new(Coordinates::AtSpiX11ScreenPixels);
        let board = ReviewBoard::discover(&mut p).unwrap();
        p.nodes.get_mut(&tok(2)).unwrap().bounds = Some(Rect::new(-80, -9, 20, 10));
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::Changed));
        p.nodes.get_mut(&tok(2)).unwrap().bounds = Some(Rect::new(i64::MAX, 0, 2, 2));
        let mut board = ReviewBoard::discover(&mut p).unwrap();
        assert_eq!(board.candidates_for_paint(&mut p).unwrap().count(), 0);
        board.deadline = Instant::now();
        assert_eq!(board.recheck_row(&mut p, 0), Err(Refusal::Deadline));
        assert_eq!(p.hits, 0);
    }
    #[test]
    fn denied_or_changed_layout_cannot_paint_or_revive_a_previous_board() {
        let mut p = Fixture::new(Coordinates::AtSpiX11ScreenPixels);
        let mut board = ReviewBoard::discover(&mut p).unwrap();
        let original = p.scope;
        p.scope.layout_revision = tok(555).0;
        assert!(matches!(
            board.candidates_for_paint(&mut p),
            Err(Refusal::Changed)
        ));
        p.scope = original;
        assert!(matches!(
            board.candidates_for_paint(&mut p),
            Err(Refusal::Deadline)
        ));
        let mut reset = ReviewBoard::discover(&mut p).unwrap();
        assert_eq!(reset.candidates_for_paint(&mut p).unwrap().count(), 1);
    }
}
