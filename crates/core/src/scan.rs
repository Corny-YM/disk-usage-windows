//! Measuring a folder, in parallel.
//!
//! Folders are visited in whatever order threads get to them, or, on a spinning
//! disk, in the order they lie on it (see [`Order`]). Totals are put
//! together afterwards in a fixed order: that way a file with several hard
//! links is always charged to the same folder, and comparing two scans does not
//! show changes that never happened.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::platform::{self, Entry, EntryKind};
use crate::tree::{Node, SMALL_FILE};

/// Folders nested deeper than this are counted as unreadable. Nobody has them
/// on purpose, and dropping a deeper tree could exhaust the stack.
const MAX_DEPTH: usize = 512;

/// Finished folders are reported down to this depth.
const REPORT_DEPTH: usize = 3;

/// Reports kept while nobody collects them.
const REPORTS: usize = 64;

/// Threads reading a spinning disk. They hardly compute: the more requests the
/// disk sees at once, the better it can put them in order. 32 is also what a
/// SATA disk can queue. Measured, see `docs/specs/02-bo-quet.md`.
const DISK_THREADS: usize = 32;

/// Times further ahead than this are a mistake of whoever set them, and would
/// hide every real change.
const CLOCK_SLACK: Duration = Duration::from_secs(24 * 60 * 60);

/// The part of an NTFS file id that is the position in the file table. The rest
/// counts how often that position was used again.
const POSITION: u64 = 0xffff_ffff_ffff;

/// Shared between a running scan and whoever shows it.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    /// Before hard links are taken out, so it may end above the final total.
    pub bytes: AtomicU64,
    /// Folders that could not be read.
    pub errors: AtomicU64,
    cancel: AtomicBool,
    waiting: AtomicBool,
    finished: Mutex<VecDeque<Finished>>,
}

/// A folder whose contents have all been measured.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finished {
    /// Relative to the scanned folder, separated by `/`.
    pub path: String,
    pub bytes: u64,
}

impl Progress {
    /// Ask the scan to stop. It ends with [`ScanError::Cancelled`].
    pub fn cancel(&self) {
        self.cancel.store(true, Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Relaxed)
    }

    /// Another scan has to end before this one starts.
    pub fn is_waiting(&self) -> bool {
        self.waiting.load(Relaxed)
    }

    pub(crate) fn set_waiting(&self, waiting: bool) {
        self.waiting.store(waiting, Relaxed);
    }

    /// Folders finished since the last call, oldest first.
    pub fn take_finished(&self) -> Vec<Finished> {
        lock(&self.finished).drain(..).collect()
    }

    /// 0 to 99. `expected` is the previous total of the same place, or the used
    /// space of its drive.
    pub fn percent(&self, expected: u64) -> u8 {
        let done = u128::from(self.bytes.load(Relaxed)) * 100;
        done.checked_div(u128::from(expected))
            .map_or(0, |p| p.min(99) as u8)
    }

    fn report(&self, path: &str, bytes: u64) {
        let mut finished = lock(&self.finished);
        if finished.len() == REPORTS {
            finished.pop_front();
        }
        finished.push_back(Finished {
            path: path.to_owned(),
            bytes,
        });
    }
}

#[derive(Debug)]
pub struct Scan {
    /// Canonical spelling, without `\\?\`.
    pub root: PathBuf,
    pub tree: Node,
    pub dirs: u64,
    pub errors: u64,
    pub started: SystemTime,
    pub finished: SystemTime,
}

#[derive(Debug)]
pub enum ScanError {
    Cancelled,
    /// The folder itself could not be read.
    Root(io::Error),
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Đã dừng quét"),
            Self::Root(e) => write!(f, "Không đọc được thư mục này: {e}"),
        }
    }
}

impl std::error::Error for ScanError {}

pub fn scan(root: &Path, progress: &Progress) -> Result<Scan, ScanError> {
    let root = platform::canonical(root).map_err(ScanError::Root)?;
    let order = Order::for_path(&root);
    let mut lister = Lister::for_path(&root);
    if order == Order::Sweep {
        lister = lister.keeping_times();
    }
    scan_with(&root, lister, order, progress)
}

/// Which folder is read next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Order {
    /// Whatever is at hand, on every processor. For drives without a head.
    Any,
    /// By position in the file table, sweeping from start to end again and
    /// again, so that the head of a spinning disk travels as little as possible.
    Sweep,
}

impl Order {
    fn for_path(root: &Path) -> Self {
        let spinning = platform::volume_of(root)
            .ok()
            .filter(|v| v.kind != platform::DriveKind::Network)
            .and_then(|v| platform::is_spinning(&v.root));
        match spinning {
            Some(true) => Self::Sweep,
            _ => Self::Any,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lister {
    /// Whole batches with sizes and ids. `links` when ids are known unique.
    /// `keep_times` as in [`platform::list_dir`].
    Batch {
        links: bool,
        keep_times: bool,
    },
    Portable {
        cluster: u64,
    },
}

impl Lister {
    pub(crate) fn for_path(root: &Path) -> Self {
        match platform::volume_of(root) {
            Ok(v) if v.kind == platform::DriveKind::Network => {
                Self::Portable { cluster: v.cluster }
            }
            Ok(v) if v.file_system.eq_ignore_ascii_case("NTFS") => Self::Batch {
                links: true,
                keep_times: false,
            },
            // ReFS ids have 128 bits; the 64 we get may collide.
            Ok(v) if v.file_system.eq_ignore_ascii_case("ReFS") => Self::Batch {
                links: false,
                keep_times: false,
            },
            Ok(v) => Self::Portable { cluster: v.cluster },
            Err(_) => Self::Portable { cluster: 4096 },
        }
    }

    pub(crate) fn list(
        self,
        path: &Path,
        each: impl FnMut(Entry) -> ControlFlow<()>,
    ) -> io::Result<()> {
        match self {
            Self::Batch { keep_times, .. } => platform::list_dir(path, keep_times, each),
            Self::Portable { cluster } => platform::list_dir_portable(path, cluster, each),
        }
    }

    fn finds_links(self) -> bool {
        matches!(self, Self::Batch { links: true, .. })
    }

    /// Without a write for every folder read: on a spinning disk those cost as
    /// much as the reads.
    fn keeping_times(self) -> Self {
        match self {
            Self::Batch { links, .. } => Self::Batch {
                links,
                keep_times: true,
            },
            other => other,
        }
    }
}

fn scan_with(
    root: &Path,
    lister: Lister,
    order: Order,
    progress: &Progress,
) -> Result<Scan, ScanError> {
    let started = SystemTime::now();
    if !std::fs::metadata(root).map_err(ScanError::Root)?.is_dir() {
        return Err(ScanError::Root(io::ErrorKind::NotADirectory.into()));
    }
    let shown = platform::plain(root);
    let walk = Walk {
        lister,
        progress,
        latest: started + CLOCK_SLACK,
        next: AtomicUsize::new(1),
        records: Mutex::new(Vec::new()),
        root_error: Mutex::new(None),
    };
    let first = Job {
        index: 0,
        parent: 0,
        depth: 0,
        position: 0,
        name: shown.to_string_lossy().into_owned(),
        path: root.to_path_buf(),
        group: Arc::new(Group {
            path: String::new(),
            bytes: AtomicU64::new(0),
            parent: None,
            progress,
        }),
    };
    let mut pool = rayon::ThreadPoolBuilder::new().thread_name(|i| format!("scan-{i}"));
    if order == Order::Sweep {
        pool = pool.num_threads(DISK_THREADS);
    }
    let pool = pool
        .build()
        .map_err(|e| ScanError::Root(io::Error::other(e)))?;
    match order {
        Order::Any => pool.scope(|scope| walk.visit(scope, first)),
        Order::Sweep => {
            let sweep = Sweep::new(first);
            pool.broadcast(|_| sweep.work(&walk));
        }
    }

    if progress.is_cancelled() {
        return Err(ScanError::Cancelled);
    }
    if let Some(e) = lock(&walk.root_error).take() {
        return Err(ScanError::Root(e));
    }
    let count = walk.next.into_inner();
    let records = walk
        .records
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    let dirs = records.len() as u64;
    let Some(tree) = assemble(records, count, lister.finds_links()) else {
        return Err(ScanError::Root(io::ErrorKind::NotFound.into()));
    };
    Ok(Scan {
        root: shown,
        tree,
        dirs,
        errors: progress.errors.load(Relaxed),
        started,
        finished: SystemTime::now(),
    })
}

struct Walk<'p> {
    lister: Lister,
    progress: &'p Progress,
    /// Later times are not believed.
    latest: SystemTime,
    /// The next free folder index. A child's is always above its parent's.
    next: AtomicUsize,
    records: Mutex<Vec<Record>>,
    root_error: Mutex<Option<io::Error>>,
}

/// A folder waiting to be read.
struct Job<'p> {
    index: usize,
    parent: usize,
    depth: usize,
    /// In the file table. Zero when unknown.
    position: u64,
    name: String,
    path: PathBuf,
    group: Arc<Group<'p>>,
}

/// What was found directly inside one folder.
struct Record {
    index: usize,
    parent: usize,
    name: String,
    /// With the time of their last change.
    large: Vec<(String, Sized, Option<i64>)>,
    small: Vec<Sized>,
    /// The last change of a small file.
    small_changed: Option<i64>,
}

#[derive(Clone, Copy)]
struct Sized {
    bytes: u64,
    id: u64,
}

/// A folder near the top, alive while anything below it is still being read.
/// Dropping the last reference is what tells that it has finished.
struct Group<'p> {
    path: String,
    bytes: AtomicU64,
    parent: Option<Arc<Group<'p>>>,
    progress: &'p Progress,
}

impl Drop for Group<'_> {
    fn drop(&mut self) {
        if let Some(parent) = &self.parent {
            let bytes = *self.bytes.get_mut();
            parent.bytes.fetch_add(bytes, Relaxed);
            if !self.progress.is_cancelled() {
                self.progress.report(&self.path, bytes);
            }
        }
    }
}

impl<'p> Walk<'p> {
    fn visit<'s>(&'s self, scope: &rayon::Scope<'s>, job: Job<'p>)
    where
        'p: 's,
    {
        for child in self.read(job) {
            scope.spawn(move |scope| self.visit(scope, child));
        }
    }

    /// Measure what is directly inside a folder and return the folders in it.
    fn read(&self, job: Job<'p>) -> Vec<Job<'p>> {
        let progress = self.progress;
        if progress.is_cancelled() {
            return Vec::new();
        }
        let mut dirs = Vec::new();
        let (mut large, mut small) = (Vec::new(), Vec::new());
        let mut small_changed = None;
        let (mut files, mut bytes) = (0, 0);
        let listed = self.lister.list(&job.path, |entry| {
            match entry.kind {
                EntryKind::Dir => dirs.push((entry.name, entry.file_id & POSITION)),
                EntryKind::Link | EntryKind::CloudOnlyDir => {}
                EntryKind::File => {
                    files += 1;
                    bytes += entry.allocated;
                    let sized = Sized {
                        bytes: entry.allocated,
                        id: entry.file_id,
                    };
                    let changed = entry.touched.filter(|at| *at <= self.latest);
                    let changed = changed.and_then(unix_time);
                    if entry.allocated >= SMALL_FILE {
                        let name = entry.name.to_string_lossy().into_owned();
                        large.push((name, sized, changed));
                    } else {
                        small_changed = small_changed.max(changed);
                        small.push(sized);
                    }
                }
            }
            if progress.is_cancelled() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        if let Err(e) = listed {
            if job.depth == 0 {
                *lock(&self.root_error) = Some(e);
                return Vec::new();
            }
            // Deleted since its parent was listed: as if it never existed.
            if e.kind() == io::ErrorKind::NotFound {
                return Vec::new();
            }
            progress.errors.fetch_add(1, Relaxed);
        }
        progress.files.fetch_add(files, Relaxed);
        progress.dirs.fetch_add(1, Relaxed);
        progress.bytes.fetch_add(bytes, Relaxed);
        job.group.bytes.fetch_add(bytes, Relaxed);

        let depth = job.depth + 1;
        if depth > MAX_DEPTH {
            progress.errors.fetch_add(dirs.len() as u64, Relaxed);
            dirs.clear();
        }
        // One block of indexes, so that siblings keep the order of the listing.
        let first = self.next.fetch_add(dirs.len(), Relaxed);
        let mut children = Vec::with_capacity(dirs.len());
        for (i, (name, position)) in dirs.into_iter().enumerate() {
            let path = job.path.join(&name);
            let name = name.to_string_lossy().into_owned();
            let group = if depth <= REPORT_DEPTH {
                Arc::new(Group {
                    path: match job.group.path.as_str() {
                        "" => name.clone(),
                        parent => format!("{parent}/{name}"),
                    },
                    bytes: AtomicU64::new(0),
                    parent: Some(job.group.clone()),
                    progress,
                })
            } else {
                job.group.clone()
            };
            children.push(Job {
                index: first + i,
                parent: job.index,
                depth,
                position,
                name,
                path,
                group,
            });
        }
        lock(&self.records).push(Record {
            index: job.index,
            parent: job.parent,
            name: job.name,
            large,
            small,
            small_changed,
        });
        children
    }
}

/// The folders waiting to be read from a spinning disk.
struct Sweep<'p> {
    waiting: Mutex<Waiting<'p>>,
    changed: Condvar,
}

struct Waiting<'p> {
    /// By position, then by index because unknown positions are all zero.
    jobs: BTreeMap<(u64, usize), Job<'p>>,
    /// Where the disk was last sent.
    head: (u64, usize),
    /// Folders being read now, which may still add to `jobs`.
    reading: usize,
}

impl<'p> Waiting<'p> {
    /// The next folder ahead of the head, or the first one of a new sweep.
    fn take(&mut self) -> Option<Job<'p>> {
        let ahead = self.jobs.range(self.head..).next();
        let key = *ahead.or_else(|| self.jobs.iter().next())?.0;
        self.head = key;
        self.jobs.remove(&key)
    }
}

impl<'p> Sweep<'p> {
    fn new(first: Job<'p>) -> Self {
        Self {
            waiting: Mutex::new(Waiting {
                jobs: BTreeMap::from([((0, 0), first)]),
                head: (0, 0),
                reading: 0,
            }),
            changed: Condvar::new(),
        }
    }

    /// Read folders until none is left. Runs on several threads at once.
    fn work(&self, walk: &Walk<'p>) {
        let mut waiting = lock(&self.waiting);
        loop {
            if let Some(job) = waiting.take() {
                waiting.reading += 1;
                drop(waiting);
                let mut done = Reading {
                    sweep: self,
                    found: Vec::new(),
                };
                done.found = walk.read(job);
                drop(done);
                waiting = lock(&self.waiting);
            } else if waiting.reading == 0 {
                return;
            } else {
                waiting = self
                    .changed
                    .wait(waiting)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

/// Hands over what was found when dropped, even by a panic: otherwise the other
/// threads would wait forever.
struct Reading<'a, 'p> {
    sweep: &'a Sweep<'p>,
    found: Vec<Job<'p>>,
}

impl Drop for Reading<'_, '_> {
    fn drop(&mut self) {
        let mut waiting = lock(&self.sweep.waiting);
        waiting.reading -= 1;
        for job in self.found.drain(..) {
            waiting.jobs.insert((job.position, job.index), job);
        }
        drop(waiting);
        self.sweep.changed.notify_all();
    }
}

/// Turn the records into a tree without recursion. `count` is one more than the
/// highest index handed out.
fn assemble(records: Vec<Record>, count: usize, find_links: bool) -> Option<Node> {
    let mut slots: Vec<Option<Record>> = Vec::new();
    slots.resize_with(count, || None);
    for record in records {
        let index = record.index;
        slots[index] = Some(record);
    }
    if find_links {
        charge_links_once(&mut slots);
    }
    let mut children: Vec<Vec<Node>> = Vec::new();
    children.resize_with(count, Vec::new);
    // Backwards: every child is complete before its parent is reached.
    for index in (0..count).rev() {
        let Some(record) = slots[index].take() else {
            continue;
        };
        let mut nodes = std::mem::take(&mut children[index]);
        let (mut files, mut bytes) = (record.small.len() as u64, 0);
        bytes += record.small.iter().map(|f| f.bytes).sum::<u64>();
        let mut small_changed = record.small_changed;
        for (name, file, changed) in record.large {
            // Further links to a file already counted are worth nothing here.
            if file.bytes == 0 {
                files += 1;
                small_changed = small_changed.max(changed);
            } else {
                nodes.push(Node::file(name, file.bytes).changed_at(changed));
            }
        }
        if files > 0 {
            nodes.push(Node::other(files, bytes).changed_at(small_changed));
        }
        let node = Node::dir(record.name, nodes);
        if index == 0 {
            return Some(node);
        }
        children[record.parent].push(node);
    }
    None
}

/// Set the size of every hard link but the first to zero. First means first by
/// path, not by time, so the answer is the same on every scan.
fn charge_links_once(slots: &mut [Option<Record>]) {
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); slots.len()];
    for record in slots.iter().flatten().filter(|r| r.index != 0) {
        below[record.parent].push(record.index);
    }
    let mut seen = HashSet::new();
    let mut stack = vec![0];
    while let Some(index) = stack.pop() {
        if let Some(record) = &mut slots[index] {
            let files = record.large.iter_mut().map(|(_, f, _)| f);
            for file in files.chain(&mut record.small) {
                if file.id != 0 && file.bytes != 0 && !seen.insert(file.id) {
                    file.bytes = 0;
                }
            }
        }
        stack.extend(below[index].drain(..).rev());
    }
}

fn unix_time(at: SystemTime) -> Option<i64> {
    let since = at.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_secs()).ok()
}

/// A panic elsewhere cannot leave these lists half-changed.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
