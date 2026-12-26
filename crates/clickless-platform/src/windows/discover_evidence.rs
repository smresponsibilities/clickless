//! Bounded receipts for the isolated Discover fixture; never a production feature or authorization input.
use std::cell::{Cell, RefCell};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::time::Instant;

const MAX_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy)]
pub(super) enum Phase {
    Dispatch,
    Reply,
    Rejected,
    Painted,
    Scope,
    Root,
    Walk,
    LivePoint,
    ChildCache,
    Validate,
    Complete,
}

impl Phase {
    fn as_str(self) -> &'static str {
        match self {
            Self::Dispatch => "dispatch",
            Self::Reply => "reply",
            Self::Rejected => "rejected",
            Self::Painted => "painted",
            Self::Scope => "scope",
            Self::Root => "root",
            Self::Walk => "walk",
            Self::LivePoint => "live-point",
            Self::ChildCache => "child-cache",
            Self::Validate => "validate",
            Self::Complete => "complete",
        }
    }
}

#[derive(Default)]
pub(super) struct Counts {
    pub visited: usize,
    pub point_calls: usize,
    pub point_us: u128,
    pub child_calls: usize,
    pub child_us: u128,
    pub root_us: u128,
    pub root_cache_us: u128,
}

pub(super) struct Trace {
    file: RefCell<File>,
    bytes: Cell<u64>,
    generation: u64,
    started: Instant,
}

impl Trace {
    pub(super) fn open(provider: bool, generation: u64, started: Instant) -> Option<Self> {
        let folder = crate::gui_error::log_file_path()?.parent()?.to_owned();
        // The existing fixture enables this file only around the timed
        // benchmark. No diagnostics for normal builds or unmarked sessions.
        if !folder.join("discover-benchmark.enabled").is_file() {
            return None;
        }
        let name = if provider {
            "discover-provider.v1"
        } else {
            "discover-daemon.v1"
        };
        Self::at(&folder.join(name), generation, started)
    }

    fn at(path: &std::path::Path, generation: u64, started: Instant) -> Option<Self> {
        // One file per actor. Provider holds its handle for the activation;
        // checkpoint writes don't open/stat the file or copy an old log.
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()?;
        let bytes = file.metadata().ok()?.len();
        Some(Self {
            file: RefCell::new(file),
            bytes: Cell::new(bytes),
            generation,
            started,
        })
    }

    pub(super) fn mark(&self, phase: Phase, counts: &Counts) {
        let elapsed = self.started.elapsed().as_micros();
        let Counts {
            visited,
            point_calls,
            point_us,
            child_calls,
            child_us,
            root_us,
            root_cache_us,
        } = counts;
        let line = format!(
            "{} {} {elapsed} {visited} {point_calls} {point_us} {child_calls} {child_us} {root_us} {root_cache_us}\n",
            self.generation,
            phase.as_str()
        );
        self.append_row(&line);
    }

    fn append_row(&self, line: &str) {
        let next = self.bytes.get().saturating_add(line.len() as u64);
        if next <= MAX_BYTES {
            // Reserve even on partial writes; diagnostic I/O must not
            // alter the actual provider result or increase the file cap.
            self.bytes.set(next);
            let _ = self.file.borrow_mut().write_all(line.as_bytes());
        }
    }
}

/// Log bounded progress while work is outstanding, not a per-control trace.
pub(super) fn sampled_call(count: usize) -> bool {
    matches!(count, 1 | 17 | 33 | 49)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receipt_retains_earlier_rows_when_quota_is_reached() {
        let temp =
            std::env::temp_dir().join(format!("clickless-discover-receipt-{}", std::process::id()));
        let _ = std::fs::remove_file(&temp);
        let trace = Trace::at(&temp, 8, Instant::now()).unwrap();
        trace.mark(Phase::Dispatch, &Counts::default());
        let first = trace.bytes.get() as usize;
        trace.append_row(&"x".repeat(MAX_BYTES as usize - first));
        drop(trace);
        let trace = Trace::at(&temp, 9, Instant::now()).unwrap();
        trace.mark(Phase::Painted, &Counts::default());
        drop(trace);
        let result = std::fs::read(&temp).unwrap();
        std::fs::remove_file(&temp).unwrap();
        assert_eq!(result.len(), MAX_BYTES as usize);
        assert!(result.starts_with(b"8 dispatch "));
        assert!(result.ends_with(b"x"));
    }

    #[test]
    fn only_four_checkpoints_per_rpc_class() {
        assert_eq!(
            (1..=2048).filter(|&n| sampled_call(n)).collect::<Vec<_>>(),
            [1, 17, 33, 49]
        );
    }
}
