//! Experimental worker transport. No keyboard capture or pointer output.
//! The connected peer is authenticated before any frame is decoded.
mod failure;
mod job;
mod pipe;

use clickless_core::hints::alias_book::{
    AliasPreview, AliasPreviewReport, MAX_RULES, ResolvedLabels,
};
use clickless_core::hints::scroll::{ScrollDiscovery, ScrollReceipt};
use clickless_core::hints::search::SearchAnswer;
use clickless_core::hints::snapshot::{DiscoverySnapshot, SelectionToken};
use clickless_core::hints::wire::payload::{
    SelectionSource, decode_scroll_discovery, decode_scroll_receipt, decode_search_answer,
    decode_snapshot, decode_token, decode_verification, encode_scroll_discovery,
    encode_scroll_receipt, encode_search_answer, encode_snapshot, encode_token,
    encode_verification,
};
use clickless_core::hints::wire::{HEADER_LEN, Header, Kind};
use std::time::{Duration, Instant};

const DIAGNOSTIC_BUDGET: Duration = Duration::from_secs(5);

// Fixed-width rows transfer only ephemeral IDs and user-defined ASCII
// labels. Native package names, control paths and input files stay in worker.
fn encode_saved_labels(labels: ResolvedLabels) -> Vec<u8> {
    labels
        .into_iter()
        .flat_map(|(id, label)| {
            let mut row = [0_u8; 12];
            row[..8].copy_from_slice(&id.to_le_bytes());
            row[8] = label.len() as u8;
            row[9..9 + label.len()].copy_from_slice(label.as_bytes());
            row
        })
        .collect()
}

fn decode_saved_labels(bytes: &[u8]) -> Result<ResolvedLabels, String> {
    let count = bytes.len() / 12;
    if count * 12 != bytes.len() || !(1..=MAX_RULES).contains(&count) {
        return Err("Invalid saved label reply".into());
    }
    let mut labels = Vec::with_capacity(count);
    let mut seen = std::collections::HashSet::with_capacity(count);
    let mut remaining = bytes;
    while let Some((row, rest)) = remaining.split_first_chunk::<12>() {
        let id = u64::from_le_bytes(row[..8].try_into().unwrap());
        let len = usize::from(row[8]);
        if id == 0
            || !seen.insert(id)
            || !(1..=3).contains(&len)
            || !row[9..9 + len].iter().all(|key| b"asdfghjkl".contains(key))
            || row[9 + len..].iter().any(|&byte| byte != 0)
        {
            return Err("Invalid saved label reply".into());
        }
        labels.push((
            id,
            std::str::from_utf8(&row[9..9 + len]).unwrap().to_owned(),
        ));
        remaining = rest;
    }
    Ok(labels)
}

#[cfg(test)]
mod saved_label_wire_tests {
    use super::*;

    #[test]
    fn saved_labels_export_only_well_formed_ephemeral_ids_and_short_labels() {
        let labels = vec![(7, "a".into()), (8, "ssd".into())];
        let bytes = encode_saved_labels(labels.clone());
        assert_eq!(bytes.len(), 24);
        assert_eq!(decode_saved_labels(&bytes).unwrap(), labels);
        assert!(decode_saved_labels(&[]).is_err());
        assert!(decode_saved_labels(&bytes[..23]).is_err());
        for (i, byte) in [(0, 0), (8, 0), (8, 4), (9, b'X'), (10, b'd'), (12, 7)] {
            let mut bad = bytes.clone();
            bad[i] = byte;
            assert!(decode_saved_labels(&bad).is_err(), "byte {i}");
        }
        assert!(decode_saved_labels(&bytes.repeat(MAX_RULES)).is_err());
    }
}

fn deadline() -> Instant {
    Instant::now() + DIAGNOSTIC_BUDGET
}

pub fn worker_entry() -> Option<Result<(), String>> {
    let mut args = std::env::args_os().skip(1);
    if args.next()?.to_str()? != "--a11y-worker" {
        return None;
    }
    Some((|| {
        let name = args.next().ok_or("Missing pipe name")?;
        let parent = args.next().ok_or("Missing parent PID")?;
        let creation = args.next().ok_or("Missing parent identity")?;
        let fixture = parse_fixture_arg(args.next())?;
        if args.next().is_some() {
            return Err("Invalid worker arguments".into());
        }
        let parent = parent
            .to_str()
            .ok_or("Invalid parent PID")?
            .parse::<u32>()
            .map_err(|_| "Invalid parent PID")?;
        let creation = creation
            .to_str()
            .ok_or("Invalid parent identity")?
            .parse::<u64>()
            .map_err(|_| "Invalid parent identity")?;
        super::verify_startup_dpi()?;
        let mut connection = pipe::Pipe::client(&name, parent, creation)?;
        let mut epoch = None;
        let mut last = 0;
        let mut provider: Option<super::ProbeSession> = None;
        loop {
            // Persistent worker may remain idle. Its Job Object is the
            // parent-death boundary; each response has a finite deadline.
            let (request, payload) =
                read_frame(&mut connection, Instant::now() + Duration::from_secs(300))?;
            if epoch.is_some_and(|value| value != request.epoch) || request.request <= last {
                return Err("Invalid worker request".into());
            }
            epoch = Some(request.epoch);
            last = request.request;
            let result: Result<Vec<u8>, String> = match request.kind {
                Kind::Ping if payload.is_empty() => Ok(Vec::new()),
                // Prepare COM and the foreground watcher, without querying
                // any window or retaining any candidate until Discover.
                Kind::Ping if payload == b"prepare" => (|| {
                    if provider.is_none() {
                        provider = Some(open_provider(fixture)?);
                    }
                    Ok(Vec::new())
                })(),
                Kind::Cancel | Kind::Shutdown if payload.is_empty() => {
                    if let Some(session) = &mut provider {
                        session.cancel();
                    }
                    Ok(Vec::new())
                }
                Kind::Discover | Kind::DiscoverScroll => (|| {
                    let (generation, suffix) = payload
                        .split_at_checked(8)
                        .ok_or("Invalid discovery request")?;
                    let generation = u64::from_le_bytes(generation.try_into().unwrap());
                    if generation == 0 {
                        return Err("Invalid discovery generation".into());
                    }
                    let resume = if suffix.is_empty() {
                        None
                    } else if request.kind == Kind::DiscoverScroll && suffix.len() == 16 {
                        let previous = u64::from_le_bytes(suffix[..8].try_into().unwrap());
                        let deadline = u64::from_le_bytes(suffix[8..].try_into().unwrap());
                        if previous == 0 || previous.checked_add(1) != Some(generation) {
                            return Err("Invalid discovery generation".into());
                        }
                        Some((previous, deadline))
                    } else {
                        return Err("Invalid discovery request".into());
                    };
                    if provider.is_none() {
                        provider = Some(open_provider(fixture)?);
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    if request.kind == Kind::DiscoverScroll {
                        let reply = session.discover_scroll(request.epoch, generation, resume)?;
                        encode_scroll_discovery(&reply)
                            .map_err(|_| "Invalid scroll snapshot".into())
                    } else {
                        let (snapshot, _) = session.discover(request.epoch, generation)?;
                        Ok(encode_snapshot(&snapshot))
                    }
                })(),
                Kind::PreviewSavedLabels => (|| {
                    let generation = u64::from_le_bytes(
                        payload
                            .as_slice()
                            .try_into()
                            .map_err(|_| "Invalid discovery request")?,
                    );
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(session
                        .preview_saved_labels(request.epoch, generation)?
                        .encode())
                })(),
                Kind::SavedLabels => (|| {
                    let generation = u64::from_le_bytes(
                        payload
                            .as_slice()
                            .try_into()
                            .map_err(|_| "Invalid discovery request")?,
                    );
                    let provider = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(encode_saved_labels(
                        provider.open_saved_labels(request.epoch, generation)?,
                    ))
                })(),
                Kind::Search => (|| {
                    let (generation, query) = payload
                        .split_at_checked(8)
                        .ok_or("Invalid semantic search")?;
                    let generation = u64::from_le_bytes(generation.try_into().unwrap());
                    let query =
                        std::str::from_utf8(query).map_err(|_| "Invalid semantic search")?;
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    let answer = session.search(request.epoch, generation, query)?;
                    encode_search_answer(answer).map_err(|_| "Invalid semantic search reply".into())
                })(),
                Kind::Scroll => (|| {
                    use clickless_core::hints::scroll::ScrollDirection;
                    let (header, token) = payload
                        .split_at_checked(9)
                        .ok_or("Invalid scroll request")?;
                    let direction =
                        ScrollDirection::decode(header[0]).ok_or("Invalid scroll direction")?;
                    let deadline = u64::from_le_bytes(header[1..].try_into().unwrap());
                    let token = decode_token(token).map_err(|_| "Invalid scroll token")?;
                    if token.worker_epoch != request.epoch {
                        return Err("Stale worker epoch".into());
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(encode_scroll_receipt(
                        session.scroll(token, direction, deadline)?,
                    ))
                })(),
                Kind::Focus => (|| {
                    let (tick, token_bytes) =
                        payload.split_at_checked(8).ok_or("Invalid focus request")?;
                    let deadline = u64::from_le_bytes(tick.try_into().unwrap());
                    let (token, source) =
                        decode_verification(token_bytes).map_err(|_| "Invalid focus token")?;
                    if token.worker_epoch != request.epoch {
                        return Err("Stale worker epoch".into());
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(encode_verification(
                        session.focus(token, source, deadline)?,
                        source,
                    ))
                })(),
                Kind::ResolvePoint => (|| {
                    let token =
                        decode_token(&payload).map_err(|_| "Invalid point resolution token")?;
                    if token.worker_epoch != request.epoch {
                        return Err("Stale worker epoch".into());
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(encode_token(session.resolve_point(token)?))
                })(),
                Kind::Verify | Kind::PrepareClick | Kind::VerifyFirstDouble => (|| {
                    let (token, source) =
                        decode_verification(&payload).map_err(|_| "Invalid verification token")?;
                    if token.worker_epoch != request.epoch {
                        return Err("Stale worker epoch".into());
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    let verified = match request.kind {
                        Kind::PrepareClick => session.prepare_click(token, source)?,
                        Kind::VerifyFirstDouble => session.verify_first_double(token, source)?,
                        _ => session.verify(token, source)?,
                    };
                    Ok(encode_verification(verified, source))
                })(),
                _ => return Err("Unexpected worker message".into()),
            };
            let (kind, bytes) = match result {
                Ok(bytes) => (Kind::Reply, bytes),
                Err(reason) => {
                    if let Some(session) = &mut provider {
                        session.cancel();
                    }
                    // The wire payload stays a text-free allowlist code; record the
                    // full local reason here so CI evidence keeps the diagnostic.
                    crate::gui_error::log_event(&format!("worker request rejected: {reason}"));
                    (Kind::Error, failure::encode(&reason))
                }
            };
            let reply = Header::new(kind, request.epoch, request.request, bytes.len())
                .map_err(|_| "Cannot construct reply")?;
            write_frame(&mut connection, reply, &bytes, deadline())?;
            if request.kind == Kind::Shutdown {
                return Ok(());
            }
        }
    })())
}

fn parse_fixture_arg(argument: Option<std::ffi::OsString>) -> Result<Option<u64>, String> {
    let Some(argument) = argument else {
        return Ok(None);
    };
    if cfg!(feature = "test-fixture-target") {
        let hwnd = argument
            .to_str()
            .and_then(|value| value.strip_prefix("--fixture-hwnd="))
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value != 0)
            .ok_or("Invalid fixture window")?;
        return Ok(Some(hwnd));
    }
    Err("Invalid worker arguments".into())
}

fn open_provider(fixture: Option<u64>) -> Result<super::ProbeSession, String> {
    if let Some(hwnd) = fixture {
        #[cfg(feature = "test-fixture-target")]
        return super::ProbeSession::new_fixture(hwnd);
        #[cfg(not(feature = "test-fixture-target"))]
        {
            let _ = hwnd;
            return Err("Invalid fixture window".into());
        }
    }
    super::ProbeSession::new()
}

fn read_frame(connection: &mut pipe::Pipe, until: Instant) -> Result<(Header, Vec<u8>), String> {
    let mut bytes = [0; HEADER_LEN];
    connection.read_exact(&mut bytes, until)?;
    let header = Header::decode(&bytes).map_err(|_| "Invalid IPC header")?;
    let mut payload = vec![0; header.payload_len as usize];
    connection.read_exact(&mut payload, until)?;
    Ok((header, payload))
}

fn write_frame(
    connection: &mut pipe::Pipe,
    header: Header,
    payload: &[u8],
    until: Instant,
) -> Result<(), String> {
    header
        .validate_payload(payload)
        .map_err(|_| "Invalid IPC payload")?;
    connection.write_all(&header.encode().map_err(|_| "Invalid IPC header")?, until)?;
    connection.write_all(payload, until)
}

/// Persistent request/response connection. Call on a supervisor thread,
/// never from a low-level keyboard callback. The child is dropped before
/// the pipe so a failed transaction kills its job before retirement.
pub struct Worker {
    child: Option<job::Child>,
    connection: Option<pipe::Pipe>,
    epoch: u64,
    request: u64,
}

impl Worker {
    pub fn spawn(executable: &std::path::Path, epoch: u64, until: Instant) -> Result<Self, String> {
        Self::spawn_scoped(executable, epoch, until, None)
    }

    #[cfg(feature = "test-fixture-target")]
    #[doc(hidden)]
    pub fn spawn_fixture(
        executable: &std::path::Path,
        epoch: u64,
        until: Instant,
        hwnd: u64,
    ) -> Result<Self, String> {
        Self::spawn_scoped(executable, epoch, until, Some(hwnd))
    }

    fn spawn_scoped(
        executable: &std::path::Path,
        epoch: u64,
        until: Instant,
        fixture: Option<u64>,
    ) -> Result<Self, String> {
        if epoch == 0 {
            return Err("Invalid worker epoch".into());
        }
        #[cfg(feature = "test-fixture-target")]
        let auth_started = Instant::now();
        let (name, mut connection) = pipe::Pipe::server()?;
        let child = job::Child::spawn(executable, &name, fixture)?;
        connection.connect(until)?;
        connection.authenticate_client(child.pid())?;
        #[cfg(feature = "test-fixture-target")]
        crate::gui_error::log_event(&format!(
            "semantic worker stage: auth_us={}",
            auth_started.elapsed().as_micros()
        ));
        Ok(Self {
            child: Some(child),
            connection: Some(connection),
            epoch,
            request: 0,
        })
    }

    fn transact<T>(
        &mut self,
        kind: Kind,
        payload: &[u8],
        until: Instant,
        validate: impl FnOnce(&[u8]) -> Result<T, String>,
    ) -> Result<T, String> {
        #[cfg(feature = "test-fixture-target")]
        let ipc_started = Instant::now();
        let result = (|| {
            self.request = self
                .request
                .checked_add(1)
                .ok_or("Worker request exhausted")?;
            let header = Header::new(kind, self.epoch, self.request, payload.len())
                .map_err(|_| "Invalid worker request")?;
            let connection = self.connection.as_mut().ok_or("Worker unavailable")?;
            write_frame(connection, header, payload, until)?;
            let (reply, bytes) = read_frame(connection, until)?;
            header
                .validate_reply(reply)
                .map_err(|_| "Unexpected worker reply")?;
            if reply.kind != Kind::Reply {
                return Err(failure::decode(&bytes).into());
            }
            // A valid frame is not sufficient: payload and provenance must
            // be accepted before this connection can be used again.
            validate(&bytes)
        })();
        #[cfg(feature = "test-fixture-target")]
        crate::gui_error::log_event(&format!(
            "semantic worker stage: ipc_kind={} ipc_us={} success={}",
            kind as u16,
            ipc_started.elapsed().as_micros(),
            result.is_ok()
        ));
        if result.is_err() {
            self.child = None;
            self.connection = None;
        }
        result
    }

    pub fn ping(&mut self, until: Instant) -> Result<(), String> {
        self.transact(Kind::Ping, &[], until, empty_reply)
    }

    pub fn prepare(&mut self, until: Instant) -> Result<(), String> {
        self.transact(Kind::Ping, b"prepare", until, empty_reply)
    }

    pub fn discover(
        &mut self,
        generation: u64,
        until: Instant,
    ) -> Result<DiscoverySnapshot, String> {
        let epoch = self.epoch;
        self.transact(Kind::Discover, &generation.to_le_bytes(), until, |bytes| {
            let snapshot = decode_snapshot(bytes).map_err(|_| "Invalid snapshot payload")?;
            if snapshot.worker_epoch() != epoch || snapshot.generation() != generation {
                return Err("Stale discovery reply".into());
            }
            Ok(snapshot)
        })
    }

    pub fn discover_scroll(
        &mut self,
        generation: u64,
        until: Instant,
    ) -> Result<DiscoverySnapshot, String> {
        Ok(self
            .discover_scroll_board(generation, None, until)?
            .snapshot)
    }

    pub(crate) fn discover_scroll_board(
        &mut self,
        generation: u64,
        previous: Option<u64>,
        until: Instant,
    ) -> Result<ScrollDiscovery, String> {
        let epoch = self.epoch;
        let mut payload = generation.to_le_bytes().to_vec();
        if let Some(id) = previous {
            if id == 0 || id.checked_add(1) != Some(generation) {
                return Err("Invalid discovery generation".into());
            }
            use clickless_core::hints::scroll::ScrollResumeBudget;
            use windows_sys::Win32::System::SystemInformation::GetTickCount64;
            let remaining = until
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(u128::from(ScrollResumeBudget::DISCOVERY_MS))
                as u64;
            if remaining == 0 {
                return Err("Semantic scroll discovery deadline expired".into());
            }
            let deadline = unsafe { GetTickCount64() }.saturating_add(remaining);
            payload.extend_from_slice(&id.to_le_bytes());
            payload.extend_from_slice(&deadline.to_le_bytes());
        }
        self.transact(Kind::DiscoverScroll, &payload, until, |bytes| {
            let reply = decode_scroll_discovery(bytes).map_err(|_| "Invalid scroll snapshot")?;
            if reply.snapshot.worker_epoch() != epoch
                || reply.snapshot.generation() != generation
                || reply
                    .resume
                    .is_some_and(|offer| Some(offer.previous_generation) != previous)
            {
                return Err("Stale scroll discovery reply".into());
            }
            Ok(reply)
        })
    }

    pub fn scroll(
        &mut self,
        token: SelectionToken,
        direction: clickless_core::hints::scroll::ScrollDirection,
        until: Instant,
    ) -> Result<ScrollReceipt, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        let remaining = until
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(500) as u64;
        if remaining == 0 {
            return Err("Semantic scroll deadline expired".into());
        }
        let deadline = unsafe { GetTickCount64() }.saturating_add(remaining);
        let mut payload = vec![direction as u8];
        payload.extend_from_slice(&deadline.to_le_bytes());
        payload.extend_from_slice(&encode_token(token));
        self.transact(Kind::Scroll, &payload, until, |bytes| {
            let receipt = decode_scroll_receipt(bytes).map_err(|_| "Invalid scroll receipt")?;
            if receipt.token != token {
                return Err("Stale scroll receipt".into());
            }
            Ok(receipt)
        })
    }

    pub fn focus(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        use windows_sys::Win32::System::SystemInformation::GetTickCount64;
        let remaining = until
            .saturating_duration_since(Instant::now())
            .as_millis()
            .min(500) as u64;
        if remaining == 0 {
            return Err("Semantic focus deadline expired".into());
        }
        let deadline = unsafe { GetTickCount64() }.saturating_add(remaining);
        let mut payload = deadline.to_le_bytes().to_vec();
        payload.extend_from_slice(&encode_verification(token, source));
        self.transact(Kind::Focus, &payload, until, |bytes| {
            let receipt = decode_verification(bytes).map_err(|_| "Invalid native focus receipt")?;
            if receipt != (token, source) {
                return Err("Stale native focus receipt".into());
            }
            Ok(receipt.0)
        })
    }

    pub fn preview_saved_labels(
        &mut self,
        generation: u64,
        until: Instant,
    ) -> Result<AliasPreviewReport, String> {
        self.transact(
            Kind::PreviewSavedLabels,
            &generation.to_le_bytes(),
            until,
            |bytes| {
                AliasPreviewReport::decode(bytes)
                    .ok_or_else(|| "Invalid saved label preview".into())
            },
        )
    }

    pub fn saved_labels(
        &mut self,
        generation: u64,
        until: Instant,
    ) -> Result<ResolvedLabels, String> {
        self.transact(
            Kind::SavedLabels,
            &generation.to_le_bytes(),
            until,
            decode_saved_labels,
        )
    }

    pub fn search(
        &mut self,
        generation: u64,
        query: &str,
        until: Instant,
    ) -> Result<SearchAnswer, String> {
        if generation == 0
            || query.trim().is_empty()
            || query.len() > clickless_core::hints::search::MAX_QUERY_BYTES
        {
            return Err("Invalid semantic search".into());
        }
        let mut payload = generation.to_le_bytes().to_vec();
        payload.extend_from_slice(query.as_bytes());
        self.transact(Kind::Search, &payload, until, |bytes| {
            decode_search_answer(bytes).map_err(|_| "Invalid semantic search reply".into())
        })
    }

    pub fn resolve_point(
        &mut self,
        original: SelectionToken,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        self.transact(
            Kind::ResolvePoint,
            &encode_token(original),
            until,
            |bytes| {
                let resolved = decode_token(bytes).map_err(|_| "Invalid point resolution reply")?;
                original
                    .matches_provider_resolution(resolved)
                    .then_some(resolved)
                    .ok_or("Stale point resolution reply".into())
            },
        )
    }

    pub fn prepare_click(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        self.verify_kind(Kind::PrepareClick, token, source, until)
    }

    pub fn verify(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        self.verify_kind(Kind::Verify, token, source, until)
    }

    pub fn verify_first_double(
        &mut self,
        token: SelectionToken,
        source: SelectionSource,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        self.verify_kind(Kind::VerifyFirstDouble, token, source, until)
    }

    fn verify_kind(
        &mut self,
        kind: Kind,
        token: SelectionToken,
        source: SelectionSource,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        self.transact(kind, &encode_verification(token, source), until, |bytes| {
            let observed =
                decode_verification(bytes).map_err(|_| "Invalid verification payload")?;
            if observed != (token, source) {
                return Err("Stale verification reply".into());
            }
            Ok(observed.0)
        })
    }

    pub fn cancel(&mut self, until: Instant) -> Result<(), String> {
        self.transact(Kind::Cancel, &[], until, empty_reply)
    }

    pub fn shutdown(mut self, until: Instant) -> Result<(), String> {
        self.transact(Kind::Shutdown, &[], until, empty_reply)?;
        self.child.as_ref().ok_or("Worker unavailable")?.wait(until)
    }
}

fn empty_reply(bytes: &[u8]) -> Result<(), String> {
    if !bytes.is_empty() {
        return Err("Unexpected nonempty worker reply".into());
    }
    Ok(())
}

/// Separate, read-only user command. Owns no hook, overlay or input adapter.
pub fn preview_foreground_saved_labels(
    executable: &std::path::Path,
) -> Result<AliasPreviewReport, String> {
    super::verify_startup_dpi()?;
    let watch = super::daemon_scope::DaemonWatch::start()?;
    let scope = watch.capture()?;
    let ready = Instant::now() + Duration::from_secs(2);
    let mut worker = Worker::spawn(executable, 1, ready)?;
    worker.prepare(ready)?;
    watch.still_current(&scope)?;
    let snapshot = worker.discover(1, Instant::now() + Duration::from_millis(500))?;
    watch.correlate(&scope, &snapshot, 1, 1)?;
    // Same complete ordinary layout as the runtime board. Preview does not
    // resolve points or grant input permission.
    let preview = if snapshot.truncated()
        || snapshot.candidates().is_empty()
        || snapshot
            .candidates()
            .iter()
            .any(|row| !row.has_ordinary_layout())
    {
        worker.cancel(Instant::now() + Duration::from_millis(500))?;
        AliasPreviewReport::summary_only(AliasPreview::IncompleteDiscovery)
    } else {
        worker.preview_saved_labels(1, Instant::now() + Duration::from_millis(500))?
    };
    worker.shutdown(Instant::now() + Duration::from_secs(1))?;
    watch.still_current(&scope)?;
    Ok(preview)
}

/// Read-only packaged-binary smoke path; never starts a GUI or hooks.
pub fn smoke_worker(executable: &std::path::Path) -> Result<(), String> {
    let until = deadline();
    let mut worker = Worker::spawn(executable, 1, until)?;
    worker.ping(until)?;
    worker.ping(until)?;
    worker.cancel(until)?;
    worker.shutdown(until)
}

/// Native diagnostic: keep the pipe alive while closing the last job handle.
/// The worker must exit without a shutdown message or explicit job termination.
/// Repeat after warm-up and measure the parent's open handle count.
#[doc(hidden)]
pub fn smoke_worker_containment(executable: &std::path::Path) -> Result<(), String> {
    fn one_cycle(executable: &std::path::Path) -> Result<(u128, u128), String> {
        let started = Instant::now();
        let mut worker = Worker::spawn(executable, 1, deadline())?;
        let spawn_us = started.elapsed().as_micros();
        worker.ping(deadline())?;
        let ping_started = Instant::now();
        worker.ping(deadline())?;
        let ping_us = ping_started.elapsed().as_micros();
        let child = worker.child.take().ok_or("Worker unavailable")?;
        let connection = worker.connection.take().ok_or("Pipe unavailable")?;
        let result = child.close_job_and_wait(Instant::now() + Duration::from_secs(1));
        drop(connection);
        result?;
        Ok((spawn_us, ping_us))
    }

    let initial = job::handle_count()?;
    let owned_initial = job::owned_handle_count();
    one_cycle(executable)?;
    let first_warmup = job::handle_count()?;
    if job::owned_handle_count() != owned_initial {
        return Err("Owned handle imbalance after first warmup".into());
    }
    one_cycle(executable)?;
    let before = job::handle_count()?;
    let owned_before = job::owned_handle_count();
    eprintln!("parent_handle_warmup={initial}->{first_warmup}->{before}");
    if owned_initial != 0 || owned_before != 0 {
        return Err("Owned handle imbalance before measurement".into());
    }
    let mut counts = Vec::with_capacity(20);
    let mut spawn = Vec::with_capacity(20);
    let mut ping = Vec::with_capacity(20);
    for _ in 0..20 {
        let (spawn_us, ping_us) = one_cycle(executable)?;
        spawn.push(spawn_us);
        ping.push(ping_us);
        counts.push(job::handle_count()?);
        if job::owned_handle_count() != 0 {
            return Err("Owned handle imbalance during measured cycle".into());
        }
    }
    let after = job::handle_count()?;
    let owned_after = job::owned_handle_count();
    spawn.sort_unstable();
    ping.sort_unstable();
    eprintln!(
        "windows-latest CI runner: n=20 cold_spawn_auth_us p50={} p95={} warm_ping_us p50={} p95={} handles_before={before} handles_after={after}",
        spawn[9], spawn[18], ping[9], ping[18]
    );
    eprintln!(
        "parent_handles_per_cycle={counts:?} owned_before={owned_before} owned_after={owned_after}"
    );
    if owned_after != owned_before {
        return Err(format!(
            "Owned handle count changed: {owned_before} -> {owned_after}"
        ));
    }
    if after > before || counts.iter().any(|count| *count > before) {
        return Err(format!("Parent handle count grew: {before} -> {after}"));
    }
    Ok(())
}

// The witness owns an independent process handle, not a reusable PID.
#[doc(hidden)]
pub struct WorkerExitWitness(job::Handle);

impl WorkerExitWitness {
    pub fn open(pid: u32, creation: u64) -> Result<Self, String> {
        job::open_live_process(pid, creation).map(Self)
    }

    pub fn wait(&self, until: Instant) -> Result<(), String> {
        job::wait_for_exit(&self.0, until)
    }
}

impl Worker {
    #[doc(hidden)]
    pub fn process_identity(&self) -> Result<(u32, u64), String> {
        let child = self.child.as_ref().ok_or("Worker unavailable")?;
        Ok((child.pid(), child.creation()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_reply_rejects_stale_epoch_or_request() {
        let request = Header::new(Kind::Search, 22, 51, 1).unwrap();
        assert!(
            request
                .validate_reply(Header::new(Kind::Reply, 23, 51, 8).unwrap())
                .is_err()
        );
        assert!(
            request
                .validate_reply(Header::new(Kind::Reply, 22, 50, 8).unwrap())
                .is_err()
        );
        assert!(
            request
                .validate_reply(Header::new(Kind::Reply, 22, 51, 8).unwrap())
                .is_ok()
        );
    }

    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn assert_reply_retires(
        kind: Kind,
        payload: Vec<u8>,
        expected: &str,
        request: impl FnOnce(&mut Worker) -> Result<(), String>,
    ) {
        let _serial = SERIAL.lock().unwrap();
        let (name, mut server) = pipe::Pipe::server().unwrap();
        let pid = std::process::id();
        let creation = job::current_creation().unwrap();
        let (release, hold) = std::sync::mpsc::channel();
        let peer = std::thread::spawn(move || {
            let mut client = pipe::Pipe::client(&name, pid, creation).unwrap();
            let (request, _) = read_frame(&mut client, deadline()).unwrap();
            assert_eq!(request.kind, kind);
            let reply =
                Header::new(Kind::Reply, request.epoch, request.request, payload.len()).unwrap();
            write_frame(&mut client, reply, &payload, deadline()).unwrap();
            hold.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        server.connect(deadline()).unwrap();
        server.authenticate_client(pid).unwrap();
        let mut worker = Worker {
            child: None,
            connection: Some(server),
            epoch: 1,
            request: 0,
        };
        assert_eq!(request(&mut worker).unwrap_err(), expected);
        assert!(worker.connection.is_none());
        assert_eq!(worker.ping(deadline()).unwrap_err(), "Worker unavailable");
        release.send(()).unwrap();
        peer.join().unwrap();
    }

    #[test]
    fn framed_malformed_discovery_reply_retires_connection() {
        assert_reply_retires(
            Kind::Discover,
            vec![0],
            "Invalid snapshot payload",
            |worker| worker.discover(1, deadline()).map(|_| ()),
        );
    }

    #[test]
    fn nonempty_ping_reply_retires_connection() {
        assert_reply_retires(
            Kind::Ping,
            vec![0],
            "Unexpected nonempty worker reply",
            |worker| worker.ping(deadline()),
        );
    }

    #[test]
    fn native_pipe_pending_read_is_cancelled_without_dropping_buffer() {
        let _serial = SERIAL.lock().unwrap();
        let (name, mut server) = pipe::Pipe::server().unwrap();
        let pid = std::process::id();
        let creation = job::current_creation().unwrap();
        let (release, wait) = std::sync::mpsc::channel();
        let client = std::thread::spawn(move || {
            let _pipe = pipe::Pipe::client(&name, pid, creation).unwrap();
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
        });
        server.connect(deadline()).unwrap();
        server.authenticate_client(pid).unwrap();
        let started = Instant::now();
        let mut bytes = [0; 16];
        assert!(
            server
                .read_exact(&mut bytes, started + Duration::from_millis(50))
                .is_err()
        );
        assert!(started.elapsed() < Duration::from_millis(750));
        drop(server);
        release.send(()).unwrap();
        client.join().unwrap();
    }

    #[test]
    fn native_pipe_rejects_wrong_pid_and_roundtrips_fragmented_data() {
        let _serial = SERIAL.lock().unwrap();
        let (name, mut server) = pipe::Pipe::server().unwrap();
        let pid = std::process::id();
        let creation = job::current_creation().unwrap();
        let sender = std::thread::spawn(move || {
            let mut client = pipe::Pipe::client(&name, pid, creation).unwrap();
            for byte in b"hello" {
                client.write_all(&[*byte], deadline()).unwrap();
            }
            let mut reply = [0; 2];
            client.read_exact(&mut reply, deadline()).unwrap();
            assert_eq!(&reply, b"ok");
        });
        server.connect(deadline()).unwrap();
        assert!(server.authenticate_client(pid.wrapping_add(1)).is_err());
        server.authenticate_client(pid).unwrap();
        let mut received = [0; 5];
        server.read_exact(&mut received, deadline()).unwrap();
        assert_eq!(&received, b"hello");
        server.write_all(b"ok", deadline()).unwrap();
        sender.join().unwrap();
    }
}
