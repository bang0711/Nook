#[path = "setup/version.rs"]
mod version;

use std::{fs, path::Path};

fn main() {
    // Windows: puts the app icon into nook.exe, so Explorer, the taskbar and shortcuts show it.
    println!("cargo:rerun-if-changed=assets/nook.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=setup/version.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // Its libraries come from System32 only, not from beside nook.exe, which may be in the folder sites download to.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        version::describe("assets/nook.rc", "Nook", "nook.exe", &std::env::var("CARGO_PKG_VERSION").expect("cargo sets it"));
    }

    // Nook's pages and scripts are compiled in (see packed! in main.rs) without their comments and indentation:
    // about 12 KB less. The files in src keep their comments. The style sheets and scripts a page links to
    // (src/styles, src/scripts) go into it, so it's one piece and never shows unstyled; what most share (base.css,
    // page.js, pick.js, the icon) is added when a page is served (pages.rs), so Nook has it once.
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR");
    println!("cargo:rerun-if-changed=assets/icons");
    for dir in ["ui", "pages", "js", "styles", "scripts"] {
        println!("cargo:rerun-if-changed=src/{dir}");
        fs::create_dir_all(Path::new(&out).join(dir)).expect("OUT_DIR is writable");
        for entry in fs::read_dir(Path::new("src").join(dir)).expect("the folders in src exist") {
            let path = entry.expect("readable directory").path();
            let text = fs::read_to_string(&path).expect("pages and scripts are UTF-8");
            let text = icons(&inline(&minify(&text)));
            let to = Path::new(&out).join(dir).join(path.file_name().unwrap());
            pack(&to, text.as_bytes());
        }
    }

    // The languages' flags in one packed piece (page! too), {code: svg}: a few KB for all of them.
    println!("cargo:rerun-if-changed=assets/flags");
    let mut flags: Vec<_> = fs::read_dir("assets/flags").expect("assets/flags exists").map(|f| f.expect("readable directory").path()).filter(|f| f.extension().is_some_and(|e| e == "svg")).collect();
    flags.sort();
    let flags: Vec<_> = flags.iter().map(|f| format!("\"{}\":\"{}\"", f.file_stem().unwrap().to_string_lossy(), fs::read_to_string(f).expect("flags are UTF-8").trim().replace('"', "'"))).collect();
    pack(&Path::new(&out).join("flags.json"), format!("{{{}}}", flags.join(",")).as_bytes());
    for file in ["src/tools.json", "assets/icon-64.rgba", "assets/icon.svg"] {
        println!("cargo:rerun-if-changed={file}");
        pack(&Path::new(&out).join(Path::new(file).file_name().unwrap()), &fs::read(file).expect("it's there"));
    }
}

/// Writes `bytes` packed beside `to`, as main.rs's packed! takes them.
fn pack(to: &Path, bytes: &[u8]) {
    fs::write(to.with_added_extension("z"), miniz_oxide::deflate::compress_to_vec(bytes, 10)).expect("OUT_DIR is writable");
}

/// Puts the style sheets and scripts a page links to into it: `<link rel="stylesheet" href="../styles/….css">` and
/// `<script src="../scripts/….js"></script>`, each on its own line.
fn inline(html: &str) -> String {
    let file = |line: &str, before: &str, after: &str| line.strip_prefix(before)?.strip_suffix(after).map(|path| format!("src/{path}"));
    let read = |path: &str| minify(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}")));
    let shared = |path: &String| !["src/styles/base.css", "src/scripts/page.js", "src/scripts/pick.js"].contains(&path.as_str());
    let mut out = String::with_capacity(html.len());
    for line in html.lines() {
        let css = file(line, r#"<link rel="stylesheet" href="../"#, r#"">"#).filter(shared);
        if let Some(path) = css {
            out.push_str(&format!("<style>\n{}</style>\n", read(&path)));
        } else if let Some(path) = file(line, r#"<script src="../"#, r#""></script>"#).filter(shared) {
            out.push_str(&format!("<script>\n{}</script>\n", read(&path)));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Puts the drawings of assets/icons where a page or script names them: `<svg icon="24/folder"></svg>` gets what's in that
/// file, and `/*ICONS 16*/{}` becomes that folder's, {name: what's in its <svg>}.
fn icons(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, icon)) = rest.split_once("<svg icon=\"") {
        let (name, after) = icon.split_once('"').expect("an icon's name ends");
        let (size, drawing) = icon_file(&format!("assets/icons/{name}.svg"));
        let (attributes, after) = after.split_once("></svg>").expect("an icon is empty: <svg icon=\"…\"></svg>");
        out.push_str(&format!("{before}<svg viewBox=\"{size}\"{attributes}>{drawing}</svg>"));
        rest = after;
    }
    out.push_str(rest);
    if !out.contains("/*ICONS 16*/{}") {
        return out;
    }
    let mut names: Vec<_> = fs::read_dir("assets/icons/16").expect("assets/icons/16 exists").map(|f| f.expect("readable directory").path()).filter(|f| f.extension().is_some_and(|e| e == "svg")).collect();
    names.sort();
    let all: Vec<_> = names.iter().map(|f| format!("'{}':'{}'", f.file_stem().unwrap().to_string_lossy(), icon_file(&f.to_string_lossy()).1)).collect();
    out.replace("/*ICONS 16*/{}", &format!("{{{}}}", all.join(",\n")))
}

/// An icon's viewBox and what's in its <svg>. The colours and lines on the <svg> itself are for looking at the file: in Nook, its CSS
/// has those.
fn icon_file(path: &str) -> (String, String) {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let text: String = text.lines().map(str::trim).collect();
    let (head, drawing) = text.strip_suffix("</svg>").and_then(|t| t.split_once('>')).unwrap_or_else(|| panic!("{path} isn't one <svg>"));
    let size = head.split_once("viewBox=\"").and_then(|(_, v)| v.split_once('"')).unwrap_or_else(|| panic!("{path} has no viewBox")).0;
    assert!(!drawing.contains(['\'', '`']), "{path}: a quote would end the script's text it goes into");
    (size.to_string(), drawing.to_string())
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
