//! Fixed-width, text-free snapshot and selection payloads.
//! Counts and exact lengths are validated before allocating vectors.
use super::{FrameError, MAX_PAYLOAD};
use crate::grid::Rect;
use crate::hints::snapshot::{
    Candidate, CoordinateSpace, DiscoverySnapshot, MAX_MONITORS, Monitor, PointOrigin,
    SelectionToken, SemanticRole, WindowIdentity,
};
use crate::hints::{MAX_TARGETS, Target};

const WINDOW_BYTES: usize = 28;
const MONITOR_BYTES: usize = 36;
const CANDIDATE_BYTES: usize = 60;
const SNAPSHOT_HEADER: usize = 16 + WINDOW_BYTES + 12;
const TOKEN_BYTES: usize = 16 + WINDOW_BYTES + CANDIDATE_BYTES;

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], FrameError> {
        let (head, rest) = self.0.split_at_checked(N).ok_or(FrameError::WrongLength)?;
        self.0 = rest;
        head.try_into().map_err(|_| FrameError::WrongLength)
    }

    fn u64(&mut self) -> Result<u64, FrameError> {
        Ok(u64::from_le_bytes(self.take()?))
    }

    fn u32(&mut self) -> Result<u32, FrameError> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn i64(&mut self) -> Result<i64, FrameError> {
        Ok(i64::from_le_bytes(self.take()?))
    }

    fn rect(&mut self) -> Result<Rect, FrameError> {
        Ok(Rect::new(
            self.i64()?,
            self.i64()?,
            self.i64()?,
            self.i64()?,
        ))
    }

    fn window(&mut self) -> Result<WindowIdentity, FrameError> {
        Ok(WindowIdentity {
            token: self.u64()?,
            process_id: self.u32()?,
            process_creation: self.u64()?,
            revision: self.u64()?,
        })
    }

    fn candidate(&mut self) -> Result<Candidate, FrameError> {
        let target = Target {
            id: self.u64()?,
            bounds: self.rect()?,
        };
        let point = (self.i64()?, self.i64()?);
        let [origin, role, password, reserved] = self.take()?;
        let point_origin = match origin {
            1 => PointOrigin::ProviderPoint,
            2 => PointOrigin::InferredCenter,
            _ => return Err(FrameError::BadFlags),
        };
        let role = match role {
            1 => SemanticRole::Button,
            2 => SemanticRole::Link,
            3 => SemanticRole::Toggle,
            4 => SemanticRole::ComboBox,
            5 => SemanticRole::MenuItem,
            6 => SemanticRole::Tab,
            7 => SemanticRole::ListItem,
            8 => SemanticRole::TreeItem,
            9 => SemanticRole::Edit,
            10 => SemanticRole::Document,
            11 => SemanticRole::Other,
            _ => return Err(FrameError::BadFlags),
        };
        if password > 1 || reserved != 0 {
            return Err(FrameError::BadFlags);
        }
        Ok(Candidate {
            target,
            point,
            point_origin,
            role,
            is_password: password != 0,
        })
    }
}

fn write_rect(out: &mut Vec<u8>, rect: Rect) {
    for value in [rect.x, rect.y, rect.width, rect.height] {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn write_window(out: &mut Vec<u8>, window: WindowIdentity) {
    out.extend_from_slice(&window.token.to_le_bytes());
    out.extend_from_slice(&window.process_id.to_le_bytes());
    out.extend_from_slice(&window.process_creation.to_le_bytes());
    out.extend_from_slice(&window.revision.to_le_bytes());
}

fn write_candidate(out: &mut Vec<u8>, candidate: Candidate) {
    out.extend_from_slice(&candidate.target.id.to_le_bytes());
    write_rect(out, candidate.target.bounds);
    out.extend_from_slice(&candidate.point.0.to_le_bytes());
    out.extend_from_slice(&candidate.point.1.to_le_bytes());
    let origin = match candidate.point_origin {
        PointOrigin::ProviderPoint => 1,
        PointOrigin::InferredCenter => 2,
    };
    let role = match candidate.role {
        SemanticRole::Button => 1,
        SemanticRole::Link => 2,
        SemanticRole::Toggle => 3,
        SemanticRole::ComboBox => 4,
        SemanticRole::MenuItem => 5,
        SemanticRole::Tab => 6,
        SemanticRole::ListItem => 7,
        SemanticRole::TreeItem => 8,
        SemanticRole::Edit => 9,
        SemanticRole::Document => 10,
        SemanticRole::Other => 11,
    };
    out.extend_from_slice(&[origin, role, u8::from(candidate.is_password), 0]);
}

pub fn encode_snapshot(snapshot: &DiscoverySnapshot) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&snapshot.worker_epoch().to_le_bytes());
    out.extend_from_slice(&snapshot.generation().to_le_bytes());
    write_window(&mut out, snapshot.window());
    let space = match snapshot.coordinate_space() {
        CoordinateSpace::WindowsPhysicalPixels => 1,
        CoordinateSpace::QuartzLogicalPoints => 2,
        CoordinateSpace::X11RootPixels => 3,
    };
    out.extend_from_slice(&[space, u8::from(snapshot.truncated()), 0, 0]);
    out.extend_from_slice(&(snapshot.monitors().len() as u32).to_le_bytes());
    out.extend_from_slice(&(snapshot.candidates().len() as u32).to_le_bytes());
    for monitor in snapshot.monitors() {
        write_rect(&mut out, monitor.bounds);
        out.extend_from_slice(&monitor.scale_percent.to_le_bytes());
    }
    for candidate in snapshot.candidates() {
        write_candidate(&mut out, *candidate);
    }
    out
}

pub fn decode_snapshot(payload: &[u8]) -> Result<DiscoverySnapshot, FrameError> {
    if payload.len() > MAX_PAYLOAD {
        return Err(FrameError::Oversize);
    }
    let mut r = Reader(payload);
    let epoch = r.u64()?;
    let generation = r.u64()?;
    let window = r.window()?;
    let [space, truncated, reserved_a, reserved_b] = r.take::<4>()?;
    if truncated > 1 || reserved_a != 0 || reserved_b != 0 {
        return Err(FrameError::BadFlags);
    }
    let space = match space {
        1 => CoordinateSpace::WindowsPhysicalPixels,
        2 => CoordinateSpace::QuartzLogicalPoints,
        3 => CoordinateSpace::X11RootPixels,
        _ => return Err(FrameError::BadFlags),
    };
    let monitors = r.u32()? as usize;
    let candidates = r.u32()? as usize;
    if monitors > MAX_MONITORS || candidates > MAX_TARGETS {
        return Err(FrameError::Oversize);
    }
    if payload.len() != SNAPSHOT_HEADER + monitors * MONITOR_BYTES + candidates * CANDIDATE_BYTES {
        return Err(FrameError::WrongLength);
    }
    let mut display_records = Vec::with_capacity(monitors);
    for _ in 0..monitors {
        display_records.push(Monitor {
            bounds: r.rect()?,
            scale_percent: r.u32()?,
        });
    }
    let mut target_records = Vec::with_capacity(candidates);
    for _ in 0..candidates {
        target_records.push(r.candidate()?);
    }
    DiscoverySnapshot::new(
        epoch,
        generation,
        window,
        space,
        display_records,
        target_records,
    )
    .map(|snapshot| snapshot.with_truncated(truncated != 0))
    .map_err(|_| FrameError::BadIdentity)
}

pub fn encode_token(token: SelectionToken) -> Vec<u8> {
    let mut out = Vec::with_capacity(TOKEN_BYTES);
    out.extend_from_slice(&token.worker_epoch.to_le_bytes());
    out.extend_from_slice(&token.generation.to_le_bytes());
    write_window(&mut out, token.window);
    write_candidate(&mut out, token.candidate);
    out
}

pub fn decode_token(payload: &[u8]) -> Result<SelectionToken, FrameError> {
    if payload.len() != TOKEN_BYTES {
        return Err(FrameError::WrongLength);
    }
    let mut r = Reader(payload);
    let token = SelectionToken {
        worker_epoch: r.u64()?,
        generation: r.u64()?,
        window: r.window()?,
        candidate: r.candidate()?,
    };
    if token.worker_epoch == 0 || token.generation == 0 || token.window.token == 0 {
        return Err(FrameError::BadIdentity);
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(count: usize) -> DiscoverySnapshot {
        let candidates = (0..count)
            .map(|id| Candidate {
                target: Target {
                    id: id as u64,
                    bounds: Rect::new(0, 0, 32, 32),
                },
                point: (10, 10),
                point_origin: PointOrigin::InferredCenter,
                role: SemanticRole::Edit,
                is_password: true,
            })
            .collect();
        DiscoverySnapshot::new(
            1,
            2,
            WindowIdentity {
                token: 3,
                process_id: 4,
                process_creation: 5,
                revision: 6,
            },
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(0, 0, 100, 100),
                scale_percent: 100,
            }],
            candidates,
        )
        .unwrap()
    }

    #[test]
    fn maximum_capacity_snapshot_and_protected_token_roundtrip() {
        let snapshot = snapshot(MAX_TARGETS);
        let bytes = encode_snapshot(&snapshot);
        assert!(bytes.len() < MAX_PAYLOAD);
        assert_eq!(decode_snapshot(&bytes).unwrap(), snapshot);
        let token = SelectionToken {
            worker_epoch: snapshot.worker_epoch(),
            generation: snapshot.generation(),
            window: snapshot.window(),
            candidate: snapshot.candidates()[0],
        };
        assert_eq!(decode_token(&encode_token(token)).unwrap(), token);
        assert!(!bytes.windows(13).any(|part| part == b"FakeSecret#99"));
    }

    #[test]
    fn partial_snapshot_flag_roundtrip_and_reserved_flags_rejected() {
        let complete = snapshot(1);
        assert!(!complete.truncated());
        let partial = complete.with_truncated(true);
        let mut bytes = encode_snapshot(&partial);
        assert_eq!(decode_snapshot(&bytes).unwrap(), partial);
        bytes[45] = 2;
        assert_eq!(decode_snapshot(&bytes), Err(FrameError::BadFlags));
        bytes[45] = 1;
        bytes[46] = 1;
        assert_eq!(decode_snapshot(&bytes), Err(FrameError::BadFlags));
    }

    #[test]
    fn rejects_truncation_trailing_data_and_oversized_counts() {
        let mut bytes = encode_snapshot(&snapshot(1));
        for length in 0..bytes.len() {
            assert!(decode_snapshot(&bytes[..length]).is_err());
        }
        bytes.push(0);
        assert_eq!(decode_snapshot(&bytes), Err(FrameError::WrongLength));
        bytes.pop();
        bytes[52..56].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode_snapshot(&bytes), Err(FrameError::Oversize));
    }
}
