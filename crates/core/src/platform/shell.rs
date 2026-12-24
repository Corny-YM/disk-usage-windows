//! Handing things over to Explorer, and what Windows says about appearance.

use std::ffi::c_void;
use std::io;
use std::path::Path;

use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{BOOL, PCWSTR, w};

use super::{io_error, plain, wide};

/// Open `folder` in Explorer with `items`, all directly inside it, selected.
/// Blocks while Explorer starts, so not for the UI thread.
pub fn reveal(folder: &Path, items: &[impl AsRef<Path>]) -> io::Result<()> {
    let _com = Com::new()?;
    let folder = ItemId::new(folder)?;
    let items = items
        .iter()
        .map(|item| ItemId::new(item.as_ref()))
        .collect::<io::Result<Vec<_>>>()?;
    let ids: Vec<*const ITEMIDLIST> = items.iter().map(|item| item.0.cast_const()).collect();
    // SAFETY: every id list was made by the Shell and is freed only after this.
    unsafe { SHOpenFolderAndSelectItems(folder.0, Some(&ids), 0) }.map_err(io_error)
}

/// Open `folder` itself in Explorer. Not for the UI thread either.
pub fn open_folder(folder: &Path) -> io::Result<()> {
    // Windows would run a program given in its place.
    if !folder.is_dir() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let _com = Com::new()?;
    let name = wide(plain(folder).as_os_str());
    // SAFETY: both strings are null-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            None,
            // Only folders know this verb.
            w!("explore"),
            PCWSTR(name.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Documented: anything over 32 is success.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Show the Recycle Bin in Explorer. Not for the UI thread either.
pub fn open_recycle_bin() -> io::Result<()> {
    let _com = Com::new()?;
    // SAFETY: only constant, null-terminated strings are passed.
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("shell:RecycleBinFolder"),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    // Documented: anything over 32 is success.
    if result.0 as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// The Shell's own form of a path.
struct ItemId(*mut ITEMIDLIST);

impl ItemId {
    fn new(path: &Path) -> io::Result<Self> {
        // The Shell does not take the `\\?\` form.
        let name = wide(plain(path).as_os_str());
        // SAFETY: `name` is null-terminated and outlives the call.
        let id = unsafe { ILCreateFromPathW(PCWSTR(name.as_ptr())) };
        if id.is_null() {
            return Err(io::ErrorKind::NotFound.into());
        }
        Ok(Self(id))
    }
}

impl Drop for ItemId {
    fn drop(&mut self) {
        // SAFETY: made by ILCreateFromPathW and freed once.
        unsafe { ILFree(Some(self.0)) };
    }
}

/// COM on this thread, for as long as the value lives.
pub(super) struct Com;

impl Com {
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: no pointers are passed. Undone in `drop`, on this thread,
        // because the value is only ever a local variable.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(io_error)?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: matches the successful CoInitializeEx in `new`.
        unsafe { CoUninitialize() };
    }
}

/// Whether the user lets windows animate their contents.
pub fn animations_enabled() -> bool {
    let mut on = BOOL(1);
    // SAFETY: this action writes one BOOL, which `on` is.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_err() || on.as_bool()
}
