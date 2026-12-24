//! Makes a made-up user to try cleaning on, for `DISKUSAGE_DEV_PROFILE`:
//!
//! `cargo run -p diskusage-core --example sample_profile -- <empty folder>`
//!
//! With `tidy` after the folder, takes what the app moved from there out of the
//! Recycle Bin for good. Nothing from elsewhere is touched.

use std::fs;
use std::path::Path;

const FILES: [(&str, usize); 16] = [
    (r"AppData\Local\CrashDumps\app.dmp", 21),
    (r"AppData\Local\D3DSCache\cache.bin", 14),
    (r"AppData\Local\NVIDIA\DXCache\cache.bin", 33),
    (r"AppData\Local\npm-cache\cache.bin", 38),
    (r"AppData\Local\Yarn\Cache\cache.bin", 24),
    (r".nuget\packages\cache.bin", 47),
    (r"source\scanner\target\debug.bin", 61),
    (r"source\web-shop\node_modules\lib.bin", 29),
    (r"source\Billing.Api\bin\api.bin", 18),
    (r".ollama\models\blob.bin", 52),
    (r"Downloads\ubuntu-24.04-desktop.iso", 35),
    (r"Downloads\android-studio.exe", 23),
    (r"AppData\Local\Google\Chrome\User Data\data.bin", 31),
    (r"AppData\Local\Microsoft\Edge\User Data\data.bin", 16),
    (r"AppData\Roaming\Chat\Local Storage\data.bin", 12),
    (r"Documents\luận văn.docx", 9),
];
const MARKERS: [&str; 4] = [
    r"source\scanner\Cargo.toml",
    r"source\web-shop\package.json",
    r"source\web-shop\package-lock.json",
    r"source\Billing.Api\Billing.Api.csproj",
];

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let folder = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("which folder?"))?;
    let folder = Path::new(&folder);
    if args.next().as_deref() == Some("tidy") {
        let real = fs::canonicalize(folder)?;
        let real = diskusage_core::platform::plain(&real);
        let mut items = trash::os_limited::list()?;
        items.retain(|item| item.original_parent.starts_with(&real));
        println!("{} items", items.len());
        trash::os_limited::purge_all(items)?;
        return Ok(());
    }
    if folder.exists() {
        anyhow::bail!("{} is there already", folder.display());
    }
    for (name, mib) in FILES {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap_or(folder))?;
        fs::write(&path, vec![7; mib << 20])?;
    }
    for name in MARKERS {
        fs::write(folder.join(name), "x")?;
    }
    Ok(())
}
