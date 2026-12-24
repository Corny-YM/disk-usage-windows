//! A scan from start to history, the same for the app, the schedule and the CLI.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use crate::platform::ScanLock;
use crate::scan::{self, Progress, Scan, ScanError};
use crate::store::{Snapshot, Store, Trigger};

const POLL: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub enum JobError {
    /// Another scan is running and `wait` was false.
    Busy,
    Scan(ScanError),
    /// Measured, but not saved.
    Save(Box<Scan>, anyhow::Error),
    Lock(std::io::Error),
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Busy => f.write_str("Đang có một lần quét khác"),
            Self::Scan(e) => e.fmt(f),
            Self::Save(_, e) => write!(f, "Đã quét xong nhưng không lưu được: {e:#}"),
            Self::Lock(e) => write!(f, "Không bắt đầu quét được: {e}"),
        }
    }
}

impl std::error::Error for JobError {}

/// Blocks until done. With `wait`, first lets a scan running elsewhere finish;
/// cancelling `progress` ends the wait too.
pub fn run(
    data_dir: &Path,
    root: &Path,
    trigger: Trigger,
    wait: bool,
    progress: &Progress,
) -> Result<(Scan, Snapshot), JobError> {
    let _lock = loop {
        match ScanLock::acquire(data_dir, if wait { POLL } else { Duration::ZERO }) {
            Ok(Some(lock)) => break lock,
            Ok(None) if !wait => return Err(JobError::Busy),
            Ok(None) if progress.is_cancelled() => {
                return Err(JobError::Scan(ScanError::Cancelled));
            }
            Ok(None) => progress.set_waiting(true),
            Err(e) => return Err(JobError::Lock(e)),
        }
    };
    progress.set_waiting(false);
    let scan = scan::scan(root, progress).map_err(JobError::Scan)?;
    match Store::open(data_dir).and_then(|mut store| store.save(&scan, trigger)) {
        Ok(snapshot) => Ok((scan, snapshot)),
        Err(e) => Err(JobError::Save(Box::new(scan), e)),
    }
}
