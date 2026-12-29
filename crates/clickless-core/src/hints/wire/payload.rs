//! Fixed-width, text-free snapshot, selection and search-answer payloads.
//! Counts and exact lengths are validated before allocating vectors.
use super::{FrameError, MAX_PAYLOAD};
use crate::grid::Rect;
use crate::hints::scroll::{ScrollBlock, ScrollDiscovery, ScrollReceipt, ScrollResume};
use crate::hints::search::{MAX_TYPED_QUERY, SearchAnswer};
use crate::hints::snapshot::{
    Candidate, CoordinateSpace, DiscoverySnapshot, MAX_MONITORS, Monitor, PointOrigin,
    SelectionToken, SemanticRole, WindowIdentity,
};
use crate::hints::{MAX_TARGETS, Target};
use std::collections::HashSet;

const SEARCH_SWAP_TAG: u8 = 0xf1;
const SEARCH_SWAP_BYTES: usize = 10;

/// Ordinary match replies stay byte-compatible: a sequence of u64 IDs.
/// A separate fixed-width tagged answer contains only a swap offset and
/// an ephemeral witness. Old ID-only decoders reject the unaligned frame.
pub fn encode_search_answer(answer: SearchAnswer) -> Result<Vec<u8>, FrameError> {
    match answer {
        SearchAnswer::Matches(ids) => {
            if ids.len() > MAX_TARGETS {
                return Err(FrameError::Oversize);
            }
            let mut seen = HashSet::with_capacity(ids.len());
            if ids.iter().any(|&id| id == 0 || !seen.insert(id)) {
                return Err(FrameError::BadIdentity);
            }
            Ok(ids.into_iter().flat_map(u64::to_le_bytes).collect())
        }
        SearchAnswer::Swap { at, witness } => {
            if usize::from(at) >= MAX_TYPED_QUERY - 1 || witness == 0 {
                return Err(FrameError::BadIdentity);
            }
            let mut bytes = vec![SEARCH_SWAP_TAG, at];
            bytes.extend_from_slice(&witness.to_le_bytes());
            Ok(bytes)
        }
    }
}

pub fn decode_search_answer(bytes: &[u8]) -> Result<SearchAnswer, FrameError> {
    if bytes.len() == SEARCH_SWAP_BYTES {
        if bytes[0] != SEARCH_SWAP_TAG {
            return Err(FrameError::BadFlags);
        }
        let at = bytes[1];
        let witness = u64::from_le_bytes(bytes[2..].try_into().unwrap());
        if usize::from(at) >= MAX_TYPED_QUERY - 1 || witness == 0 {
            return Err(FrameError::BadIdentity);
        }
        return Ok(SearchAnswer::Swap { at, witness });
    }
    if bytes.len() & 7 != 0 {
        return Err(FrameError::WrongLength);
    }
    let count = bytes.len() / 8;
    if count > MAX_TARGETS {
        return Err(FrameError::Oversize);
    }
    let mut seen = HashSet::with_capacity(count);
    let mut ids = Vec::with_capacity(count);
    let mut remaining = bytes;
    while let Some((chunk, tail)) = remaining.split_first_chunk::<8>() {
        let id = u64::from_le_bytes(*chunk);
        if id == 0 || !seen.insert(id) {
            return Err(FrameError::BadIdentity);
        }
        ids.push(id);
        remaining = tail;
    }
    Ok(SearchAnswer::Matches(ids))
}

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
            3 => PointOrigin::NeedsProviderPoint,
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
        PointOrigin::NeedsProviderPoint => 3,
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

/// Original read-only snapshots have no suffix. Only the scroll follow-up
/// command may return the predecessor and target ID of a new visual offer.
pub fn encode_scroll_discovery(reply: &ScrollDiscovery) -> Result<Vec<u8>, FrameError> {
    let mut bytes = encode_snapshot(&reply.snapshot);
    if let Some(resume) = reply.resume {
        if resume.candidate(&reply.snapshot).is_none() {
            return Err(FrameError::BadIdentity);
        }
        bytes.extend_from_slice(&resume.previous_generation.to_le_bytes());
        bytes.extend_from_slice(&resume.target_id.to_le_bytes());
    }
    Ok(bytes)
}

pub fn decode_scroll_discovery(bytes: &[u8]) -> Result<ScrollDiscovery, FrameError> {
    if let Ok(snapshot) = decode_snapshot(bytes) {
        return Ok(ScrollDiscovery {
            snapshot,
            resume: None,
        });
    }
    let base_len = bytes.len().checked_sub(16).ok_or(FrameError::WrongLength)?;
    let (base, suffix) = bytes.split_at(base_len);
    let snapshot = decode_snapshot(base)?;
    let resume = ScrollResume {
        previous_generation: u64::from_le_bytes(suffix[..8].try_into().unwrap()),
        target_id: u64::from_le_bytes(suffix[8..].try_into().unwrap()),
    };
    if resume.candidate(&snapshot).is_none() {
        return Err(FrameError::BadIdentity);
    }
    Ok(ScrollDiscovery {
        snapshot,
        resume: Some(resume),
    })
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

/// A completed scroll uses the original exact token shape. A distinct,
/// bounded suffix attests the worker reached no mutating provider call;
/// old readers reject it rather than miscounting an action.
pub fn encode_scroll_receipt(receipt: ScrollReceipt) -> Vec<u8> {
    let mut bytes = encode_token(receipt.token);
    if let Some(blocked) = receipt.blocked {
        bytes.push(blocked as u8);
    }
    bytes
}

pub fn decode_scroll_receipt(bytes: &[u8]) -> Result<ScrollReceipt, FrameError> {
    match bytes.split_at_checked(TOKEN_BYTES) {
        Some((token, [])) => Ok(ScrollReceipt {
            token: decode_token(token)?,
            blocked: None,
        }),
        Some((token, [code])) => Ok(ScrollReceipt {
            token: decode_token(token)?,
            blocked: Some(ScrollBlock::decode(*code).ok_or(FrameError::BadFlags)?),
        }),
        _ => Err(FrameError::WrongLength),
    }
}

/// Verification mode is part of the request and must echo in the receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionSource {
    Labels,
    Search,
}

pub fn encode_verification(token: SelectionToken, source: SelectionSource) -> Vec<u8> {
    let mut payload = encode_token(token);
    if source == SelectionSource::Search {
        payload.push(1);
    }
    payload
}

pub fn decode_verification(
    payload: &[u8],
) -> Result<(SelectionToken, SelectionSource), FrameError> {
    match payload.split_at_checked(TOKEN_BYTES) {
        Some((token, [])) => Ok((decode_token(token)?, SelectionSource::Labels)),
        Some((token, [1])) => Ok((decode_token(token)?, SelectionSource::Search)),
        _ => Err(FrameError::WrongLength),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_wire_keeps_legacy_ids_and_strictly_separates_the_swap_offer() {
        let encoded_ids = |ids: &[u64]| {
            ids.iter()
                .flat_map(|id| id.to_le_bytes())
                .collect::<Vec<_>>()
        };
        assert_eq!(decode_search_answer(&[]), Ok(SearchAnswer::Matches(vec![])));
        let full: Vec<_> = (1..=MAX_TARGETS as u64).collect();
        assert_eq!(
            decode_search_answer(&encoded_ids(&full)),
            Ok(SearchAnswer::Matches(full))
        );
        assert!(decode_search_answer(&encoded_ids(&[1, 1])).is_err());
        assert!(decode_search_answer(&[0; 8]).is_err());
        assert!(
            decode_search_answer(&encoded_ids(
                &(1..=MAX_TARGETS as u64 + 1).collect::<Vec<_>>()
            ))
            .is_err()
        );
        for tail in 1..8 {
            let mut bad = encoded_ids(&[7]);
            bad.extend(std::iter::repeat_n(0, tail));
            assert!(decode_search_answer(&bad).is_err());
        }
        let offer = encode_search_answer(SearchAnswer::Swap { at: 2, witness: 7 }).unwrap();
        assert_eq!(offer.len(), 10);
        assert_eq!(
            decode_search_answer(&offer),
            Ok(SearchAnswer::Swap { at: 2, witness: 7 })
        );
        let mut bad = offer.clone();
        bad[0] ^= 1;
        assert!(decode_search_answer(&bad).is_err());
        let mut bad = offer.clone();
        bad[1] = MAX_TYPED_QUERY as u8 - 1;
        assert!(decode_search_answer(&bad).is_err());
        let mut bad = offer.clone();
        bad[2..].fill(0);
        assert!(decode_search_answer(&bad).is_err());
        assert!(encode_search_answer(SearchAnswer::Swap { at: 0, witness: 0 }).is_err());
    }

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
    fn provisional_point_roundtrip_never_converts_to_provider_authority() {
        let snap = snapshot(1);
        let original = SelectionToken {
            worker_epoch: snap.worker_epoch(),
            generation: snap.generation(),
            window: snap.window(),
            candidate: Candidate {
                point_origin: PointOrigin::NeedsProviderPoint,
                ..snap.candidates()[0]
            },
        };
        let resolved = original.provider_resolution((22, 10)).unwrap();
        assert_eq!(decode_token(&encode_token(original)), Ok(original));
        assert_eq!(decode_token(&encode_token(resolved)), Ok(resolved));
        assert!(original.matches_provider_resolution(resolved));
        assert!(!resolved.matches_provider_resolution(original));
        assert!(!original.matches_provider_resolution(original));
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
    fn scroll_discovery_only_accepts_a_new_matching_scroll_candidate() {
        let sample = snapshot(1);
        let fresh_scroll = |partial| {
            DiscoverySnapshot::new(
                sample.worker_epoch(),
                5,
                sample.window(),
                sample.coordinate_space(),
                sample.monitors().to_vec(),
                vec![Candidate {
                    target: Target {
                        id: 41,
                        bounds: Rect::new(0, 0, 32, 32),
                    },
                    point: (10, 10),
                    point_origin: PointOrigin::InferredCenter,
                    role: SemanticRole::Other,
                    is_password: false,
                }],
            )
            .unwrap()
            .with_truncated(partial)
        };
        let resume = ScrollResume {
            previous_generation: 4,
            target_id: 41,
        };
        let old = encode_snapshot(&fresh_scroll(false));
        assert!(decode_scroll_discovery(&old).unwrap().resume.is_none());
        let wire = encode_scroll_discovery(&ScrollDiscovery {
            snapshot: fresh_scroll(false),
            resume: Some(resume),
        })
        .unwrap();
        assert_eq!(wire.len(), old.len() + 16);
        assert!(decode_snapshot(&wire).is_err());
        let decoded = decode_scroll_discovery(&wire).unwrap();
        assert_eq!(decoded.resume, Some(resume));
        assert_eq!(decoded.snapshot, fresh_scroll(false));
        assert!(
            encode_scroll_discovery(&ScrollDiscovery {
                snapshot: fresh_scroll(true),
                resume: Some(resume),
            })
            .is_err()
        );
        for outcome in [
            ScrollResume {
                previous_generation: 0,
                ..resume
            },
            ScrollResume {
                previous_generation: 5,
                ..resume
            },
            ScrollResume {
                previous_generation: u64::MAX,
                ..resume
            },
            ScrollResume {
                target_id: 0,
                ..resume
            },
            ScrollResume {
                target_id: 42,
                ..resume
            },
        ] {
            let mut bytes = old.clone();
            bytes.extend_from_slice(&outcome.previous_generation.to_le_bytes());
            bytes.extend_from_slice(&outcome.target_id.to_le_bytes());
            assert!(decode_scroll_discovery(&bytes).is_err());
        }
        for cut in old.len() + 1..wire.len() {
            assert!(decode_scroll_discovery(&wire[..cut]).is_err());
        }
        let mut extra = wire;
        extra.push(0xcb);
        assert!(decode_scroll_discovery(&extra).is_err());
    }

    #[test]
    fn blocked_scroll_receipts_are_strict_and_keep_legacy_completion_shape() {
        let s = snapshot(1);
        let token = SelectionToken {
            worker_epoch: s.worker_epoch(),
            generation: s.generation(),
            window: s.window(),
            candidate: s.candidates()[0],
        };
        let success = ScrollReceipt {
            token,
            blocked: None,
        };
        let legacy = encode_token(token);
        assert_eq!(encode_scroll_receipt(success), legacy);
        assert_eq!(decode_scroll_receipt(&legacy), Ok(success));
        for code in 0..=u8::MAX {
            let mut payload = legacy.clone();
            payload.push(code);
            match code {
                1 | 2 => {
                    let decoded = decode_scroll_receipt(&payload).unwrap();
                    assert_eq!(decoded.token, token);
                    assert_eq!(decoded.blocked.unwrap() as u8, code);
                    assert!(decode_token(&payload).is_err());
                    assert_eq!(encode_scroll_receipt(decoded), payload);
                }
                _ => assert!(decode_scroll_receipt(&payload).is_err()),
            }
            payload.push(0);
            assert!(decode_scroll_receipt(&payload).is_err());
        }
    }

    #[test]
    fn verification_keeps_legacy_labels_and_rejects_malformed_search_tags() {
        let s = snapshot(1);
        let token = SelectionToken {
            worker_epoch: s.worker_epoch(),
            generation: s.generation(),
            window: s.window(),
            candidate: s.candidates()[0],
        };
        let labels = encode_verification(token, SelectionSource::Labels);
        let search = encode_verification(token, SelectionSource::Search);
        assert_eq!(labels, encode_token(token));
        assert_eq!(
            decode_verification(&labels),
            Ok((token, SelectionSource::Labels))
        );
        assert_eq!(
            decode_verification(&search),
            Ok((token, SelectionSource::Search))
        );
        assert!(
            decode_token(&search).is_err(),
            "old decoder must not drop the source"
        );
        for tag in 0..=u8::MAX {
            let mut marked = labels.clone();
            marked.push(tag);
            assert_eq!(decode_verification(&marked).is_ok(), tag == 1);
            marked.push(0);
            assert!(decode_verification(&marked).is_err());
        }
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
