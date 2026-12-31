// The Windows GNU toolchain's minimal install lacks the import library for shlwapi.dll (used to open
// web links). winlibs/libshlwapi.a was generated from winlibs/shlwapi.def with Rust's bundled lld-link.
// Other targets (Linux, macOS, Windows MSVC) don't use it.
fn main() {
    println!("cargo:rerun-if-changed=winlibs");
    println!("cargo:rerun-if-changed=packaging/xcp-manager.ico");
    let target = std::env::var("TARGET").unwrap_or_default();
    // the icon File Explorer shows for the .exe
    if target.contains("windows") {
        if let Err(e) = winresource::WindowsResource::new().set_icon("packaging/xcp-manager.ico").compile() {
            // the minimal GNU install may lack windres: built without the icon. A release must have it.
            assert!(target.ends_with("windows-gnu"), "the .exe's icon: {e}");
            println!("cargo:warning=no icon in the .exe: {e}");
        }
    }
    if target.ends_with("windows-gnu") {
        let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("winlibs");
        println!("cargo:rustc-link-search=native={}", dir.display());
    }
}
