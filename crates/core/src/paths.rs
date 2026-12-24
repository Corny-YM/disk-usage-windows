//! Where the app keeps its own files.

use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::{Context, Result};

/// Point this at a temporary folder in tests and experiments, so they never
/// touch the real history.
pub const DATA_DIR_VAR: &str = "DISKUSAGE_DATA_DIR";

/// `%LOCALAPPDATA%\DiskUsage`, or the folder named by [`DATA_DIR_VAR`].
pub fn data_dir() -> Result<PathBuf> {
    resolve(
        std::env::var_os(DATA_DIR_VAR),
        std::env::var_os("LOCALAPPDATA"),
    )
}

fn resolve(chosen: Option<OsString>, local_app_data: Option<OsString>) -> Result<PathBuf> {
    let set = |v: Option<OsString>| v.filter(|v| !v.is_empty()).map(PathBuf::from);
    if let Some(dir) = set(chosen) {
        return Ok(dir);
    }
    let base = set(local_app_data).context("LOCALAPPDATA is not set")?;
    Ok(base.join("DiskUsage"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chosen_folder_wins() {
        let dir = resolve(Some("chosen".into()), Some("local".into())).unwrap();
        assert_eq!(dir, PathBuf::from("chosen"));
    }

    #[test]
    fn falls_back_to_local_app_data() {
        let dir = resolve(Some("".into()), Some("local".into())).unwrap();
        assert_eq!(dir, PathBuf::from("local").join("DiskUsage"));
        assert!(resolve(None, None).is_err());
    }
}
