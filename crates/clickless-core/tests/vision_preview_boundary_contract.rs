//! Executable contract for an optional, one-frame, paint-only OCR preview.
//! Fake capability and privacy witnesses only. No native provider, pixels,
//! UI attachment, persistence, telemetry, or input dispatch are present here.
use clickless_core::hints::snapshot::WindowIdentity;

const MAX_SIDE: u32 = 1024;
const MAX_BGRA_BYTES: u32 = MAX_SIDE * MAX_SIDE * 4;
const MAX_AGE_MS: u64 = 300;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Lease {
    owner: WindowIdentity,
    rect: [i32; 4],
    geometry_epoch: u64,
    consent_epoch: u64,
    policy_epoch: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Privacy {
    ApprovedTestSurface,
    ExcludedApp,
    ProtectedContent,
    Unknown,
}

#[derive(Clone, Copy)]
struct Context {
    lease: Lease,
    enabled: bool,
    interactive_desktop: bool,
    privacy: Privacy,
    // Separate from consent; a provider can be missing or not ready.
    offline_provider_ready: bool,
    target_visible: bool,
}

impl Context {
    fn authorized(self) -> bool {
        self.enabled
            && self.interactive_desktop
            && self.privacy == Privacy::ApprovedTestSurface
            && self.offline_provider_ready
            && self.target_visible
            && self.lease.owner.token != 0
            && self.lease.owner.process_id != 0
            && self.lease.owner.process_creation != 0
            && self.lease.consent_epoch != 0
            && self.lease.geometry_epoch != 0
            && self.lease.policy_epoch != 0
            && self.dimensions().is_some()
    }

    fn dimensions(self) -> Option<(u32, u32)> {
        let [left, top, right, bottom] = self.lease.rect;
        let w = right.checked_sub(left)?.try_into().ok()?;
        let h = bottom.checked_sub(top)?.try_into().ok()?;
        (w > 0 && h > 0 && w <= MAX_SIDE && h <= MAX_SIDE).then_some((w, h))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Request {
    serial: u64,
    lease: Lease,
    armed_at: u64,
    deadline: u64,
}

#[derive(Clone, Copy)]
struct FrameDescriptor {
    request: Request,
    width: u32,
    height: u32,
    stride: u32,
    byte_size: u32,
}

// Even the fake runtime returns a distinct non-input type. Do not put OCR
// geometry in Candidate, SelectionToken, ProviderPoint, or provider history.
#[derive(Clone, Copy)]
struct PaintOnly {
    request: Request,
}

#[derive(Default)]
struct Boundary {
    // The trusted edge ledger retains generations, never frames or text.
    last_edge: u64,
    last_time: Option<u64>,
    issued: Option<Request>,
    awaiting: Option<Request>,
    painted: Option<PaintOnly>,
}

impl Boundary {
    fn abort(&mut self) {
        self.issued = None;
        self.awaiting = None;
        self.painted = None;
    }

    fn observe(&mut self, live: Context, now: u64) {
        if self.last_time.is_some_and(|last| now < last) {
            self.abort();
            return;
        }
        self.last_time = Some(now);
        let invalid = [self.issued, self.awaiting, self.painted.map(|p| p.request)]
            .into_iter()
            .flatten()
            .any(|request| !Self::valid(request, live, now));
        if invalid {
            self.abort();
        }
    }

    fn valid(request: Request, live: Context, now: u64) -> bool {
        live.authorized()
            && live.lease == request.lease
            && (request.armed_at..request.deadline).contains(&now)
    }

    // Receives a once-only, explicit post-picker consent edge. A profile
    // checkbox, foreground visit, automatic fallback, or key repeat is not it.
    fn arm(&mut self, edge: u64, live: Context, now: u64) -> Option<Request> {
        self.observe(live, now);
        if edge <= self.last_edge {
            return None;
        }
        self.last_edge = edge;
        self.abort();
        if self.last_time != Some(now) || !live.authorized() {
            return None;
        }
        let request = Request {
            serial: edge,
            lease: live.lease,
            armed_at: now,
            deadline: now.checked_add(MAX_AGE_MS)?,
        };
        self.issued = Some(request);
        Some(request)
    }

    fn permit_one_frame(&mut self, request: Request, live: Context, now: u64) -> bool {
        self.observe(live, now);
        if self.issued != Some(request) {
            return false;
        }
        self.issued = None;
        self.awaiting = Some(request);
        true
    }

    fn finish(&mut self, frame: FrameDescriptor, live: Context, now: u64) -> bool {
        self.observe(live, now);
        if self.awaiting != Some(frame.request) {
            return false;
        }
        self.awaiting = None;
        let Some((width, height)) = live.dimensions() else {
            return false;
        };
        if (frame.width, frame.height) != (width, height)
            || frame.stride < width * 4
            || frame.stride > MAX_SIDE * 4
            || frame.stride.checked_mul(frame.height) != Some(frame.byte_size)
            || frame.byte_size > MAX_BGRA_BYTES
        {
            return false;
        }
        self.painted = Some(PaintOnly {
            request: frame.request,
        });
        true
    }

    fn paint_visible(&mut self, live: Context, now: u64) -> bool {
        self.observe(live, now);
        self.painted.is_some()
    }
}

fn context() -> Context {
    Context {
        lease: Lease {
            owner: WindowIdentity {
                token: 7,
                process_id: 9,
                process_creation: 1390,
                revision: 3,
            },
            rect: [-2, 15, 98, 215],
            geometry_epoch: 10,
            consent_epoch: 1,
            policy_epoch: 2,
        },
        enabled: true,
        interactive_desktop: true,
        privacy: Privacy::ApprovedTestSurface,
        offline_provider_ready: true,
        target_visible: true,
    }
}

fn frame(request: Request) -> FrameDescriptor {
    FrameDescriptor {
        request,
        width: 100,
        height: 200,
        stride: 416,
        byte_size: 83_200,
    }
}

fn rejection_cases() -> [fn(&mut Context); 16] {
    [
        |c| c.enabled = false,
        |c| c.interactive_desktop = false,
        |c| c.privacy = Privacy::ExcludedApp,
        |c| c.privacy = Privacy::ProtectedContent,
        |c| c.privacy = Privacy::Unknown,
        |c| c.offline_provider_ready = false,
        |c| c.target_visible = false,
        |c| c.lease.owner.token += 1,
        |c| c.lease.owner.process_id += 1,
        |c| c.lease.owner.process_creation += 1,
        |c| c.lease.owner.revision += 1,
        |c| c.lease.geometry_epoch += 1,
        |c| c.lease.rect[0] += 1,
        |c| c.lease.consent_epoch += 1,
        |c| c.lease.consent_epoch = 0,
        |c| c.lease.policy_epoch += 1,
    ]
}

#[test]
fn no_capture_without_explicit_fresh_edge_and_known_safe_scope() {
    let live = context();
    let mut b = Boundary::default();
    assert!(b.arm(0, live, 10).is_none());
    for i in [0, 1, 2, 3, 4, 5, 6, 14] {
        let mut blocked = live;
        rejection_cases()[i](&mut blocked);
        let edge = i as u64 + 1;
        assert!(b.arm(edge, blocked, 10).is_none());
        assert!(
            b.arm(edge, live, 11).is_none(),
            "same gesture must not retry"
        );
    }
    for rect in [
        [0, 0, 0, 10],
        [40, 0, 20, 10],
        [0, 0, 1025, 20],
        [i32::MIN, 0, i32::MAX, 5],
    ] {
        let mut blocked = live;
        blocked.lease.rect = rect;
        assert!(Boundary::default().arm(1, blocked, 11).is_none());
    }
    assert!(b.arm(99, live, u64::MAX).is_none());
}

#[test]
fn one_gesture_one_frame_one_read_only_preview_and_no_replay() {
    let live = context();
    let mut b = Boundary::default();
    let request = b.arm(7, live, 5).unwrap();
    assert!(b.arm(7, live, 6).is_none());
    assert!(b.permit_one_frame(request, live, 7));
    assert!(!b.permit_one_frame(request, live, 8));
    assert!(b.finish(frame(request), live, 9));
    assert!(!b.finish(frame(request), live, 10));
    assert!(b.paint_visible(live, 304));
    assert!(!b.paint_visible(live, 305));
    assert!(b.arm(7, live, 306).is_none());
    let fresh = b.arm(8, live, 306).unwrap();
    assert!(b.permit_one_frame(fresh, live, 307));
    assert!(b.finish(frame(fresh), live, 308));
}

#[test]
fn scope_and_privacy_are_rechecked_before_capture_after_callback_and_at_paint() {
    let live = context();
    for revoke in rejection_cases() {
        let mut changed = live;
        revoke(&mut changed);
        let mut b = Boundary::default();
        let before_capture = b.arm(1, live, 1).unwrap();
        assert!(!b.permit_one_frame(before_capture, changed, 2));
        assert!(!b.permit_one_frame(before_capture, live, 3));

        let before_finish = b.arm(2, live, 4).unwrap();
        assert!(b.permit_one_frame(before_finish, live, 5));
        assert!(!b.finish(frame(before_finish), changed, 6));
        assert!(!b.finish(frame(before_finish), live, 7));

        let before_paint = b.arm(3, live, 8).unwrap();
        assert!(b.permit_one_frame(before_paint, live, 9));
        assert!(b.finish(frame(before_paint), live, 10));
        assert!(!b.paint_visible(changed, 11));
        assert!(!b.paint_visible(live, 12));
    }
}

#[test]
fn late_result_does_not_consume_the_current_request() {
    let live = context();
    let mut b = Boundary::default();
    let old = b.arm(1, live, 10).unwrap();
    assert!(b.permit_one_frame(old, live, 11));
    b.abort();
    let new = b.arm(2, live, 20).unwrap();
    assert!(!b.permit_one_frame(old, live, 21));
    assert!(b.permit_one_frame(new, live, 22));
    assert!(!b.finish(frame(old), live, 23));
    assert!(b.finish(frame(new), live, 24));
    assert!(b.paint_visible(live, 25));
}

#[test]
fn over_deadline_or_reversed_clock_retires_pending_scope() {
    let live = context();
    let mut b = Boundary::default();
    let aged = b.arm(1, live, 1).unwrap();
    assert!(b.permit_one_frame(aged, live, 2));
    assert!(!b.finish(frame(aged), live, 301));
    assert!(!b.paint_visible(live, 302));
    let reversed = b.arm(2, live, 310).unwrap();
    assert!(!b.permit_one_frame(reversed, live, 309));
    assert!(!b.permit_one_frame(reversed, live, 311));
    assert!(b.arm(3, live, 312).is_some());
}

#[test]
fn malformed_frame_does_not_retry_under_original_consent() {
    let live = context();
    let mutations: [fn(&mut FrameDescriptor); 6] = [
        |f| f.width -= 1,
        |f| f.height += 1,
        |f| f.stride = 399,
        |f| f.stride = u32::MAX,
        |f| f.byte_size -= 1,
        |f| f.byte_size = MAX_BGRA_BYTES + 1,
    ];
    let mut b = Boundary::default();
    for (i, mutate) in mutations.into_iter().enumerate() {
        let time = i as u64 * 10;
        let request = b.arm(i as u64 + 1, live, time).unwrap();
        assert!(b.permit_one_frame(request, live, time + 1));
        let mut invalid = frame(request);
        mutate(&mut invalid);
        assert!(!b.finish(invalid, live, time + 2));
        assert!(!b.finish(frame(request), live, time + 3));
        assert!(!b.paint_visible(live, time + 4));
    }
}
