use std::fs::{self, File};
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;
use crate::tree::NodeKind;

const MIB: usize = 1024 * 1024;

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![7u8; bytes]).unwrap();
}

fn run(program: &str, args: &[&str], paths: &[&Path]) {
    let output = Command::new(program)
        .args(args)
        .args(paths)
        .output()
        .unwrap();
    assert!(output.status.success(), "{program} {args:?}: {output:?}");
}

fn scan_ok(root: &Path) -> Scan {
    scan(root, &Progress::default()).unwrap()
}

fn child<'a>(node: &'a Node, name: &str) -> &'a Node {
    node.children
        .iter()
        .find(|c| c.name == name)
        .unwrap_or_else(|| panic!("no {name} in {}", node.name))
}

/// The parent's size is its children's, all the way down.
fn assert_sums(node: &Node) {
    if node.kind == NodeKind::Dir {
        assert_eq!(node.size, node.children.iter().map(|c| c.size).sum::<u64>());
        assert_eq!(
            node.files,
            node.children.iter().map(|c| c.files).sum::<u64>()
        );
        assert!(node.children.windows(2).all(|w| w[0].size >= w[1].size));
        node.children.iter().for_each(assert_sums);
    }
}

#[test]
fn the_newest_file_dates_its_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let now = SystemTime::now();
    let ago = |days: u64| now - Duration::from_secs(days * 24 * 60 * 60);
    let dated = |path: &str, bytes, at: SystemTime| {
        use std::os::windows::fs::FileTimesExt;
        let path = tmp.path().join(path);
        write(&path, bytes);
        let times = fs::FileTimes::new().set_modified(at).set_created(at);
        let file = File::options().write(true).open(path).unwrap();
        file.set_times(times).unwrap();
    };
    dated("a/deep/small.txt", 5000, ago(3));
    dated("a/big.bin", 2 * MIB, ago(9));
    dated("b/big.bin", 2 * MIB, ago(20));
    // From a camera with a wrong clock.
    dated(
        "b/small.txt",
        5000,
        now + Duration::from_secs(900 * 24 * 60 * 60),
    );

    let tree = scan_ok(tmp.path()).tree;
    let day = |days: u64| unix_time(ago(days));
    assert_eq!(child(&tree, "a").changed, day(3));
    assert_eq!(child(child(&tree, "a"), "big.bin").changed, day(9));
    assert_eq!(child(&tree, "b").changed, day(20));
    assert_eq!(tree.changed, day(3));
}

#[test]
fn sizes_add_up() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("a/big.bin"), 3 * MIB);
    write(&tmp.path().join("a/deep/er/big.bin"), 2 * MIB);
    write(&tmp.path().join("a/small.txt"), 5000);
    write(&tmp.path().join("b/small.txt"), 5000);
    write(&tmp.path().join("top.bin"), MIB);

    let result = scan_ok(tmp.path());
    let tree = &result.tree;
    assert_sums(tree);
    assert_eq!((tree.files, result.dirs, result.errors), (5, 5, 0));
    assert_eq!(child(child(tree, "a"), "big.bin").size, 3 * MIB as u64);
    assert_eq!(child(tree, "top.bin").size, MIB as u64);
    let b = child(tree, "b");
    assert_eq!(b.children[0].kind, NodeKind::Other);
    assert!(b.size >= 5000 && b.size <= 64 * 1024, "{}", b.size);
}

#[test]
fn both_listers_agree() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("x/one.bin"), 2 * MIB + 1);
    write(&tmp.path().join("x/y/two.bin"), 5 * MIB);
    write(&tmp.path().join("three.txt"), 10_000);
    let root = platform::canonical(tmp.path()).unwrap();
    let cluster = platform::volume_of(&root).unwrap().cluster;
    let portable = Lister::Portable { cluster };
    let batch = Lister::for_path(&root);
    let a = scan_with(&root, batch, Order::Any, &Progress::default()).unwrap();
    for (lister, order) in [
        (portable, Order::Any),
        (batch, Order::Sweep),
        (portable, Order::Sweep),
    ] {
        let b = scan_with(&root, lister, order, &Progress::default()).unwrap();
        assert_eq!(a.tree, b.tree);
    }
}

/// The order folders are read in must not show in the result, or comparing two
/// scans would report changes that never happened.
#[test]
fn a_sweep_finds_the_same_as_any_order() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..7 {
        fs::create_dir(tmp.path().join(i.to_string())).unwrap();
    }
    for i in 0..300 {
        let dir = tmp.path().join(format!("{}/{}/{i}", i % 7, i % 5));
        write(&dir.join("small.txt"), 5000);
        if i % 50 == 0 {
            write(&dir.join("big.bin"), 2 * MIB);
            let again = tmp.path().join(format!("{}/again-{i}.bin", 6 - i % 7));
            fs::hard_link(dir.join("big.bin"), again).unwrap();
        }
    }
    let root = platform::canonical(tmp.path()).unwrap();
    let lister = Lister::for_path(&root);
    let any = scan_with(&root, lister, Order::Any, &Progress::default()).unwrap();
    assert_sums(&any.tree);
    for _ in 0..5 {
        let progress = Progress::default();
        let sweep = scan_with(&root, lister, Order::Sweep, &progress).unwrap();
        assert_eq!((sweep.tree, sweep.dirs), (any.tree.clone(), any.dirs));
        let finished = progress.take_finished();
        // Only the newest are kept. The very last is always a top folder, as it
        // waits for everything in it.
        assert!(!finished.last().unwrap().path.contains('/'), "{finished:?}");
    }
}

fn job_at(progress: &Progress, position: u64, index: usize) -> Job<'_> {
    Job {
        index,
        parent: 0,
        depth: 1,
        position,
        name: String::new(),
        path: PathBuf::new(),
        group: Arc::new(Group {
            path: String::new(),
            bytes: AtomicU64::new(0),
            parent: None,
            progress,
        }),
    }
}

#[test]
fn a_sweep_goes_one_way_and_then_starts_over() {
    let progress = Progress::default();
    let mut waiting = Waiting {
        jobs: BTreeMap::new(),
        head: (50, 0),
        reading: 0,
    };
    for (index, position) in [90, 10, 60, 0, 0].into_iter().enumerate() {
        waiting
            .jobs
            .insert((position, index), job_at(&progress, position, index));
    }
    let mut order = Vec::new();
    while let Some(job) = waiting.take() {
        order.push(job.position);
        if job.position == 60 {
            // Found behind the head: left for the next sweep.
            waiting.jobs.insert((20, 9), job_at(&progress, 20, 9));
        }
    }
    assert_eq!(order, [60, 90, 0, 0, 10, 20]);
}

/// Holds on every computer; whether Windows would have changed the time without
/// being asked not to depends on its settings.
#[test]
fn a_scan_of_a_spinning_disk_leaves_no_trace() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("a");
    write(&dir.join("small.txt"), 5000);
    let long_ago = std::time::SystemTime::now() - Duration::from_secs(30 * 24 * 3600);
    let times = fs::FileTimes::new()
        .set_accessed(long_ago)
        .set_modified(long_ago);
    fs::OpenOptions::new()
        .access_mode(0x100) // FILE_WRITE_ATTRIBUTES
        .custom_flags(0x0200_0000) // FILE_FLAG_BACKUP_SEMANTICS
        .open(&dir)
        .unwrap()
        .set_times(times)
        .unwrap();
    let before = fs::metadata(&dir).unwrap();
    let root = platform::canonical(tmp.path()).unwrap();
    let lister = Lister::for_path(&root).keeping_times();
    let result = scan_with(&root, lister, Order::Sweep, &Progress::default()).unwrap();
    assert_eq!((result.dirs, result.errors), (2, 0));
    let after = fs::metadata(&dir).unwrap();
    assert_eq!(after.accessed().unwrap(), before.accessed().unwrap());
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());

    scan_with(
        &root,
        Lister::for_path(&root),
        Order::Any,
        &Progress::default(),
    )
    .unwrap();
    let plain = fs::metadata(&dir).unwrap().accessed().unwrap();
    println!(
        "a plain scan changes it here: {}",
        plain != before.accessed().unwrap()
    );
}

#[test]
fn a_sweep_can_be_stopped() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("a/b/c.txt"), 10);
    let root = platform::canonical(tmp.path()).unwrap();
    let progress = Progress::default();
    progress.cancel();
    let result = scan_with(&root, Lister::for_path(&root), Order::Sweep, &progress);
    assert!(matches!(result, Err(ScanError::Cancelled)));
}

/// Explorer's "size on disk" for a file kept inside the NTFS file table is 0.
#[test]
fn tiny_files_take_no_clusters() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..20 {
        write(&tmp.path().join(format!("{i}.txt")), 100);
    }
    let tree = scan_ok(tmp.path()).tree;
    assert_eq!((tree.files, tree.size), (20, 0));
}

#[test]
fn hard_links_count_once_and_always_in_the_same_place() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("m/original.bin"), 4 * MIB);
    write(&tmp.path().join("m/small.txt"), 9000);
    for dir in ["a", "z"] {
        fs::create_dir(tmp.path().join(dir)).unwrap();
        for file in ["original.bin", "small.txt"] {
            fs::hard_link(
                tmp.path().join("m").join(file),
                tmp.path().join(dir).join(file),
            )
            .unwrap();
        }
    }
    let first = scan_ok(tmp.path()).tree;
    assert_sums(&first);
    assert_eq!(first.files, 6);
    assert!(first.size >= 4 * MIB as u64 && first.size < 5 * MIB as u64);
    assert_eq!(child(&first, "a").size, first.size);
    assert_eq!(child(&first, "z").size, 0);
    for _ in 0..20 {
        assert_eq!(scan_ok(tmp.path()).tree, first);
    }
}

#[test]
fn junctions_are_not_followed() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("real/data.bin"), 2 * MIB);
    let up = tmp.path().join("real").join("up");
    run("cmd", &["/c", "mklink", "/J"], &[&up, tmp.path()]);
    for lister in [
        Lister::for_path(tmp.path()),
        Lister::Portable { cluster: 4096 },
    ] {
        let root = platform::canonical(tmp.path()).unwrap();
        let result = scan_with(&root, lister, Order::Any, &Progress::default()).unwrap();
        assert_eq!(result.tree.size, 2 * MIB as u64);
        assert_eq!((result.tree.files, result.dirs), (1, 2));
    }
    // Asking for the junction itself measures what it points to.
    assert_eq!(scan_ok(&up).root, scan_ok(tmp.path()).root);
}

#[test]
fn very_long_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let mut dir = platform::canonical(tmp.path()).unwrap();
    for i in 0..8 {
        dir.push(format!("{i}-{}", "dài".repeat(20)));
    }
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tệp.bin");
    assert!(file.as_os_str().len() > 300);
    fs::write(&file, vec![1u8; 2 * MIB]).unwrap();
    let result = scan_ok(tmp.path());
    assert_eq!((result.tree.size, result.errors), (2 * MIB as u64, 0));
}

#[test]
fn sparse_and_compressed_files_use_their_real_size() {
    let tmp = tempfile::tempdir().unwrap();
    let sparse = tmp.path().join("sparse.bin");
    File::create(&sparse).unwrap();
    run("fsutil", &["sparse", "setflag"], &[&sparse]);
    let file = File::options().write(true).open(&sparse).unwrap();
    file.set_len(200 * MIB as u64).unwrap();
    drop(file);
    let packed = tmp.path().join("packed.bin");
    write(&packed, 8 * MIB);
    run("compact", &["/c", "/q"], &[&packed]);
    let tree = scan_ok(tmp.path()).tree;
    assert_eq!(tree.files, 2);
    assert!(tree.size < 4 * MIB as u64, "{}", tree.size);
}

#[test]
fn unusual_names() {
    let tmp = tempfile::tempdir().unwrap();
    let names = ["Ảnh cưới 2026", "a b  c", "🎉 tiệc", "e\u{301}"];
    for name in names {
        write(&tmp.path().join(name).join("x.bin"), MIB);
    }
    let tree = scan_ok(tmp.path()).tree;
    for name in names {
        let node = child(&tree, name);
        assert_eq!(node.size, MIB as u64);
        assert!(node.has_exact_name());
    }
}

#[test]
fn unreadable_folders_are_counted_and_skipped() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("ok/a.bin"), MIB);
    write(&tmp.path().join("locked/b.bin"), MIB);
    let locked = tmp.path().join("locked");
    let me = format!(
        r"{}\{}",
        std::env::var("USERDOMAIN").unwrap(),
        std::env::var("USERNAME").unwrap()
    );
    let icacls = |args: &[&str]| {
        let output = Command::new("icacls")
            .arg(&locked)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    icacls(&["/deny", &format!("{me}:(RD)")]);
    let result = scan(tmp.path(), &Progress::default());
    icacls(&["/remove:d", &me]);
    let result = result.unwrap();
    assert_eq!((result.tree.size, result.errors), (MIB as u64, 1));
    assert_eq!(child(&result.tree, "locked").size, 0);
}

#[test]
fn a_bad_root_is_an_error() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("file.txt");
    write(&file, 10);
    for path in [file, tmp.path().join("missing")] {
        assert!(matches!(
            scan(&path, &Progress::default()),
            Err(ScanError::Root(_))
        ));
    }
}

#[test]
fn cancelling() {
    let tmp = tempfile::tempdir().unwrap();
    for i in 0..7 {
        fs::create_dir(tmp.path().join(i.to_string())).unwrap();
    }
    for i in 0..300 {
        write(&tmp.path().join(format!("{i}/{i}/x")), 1);
    }
    let progress = Progress::default();
    progress.cancel();
    assert!(matches!(
        scan(tmp.path(), &progress),
        Err(ScanError::Cancelled)
    ));

    let progress = Progress::default();
    std::thread::scope(|s| {
        let scan = s.spawn(|| scan(tmp.path(), &progress));
        while progress.dirs.load(Relaxed) == 0 && !scan.is_finished() {
            std::hint::spin_loop();
        }
        progress.cancel();
        let asked = Instant::now();
        let result = scan.join().unwrap();
        assert!(asked.elapsed() < Duration::from_millis(200));
        assert!(matches!(result, Err(ScanError::Cancelled)));
    });
}

#[test]
fn reports_folders_once_they_are_complete() {
    let tmp = tempfile::tempdir().unwrap();
    write(&tmp.path().join("a/b/c/d/deep.bin"), 2 * MIB);
    write(&tmp.path().join("a/x.bin"), MIB);
    let progress = Progress::default();
    let total = scan(tmp.path(), &progress).unwrap().tree.size;
    let finished = progress.take_finished();
    let expect = |path: &str, mib: usize| Finished {
        path: path.into(),
        bytes: (mib * MIB) as u64,
    };
    assert_eq!(
        finished,
        [expect("a/b/c", 2), expect("a/b", 2), expect("a", 3)]
    );
    assert_eq!(progress.bytes.load(Relaxed), total);
    assert!(progress.take_finished().is_empty());
}

#[test]
fn percent_never_says_done() {
    let progress = Progress::default();
    assert_eq!(progress.percent(0), 0);
    progress.bytes.store(50, Relaxed);
    assert_eq!(progress.percent(0), 0);
    assert_eq!(progress.percent(200), 25);
    assert_eq!(progress.percent(50), 99);
    assert_eq!(progress.percent(10), 99);
}
