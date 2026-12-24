//! One scan at a time, across the app and the scheduled background scan.

use std::ffi::OsStr;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};
use windows::core::PCWSTR;

use super::{io_error, wide};

const NAME: &str = r"Local\DiskUsage.Scan";

/// Held while scanning. Windows ties a mutex to the thread that took it, so
/// this must be dropped on the same thread.
pub struct ScanLock {
    mutex: OwnedHandle,
    _this_thread_only: PhantomData<*const ()>,
}

impl ScanLock {
    /// `None` when somebody else is still scanning after `wait`. Only scans
    /// saved in the same `data_dir` exclude each other, so trying something out
    /// with separate data does not wait for the real app.
    pub fn acquire(data_dir: &Path, wait: Duration) -> io::Result<Option<Self>> {
        // Names have no room for a long path, nor for `\`. The app and its
        // scheduled scan are the same program and get the same number.
        let mut hasher = DefaultHasher::new();
        data_dir.to_string_lossy().to_lowercase().hash(&mut hasher);
        Self::acquire_named(&format!("{NAME}.{:016x}", hasher.finish()), wait)
    }

    fn acquire_named(name: &str, wait: Duration) -> io::Result<Option<Self>> {
        let name = wide(OsStr::new(name));
        // SAFETY: `name` is null-terminated and outlives the call.
        let mutex =
            unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) }.map_err(io_error)?;
        // SAFETY: the call succeeded, so the handle is valid and only ours.
        let mutex = unsafe { OwnedHandle::from_raw_handle(mutex.0) };
        let millis = wait.as_millis().min(60_000) as u32;
        // SAFETY: the handle is open for the whole call.
        let state = unsafe { WaitForSingleObject(HANDLE(mutex.as_raw_handle()), millis) };
        match state {
            // Abandoned: the last holder crashed. It is ours now.
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Self {
                mutex,
                _this_thread_only: PhantomData,
            })),
            WAIT_TIMEOUT => Ok(None),
            _ => Err(io::Error::last_os_error()),
        }
    }
}

/// Tells the installer that the app is open, so that it can ask for it to be
/// closed first. For as long as this value lives.
pub struct Running {
    _mutex: OwnedHandle,
}

impl Running {
    /// The same name as `AppMutex` in `installer/DiskUsage.iss`.
    const NAME: &str = "DiskUsage.App";

    pub fn announce() -> io::Result<Self> {
        let name = wide(OsStr::new(Self::NAME));
        // SAFETY: `name` is null-terminated and outlives the call.
        let mutex =
            unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr())) }.map_err(io_error)?;
        Ok(Self {
            // SAFETY: the call succeeded, so the handle is valid and only ours.
            _mutex: unsafe { OwnedHandle::from_raw_handle(mutex.0) },
        })
    }
}

impl Drop for ScanLock {
    fn drop(&mut self) {
        // SAFETY: this thread owns the mutex: the type cannot leave it.
        let _ = unsafe { ReleaseMutex(HANDLE(self.mutex.as_raw_handle())) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_data_does_not_wait() {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let _held = ScanLock::acquire(a.path(), Duration::ZERO)
            .unwrap()
            .unwrap();
        std::thread::scope(|s| {
            s.spawn(|| {
                let take = |dir: &Path| ScanLock::acquire(dir, Duration::ZERO).unwrap();
                assert!(take(a.path()).is_none());
                assert!(take(b.path()).is_some());
            });
        });
    }

    #[test]
    fn only_one_holder_at_a_time() {
        let name = format!(r"Local\DiskUsage.Test.{}", std::process::id());
        let take = || ScanLock::acquire_named(&name, Duration::ZERO).unwrap();
        let held = take().unwrap();
        std::thread::scope(|s| {
            s.spawn(|| assert!(take().is_none()));
        });
        drop(held);
        std::thread::scope(|s| {
            s.spawn(|| assert!(take().is_some()));
        });
    }
}
