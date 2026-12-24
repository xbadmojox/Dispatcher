#[path = "src/icon.rs"]
mod icon;
use std::{env, fs, path::PathBuf};

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=src/icon.rs");
    println!("cargo:rerun-if-changed=localization.json");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // The depth below <profile>/build/ depends on the Cargo version.
    let profile = out
        .ancestors()
        .find(|p| p.file_name().is_some_and(|s| s == "build"))
        .and_then(|p| p.parent())
        .expect("Cargo build directory");
    fs::copy("localization.json", profile.join("localization.json"))?;

    let file = out.join("dispecher.ico");
    let mut icons = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16, 20, 24, 32, 40, 48, 64, 128, 256] {
        let image = ico::IconImage::from_rgba_data(size, size, icon::pixels(size));
        icons.add_entry(ico::IconDirEntry::encode(&image)?);
    }
    icons.write(fs::File::create(&file)?)?;
    winresource::WindowsResource::new()
        .set_icon(file.to_str().unwrap())
        .set("FileDescription", "Dispatcher")
        .set("ProductName", "Dispatcher")
        .set("OriginalFilename", "dispecher.exe")
        .compile()
}
