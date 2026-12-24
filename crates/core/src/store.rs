//! Past scans, in SQLite. Only folders worth comparing are kept, so the file
//! stays small after years of daily scans.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::scan::Scan;
use crate::tree::{Node, NodeKind};

/// Folders this deep or higher are always kept.
pub const ALWAYS_DEPTH: usize = 2;
/// Deeper ones only from this size.
pub const KEEP_BYTES: u64 = 50 * 1024 * 1024;

const FILE: &str = "history.db";
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE snapshots (
    id          INTEGER PRIMARY KEY,
    root        TEXT NOT NULL,
    started_at  INTEGER NOT NULL,
    finished_at INTEGER NOT NULL,
    total_bytes INTEGER NOT NULL,
    file_count  INTEGER NOT NULL,
    error_count INTEGER NOT NULL,
    trigger     TEXT NOT NULL
);
CREATE TABLE dir_sizes (
    snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE,
    path        TEXT NOT NULL,
    depth       INTEGER NOT NULL,
    bytes       INTEGER NOT NULL,
    files       INTEGER NOT NULL,
    PRIMARY KEY (snapshot_id, path)
) WITHOUT ROWID;
CREATE INDEX dir_sizes_path ON dir_sizes(path, snapshot_id);
PRAGMA user_version = 1;
";

/// What started a scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Manual,
    Schedule,
    Cli,
}

impl Trigger {
    fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Schedule => "schedule",
            Self::Cli => "cli",
        }
    }

    fn parse(text: &str) -> Self {
        match text {
            "schedule" => Self::Schedule,
            "cli" => Self::Cli,
            _ => Self::Manual,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub id: i64,
    pub root: String,
    /// Unix seconds.
    pub started_at: i64,
    pub finished_at: i64,
    pub total_bytes: u64,
    pub file_count: u64,
    pub error_count: u64,
    pub trigger: Trigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirSize {
    pub bytes: u64,
    pub files: u64,
}

/// The kept folders of one snapshot by path: relative to the root, separated by
/// `/`, with `""` for the root itself.
pub type Dirs = HashMap<String, DirSize>;

pub struct Store {
    db: Connection,
}

/// How long to wait for another process that is writing.
const PATIENCE: Duration = Duration::from_secs(5);

/// SQLite does not wait by itself when two processes make this switch at once.
fn switch_to_wal(db: &Connection) -> rusqlite::Result<()> {
    let start = Instant::now();
    loop {
        match db.pragma_update(None, "journal_mode", "WAL") {
            Err(e)
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
                    && start.elapsed() < PATIENCE =>
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            result => return result,
        }
    }
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(data_dir).context("Không tạo được thư mục dữ liệu")?;
        Self::prepare(data_dir).context("Không mở được lịch sử quét")
    }

    fn prepare(data_dir: &Path) -> Result<Self> {
        let mut db = Connection::open(data_dir.join(FILE))?;
        // The app and a scheduled scan may write at the same moment.
        db.busy_timeout(PATIENCE)?;
        switch_to_wal(&db)?;
        db.pragma_update(None, "foreign_keys", true)?;
        // Immediate: only one process creates the tables, the other waits.
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        match tx.pragma_query_value(None, "user_version", |row| row.get(0))? {
            0 => tx.execute_batch(SCHEMA)?,
            SCHEMA_VERSION => {}
            newer => bail!("lịch sử thuộc phiên bản mới hơn của app ({newer})"),
        }
        tx.commit()?;
        Ok(Self { db })
    }

    pub fn save(&mut self, scan: &Scan, trigger: Trigger) -> Result<Snapshot> {
        let snapshot = Snapshot {
            id: 0,
            root: scan.root.to_string_lossy().into_owned(),
            started_at: unix(scan.started),
            finished_at: unix(scan.finished),
            total_bytes: scan.tree.size,
            file_count: scan.tree.files,
            error_count: scan.errors,
            trigger,
        };
        self.insert(snapshot, &scan.tree)
            .context("Không lưu được lần quét")
    }

    fn insert(&mut self, mut snapshot: Snapshot, tree: &Node) -> Result<Snapshot> {
        let tx = self.db.transaction()?;
        tx.execute(
            "INSERT INTO snapshots
             (root, started_at, finished_at, total_bytes, file_count, error_count, trigger)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                snapshot.root,
                snapshot.started_at,
                snapshot.finished_at,
                snapshot.total_bytes as i64,
                snapshot.file_count as i64,
                snapshot.error_count as i64,
                snapshot.trigger.as_str(),
            ],
        )?;
        snapshot.id = tx.last_insert_rowid();
        {
            // Two names that are not valid Unicode may read the same: add up.
            let mut add = tx.prepare(
                "INSERT INTO dir_sizes VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT DO UPDATE SET
                 bytes = bytes + excluded.bytes, files = files + excluded.files",
            )?;
            each_kept_dir(tree, &mut |path, depth, node| {
                add.execute(params![
                    snapshot.id,
                    path,
                    depth as i64,
                    node.size as i64,
                    node.files as i64
                ])
                .map(drop)
            })?;
        }
        tx.commit()?;
        Ok(snapshot)
    }

    /// Newest first.
    pub fn snapshots(&self, root: &str) -> Result<Vec<Snapshot>> {
        let mut query = self.db.prepare_cached(
            "SELECT id, root, started_at, finished_at, total_bytes, file_count, error_count,
             trigger FROM snapshots WHERE root = ?1 ORDER BY started_at DESC, id DESC",
        )?;
        let rows = query.query_map([root], read_snapshot)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The latest scan of any place that `trigger` started.
    pub fn latest_by(&self, trigger: Trigger) -> Result<Option<Snapshot>> {
        Ok(self
            .db
            .query_row(
                "SELECT id, root, started_at, finished_at, total_bytes, file_count, error_count,
                 trigger FROM snapshots WHERE trigger = ?1
                 ORDER BY started_at DESC, id DESC LIMIT 1",
                [trigger.as_str()],
                read_snapshot,
            )
            .optional()?)
    }

    pub fn dirs(&self, snapshot_id: i64) -> Result<Dirs> {
        let mut query = self
            .db
            .prepare_cached("SELECT path, bytes, files FROM dir_sizes WHERE snapshot_id = ?1")?;
        let rows = query.query_map([snapshot_id], |row| {
            let size = DirSize {
                bytes: unsigned(row, 1)?,
                files: unsigned(row, 2)?,
            };
            Ok((row.get(0)?, size))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Call `each` with path, depth and node of every folder worth keeping.
fn each_kept_dir<E>(
    root: &Node,
    each: &mut impl FnMut(&str, usize, &Node) -> Result<(), E>,
) -> Result<(), E> {
    fn go<E>(
        node: &Node,
        path: &mut String,
        depth: usize,
        each: &mut impl FnMut(&str, usize, &Node) -> Result<(), E>,
    ) -> Result<(), E> {
        each(path, depth, node)?;
        for child in &node.children {
            let kept = depth < ALWAYS_DEPTH || child.size >= KEEP_BYTES;
            if child.kind != NodeKind::Dir || !kept {
                continue;
            }
            let end = path.len();
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(&child.name);
            go(child, path, depth + 1, each)?;
            path.truncate(end);
        }
        Ok(())
    }
    go(root, &mut String::new(), 0, each)
}

/// Build the tree of kept folders again. What was left out of a folder becomes
/// its [`NodeKind::Other`], so sizes still add up.
pub fn rebuild_tree(root: &str, dirs: &Dirs) -> Option<Node> {
    fn build(name: &str, path: &str, dirs: &Dirs, below: &HashMap<&str, Vec<&str>>) -> Node {
        let total = dirs[path];
        let mut children: Vec<Node> = below
            .get(path)
            .into_iter()
            .flatten()
            .map(|child| {
                let name = child.rsplit('/').next().unwrap_or(child);
                build(name, child, dirs, below)
            })
            .collect();
        let known: u64 = children.iter().map(|c| c.size).sum();
        let known_files: u64 = children.iter().map(|c| c.files).sum();
        let (bytes, files) = (
            total.bytes.saturating_sub(known),
            total.files.saturating_sub(known_files),
        );
        if bytes > 0 || files > 0 {
            children.push(Node::other(files, bytes));
        }
        Node::dir(name.to_owned(), children)
    }

    dirs.get("")?;
    let mut below: HashMap<&str, Vec<&str>> = HashMap::new();
    for path in dirs.keys().filter(|p| !p.is_empty()) {
        below.entry(parent(path)).or_default().push(path);
    }
    Some(build(root, "", dirs, &below))
}

/// `"a/b"` for `"a/b/c"`, and `""` for `"a"`.
pub(crate) fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn read_snapshot(row: &Row) -> rusqlite::Result<Snapshot> {
    Ok(Snapshot {
        id: row.get(0)?,
        root: row.get(1)?,
        started_at: row.get(2)?,
        finished_at: row.get(3)?,
        total_bytes: unsigned(row, 4)?,
        file_count: unsigned(row, 5)?,
        error_count: unsigned(row, 6)?,
        trigger: Trigger::parse(&row.get::<_, String>(7)?),
    })
}

fn unsigned(row: &Row, column: usize) -> rusqlite::Result<u64> {
    Ok(row.get::<_, i64>(column)?.max(0) as u64)
}

fn unix(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn dir(name: &str, children: Vec<Node>) -> Node {
        Node::dir(name.into(), children)
    }

    fn sample() -> Node {
        dir(
            r"C:\Users\minh",
            vec![
                dir(
                    "source",
                    vec![dir(
                        "app",
                        vec![
                            dir("target", vec![Node::file("x.lib".into(), 80 * MIB)]),
                            dir("src", vec![Node::other(30, MIB)]),
                        ],
                    )],
                ),
                dir("Ảnh", vec![Node::other(3, 10)]),
                Node::file("a.iso".into(), 200 * MIB),
            ],
        )
    }

    fn scan_of(tree: Node, started: u64) -> Scan {
        Scan {
            root: tree.name.clone().into(),
            tree,
            dirs: 6,
            errors: 2,
            started: UNIX_EPOCH + Duration::from_secs(started),
            finished: UNIX_EPOCH + Duration::from_secs(started + 5),
        }
    }

    #[test]
    fn saves_the_folders_that_matter_and_reads_them_back() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(tmp.path()).unwrap();
        let saved = store
            .save(&scan_of(sample(), 100), Trigger::Manual)
            .unwrap();
        drop(store);

        let store = Store::open(tmp.path()).unwrap();
        assert_eq!(
            store.snapshots(r"C:\Users\minh").unwrap(),
            std::slice::from_ref(&saved)
        );
        assert_eq!((saved.started_at, saved.finished_at), (100, 105));
        assert_eq!((saved.error_count, saved.file_count), (2, 35));
        let dirs = store.dirs(saved.id).unwrap();
        let mut paths: Vec<_> = dirs.keys().map(String::as_str).collect();
        paths.sort_unstable();
        // `src` is at depth 3 and small.
        assert_eq!(
            paths,
            ["", "source", "source/app", "source/app/target", "Ảnh"]
        );

        let tree = rebuild_tree(&saved.root, &dirs).unwrap();
        let expected = dir(
            r"C:\Users\minh",
            vec![
                dir(
                    "source",
                    vec![dir(
                        "app",
                        vec![
                            dir("target", vec![Node::other(1, 80 * MIB)]),
                            Node::other(30, MIB),
                        ],
                    )],
                ),
                dir("Ảnh", vec![Node::other(3, 10)]),
                Node::other(1, 200 * MIB),
            ],
        );
        assert_eq!(tree, expected);
        assert_eq!(tree.size, sample().size);
    }

    #[test]
    fn places_do_not_mix() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(tmp.path()).unwrap();
        for (root, at) in [("D:\\", 1), ("C:\\x", 2), ("D:\\", 3)] {
            let tree = dir(root, vec![]);
            store.save(&scan_of(tree, at), Trigger::Schedule).unwrap();
        }
        let times: Vec<_> = store
            .snapshots("D:\\")
            .unwrap()
            .iter()
            .map(|s| s.started_at)
            .collect();
        assert_eq!(times, [3, 1]);
        let latest = store.latest_by(Trigger::Schedule).unwrap().unwrap();
        assert_eq!(latest.started_at, 3);
        assert_eq!(store.latest_by(Trigger::Cli).unwrap(), None);
    }

    #[test]
    fn two_spellings_share_one_history() {
        let tmp = tempfile::tempdir().unwrap();
        let place = tmp.path().join("Nơi Quét");
        std::fs::create_dir(&place).unwrap();
        let mut store = Store::open(&tmp.path().join("data")).unwrap();
        let other = tmp.path().join("nơi quét").join("..").join("NƠI QUÉT");
        let mut roots = Vec::new();
        for path in [&place, &other] {
            let scan = crate::scan::scan(path, &Default::default()).unwrap();
            roots.push(store.save(&scan, Trigger::Cli).unwrap().root);
        }
        assert_eq!(roots[0], roots[1]);
        assert_eq!(store.snapshots(&roots[0]).unwrap().len(), 2);
    }

    #[test]
    fn two_processes_can_open_a_new_history_together() {
        // The unlucky moment is short, so try it many times.
        for _ in 0..15 {
            open_together();
        }
    }

    fn open_together() {
        let tmp = tempfile::tempdir().unwrap();
        std::thread::scope(|s| {
            for i in 0..4 {
                let dir_ = tmp.path();
                s.spawn(move || {
                    let mut store = Store::open(dir_).unwrap();
                    store.save(&scan_of(sample(), i), Trigger::Manual).unwrap();
                });
            }
        });
        let store = Store::open(tmp.path()).unwrap();
        assert_eq!(store.snapshots(r"C:\Users\minh").unwrap().len(), 4);
    }

    #[test]
    fn a_newer_history_is_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::open(tmp.path()).unwrap();
        store.db.pragma_update(None, "user_version", 99).unwrap();
        drop(store);
        assert!(Store::open(tmp.path()).is_err());
    }
}
