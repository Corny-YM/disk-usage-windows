use std::fs::{self, FileTimes, OpenOptions};
use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};

use tempfile::TempDir;

use super::*;
use crate::platform::KnownFolders;

/// A made-up computer in a temporary folder.
pub struct Home {
    _tmp: TempDir,
    /// Stands for a drive.
    pub top: PathBuf,
    pub folders: KnownFolders,
}

impl Home {
    pub fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let top = platform::plain(&fs::canonicalize(tmp.path()).unwrap());
        let profile = top.join(r"Users\minh");
        let personal = ["Desktop", "Documents", "Pictures", r"AppData\LocalLow"];
        let folders = KnownFolders {
            local: profile.join(r"AppData\Local"),
            roaming: profile.join(r"AppData\Roaming"),
            downloads: profile.join("Downloads"),
            personal: personal.map(|name| profile.join(name)).to_vec(),
            system: vec![top.join("Windows"), top.join("Program Files")],
            profiles: top.join("Users"),
            windows: top.join("Windows"),
            profile,
        };
        for path in [&folders.local, &folders.roaming, &folders.downloads] {
            fs::create_dir_all(path).unwrap();
        }
        for path in folders.personal.iter().chain(&folders.system) {
            fs::create_dir_all(path).unwrap();
        }
        Self {
            _tmp: tmp,
            top,
            folders,
        }
    }

    /// `path` counts from the made-up drive.
    pub fn file(&self, path: &str) -> PathBuf {
        let path = self.top.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "x").unwrap();
        path
    }

    pub fn guard(&self) -> Protection {
        Protection::new(&self.folders, &self.top.join("own-data"))
    }

    pub fn why(&self, path: &str) -> Option<Shield> {
        match self.guard().check(&self.top.join(path)) {
            Ok(_) => None,
            Err(Refusal::Protected(shield)) => Some(shield),
            Err(Refusal::Gone) => panic!("{path} is not there"),
        }
    }
}

/// Pretend that nobody touched `path` for `hours`.
pub fn age(path: &Path, hours: u64) {
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let at = SystemTime::now() - Duration::from_secs(hours * 60 * 60);
    let times = FileTimes::new().set_modified(at).set_created(at);
    let file = OpenOptions::new()
        .write(true)
        // The only way to open a folder.
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    file.set_times(times).unwrap();
}

/// Takes what a test moved out of the Recycle Bin again, and nothing else.
struct Tidy(PathBuf);

impl Drop for Tidy {
    fn drop(&mut self) {
        let mut items = trash::os_limited::list().unwrap_or_default();
        items.retain(|item| item.original_parent.starts_with(&self.0));
        let _ = trash::os_limited::purge_all(items);
    }
}

fn item(path: &Path) -> Item {
    Item {
        path: path.to_path_buf(),
        is_dir: path.is_dir(),
        size: 1,
        temp: false,
    }
}

fn binned(home: &Home) -> Vec<String> {
    let mut names: Vec<String> = trash::os_limited::list()
        .unwrap()
        .into_iter()
        .filter(|item| item.original_parent.starts_with(&home.top))
        .map(|item| item.name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn one_failure_does_not_stop_the_others() {
    let home = Home::new();
    let _tidy = Tidy(home.top.clone());
    let folder = home.file(r"đồ cũ\sâu\một.bin");
    let folder = folder.ancestors().nth(2).unwrap();
    let secret = home.file(r"Users\minh\.ssh\id_ed25519");
    let gone = home.top.join("gone.bin");
    let last = home.file("last.bin");
    let guard = home.guard();
    let now = SystemTime::now();
    let mut results = Vec::new();
    for path in [folder, &secret, &gone, &last] {
        let mut item = item(path);
        item.is_dir = path == folder;
        results.push(recycle(&guard, &item, now));
    }
    assert_eq!(results[0], Ok(()));
    assert!(matches!(results[1], Err(RecycleError::Protected(_))));
    assert_eq!(results[2], Err(RecycleError::Gone));
    assert_eq!(results[3], Ok(()));
    assert!(!folder.exists() && secret.exists() && !last.exists());
    // Really in the bin, not deleted.
    assert_eq!(binned(&home), ["last.bin", "đồ cũ"]);
}

#[test]
fn an_open_file_stays() {
    let home = Home::new();
    let _tidy = Tidy(home.top.clone());
    let path = home.file(r"used\open.db");
    let guard = home.guard();
    let open = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    for target in [path.as_path(), path.parent().unwrap()] {
        match recycle(&guard, &item(target), SystemTime::now()) {
            Err(RecycleError::InUse(names)) => assert_eq!(names.len(), 1, "{names:?}"),
            other => panic!("{other:?}"),
        }
        assert!(path.exists());
    }
    drop(open);
    assert_eq!(fs::read(&path).unwrap(), b"x");
    assert!(binned(&home).is_empty());
}

#[test]
fn a_file_that_became_a_folder_is_something_else() {
    let home = Home::new();
    let path = home.file(r"a\b.bin");
    let mut wanted = item(&path);
    wanted.is_dir = true;
    let now = SystemTime::now();
    assert_eq!(
        check(&home.guard(), &wanted, 0, now),
        Err(RecycleError::Gone)
    );
    wanted = item(&path);
    wanted.size = u64::MAX;
    let answer = check(&home.guard(), &wanted, 0, now);
    // Only when Windows tells the size of the bin.
    let bin = platform::recycle_bin(&platform::volume_of(&path).unwrap().root);
    if bin.capacity.is_some() && !bin.turned_off {
        assert_eq!(answer, Err(RecycleError::TooLarge));
    }
}

#[test]
fn a_full_bin_would_lose_what_is_in_it() {
    let bin = |used| RecycleBin {
        turned_off: false,
        capacity: Some(100),
        used,
    };
    assert_eq!(fits(&bin(Some(30)), 70, 0), Ok(()));
    assert_eq!(fits(&bin(Some(30)), 71, 0), Err(RecycleError::BinFull));
    assert_eq!(fits(&bin(Some(30)), 50, 21), Err(RecycleError::BinFull));
    assert_eq!(fits(&bin(None), 101, 0), Err(RecycleError::TooLarge));
    let off = RecycleBin {
        turned_off: true,
        ..RecycleBin::default()
    };
    assert_eq!(fits(&off, 1, 0), Err(RecycleError::NoRecycleBin));
    assert_eq!(fits(&RecycleBin::default(), u64::MAX, 9), Ok(()));
}

#[test]
fn temp_things_must_be_a_day_old_down_to_the_last_file() {
    let home = Home::new();
    let file = home.file(r"Users\minh\AppData\Local\Temp\setup\x\1.bin");
    let folder = file.ancestors().nth(2).unwrap();
    let mut wanted = item(folder);
    wanted.temp = true;
    let now = SystemTime::now();
    let guard = home.guard();
    let all = [file.as_path(), file.parent().unwrap(), folder];
    let aged = |hours| all.iter().for_each(|path| age(path, hours));
    aged(30);
    assert!(check(&guard, &wanted, 0, now).is_ok());
    age(&file, 1);
    age(file.parent().unwrap(), 30);
    age(folder, 30);
    assert_eq!(check(&guard, &wanted, 0, now), Err(RecycleError::Fresh));
    // A clock that was set back.
    aged(30);
    let before = now - Duration::from_secs(100 * 60 * 60);
    assert_eq!(check(&guard, &wanted, 0, before), Err(RecycleError::Fresh));
}
