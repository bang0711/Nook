//! Importing from other browsers: history (and the start page's most visited sites, with their icons) and
//! bookmarks. Chromium browsers (Brave, Chrome, Edge, Vivaldi, Opera) keep history in SQLite (History,
//! Favicons) and bookmarks in JSON (Bookmarks); Firefox keeps both in places.sqlite, icons in favicons.sqlite.
//! Read straight from their files (sqlite.rs), which works while they're running.
// shortcut: one profile per browser (the last used Chromium one, Firefox's default). Add a profile picker if
// people ask. Passwords and cookies aren't imported: Chromium encrypts them with keys only it can use.
use crate::sqlite::{Db, Table, Val};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Source {
    pub id: &'static str,
    pub name: &'static str,
    profile: PathBuf,
    firefox: bool,
}

#[derive(Default, Debug)]
pub struct Imported {
    /// `{url, title, time}`, newest first.
    pub history: Vec<Value>,
    /// `{url: origin, icon, visits}`, most visited first, at most store::MAX_SITES.
    pub sites: Vec<Value>,
    /// `{url, title, folder, time}` and its `icon` if the browser has one, in the browser's order.
    pub bookmarks: Vec<Value>,
}

/// (id, name, Windows folder under the variable it starts with, Linux folder under ~/.config, macOS folder
/// under ~/Library/Application Support). Opera's folder is the profile itself.
const CHROMIUM: &[(&str, &str, &str, &str, &str)] = &[
    ("brave", "Brave", "LOCALAPPDATA/BraveSoftware/Brave-Browser/User Data", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser"),
    ("chrome", "Google Chrome", "LOCALAPPDATA/Google/Chrome/User Data", "google-chrome", "Google/Chrome"),
    ("edge", "Microsoft Edge", "LOCALAPPDATA/Microsoft/Edge/User Data", "microsoft-edge", "Microsoft Edge"),
    ("vivaldi", "Vivaldi", "LOCALAPPDATA/Vivaldi/User Data", "vivaldi", "Vivaldi"),
    ("opera", "Opera", "APPDATA/Opera Software/Opera Stable", "opera", "com.operasoftware.Opera"),
    ("opera-gx", "Opera GX", "APPDATA/Opera Software/Opera GX Stable", "", "com.operasoftware.OperaGX"),
    ("chromium", "Chromium", "LOCALAPPDATA/Chromium/User Data", "chromium", "Chromium"),
];

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The browsers installed for this user that have something to import.
pub fn sources() -> Vec<Source> {
    let mut found = Vec::new();
    for &(id, name, windows, linux, macos) in CHROMIUM {
        let dir = if cfg!(target_os = "windows") {
            let (base, rest) = windows.split_once('/').unwrap_or((windows, ""));
            var(base).map(|b| b.join(rest))
        } else if cfg!(target_os = "macos") {
            var("HOME").map(|h| h.join("Library/Application Support").join(macos))
        } else {
            var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config"))).filter(|_| !linux.is_empty()).map(|c| c.join(linux))
        };
        if let Some(profile) = dir.and_then(|d| chromium_profile(&d)) {
            found.push(Source { id, name, profile, firefox: false });
        }
    }
    let firefox_dirs: Vec<PathBuf> = if cfg!(target_os = "windows") {
        var("APPDATA").map(|a| a.join("Mozilla/Firefox")).into_iter().collect()
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support/Firefox")).into_iter().collect()
    } else {
        let home = var("HOME").unwrap_or_default();
        // The usual install, the Snap and the Flatpak.
        [".mozilla/firefox", "snap/firefox/common/.mozilla/firefox", ".var/app/org.mozilla.firefox/.mozilla/firefox"].iter().map(|d| home.join(d)).collect()
    };
    if let Some(profile) = firefox_dirs.iter().find_map(|d| firefox_profile(d)) {
        found.push(Source { id: "firefox", name: "Firefox", profile, firefox: true });
    }
    found
}

pub fn find(id: &str) -> Option<Source> {
    sources().into_iter().find(|s| s.id == id)
}

/// The profile Chromium used last ("Default" if it doesn't say), or the folder itself for Opera.
fn chromium_profile(dir: &Path) -> Option<PathBuf> {
    if dir.join("History").is_file() || dir.join("Bookmarks").is_file() {
        return Some(dir.to_path_buf());
    }
    let state: Value = std::fs::read_to_string(dir.join("Local State")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let name = state["profile"]["last_used"].as_str().filter(|n| !n.is_empty() && !n.contains(['/', '\\', '.'])).unwrap_or("Default");
    let profile = dir.join(name);
    (profile.join("History").is_file() || profile.join("Bookmarks").is_file()).then_some(profile)
}

/// Firefox's default profile, from profiles.ini: the install's default, else the one marked Default=1, else
/// the first.
fn firefox_profile(dir: &Path) -> Option<PathBuf> {
    let ini = std::fs::read_to_string(dir.join("profiles.ini")).ok()?;
    let mut sections: Vec<(&str, HashMap<&str, &str>)> = Vec::new();
    for line in ini.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push((name, HashMap::new()));
        } else if let (Some((key, value)), Some(section)) = (line.split_once('='), sections.last_mut()) {
            section.1.insert(key.trim(), value.trim());
        }
    }
    let profiles = || sections.iter().filter(|s| s.0.starts_with("Profile")).map(|s| &s.1);
    let path = sections.iter().find(|s| s.0.starts_with("Install")).and_then(|s| s.1.get("Default").copied())
        .or_else(|| profiles().find(|p| p.get("Default") == Some(&"1")).and_then(|p| p.get("Path").copied()))
        .or_else(|| profiles().next().and_then(|p| p.get("Path").copied()))?;
    let profile = dir.join(path); // joining an absolute path (IsRelative=0) gives that path
    profile.join("places.sqlite").is_file().then_some(profile)
}

/// Reads what was asked for. Errors are sentences for the welcome page.
pub fn read(source: &Source, history: bool, bookmarks: bool) -> Result<Imported, String> {
    let imported = if source.firefox { firefox(&source.profile, history, bookmarks) } else { chromium(&source.profile, history, bookmarks) };
    match imported {
        Some(i) if !(i.history.is_empty() && i.bookmarks.is_empty() && i.sites.is_empty()) => Ok(i),
        Some(_) => Err(format!("{} has no history or bookmarks to bring over.", source.name)),
        None => Err(format!("Couldn't read {}'s data. Close it and try again.", source.name)),
    }
}

fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Chromium's times: microseconds since 1601.
fn from_1601(us: i64) -> u64 {
    (us.max(0) as u64 / 1_000_000).saturating_sub(11_644_473_600)
}

fn chromium(dir: &Path, history: bool, bookmarks: bool) -> Option<Imported> {
    let mut out = Imported::default();
    let db = Db::open(&dir.join("Favicons"));
    let table = |name| db.as_ref().and_then(|db| db.table(name));
    let icons = Icons::new(
        table("icon_mapping").map(|t| pairs(&t, "page_url", "icon_id")).unwrap_or_default(),
        table("favicon_bitmaps").map(|t| images(&t, "icon_id", "width", "image_data")).unwrap_or_default(),
    );
    if history {
        let urls = Db::open(&dir.join("History"))?.table("urls")?;
        let (url, title, visits, last, hidden) = (urls.col("url"), urls.col("title"), urls.col("visit_count"), urls.col("last_visit_time"), urls.col("hidden"));
        let rows = urls.rows.iter().filter(|r| web(url(r).text()) && hidden(r).int() == 0 && last(r).int() > 0);
        let pages: Vec<_> = rows.map(|r| (url(r).text(), title(r).text(), from_1601(last(r).int()), visits(r).int())).collect();
        fill_history(&mut out, &pages, &icons);
    }
    if bookmarks && let Ok(text) = std::fs::read_to_string(dir.join("Bookmarks")) {
        let tree: Value = serde_json::from_str(&text).ok()?;
        for (root, name) in [("bookmark_bar", "Bookmarks bar"), ("other", "Other bookmarks"), ("synced", "Mobile bookmarks")] {
            walk(&tree["roots"][root], name, &mut out.bookmarks);
        }
        icons.fill(&mut out.bookmarks);
    }
    Some(out)
}

fn walk(node: &Value, folder: &str, out: &mut Vec<Value>) {
    for child in node["children"].as_array().into_iter().flatten() {
        let name = child["name"].as_str().unwrap_or("");
        match child["type"].as_str() {
            Some("url") if web(child["url"].as_str().unwrap_or("")) => {
                let time = child["date_added"].as_str().and_then(|t| t.parse().ok()).map_or(0, from_1601);
                out.push(json!({ "url": child["url"], "title": name, "folder": folder, "time": time }));
            }
            Some("folder") => walk(child, &format!("{folder}/{}", name.replace('/', "∕")), out),
            _ => {}
        }
    }
}

fn firefox(dir: &Path, history: bool, bookmarks: bool) -> Option<Imported> {
    let places = Db::open(&dir.join("places.sqlite"))?;
    let moz = places.table("moz_places")?;
    let (id, url, title, visits, last, hidden) = (moz.col("id"), moz.col("url"), moz.col("title"), moz.col("visit_count"), moz.col("last_visit_date"), moz.col("hidden"));
    let mut out = Imported::default();
    let db = Db::open(&dir.join("favicons.sqlite"));
    let table = |name| db.as_ref().and_then(|db| db.table(name));
    let page_urls: HashMap<i64, String> = table("moz_pages_w_icons").map(|t| pairs(&t, "id", "page_url").into_iter().filter_map(|(k, v)| Some((k.parse().ok()?, v))).collect()).unwrap_or_default();
    let page_icons = table("moz_icons_to_pages").map(|t| pairs(&t, "page_id", "icon_id")).unwrap_or_default();
    let icons = Icons::new(
        page_icons.into_iter().filter_map(|(page, icon)| Some((page_urls.get(&page.parse().ok()?)?.clone(), icon))).collect(),
        table("moz_icons").map(|t| images(&t, "id", "width", "data")).unwrap_or_default(),
    );
    if history {
        let rows = moz.rows.iter().filter(|r| web(url(r).text()) && hidden(r).int() == 0 && last(r).int() > 0);
        let pages: Vec<_> = rows.map(|r| (url(r).text(), title(r).text(), (last(r).int() / 1_000_000) as u64, visits(r).int())).collect();
        fill_history(&mut out, &pages, &icons);
    }
    if bookmarks && let Some(marks) = places.table("moz_bookmarks") {
        let (bid, kind, fk, parent, position, btitle, added, guid) =
            (marks.col("id"), marks.col("type"), marks.col("fk"), marks.col("parent"), marks.col("position"), marks.col("title"), marks.col("dateAdded"), marks.col("guid"));
        let by_id: HashMap<i64, &Vec<Val>> = marks.rows.iter().map(|r| (bid(r).int(), r)).collect();
        let urls: HashMap<i64, &str> = moz.rows.iter().map(|r| (id(r).int(), url(r).text())).collect();
        let roots = [("toolbar_____", "Bookmarks bar"), ("menu________", "Bookmarks menu"), ("unfiled_____", "Other bookmarks"), ("mobile______", "Mobile bookmarks")];
        // (which root, folder path) down from one of the roots; None under tags or anything unexpected.
        let folder = |mut at: i64| -> Option<(usize, String)> {
            let mut names = Vec::new();
            for _ in 0..50 {
                let row = by_id.get(&at)?;
                if let Some(root) = roots.iter().position(|r| r.0 == guid(row).text()) {
                    names.push(roots[root].1.to_string());
                    names.reverse();
                    return Some((root, names.join("/")));
                }
                names.push(btitle(row).text().replace('/', "∕"));
                at = parent(row).int();
            }
            None
        };
        let mut items = Vec::new();
        for r in marks.rows.iter().filter(|r| kind(r).int() == 1) {
            let Some(&link) = urls.get(&fk(r).int()).filter(|u| web(u)) else { continue };
            let Some((root, folder)) = folder(parent(r).int()) else { continue };
            items.push((root, folder.clone(), position(r).int(), json!({ "url": link, "title": btitle(r).text(), "folder": folder, "time": added(r).int() / 1_000_000 })));
        }
        items.sort_by(|x, y| (x.0, &x.1, x.2).cmp(&(y.0, &y.1, y.2)));
        out.bookmarks = items.into_iter().map(|i| i.3).collect();
        icons.fill(&mut out.bookmarks);
    }
    Some(out)
}

/// Two columns of every row, as text (ids as their decimal form).
fn pairs(t: &Table, a: &str, b: &str) -> Vec<(String, String)> {
    let (a, b) = (t.col(a), t.col(b));
    let text = |v: &Val| match v {
        Val::Int(n) => n.to_string(),
        v => v.text().to_string(),
    };
    t.rows.iter().map(|r| (text(a(r)), text(b(r)))).collect()
}

/// Icon id → its pictures as (width, bytes).
fn images(t: &Table, id: &str, width: &str, data: &str) -> HashMap<String, Vec<(i64, Vec<u8>)>> {
    let (id, width, data) = (t.col(id), t.col(width), t.col(data));
    let mut map: HashMap<String, Vec<(i64, Vec<u8>)>> = HashMap::new();
    for r in &t.rows {
        if let Val::Blob(bytes) = data(r) {
            map.entry(id(r).int().to_string()).or_default().push((width(r).int(), bytes.clone()));
        }
    }
    map
}

/// A browser's icons: page → icon id, site → the id of one of its pages, and id → its pictures.
struct Icons {
    pages: HashMap<String, String>,
    sites: HashMap<String, String>,
    pics: HashMap<String, Vec<(i64, Vec<u8>)>>,
}

impl Icons {
    fn new(pairs: Vec<(String, String)>, pics: HashMap<String, Vec<(i64, Vec<u8>)>>) -> Icons {
        let mut sites = HashMap::new();
        for (page, icon) in &pairs {
            if let Some(origin) = crate::store::origin(page) {
                sites.entry(origin).or_insert_with(|| icon.clone());
            }
        }
        Icons { pages: pairs.into_iter().collect(), sites, pics }
    }

    /// The page's own icon, else any of its site's, as a data: URL.
    fn of(&self, url: &str) -> Option<String> {
        let site = crate::store::origin(url).and_then(|o| self.sites.get(&o));
        self.pages.get(url).into_iter().chain(site).find_map(|id| data_url(self.pics.get(id)?))
    }

    fn fill(&self, bookmarks: &mut [Value]) {
        for b in bookmarks {
            if let Some(icon) = b["url"].as_str().and_then(|u| self.of(u)) {
                b["icon"] = icon.into();
            }
        }
    }
}

/// The pages as history, and the most visited sites (visits added up per site) with an icon.
fn fill_history(out: &mut Imported, pages: &[(&str, &str, u64, i64)], icons: &Icons) {
    let mut newest: Vec<_> = pages.to_vec();
    newest.sort_by_key(|p| std::cmp::Reverse(p.2));
    out.history = newest.iter().map(|(url, title, time, _)| json!({ "url": url, "title": title, "time": time })).collect();
    let mut visits: HashMap<String, i64> = HashMap::new();
    for (url, _, _, n) in pages {
        if let Some(origin) = crate::store::origin(url) {
            *visits.entry(origin).or_default() += n.max(&1);
        }
    }
    let mut sites: Vec<_> = visits.into_iter().collect();
    sites.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    sites.truncate(crate::store::MAX_SITES);
    out.sites = sites
        .into_iter()
        .map(|(origin, n)| {
            let icon = icons.of(&origin).unwrap_or_default();
            json!({ "url": origin, "icon": icon, "visits": n })
        })
        .collect();
}

/// The picture closest to 32 px wide, as a data: URL (small ones only, as sites.json is read often).
fn data_url(pics: &[(i64, Vec<u8>)]) -> Option<String> {
    let (_, bytes) = pics.iter().filter(|p| p.1.len() <= 6_000).min_by_key(|p| (p.0 - 32).abs())?;
    Some(format!("data:{};base64,{}", mime(bytes)?, crate::store::base64(bytes)))
}

/// What kind of picture this is, if it's one.
pub(crate) fn mime(bytes: &[u8]) -> Option<&'static str> {
    Some(if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        "image/jpeg"
    } else if bytes.starts_with(&[0, 0, 1, 0]) {
        "image/x-icon"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else if bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml") {
        "image/svg+xml"
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/testdata").join(name)
    }

    /// Profiles made by src/testdata/make-browsers.py.
    #[test]
    fn imports_chromium() {
        let dir = fixture("chromium");
        assert_eq!(chromium_profile(&dir), Some(dir.join("Profile 1"))); // Local State's last used
        let got = chromium(&dir.join("Profile 1"), true, true).unwrap();
        let urls: Vec<_> = got.history.iter().map(|e| e["url"].as_str().unwrap()).collect();
        assert_eq!(urls, ["https://news.example/b", "https://news.example/a", "http://old.example/"]); // newest first, no hidden or chrome://
        assert_eq!(got.history[0]["time"], 1_700_000_000);
        assert_eq!(got.sites[0]["url"], "https://news.example/");
        assert_eq!(got.sites[0]["visits"], 7);
        assert!(got.sites[0]["icon"].as_str().unwrap().starts_with("data:image/png;base64,iVBOR"));
        assert_eq!(got.sites[1]["icon"], "");
        let marks: Vec<_> = got.bookmarks.iter().map(|b| (b["folder"].as_str().unwrap(), b["title"].as_str().unwrap())).collect();
        assert_eq!(marks, [("Bookmarks bar", "News"), ("Bookmarks bar/Work∕Play", "Docs"), ("Other bookmarks", "Later")]);
        let only = chromium(&dir.join("Profile 1"), false, true).unwrap();
        assert!(only.history.is_empty() && only.bookmarks[0]["icon"].as_str().unwrap().starts_with("data:image/png"), "bookmarks alone bring their icons");
    }

    #[test]
    fn imports_firefox() {
        let dir = fixture("firefox");
        let profile = firefox_profile(&dir).unwrap();
        assert!(profile.ends_with("Profiles/abc.default-release"));
        let got = firefox(&profile, true, true).unwrap();
        let urls: Vec<_> = got.history.iter().map(|e| e["url"].as_str().unwrap()).collect();
        assert_eq!(urls, ["https://mozilla.example/b", "https://mozilla.example/"]);
        assert_eq!(got.history[0]["time"], 1_700_000_100);
        assert_eq!((got.sites[0]["url"].as_str(), got.sites[0]["visits"].as_i64()), (Some("https://mozilla.example/"), Some(5)));
        assert!(got.sites[0]["icon"].as_str().unwrap().starts_with("data:image/png;base64,"));
        let marks: Vec<_> = got.bookmarks.iter().map(|b| (b["folder"].as_str().unwrap(), b["url"].as_str().unwrap())).collect();
        assert_eq!(marks, [("Bookmarks bar", "https://mozilla.example/"), ("Bookmarks bar/Reading", "https://mozilla.example/b"), ("Bookmarks menu", "https://unvisited.example/")]);
    }

    #[test]
    fn times_and_icons() {
        assert_eq!(from_1601(13_342_473_600_000_000), 1_698_000_000);
        assert_eq!(from_1601(-5), 0);
        assert_eq!(data_url(&[(16, b"\x89PNG16".to_vec()), (32, b"\x89PNG32".to_vec()), (64, b"\x89PNG64".to_vec())]), Some(format!("data:image/png;base64,{}", crate::store::base64(b"\x89PNG32"))));
        assert_eq!(data_url(&[(16, b"GIF89a".to_vec())]), None);
    }
}
