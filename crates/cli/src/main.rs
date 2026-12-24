//! Command line for developing and checking the core without the app.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use anyhow::Result;
use clap::{Parser, Subcommand};
use diskusage_core::platform::{self, DriveKind};
use diskusage_core::scan::{self, Progress};
use diskusage_core::tree::NodeKind;
use diskusage_core::{format, paths};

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
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Doctor => doctor(),
        Command::Volumes => {
            volumes();
            Ok(())
        }
        Command::Scan { path, top } => scan(&path, top),
    }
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

fn scan(path: &Path, top: usize) -> Result<()> {
    let progress = Progress::default();
    let started = Instant::now();
    let result = std::thread::scope(|s| {
        let running = s.spawn(|| scan::scan(path, &progress));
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
    Ok(())
}
