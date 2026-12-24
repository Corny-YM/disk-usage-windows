//! Every call into Windows. The rest of the crate sees plain Rust types only,
//! so it can be tested with made-up data.

mod dir;
mod folders;
mod in_use;
mod lock;
mod recycle;
mod schtasks;
mod shell;
mod volumes;

use std::ffi::{OsStr, OsString};
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

pub use dir::{Entry, EntryKind, list_dir, list_dir_portable};
pub use folders::{KnownFolders, known_folders};
pub use in_use::{Program, programs_using};
pub use lock::{Running, ScanLock};
pub use recycle::{BinContents, RecycleBin, bin_contents, empty_recycle_bin, recycle_bin};
pub(crate) use recycle::{RecycleFailure, recycle};
pub use schtasks::{Scheduler, user_name};
pub use shell::{animations_enabled, open_folder, open_recycle_bin, reveal};
pub use volumes::{DriveKind, Volume, is_spinning, volume_of, volumes};

/// The one spelling of a folder used for scanning: absolute, junctions
/// resolved, case as on disk, with the `\\?\` prefix that lifts the 260
/// character limit.
pub fn canonical(path: &Path) -> io::Result<PathBuf> {
    // "D:" alone means the current folder of that drive; people mean its root.
    let mut path = path.to_path_buf();
    if path.as_os_str().len() == 2 && path.as_os_str().as_encoded_bytes()[1] == b':' {
        path.push(r"\");
    }
    match std::fs::canonicalize(&path) {
        Ok(path) => Ok(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(e),
        // Some RAM disks and network drivers cannot resolve final paths.
        Err(_) => Ok(verbatim(&std::path::absolute(&path)?)),
    }
}

/// Add the `\\?\` prefix to an absolute path.
fn verbatim(path: &Path) -> PathBuf {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    let slash = u16::from(b'\\');
    let mut out: Vec<u16> = Vec::with_capacity(wide.len() + 8);
    if wide.starts_with(&[slash, slash, u16::from(b'?'), slash]) {
        return path.to_path_buf();
    } else if let Some(share) = wide.strip_prefix(&[slash, slash]) {
        out.extend(r"\\?\UNC\".encode_utf16());
        out.extend(share);
    } else {
        out.extend(r"\\?\".encode_utf16());
        out.extend(&wide);
    }
    PathBuf::from(OsString::from_wide(&out))
}

/// The path as people know it: without `\\?\`.
pub fn plain(path: &Path) -> PathBuf {
    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    let unc: Vec<u16> = r"\\?\UNC\".encode_utf16().collect();
    let prefix: Vec<u16> = r"\\?\".encode_utf16().collect();
    if let Some(share) = wide.strip_prefix(unc.as_slice()) {
        let mut out: Vec<u16> = r"\\".encode_utf16().collect();
        out.extend(share);
        PathBuf::from(OsString::from_wide(&out))
    } else if let Some(rest) = wide.strip_prefix(prefix.as_slice()) {
        PathBuf::from(OsString::from_wide(rest))
    } else {
        path.to_path_buf()
    }
}

/// Null-terminated UTF-16 for Win32 calls.
fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// Text up to the terminating zero.
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// `windows` wraps Win32 codes in an HRESULT; std only recognises the bare code.
fn io_error(e: windows::core::Error) -> io::Error {
    const WIN32_FACILITY: u32 = 0x8007_0000;
    let code = e.code().0 as u32;
    if code & 0xffff_0000 == WIN32_FACILITY {
        io::Error::from_raw_os_error((code & 0xffff) as i32)
    } else {
        io::Error::other(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_round_trip() {
        for (short, long) in [
            (r"C:\Users\minh", r"\\?\C:\Users\minh"),
            (r"D:\", r"\\?\D:\"),
            (r"\\server\share\x", r"\\?\UNC\server\share\x"),
        ] {
            assert_eq!(verbatim(Path::new(short)), PathBuf::from(long));
            assert_eq!(verbatim(Path::new(long)), PathBuf::from(long));
            assert_eq!(plain(Path::new(long)), PathBuf::from(short));
            assert_eq!(plain(Path::new(short)), PathBuf::from(short));
        }
    }

    #[test]
    fn canonical_uses_the_case_on_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("Thư mục");
        std::fs::create_dir(&real).unwrap();
        let other = tmp.path().join("THƯ MỤC").join(".");
        assert_eq!(canonical(&other).unwrap(), canonical(&real).unwrap());
        assert!(canonical(&tmp.path().join("missing")).is_err());
    }

    #[test]
    fn win32_errors_keep_their_kind() {
        let e = windows::core::Error::from_hresult(windows::core::HRESULT(0x8007_0005_u32 as i32));
        assert_eq!(io_error(e).kind(), io::ErrorKind::PermissionDenied);
    }
}
