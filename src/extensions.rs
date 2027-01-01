//! Browser extensions (Windows: WebView2 runs Chrome's; the other engines have none Nook can use). They come from their
//! makers' releases on GitHub (CATALOG), or from a .zip or .crx file, or from Google's store when you press the
//! address bar's button on an extension's page there. Its terms don't allow fetching by a program on its own, so nothing
//! from there is ever fetched without a click: no updates by themselves.
//! Each is unpacked into extensions/<key>-<time>/ next to settings.json, shown with what it may do, and given to the tabs'
//! profile once you agree. They can't reach Nook's own pages (pages.rs) nor its toolbar (window.rs's apart()), and private
//! windows have a profile without any.
//!
//! WebView2 runs them but shows nothing of them: the toolbar has their buttons, and a pop-up is a webview of its own.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]
use crate::*;
use sha2::{Digest, Sha256};
use std::path::{Component, Path};
use std::sync::atomic::Ordering;

/// What Nook can get by itself: its key, name, what it does, the repository, how its releases' tags start, and how the
/// file for Chrome starts and ends.
const CATALOG: &[(&str, &str, &str, &str, &str, &str, &str)] = &[
    ("darkreader", "Dark Reader", "A dark look for every website, with brightness and contrast to set", "darkreader/darkreader", "v", "darkreader-chrome-mv3", ".zip"),
    ("ubol", "uBlock Origin Lite", "Blocks ads and trackers with its own lists, on top of Shields", "uBlockOrigin/uBOL-home", "", "uBOLite_", ".chromium.zip"),
    ("bitwarden", "Bitwarden", "Fills in the passwords from your Bitwarden account", "bitwarden/clients", "browser-v", "oss-dist-chrome-", ".zip"),
    ("sponsorblock", "SponsorBlock", "Skips sponsors, intros and reminders to subscribe in YouTube videos", "ajayyy/SponsorBlock", "", "ChromeExtension.zip", ""),
    ("stylus", "Stylus", "Gives websites another look, with styles people share or your own", "openstyles/stylus", "v", "stylus-chrome-mv3-", ".zip"),
    ("dislike", "Return YouTube Dislike", "Shows how many people disliked a video", "Anarios/return-youtube-dislike", "v", "return-youtube-dislike-chrome-", ".zip"),
];

/// Tells a pop-up, and the extension's worker, which tab you're on (see the file).
const TABS_JS: Script = script!("js/exttabs.js");
/// How big a pop-up wants to be, and when it's done.
const POPUP_JS: Script = script!("js/extpopup.js");
const CLICK_JS: Script = script!("js/extclick.js");

const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Shared::extensions.
#[derive(Default)]
pub(crate) struct Extensions {
    /// extensions.json: {key, id, name, version, tag, about, icon, popup, click, wide, options, sites, access, folder, on,
    /// shown, update, checked}. click: it has a button but no pop-up; wide: and only asked for the page you click it on.
    /// tag: only from GitHub; checked: only from the store, when it was last got from there (seconds).
    list: Vec<Value>,
    /// Unpacked, waiting for your yes in Settings › Extensions.
    pending: Option<Value>,
    /// You said yes, and the toolbars are on their way out of its reach first (Win::rebuild).
    waiting: Vec<Value>,
    /// Given to the engine, which hasn't said yes yet.
    loading: Vec<Value>,
    /// The key of the one being fetched.
    busy: Option<String>,
    error: Option<String>,
    /// Good news for the page, where an error would be.
    note: Option<String>,
    checked: Option<Instant>,
    /// extensions_start() has been.
    started: bool,
}

pub(crate) enum Event {
    /// Downloaded and unpacked; `true`: an update nobody asked for just now. None: there's nothing newer.
    Fetched(String, bool, Result<Option<Value>, String>),
    /// The engine took it (its id), or not.
    Loaded(String, Result<String, String>),
    /// The engine lost it: its data was deleted.
    Gone(String),
    /// From this window's pop-up with this number (POPUP_JS), which is any extension's page: only sizes, "close" and "done".
    Popup(WindowId, u32, String),
    /// It opened a page, or was about to go there.
    Link(WindowId, String),
}

/// A window's open pop-up.
pub(crate) struct Popup {
    view: WebView,
    /// So what the one before it still says isn't taken for its own.
    n: u32,
    /// Its button's right edge.
    right: u32,
}

impl Extensions {
    pub(crate) fn load() -> Self {
        let list = store::saved_list("extensions.json");
        // The folder too: the engine may still have one that the list has lost.
        APART.store(!list.is_empty() || root().and_then(|r| std::fs::read_dir(r).ok()).is_some_and(|mut d| d.next().is_some()), Ordering::Relaxed);
        Extensions { list, ..Default::default() }
    }

    fn save(&self) {
        if let Some(path) = store::file("extensions.json") {
            store::write(&path, &Value::Array(self.list.clone()));
        }
    }

    fn find(&self, key: &str) -> Option<&Value> {
        self.list.iter().find(|e| e["key"] == key)
    }

    /// The toolbar's buttons.
    fn buttons(&self) -> Value {
        let shown = self.list.iter().filter(|e| e["on"] == true && e["shown"] == true && has_button(e) && e["id"].is_string());
        shown.map(|e| json!({ "id": e["id"], "name": e["name"], "icon": e["icon"], "popup": e["popup"] != "" })).collect()
    }

    fn to_page(&self) -> Value {
        let catalog: Vec<_> = CATALOG.iter().filter(|c| self.find(c.0).is_none()).map(|c| json!({ "key": c.0, "name": c.1, "about": c.2, "repo": c.3 })).collect();
        json!({ "list": self.list, "catalog": catalog, "pending": self.pending, "busy": self.busy, "error": self.error, "note": self.note })
    }

    /// The address bar's button on the store's page of an extension.
    pub(crate) fn store_button(&self, url: &str) -> Option<&'static str> {
        let id = store_id(url).filter(|_| cfg!(target_os = "windows"))?;
        Some(if self.list.iter().any(|e| e["id"] == id) { "added" } else if self.busy.is_some() { "busy" } else { "add" })
    }
}

/// Whether clicking it does something: it opens its pop-up, or acts on the page.
fn has_button(e: &Value) -> bool {
    e["popup"] != "" || e["click"] == true
}

/// The extension whose page in Google's store this is.
fn store_id(url: &str) -> Option<&str> {
    let path = url.strip_prefix("https://chromewebstore.google.com/detail/")?.split(['?', '#']).next()?;
    path.split('/').take(2).find(|id| is_id(id))
}

fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn root() -> Option<PathBuf> {
    store::file("extensions")
}

/// `path` from a manifest, as a file in `dir` and nowhere else.
fn inside(dir: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path.split(['?', '#']).next()?.trim_start_matches('/'));
    (path.components().next().is_some() && path.components().all(|c| matches!(c, Component::Normal(_)))).then(|| dir.join(path))
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(std::fs::read_to_string(path).ok()?.trim_start_matches('\u{feff}')).ok()
}

/// The sites it may read and change (`["*"]`: all of them), and what else it may do, in words.
fn access(manifest: &Value) -> (Vec<String>, Vec<String>) {
    let texts = |v: &Value| v.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>();
    let permissions = texts(&manifest["permissions"]);
    let host = |p: String| p.split_once("://").map_or("", |p| p.1).split('/').next().unwrap_or("").trim_start_matches("*.").to_string();
    let scripts = manifest["content_scripts"].as_array().into_iter().flatten().flat_map(|c| texts(&c["matches"]));
    let mut sites: Vec<_> = texts(&manifest["host_permissions"]).into_iter().chain(scripts).map(host).collect();
    sites.sort();
    sites.dedup();
    if sites.iter().any(|h| !h.contains('.') && h != "localhost") {
        sites = vec!["*".into()]; // "<all_urls>", "*://*/*", "file:///*", "*://*.com/*"
    }
    const WORDS: &[(&[&str], &str)] = &[
        (&["debugger"], "Take full control of websites"),
        (&["tabs", "webNavigation", "history", "topSites"], "See the pages you visit"),
        (&["cookies"], "Read cookies, which keep you signed in"),
        (&["proxy", "vpnProvider"], "Send your traffic through another server"),
        (&["nativeMessaging"], "Talk to programs on your computer"),
        (&["downloads", "downloads.open"], "Manage your downloads"),
        (&["bookmarks"], "Read and change bookmarks"),
        (&["clipboardRead"], "Read what you copy"),
        (&["geolocation"], "Know where you are"),
        (&["management"], "Manage your other extensions"),
        (&["privacy", "contentSettings", "browsingData"], "Change privacy settings and delete browsing data"),
        (&["desktopCapture", "tabCapture", "pageCapture"], "Capture what's on your screen"),
        (&["notifications"], "Show notifications"),
    ];
    (sites, WORDS.iter().filter(|w| w.0.iter().any(|p| permissions.iter().any(|x| x == p))).map(|w| w.1.to_string()).collect())
}

/// `new` may do nothing that wasn't agreed to for `old`.
fn agreed(old: &Value, new: &Value) -> bool {
    let within = |what: &str| new[what].as_array().is_some_and(|n| old[what].as_array().is_some_and(|o| n.iter().all(|x| o.contains(x))));
    within("access") && (old["sites"] == json!(["*"]) || within("sites"))
}

/// Readies the extension unpacked in `dir` for the engine, and says what it is. No `key`: it's from a file.
/// `public`: the store's key for it, which gives it the id it has there.
fn prepare(dir: &Path, key: Option<&str>, public: Option<String>) -> Result<Value, String> {
    let path = dir.join("manifest.json");
    let mut manifest = read_json(&path).filter(Value::is_object).ok_or("This isn’t a browser extension: it has no manifest.json that Nook can read.")?;
    if manifest["manifest_version"] != 3 {
        return Err("This extension is made for older browsers (Manifest V2), which no longer run it. Look for a newer version.".into());
    }
    if manifest["theme"].is_object() {
        return Err("This is a theme for Chrome, not an extension. Nook’s own look is in Settings › Appearance.".into());
    }
    // "__MSG_name__": a text in its own language files.
    let messages = manifest["default_locale"].as_str().and_then(|l| inside(dir, &format!("_locales/{l}/messages.json"))).and_then(|p| read_json(&p)).unwrap_or(Value::Null);
    let text = |v: &Value| {
        let text = v.as_str().unwrap_or("").trim();
        let found = text.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")).and_then(|name| messages.as_object()?.iter().find(|m| m.0.eq_ignore_ascii_case(name))?.1["message"].as_str());
        found.unwrap_or(text).chars().filter(|c| !c.is_control()).take(200).collect::<String>()
    };
    let name = text(&manifest["name"]);
    if name.is_empty() {
        return Err("This extension has no name.".into());
    }
    // The same one again, by its name, replaces the one it was.
    let from_file = || format!("file-{}", Sha256::digest(name.as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
    let own_key = key.is_some() && manifest["key"].is_string();
    let key = key.map_or_else(from_file, String::from);
    let icons = [&manifest["icons"], &manifest["action"]["default_icon"]].into_iter().find_map(Value::as_object);
    let mut sizes: Vec<_> = icons.into_iter().flatten().filter_map(|(size, path)| Some((size.parse::<u32>().ok()?, path.as_str()?))).collect();
    sizes.sort();
    let icon = sizes.iter().find(|i| i.0 >= 32).or(sizes.last()).and_then(|i| inside(dir, i.1)).and_then(|p| {
        let kind = match p.extension()?.to_str()?.to_ascii_lowercase().as_str() { "svg" => "svg+xml", "jpg" | "jpeg" => "jpeg", "webp" => "webp", _ => "png" };
        Some(format!("data:image/{kind};base64,{}", store::base64(&std::fs::read(p).ok()?)))
    });
    let page = |v: &Value| v.as_str().map_or("", |p| p.trim_start_matches('/')).to_string();
    let popup = page(&manifest["action"]["default_popup"]);
    let click = popup.is_empty() && manifest["action"].is_object() && manifest["background"]["service_worker"].is_string();
    let (mut sites, access) = access(&manifest);
    // The engine opens the page you're on to it only for a click on a button of its own, which it doesn't have here. So it
    // gets them all, once you agree (Settings › Extensions says why).
    let wide = click && sites != ["*"] && manifest["permissions"].as_array().is_some_and(|p| p.iter().any(|p| p == "activeTab"));
    if wide {
        sites = vec!["*".into()];
        manifest["host_permissions"] = json!(["<all_urls>"]);
    }
    let item = json!({
        "key": key, "name": name, "version": text(&manifest["version"]), "about": text(&manifest["description"]),
        "icon": icon.filter(|i| valid_icon(i)).unwrap_or_default(), "popup": popup, "click": click, "wide": wide,
        "options": page(if manifest["options_ui"]["page"].is_string() { &manifest["options_ui"]["page"] } else { &manifest["options_page"] }),
        "sites": sites, "access": access, "folder": dir, "on": true, "shown": true,
    });
    // Its worker asks for the tab you're on too.
    if let Some(worker) = manifest["background"]["service_worker"].as_str().and_then(|p| inside(dir, p)) {
        let script = std::fs::read_to_string(&worker).map_err(|e| e.to_string())?;
        let strict = if script.trim_start().starts_with(['"', '\'']) { "'use strict';" } else { "" }; // the first statement, or it doesn't count
        std::fs::write(&worker, format!("{strict}{TABS_JS}\n{script}")).map_err(|e| e.to_string())?;
    }
    // Its id comes from this, so it keeps its data when an update brings it to another folder. A file's own could be another
    // extension's, and take over that one's data: only those Nook got itself may have one.
    if let Some(public) = public {
        manifest["key"] = public.into();
    } else if !own_key {
        manifest["key"] = store::base64(format!("nook:{key}").as_bytes()).into();
    }
    manifest.as_object_mut().map(|m| m.remove("update_url")); // Nook sees to that
    std::fs::write(&path, manifest.to_string()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(dir.join("_metadata")); // the store's checksums: the engine refuses the folder
    Ok(item)
}

/// The fields with this number in a .crx file's header (Protocol Buffers; all of its fields are bytes). None: it's damaged.
fn fields(mut b: &[u8], want: u64) -> Option<Vec<&[u8]>> {
    fn number(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0;
        for shift in (0..63).step_by(7) {
            let (&first, rest) = b.split_first()?;
            *b = rest;
            n |= u64::from(first & 127) << shift;
            if first < 128 {
                return Some(n);
            }
        }
        None
    }
    let mut out = Vec::new();
    while !b.is_empty() {
        let tag = number(&mut b)?;
        let size = usize::try_from(number(&mut b).filter(|_| tag & 7 == 2)?).ok()?;
        let (field, rest) = b.split_at_checked(size)?;
        b = rest;
        if tag >> 3 == want {
            out.push(field);
        }
    }
    Some(out)
}

/// The public key a .crx file is signed with whose id is `id`: an id is the start of its key's SHA-256, in letters.
/// shortcut: the signature itself isn't checked, as the file comes from Google over https; do it if it ever comes another way.
fn public_key(crx: &[u8], id: &str) -> Option<String> {
    let size = u32::from_le_bytes(crx.get(8..12)?.try_into().ok()?) as usize;
    let header = crx.get(12..)?.get(..size)?;
    let keys = fields(header, 2)?.into_iter().filter_map(|proof| fields(proof, 1)?.first().copied());
    let id_of = |key: &[u8]| Sha256::digest(key).iter().take(16).flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect::<String>();
    keys.into_iter().find(|key| id_of(key) == id).map(store::base64)
}

/// Unpacks a .zip or .crx (a zip after a signature, which says nothing here: you picked the file) with Windows' own tar.
fn unpack(file: &Path, key: Option<&str>) -> Result<Value, String> {
    let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
    let start = if bytes.starts_with(b"Cr24\x03") { bytes.get(8..12).map_or(0, |n| 12 + u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize) } else { 0 };
    let zip = bytes.get(start..).filter(|z| z.starts_with(b"PK")).ok_or("This isn’t a .zip or .crx file.")?;
    let public = match key.and_then(|k| k.strip_prefix("store-")) {
        Some(id) => Some(public_key(&bytes, id).ok_or("The store sent another extension than this one, so Nook didn’t add it.")?),
        None => None,
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis());
    let dir = root().ok_or("Nook has no folder for its data.")?.join(format!("{}-{now}", key.unwrap_or("file")));
    let packed = dir.with_extension("zip");
    let result = (|| {
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&packed, zip)).map_err(|e| e.to_string())?;
        // It leaves out files that would land outside the folder.
        #[allow(unused_mut)]
        let mut tar = system("tar");
        #[cfg(target_os = "windows")]
        std::os::windows::process::CommandExt::creation_flags(&mut tar, 0x0800_0000); // CREATE_NO_WINDOW
        let done = tar.arg("-xf").arg(&packed).arg("-C").arg(&dir).status().map_err(|e| format!("Couldn’t unpack it: {e}"))?;
        if !done.success() {
            return Err("Couldn’t unpack it: the file is damaged.".to_string());
        }
        // Some have everything in one folder.
        let only = || std::fs::read_dir(&dir).ok()?.flatten().map(|f| f.path()).find(|p| p.join("manifest.json").is_file());
        prepare(&if dir.join("manifest.json").is_file() { dir.clone() } else { only().unwrap_or(dir.clone()) }, key, public)
    })();
    let _ = std::fs::remove_file(&packed);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    result
}

/// The newest release in GitHub's list (`list`) with a file for this browser: its tag, that file's address, and its SHA-256.
fn newest(list: &Value, c: &(&str, &str, &str, &str, &str, &str, &str)) -> Option<(String, String, String)> {
    let releases = list.as_array()?.iter().filter(|r| r["prerelease"] == false && r["draft"] == false);
    releases.filter_map(|r| Some((r["tag_name"].as_str().filter(|t| t.starts_with(c.4))?, r["assets"].as_array()?))).find_map(|(tag, files)| {
        let file = files.iter().find(|f| f["name"].as_str().is_some_and(|n| n.starts_with(c.5) && n.ends_with(c.6)))?;
        let url = file["browser_download_url"].as_str().filter(|u| u.starts_with(&format!("https://github.com/{}/releases/download/", c.3)))?;
        Some((tag.into(), url.into(), file["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").into()))
    })
}

fn curl(args: &[&str]) -> Option<Vec<u8>> {
    let mut curl = translate::hidden_curl();
    curl.args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "--max-filesize", "157286400"]).args(args);
    curl.output().ok().filter(|o| o.status.success()).map(|o| o.stdout)
}

/// Downloads `url` and unpacks it, once `check` is fine with it.
fn download(key: &str, url: &str, offline: impl Fn() -> String, check: impl Fn(&[u8]) -> Result<(), String>) -> Result<Value, String> {
    let dir = root().ok_or("Nook has no folder for its data.")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("{key}.zip"));
    let result = curl(&["--max-time", "600", "-o", &file.to_string_lossy(), url]).ok_or_else(offline).and_then(|_| {
        check(&std::fs::read(&file).unwrap_or_default())?; // an empty answer leaves no file
        unpack(&file, Some(key))
    });
    let _ = std::fs::remove_file(&file);
    result
}

/// Gets one from Google's store. Only ever after a click (see the top).
fn fetch_store(key: &str, id: &str) -> Result<Value, String> {
    let version = wry::webview_version().unwrap_or_default();
    let version = version.split(' ').next().filter(|v| !v.is_empty()).unwrap_or("140.0.0.0");
    let url = format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx3&x=id%3D{id}%26uc");
    let mut item = download(key, &url, || "Couldn’t get it from the Chrome store. Check your connection, or try again in a while.".into(), |file| {
        if file.is_empty() { Err("The Chrome store has no version of it for this browser.".into()) } else { Ok(()) }
    })?;
    item["checked"] = store::now_secs().into();
    Ok(item)
}

/// Gets one from the catalog, unless it's the release `have` already.
fn fetch(key: &str, have: Option<&str>) -> Result<Option<Value>, String> {
    if let Some(id) = key.strip_prefix("store-").filter(|id| is_id(id)) {
        return fetch_store(key, id).map(Some);
    }
    let c = CATALOG.iter().find(|c| c.0 == key).ok_or("Nook doesn’t know this extension.")?;
    let offline = || format!("Couldn’t get {} from GitHub. Check your connection, or try again in a while.", c.1);
    let answer = curl(&["--max-time", "30", &format!("https://api.github.com/repos/{}/releases?per_page=30", c.3)]).ok_or_else(offline)?;
    let list = serde_json::from_slice(&answer).unwrap_or(Value::Null);
    let (tag, url, digest) = newest(&list, c).ok_or_else(|| format!("{} has no release for this browser right now.", c.1))?;
    if have == Some(tag.as_str()) {
        return Ok(None);
    }
    let mut item = download(key, &url, offline, |file| {
        let got = Sha256::digest(file).iter().map(|b| format!("{b:02x}")).collect::<String>();
        if got == digest { Ok(()) } else { Err(format!("The download of {} isn’t the file its makers published, so Nook didn’t add it.", c.1)) }
    })?;
    item["tag"] = tag.into();
    Ok(Some(item))
}

/// Its folder in extensions/, which may have the one the engine reads from in it.
fn top(item: &Value) -> Option<PathBuf> {
    let root = root()?;
    Path::new(item["folder"].as_str()?).strip_prefix(&root).ok()?.components().next().map(|c| root.join(c))
}

fn discard(item: &Value) {
    if let Some(top) = top(item) {
        let _ = std::fs::remove_dir_all(top);
    }
}

/// The engine's side of it: COM calls on the UI thread, on the profile of a tab.
#[cfg(target_os = "windows")]
mod engine {
    use super::*;
    use webview2_com::{BrowserExtensionEnableCompletedHandler, BrowserExtensionRemoveCompletedHandler, Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler, take_pwstr};
    use windows::core::{HSTRING, Interface, PWSTR, Result};
    use wry::WebViewExtWindows;

    fn profile(view: &WebView) -> Result<ICoreWebView2Profile7> {
        // SAFETY: here and in the rest of this module, COM calls on a live webview, on the UI thread that owns it.
        unsafe { view.webview().cast::<ICoreWebView2_13>()?.Profile()?.cast() }
    }

    fn id(e: &ICoreWebView2BrowserExtension) -> Result<String> {
        let mut id = PWSTR::null();
        unsafe { e.Id(&mut id)? };
        Ok(take_pwstr(id))
    }

    pub(super) fn add(view: &WebView, folder: &str, done: impl FnOnce(std::result::Result<String, String>) + 'static) {
        let done = std::rc::Rc::new(Cell::new(Some(done)));
        let answer = done.clone();
        let handler = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |result, e| {
            if let Some(done) = answer.take() {
                done(result.and_then(|_| e.map_or(Err(windows::core::Error::empty()), |e| id(&e))).map_err(|e| {
                    eprintln!("nook: {e}"); // it only ever says something like "class not registered"
                    "The web engine didn’t accept it: something in it is missing or damaged.".into()
                }));
            }
            Ok(())
        }));
        if let Err(e) = profile(view).and_then(|p| unsafe { p.AddBrowserExtension(&HSTRING::from(folder), &handler) })
            && let Some(done) = done.take()
        {
            done(Err(e.message()));
        }
    }

    fn each(view: &WebView, f: impl FnOnce(Vec<(String, ICoreWebView2BrowserExtension)>) + 'static) {
        let handler = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |result, list| {
            result?;
            let Some(list) = list else { return Ok(()) };
            let mut count = 0;
            unsafe { list.Count(&mut count)? };
            f((0..count).filter_map(|i| unsafe { list.GetValueAtIndex(i) }.ok()).filter_map(|e| Some((id(&e).ok()?, e))).collect());
            Ok(())
        }));
        if let Err(e) = profile(view).and_then(|p| unsafe { p.GetBrowserExtensions(&handler) }) {
            eprintln!("nook: {e}");
        }
    }

    pub(super) fn switch(view: &WebView, which: String, on: bool) {
        each(view, move |all| {
            for (_, e) in all.iter().filter(|e| e.0 == which) {
                let _ = unsafe { e.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))) };
            }
        });
    }

    pub(super) fn remove(view: &WebView, which: String, done: impl FnOnce() + 'static) {
        each(view, move |all| {
            let handler = BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                done();
                Ok(())
            }));
            if let Some((_, e)) = all.iter().find(|e| e.0 == which) {
                let _ = unsafe { e.Remove(&handler) };
            }
        });
    }

    /// The ids it has.
    pub(super) fn ids(view: &WebView, f: impl FnOnce(Vec<String>) + 'static) {
        each(view, move |all| f(all.into_iter().map(|e| e.0).collect()));
    }
}
#[cfg(not(target_os = "windows"))]
mod engine {
    use super::*;
    pub(super) fn add(_: &WebView, _: &str, _: impl FnOnce(Result<String, String>) + 'static) {}
    pub(super) fn switch(_: &WebView, _: String, _: bool) {}
    pub(super) fn remove(_: &WebView, _: String, _: impl FnOnce() + 'static) {}
    pub(super) fn ids(_: &WebView, _: impl FnOnce(Vec<String>) + 'static) {}
}

impl App {
    /// A page of the profile extensions live in.
    pub(crate) fn ext_view(&self) -> Option<&WebView> {
        self.wins.iter().filter(|w| !w.private).flat_map(|w| &w.tabs).find_map(|t| t.view.as_ref())
    }

    pub(crate) fn extensions_changed(&self) -> wry::Result<()> {
        self.s.extensions.save();
        self.wins.iter().try_for_each(|w| w.show_extensions(&self.s))?;
        self.render_all()?; // store_button()
        self.tell_extensions()
    }

    fn tell_extensions(&self) -> wry::Result<()> {
        self.tell_pages("settings", &format!("window.__nookExtensions?.({})", self.s.extensions.to_page()))
    }

    /// Once a normal window is up: the engine remembers what it had, but not if its own data was deleted. And folders
    /// nothing uses go: of an update, or one you never said yes or no to.
    pub(crate) fn extensions_start(&mut self) {
        if self.s.extensions.started || self.ext_view().is_none() {
            return;
        }
        self.s.extensions.started = true;
        let list = &self.s.extensions.list;
        let used: Vec<_> = list.iter().filter_map(top).collect();
        let old: Vec<_> = root().and_then(|r| std::fs::read_dir(r).ok()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| !used.contains(p)).collect();
        if !old.is_empty() {
            crate::spawn(move || old.iter().for_each(|p| drop(if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) })));
        }
        let mine: Vec<_> = list.iter().filter_map(|e| Some((e["key"].as_str()?.to_string(), e["id"].as_str()?.to_string()))).collect();
        if let (Some(view), false) = (self.ext_view(), mine.is_empty()) {
            let proxy = self.s.proxy.clone();
            engine::ids(view, move |ids| {
                for (key, _) in mine.into_iter().filter(|m| !ids.contains(&m.1)) {
                    let _ = proxy.send_event(Msg::Extension(Event::Gone(key)));
                }
            });
        }
    }

    /// Hands `item` to the engine; it's in the list once that said yes (Loaded).
    fn ext_give(&mut self, item: Value) -> wry::Result<()> {
        self.s.extensions.waiting.push(item);
        if !APART.swap(true, Ordering::Relaxed) {
            for win in self.wins.iter_mut().filter(|w| !w.private) {
                win.rebuild(&mut self.s)?;
            }
        }
        self.ext_give_waiting();
        Ok(())
    }

    pub(crate) fn ext_give_waiting(&mut self) {
        if self.wins.iter().all(|w| w.old_bar.is_none()) {
            std::mem::take(&mut self.s.extensions.waiting).into_iter().for_each(|item| self.ext_load(item));
        }
    }

    fn ext_load(&mut self, item: Value) {
        let (Some(view), Some(key), Some(folder)) = (self.ext_view(), item["key"].as_str().map(String::from), item["folder"].as_str()) else { return };
        let proxy = self.s.proxy.clone();
        engine::add(view, folder, move |result| drop(proxy.send_event(Msg::Extension(Event::Loaded(key, result)))));
        self.s.extensions.loading.push(item);
    }

    fn ext_fetch(&mut self, key: &str, quiet: bool) {
        let (proxy, key) = (self.s.proxy.clone(), key.to_string());
        let have = self.s.extensions.find(&key).and_then(|e| e["tag"].as_str()).map(String::from).filter(|_| quiet);
        crate::spawn(move || {
            let result = fetch(&key, have.as_deref());
            let _ = proxy.send_event(Msg::Extension(Event::Fetched(key, quiet, result)));
        });
    }

    /// Once a day: newer versions of what came from GitHub. Files you added stay as they are.
    pub(crate) fn extensions_tick(&mut self) {
        let x = &mut self.s.extensions;
        if x.checked.is_some_and(|t| t.elapsed() < CHECK_EVERY) || x.busy.is_some() {
            return;
        }
        x.checked = Some(Instant::now());
        let keys: Vec<_> = x.list.iter().filter(|e| e["on"] == true && e["tag"].is_string() && e["update"].is_null()).filter_map(|e| e["key"].as_str().map(String::from)).collect();
        keys.iter().for_each(|key| self.ext_fetch(key, true));
    }

    pub(crate) fn extension_event(&mut self, event: Event) -> wry::Result<()> {
        match event {
            Event::Fetched(key, true, result) => {
                let Some(old) = self.s.extensions.list.iter_mut().find(|e| e["key"] == key.as_str()) else {
                    result.ok().flatten().iter().for_each(discard); // removed meanwhile
                    return Ok(());
                };
                match result {
                    Ok(None) => {}
                    Ok(Some(mut new)) => {
                        // One that wants to do more than you agreed to waits for you.
                        if agreed(old, &new) {
                            (new["on"], new["shown"]) = (old["on"].clone(), old["shown"].clone());
                            self.ext_give(new)?;
                        } else {
                            old["update"] = new["version"].clone();
                            discard(&new);
                            return self.extensions_changed();
                        }
                    }
                    Err(e) => eprintln!("nook: {key}: {e}"), // again tomorrow
                }
            }
            Event::Gone(key) => {
                if let Some(item) = self.s.extensions.find(&key).cloned() {
                    self.ext_give(item)?;
                }
            }
            Event::Fetched(_, false, result) => {
                let x = &mut self.s.extensions;
                x.busy = None;
                match result {
                    // From the store, whose versions Nook only sees by getting them. One from before 2.4.0 has no `click`.
                    Ok(Some(item)) if item["checked"].is_u64() && x.find(item["key"].as_str().unwrap_or("")).is_some_and(|e| e["version"] == item["version"] && (e["click"] == true || item["click"] != true)) => {
                        discard(&item);
                        x.note = Some(format!("{} is up to date.", item["name"].as_str().unwrap_or("It")));
                        if let Some(e) = x.list.iter_mut().find(|e| e["key"] == item["key"]) {
                            e["checked"] = item["checked"].clone();
                        }
                    }
                    Ok(item) => std::mem::replace(&mut x.pending, item).iter().for_each(discard),
                    Err(e) => x.error = Some(e),
                }
                self.extensions_changed()?;
            }
            Event::Loaded(key, result) => {
                let x = &mut self.s.extensions;
                let Some(i) = x.loading.iter().position(|e| e["key"] == key.as_str()) else { return Ok(()) };
                let mut item = x.loading.remove(i);
                // The same one from the store and from its makers has one id, and the engine keeps one of the two.
                let old = x.list.iter().position(|e| e["key"] == key.as_str() || result.as_ref().is_ok_and(|id| e["id"] == id.as_str()));
                match result {
                    Ok(id) => {
                        let off = item["on"] != true;
                        item["id"] = id.clone().into();
                        match old {
                            Some(i) => {
                                let old = std::mem::replace(&mut x.list[i], item);
                                if old["folder"] != x.list[i]["folder"] {
                                    discard(&old);
                                }
                            }
                            None => x.list.push(item),
                        }
                        if let (true, Some(view)) = (off, self.ext_view()) {
                            engine::switch(view, id, false); // adding it turned it on
                        }
                    }
                    Err(e) => {
                        if !old.is_some_and(|i| x.list[i]["folder"] == item["folder"]) {
                            discard(&item);
                        }
                        x.error = Some(format!("Couldn’t add {}. {e}", item["name"].as_str().unwrap_or("it")));
                    }
                }
                self.extensions_changed()?;
            }
            Event::Popup(id, n, msg) => {
                let Some(w) = self.win_index(id).filter(|&w| self.wins[w].popup.as_ref().is_some_and(|p| p.n == n)) else { return Ok(()) };
                match msg.strip_prefix("size:").and_then(|s| s.split_once(',')).and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))) {
                    Some((width, height)) => self.wins[w].place_popup(width, height)?,
                    None if msg == "close" => self.wins[w].close_popup()?,
                    // Closed with Esc, or by itself: the keyboard goes back to the page.
                    None if msg == "done" => {
                        self.wins[w].close_popup()?;
                        self.wins[w].active_view().map_or(Ok(()), |v| v.focus())?;
                    }
                    None => {}
                }
            }
            Event::Link(id, url) => {
                let Some(w) = self.win_index(id) else { return Ok(()) };
                self.wins[w].close_popup()?;
                self.wins[w].open(&mut self.s, &url)?;
            }
        }
        Ok(())
    }

    /// From the toolbar.
    pub(crate) fn extension_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        match cmd {
            "extensions" => self.wins[w].open_extensions(&mut self.s)?,
            // The address is the tab's own, not anything a page says.
            "ext-store" => {
                let win = &self.wins[w];
                let url = win.tabs.get(win.active).map(Tab::url).unwrap_or_default();
                let private = win.private;
                let (Some(id), Some(state)) = (store_id(&url), self.s.extensions.store_button(&url)) else { return Ok(true) };
                self.wins[w].open_extensions(&mut self.s)?;
                if private {
                    // Only the store's own button gets here: the address bar's isn't shown.
                    self.s.extensions.error = Some("Open the store in a normal window to add this: private windows have no extensions.".into());
                    self.tell_extensions()?;
                } else if state == "add" {
                    self.extension_message(w, "ext-get", &format!("store-{id}"))?;
                }
            }
            // "right:id": the button's right edge.
            "ext" | "ext-click" | "ext-menu" => {
                let Some((right, id)) = arg.split_once(':').and_then(|(r, id)| Some((r.parse().ok()?, id))) else { return Ok(true) };
                let Some(e) = self.s.extensions.list.iter().find(|e| e["id"] == id && e["on"] == true).cloned() else { return Ok(true) };
                let win = &mut self.wins[w];
                win.hide_overlay()?;
                if cmd == "ext-menu" { win.extension_menu(&e, right)? } else { win.open_popup(&mut self.s, &e, right)? }
            }
            // The puzzle button's list, which stays open as you pin in it.
            "ext-all" => self.wins[w].extensions_menu(&self.s, arg.parse().ok())?,
            "ext-pin" => {
                self.extension_message(w, "ext-shown", arg)?;
                self.wins[w].extensions_menu(&self.s, None)?;
            }
            "ext-options" | "ext-shown" => {
                self.wins[w].close_menu()?;
                self.extension_message(w, cmd, arg)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// From Settings › Extensions.
    pub(crate) fn extension_message(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let (key, on) = arg.split_once(',').map_or((arg, false), |(k, v)| (k, v == "1"));
        let at = self.s.extensions.list.iter().position(|e| e["key"] == key);
        if cmd == "ext-list" {
            return self.tell_extensions();
        }
        let engine = self.ext_view().is_some();
        let x = &mut self.s.extensions;
        (x.error, x.note) = (None, None);
        match cmd {
            "ext-get" | "ext-file" | "ext-add" | "ext-on" | "ext-remove" if !engine => x.error = Some("Open a normal window first: private windows have no extensions.".into()),
            "ext-get" if x.busy.is_none() && cfg!(target_os = "windows") => {
                x.busy = Some(key.into());
                self.ext_fetch(key, false);
            }
            #[cfg(target_os = "windows")]
            "ext-file" if x.busy.is_none() => {
                if let Some(file) = open_dialog(&downloads::place(&self.s.settings), "Browser extensions", "*.zip;*.crx") {
                    self.s.extensions.busy = Some("file".into());
                    let proxy = self.s.proxy.clone();
                    crate::spawn(move || drop(proxy.send_event(Msg::Extension(Event::Fetched(String::new(), false, unpack(&file, None).map(Some))))));
                }
            }
            "ext-add" => {
                if let Some(item) = x.pending.take() {
                    self.ext_give(item)?;
                }
            }
            "ext-cancel" => x.pending.take().iter().for_each(discard),
            "ext-on" => {
                let Some(e) = at.map(|i| &mut x.list[i]) else { return Ok(()) };
                e["on"] = on.into();
                if let (Some(id), Some(view)) = (e["id"].as_str().map(String::from), self.ext_view()) {
                    engine::switch(view, id, on);
                }
            }
            "ext-shown" => {
                let Some(e) = at.map(|i| &mut x.list[i]) else { return Ok(()) };
                e["shown"] = on.into();
            }
            "ext-remove" => {
                let Some(e) = at.map(|i| x.list.remove(i)) else { return Ok(()) };
                if let (Some(id), Some(view)) = (e["id"].as_str().map(String::from), self.ext_view()) {
                    engine::remove(view, id, move || discard(&e));
                }
            }
            "ext-browse" => return self.wins[w].open(&mut self.s, "https://chromewebstore.google.com/category/extensions"),
            "ext-options" => {
                let Some(url) = at.map(|i| &x.list[i]).and_then(|e| Some(format!("chrome-extension://{}/{}", e["id"].as_str()?, e["options"].as_str().filter(|o| !o.is_empty())?))) else { return Ok(()) };
                return self.wins[w].open(&mut self.s, &url);
            }
            _ => return Ok(()),
        }
        self.extensions_changed()
    }
}

impl Win {
    pub(crate) fn show_extensions(&self, s: &Shared) -> wry::Result<()> {
        self.bar.evaluate_script(&format!("extensions({})", if self.private { json!([]) } else { s.extensions.buttons() }))
    }

    /// Settings, at its extensions.
    fn open_extensions(&mut self, s: &mut Shared) -> wry::Result<()> {
        let Some(i) = self.tabs.iter().position(|t| t.space == self.space && internal(&t.url()) == Some("settings")) else { return self.open(s, EXTENSIONS) };
        match &self.tabs[i].view {
            Some(view) => view.load_url(EXTENSIONS)?,
            None => self.tabs[i].url = EXTENSIONS.into(), // asleep
        }
        self.select(s, i)
    }

    /// The puzzle button's list, like Brave's: the ones that are on, each with a pin that puts it in the toolbar.
    /// `right`: the button's right edge; None redraws the open list.
    fn extensions_menu(&mut self, s: &Shared, right: Option<u32>) -> wry::Result<()> {
        const WIDTH: u32 = 300;
        let edge = right.unwrap_or(self.menu_at.0 + self.menu_at.2);
        let list = &s.extensions.list;
        let mut items: Vec<Value> = list.iter().filter(|e| e["on"] == true && e["id"].is_string()).map(|e| {
            let text = |k: &str| e[k].as_str().unwrap_or("");
            let (key, button, options, shown) = (text("key"), has_button(e), !text("options").is_empty(), e["shown"] == true);
            let mut tools = vec![];
            if options {
                tools.push(json!({ "icon": "settings", "tip": "Options", "cmd": format!("ext-options:{key}") }));
            }
            if button {
                tools.push(json!({ "icon": "pin", "tip": "Show in the toolbar", "on": shown, "cmd": format!("ext-pin:{key},{}", u8::from(!shown)) }));
            }
            let cmd = if button { format!("ext:{edge}:{}", text("id")) } else { format!("ext-options:{key}") };
            json!({ "icon": "puzzle", "img": e["icon"], "label": e["name"], "cmd": cmd, "disabled": !button && !options, "tools": tools })
        }).collect();
        if items.is_empty() {
            items.push(json!({ "heading": if list.is_empty() { "No extensions yet" } else { "None are turned on" } }));
        }
        items.push(json!({ "sep": true }));
        items.push(json!({ "icon": "settings", "label": if list.is_empty() { "Get extensions" } else { "Manage extensions" }, "cmd": "extensions" }));
        // A long list scrolls in a short window.
        let y = self.rows() - 6;
        let room = self.host.size().1.saturating_sub(y + GAP + 44 + 14); // 44: the title, 14: menu_height()'s padding
        let h = menus::rows_height(&items).min(room);
        self.menu(Overlay::Menu, json!({ "title": "Extensions", "items": items, "h": h, "origin": "top right", "update": right.is_none() }), edge.saturating_sub(WIDTH), y, WIDTH)
    }

    /// A right-click on its button.
    fn extension_menu(&mut self, e: &Value, right: u32) -> wry::Result<()> {
        let key = e["key"].as_str().unwrap_or("");
        let items = json!([
            { "heading": e["name"] },
            { "icon": "settings", "label": "Options", "cmd": format!("ext-options:{key}"), "disabled": e["options"] == "" },
            { "icon": "stop", "label": "Hide from the toolbar", "cmd": format!("ext-shown:{key},0") },
            { "sep": true },
            { "icon": "puzzle", "label": "Manage extensions", "cmd": "extensions" },
        ]);
        self.menu(Overlay::Menu, json!({ "items": items, "origin": "top right" }), right.saturating_sub(240), self.rows() - 6, 240)
    }

    /// Its pop-up, under its button. It waits out of sight until it says how big it is. Without one, a page of it that only
    /// passes the click on (CLICK_JS) and never shows.
    fn open_popup(&mut self, s: &mut Shared, e: &Value, right: u32) -> wry::Result<()> {
        self.close_popup()?;
        let (Some(id), Some(popup), Some(tab)) = (e["id"].as_str(), e["popup"].as_str(), self.tabs.get(self.active)) else { return Ok(()) };
        let home = format!("chrome-extension://{id}/");
        let (popup, script) = if popup.is_empty() { ("manifest.json", CLICK_JS) } else { (popup, POPUP_JS) };
        let (win, n, url) = (self.id(), s.next_tab, format!("{home}{popup}"));
        s.next_tab += 1;
        let on = json!({ "url": tab.url(), "title": tab.title });
        let (said, went, opened) = (s.proxy.clone(), s.proxy.clone(), s.proxy.clone());
        let own = home.clone();
        let link = move |proxy: &EventLoopProxy<Msg>, url: String| {
            if is_web(&url) || url.starts_with(&own) {
                let _ = proxy.send_event(Msg::Extension(Event::Link(win, url)));
            }
        };
        let link2 = link.clone();
        let view = self.host.build(
            downloads(WebViewBuilder::new_with_web_context(&mut s.context), &s.proxy, None)
                .with_bounds(parked(800, 600))
                .with_initialization_script(format!("window.__nookTab = {on};"))
                .with_initialization_script(TABS_JS)
                .with_initialization_script(script)
                .with_ipc_handler(move |req| drop(said.send_event(Msg::Extension(Event::Popup(win, n, req.into_body())))))
                .with_navigation_handler(move |url| {
                    let stays = url.starts_with(&home);
                    if !stays {
                        link(&went, url);
                    }
                    stays
                })
                .with_new_window_req_handler(move |url, _| {
                    link2(&opened, url);
                    NewWindowResponse::Deny
                })
                .with_url(url),
        )?;
        #[cfg(target_os = "windows")]
        downloads::watch_end(&view, &s.proxy);
        if script == POPUP_JS {
            view.focus()?;
            self.bar.evaluate_script("menuIs(true)")?;
        }
        self.popup = Some(Popup { view, n, right });
        Ok(())
    }

    fn place_popup(&self, width: f64, height: f64) -> wry::Result<()> {
        let Some(p) = &self.popup else { return Ok(()) };
        let (w, h) = self.host.size();
        let y = self.rows() - 6;
        // Chrome's limits, and the window's.
        let width = (width.clamp(25.0, 800.0) as u32).min(w.saturating_sub(2 * GAP));
        let height = (height.clamp(25.0, 600.0) as u32).min(h.saturating_sub(y + GAP));
        p.view.set_bounds(rect(p.right.saturating_sub(width).clamp(GAP, (w - width).saturating_sub(GAP).max(GAP)), y, width, height))?;
        #[cfg(target_os = "windows")]
        round_corners(&p.view, &[(0, 0, width, height)], self.host.window.scale_factor());
        Ok(())
    }

    pub(crate) fn close_popup(&mut self) -> wry::Result<()> {
        if self.popup.take().is_none() {
            return Ok(());
        }
        self.bar.evaluate_script("menuIs(false)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_an_extension_may_do() {
        let (sites, words) = access(&json!({ "permissions": ["tabs", "storage", "cookies"], "host_permissions": ["*://*/*"] }));
        assert_eq!((sites, words.len()), (vec!["*".to_string()], 2));
        for all in ["<all_urls>", "file:///*", "https://*.com/*"] {
            assert_eq!(access(&json!({ "content_scripts": [{ "matches": [all, "https://a.org/*"] }] })).0, ["*"], "a script on every page is that too");
        }
        assert_eq!(access(&json!({ "host_permissions": ["https://*.youtube.com/*", "https://youtube.com/*", "http://localhost/*"] })).0, ["localhost", "youtube.com"]);
        assert_eq!(access(&json!({ "permissions": ["storage", "alarms"] })), (vec![], vec![]));
    }

    #[test]
    fn an_update_that_wants_more_asks() {
        let item = |sites: &[&str], access: &[&str]| json!({ "sites": sites, "access": access });
        let old = item(&["a.org", "b.org"], &["See"]);
        assert!(agreed(&old, &item(&["b.org"], &[])));
        assert!(!agreed(&old, &item(&["a.org", "c.org"], &["See"])));
        assert!(!agreed(&old, &item(&["*"], &["See"])));
        assert!(!agreed(&old, &item(&["a.org"], &["See", "Talk"])));
        assert!(agreed(&item(&["*"], &[]), &item(&["c.org"], &[])));
    }

    #[test]
    fn files_stay_in_the_folder() {
        let dir = Path::new("/x");
        assert_eq!(inside(dir, "/js/a.js"), Some(dir.join("js/a.js")));
        assert_eq!(inside(dir, "popup.html#tab"), Some(dir.join("popup.html")));
        assert!(["../a", "js/../../a", "", "/"].iter().all(|p| inside(dir, p).is_none()));
    }

    #[test]
    fn takes_the_newest_release_with_the_file() {
        let c = CATALOG.iter().find(|c| c.0 == "bitwarden").unwrap();
        let file = |tag: &str, name: &str, repo: &str| json!({ "tag_name": tag, "prerelease": false, "draft": false, "assets": [{ "name": name, "browser_download_url": format!("https://github.com/{repo}/releases/download/{tag}/{name}"), "digest": "sha256:ab" }] });
        let list = json!([file("web-v3", "web.zip", c.3), file("browser-v3", "oss-dist-chrome-3.zip", "someone/else"), file("browser-v2", "oss-dist-chrome-2.zip", c.3), file("browser-v1", "oss-dist-chrome-1.zip", c.3)]);
        let (tag, url, digest) = newest(&list, c).unwrap();
        assert_eq!((tag.as_str(), digest.as_str()), ("browser-v2", "ab"), "only from its own repository");
        assert!(url.ends_with("oss-dist-chrome-2.zip"));
        assert!(newest(&json!([]), c).is_none());
    }

    #[test]
    fn knows_the_stores_pages() {
        let id = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
        for url in ["detail/dark-reader/ID", "detail/ID", "detail/dark-reader/ID/reviews?hl=en", "detail/dark-reader/ID#x"] {
            assert_eq!(store_id(&format!("https://chromewebstore.google.com/{}", url.replace("ID", id))), Some(id), "{url}");
        }
        for url in [format!("https://chromewebstore.google.com/search/{id}"), format!("https://chromewebstore.google.com.evil.org/detail/{id}"), format!("http://chromewebstore.google.com/detail/{id}"), "https://chromewebstore.google.com/detail/dark-reader".into()] {
            assert_eq!(store_id(&url), None, "{url}");
        }
    }

    #[test]
    fn reads_the_stores_key() {
        let field = |n: u32, bytes: &[u8]| {
            let (mut out, mut tag, mut size) = (Vec::new(), n << 3 | 2, bytes.len());
            while tag > 127 { out.push(tag as u8 | 128); tag >>= 7 }
            out.push(tag as u8);
            while size > 127 { out.push(size as u8 | 128); size >>= 7 }
            out.push(size as u8);
            [out, bytes.to_vec()].concat()
        };
        let proof = |key: &[u8]| field(2, &[field(1, key), field(2, &[7; 200])].concat());
        let header = [proof(&[1; 300]), proof(b"abc"), field(10000, &[9; 20])].concat();
        let crx = [b"Cr24\x03\0\0\0".as_slice(), &(header.len() as u32).to_le_bytes(), &header, b"PK"].concat();
        // SHA-256 of "abc" starts ba7816bf 8f01cfea 414140de 5dae2223.
        assert_eq!(public_key(&crx, "lkhibglpipabmpokebebeanofnkocccd").as_deref(), Some("YWJj"));
        assert_eq!(public_key(&crx, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), None);
        assert!((0..crx.len()).all(|n| public_key(&crx[..n.min(crx.len() - 3)], "lkhibglpipabmpokebebeanofnkocccd").is_none()), "a cut-off file");
    }

    #[test]
    fn readies_an_extension() {
        let dir = std::env::temp_dir().join(format!("nook-ext-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("_locales/en")).unwrap();
        std::fs::create_dir_all(dir.join("_metadata")).unwrap();
        std::fs::write(dir.join("_locales/en/messages.json"), r#"{"appName":{"message":"Test thing"}}"#).unwrap();
        std::fs::write(dir.join("w.js"), "\"use strict\";go()").unwrap();
        let manifest = |v: u32| json!({ "manifest_version": v, "name": "__MSG_appname__", "default_locale": "en", "version": "1.2", "key": "c29tZW9uZSBlbHNl", "background": { "service_worker": "/w.js" }, "action": { "default_popup": "/p.html" } }).to_string();
        std::fs::write(dir.join("manifest.json"), manifest(2)).unwrap();
        assert!(prepare(&dir, None, None).unwrap_err().contains("Manifest V2"));
        std::fs::write(dir.join("manifest.json"), manifest(3)).unwrap();
        let item = prepare(&dir, None, None).unwrap();
        assert!(item["key"].as_str().unwrap().starts_with("file-"));
        assert_eq!((item["name"].as_str(), item["popup"].as_str(), item["options"].as_str()), (Some("Test thing"), Some("p.html"), Some("")));
        let worker = std::fs::read_to_string(dir.join("w.js")).unwrap();
        assert!(worker.starts_with("'use strict';") && worker.ends_with("go()") && worker.contains("BroadcastChannel"));
        assert_ne!(read_json(&dir.join("manifest.json")).unwrap()["key"], "c29tZW9uZSBlbHNl", "a file can't take another extension's id");
        assert!(!dir.join("_metadata").exists());
        assert_eq!((&item["click"], &item["wide"]), (&json!(false), &json!(false)), "its button opens its pop-up");
        let mut button = json!({ "manifest_version": 3, "name": "B", "version": "1", "permissions": ["activeTab", "scripting"], "background": { "service_worker": "w.js" }, "action": {} });
        std::fs::write(dir.join("manifest.json"), button.to_string()).unwrap();
        let item = prepare(&dir, None, None).unwrap();
        assert_eq!((&item["click"], &item["wide"], &item["sites"]), (&json!(true), &json!(true), &json!(["*"])), "you're asked about all sites");
        assert_eq!(read_json(&dir.join("manifest.json")).unwrap()["host_permissions"], json!(["<all_urls>"]));
        button["permissions"] = json!(["storage"]);
        std::fs::write(dir.join("manifest.json"), button.to_string()).unwrap();
        let item = prepare(&dir, None, None).unwrap();
        assert_eq!((&item["click"], &item["wide"], &item["sites"]), (&json!(true), &json!(false), &json!([])), "one that didn't ask for the page gets none");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
