//! Experimental worker transport. No keyboard capture or pointer output.
//! The connected peer is authenticated before any frame is decoded.
mod job;
mod pipe;

use clickless_core::hints::snapshot::{DiscoverySnapshot, SelectionToken};
use clickless_core::hints::wire::payload::{
    decode_snapshot, decode_token, encode_snapshot, encode_token,
};
use clickless_core::hints::wire::{HEADER_LEN, Header, Kind};
use std::time::{Duration, Instant};

const DIAGNOSTIC_BUDGET: Duration = Duration::from_secs(5);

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
                Kind::Cancel | Kind::Shutdown if payload.is_empty() => {
                    if let Some(session) = &mut provider {
                        session.cancel();
                    }
                    Ok(Vec::new())
                }
                Kind::Discover => (|| {
                    let generation = u64::from_le_bytes(
                        payload
                            .as_slice()
                            .try_into()
                            .map_err(|_| "Invalid discovery request")?,
                    );
                    if generation == 0 {
                        return Err("Invalid discovery generation".into());
                    }
                    if provider.is_none() {
                        provider = Some(super::ProbeSession::new()?);
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    let (snapshot, _) = session.discover(request.epoch, generation)?;
                    Ok(encode_snapshot(&snapshot))
                })(),
                Kind::Verify => (|| {
                    let token = decode_token(&payload).map_err(|_| "Invalid verification token")?;
                    if token.worker_epoch != request.epoch {
                        return Err("Stale worker epoch".into());
                    }
                    let session = provider.as_mut().ok_or("Provider unavailable")?;
                    Ok(encode_token(session.verify(token)?))
                })(),
                _ => return Err("Unexpected worker message".into()),
            };
            let (kind, bytes) = match result {
                Ok(bytes) => (Kind::Reply, bytes),
                Err(_) => {
                    if let Some(session) = &mut provider {
                        session.cancel();
                    }
                    (Kind::Error, Vec::new())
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
        if epoch == 0 {
            return Err("Invalid worker epoch".into());
        }
        let (name, mut connection) = pipe::Pipe::server()?;
        let child = job::Child::spawn(executable, &name)?;
        connection.connect(until)?;
        connection.authenticate_client(child.pid())?;
        Ok(Self {
            child: Some(child),
            connection: Some(connection),
            epoch,
            request: 0,
        })
    }

    fn transact(&mut self, kind: Kind, payload: &[u8], until: Instant) -> Result<Vec<u8>, String> {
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
                return Err("Worker rejected request".into());
            }
            Ok(bytes)
        })();
        if result.is_err() {
            self.child = None;
            self.connection = None;
        }
        result
    }

    pub fn ping(&mut self, until: Instant) -> Result<(), String> {
        if !self.transact(Kind::Ping, &[], until)?.is_empty() {
            return Err("Invalid ping reply".into());
        }
        Ok(())
    }

    pub fn discover(
        &mut self,
        generation: u64,
        until: Instant,
    ) -> Result<DiscoverySnapshot, String> {
        let bytes = self.transact(Kind::Discover, &generation.to_le_bytes(), until)?;
        let snapshot = decode_snapshot(&bytes).map_err(|_| "Invalid snapshot payload")?;
        if snapshot.worker_epoch() != self.epoch || snapshot.generation() != generation {
            return Err("Stale discovery reply".into());
        }
        Ok(snapshot)
    }

    pub fn verify(
        &mut self,
        token: SelectionToken,
        until: Instant,
    ) -> Result<SelectionToken, String> {
        let bytes = self.transact(Kind::Verify, &encode_token(token), until)?;
        let observed = decode_token(&bytes).map_err(|_| "Invalid verification payload")?;
        if observed != token {
            return Err("Stale verification reply".into());
        }
        Ok(observed)
    }

    pub fn cancel(&mut self, until: Instant) -> Result<(), String> {
        if !self.transact(Kind::Cancel, &[], until)?.is_empty() {
            return Err("Invalid cancellation reply".into());
        }
        Ok(())
    }

    pub fn shutdown(mut self, until: Instant) -> Result<(), String> {
        if !self.transact(Kind::Shutdown, &[], until)?.is_empty() {
            return Err("Invalid shutdown reply".into());
        }
        self.child.as_ref().ok_or("Worker unavailable")?.wait(until)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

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
