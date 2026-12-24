//! Listing a folder without opening the files in it.

use std::cell::Cell;
use std::ffi::OsString;
use std::io;
use std::mem::offset_of;
use std::ops::ControlFlow;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, FILETIME, GetLastError, HANDLE, NO_ERROR,
    SetLastError,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_ID_BOTH_DIR_INFO, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES, FileIdBothDirectoryInfo,
    FileIdBothDirectoryRestartInfo, GetCompressedFileSizeW, GetFileInformationByHandleEx,
    INVALID_FILE_SIZE, OPEN_EXISTING, SetFileTime,
};
use windows::core::PCWSTR;

use super::{io_error, wide};

/// The reparse tag bit saying "this name stands for something elsewhere":
/// symbolic links, junctions and mounted volumes. OneDrive tags lack it.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Clusters are whole sectors, so anything else is not made of clusters.
const SECTOR: u64 = 512;

const BUFFER_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    /// Junction, symbolic link or mounted volume. Never followed.
    Link,
    /// A cloud folder with nothing on this computer yet. Entering downloads it.
    CloudOnlyDir,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: OsString,
    pub kind: EntryKind,
    /// Bytes taken on disk. Zero for anything but a file.
    pub allocated: u64,
    /// The same for every hard link of a file. Zero when unknown.
    pub file_id: u64,
    /// When it was last written or put here, whichever is later: unpacked and
    /// copied files keep an old write time. `None` when unknown.
    pub touched: Option<SystemTime>,
}

thread_local! {
    // `u64` because the records must sit on 8-byte boundaries.
    static BUFFER: Cell<Vec<u64>> = const { Cell::new(Vec::new()) };
}

/// Call `each` for everything directly inside `path`, until it breaks.
/// `path` needs the `\\?\` prefix. For NTFS and ReFS.
///
/// Windows may note in every folder when it was last listed, which means a
/// write for each one. With `keep_times` it is asked not to.
pub fn list_dir(
    path: &Path,
    keep_times: bool,
    mut each: impl FnMut(Entry) -> ControlFlow<()>,
) -> io::Result<()> {
    let dir = match keep_times.then(|| open_dir_keeping_times(path)) {
        Some(Ok(dir)) => dir,
        // Not ours to change, or the drive is write-protected. Reading may
        // still be fine.
        _ => open_dir(path, FILE_LIST_DIRECTORY.0)?,
    };
    let mut buffer = BUFFER.take();
    buffer.resize(BUFFER_BYTES / 8, 0);
    let result = read_all(&dir, path, &mut buffer, &mut each);
    BUFFER.set(buffer);
    result
}

fn open_dir_keeping_times(path: &Path) -> io::Result<OwnedHandle> {
    let dir = open_dir(path, FILE_LIST_DIRECTORY.0 | FILE_WRITE_ATTRIBUTES.0)?;
    // Documented to mean: do not record what is done through this handle.
    let never = FILETIME {
        dwLowDateTime: u32::MAX,
        dwHighDateTime: u32::MAX,
    };
    // SAFETY: the handle is open with the right this needs, and `never` lives
    // through the call.
    unsafe { SetFileTime(HANDLE(dir.as_raw_handle()), None, Some(&never), None) }
        .map_err(io_error)?;
    Ok(dir)
}

fn open_dir(path: &Path, access: u32) -> io::Result<OwnedHandle> {
    let name = wide(path.as_os_str());
    // SAFETY: `name` is null-terminated and outlives the call.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(name.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
    }
    .map_err(io_error)?;
    // SAFETY: CreateFileW succeeded, so the handle is valid and only ours.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

fn read_all(
    dir: &OwnedHandle,
    path: &Path,
    buffer: &mut [u64],
    each: &mut impl FnMut(Entry) -> ControlFlow<()>,
) -> io::Result<()> {
    let mut class = FileIdBothDirectoryRestartInfo;
    loop {
        // SAFETY: the handle is open and the buffer is writable for the size given.
        let filled = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(dir.as_raw_handle()),
                class,
                buffer.as_mut_ptr().cast(),
                size_of_val(buffer) as u32,
            )
        };
        if let Err(e) = filled {
            let done = e.code() == ERROR_NO_MORE_FILES.to_hresult()
                // The root of an empty volume has no `.` entry to return.
                || (class == FileIdBothDirectoryRestartInfo
                    && e.code() == ERROR_FILE_NOT_FOUND.to_hresult());
            return if done { Ok(()) } else { Err(io_error(e)) };
        }
        class = FileIdBothDirectoryInfo;

        let mut offset = 0;
        loop {
            let (record, next) = Record::read(buffer, offset)?;
            if !record.is_dot()
                && let ControlFlow::Break(()) = each(record.into_entry(path))
            {
                return Ok(());
            }
            match next {
                0 => break,
                next => offset += next,
            }
        }
    }
}

struct Record {
    name: Vec<u16>,
    attributes: u32,
    /// Holds the reparse tag when the entry is a reparse point.
    ea_size: u32,
    allocated: u64,
    file_id: u64,
    touched: i64,
}

impl Record {
    /// The record at `offset` bytes, and the distance to the next (0 = last).
    fn read(buffer: &[u64], offset: usize) -> io::Result<(Self, usize)> {
        const NAME: usize = offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "malformed directory record");
        let len = size_of_val(buffer);
        if !offset.is_multiple_of(8) || offset + NAME > len {
            return Err(bad());
        }
        // SAFETY: `offset` is inside the buffer.
        let base = unsafe { buffer.as_ptr().cast::<u8>().add(offset) };
        let info = base.cast::<FILE_ID_BOTH_DIR_INFO>();
        // SAFETY: the buffer is 8-byte aligned, so is `offset`, and every field
        // before `FileName` was checked to be inside it. Fields are read one by
        // one because the struct's padding may reach past the end.
        let (next, attributes, name_bytes, ea_size, allocated, file_id, touched) = unsafe {
            (
                (*info).NextEntryOffset as usize,
                (*info).FileAttributes,
                (*info).FileNameLength as usize,
                (*info).EaSize,
                (*info).AllocationSize,
                (*info).FileId,
                (*info).LastWriteTime.max((*info).CreationTime),
            )
        };
        if offset + NAME + name_bytes > len {
            return Err(bad());
        }
        // SAFETY: the name was just checked to be inside the buffer, and UTF-16
        // units are aligned because `NAME` and `offset` are even.
        let name = unsafe {
            std::slice::from_raw_parts(base.add(NAME).cast::<u16>(), name_bytes / 2).to_vec()
        };
        let record = Self {
            name,
            attributes,
            ea_size,
            allocated: allocated.max(0) as u64,
            file_id: file_id as u64,
            touched,
        };
        Ok((record, next))
    }

    fn is_dot(&self) -> bool {
        const DOT: u16 = b'.' as u16;
        matches!(self.name.as_slice(), [DOT] | [DOT, DOT])
    }

    fn into_entry(self, dir: &Path) -> Entry {
        let has = |flag: u32| self.attributes & flag != 0;
        let link = has(FILE_ATTRIBUTE_REPARSE_POINT.0) && self.ea_size & NAME_SURROGATE != 0;
        let kind = match has(FILE_ATTRIBUTE_DIRECTORY.0) {
            _ if link => EntryKind::Link,
            true if has(FILE_ATTRIBUTE_RECALL_ON_OPEN.0) => EntryKind::CloudOnlyDir,
            true => EntryKind::Dir,
            false => EntryKind::File,
        };
        let name = OsString::from_wide(&self.name);
        let mut allocated = 0;
        if kind == EntryKind::File {
            allocated = self.allocated;
            let in_cloud = has(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0
                | FILE_ATTRIBUTE_RECALL_ON_OPEN.0
                | FILE_ATTRIBUTE_OFFLINE.0);
            // For these the listing gives the size as if they were ordinary.
            if has(FILE_ATTRIBUTE_COMPRESSED.0 | FILE_ATTRIBUTE_SPARSE_FILE.0) && !in_cloud {
                allocated = compressed_size(&dir.join(&name)).unwrap_or(allocated);
            }
            // Tiny files live inside the file table and own no cluster. NTFS
            // gives their length here; Explorer says 0 on disk, and so do we.
            if !allocated.is_multiple_of(SECTOR) {
                allocated = 0;
            }
        }
        Entry {
            name,
            kind,
            allocated,
            file_id: self.file_id,
            touched: from_filetime(self.touched),
        }
    }
}

/// Windows counts tenths of a microsecond since 1601.
fn from_filetime(ticks: i64) -> Option<SystemTime> {
    const TO_1970: i64 = 116_444_736_000_000_000;
    let ticks = u64::try_from(ticks.checked_sub(TO_1970)?).ok()?;
    UNIX_EPOCH.checked_add(Duration::from_nanos(ticks.checked_mul(100)?))
}

fn compressed_size(path: &Path) -> Option<u64> {
    let name = wide(path.as_os_str());
    let mut high = 0u32;
    // SAFETY: `name` is null-terminated and `high` is writable. The last error
    // is cleared first because a size may legitimately equal INVALID_FILE_SIZE.
    let (low, error) = unsafe {
        SetLastError(NO_ERROR);
        let low = GetCompressedFileSizeW(PCWSTR(name.as_ptr()), Some(&mut high));
        (low, GetLastError())
    };
    if low == INVALID_FILE_SIZE && error != NO_ERROR {
        return None;
    }
    Some(u64::from(high) << 32 | u64::from(low))
}

/// The same through the standard library, for exFAT, FAT32 and network shares:
/// sizes rounded up to whole clusters, no hard link ids.
pub fn list_dir_portable(
    path: &Path,
    cluster: u64,
    mut each: impl FnMut(Entry) -> ControlFlow<()>,
) -> io::Result<()> {
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        // On Windows both come from the listing itself, not from the file.
        let (Ok(kind), Ok(meta)) = (entry.file_type(), entry.metadata()) else {
            continue;
        };
        let (kind, allocated) = if kind.is_symlink() {
            (EntryKind::Link, 0)
        } else if kind.is_dir() {
            (EntryKind::Dir, 0)
        } else {
            (EntryKind::File, meta.len().next_multiple_of(cluster.max(1)))
        };
        let entry = Entry {
            name: entry.file_name(),
            kind,
            allocated,
            file_id: 0,
            touched: meta.modified().ok().max(meta.created().ok()),
        };
        if each(entry).is_break() {
            break;
        }
    }
    Ok(())
}
