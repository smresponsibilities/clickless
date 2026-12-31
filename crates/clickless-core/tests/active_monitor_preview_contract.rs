use clickless_core::grid::Rect;
use clickless_core::hints::active_monitor_preview::{
    ActiveMonitorPreview, DisplayWitness, MonitorPreviewWitness, PreviewDenied,
};
use clickless_core::hints::lifecycle::Scope;
use clickless_core::hints::snapshot::{CoordinateSpace, MAX_MONITORS, WindowIdentity};

fn display(id: u64, x: i64, scale_percent: u32) -> DisplayWitness {
    DisplayWitness {
        id,
        bounds: Rect::new(x, 0, 1920, 960),
        scale_percent,
    }
}

fn fixture() -> (MonitorPreviewWitness, [DisplayWitness; 2], Rect) {
    (
        MonitorPreviewWitness {
            enabled_and_permitted: true,
            scope: Scope {
                worker_epoch: 4,
                window: WindowIdentity {
                    token: 200,
                    process_id: 15,
                    process_creation: 767,
                    revision: 70,
                },
            },
            board_generation: 3,
            topology_revision: 22,
            space: CoordinateSpace::WindowsPhysicalPixels,
            active_display: 2,
            foreground_rect: Rect::new(-120, 30, 220, 610),
        },
        [display(1, 0, 100), display(2, -1920, 150)],
        Rect::new(-100, 160, 25, 18),
    )
}

#[test]
fn projects_only_owner_badges_to_selected_secondary_monitor() {
    let (witness, mut topology, left_badge) = fixture();
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 10).unwrap();
    topology.swap(0, 1); // OS enumeration order is not display identity.
    assert_eq!(
        preview
            .paint(witness, &topology, 11, left_badge)
            .unwrap()
            .unwrap()
            .bounds_for_paint(),
        left_badge
    );
    for outside in [
        Rect::new(-12, 160, 25, 18),      // monitor seam
        Rect::new(1, 160, 25, 18),        // right display
        Rect::new(-160, 160, 25, 18),     // outside owner
        Rect::new(-100, 20, 25, 18),      // title/outside owner
        Rect::new(-100, 120, -25, 18),    // invalid
        Rect::new(i64::MAX, 160, 25, 18), // overflow
    ] {
        assert_eq!(preview.paint(witness, &topology, 12, outside), Ok(None));
    }
    assert!(
        preview
            .paint(witness, &topology, 13, left_badge)
            .unwrap()
            .is_some()
    );
}

#[test]
fn disabled_absent_mirrored_duplicate_and_unknown_are_not_defaulted() {
    let (witness, topology, _) = fixture();
    for (candidate, expected) in [
        (
            MonitorPreviewWitness {
                enabled_and_permitted: false,
                ..witness
            },
            PreviewDenied::NotEnabled,
        ),
        (
            MonitorPreviewWitness {
                active_display: 3,
                ..witness
            },
            PreviewDenied::DisplayMissing,
        ),
        (
            MonitorPreviewWitness {
                active_display: 0,
                ..witness
            },
            PreviewDenied::NativeScopeUnverified,
        ),
        (
            MonitorPreviewWitness {
                space: CoordinateSpace::QuartzLogicalPoints,
                ..witness
            },
            PreviewDenied::NativeScopeUnverified,
        ),
        (
            MonitorPreviewWitness {
                foreground_rect: Rect::new(70, 30, 20, 70),
                ..witness
            },
            PreviewDenied::OutsideForeground,
        ),
        (
            MonitorPreviewWitness {
                foreground_rect: Rect::new(i64::MAX, 0, 5, 5),
                ..witness
            },
            PreviewDenied::NativeScopeUnverified,
        ),
    ] {
        assert_eq!(
            ActiveMonitorPreview::open(candidate, &topology, 10).unwrap_err(),
            expected
        );
    }
    for malformed in [
        vec![],
        vec![topology[0]; 1 + MAX_MONITORS],
        vec![display(2, 0, 100), topology[1]],
        vec![display(1, -1920, 100), topology[1]],
        vec![display(1, -1920, 0), topology[1]],
        vec![display(1, i64::MAX, 100), topology[1]],
    ] {
        assert_eq!(
            ActiveMonitorPreview::open(witness, &malformed, 10).unwrap_err(),
            PreviewDenied::DisplayLayoutInvalid
        );
    }
}

#[test]
fn current_owner_monitor_policy_and_board_changes_permanently_retire_paint() {
    let (witness, topology, badge) = fixture();
    let changes: [fn(&mut MonitorPreviewWitness); 11] = [
        |w| w.enabled_and_permitted = false,
        |w| w.scope.worker_epoch += 1,
        |w| w.scope.window.token += 1,
        |w| w.scope.window.process_id += 1,
        |w| w.scope.window.process_creation += 1,
        |w| w.scope.window.revision += 1,
        |w| w.board_generation += 1,
        |w| w.topology_revision += 1,
        |w| w.space = CoordinateSpace::X11RootPixels,
        |w| w.active_display = 1,
        |w| w.foreground_rect.x += 1,
    ];
    for change in changes {
        let mut preview = ActiveMonitorPreview::open(witness, &topology, 10).unwrap();
        let mut changed = witness;
        change(&mut changed);
        assert_eq!(
            preview.paint(changed, &topology, 11, badge),
            Err(PreviewDenied::Stale)
        );
        assert_eq!(
            preview.paint(witness, &topology, 12, badge),
            Err(PreviewDenied::Stale)
        );
        assert!(
            ActiveMonitorPreview::open(witness, &topology, 13)
                .unwrap()
                .paint(witness, &topology, 14, badge)
                .unwrap()
                .is_some()
        );
    }
}

#[test]
fn dpi_or_monitor_changes_close_even_if_platform_forgets_to_bump_revision() {
    let (witness, topology, badge) = fixture();
    for changed in [
        vec![topology[0], display(2, -1920, 125)],
        vec![topology[0], display(2, -1936, 150)],
        vec![topology[1]], // inactive monitor detached
        vec![topology[0]], // active monitor detached
        vec![topology[0], topology[1], display(3, 4000, 100)],
    ] {
        let mut preview = ActiveMonitorPreview::open(witness, &topology, 1).unwrap();
        assert_eq!(
            preview.paint(witness, &changed, 2, badge),
            Err(PreviewDenied::Stale)
        );
        assert_eq!(
            preview.paint(witness, &topology, 3, badge),
            Err(PreviewDenied::Stale)
        );
    }
}

#[test]
fn cancel_expire_or_clock_rollback_never_revives_prior_geometry() {
    let (witness, topology, badge) = fixture();
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 1).unwrap();
    assert!(
        preview
            .paint(witness, &topology, 20_000, badge)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        preview.paint(witness, &topology, 20_001, badge),
        Err(PreviewDenied::Stale)
    );
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 10).unwrap();
    assert_eq!(
        preview.paint(witness, &topology, 9, badge),
        Err(PreviewDenied::Stale)
    );
    assert_eq!(
        preview.paint(witness, &topology, 11, badge),
        Err(PreviewDenied::Stale)
    );
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 20).unwrap();
    preview.cancel();
    assert_eq!(
        preview.paint(witness, &topology, 21, badge),
        Err(PreviewDenied::Stale)
    );
}

#[test]
fn complete_frame_is_filtered_before_it_is_returned_and_not_spliced_across_witnesses() {
    let (witness, mut topology, first) = fixture();
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 10).unwrap();
    let second = Rect::new(-100, 190, 25, 18);
    let seam = Rect::new(-5, 160, 25, 18);
    let past_window = Rect::new(-200, 160, 25, 18);
    topology.swap(0, 1);
    let badges = [first, seam, second, past_window];
    let frame = preview
        .paint_frame(witness, &topology, 11, &badges)
        .unwrap();
    assert_eq!(
        frame
            .into_iter()
            .map(|b| b.bounds_for_paint())
            .collect::<Vec<_>>(),
        [first, second]
    );
    let moved = MonitorPreviewWitness {
        board_generation: witness.board_generation + 1,
        ..witness
    };
    assert_eq!(
        preview.paint_frame(moved, &topology, 12, &badges),
        Err(PreviewDenied::Stale)
    );
    assert_eq!(
        preview.paint_frame(witness, &topology, 13, &badges),
        Err(PreviewDenied::Stale)
    );
}

#[test]
fn over_limit_frame_fails_closed_before_returning_valid_prefix_and_reopen_recovers() {
    use clickless_core::hints::MAX_TARGETS;
    let (witness, topology, badge) = fixture();
    let mut preview = ActiveMonitorPreview::open(witness, &topology, 10).unwrap();
    let over = vec![badge; MAX_TARGETS + 1];
    assert_eq!(
        preview.paint_frame(witness, &topology, 11, &over),
        Err(PreviewDenied::BoardTooLarge)
    );
    assert_eq!(
        preview.paint(witness, &topology, 12, badge),
        Err(PreviewDenied::Stale)
    );
    let mut reopened = ActiveMonitorPreview::open(witness, &topology, 13).unwrap();
    assert_eq!(
        reopened
            .paint_frame(witness, &topology, 14, &over[..MAX_TARGETS])
            .unwrap()
            .len(),
        MAX_TARGETS
    );
}
