//! Folders people can move, so their location must come from Windows.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Downloads, FOLDERID_LocalAppData, FOLDERID_Profile, FOLDERID_RoamingAppData,
    KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath,
};
use windows::core::GUID;

use super::io_error;

#[derive(Clone, Debug)]
pub struct KnownFolders {
    pub profile: PathBuf,
    pub local: PathBuf,
    pub roaming: PathBuf,
    pub downloads: PathBuf,
}

pub fn known_folders() -> io::Result<KnownFolders> {
    Ok(KnownFolders {
        profile: known_folder(&FOLDERID_Profile)?,
        local: known_folder(&FOLDERID_LocalAppData)?,
        roaming: known_folder(&FOLDERID_RoamingAppData)?,
        downloads: known_folder(&FOLDERID_Downloads)?,
    })
}

fn known_folder(id: &GUID) -> io::Result<PathBuf> {
    // SAFETY: `id` is a valid GUID; no token means the current user.
    let text = unsafe { SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None) }.map_err(io_error)?;
    // SAFETY: on success Windows returns a null-terminated string.
    let path = PathBuf::from(OsString::from_wide(unsafe { text.as_wide() }));
    // SAFETY: the string is ours to free, once, and was copied above.
    unsafe { CoTaskMemFree(Some(text.as_ptr().cast())) };
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_profile() {
        let folders = known_folders().unwrap();
        assert!(folders.profile.is_dir());
        assert!(folders.local.is_absolute());
        assert!(folders.roaming.is_absolute());
        assert!(folders.downloads.is_absolute());
    }
}
