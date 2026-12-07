//! Experimental worker transport. No keyboard capture or pointer output.
//! The connected peer is authenticated before any frame is decoded.
mod job;
mod pipe;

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
        let parent = parent.to_str().ok_or("Invalid parent PID")?
            .parse::<u32>().map_err(|_| "Invalid parent PID")?;
        let creation = creation.to_str().ok_or("Invalid parent identity")?
            .parse::<u64>().map_err(|_| "Invalid parent identity")?;
        super::verify_startup_dpi()?;
        let mut connection = pipe::Pipe::client(&name, parent, creation)?;
        let mut epoch = None;
        let mut last = 0;
        loop {
            // Persistent worker may remain idle. Its Job Object is the
            // parent-death boundary; each response has a finite deadline.
            let (request, payload) = read_frame(&mut connection, Instant::now() + Duration::from_secs(300))?;
            if epoch.is_some_and(|value| value != request.epoch)
                || request.request <= last
                || !payload.is_empty()
            {
                return Err("Invalid worker request".into());
            }
            epoch = Some(request.epoch);
            last = request.request;
            let kind = match request.kind {
                Kind::Ping | Kind::Cancel | Kind::Shutdown => Kind::Reply,
                // Snapshot serialization/dispatch is a subsequent gate.
                Kind::Discover | Kind::Verify => Kind::Error,
                _ => return Err("Unexpected worker message".into()),
            };
            let reply = Header::new(kind, request.epoch, request.request, 0)
                .map_err(|_| "Cannot construct reply")?;
            write_frame(&mut connection, reply, &[], deadline())?;
            if request.kind == Kind::Shutdown {
                return Ok(());
            }
        }
    })())
}

fn read_frame(
    connection: &mut pipe::Pipe,
    until: Instant,
) -> Result<(Header, Vec<u8>), String> {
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
    header.validate_payload(payload).map_err(|_| "Invalid IPC payload")?;
    connection.write_all(&header.encode().map_err(|_| "Invalid IPC header")?, until)?;
    connection.write_all(payload, until)
}

/// Read-only process/pipe smoke path; never starts a GUI or installs hooks.
/// The supplied executable must be the packaged Clickless binary.
pub fn smoke_worker(executable: &std::path::Path) -> Result<(), String> {
    let (name, mut connection) = pipe::Pipe::server()?;
    let child = job::Child::spawn(executable, &name)?;
    let until = deadline();
    connection.connect(until)?;
    connection.authenticate_client(child.pid())?;
    for (request, kind) in [(1, Kind::Ping), (2, Kind::Ping), (3, Kind::Shutdown)] {
        let header = Header::new(kind, 1, request, 0).map_err(|_| "Invalid request")?;
        write_frame(&mut connection, header, &[], until)?;
        let (reply, payload) = read_frame(&mut connection, until)?;
        header.validate_reply(reply).map_err(|_| "Unexpected reply")?;
        if reply.kind != Kind::Reply || !payload.is_empty() {
            return Err("Worker rejected smoke request".into());
        }
    }
    child.wait(until)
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
        assert!(server.read_exact(&mut bytes, started + Duration::from_millis(50)).is_err());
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
