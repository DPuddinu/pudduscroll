#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").ok().as_deref() == Some("windows") {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")?;
        let icon = std::path::Path::new(&manifest_dir)
            .join("assets")
            .join("icon.ico");
        let icon = icon.to_str().ok_or("icon path is not valid UTF-8")?;
        winresource::WindowsResource::new()
            .set_icon(icon)
            .compile()?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
}
