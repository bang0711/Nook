// Used by both build.rs files.

/// Gives the program Nook's icon and the name and version Explorer and Task Manager show (else they say "nook.exe").
pub fn describe(icon: &str, name: &str, file: &str, version: &str) {
    let n = version.split(['.', '-']).take(3).map(|p| p.parse::<u16>().unwrap_or(0).to_string()).collect::<Vec<_>>().join(",");
    let rc = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("version.rc");
    let strings = [("FileDescription", name), ("ProductName", "Nook"), ("InternalName", file), ("OriginalFilename", file), ("FileVersion", version), ("ProductVersion", version)];
    let values: String = strings.iter().map(|(k, s)| format!("      VALUE \"{k}\", \"{s}\"\n")).collect();
    std::fs::write(&rc, format!("1 VERSIONINFO\nFILEVERSION {n},0\nPRODUCTVERSION {n},0\nFILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904B0\"\n    BEGIN\n{values}    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n")).expect("OUT_DIR is writable");
    for rc in [icon.as_ref(), rc.as_path()] {
        embed_resource::compile(rc, embed_resource::NONE).manifest_optional().expect("could not embed the icon and version");
    }
}
