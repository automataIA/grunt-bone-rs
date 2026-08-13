//! Build script: on Windows, embed the app icon into the .exe via winresource
//! so it appears in the window titlebar, taskbar and Explorer. On every other
//! target this is a no-op.

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() == "windows" {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(e) = res.compile() {
            // Don't fail the whole build over a cosmetic icon, but surface it.
            println!("cargo::warning=failed to embed Windows app icon: {e}");
        }
    }
}
