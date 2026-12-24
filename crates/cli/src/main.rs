//! Command line for developing and checking the core without the app.

use anyhow::Result;
use clap::{Parser, Subcommand};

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
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Doctor => doctor(),
    }
}

fn doctor() -> Result<()> {
    println!("Phiên bản: {}", env!("CARGO_PKG_VERSION"));
    println!("Hệ: {} {}", std::env::consts::OS, std::env::consts::ARCH);
    println!("Dữ liệu: {}", diskusage_core::paths::data_dir()?.display());
    Ok(())
}
