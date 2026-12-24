//! The Recycle Bin. The only way this app parts with anything of the user's.

use std::ffi::c_void;
use std::io;
use std::path::Path;

use windows::Win32::Foundation::{
    ERROR_ACCESS_DENIED, ERROR_FILE_NOT_FOUND, ERROR_LOCK_VIOLATION, ERROR_PATH_NOT_FOUND,
    ERROR_SHARING_VIOLATION, ERROR_SUCCESS,
};
use windows::Win32::Storage::FileSystem::GetVolumeNameForVolumeMountPointW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Shell::{
    COPYENGINE_E_ACCESS_DENIED_SRC, COPYENGINE_E_PATH_NOT_FOUND_SRC,
    COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
    COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
    COPYENGINE_E_SHARING_VIOLATION_DEST, COPYENGINE_E_SHARING_VIOLATION_SRC, SHERB_NOCONFIRMATION,
    SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW, SHQUERYRBINFO, SHQueryRecycleBinW,
};
use windows::core::{HRESULT, PCWSTR};

use super::{from_wide, wide};

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RecycleFailure {
    TooLarge,
    TooDeep,
    NoRecycleBin,
    /// Something has it open.
    InUse,
    /// Windows says this for open files too.
    Denied,
    Gone,
    Other(String),
}

/// Move one file or folder to the Recycle Bin, or leave it where it is.
///
/// Only [`crate::cleanup::recycle`] may call this: it has checked the path.
/// Uses COM, so not for the UI thread.
pub(crate) fn recycle(path: &Path) -> Result<(), RecycleFailure> {
    match trash::delete(path) {
        // Some shell results mean "skipped" without being errors.
        Ok(()) => match std::fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            _ => Err(RecycleFailure::Other(
                "Windows báo đã chuyển nhưng mục này vẫn còn".into(),
            )),
        },
        Err(trash::Error::Os { code, description }) => Err(classify(HRESULT(code), description)),
        Err(e) => Err(RecycleFailure::Other(e.to_string())),
    }
}

fn classify(code: HRESULT, description: String) -> RecycleFailure {
    let win32 = |errors: &[windows::Win32::Foundation::WIN32_ERROR]| {
        errors.iter().any(|e| e.to_hresult() == code)
    };
    match code {
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => RecycleFailure::TooLarge,
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG => RecycleFailure::TooDeep,
        COPYENGINE_E_RECYCLE_FORCE_NUKE | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => {
            RecycleFailure::NoRecycleBin
        }
        // The second one comes for a folder with an open file somewhere in it.
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => {
            RecycleFailure::InUse
        }
        COPYENGINE_E_ACCESS_DENIED_SRC => RecycleFailure::Denied,
        COPYENGINE_E_PATH_NOT_FOUND_SRC => RecycleFailure::Gone,
        _ if win32(&[ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION]) => RecycleFailure::InUse,
        _ if win32(&[ERROR_ACCESS_DENIED]) => RecycleFailure::Denied,
        _ if win32(&[ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]) => RecycleFailure::Gone,
        _ => RecycleFailure::Other(description),
    }
}

/// What the user set for the Recycle Bin of one drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecycleBin {
    /// "Don't move files to the Recycle Bin."
    pub turned_off: bool,
    /// Bytes it may hold, when known.
    pub capacity: Option<u64>,
    /// Bytes in it now.
    pub used: Option<u64>,
}

/// Read from where Explorer keeps it. Undocumented, so good for a warning ahead
/// of time only; [`recycle`] finds out for real.
pub fn recycle_bin(volume_root: &Path) -> RecycleBin {
    let used = used(volume_root);
    let Some(id) = volume_id(volume_root) else {
        return RecycleBin {
            used,
            ..RecycleBin::default()
        };
    };
    let key = format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket\Volume\{id}");
    RecycleBin {
        turned_off: user_dword(&key, "NukeOnDelete") == Some(1),
        capacity: user_dword(&key, "MaxCapacity").map(|mib| u64::from(mib) << 20),
        used,
    }
}

fn used(volume_root: &Path) -> Option<u64> {
    let root = wide(volume_root.as_os_str());
    // SAFETY: `root` is null-terminated and outlives the call.
    unsafe { query(PCWSTR(root.as_ptr())) }.map(|contents| contents.size)
}

/// What lies in the bins of all drives together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BinContents {
    /// Deleted things; a folder with everything in it is one.
    pub items: u64,
    pub size: u64,
}

/// `None` when Windows would not say. May take a while.
pub fn bin_contents() -> Option<BinContents> {
    // SAFETY: null is documented to mean every drive.
    unsafe { query(PCWSTR::null()) }
}

/// Delete everything in the user's Recycle Bins, on all drives, for good.
///
/// The only thing in this app that cannot be undone. Only for the button that
/// says so, after the user has confirmed. Windows itself does the deleting; no
/// path is involved. Slow, and uses COM: not for the UI thread.
pub fn empty_recycle_bin() -> io::Result<()> {
    let _com = super::shell::Com::new()?;
    // The app has asked and shows what comes of it.
    let flags = SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND;
    // SAFETY: null is documented to mean every drive, and no window.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags) }.map_err(super::io_error)
}

/// # Safety
///
/// `root` is null or null-terminated.
unsafe fn query(root: PCWSTR) -> Option<BinContents> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the caller vouches for `root`; `info` tells its own size.
    unsafe { SHQueryRecycleBinW(root, &mut info) }.ok()?;
    // The structure is packed, so copy the fields out.
    let (items, size) = (info.i64NumItems, info.i64Size);
    Some(BinContents {
        items: u64::try_from(items).ok()?,
        size: u64::try_from(size).ok()?,
    })
}

/// `{8a3f…}` out of `\\?\Volume{8a3f…}\`.
fn volume_id(root: &Path) -> Option<String> {
    let root = wide(root.as_os_str());
    let mut buffer = [0u16; 64];
    // SAFETY: `root` is null-terminated; the buffer's length goes with it.
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut buffer) }.ok()?;
    let name = from_wide(&buffer);
    let (start, end) = (name.find('{')?, name.find('}')?);
    Some(name[start..=end].to_owned())
}

fn user_dword(key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key.as_ref()), wide(value.as_ref()));
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: both names are null-terminated; `data` has room for the `size`
    // bytes given, and only a DWORD is accepted.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast::<c_void>()),
            Some(&mut size),
        )
    };
    (result == ERROR_SUCCESS).then_some(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_are_told_apart() {
        let of = |code| classify(code, String::new());
        assert_eq!(
            of(COPYENGINE_E_RECYCLE_SIZE_TOO_BIG),
            RecycleFailure::TooLarge
        );
        assert_eq!(
            of(COPYENGINE_E_RECYCLE_FORCE_NUKE),
            RecycleFailure::NoRecycleBin
        );
        assert_eq!(
            of(ERROR_SHARING_VIOLATION.to_hresult()),
            RecycleFailure::InUse
        );
        assert_eq!(of(ERROR_ACCESS_DENIED.to_hresult()), RecycleFailure::Denied);
        assert!(matches!(of(HRESULT(-1)), RecycleFailure::Other(_)));
    }

    #[test]
    fn drives_have_an_id() {
        let system = std::env::var("SystemDrive").unwrap() + r"\";
        assert_eq!(volume_id(Path::new(&system)).unwrap().len(), 38);
        assert_eq!(volume_id(Path::new(r"C:\Windows\")), None);
        let used = recycle_bin(Path::new(&system)).used;
        assert!(used.is_some());
        // All drives together. Other tests come and go, so no exact numbers.
        assert!(bin_contents().is_some());
    }
}
