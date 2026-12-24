//! One scan at a time, across the app and the scheduled background scan.

use std::ffi::OsStr;
use std::io;
use std::marker::PhantomData;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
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
    /// `None` when somebody else is still scanning after `wait`.
    pub fn acquire(wait: Duration) -> io::Result<Option<Self>> {
        Self::acquire_named(NAME, wait)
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
