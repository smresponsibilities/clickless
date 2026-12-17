#![cfg(all(windows, feature = "semantic-hints"))]

// Separate integration test process: unrelated test threads must not
// perturb the parent's handle-count measurement.
#[test]
fn packaged_worker_last_job_handle_closes_and_twenty_cycles_do_not_leak() {
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    clickless_platform::windows::hint_probe::transport::smoke_worker_containment(executable)
        .expect("kill-on-close while pipe remains open and no parent handle growth");
}
