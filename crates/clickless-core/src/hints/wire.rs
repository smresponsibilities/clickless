//! Transport-independent framing. Peer authentication and deadlines
//! belong to the transport. This codec grants no input authority.
pub mod payload;

pub const HEADER_LEN: usize = 32;
pub const MAX_PAYLOAD: usize = 256 * 1024;
const MAGIC: u32 = u32::from_le_bytes(*b"CLAH");
const VERSION: u16 = 5;

/// Same-machine monotonic deadline for an action that mutates the foreground.
/// Never authorize a stale request or an unbounded future request.
pub fn action_tick_is_current(now: u64, deadline: u64) -> bool {
    deadline
        .checked_sub(now)
        .is_some_and(|ms| (1..=500).contains(&ms))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Kind {
    Ping = 1,
    Discover = 2,
    Verify = 3,
    Cancel = 4,
    Shutdown = 5,
    Reply = 6,
    Error = 7,
    Search = 8,
    DiscoverScroll = 9,
    Scroll = 10,
    PrepareClick = 11,
    Focus = 12,
    SavedLabels = 13,
    PreviewSavedLabels = 14,
    ResolvePoint = 15,
    VerifyFirstDouble = 16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    BadMagic,
    BadVersion,
    BadKind,
    BadFlags,
    BadIdentity,
    Oversize,
    WrongLength,
    UnexpectedReply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub kind: Kind,
    pub epoch: u64,
    pub request: u64,
    pub payload_len: u32,
}

impl Header {
    pub fn new(
        kind: Kind,
        epoch: u64,
        request: u64,
        payload_len: usize,
    ) -> Result<Self, FrameError> {
        if epoch == 0 || request == 0 {
            return Err(FrameError::BadIdentity);
        }
        if payload_len > MAX_PAYLOAD {
            return Err(FrameError::Oversize);
        }
        Ok(Self {
            kind,
            epoch,
            request,
            payload_len: payload_len as u32,
        })
    }

    pub fn encode(self) -> Result<[u8; HEADER_LEN], FrameError> {
        Self::new(
            self.kind,
            self.epoch,
            self.request,
            self.payload_len as usize,
        )?;
        let mut bytes = [0; HEADER_LEN];
        bytes[..4].copy_from_slice(&MAGIC.to_le_bytes());
        bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        bytes[6..8].copy_from_slice(&(self.kind as u16).to_le_bytes());
        bytes[12..20].copy_from_slice(&self.epoch.to_le_bytes());
        bytes[20..28].copy_from_slice(&self.request.to_le_bytes());
        bytes[28..32].copy_from_slice(&self.payload_len.to_le_bytes());
        Ok(bytes)
    }

    /// Validate the complete fixed-size header before allocating a payload.
    pub fn decode(bytes: &[u8; HEADER_LEN]) -> Result<Self, FrameError> {
        if u32::from_le_bytes(bytes[..4].try_into().unwrap()) != MAGIC {
            return Err(FrameError::BadMagic);
        }
        if u16::from_le_bytes(bytes[4..6].try_into().unwrap()) != VERSION {
            return Err(FrameError::BadVersion);
        }
        let kind = match u16::from_le_bytes(bytes[6..8].try_into().unwrap()) {
            1 => Kind::Ping,
            2 => Kind::Discover,
            3 => Kind::Verify,
            4 => Kind::Cancel,
            5 => Kind::Shutdown,
            6 => Kind::Reply,
            7 => Kind::Error,
            8 => Kind::Search,
            9 => Kind::DiscoverScroll,
            10 => Kind::Scroll,
            11 => Kind::PrepareClick,
            12 => Kind::Focus,
            13 => Kind::SavedLabels,
            14 => Kind::PreviewSavedLabels,
            15 => Kind::ResolvePoint,
            16 => Kind::VerifyFirstDouble,
            _ => return Err(FrameError::BadKind),
        };
        if bytes[8..12] != [0; 4] {
            return Err(FrameError::BadFlags);
        }
        Self::new(
            kind,
            u64::from_le_bytes(bytes[12..20].try_into().unwrap()),
            u64::from_le_bytes(bytes[20..28].try_into().unwrap()),
            u32::from_le_bytes(bytes[28..32].try_into().unwrap()) as usize,
        )
    }

    pub fn validate_payload(self, payload: &[u8]) -> Result<(), FrameError> {
        if self.payload_len as usize > MAX_PAYLOAD {
            return Err(FrameError::Oversize);
        }
        if payload.len() != self.payload_len as usize {
            return Err(FrameError::WrongLength);
        }
        Ok(())
    }

    pub fn validate_reply(self, reply: Self) -> Result<(), FrameError> {
        if matches!(self.kind, Kind::Reply | Kind::Error)
            || !matches!(reply.kind, Kind::Reply | Kind::Error)
            || self.epoch != reply.epoch
            || self.request != reply.request
        {
            return Err(FrameError::UnexpectedReply);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_kinds_roundtrip_at_exact_boundary() {
        for kind in [
            Kind::Ping,
            Kind::Discover,
            Kind::Verify,
            Kind::Cancel,
            Kind::Shutdown,
            Kind::Reply,
            Kind::Error,
            Kind::Search,
            Kind::DiscoverScroll,
            Kind::Scroll,
            Kind::PrepareClick,
            Kind::Focus,
            Kind::ResolvePoint,
            Kind::VerifyFirstDouble,
        ] {
            for size in [0, 1, MAX_PAYLOAD] {
                let header = Header::new(kind, 2, 3, size).unwrap();
                assert_eq!(Header::decode(&header.encode().unwrap()), Ok(header));
            }
        }
    }

    #[test]
    fn native_action_tick_bounds_fail_closed() {
        assert!(!action_tick_is_current(1000, 999));
        assert!(!action_tick_is_current(1000, 1000));
        assert!(action_tick_is_current(1000, 1001));
        assert!(action_tick_is_current(1000, 1500));
        assert!(!action_tick_is_current(1000, 1501));
        assert!(!action_tick_is_current(1000, u64::MAX));
    }

    #[test]
    fn malformed_headers_rejected_before_payload_allocation() {
        let good = Header::new(Kind::Discover, 1, 2, 0)
            .unwrap()
            .encode()
            .unwrap();
        for (index, value, error) in [
            (0, 0, FrameError::BadMagic),
            (4, 1, FrameError::BadVersion),
            (6, 255, FrameError::BadKind),
            (8, 1, FrameError::BadFlags),
            (10, 1, FrameError::BadFlags),
            (12, 0, FrameError::BadIdentity),
            (20, 0, FrameError::BadIdentity),
        ] {
            let mut bytes = good;
            bytes[index] = value;
            assert_eq!(Header::decode(&bytes), Err(error));
        }
        let mut bytes = good;
        bytes[28..32].copy_from_slice(&((MAX_PAYLOAD + 1) as u32).to_le_bytes());
        assert_eq!(Header::decode(&bytes), Err(FrameError::Oversize));
    }

    #[test]
    fn action_handshake_rejects_older_versions() {
        let request = Header::new(Kind::ResolvePoint, 1, 1, 0).unwrap();
        let mut frame = request.encode().unwrap();
        assert_eq!(&frame[4..6], &5_u16.to_le_bytes());
        assert_eq!(Header::decode(&frame), Ok(request));
        for old in [1_u16, 2, 3, 4] {
            frame[4..6].copy_from_slice(&old.to_le_bytes());
            assert_eq!(Header::decode(&frame), Err(FrameError::BadVersion));
        }
    }

    #[test]
    fn mismatched_epoch_and_request_never_match_reply() {
        let request = Header::new(Kind::Verify, 1, 2, 0).unwrap();
        let reply = Header::new(Kind::Reply, 1, 2, 1).unwrap();
        assert_eq!(request.validate_reply(reply), Ok(()));
        assert_eq!(reply.validate_payload(&[42]), Ok(()));
        assert_eq!(reply.validate_payload(&[]), Err(FrameError::WrongLength));
        assert_eq!(
            request.validate_reply(Header { epoch: 2, ..reply }),
            Err(FrameError::UnexpectedReply)
        );
        assert_eq!(
            request.validate_reply(Header {
                request: 3,
                ..reply
            }),
            Err(FrameError::UnexpectedReply)
        );
        assert_eq!(
            request.validate_reply(request),
            Err(FrameError::UnexpectedReply)
        );
    }
}
