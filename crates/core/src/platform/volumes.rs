//! Drives and how full they are.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, GetDiskFreeSpaceExW,
    GetDiskFreeSpaceW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    GetVolumeNameForVolumeMountPointW, GetVolumePathNameW, OPEN_EXISTING,
};
use windows::Win32::System::Diagnostics::Debug::{
    SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery,
    STORAGE_PROPERTY_QUERY, StorageDeviceSeekPenaltyProperty,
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

/// Whether a volume sits on a disk with a moving head. `None` when the drive
/// does not say, as many USB boxes do. `root` is a [`Volume::root`].
pub fn is_spinning(root: &Path) -> Option<bool> {
    let _quiet = NoDialogs::new();
    let root = wide(root.as_os_str());
    // Long enough for `\\?\Volume{guid}\`, says the documentation.
    let mut volume = [0u16; 50];
    // SAFETY: `root` is null-terminated; the buffer's length goes with it.
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut volume) }.ok()?;
    // With the final `\` it would be the root folder, not the device.
    let device = from_wide(&volume);
    let device = wide(device.trim_end_matches('\\').as_ref());
    // SAFETY: `device` is null-terminated and outlives the call. No access
    // rights are asked for: enough for questions, and open to every user.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(device.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    // SAFETY: CreateFileW succeeded, so the handle is valid and only ours.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    // Bytes, because Windows may write any value where Rust wants a `bool`.
    let mut answer = [0u8; size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>()];
    let mut filled = 0;
    // SAFETY: both buffers live through the call and their sizes go with them;
    // without an OVERLAPPED the call has ended when it returns.
    unsafe {
        DeviceIoControl(
            HANDLE(handle.as_raw_handle()),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const query).cast()),
            size_of_val(&query) as u32,
            Some(answer.as_mut_ptr().cast()),
            size_of_val(&answer) as u32,
            Some(&mut filled),
            None,
        )
    }
    .ok()?;
    let at = std::mem::offset_of!(DEVICE_SEEK_PENALTY_DESCRIPTOR, IncursSeekPenalty);
    (filled as usize > at).then(|| answer[at] != 0)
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

    /// What the answer is depends on the computer. That there is one does not,
    /// except inside some virtual machines.
    #[test]
    fn asking_about_the_disk_never_fails_loudly() {
        for volume in volumes() {
            println!(
                "{:?} spinning: {:?}",
                volume.root,
                is_spinning(&volume.root)
            );
        }
        assert_eq!(is_spinning(Path::new(r"C:\no such volume\")), None);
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
