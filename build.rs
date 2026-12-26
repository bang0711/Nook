use std::{fs, path::Path};

fn main() {
    // Windows: puts the app icon into nook.exe, so Explorer, the taskbar and shortcuts show it.
    println!("cargo:rerun-if-changed=assets/nook.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/nook.rc", embed_resource::NONE).manifest_optional().expect("could not embed the Windows icon");
    }

    // Nook's pages and scripts are compiled in (see asset! in main.rs) without their comments and indentation:
    // about 12 KB less. The files in src keep their comments.
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    for dir in ["ui", "pages", "js"] {
        println!("cargo:rerun-if-changed=src/{dir}");
        fs::create_dir_all(Path::new(&out).join(dir)).expect("OUT_DIR is writable");
        for entry in fs::read_dir(Path::new("src").join(dir)).expect("src/ui, src/pages and src/js exist") {
            let path = entry.expect("readable directory").path();
            let text = fs::read_to_string(&path).expect("pages and scripts are UTF-8");
            fs::write(Path::new(&out).join(dir).join(path.file_name().unwrap()), minify(&text)).expect("OUT_DIR is writable");
        }
    }
}

/// Drops whole-line comments (`//…`, `/* … */`, `<!-- … -->`), blank lines and indentation. Nothing inside a
/// line changes, so strings like "https://…" are safe. Line breaks stay, so JavaScript's semicolon rules don't.
fn minify(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_comment = false;
    for line in text.lines() {
        let mut s = line.trim();
        if in_comment {
            match s.find("*/") {
                Some(end) => (in_comment, s) = (false, s[end + 2..].trim()),
                None => continue,
            }
        }
        if s.starts_with("/*") {
            match s.find("*/") {
                Some(end) => s = s[end + 2..].trim(),
                None => (in_comment, s) = (true, ""),
            }
        }
        if s.is_empty() || s.starts_with("//") || (s.starts_with("<!--") && s.ends_with("-->")) {
            continue;
        }
        out.push_str(s);
        out.push('\n');
    }
    out
}
