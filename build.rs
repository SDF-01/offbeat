fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // Decoration art: every PNG in assets/decor is built into the exe.
    println!("cargo:rerun-if-changed=assets/decor");
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets").join("decor");
    let mut files: Vec<_> = std::fs::read_dir(&dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "png") && !p.file_name().unwrap().to_string_lossy().starts_with('_')).collect()).unwrap_or_default();
    files.sort();
    let mut src = String::from("/// Decoration art built into the exe: (file name, PNG bytes).\npub static FILES: &[(&str, &[u8])] = &[\n");
    for f in &files {
        src += &format!("    ({:?}, include_bytes!({:?})),\n", f.file_name().unwrap().to_string_lossy(), f.display().to_string());
    }
    src += "];\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("decor_files.rs"), src).unwrap();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("could not embed the icon");
    }
}
