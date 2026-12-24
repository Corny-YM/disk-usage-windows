//! Taking the app's own things away again. The installer starts the app for
//! this, because only the app knows what it has made.

use std::fs;
use std::io;
use std::path::Path;

/// Everything the app ever writes into its data folder.
const FILES: [&str; 7] = [
    "settings.json",
    "settings.bad.json",
    "history.db",
    "history.db-wal",
    "history.db-shm",
    "scan.log",
    "scan.old.log",
];

/// Delete the history and the settings. Only files known by name: whatever else
/// somebody keeps in `data_dir` stays, and then so does the folder.
pub fn forget(data_dir: &Path) -> io::Result<()> {
    let mut result = Ok(());
    for entry in fs::read_dir(data_dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        let is_file = entry.file_type().is_ok_and(|kind| kind.is_file());
        if is_file && (FILES.contains(&name.as_str()) || is_leftover(&name)) {
            result = fs::remove_file(entry.path()).and(result);
        }
    }
    // Windows refuses while anything is left in it.
    let _ = fs::remove_dir(data_dir);
    result
}

/// Half-written files of a run that was cut short: `settings.json.123.tmp` and
/// `schedule.123.xml`.
fn is_leftover(name: &str) -> bool {
    let number = name
        .strip_prefix("settings.json.")
        .and_then(|rest| rest.strip_suffix(".tmp"))
        .or_else(|| name.strip_prefix("schedule.")?.strip_suffix(".xml"));
    number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{self, Settings};
    use crate::store::Store;

    #[test]
    fn everything_of_the_app_goes() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("DiskUsage");
        settings::save(&data, &Settings::default()).unwrap();
        // Open, so that the files beside the database are there too.
        let store = Store::open(&data).unwrap();
        let made: Vec<_> = fs::read_dir(&data).unwrap().flatten().collect();
        assert!(made.len() >= 2);
        drop(store);
        for name in ["scan.log", "schedule.12.xml", "settings.json.34.tmp"] {
            fs::write(data.join(name), "x").unwrap();
        }
        for file in &made {
            let name = file.file_name().into_string().unwrap();
            assert!(FILES.contains(&name.as_str()), "{name} is not in the list");
        }
        forget(&data).unwrap();
        assert!(!data.exists());
        assert!(forget(&data).is_err());
    }

    #[test]
    fn nothing_else_goes() {
        let tmp = tempfile::tempdir().unwrap();
        let mine = [
            "notes.txt",
            "schedule.xml",
            "schedule.a1.xml",
            "history.db.bak",
        ];
        for name in mine {
            fs::write(tmp.path().join(name), "x").unwrap();
        }
        // A folder that happens to carry one of our names.
        fs::create_dir(tmp.path().join("scan.log")).unwrap();
        fs::write(tmp.path().join("history.db"), "x").unwrap();
        forget(tmp.path()).unwrap();
        for name in mine {
            assert!(tmp.path().join(name).is_file(), "{name}");
        }
        assert!(tmp.path().join("scan.log").is_dir());
        assert!(!tmp.path().join("history.db").exists());
    }
}
