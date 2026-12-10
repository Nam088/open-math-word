//! Build script for `openmath-desktop`.
//!
//! On Windows hosts targeting Windows, embeds the application icon and
//! version metadata into `openmath-desktop.exe` using `winresource`.

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use std::path::Path;

    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return Ok(());
    }

    let icon_path = "../../assets/brand/icon.ico";
    println!("cargo:rerun-if-changed={icon_path}");

    let mut res = winresource::WindowsResource::new();
    if Path::new(icon_path).exists() {
        res.set_icon(icon_path);
    } else {
        println!(
            "cargo:warning=Windows icon not found at {icon_path}; building executable without custom icon"
        );
    }

    res.set("ProductName", "OpenMathWord")
        .set(
            "FileDescription",
            "OpenMathWord - Native Mathematical Equation Editor for Microsoft Word",
        )
        .set("OriginalFilename", "OpenMathWord.exe")
        .set("InternalName", "OpenMathWord");

    res.compile()
}

#[cfg(not(windows))]
fn main() {}
