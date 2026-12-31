//! Bookmarks, in bookmarks.json: a tree of folders, like Chrome's. A bookmark is `{url, title, folder, time, icon}`
//! (no `icon` until one is known), where `folder` is a path like "Bookmarks bar/Work" ("" for the top level). A folder is an entry with no url, `{folder}`, so
//! an empty one stays. Folders come first, each followed by the ones inside it; bookmarks keep the order shown.
//! Then the bookmarks bar, the bookmarks panel and their menus (drawn by toolbar.html); nook://bookmarks is a page.
use crate::*;
use std::collections::{HashMap, HashSet};

pub fn is_folder(b: &Value) -> bool {
    b["url"].is_null()
}

/// The folder it's in, for a bookmark; its own path, for a folder.
fn path(b: &Value) -> &str {
    b["folder"].as_str().unwrap_or("")
}

fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() { name.to_string() } else { format!("{parent}/{name}") }
}

/// Whether `path` is `folder` or somewhere inside it.
fn within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

fn exists(list: &[Value], folder: &str) -> bool {
    folder.is_empty() || list.iter().any(|b| is_folder(b) && path(b) == folder)
}

pub fn toggle(list: &mut Vec<Value>, url: &str, title: &str, now: u64) -> bool {
    if let Some(i) = list.iter().position(|b| b["url"] == url) {
        list.remove(i);
        return false;
    }
    list.push(json!({ "url": url, "title": title, "folder": "", "time": now }));
    true
}

/// The page at `url` said what its icon is: for its bookmark, and for others of its site without one (they may lead to
/// this page: http or https, with or without www). `changed`: the page changed it after loading. True if anything did.
pub fn set_icon(list: &mut [Value], url: &str, icon: &str, changed: bool) -> bool {
    let site = |url: &str| store::host(url).map(|h| h.strip_prefix("www.").unwrap_or(h).to_string());
    let guess = |icon: &str| icon.ends_with("/favicon.ico"); // what icon.js says when a page names none (yet)
    let Some(here) = site(url).filter(|_| !icon.is_empty() && icon.len() <= store::MAX_HISTORY_ICON) else { return false };
    let mut any = false;
    for b in list.iter_mut().filter(|b| b["url"].as_str().and_then(site).as_ref() == Some(&here)) {
        let old = b["icon"].as_str();
        // One that changes later is often an unread count, so it only replaces a guess.
        let better = old.is_none_or(guess) || (b["url"] == url && !changed && !guess(icon));
        if better && old != Some(icon) {
            b["icon"] = icon.into();
            any = true;
        }
    }
    any
}

/// Adds imported bookmarks (same shape) that aren't bookmarked yet, under `folder` when Nook already has
/// some, so they don't mix with yours. Returns how many were added.
pub fn add(list: &mut Vec<Value>, new: Vec<Value>, folder: &str) -> usize {
    let prefix = if list.iter().all(is_folder) { String::new() } else { format!("{folder}/") };
    let before = list.len();
    for mut b in new {
        if list.iter().any(|old| old["url"] == b["url"]) {
            continue;
        }
        b["folder"] = format!("{prefix}{}", b["folder"].as_str().unwrap_or("")).trim_end_matches('/').into();
        list.push(b);
    }
    list.len() - before
}

/// Puts the list in the shape described above: an entry for every folder a bookmark or another folder is in, in tree
/// order. Run after every change, so a folder is known before its last bookmark goes.
pub fn tidy(list: &mut Vec<Value>) {
    let mut seen = HashSet::new();
    let mut inside: HashMap<String, Vec<String>> = HashMap::new();
    let mut add = |p: &str| {
        if !p.is_empty() && seen.insert(p.to_string()) {
            inside.entry(parent(p).to_string()).or_default().push(p.to_string());
        }
    };
    // Folders' own entries first: their order is the order shown.
    list.iter().filter(|b| is_folder(b)).for_each(|b| add(path(b)));
    for b in list.iter() {
        let mut p = path(b);
        while !p.is_empty() {
            add(p);
            p = parent(p);
        }
    }
    let mut folders = Vec::new();
    let mut next = vec![String::new()];
    while let Some(p) = next.pop() {
        next.extend(inside.remove(&p).unwrap_or_default().into_iter().rev());
        if !p.is_empty() {
            folders.push(json!({ "folder": p }));
        }
    }
    list.retain(|b| !is_folder(b));
    list.splice(0..0, folders);
}

/// A change made on nook://bookmarks, `{do, …}` (on a tidy list; tidy it after). False, and nothing changed, when it
/// can't be done: the page checks first, to say why.
pub fn edit(list: &mut Vec<Value>, v: &Value, now: u64) -> bool {
    let text = |key: &str| v[key].as_str().unwrap_or("");
    let clip = |s: &str| s.trim().chars().take(500).collect::<String>();
    match text("do") {
        // {was, url, title, folder}: changes the bookmark `was`, or adds one without it.
        "bookmark" => {
            let (was, url, folder) = (text("was"), text("url"), text("folder"));
            if !is_web(url) || !exists(list, folder) || (url != was && list.iter().any(|b| b["url"] == url)) {
                return false;
            }
            let i = list.iter().position(|b| b["url"] == was);
            if i.is_none() && !was.is_empty() {
                return false;
            }
            let title = Some(clip(text("title"))).filter(|t| !t.is_empty()).unwrap_or_else(|| url.to_string());
            let old = i.map(|i| list.remove(i));
            let time = old.as_ref().map_or(now.into(), |b| b["time"].clone());
            let mut new = json!({ "url": url, "title": title, "folder": folder, "time": time });
            if let Some(icon) = old.as_ref().filter(|b| b["url"] == url).and_then(|b| b["icon"].as_str()) {
                new["icon"] = icon.into();
            }
            // In another folder it goes last, like Chrome's.
            let at = i.filter(|_| old.is_some_and(|b| path(&b) == folder)).unwrap_or(list.len());
            list.insert(at, new);
            true
        }
        // {was, name, parent}: renames or moves the folder `was`, or makes one without it.
        "folder" => {
            let name = clip(&text("name").replace('/', "∕")); // "/" separates folders; imports do the same
            let (was, new) = (text("was"), join(text("parent"), &name));
            if name.is_empty() || !exists(list, text("parent")) {
                return false;
            }
            if !was.is_empty() {
                return rename(list, was, &new);
            }
            if exists(list, &new) {
                return false;
            }
            list.push(json!({ "folder": new }));
            true
        }
        // {url or folder, to, before}: into the folder `to`, in front of the bookmark or folder `before`, or last.
        "move" => {
            let (url, folder, to) = (text("url"), text("folder"), text("to"));
            let key = if url.is_empty() { "folder" } else { "url" };
            let moved = if url.is_empty() { join(to, folder.rsplit('/').next().unwrap_or("")) } else { url.to_string() };
            if !exists(list, to) || (url.is_empty() && !rename(list, folder, &moved)) {
                return false;
            }
            let find = |list: &[Value], what: &str| list.iter().position(|b| is_folder(b) == url.is_empty() && b[key] == what);
            let Some(i) = find(list, &moved) else { return false };
            let mut b = list.remove(i);
            if !url.is_empty() {
                b["folder"] = to.into();
            }
            let at = find(list, text("before")).unwrap_or(list.len());
            list.insert(at, b);
            true
        }
        // {url} or {folder}, with everything in it.
        "delete" => {
            let (before, url, folder) = (list.len(), text("url"), text("folder"));
            list.retain(|b| if folder.is_empty() { is_folder(b) || b["url"] != url } else { !within(path(b), folder) });
            list.len() < before
        }
        // {folder}: what's in it, by name; not what's in the folders inside it.
        "sort" => {
            let folder = text("folder");
            sort(list, |b| is_folder(b) && parent(path(b)) == folder, |b| path(b).to_lowercase());
            sort(list, |b| !is_folder(b) && path(b) == folder, |b| b["title"].as_str().unwrap_or("").to_lowercase());
            true
        }
        _ => false,
    }
}

/// Gives a folder a new path, and everything in it.
fn rename(list: &mut [Value], was: &str, new: &str) -> bool {
    if new == was {
        return exists(list, was);
    }
    if was.is_empty() || !exists(list, was) || exists(list, new) || within(new, was) {
        return false;
    }
    for b in list.iter_mut().filter(|b| within(path(b), was)) {
        b["folder"] = format!("{new}{}", &path(b)[was.len()..]).into();
    }
    true
}

/// Sorts the entries `which` picks among the places they have now.
fn sort(list: &mut [Value], which: impl Fn(&Value) -> bool, by: impl Fn(&Value) -> String) {
    let places: Vec<usize> = (0..list.len()).filter(|&i| which(&list[i])).collect();
    let mut sorted: Vec<Value> = places.iter().map(|&i| list[i].clone()).collect();
    sorted.sort_by_cached_key(by);
    for (i, b) in places.into_iter().zip(sorted) {
        list[i] = b;
    }
}

/// A (tidy) list as the bookmarks file every browser imports.
pub fn to_html(list: &[Value]) -> String {
    let text = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    fn folder(list: &[Value], at: &str, indent: &str, out: &mut String, text: &dyn Fn(&str) -> String) {
        let inner = format!("{indent}    ");
        *out += &format!("{indent}<DL><p>\n");
        for f in list.iter().filter(|b| is_folder(b) && !path(b).is_empty() && parent(path(b)) == at).map(path) {
            let bar = if f == "Bookmarks bar" { " PERSONAL_TOOLBAR_FOLDER=\"true\"" } else { "" };
            *out += &format!("{inner}<DT><H3{bar}>{}</H3>\n", text(&f.rsplit('/').next().unwrap_or("").replace('∕', "/")));
            folder(list, f, &inner, out, text);
        }
        for b in list.iter().filter(|b| !is_folder(b) && path(b) == at) {
            let of = |key: &str| text(b[key].as_str().unwrap_or(""));
            let icon = Some(of("icon")).filter(|i| i.starts_with("data:image/")).map_or(String::new(), |i| format!(" ICON=\"{i}\""));
            *out += &format!("{inner}<DT><A HREF=\"{}\" ADD_DATE=\"{}\"{icon}>{}</A>\n", of("url"), b["time"].as_u64().unwrap_or(0), of("title"));
        }
        *out += &format!("{indent}</DL><p>\n");
    }
    let mut out = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n");
    folder(list, "", "", &mut out, &text);
    out
}

/// Nothing to put on the bookmarks bar: no bookmarks or folders, besides the empty folder other browsers' bars are
/// imported to (BAR in toolbar.js).
pub fn bar_empty(list: &[Value]) -> bool {
    list.iter().all(|b| is_folder(b) && path(b) == "Bookmarks bar")
}

/// The bookmarks bar's row, under the address row; must match BAR_H in toolbar.css.
const BAR_H: u32 = 34;
const PANEL_W: u32 = 320; // the bookmarks panel and a folder's list
const EDIT_FIELD: u32 = 64; // the edit card: each field, and its buttons (.bm in toolbar.css)
const EDIT_BUTTONS: u32 = 48;

impl Win {
    /// Whether the bookmarks bar is showing: it's on, and there's something on it.
    pub(crate) fn has_bar(&self) -> bool {
        !self.bar_empty && self.bar_on()
    }

    /// Settings › Appearance › Bookmarks bar, for the tab on screen.
    pub(crate) fn bar_on(&self) -> bool {
        match self.bar_when.as_str() {
            "newtab" => self.tabs.get(self.active).is_some_and(|t| internal(&t.url()) == Some("newtab")),
            when => when == "always",
        }
    }

    /// Where the sidebar and the pages start: under the toolbar (rows()) and the bookmarks bar.
    pub(crate) fn top(&self) -> u32 {
        if self.full { 0 } else { self.rows() + if self.has_bar() { BAR_H } else { 0 } }
    }

    pub(crate) fn set_bar(&mut self, s: &Shared) -> wry::Result<()> {
        self.bar_when = s.settings.bookmarks_bar.clone();
        self.bar_empty = bar_empty(&s.bookmarks);
        self.hide_overlay()?;
        self.layout()?;
        self.render(s)
    }

    /// Gives the toolbar (the bar) and the overlay (the panel and menus) the bookmarks, with their sites' icons.
    pub(crate) fn show_bookmarks(&self, s: &Shared) -> wry::Result<()> {
        let mut icons = site_icons();
        let used: HashSet<String> = s.bookmarks.iter().filter_map(|b| store::origin(b["url"].as_str()?)).collect();
        icons.retain(|origin, _| used.contains(origin));
        let script = format!("marks({}, {})", Value::Array(s.bookmarks.clone()), Value::Object(icons));
        self.bar.evaluate_script(&script)?;
        self.overlay.evaluate_script(&script)
    }

    /// Where cards from the bar go: under it, or under the address row without it.
    fn under_bar(&self) -> u32 {
        if self.has_bar() { self.top() - 4 } else { self.rows() - 6 }
    }

    /// The bookmarks, as toolbar.js's marksCard draws them: all of them with a search field (`{right}`: its button's
    /// right end), one folder of the bar (`{folder, x}`), or the ones the bar has no room for (`{more, x}`).
    fn bookmarks_card(&mut self, v: Value) -> wry::Result<()> {
        let at = |key: &str| v[key].as_u64().unwrap_or(0) as u32;
        let (x, y, origin) = match v["right"].as_u64() {
            Some(_) => ((at("right") + 8).saturating_sub(PANEL_W), self.rows() - 6, "top right"),
            None => (at("x").saturating_sub(4), self.under_bar(), "top left"),
        };
        // It says how tall it is once it's drawn ("marks-h").
        let folder = v["folder"].as_str().map(|f| format!("f{f}"));
        self.menu(Overlay::Menu, json!({ "items": [], "marks": v, "h": MENU_ROW, "origin": origin }), x, y, PANEL_W)?;
        folder.map_or(Ok(()), |f| self.hold(&f))
    }

    /// The right-click menu of a bookmark (`{url, x, y}`), a folder (`{folder, x, y}`) or the bar itself (`{x, y}`).
    /// `over`: it's one in the panel, which stays open under the menu.
    fn bookmarks_menu(&mut self, s: &Shared, v: &Value, undo: bool) -> wry::Result<()> {
        let at = |key: &str| v[key].as_f64().unwrap_or(0.0).max(0.0) as u32;
        let (x, y) = (at("x"), at("y"));
        let item = |icon: &str, label: &str, cmd: String| json!({ "icon": icon, "label": label, "cmd": cmd });
        let edit = |what: Value| format!("marks-edit:{what}");
        let sep = json!({ "sep": true });
        let mut items = Vec::new();
        let inside = if let Some(url) = v["url"].as_str() {
            items.extend([
                item("external", "Open in new tab", format!("open:{url}")),
                json!({ "icon": "copy", "label": "Copy address", "cmd": "menu-close", "copy": url }),
                sep.clone(),
                item("edit", "Edit…", edit(json!({ "url": url, "x": x }))),
                item("close", "Delete", format!("bookmark-edit:{}", json!({ "do": "delete", "url": url }))),
                sep.clone(),
            ]);
            s.bookmarks.iter().find(|b| b["url"] == url).map_or("", path)
        } else if let Some(folder) = v["folder"].as_str() {
            items.extend([
                item("edit", "Edit…", edit(json!({ "folder": folder, "x": x }))),
                item("close", "Delete", format!("bookmark-edit:{}", json!({ "do": "delete", "folder": folder }))),
                item("down", "Sort by name", format!("bookmark-edit:{}", json!({ "do": "sort", "folder": folder }))),
                sep.clone(),
            ]);
            folder
        } else {
            ""
        };
        items.extend([
            item("plus", "Add bookmark…", edit(json!({ "add": inside, "x": x }))),
            item("folder", "New folder…", edit(json!({ "new": inside, "x": x }))),
        ]);
        if undo {
            items.push(item("back", "Undo last change", "bookmark-undo".into()));
        }
        let m = if cfg!(target_os = "macos") { "⌘⇧" } else { "Ctrl+Shift+" };
        let mut bar = item("window", if self.bar_on() { "Hide bookmarks bar" } else { "Show bookmarks bar" }, "marks-bar".into());
        bar["kbd"] = format!("{m}B").into();
        items.extend([sep, item("bookmarks", "Manage bookmarks", "bookmarks".into()), bar]);
        if v["over"] == true && self.overlay_mode == Overlay::Menu {
            return self.menu_over(items, x, y, 270);
        }
        self.menu(Overlay::Menu, json!({ "items": items }), x, y, 270)?;
        match (v["url"].as_str(), v["folder"].as_str()) {
            (Some(url), _) => self.hold(&format!("u{url}")),
            (_, Some(folder)) => self.hold(&format!("f{folder}")),
            _ => Ok(()),
        }
    }

    /// The card to edit a bookmark (`{url}`) or folder (`{folder}`), or to add one in a folder (`{add}`, `{new}`).
    fn bookmarks_edit(&mut self, v: Value) -> wry::Result<()> {
        let (title, fields) = if v["url"].is_string() {
            ("Edit bookmark", 3)
        } else if v["add"].is_string() {
            ("Add bookmark", 3)
        } else if v["folder"].is_string() {
            ("Edit folder", 2)
        } else {
            ("New folder", 2)
        };
        let (x, y) = (v["x"].as_u64().unwrap_or(0) as u32, self.under_bar());
        let spec = json!({ "title": title, "close": true, "items": [], "markedit": v, "h": fields * EDIT_FIELD + EDIT_BUTTONS });
        self.menu(Overlay::Menu, spec, x, y, PANEL_W)
    }
}

impl App {
    /// The bookmarks bar's, panel's and menus' commands. True when it was one.
    pub(crate) fn bookmark_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        let v = || serde_json::from_str::<Value>(arg).unwrap_or_default();
        match cmd {
            "marks-card" => self.wins[w].bookmarks_card(v())?,
            "marks-h" => {
                let (rows, shown) = arg.split_once(',').unwrap_or((arg, arg));
                self.wins[w].resize_menu(rows.parse().unwrap_or(0), shown.parse().unwrap_or(0))?;
            }
            "marks-menu" => self.wins[w].bookmarks_menu(&self.s, &v(), self.bookmarks_before.is_some())?,
            "marks-edit" => self.wins[w].bookmarks_edit(v())?,
            "bookmark-edit" | "bookmark-undo" => {
                // From the panel's own right-click menu: only that closes, and the panel shows the change (marks()).
                if self.wins[w].over_panel {
                    self.wins[w].overlay.evaluate_script("closeOver()")?;
                } else {
                    self.wins[w].close_menu()?;
                }
                self.internal_message(w, 0, cmd, arg)?; // as nook://bookmarks sends them (the tab isn't used)
            }
            // Ctrl+Shift+B, and the menu: for every window, like Chrome's.
            "marks-bar" => {
                self.s.settings.bookmarks_bar = if self.wins[w].bar_on() { "never" } else { "always" }.into();
                self.s.save_settings();
                self.wins.iter_mut().try_for_each(|win| win.set_bar(&self.s))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons() {
        let mut l = vec![json!({ "folder": "F" }), json!({ "url": "https://a.com/x", "folder": "F" }), json!({ "url": "http://www.a.com/", "folder": "" }), json!({ "url": "https://b.com/", "folder": "" })];
        let got = |l: &[Value]| l[1..].iter().map(|b| b["icon"].as_str().unwrap_or("-").to_string()).collect::<Vec<_>>();
        assert!(set_icon(&mut l, "https://a.com/x", "https://a.com/favicon.ico", false));
        assert_eq!(got(&l), ["https://a.com/favicon.ico", "https://a.com/favicon.ico", "-"], "its whole site, no other");
        assert!(set_icon(&mut l, "https://a.com/x", "https://a.com/x.png", true), "a late icon replaces the guess");
        assert!(!set_icon(&mut l, "https://a.com/x", "https://a.com/favicon.ico", false), "the guess doesn't come back");
        assert!(!set_icon(&mut l, "https://a.com/x", "https://a.com/3-unread.png", true));
        assert!(set_icon(&mut l, "https://a.com/x", "https://a.com/new.png", false), "a new one on the next visit");
        assert_eq!(got(&l), ["https://a.com/new.png", "https://a.com/x.png", "-"]);
        let v = json!({ "do": "bookmark", "was": "https://a.com/x", "url": "https://a.com/x", "title": "X", "folder": "" });
        assert!(edit(&mut l, &v, 0) && l.iter().any(|b| b["title"] == "X" && b["icon"] == "https://a.com/new.png"), "an edit keeps it");
        assert!(!set_icon(&mut l, "https://b.com/", &"x".repeat(9_000), false), "not huge ones");
    }

    fn mark(url: &str, folder: &str) -> Value {
        json!({ "url": format!("https://{url}/"), "title": url, "folder": folder, "time": 1 })
    }

    #[test]
    fn exported_as_a_bookmarks_file() {
        let mut l = vec![mark("a", "Bookmarks bar/Q&A"), mark("b", ""), json!({ "url": "https://c/?x=\"1\"&y", "title": "<C>", "folder": "Bookmarks bar", "time": 2, "icon": "data:image/png;base64,AA" })];
        tidy(&mut l);
        let html = to_html(&l);
        let lines: Vec<&str> = html.lines().skip(4).map(str::trim).collect();
        assert_eq!(lines, [
            "<DL><p>",
            "<DT><H3 PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>",
            "<DL><p>",
            "<DT><H3>Q&amp;A</H3>",
            "<DL><p>",
            "<DT><A HREF=\"https://a/\" ADD_DATE=\"1\">a</A>",
            "</DL><p>",
            "<DT><A HREF=\"https://c/?x=&quot;1&quot;&amp;y\" ADD_DATE=\"2\" ICON=\"data:image/png;base64,AA\">&lt;C&gt;</A>",
            "</DL><p>",
            "<DT><A HREF=\"https://b/\" ADD_DATE=\"1\">b</A>",
            "</DL><p>",
        ]);
    }

    /// "folder/" for folders, "folder:title" for bookmarks, in order.
    fn shape(list: &[Value]) -> Vec<String> {
        list.iter().map(|b| if is_folder(b) { format!("{}/", path(b)) } else { format!("{}:{}", path(b), b["title"].as_str().unwrap()) }).collect()
    }

    fn done(list: &mut Vec<Value>, op: Value) -> Vec<String> {
        assert!(edit(list, &op, 9), "{op}");
        tidy(list);
        shape(list)
    }

    #[test]
    fn toggling_and_importing() {
        let mut marks = Vec::new();
        assert!(toggle(&mut marks, "https://a/", "A", 1));
        let imported = vec![json!({ "url": "https://a/", "title": "A", "folder": "Bookmarks bar", "time": 0 }), json!({ "url": "https://n/", "title": "N", "folder": "", "time": 0 })];
        assert_eq!(add(&mut marks, imported.clone(), "Imported from Brave"), 1);
        assert_eq!(marks[1]["folder"], "Imported from Brave");
        assert!(!toggle(&mut marks, "https://a/", "A", 2));
        let mut fresh = Vec::new();
        assert_eq!(add(&mut fresh, imported, "Imported from Brave"), 2);
        assert_eq!(fresh[0]["folder"], "Bookmarks bar"); // nothing to keep apart from
    }

    #[test]
    fn the_bar_hides_only_with_nothing_on_it() {
        let bar = json!({ "folder": "Bookmarks bar" });
        assert!(bar_empty(&[]) && bar_empty(&[bar.clone()]));
        for other in [mark("x", ""), mark("x", "Bookmarks bar"), json!({ "folder": "Work" }), json!({ "folder": "Bookmarks bar/Work" })] {
            assert!(!bar_empty(&[bar.clone(), other]));
        }
    }

    #[test]
    fn folders_come_from_paths_and_stay_when_empty() {
        // As 0.1.2 saved them: no entries for folders.
        let mut list = vec![mark("x", "Bar/Work/Docs"), mark("y", ""), mark("z", "Other"), mark("w", "Bar")];
        tidy(&mut list);
        let tree = ["Bar/", "Bar/Work/", "Bar/Work/Docs/", "Other/", "Bar/Work/Docs:x", ":y", "Other:z", "Bar:w"];
        assert_eq!(shape(&list), tree);
        tidy(&mut list);
        assert_eq!(shape(&list), tree, "tidying again changes nothing");
        assert_eq!(done(&mut list, json!({ "do": "delete", "url": "https://x/" })), ["Bar/", "Bar/Work/", "Bar/Work/Docs/", "Other/", ":y", "Other:z", "Bar:w"]);
    }

    #[test]
    fn folders_nest_move_and_rename() {
        let mut list = vec![mark("x", "A/B"), mark("y", "AB")];
        tidy(&mut list);
        assert_eq!(done(&mut list, json!({ "do": "folder", "name": " C/D ", "parent": "A/B" })), ["A/", "A/B/", "A/B/C∕D/", "AB/", "A/B:x", "AB:y"]);
        // "AB" starts like "A" but isn't in it.
        assert_eq!(done(&mut list, json!({ "do": "folder", "was": "A", "name": "Z", "parent": "" })), ["Z/", "Z/B/", "Z/B/C∕D/", "AB/", "Z/B:x", "AB:y"]);
        assert_eq!(done(&mut list, json!({ "do": "move", "folder": "Z/B", "to": "" })), ["Z/", "AB/", "B/", "B/C∕D/", "B:x", "AB:y"]);
        assert_eq!(done(&mut list, json!({ "do": "move", "folder": "B", "to": "", "before": "Z" })), ["B/", "B/C∕D/", "Z/", "AB/", "B:x", "AB:y"]);
        let before = list.clone();
        for op in [
            json!({ "do": "move", "folder": "B", "to": "B/C∕D" }), // into itself
            json!({ "do": "folder", "was": "B", "name": "Z", "parent": "" }), // taken: would mix the two
            json!({ "do": "folder", "name": "AB", "parent": "" }),
            json!({ "do": "folder", "name": " ", "parent": "" }),
            json!({ "do": "folder", "name": "N", "parent": "gone" }),
            json!({ "do": "move", "folder": "", "to": "Z" }),
            json!({ "do": "move", "url": "https://gone/", "to": "Z" }),
            json!({ "do": "delete", "folder": "gone" }),
            json!({ "do": "delete" }),
        ] {
            assert!(!edit(&mut list, &op, 9), "{op}");
            assert_eq!(list, before, "{op}");
        }
        assert_eq!(done(&mut list, json!({ "do": "delete", "folder": "B" })), ["Z/", "AB/", "AB:y"]);
    }

    #[test]
    fn bookmarks_move_change_and_sort() {
        let mut list = vec![mark("c", "F"), mark("a", "F"), mark("B", "F"), mark("t", "")];
        tidy(&mut list);
        assert_eq!(done(&mut list, json!({ "do": "sort", "folder": "F" })), ["F/", "F:a", "F:B", "F:c", ":t"]);
        assert_eq!(done(&mut list, json!({ "do": "move", "url": "https://c/", "to": "F", "before": "https://a/" })), ["F/", "F:c", "F:a", "F:B", ":t"]);
        assert_eq!(done(&mut list, json!({ "do": "move", "url": "https://c/", "to": "" })), ["F/", "F:a", "F:B", ":t", ":c"]);
        assert_eq!(done(&mut list, json!({ "do": "bookmark", "was": "https://a/", "url": "https://a2/", "title": "a2", "folder": "F" })), ["F/", "F:a2", "F:B", ":t", ":c"]);
        assert_eq!(list[1]["time"], 1, "keeps when it was added");
        assert_eq!(done(&mut list, json!({ "do": "bookmark", "url": "https://n/", "title": "", "folder": "F" })).last().unwrap(), "F:https://n/");
        for url in ["javascript:alert(1)", "https://t/"] {
            assert!(!edit(&mut list, &json!({ "do": "bookmark", "was": "https://n/", "url": url, "folder": "" }), 9), "{url}: not a site, or bookmarked already");
        }
    }
}
