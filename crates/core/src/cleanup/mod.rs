//! What can be cleaned up, and moving it to the Recycle Bin.

mod erase;
pub mod protection;
pub mod rules;

use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, SystemTime};

pub use erase::erase;
pub use protection::{Protection, Refusal, Shield, Survey, Why};
pub use rules::{Advice, Kept, Level, Suggestion, advise};

use crate::platform::{
    self, DriveKind, EntryKind, KnownFolders, Program, RecycleBin, RecycleFailure, Volume,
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
    /// A folder whose files go one by one, because somebody always has a few of
    /// them open. Only for caches in which every file stands on its own.
    pub piecemeal: bool,
}

/// What came of an item that went to the Recycle Bin, or was deleted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub size: u64,
    /// What stayed behind. Always zero for what goes to the bin as a whole.
    pub left: u64,
    pub left_files: u64,
}

/// Why something stayed where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecycleError {
    /// Does not fit the Recycle Bin of its drive.
    TooLarge,
    /// Fits only if Windows deletes older things in there for good.
    BinFull,
    /// Names of the programs that can be closed, may be empty.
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
    let path = look(guard, item, now)?;
    fits(&bin_for(&path)?, item.size, before)?;
    Ok(path)
}

/// Whether the item may go at all, wherever to. Returns its real path.
fn look(guard: &Protection, item: &Item, now: SystemTime) -> Result<PathBuf, RecycleError> {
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
    Ok(path)
}

fn bin_for(path: &Path) -> Result<RecycleBin, RecycleError> {
    let volume = platform::volume_of(path).map_err(|_| RecycleError::NoRecycleBin)?;
    if volume.kind == DriveKind::Network {
        return Err(RecycleError::NoRecycleBin);
    }
    Ok(platform::recycle_bin(&volume.root))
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

/// Move one item to the Recycle Bin, or leave it untouched and say why.
/// What does not fit can only be [`erase`]d, which the user has to ask for.
///
/// `done` counts the bytes moved so far, for those who watch.
///
/// Slow, and uses COM: not for the UI thread.
pub fn recycle(
    guard: &Protection,
    item: &Item,
    now: SystemTime,
    done: &AtomicU64,
) -> Result<Moved, RecycleError> {
    let path = check(guard, item, 0, now)?;
    if item.piecemeal && item.is_dir {
        return recycle_files(guard, &path, done);
    }
    platform::recycle(&path).map_err(|failure| explain(failure, &path))?;
    done.fetch_add(item.size, Relaxed);
    Ok(Moved {
        size: item.size,
        ..Moved::default()
    })
}

/// Move every file in `folder` that nobody holds on to. The folders stay, as
/// the owner of a cache expects to find them.
fn recycle_files(
    guard: &Protection,
    folder: &Path,
    done: &AtomicU64,
) -> Result<Moved, RecycleError> {
    let files = files_in(folder).map_err(unreadable)?;
    // The cache may have grown since the scan.
    let total = files.iter().map(|(_, size)| size).sum();
    fits(&bin_for(folder)?, total, 0)?;
    each_file(guard, files, done, platform::recycle)
}

/// Let every one of `files` `go`, except the protected ones.
fn each_file(
    guard: &Protection,
    files: Vec<(PathBuf, u64)>,
    done: &AtomicU64,
    go: fn(&Path) -> Result<(), RecycleFailure>,
) -> Result<Moved, RecycleError> {
    let mut moved = Moved::default();
    let mut first_failure = None;
    for (file, size) in files {
        // Each one on its own: a lot can happen while the others are moved.
        let result = match guard.check(&file) {
            Ok(real) => go(&real),
            Err(Refusal::Gone) => Err(RecycleFailure::Gone),
            Err(Refusal::Protected(shield)) => {
                moved.left += size;
                moved.left_files += 1;
                first_failure.get_or_insert(RecycleError::Protected(shield));
                continue;
            }
        };
        match result {
            Ok(()) => {
                moved.size += size;
                done.fetch_add(size, Relaxed);
            }
            // Its owner was faster.
            Err(RecycleFailure::Gone) => {}
            Err(failure) => {
                moved.left += size;
                moved.left_files += 1;
                if first_failure.is_none() {
                    first_failure = Some(explain(failure, &file));
                }
            }
        }
    }
    match first_failure {
        Some(e) if moved.size == 0 => Err(e),
        _ => Ok(moved),
    }
}

fn unreadable(e: io::Error) -> RecycleError {
    RecycleError::Other(format!("Không đọc được thư mục này: {e}"))
}

/// All files below `folder` with the bytes they take. Does not follow links.
fn files_in(folder: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let lister = Lister::for_path(folder);
    let mut files = Vec::new();
    let mut waiting = vec![std::fs::canonicalize(folder)?];
    while let Some(dir) = waiting.pop() {
        lister.list(&dir, |entry| {
            let path = dir.join(&entry.name);
            match entry.kind {
                EntryKind::Dir => waiting.push(path),
                EntryKind::File => files.push((path, entry.allocated)),
                EntryKind::Link | EntryKind::CloudOnlyDir => {}
            }
            ControlFlow::Continue(())
        })?;
    }
    Ok(files)
}

fn explain(failure: RecycleFailure, path: &Path) -> RecycleError {
    let names = |programs: Vec<Program>| {
        let closable = programs.into_iter().filter(|p| p.closable);
        closable.map(|p| p.name).collect()
    };
    match failure {
        RecycleFailure::TooLarge => RecycleError::TooLarge,
        RecycleFailure::NoRecycleBin => RecycleError::NoRecycleBin,
        RecycleFailure::Gone => RecycleError::Gone,
        RecycleFailure::InUse => RecycleError::InUse(names(platform::programs_using(path))),
        RecycleFailure::Denied => {
            // Windows says "denied" for a folder with an open file in it, too.
            let programs = platform::programs_using(path);
            if programs.is_empty() {
                RecycleError::Denied
            } else {
                RecycleError::InUse(names(programs))
            }
        }
        RecycleFailure::TooDeep => RecycleError::Other("Đường dẫn quá dài so với Thùng rác".into()),
        RecycleFailure::Other(reason) => {
            RecycleError::Other(format!("Windows không chuyển được: {reason}"))
        }
    }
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
