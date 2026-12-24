//! Command line for developing and checking the core without the app.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime};

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use diskusage_core::cleanup::{self, Level, Protection};
use diskusage_core::history::{self, Change, Since};
use diskusage_core::platform::{self, DriveKind};
use diskusage_core::scan::{self, Progress, Scan};
use diskusage_core::store::{Store, Trigger};
use diskusage_core::tree::NodeKind;
use diskusage_core::{format, job, paths};

#[derive(Parser)]
#[command(name = "diskusage-cli", version, about = "Xem dung lượng ổ đĩa")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// In ra môi trường app đang dùng
    Doctor,
    /// Liệt kê các ổ đĩa
    Volumes,
    /// Đo một thư mục
    Scan {
        path: PathBuf,
        /// Số mục lớn nhất cần hiện
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// Lưu vào lịch sử
        #[arg(long)]
        save: bool,
    },
    /// Những thứ dọn được và được bảo vệ trong một thư mục. Chỉ xem, không dọn
    Suggest { path: PathBuf },
    /// Các lần quét đã lưu của một thư mục
    History { path: PathBuf },
    /// So lần quét mới nhất với một lần trước đó
    Diff {
        path: PathBuf,
        #[arg(long, value_enum, default_value_t = SinceArg::Previous)]
        since: SinceArg,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum SinceArg {
    Previous,
    Day,
    Week,
    Month,
}

impl From<SinceArg> for Since {
    fn from(since: SinceArg) -> Self {
        match since {
            SinceArg::Previous => Self::Previous,
            SinceArg::Day => Self::Day,
            SinceArg::Week => Self::Week,
            SinceArg::Month => Self::Month,
        }
    }
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Doctor => doctor(),
        Command::Volumes => {
            volumes();
            Ok(())
        }
        Command::Scan { path, top, save } => scan(&path, top, save),
        Command::Suggest { path } => suggest(&path),
        Command::History { path } => history(&path),
        Command::Diff { path, since } => diff(&path, since.into()),
    }
}

fn suggest(path: &Path) -> Result<()> {
    let scan = scan::scan(path, &Progress::default())?;
    let started = Instant::now();
    let folders = platform::known_folders()?;
    let guard = Arc::new(Protection::new(&folders, &paths::data_dir()?));
    let root = scan.root.to_string_lossy();
    let env = |name: &str| std::env::var_os(name);
    let now = SystemTime::now();
    let advice = cleanup::advise(guard, &folders, &env, &root, &scan.tree, now);
    let took = started.elapsed();
    for level in Level::ALL {
        println!("{level:?}: {}", format::bytes(advice.total(level)));
        for s in advice.suggestions.iter().filter(|s| s.level == level) {
            let size = format::bytes(s.item.size);
            println!("  {size:>10}  {}  ({})", s.names.join("\\"), s.title);
        }
    }
    println!("Được bảo vệ:");
    for kept in &advice.kept {
        let size = format::bytes(kept.size);
        println!("  {size:>10}  {}  ({:?})", kept.names.join("\\"), kept.why);
    }
    println!("Tìm gợi ý mất {:.2} giây", took.as_secs_f32());
    Ok(())
}

fn doctor() -> Result<()> {
    println!("Phiên bản: {}", env!("CARGO_PKG_VERSION"));
    println!("Hệ: {} {}", std::env::consts::OS, std::env::consts::ARCH);
    println!("Dữ liệu: {}", paths::data_dir()?.display());
    Ok(())
}

fn volumes() {
    for v in platform::volumes() {
        let kind = match v.kind {
            DriveKind::Fixed => "cố định",
            DriveKind::Removable => "tháo rời",
            DriveKind::Network => "mạng",
            DriveKind::Optical => "đĩa quang",
            DriveKind::RamDisk => "ổ RAM",
            DriveKind::Unknown => "không rõ",
        };
        if v.kind == DriveKind::Network {
            println!("{}  {kind}", v.root.display());
            continue;
        }
        println!(
            "{}  {kind}  {}  trống {} / {}  {}",
            v.root.display(),
            v.file_system,
            format::bytes(v.free),
            format::bytes(v.total),
            v.label,
        );
    }
}

fn scan(path: &Path, top: usize, save: bool) -> Result<()> {
    let progress = Progress::default();
    let started = Instant::now();
    let result = std::thread::scope(|s| {
        let running = s.spawn(|| -> Result<Scan> {
            if save {
                let data = paths::data_dir()?;
                Ok(job::run(&data, path, Trigger::Cli, true, &progress)?.0)
            } else {
                Ok(scan::scan(path, &progress)?)
            }
        });
        let show = std::io::stderr().is_terminal();
        while !running.is_finished() {
            std::thread::sleep(Duration::from_millis(20));
            if show {
                eprint!(
                    "\r{} tệp, {}   ",
                    format::count(progress.files.load(Relaxed)),
                    format::bytes(progress.bytes.load(Relaxed))
                );
                let _ = std::io::stderr().flush();
            }
        }
        if show {
            eprint!("\r{:60}\r", "");
        }
        running.join()
    });
    let result = result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
    let took = started.elapsed();
    let tree = &result.tree;
    println!("{}", result.root.display());
    println!(
        "{} ({} byte), {} tệp, {} thư mục, {} không đọc được, {} giây",
        format::bytes(tree.size),
        format::count(tree.size),
        format::count(tree.files),
        format::count(result.dirs),
        format::count(result.errors),
        format!("{:.1}", took.as_secs_f64()).replace('.', ","),
    );
    for node in tree.children.iter().take(top) {
        let name = match node.kind {
            NodeKind::Dir => format!("{}\\", node.name),
            NodeKind::File => node.name.clone(),
            NodeKind::Other => format!("({} tệp nhỏ)", format::count(node.files)),
        };
        println!("{:>12}  {name}", format::bytes(node.size));
    }
    if save {
        println!("Đã lưu vào lịch sử");
    }
    Ok(())
}

/// The name a place has in the history. A drive that is away keeps its scans.
fn root_of(path: &Path) -> String {
    let path = platform::canonical(path).unwrap_or_else(|_| path.to_path_buf());
    platform::plain(&path).to_string_lossy().into_owned()
}

fn history(path: &Path) -> Result<()> {
    let root = root_of(path);
    let snapshots = Store::open(&paths::data_dir()?)?.snapshots(&root)?;
    println!("{root}: {} lần quét", snapshots.len());
    for s in snapshots {
        println!(
            "{}  {:>10}  {} tệp  {:?}",
            format::date_time(s.started_at),
            format::bytes(s.total_bytes),
            format::count(s.file_count),
            s.trigger,
        );
    }
    Ok(())
}

fn diff(path: &Path, since: Since) -> Result<()> {
    let store = Store::open(&paths::data_dir()?)?;
    let snapshots = store.snapshots(&root_of(path))?;
    let Some(base) = history::baseline(&snapshots, since) else {
        println!("Quét thêm một lần nữa để so sánh");
        return Ok(());
    };
    let changes = history::compare(
        &store.dirs(base.snapshot.id)?,
        &store.dirs(snapshots[0].id)?,
    );
    println!(
        "So với {}: {}",
        format::date_time(base.snapshot.started_at),
        format::delta(changes.total)
    );
    if changes.grown.is_empty() && changes.shrunk.is_empty() {
        println!("Không có thay đổi nào trên 10 MB");
    }
    for Change { path, delta, exact } in changes.grown.iter().chain(&changes.shrunk) {
        let amount = match (exact, *delta > 0) {
            (true, _) => format::delta(*delta),
            (false, true) => "mới vượt 50 MB".into(),
            (false, false) => "còn dưới 50 MB".into(),
        };
        let path = if path.is_empty() {
            "(ngay trong thư mục này)"
        } else {
            path
        };
        println!("{amount:>16}  {}", path.replace('/', "\\"));
    }
    Ok(())
}
