#![cfg(all(windows, feature = "semantic-hints"))]

use clickless_platform::windows::hint_probe::transport::{Worker, WorkerExitWitness};
use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct MiniParent(Child);

impl Drop for MiniParent {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const READY: &str = "CLICKLESS_TEST_PARENT_READY";

#[test]
#[ignore = "subprocess entry point, explicitly invoked by crash test"]
fn mini_parent_entry() {
    let ready = std::env::var_os(READY).expect("private fixture directory");
    let ready = Path::new(&ready);
    let exe = Path::new(env!("CARGO_BIN_EXE_clickless"));
    let mut worker = Worker::spawn(exe, 1, Instant::now() + Duration::from_secs(5)).unwrap();
    worker
        .ping(Instant::now() + Duration::from_secs(5))
        .unwrap();
    let (pid, creation) = worker.process_identity().unwrap();
    let temporary = ready.with_extension("tmp");
    std::fs::write(&temporary, format!("{pid} {creation}")).unwrap();
    std::fs::rename(temporary, ready).unwrap();
    // Keep both job and pipe owned by this process until abrupt death.
    std::thread::sleep(Duration::from_secs(30));
    panic!("outer fixture failed to terminate mini-parent");
}

#[test]
fn abrupt_parent_death_terminates_authenticated_packaged_worker() {
    let directory = std::env::temp_dir().join(format!(
        "clickless-parent-crash-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&directory).unwrap();
    let ready = directory.join("ready");
    let mut parent = MiniParent(
        Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "mini_parent_entry"])
            .env(READY, &ready)
            .spawn()
            .unwrap(),
    );
    let until = Instant::now() + Duration::from_secs(10);
    let identity = loop {
        if let Ok(value) = std::fs::read_to_string(&ready) {
            break value;
        }
        assert!(parent.0.try_wait().unwrap().is_none());
        assert!(
            Instant::now() < until,
            "mini-parent failed to publish identity"
        );
        std::thread::sleep(Duration::from_millis(25));
    };
    let (pid, creation) = identity.split_once(' ').unwrap();
    let witness = WorkerExitWitness::open(pid.parse().unwrap(), creation.parse().unwrap()).unwrap();
    let started = Instant::now();
    parent
        .0
        .kill()
        .expect("terminate mini-parent without Rust Drop");
    witness
        .wait(started + Duration::from_secs(1))
        .expect("worker survived abrupt parent death");
    let elapsed = started.elapsed().as_millis();
    parent.0.wait().unwrap();
    std::fs::remove_dir_all(directory).unwrap();
    eprintln!("windows-latest CI runner: parent_crash_worker_exit_ms={elapsed}");
}
