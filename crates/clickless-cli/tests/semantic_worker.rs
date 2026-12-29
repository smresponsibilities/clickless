#![cfg(all(windows, feature = "semantic-hints"))]

use clickless_core::hints::wire::payload::SelectionSource;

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

#[test]
fn prepared_worker_remains_read_only_and_replies_to_ping() {
    use clickless_platform::windows::hint_probe::transport::Worker;
    use std::time::{Duration, Instant};

    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    let until = Instant::now() + Duration::from_secs(5);
    let mut worker = Worker::spawn(executable, 1, until).expect("authenticated worker");
    let started = Instant::now();
    worker
        .prepare(until)
        .expect("prepare COM without discovery");
    let prepare_ms = started.elapsed().as_millis();
    worker.prepare(until).expect("idempotent preparation");
    worker
        .ping(until)
        .expect("ordinary empty ping remains supported");
    worker
        .shutdown(until)
        .expect("bounded prepared worker shutdown");
    eprintln!("windows-latest CI runner: provider_prepare_ms={prepare_ms}");
}

// The fixture independently creates and identifies its actual top-level
// window. The test does not send mouse input or share UIA candidate IDs
// with the fixture. Fixture scope is independent of foreground-lock policy.
static DESKTOP: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct Fixture {
    process: std::process::Child,
    directory: std::path::PathBuf,
}

impl Fixture {
    fn start(mode: &str) -> Self {
        let directory = std::env::temp_dir().join(format!(
            "clickless-fixture-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("semantic-desktop.ps1");
        let process = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(script)
            .arg("-Mode")
            .arg(mode)
            .arg("-Directory")
            .arg(&directory)
            .spawn()
            .expect("start Windows fixture host");
        Self { process, directory }
    }

    fn window(&mut self) -> u64 {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(40);
        loop {
            if let Ok(value) = std::fs::read_to_string(self.directory.join("ready")) {
                return value.trim().parse().expect("fixture HWND");
            }
            assert!(
                self.process.try_wait().unwrap().is_none(),
                "fixture exited before publishing window; see fixture stderr"
            );
            assert!(
                std::time::Instant::now() < until,
                "fixture could not publish a visible window"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::write(self.directory.join("stop"), []);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < until {
            if self.process.try_wait().ok().flatten().is_some() {
                let _ = std::fs::remove_dir_all(&self.directory);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn discover_fixture(mode: &str) {
    use clickless_core::hints::snapshot::{SelectionToken, SemanticRole};
    use clickless_core::hints::wire::payload::encode_snapshot;
    use clickless_platform::windows::hint_probe::transport::Worker;
    use std::time::{Duration, Instant};

    let _desktop = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut fixture = Fixture::start(mode);
    let hwnd = fixture.window();
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    let started = Instant::now();
    let deadline = started + Duration::from_secs(5);
    #[cfg(feature = "test-fixture-target")]
    let mut worker = Worker::spawn_fixture(executable, 1, deadline, hwnd).unwrap();
    #[cfg(not(feature = "test-fixture-target"))]
    let mut worker = Worker::spawn(executable, 1, deadline).unwrap();
    let spawn_ms = started.elapsed().as_millis();
    // Browser title readiness is not accessibility-tree readiness. Only
    // retry successful read-only snapshots that lack the expected controls;
    // a rejected RPC or wrong window is still an immediate test failure.
    let hydration_started = Instant::now();
    let until = hydration_started + Duration::from_secs(8);
    let mut generation = 1;
    loop {
        let snapshot = worker
            .discover(generation, until)
            .expect("fixture readiness discovery");
        assert_eq!(
            snapshot.window().token,
            hwnd,
            "worker scanned a different window"
        );
        let controls = snapshot.candidates();
        let button = controls.iter().any(|c| c.role == SemanticRole::Button);
        let password = controls
            .iter()
            .any(|c| c.role == SemanticRole::Edit && c.is_password);
        let link = controls.iter().any(|c| c.role == SemanticRole::Link);
        if button && password && (mode != "edge" || link) {
            break;
        }
        assert!(
            mode == "edge" && Instant::now() < until,
            "fixture expected interactive controls absent"
        );
        generation += 1;
        std::thread::sleep(Duration::from_millis(250));
    }
    let hydration_ms = hydration_started.elapsed().as_millis();
    let discovery_started = Instant::now();
    let snapshot = worker
        .discover(generation + 1, discovery_started + Duration::from_secs(6))
        .expect("warm fixture discovery");
    assert_eq!(snapshot.window().token, hwnd);
    let discovery_ms = discovery_started.elapsed().as_millis();
    assert!(
        snapshot
            .candidates()
            .iter()
            .any(|c| c.role == SemanticRole::Button),
        "fixture button absent"
    );
    let password = snapshot
        .candidates()
        .iter()
        .find(|c| c.role == SemanticRole::Edit && c.is_password)
        .copied()
        .expect("protected fixture edit must remain targetable");
    let wire = encode_snapshot(&snapshot);
    let secret = b"FakeSecret#99";
    assert!(!wire.windows(secret.len()).any(|w| w == secret));
    assert!(!format!("{snapshot:?}").contains("FakeSecret#99"));
    let token = SelectionToken {
        worker_epoch: snapshot.worker_epoch(),
        generation: snapshot.generation(),
        window: snapshot.window(),
        candidate: password,
    };
    let verify_started = Instant::now();
    assert_eq!(
        worker
            .verify(
                token,
                SelectionSource::Labels,
                verify_started + Duration::from_secs(5)
            )
            .unwrap(),
        token
    );
    let verify_ms = verify_started.elapsed().as_millis();
    worker
        .shutdown(Instant::now() + Duration::from_secs(5))
        .unwrap();
    eprintln!(
        "windows-latest CI runner: mode={mode} spawn_ms={spawn_ms} hydration_ms={hydration_ms} warm_discovery_ms={discovery_ms} verify_ms={verify_ms} candidates={}",
        snapshot.candidates().len()
    );
}

#[test]
fn native_desktop_controls_and_password_geometry_through_packaged_worker() {
    discover_fixture("native");
}

#[test]
fn edge_non_headless_accessibility_and_password_geometry_through_packaged_worker() {
    discover_fixture("edge");
}

#[cfg(feature = "test-fixture-target")]
#[test]
fn hung_wm_getobject_times_out_and_respawns_healthy_worker() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    clickless_platform::windows::hint_probe::fixture_validation::hung_provider_recovery(executable)
        .expect("real WM_GETOBJECT hang, bounded timeout, exit and fresh discovery");
}

#[cfg(feature = "test-fixture-target")]
#[test]
fn randomized_native_dense_controls_reject_moved_target() {
    let _desktop = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    clickless_platform::windows::hint_probe::fixture_validation::dense_and_moved_controls(
        executable,
    )
    .expect("native dense button discovery and moved target rejection");
}

#[cfg(feature = "test-fixture-target")]
#[test]
fn edge_virtual_controls_verify_and_unrelated_tie_is_rejected() {
    use clickless_core::hints::snapshot::{SelectionToken, SemanticRole};
    use clickless_platform::windows::hint_probe::transport::Worker;
    use std::time::{Duration, Instant};

    let _desktop = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut fixture = Fixture::start("edge-virtual");
    let hwnd = fixture.window();
    let until = Instant::now() + Duration::from_secs(12);
    let oracle = loop {
        if let Ok(value) = std::fs::read_to_string(fixture.directory.join("oracle")) {
            break value;
        }
        if let Some(status) = fixture.process.try_wait().unwrap() {
            panic!("Edge oracle exited ({status}); see fixture stderr");
        }
        assert!(Instant::now() < until, "Edge oracle did not publish nodes");
        std::thread::sleep(Duration::from_millis(50));
    };
    let points: std::collections::HashMap<_, _> = oracle
        .lines()
        .map(|line| {
            let mut parts = line.split_whitespace();
            let key = parts.next().unwrap();
            let x = parts.next().unwrap().parse::<i64>().unwrap();
            let y = parts.next().unwrap().parse::<i64>().unwrap();
            assert!(parts.next().is_none());
            (key, (x, y))
        })
        .collect();
    assert_eq!(points.len(), 6);
    assert!((1..=8).contains(&points["link_leaf"].0));
    assert_eq!(points["link_leaf"].1, 0);
    assert_eq!(
        points["a"], points["b"],
        "provider did not expose sibling tie"
    );
    assert_eq!(
        points["tab"], points["close"],
        "provider did not expose nested tie"
    );
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    let mut worker =
        Worker::spawn_fixture(executable, 1, Instant::now() + Duration::from_secs(5), hwnd)
            .unwrap();
    for (generation, key, role) in [
        (1, "link", SemanticRole::Link),
        (2, "close", SemanticRole::Button),
    ] {
        let snapshot = worker
            .discover(generation, Instant::now() + Duration::from_secs(6))
            .unwrap();
        assert_eq!(snapshot.window().token, hwnd);
        assert!(!snapshot.candidates().iter().any(|c| c.point == points["a"]));
        let candidate = snapshot
            .candidates()
            .iter()
            .find(|c| c.role == role && c.point == points[key])
            .copied()
            .expect("independently identified virtual target missing");
        let token = SelectionToken {
            worker_epoch: snapshot.worker_epoch(),
            generation: snapshot.generation(),
            window: snapshot.window(),
            candidate,
        };
        assert_eq!(
            worker
                .verify(
                    token,
                    SelectionSource::Labels,
                    Instant::now() + Duration::from_secs(5)
                )
                .unwrap(),
            token
        );
    }
    worker
        .shutdown(Instant::now() + Duration::from_secs(5))
        .unwrap();
}

// Use the production foreground path, not the read-only fixture override.
// The WPF host independently observes its own offsets and physical bounds.
#[cfg(feature = "test-fixture-target")]
#[test]
#[ignore = "requires isolated interactive Windows CI desktop"]
fn native_nested_scroll_changes_only_selected_region() {
    use clickless_core::hints::scroll::ScrollDirection;
    use clickless_core::hints::snapshot::{SelectionToken, SemanticRole};
    use clickless_platform::windows::hint_probe::transport::Worker;
    use std::time::{Duration, Instant};

    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    let _desktop = DESKTOP.lock().unwrap_or_else(|poison| poison.into_inner());
    let mut fixture = Fixture::start("native-scroll");
    let hwnd = fixture.window();
    let read_oracle = || {
        std::fs::read_to_string(fixture.directory.join("scroll-oracle"))
            .ok()
            .and_then(|text| {
                let values: Vec<i64> = text
                    .split_whitespace()
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .ok()?;
                <[i64; 8]>::try_from(values).ok()
            })
    };
    let until = Instant::now() + Duration::from_secs(5);
    let before = loop {
        if let Some(values) = read_oracle() {
            break values;
        }
        assert!(Instant::now() < until, "WPF scroll oracle absent");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(&before[4..7], &[0, 0, 0]);
    assert!(before[7] > 0, "inner viewport unavailable");
    let executable = std::path::Path::new(env!("CARGO_BIN_EXE_clickless"));
    let until = Instant::now() + Duration::from_secs(5);
    let mut worker = Worker::spawn(executable, 1, until).expect("authenticated worker");
    worker.prepare(until).expect("prepared UIA worker");
    let scroll = |worker: &mut Worker, generation, direction, geometry: &[i64; 8]| {
        let snapshot = worker
            .discover_scroll(generation, Instant::now() + Duration::from_secs(5))
            .expect("discover actual scroll regions");
        assert_eq!(snapshot.window().token, hwnd, "wrong foreground window");
        let regions: Vec<_> = snapshot
            .candidates()
            .iter()
            .filter(|candidate| {
                let bounds = candidate.target.bounds;
                candidate.role == SemanticRole::Other
                    && (bounds.x - geometry[0]).abs() <= 2
                    && (bounds.y - geometry[1]).abs() <= 2
                    && (bounds.x + bounds.width - geometry[2]).abs() <= 2
                    && (bounds.y + bounds.height - geometry[3]).abs() <= 2
            })
            .collect();
        assert_eq!(regions.len(), 1, "inner region identity ambiguous");
        let token = SelectionToken {
            worker_epoch: snapshot.worker_epoch(),
            generation: snapshot.generation(),
            window: snapshot.window(),
            candidate: *regions[0],
        };
        let receipt = worker
            .scroll(
                token,
                direction,
                Instant::now() + Duration::from_millis(500),
            )
            .expect("one explicit native scroll");
        assert_eq!(receipt.token, token);
        assert_eq!(receipt.blocked, None);
    };
    scroll(&mut worker, 1, ScrollDirection::Down, &before);
    let until = Instant::now() + Duration::from_secs(2);
    let after = loop {
        if let Some(values) = read_oracle() {
            assert_eq!(&values[5..7], &before[5..7], "unselected region scrolled");
            if values[4] > before[4] {
                break values;
            }
        }
        assert!(Instant::now() < until, "inner region did not scroll");
        std::thread::sleep(Duration::from_millis(50));
    };
    eprintln!(
        "native nested scroll offsets before={:?} after={:?}",
        &before[4..],
        &after[4..]
    );
    let changed = |previous: [i64; 8], geometry_must_widen: bool| {
        let until = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(values) = read_oracle() {
                assert_eq!(&values[5..7], &before[5..7], "unselected region scrolled");
                assert_eq!(values[7], before[7], "inner viewport changed");
                if values[4] != previous[4] && (!geometry_must_widen || values[2] > previous[2]) {
                    return values;
                }
            }
            assert!(
                Instant::now() < until,
                "half-page action did not update the selected region as expected: before={previous:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let assert_half_page = |from: [i64; 8], to: [i64; 8], sign: i64| {
        let signed_delta = sign * (to[4] - from[4]);
        assert!(
            signed_delta > 0 && (signed_delta * 2 - before[7]).abs() <= 3,
            "wrong live half-page magnitude: direction={sign} before={from:?} after={to:?}"
        );
    };
    scroll(&mut worker, 2, ScrollDirection::HalfPageDown, &after);
    let down = changed(after, false);
    assert_half_page(after, down, 1);
    scroll(&mut worker, 3, ScrollDirection::HalfPageUp, &down);
    let up = changed(down, false);
    assert_half_page(down, up, -1);
    assert!(
        (up[4] - after[4]).abs() <= 2,
        "reverse did not undo the half-page"
    );

    // The second down uses a fresh position, not the first action's old
    // percentage. WPF widens this same region on crossing 120 DIP, so
    // the reverse also needs a newly discovered, independently located hit.
    scroll(&mut worker, 4, ScrollDirection::HalfPageDown, &up);
    let first_down = changed(up, false);
    assert_half_page(up, first_down, 1);
    scroll(&mut worker, 5, ScrollDirection::HalfPageDown, &first_down);
    let second_down = changed(first_down, true);
    assert_half_page(first_down, second_down, 1);
    scroll(&mut worker, 6, ScrollDirection::HalfPageUp, &second_down);
    let reversed = changed(second_down, false);
    assert_half_page(second_down, reversed, -1);
    assert!(
        (reversed[4] - first_down[4]).abs() <= 2,
        "reverse did not use the fresh position"
    );
    eprintln!(
        "native half-page viewport={} small={} down={} up={} consecutive=[{}, {}] reversed={}",
        before[7], after[4], down[4], up[4], first_down[4], second_down[4], reversed[4]
    );
    worker
        .shutdown(Instant::now() + Duration::from_secs(2))
        .expect("bounded shutdown");
}
