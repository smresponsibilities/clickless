#![cfg(all(windows, feature = "semantic-hints"))]

// Independent process-level test: the shipped GUI executable must enter
// worker mode before tray/single-instance initialization.
#[test]
fn packaged_gui_worker_authenticates_and_replies_twice() {
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    let started = std::time::Instant::now();
    clickless_platform::windows::hint_probe::transport::smoke_worker(executable)
        .expect("native job, authenticated pipe and two ping replies");
    eprintln!(
        "windows-latest CI runner: worker smoke roundtrip total_ms={}",
        started.elapsed().as_millis()
    );
}
