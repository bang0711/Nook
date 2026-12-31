use std::{fs, path::Path};

fn main() {
    // Windows: puts the app icon into nook.exe, so Explorer, the taskbar and shortcuts show it.
    println!("cargo:rerun-if-changed=assets/nook.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/nook.rc", embed_resource::NONE).manifest_optional().expect("could not embed the Windows icon");
        // The name Task Manager, Explorer and "Open with" show (FileDescription), else they say "nook.exe".
        let v = std::env::var("CARGO_PKG_VERSION").expect("cargo sets it");
        let n = v.split(['.', '-']).take(3).map(|p| p.parse::<u16>().unwrap_or(0).to_string()).collect::<Vec<_>>().join(",");
        let rc = Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("version.rc");
        let strings = [("FileDescription", "Nook"), ("ProductName", "Nook"), ("InternalName", "nook"), ("OriginalFilename", "nook.exe"), ("FileVersion", &v), ("ProductVersion", &v)];
        let values: String = strings.iter().map(|(k, s)| format!("      VALUE \"{k}\", \"{s}\"\n")).collect();
        fs::write(&rc, format!("1 VERSIONINFO\nFILEVERSION {n},0\nPRODUCTVERSION {n},0\nFILEOS 0x40004\nFILETYPE 0x1\nBEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904B0\"\n    BEGIN\n{values}    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n")).expect("OUT_DIR is writable");
        embed_resource::compile(&rc, embed_resource::NONE).manifest_optional().expect("could not embed the version info");
    }

    // Nook's pages and scripts are compiled in (see asset! in main.rs) without their comments and indentation:
    // about 12 KB less. The files in src keep their comments. The style sheets and scripts a page links to
    // (src/styles, src/scripts) go into it, so it's one piece and never shows unstyled; base.css, which most share, is
    // added when a page is served (pages.rs).
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    println!("cargo:rerun-if-changed=src/scripts");
    for dir in ["ui", "pages", "js", "styles"] {
        println!("cargo:rerun-if-changed=src/{dir}");
        fs::create_dir_all(Path::new(&out).join(dir)).expect("OUT_DIR is writable");
        for entry in fs::read_dir(Path::new("src").join(dir)).expect("src/ui, src/pages, src/js and src/styles exist") {
            let path = entry.expect("readable directory").path();
            let text = fs::read_to_string(&path).expect("pages and scripts are UTF-8");
            let text = inline(&minify(&text));
            let to = Path::new(&out).join(dir).join(path.file_name().unwrap());
            // Pages are packed (page! in main.rs). The scripts for websites stay as they are: they're small, and always in use.
            fs::write(to.with_added_extension("z"), miniz_oxide::deflate::compress_to_vec(text.as_bytes(), 10)).expect("OUT_DIR is writable");
            fs::write(to, text).expect("OUT_DIR is writable");
        }
    }
}

/// Puts the style sheets and scripts a page links to into it: `<link rel="stylesheet" href="../styles/….css">` and
/// `<script src="../scripts/….js"></script>`, each on its own line.
fn inline(html: &str) -> String {
    let file = |line: &str, before: &str, after: &str| line.strip_prefix(before)?.strip_suffix(after).map(|path| format!("src/{path}"));
    let read = |path: &str| minify(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")));
    let mut out = String::with_capacity(html.len());
    for line in html.lines() {
        let css = file(line, r#"<link rel="stylesheet" href="../"#, r#"">"#).filter(|path| path != "src/styles/base.css");
        if let Some(path) = css {
            out.push_str(&format!("<style>\n{}</style>\n", read(&path)));
        } else if let Some(path) = file(line, r#"<script src="../"#, r#""></script>"#) {
            out.push_str(&format!("<script>\n{}</script>\n", read(&path)));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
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
