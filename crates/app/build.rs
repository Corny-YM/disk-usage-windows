//! Puts the icon and the version into `DiskUsage.exe`. The manifest is not
//! here: gpui brings its own, and Windows takes only one.

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let part = |name: &str| std::env::var(format!("CARGO_PKG_VERSION_{name}")).unwrap_or_default();
    let numbers = [part("MAJOR"), part("MINOR"), part("PATCH")].join(",");
    let text = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    embed_resource::compile_for(
        "assets/app.rc",
        ["DiskUsage"],
        [
            format!("APP_VERSION={numbers},0"),
            format!("APP_VERSION_TEXT=\"{text}\""),
        ],
    )
    .manifest_optional()
    .unwrap();
}
