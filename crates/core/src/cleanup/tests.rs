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
        piecemeal: false,
    }
}

fn move_now(guard: &Protection, item: &Item) -> Result<Moved, RecycleError> {
    recycle(guard, item, SystemTime::now(), &AtomicU64::new(0))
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
    let mut results = Vec::new();
    for path in [folder, &secret, &gone, &last] {
        let mut item = item(path);
        item.is_dir = path == folder;
        results.push(move_now(&guard, &item));
    }
    let all = Moved {
        size: 1,
        ..Moved::default()
    };
    assert_eq!(results[0], Ok(all));
    assert!(matches!(results[1], Err(RecycleError::Protected(_))));
    assert_eq!(results[2], Err(RecycleError::Gone));
    assert_eq!(results[3], Ok(all));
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
        match move_now(&guard, &item(target)) {
            // This very program has it open: no use in naming it.
            Err(RecycleError::InUse(names)) => assert!(names.is_empty(), "{names:?}"),
            other => panic!("{other:?}"),
        }
        assert!(path.exists());
    }
    drop(open);
    assert_eq!(fs::read(&path).unwrap(), b"x");
    assert!(binned(&home).is_empty());
}

#[test]
fn a_cache_goes_file_by_file_around_the_open_ones() {
    let home = Home::new();
    let _tidy = Tidy(home.top.clone());
    let open = home.file(r"cache\open.bin");
    let folder = open.parent().unwrap();
    let others = ["one.bin", "two.bin", r"sâu\three.bin"];
    let others = others.map(|name| home.file(&format!(r"cache\{name}")));
    for path in others.iter().chain([&open]) {
        fs::write(path, vec![1; 64 * 1024]).unwrap();
    }
    let guard = home.guard();
    let hold = || {
        let mut options = OpenOptions::new();
        options.read(true).share_mode(0).open(&open).unwrap()
    };
    let held = hold();
    let mut wanted = item(folder);
    // As a whole it cannot go.
    assert!(matches!(
        move_now(&guard, &wanted),
        Err(RecycleError::InUse(_))
    ));
    assert!(others.iter().all(|path| path.exists()));

    wanted.piecemeal = true;
    let done = AtomicU64::new(0);
    let moved = recycle(&guard, &wanted, SystemTime::now(), &done).unwrap();
    assert_eq!((moved.size, moved.left), (3 * 64 * 1024, 64 * 1024));
    assert_eq!(moved.left_files, 1);
    assert_eq!(done.into_inner(), moved.size);
    assert!(open.exists() && folder.join("sâu").exists());
    assert!(!others.iter().any(|path| path.exists()));
    assert_eq!(binned(&home), ["one.bin", "three.bin", "two.bin"]);

    // Nothing but the open one is left: now it is a failure.
    assert!(matches!(
        move_now(&guard, &wanted),
        Err(RecycleError::InUse(_))
    ));
    drop(held);
    assert_eq!(move_now(&guard, &wanted).unwrap().left, 0);
    assert!(!open.exists() && folder.exists());
}

#[test]
fn a_cache_is_protected_like_anything_else() {
    let home = Home::new();
    let cookies = home.file(r"cache\EBWebView\Cookies");
    let mut wanted = item(cookies.ancestors().nth(2).unwrap());
    wanted.piecemeal = true;
    assert!(matches!(
        move_now(&home.guard(), &wanted),
        Err(RecycleError::Protected(_))
    ));
    assert!(cookies.exists());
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

fn erase_now(guard: &Protection, item: &Item) -> Result<Moved, RecycleError> {
    erase(guard, item, SystemTime::now(), &AtomicU64::new(0))
}

#[test]
fn erasing_leaves_nothing_behind() {
    let home = Home::new();
    let deep = home.file(r"đồ cũ\sâu\hơn\một.bin");
    let read_only = home.file(r"đồ cũ\chỉ đọc.bin");
    // Tiny files take no room of their own on NTFS.
    fs::write(&read_only, vec![1; 64 * 1024]).unwrap();
    let mut permissions = fs::metadata(&read_only).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&read_only, permissions).unwrap();
    let next_to_it = home.file("bên cạnh.bin");
    let folder = deep.ancestors().nth(3).unwrap();
    let guard = home.guard();
    let moved = erase_now(&guard, &item(folder)).unwrap();
    assert_eq!((moved.left, moved.left_files), (0, 0));
    assert!(moved.size > 0 && !folder.exists());
    // Not under another name either, and not in the bin.
    let names = fs::read_dir(&home.top).unwrap();
    let names: Vec<_> = names.map(|e| e.unwrap().file_name()).collect();
    assert!(!names.iter().any(|n| n.to_string_lossy().starts_with('.')));
    assert!(binned(&home).is_empty());

    assert!(erase_now(&guard, &item(&next_to_it)).is_ok());
    assert!(!next_to_it.exists());
}

#[test]
fn erasing_a_folder_in_use_takes_nothing() {
    let home = Home::new();
    let open = home.file(r"cache\sâu\open.bin");
    let other = home.file(r"cache\other.bin");
    fs::write(&other, vec![1; 64 * 1024]).unwrap();
    let folder = other.parent().unwrap();
    let guard = home.guard();
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&open)
        .unwrap();
    let result = erase_now(&guard, &item(folder));
    assert!(matches!(result, Err(RecycleError::InUse(_))), "{result:?}");
    assert!(open.exists() && other.exists());

    // File by file, the others go.
    let mut pieces = item(folder);
    pieces.piecemeal = true;
    assert_eq!(erase_now(&guard, &pieces).unwrap().left_files, 1);
    assert!(open.exists() && !other.exists());
    drop(held);
    assert!(erase_now(&guard, &item(folder)).is_ok());
    assert!(!folder.exists());
}

#[test]
fn erasing_respects_protection() {
    let home = Home::new();
    let secret = home.file(r"Users\minh\.ssh\id_ed25519");
    let cookies = home.file(r"app\EBWebView\Cookies");
    let fresh = home.file(r"Users\minh\AppData\Local\Temp\new.bin");
    let guard = home.guard();
    let app = cookies.ancestors().nth(2).unwrap();
    for path in [&secret, app, &home.folders.profile, &home.top] {
        let result = erase_now(&guard, &item(path));
        assert!(
            matches!(result, Err(RecycleError::Protected(_))),
            "{path:?}"
        );
    }
    let mut temp = item(&fresh);
    temp.temp = true;
    assert_eq!(erase_now(&guard, &temp), Err(RecycleError::Fresh));
    assert!(secret.exists() && cookies.exists() && fresh.exists());
}

#[test]
fn erasing_does_not_follow_links() {
    let home = Home::new();
    let precious = home.file(r"nơi khác\ảnh.jpg");
    let folder = home.file(r"rác\x.bin");
    let folder = folder.parent().unwrap();
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(folder.join("link"))
        .arg(precious.parent().unwrap())
        .output()
        .unwrap();
    assert!(made.status.success());
    assert!(erase_now(&home.guard(), &item(folder)).is_ok());
    assert!(!folder.exists() && precious.exists());
}
