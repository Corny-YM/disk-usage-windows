//! Deleting for good, for what the Recycle Bin has no room for.
//!
//! The only place that removes files of the user. [`erase`] must stay the only
//! way in: it checks the path like [`super::recycle`] does. The app calls it
//! only after a confirmation of its own.

use std::io;

use super::*;

/// What a folder is called while it is being deleted.
const LEAVING: &str = ".disk-usage-dang-xoa";

/// Delete an item for good that does not fit the Recycle Bin.
///
/// A folder that somebody uses stays whole. If something in it still cannot be
/// deleted, the rest is gone and [`Moved::left`] tells how much is not.
///
/// `done` counts the bytes deleted so far. Slow: not for the UI thread.
pub fn erase(
    guard: &Protection,
    item: &Item,
    now: SystemTime,
    done: &AtomicU64,
) -> Result<Moved, RecycleError> {
    match check(guard, item, 0, now) {
        // It may fit by now, or Windows knows better. The user has agreed.
        Ok(_) | Err(RecycleError::TooLarge | RecycleError::BinFull) => {}
        Err(e) => return Err(e),
    }
    let path = look(guard, item, now)?;
    if !item.is_dir {
        remove_file(&path).map_err(|failure| explain(failure, &path))?;
        done.fetch_add(item.size, Relaxed);
        return Ok(Moved {
            size: item.size,
            ..Moved::default()
        });
    }
    if item.piecemeal {
        let files = files_in(&path).map_err(unreadable)?;
        return each_file(guard, files, done, remove_file);
    }
    // Windows does not rename a folder with an open file in it. So this finds
    // out before anything is lost, and no program meets a folder half gone.
    let leaving = path.with_file_name(format!("{LEAVING}-{}", std::process::id()));
    if leaving.symlink_metadata().is_ok() {
        return Err(RecycleError::Other(format!(
            "Còn thư mục {LEAVING} từ lần xoá trước, hãy xoá nó rồi thử lại"
        )));
    }
    std::fs::rename(&path, &leaving).map_err(|e| explain(failure(&e), &path))?;
    let moved = remove_folder(&leaving, done);
    if leaving.symlink_metadata().is_ok() {
        // Under its own name the user can find what is left. When its owner has
        // already made a new one, that must not be touched.
        if path.symlink_metadata().is_err() {
            let _ = std::fs::rename(&leaving, &path);
        }
    }
    match moved {
        Ok(moved) if moved.size == 0 && moved.left_files > 0 => Err(RecycleError::Denied),
        moved => moved,
    }
}

/// Everything in `folder`, then the folder. Links go, never what they point at.
fn remove_folder(folder: &Path, done: &AtomicU64) -> Result<Moved, RecycleError> {
    let lister = Lister::for_path(folder);
    let mut moved = Moved::default();
    // Parents before what is in them.
    let mut dirs = vec![std::fs::canonicalize(folder).map_err(unreadable)?];
    let mut next = 0;
    while let Some(dir) = dirs.get(next).cloned() {
        next += 1;
        let mut files = Vec::new();
        let mut links = Vec::new();
        let listed = lister.list(&dir, |entry| {
            let path = dir.join(&entry.name);
            match entry.kind {
                EntryKind::Dir => dirs.push(path),
                EntryKind::File => files.push((path, entry.allocated)),
                EntryKind::Link => links.push(path),
                // Stays, and with it the folders above.
                EntryKind::CloudOnlyDir => {}
            }
            ControlFlow::Continue(())
        });
        if listed.is_err() {
            moved.left_files += 1;
        }
        for (file, size) in files {
            match remove_file(&file) {
                Ok(()) => {
                    moved.size += size;
                    done.fetch_add(size, Relaxed);
                }
                Err(RecycleFailure::Gone) => {}
                Err(_) => {
                    moved.left += size;
                    moved.left_files += 1;
                }
            }
        }
        for link in links {
            // Takes a link to a folder, and no folder with something in it.
            if std::fs::remove_dir(&link).is_err() && remove_file(&link).is_err() {
                moved.left_files += 1;
            }
        }
    }
    for dir in dirs.iter().rev() {
        let _ = std::fs::remove_dir(dir);
    }
    if folder.symlink_metadata().is_ok() {
        moved.left_files = moved.left_files.max(1);
    }
    Ok(moved)
}

fn remove_file(path: &Path) -> Result<(), RecycleFailure> {
    std::fs::remove_file(path).map_err(|e| failure(&e))
}

fn failure(e: &io::Error) -> RecycleFailure {
    match e.kind() {
        io::ErrorKind::NotFound => RecycleFailure::Gone,
        io::ErrorKind::PermissionDenied => RecycleFailure::Denied,
        // A sharing or lock violation.
        _ if matches!(e.raw_os_error(), Some(32 | 33)) => RecycleFailure::InUse,
        _ => RecycleFailure::Other(e.to_string()),
    }
}
