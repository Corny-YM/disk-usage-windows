//! Drives and how full they are.

use std::io;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDiskFreeSpaceW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    GetVolumePathNameW,
};
use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
};
use windows::Win32::System::WindowsProgramming::{
    DRIVE_CDROM, DRIVE_FIXED, DRIVE_RAMDISK, DRIVE_REMOTE, DRIVE_REMOVABLE,
};
use windows::core::PCWSTR;

use super::{from_wide, io_error, plain, wide};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DriveKind {
    Fixed,
    Removable,
    Network,
    Optical,
    RamDisk,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Volume {
    /// `C:\`, or the folder the volume is mounted at.
    pub root: PathBuf,
    pub label: String,
    /// "NTFS", "exFAT"…
    pub file_system: String,
    pub kind: DriveKind,
    pub total: u64,
    pub free: u64,
    /// Bytes per allocation unit.
    pub cluster: u64,
}

impl Volume {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}

/// Every drive letter that can be read now. Network drives come without
/// numbers: asking a server that is away can block for half a minute.
pub fn volumes() -> Vec<Volume> {
    // SAFETY: no arguments, no preconditions.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .filter_map(|bit| {
            let root = PathBuf::from(format!(r"{}:\", char::from(b'A' + bit)));
            let kind = drive_kind(&root);
            if kind == DriveKind::Network {
                return Some(Volume {
                    root,
                    label: String::new(),
                    file_system: String::new(),
                    kind,
                    total: 0,
                    free: 0,
                    cluster: 0,
                });
            }
            // An empty card reader or DVD drive is not an error worth showing.
            read_volume(root, kind).ok()
        })
        .collect()
}

/// The volume holding `path`, which need not exist.
pub fn volume_of(path: &Path) -> io::Result<Volume> {
    let name = wide(path.as_os_str());
    // The answer is never longer than the question, save for a trailing `\`.
    let mut buffer = vec![0u16; name.len().max(260) + 1];
    // SAFETY: `name` is null-terminated; the buffer's length goes with it.
    unsafe { GetVolumePathNameW(PCWSTR(name.as_ptr()), &mut buffer) }.map_err(io_error)?;
    let root = plain(Path::new(&from_wide(&buffer)));
    let kind = drive_kind(&root);
    read_volume(root, kind)
}

fn drive_kind(root: &Path) -> DriveKind {
    let name = wide(root.as_os_str());
    // SAFETY: `name` is null-terminated and outlives the call.
    match unsafe { GetDriveTypeW(PCWSTR(name.as_ptr())) } {
        DRIVE_FIXED => DriveKind::Fixed,
        DRIVE_REMOVABLE => DriveKind::Removable,
        DRIVE_REMOTE => DriveKind::Network,
        DRIVE_CDROM => DriveKind::Optical,
        DRIVE_RAMDISK => DriveKind::RamDisk,
        _ => DriveKind::Unknown,
    }
}

fn read_volume(root: PathBuf, kind: DriveKind) -> io::Result<Volume> {
    let _quiet = NoDialogs::new();
    let name = wide(root.as_os_str());
    let name = PCWSTR(name.as_ptr());
    let (mut label, mut file_system) = ([0u16; 261], [0u16; 261]);
    let (mut total, mut free) = (0u64, 0u64);
    let (mut sectors, mut sector_bytes) = (0u32, 0u32);
    // SAFETY: `name` points into a null-terminated buffer that lives to the end
    // of this function, and every output is a local that outlives its call.
    unsafe {
        GetVolumeInformationW(
            name,
            Some(&mut label),
            None,
            None,
            None,
            Some(&mut file_system),
        )
        .map_err(io_error)?;
        GetDiskFreeSpaceExW(name, None, Some(&mut total), Some(&mut free)).map_err(io_error)?;
        GetDiskFreeSpaceW(
            name,
            Some(&mut sectors),
            Some(&mut sector_bytes),
            None,
            None,
        )
        .map_err(io_error)?;
    }
    Ok(Volume {
        root,
        label: from_wide(&label),
        file_system: from_wide(&file_system),
        kind,
        total,
        free,
        cluster: u64::from(sectors) * u64::from(sector_bytes),
    })
}

/// Stops Windows from asking to "insert a disk" while this value lives.
struct NoDialogs(THREAD_ERROR_MODE);

impl NoDialogs {
    fn new() -> Self {
        let mut old = THREAD_ERROR_MODE::default();
        // SAFETY: `old` is writable. Failing only means a dialog may appear.
        let _ = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut old)) };
        Self(old)
    }
}

impl Drop for NoDialogs {
    fn drop(&mut self) {
        // SAFETY: gives back the mode this thread had before.
        let _ = unsafe { SetThreadErrorMode(self.0, None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_drive_is_listed() {
        let system = std::env::var("SystemDrive").unwrap() + r"\";
        let all = volumes();
        let c = all.iter().find(|v| v.root == Path::new(&system)).unwrap();
        assert_eq!(c.kind, DriveKind::Fixed);
        assert!(c.total > c.free && c.free > 0);
        assert!(c.cluster >= 512);
    }

    #[test]
    fn a_folder_knows_its_volume() {
        let tmp = tempfile::tempdir().unwrap();
        let path = super::super::canonical(tmp.path()).unwrap();
        let volume = volume_of(&path.join("missing")).unwrap();
        assert!(plain(&path).starts_with(&volume.root));
        assert!(!volume.file_system.is_empty());
    }
}
