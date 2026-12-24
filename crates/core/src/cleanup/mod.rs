//! What can be cleaned up, and moving it to the Recycle Bin.

pub mod protection;
pub mod rules;

use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub use protection::{Protection, Refusal, Shield, Survey, Why};
pub use rules::{Advice, Kept, Level, Suggestion, advise};

use crate::platform::{
    self, DriveKind, EntryKind, KnownFolders, RecycleBin, RecycleFailure, Volume,
};
use crate::scan::Lister;

/// Things in the Temp folder younger than this may still be in use.
pub const TEMP_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// Something the user wants gone, as it was when they saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    /// From the Temp folder: must not have changed lately.
    pub temp: bool,
}

/// Why something stayed where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecycleError {
    /// Does not fit the Recycle Bin of its drive.
    TooLarge,
    /// Fits only if Windows deletes older things in there for good.
    BinFull,
    /// Names of the programs, may be empty.
    InUse(Vec<String>),
    NoRecycleBin,
    /// Missing, or not the same thing as at the scan.
    Gone,
    /// In the Temp folder and written to lately.
    Fresh,
    Protected(Shield),
    Denied,
    Other(String),
}

impl std::fmt::Display for RecycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => f.write_str("Quá lớn so với Thùng rác của ổ này"),
            Self::BinFull => {
                f.write_str("Thùng rác sắp đầy, chuyển thêm thì Windows xoá hẳn đồ cũ trong đó")
            }
            Self::InUse(names) if names.is_empty() => {
                f.write_str("Một chương trình đang dùng mục này")
            }
            Self::InUse(names) => write!(f, "Đang được dùng bởi {}", names.join(", ")),
            Self::NoRecycleBin => f.write_str("Ổ này không có hoặc đã tắt Thùng rác"),
            Self::Gone => f.write_str("Đã đổi hoặc không còn, hãy quét lại"),
            Self::Fresh => f.write_str("Vừa thay đổi trong 24 giờ qua"),
            Self::Protected(shield) => write!(f, "{shield}, được bảo vệ"),
            Self::Denied => f.write_str("Bạn không có quyền chuyển mục này"),
            Self::Other(reason) => f.write_str(reason),
        }
    }
}

/// Whether anything on this drive can go to a Recycle Bin at all.
pub fn has_recycle_bin(volume: &Volume) -> bool {
    volume.kind != DriveKind::Network && !platform::recycle_bin(&volume.root).turned_off
}

/// Whether `path` lies in the Temp folder, where age matters.
pub fn is_in_temp(folders: &KnownFolders, path: &Path) -> bool {
    rules::starts_with(path, &folders.local.join("Temp"))
}

/// Everything that can be found out without touching the item. Returns the real
/// path to act on. `before` is the size of what will go to the bin first.
///
/// The app asks this before the confirmation, to tell what will stay behind;
/// [`recycle`] asks it again right before moving.
pub fn check(
    guard: &Protection,
    item: &Item,
    before: u64,
    now: SystemTime,
) -> Result<PathBuf, RecycleError> {
    let path = guard.check(&item.path).map_err(|refusal| match refusal {
        Refusal::Gone => RecycleError::Gone,
        Refusal::Protected(shield) => RecycleError::Protected(shield),
    })?;
    let meta = std::fs::symlink_metadata(&path).map_err(|_| RecycleError::Gone)?;
    if meta.is_dir() != item.is_dir {
        return Err(RecycleError::Gone);
    }
    if item.temp {
        let newest = newest_change(&path).map_err(|_| RecycleError::Fresh)?;
        if !is_old(newest, now) {
            return Err(RecycleError::Fresh);
        }
    }
    let volume = platform::volume_of(&path).map_err(|_| RecycleError::NoRecycleBin)?;
    if volume.kind == DriveKind::Network {
        return Err(RecycleError::NoRecycleBin);
    }
    fits(&platform::recycle_bin(&volume.root), item.size, before)?;
    Ok(path)
}

fn fits(bin: &RecycleBin, size: u64, before: u64) -> Result<(), RecycleError> {
    if bin.turned_off {
        return Err(RecycleError::NoRecycleBin);
    }
    let Some(capacity) = bin.capacity else {
        return Ok(());
    };
    if size > capacity {
        return Err(RecycleError::TooLarge);
    }
    // A full bin makes room by itself: the oldest things in it are gone.
    let after = bin
        .used
        .unwrap_or(0)
        .saturating_add(before)
        .saturating_add(size);
    if after > capacity {
        return Err(RecycleError::BinFull);
    }
    Ok(())
}

/// Move one item to the Recycle Bin, or leave it untouched and say why. There
/// is no other way out of this app for a user's file.
///
/// Slow, and uses COM: not for the UI thread.
pub fn recycle(guard: &Protection, item: &Item, now: SystemTime) -> Result<(), RecycleError> {
    let path = check(guard, item, 0, now)?;
    platform::recycle(&path).map_err(|failure| match failure {
        RecycleFailure::TooLarge => RecycleError::TooLarge,
        RecycleFailure::NoRecycleBin => RecycleError::NoRecycleBin,
        RecycleFailure::Gone => RecycleError::Gone,
        RecycleFailure::InUse => RecycleError::InUse(platform::programs_using(&path)),
        RecycleFailure::Denied => {
            // Windows says "denied" for a folder with an open file in it, too.
            let names = platform::programs_using(&path);
            if names.is_empty() {
                RecycleError::Denied
            } else {
                RecycleError::InUse(names)
            }
        }
        RecycleFailure::TooDeep => RecycleError::Other("Đường dẫn quá dài so với Thùng rác".into()),
        RecycleFailure::Other(reason) => {
            RecycleError::Other(format!("Windows không chuyển được: {reason}"))
        }
    })
}

/// `None`, an unknown time, never counts as old.
fn is_old(changed: Option<SystemTime>, now: SystemTime) -> bool {
    changed.is_some_and(|at| now.duration_since(at).is_ok_and(|age| age >= TEMP_AGE))
}

/// The latest change to `path` or anything in it. `None` when one is unknown.
fn newest_change(path: &Path) -> io::Result<Option<SystemTime>> {
    let meta = std::fs::symlink_metadata(path)?;
    let mut newest = meta.modified()?.max(meta.created()?);
    if !meta.is_dir() {
        return Ok(Some(newest));
    }
    let lister = Lister::for_path(path);
    let mut waiting = vec![std::fs::canonicalize(path)?];
    let mut unknown = false;
    while let Some(dir) = waiting.pop() {
        lister.list(&dir, |entry| {
            match entry.touched {
                Some(at) => newest = newest.max(at),
                None => unknown = true,
            }
            if entry.kind == EntryKind::Dir {
                waiting.push(dir.join(&entry.name));
            }
            ControlFlow::Continue(())
        })?;
    }
    Ok((!unknown).then_some(newest))
}

#[cfg(test)]
mod tests;
