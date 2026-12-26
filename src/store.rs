//! Everything Nook remembers between runs, as small JSON files next to each other in the config folder.
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Visited sites remembered for the start page's tiles, and history entries kept.
pub const MAX_SITES: usize = 100;
// shortcut: history is one JSON file rewritten per page visit; fine at 1000 entries, move to SQLite if it needs to grow.
pub const MAX_HISTORY: usize = 1000;

/// The config folder: XDG_CONFIG_HOME, APPDATA, ~/Library/Application Support on macOS, or ~/.config.
pub fn config_dir() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home_config = if cfg!(target_os = "macos") { "Library/Application Support" } else { ".config" };
    let base = var("XDG_CONFIG_HOME").or_else(|| var("APPDATA")).or_else(|| var("HOME").map(|h| h.join(home_config)))?;
    Some(base.join("nook"))
}

pub fn file(name: &str) -> Option<PathBuf> {
    Some(config_dir()?.join(name))
}

/// A missing or corrupt file reads as nothing, so Nook starts with defaults instead of failing.
pub fn read(path: &Path) -> Value {
    std::fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or(Value::Null)
}

/// Writes to a temporary file first, so a crash mid-write can't leave a half-written file behind.
pub fn write(path: &Path, value: &Value) {
    let tmp = path.with_extension("tmp");
    let result = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|_| std::fs::write(&tmp, value.to_string()))
        .and_then(|_| std::fs::rename(&tmp, path));
    if let Err(e) = result {
        eprintln!("nook: could not save {}: {e}", path.display());
    }
}

pub fn read_list(path: &Path) -> Vec<Value> {
    match read(path) {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

/// Search engines offered in settings: (id, name, URL the query is appended to).
pub const ENGINES: &[(&str, &str, &str)] = &[
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("brave", "Brave Search", "https://search.brave.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("startpage", "Startpage", "https://www.startpage.com/do/search?q="),
    ("qwant", "Qwant", "https://www.qwant.com/?q="),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q="),
];

/// Where each engine's suggested searches come from (OpenSearch's JSON: `["query", ["suggestion", ...]]`), the
/// query appended. Bing and Qwant refuse requests from outside their pages, so they have none.
pub const SUGGEST: &[(&str, &str)] = &[
    ("duckduckgo", "https://duckduckgo.com/ac/?type=list&q="),
    ("google", "https://suggestqueries.google.com/complete/search?client=firefox&q="),
    ("brave", "https://search.brave.com/api/suggest?q="),
    ("startpage", "https://www.startpage.com/osuggestions?format=opensearch&q="),
    ("ecosia", "https://ac.ecosia.org/autocomplete?type=list&q="),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub sidebar_collapsed: bool,
    /// An id from ENGINES, for normal windows and for private ones.
    pub search: String,
    pub search_private: String,
    pub block_ads: bool,
    /// Reopen the last session's tabs on start (pinned tabs always come back).
    pub restore: bool,
    /// Days of history kept; 0 keeps it all (up to MAX_HISTORY entries). One of HISTORY_DAYS.
    pub history_days: u32,
    /// Windows: an id from WEBRTC, read when the engine starts.
    pub webrtc: String,
    /// Open the publisher's page instead of its AMP copy.
    pub amp: bool,
    /// Skip redirect pages that only log the click (REDIRECTORS).
    pub debounce: bool,
    /// Pages see only the main language, not the whole list.
    pub one_language: bool,
    /// Suggested searches from the engine in the address bar (suggest.rs); never in private windows.
    pub search_suggest: bool,
    /// Offer to save passwords after you sign in (never in private windows).
    pub save_passwords: bool,
    /// Windows: send "DNT: 1".
    pub dnt: bool,
    /// Windows: "off" (the system's DNS), "custom" (dns_custom) or an id from DNS, read when the engine starts.
    pub dns: String,
    /// A DNS over HTTPS address of your own (valid_doh), for dns "custom".
    pub dns_custom: String,
}

/// Secure DNS (DNS over HTTPS) providers, in Brave's order (plus Quad9): (id, name, DoH template, privacy policy).
pub const DNS: &[(&str, &str, &str, &str)] = &[
    ("google", "Google (Public DNS)", "https://dns.google/dns-query{?dns}", "https://developers.google.com/speed/public-dns/privacy"),
    ("cleanbrowsing", "CleanBrowsing (Family Filter)", "https://doh.cleanbrowsing.org/doh/family-filter{?dns}", "https://cleanbrowsing.org/privacy"),
    ("opendns", "OpenDNS", "https://doh.opendns.com/dns-query{?dns}", "https://www.cisco.com/c/en/us/about/legal/privacy-full.html"),
    ("cloudflare", "Cloudflare (1.1.1.1)", "https://chrome.cloudflare-dns.com/dns-query", "https://developers.cloudflare.com/1.1.1.1/privacy/public-dns-resolver/"),
    ("nextdns", "NextDNS", "https://chromium.dns.nextdns.io", "https://nextdns.io/privacy"),
    ("quad9", "Quad9 (9.9.9.9)", "https://dns.quad9.net/dns-query", "https://quad9.net/privacy/policy/"),
];

/// A DNS over HTTPS address someone typed: https, a host, no spaces or control characters, not absurdly long.
pub fn valid_doh(url: &str) -> bool {
    url.len() <= 500 && url.strip_prefix("https://").is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/')) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Chromium's switches for secure DNS with provider `id` ("custom" uses `custom`); None for "off", an unknown id
/// or an invalid custom address. DNS over HTTPS only, no fallback to the system's lookups, as Brave does when you
/// pick a provider.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // only WebView2 takes these
pub fn dns_switches(id: &str, custom: &str) -> Option<String> {
    let template = if id == "custom" { Some(custom).filter(|c| valid_doh(c))? } else { DNS.iter().find(|d| d.0 == id)?.2 };
    let escaped: String = template
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    Some(format!(
        "--enable-features=DnsOverHttps<NookDoH --force-fieldtrials=NookDoH/On --force-fieldtrial-params=NookDoH.On:Fallback/false/Templates/{escaped}"
    ))
}

/// Choices for keeping history, in days (0 = forever).
pub const HISTORY_DAYS: &[u32] = &[7, 30, 90, 365, 0];

/// Chromium's WebRTC IP handling policies (the --force-webrtc-ip-handling-policy values) and their names.
pub const WEBRTC: &[(&str, &str)] = &[
    ("default", "Default"),
    ("default_public_and_private_interfaces", "Default public and private interfaces"),
    ("default_public_interface_only", "Default public interface only"),
    ("disable_non_proxied_udp", "Disable non-proxied UDP"),
];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            sidebar_collapsed: false,
            search: "duckduckgo".into(),
            search_private: "duckduckgo".into(),
            block_ads: true,
            restore: true,
            history_days: 0,
            webrtc: "default".into(),
            amp: true,
            debounce: true,
            one_language: true,
            search_suggest: true,
            save_passwords: true,
            dnt: false,
            dns: "off".into(),
            dns_custom: String::new(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        let v = read(path);
        let d = Settings::default();
        let engine = |key: &str| v[key].as_str().filter(|s| ENGINES.iter().any(|e| e.0 == *s)).map(String::from);
        Settings {
            sidebar_collapsed: v["sidebar_collapsed"].as_bool().unwrap_or(d.sidebar_collapsed),
            search: engine("search").unwrap_or(d.search),
            search_private: engine("search_private").unwrap_or(d.search_private),
            block_ads: v["block_ads"].as_bool().unwrap_or(d.block_ads),
            restore: v["restore"].as_bool().unwrap_or(d.restore),
            history_days: v["history_days"].as_u64().map(|n| n as u32).filter(|n| HISTORY_DAYS.contains(n)).unwrap_or(d.history_days),
            webrtc: v["webrtc"].as_str().filter(|s| WEBRTC.iter().any(|e| e.0 == *s)).map_or(d.webrtc, String::from),
            amp: v["amp"].as_bool().unwrap_or(d.amp),
            debounce: v["debounce"].as_bool().unwrap_or(d.debounce),
            one_language: v["one_language"].as_bool().unwrap_or(d.one_language),
            search_suggest: v["search_suggest"].as_bool().unwrap_or(d.search_suggest),
            save_passwords: v["save_passwords"].as_bool().unwrap_or(d.save_passwords),
            dnt: v["dnt"].as_bool().unwrap_or(d.dnt),
            dns: v["dns"].as_str().filter(|s| *s == "custom" || DNS.iter().any(|e| e.0 == *s)).map_or(d.dns, String::from),
            dns_custom: v["dns_custom"].as_str().filter(|s| valid_doh(s)).map_or(d.dns_custom, String::from),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "sidebar_collapsed": self.sidebar_collapsed, "search": self.search, "search_private": self.search_private, "block_ads": self.block_ads, "restore": self.restore,
            "history_days": self.history_days, "webrtc": self.webrtc, "amp": self.amp, "debounce": self.debounce,
            "one_language": self.one_language, "search_suggest": self.search_suggest, "save_passwords": self.save_passwords, "dnt": self.dnt, "dns": self.dns, "dns_custom": self.dns_custom,
        })
    }

    /// Applies one `key=value` from the settings page. Returns false for anything unknown.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        match key {
            "search" if ENGINES.iter().any(|e| e.0 == value) => self.search = value.into(),
            "search_private" if ENGINES.iter().any(|e| e.0 == value) => self.search_private = value.into(),
            "block_ads" => self.block_ads = value == "1",
            "restore" => self.restore = value == "1",
            "amp" => self.amp = value == "1",
            "debounce" => self.debounce = value == "1",
            "one_language" => self.one_language = value == "1",
            "search_suggest" => self.search_suggest = value == "1",
            "save_passwords" => self.save_passwords = value == "1",
            "dnt" => self.dnt = value == "1",
            "webrtc" if WEBRTC.iter().any(|e| e.0 == value) => self.webrtc = value.into(),
            "dns" if value == "off" || value == "custom" || DNS.iter().any(|e| e.0 == value) => self.dns = value.into(),
            "dns_custom" if valid_doh(value) => self.dns_custom = value.into(),
            "history_days" => match value.parse() {
                Ok(n) if HISTORY_DAYS.contains(&n) => self.history_days = n,
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// The search engine (an ENGINES entry) for normal or private windows.
    pub fn engine(&self, private: bool) -> &'static (&'static str, &'static str, &'static str) {
        let id = if private { &self.search_private } else { &self.search };
        ENGINES.iter().find(|e| e.0 == id).unwrap_or(&ENGINES[0])
    }

    pub fn search_url(&self, private: bool) -> &'static str {
        self.engine(private).2
    }
}

/// Turns address-bar input into a URL: keeps full URLs, adds a scheme to bare hosts, searches the rest.
pub fn to_url(input: &str, search: &str) -> String {
    let s = input.trim();
    if s.contains("://") || s.starts_with("about:") {
        return s.to_string();
    }
    if s.starts_with("localhost") || s.starts_with("127.0.0.1") {
        return format!("http://{s}");
    }
    if !s.contains(' ') && s.contains('.') {
        return format!("https://{s}");
    }
    format!("{search}{}", encode_query(s))
}

/// Inline completion for the address bar: the first of `urls` whose address, without `https://` and `www.`,
/// starts with `typed` (any case). Returns what to show (the site, or the whole address once a `/` is typed)
/// and where it goes.
pub fn complete<'a>(typed: &str, urls: impl Iterator<Item = &'a str>) -> Option<(String, String)> {
    if typed.is_empty() || typed.contains(char::is_whitespace) || typed.contains("://") {
        return None;
    }
    for url in urls {
        let Some(bare) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { continue };
        for address in [bare, bare.strip_prefix("www.").unwrap_or(bare)] {
            if !(address.is_char_boundary(typed.len()) && address.len() > typed.len() && address[..typed.len()].eq_ignore_ascii_case(typed)) {
                continue;
            }
            let host_end = address.find(['/', '?', '#']).unwrap_or(address.len());
            let start = &url[..url.len() - address.len()]; // the scheme, and www. if it's left out of the address
            let (shown, to) = if !typed.contains('/') {
                (&address[..host_end], format!("{start}{}/", &address[..host_end]))
            } else {
                (address.trim_end_matches('/'), url.to_string())
            };
            if shown.len() > typed.len() {
                return Some((shown.to_string(), to));
            }
        }
    }
    None
}

/// Text for a URL's query string: spaces as `+`, anything but letters, digits and `-_.~` as `%XX`.
pub fn encode_query(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The site a page belongs to, as `https://host/`. None for anything but web pages.
pub fn origin(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().filter(|h| !h.is_empty())?;
    Some(format!("{}{host}/", &url[..url.len() - rest.len()]))
}

pub fn host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h); // user:pass@host
    let host = host.split(':').next()?; // port
    (!host.is_empty()).then_some(host)
}

/// Start page tiles: visited sites with their icon and visit count, most visited first. Without `visit`, only
/// a known site's icon changes (a page that changed its icon after loading).
pub fn record_visit(path: &Path, origin: &str, icon: &str, visit: bool) {
    let mut sites = read_list(path);
    match sites.iter_mut().find(|s| s["url"] == origin) {
        Some(site) if !visit => {
            if site["icon"] == icon {
                return;
            }
            site["icon"] = icon.into();
        }
        Some(site) => {
            site["visits"] = (site["visits"].as_u64().unwrap_or(0) + 1).into();
            site["icon"] = icon.into();
        }
        None if !visit => return,
        None => sites.push(json!({ "url": origin, "icon": icon, "visits": 1 })),
    }
    // Stable sort: among equal counts the older site stays ahead.
    sites.sort_by_key(|s| std::cmp::Reverse(s["visits"].as_u64().unwrap_or(0)));
    // shortcut: once full, a brand-new site can be dropped right away; fine at 100, revisit if tiles feel stale.
    sites.truncate(MAX_SITES);
    write(path, &Value::Array(sites));
}

/// Removes entries whose `url` matches, from sites.json or history.json.
pub fn forget(path: &Path, url: &str) {
    let mut list = read_list(path);
    list.retain(|s| s["url"] != url);
    write(path, &Value::Array(list));
}

/// Newest first, one entry per URL. A visit with an empty title keeps the title already known. Entries older
/// than `keep_days` go (0 keeps them all).
pub fn record_history(path: &Path, url: &str, title: &str, now: u64, keep_days: u32) {
    let mut list = read_list(path);
    if keep_days > 0 {
        let cutoff = now.saturating_sub(keep_days as u64 * 86_400);
        list.retain(|e| e["time"].as_u64().unwrap_or(0) >= cutoff);
    }
    let old = list.iter().position(|e| e["url"] == url).map(|i| list.remove(i));
    let old_title = old.as_ref().map(|e| e["title"].clone()).filter(|t| t.as_str().is_some_and(|t| !t.is_empty()));
    let title = if title.is_empty() { old_title.unwrap_or_else(|| "".into()) } else { title.into() };
    let mut entry = json!({ "url": url, "title": title, "time": now });
    if let Some(icon) = old.as_ref().map(|e| &e["icon"]).filter(|i| i.is_string()) {
        entry["icon"] = icon.clone(); // set_history_icon's, kept across visits
    }
    list.insert(0, entry);
    list.truncate(MAX_HISTORY);
    write(path, &Value::Array(list));
}

/// Pages that only log a click and then send you on: (host, path, parameter holding the real address).
const REDIRECTORS: &[(&str, &str, &str)] = &[
    ("www.google.com", "/url", "q"),
    ("www.google.com", "/url", "url"),
    ("l.facebook.com", "/l.php", "u"),
    ("lm.facebook.com", "/l.php", "u"),
    ("l.instagram.com", "/", "u"),
    ("www.youtube.com", "/redirect", "q"),
    ("out.reddit.com", "/", "url"),
    ("steamcommunity.com", "/linkfilter/", "url"),
    ("vk.com", "/away.php", "to"),
    ("t.umblr.com", "/redirect", "z"),
];

/// Where a click-logging redirect (REDIRECTORS) leads, when `debounce`; with `amp`, Google's AMP viewer
/// (www.google.com/amp/s/site/page) leads to the page itself. None when the address isn't one of those.
pub fn skip_redirect(url: &str, debounce: bool, amp: bool) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let target = if amp && host == "www.google.com" && path.starts_with("/amp/s/") {
        format!("https://{}", &path["/amp/s/".len()..])
    } else if debounce {
        let (_, _, key) = REDIRECTORS.iter().find(|r| r.0 == host && (r.1 == path || (r.1 == "/" && path.is_empty())) && query.split('&').any(|p| p.starts_with(&format!("{}=", r.2))))?;
        let value = query.split('&').find_map(|p| p.strip_prefix(key).and_then(|p| p.strip_prefix('=')))?;
        percent_decode(value)?
    } else {
        return None;
    };
    (target.starts_with("https://") || target.starts_with("http://")).then_some(target).filter(|t| t.len() > "https://".len())
}

/// `%XX` escapes to bytes (`+` stays, as it's rare in a URL and wrong to turn into a space there).
fn percent_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut bytes = s.bytes();
    while let Some(b) = bytes.next() {
        out.push(if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?
        } else {
            b
        });
    }
    String::from_utf8(out).ok()
}

/// Icons longer than this (big data: URLs) aren't copied into every history entry; the page falls back to the
/// start page's list for those.
const MAX_HISTORY_ICON: usize = 8_000;

/// The page's icon on its history entry, for the history page and suggestions. Nothing if it has no entry yet.
pub fn set_history_icon(path: &Path, url: &str, icon: &str) {
    if icon.len() > MAX_HISTORY_ICON {
        return;
    }
    let mut list = read_list(path);
    if let Some(entry) = list.iter_mut().find(|e| e["url"] == url && e["icon"] != icon) {
        entry["icon"] = icon.into();
        write(path, &Value::Array(list));
    }
}

/// Address bar suggestions: entries whose URL or title contains every typed word, most recent first.
pub fn suggest(history: &[Value], query: &str, limit: usize) -> Vec<Value> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    history
        .iter()
        .filter(|e| {
            let text = format!("{} {}", e["url"].as_str().unwrap_or(""), e["title"].as_str().unwrap_or("")).to_lowercase();
            words.iter().all(|w| text.contains(w.as_str()))
        })
        .take(limit)
        .cloned()
        .collect()
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Bookmarks, in bookmarks.json: `{url, title, folder, time}` in the order shown. `folder` is a path like
/// "Bookmarks bar/Work" ("" for the top level).
pub fn toggle_bookmark(list: &mut Vec<Value>, url: &str, title: &str, now: u64) -> bool {
    if let Some(i) = list.iter().position(|b| b["url"] == url) {
        list.remove(i);
        return false;
    }
    list.push(json!({ "url": url, "title": title, "folder": "", "time": now }));
    true
}

/// Adds imported bookmarks (same shape) that aren't bookmarked yet, under `folder` when Nook already has
/// some, so they don't mix with yours. Returns how many were added.
pub fn add_bookmarks(list: &mut Vec<Value>, new: Vec<Value>, folder: &str) -> usize {
    let prefix = if list.is_empty() { String::new() } else { format!("{folder}/") };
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

/// Imported history (`{url, title, time}`) into Nook's: one entry per URL at its latest visit, newest first,
/// within MAX_HISTORY and `keep_days`.
pub fn merge_history(path: &Path, imported: Vec<Value>, now: u64, keep_days: u32) -> usize {
    let mut list = read_list(path);
    let before = list.len();
    for e in imported {
        match list.iter_mut().find(|old| old["url"] == e["url"]) {
            Some(old) if old["time"].as_u64() < e["time"].as_u64() => old["time"] = e["time"].clone(),
            Some(_) => {}
            None => list.push(e),
        }
    }
    let cutoff = if keep_days > 0 { now.saturating_sub(keep_days as u64 * 86_400) } else { 0 };
    list.retain(|e| e["time"].as_u64().unwrap_or(0) >= cutoff);
    list.sort_by_key(|e| std::cmp::Reverse(e["time"].as_u64().unwrap_or(0)));
    list.truncate(MAX_HISTORY);
    write(path, &Value::Array(list.clone()));
    list.len().saturating_sub(before)
}

/// Imported sites (`{url: origin, icon, visits}`) into the start page's: visits add up, Nook's icon wins.
pub fn merge_sites(path: &Path, imported: Vec<Value>) {
    let mut sites = read_list(path);
    for new in imported {
        match sites.iter_mut().find(|s| s["url"] == new["url"]) {
            Some(site) => {
                site["visits"] = (site["visits"].as_u64().unwrap_or(0) + new["visits"].as_u64().unwrap_or(0)).into();
                if site["icon"].as_str().is_none_or(str::is_empty) {
                    site["icon"] = new["icon"].clone();
                }
            }
            None => sites.push(new),
        }
    }
    sites.sort_by_key(|s| std::cmp::Reverse(s["visits"].as_u64().unwrap_or(0)));
    sites.truncate(MAX_SITES);
    write(path, &Value::Array(sites));
}

/// Standard base64 (with padding), for data: URLs (tab previews, search engine logos).
pub(crate) fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_completion() {
        let urls = ["https://www.github.com/", "https://github.com/bang0711/Nook", "http://old.example/a/b", "https://news.example/"];
        let c = |t: &str| complete(t, urls.iter().copied());
        assert_eq!(c("git"), Some(("github.com".into(), "https://www.github.com/".into())));
        assert_eq!(c("www.gi"), Some(("www.github.com".into(), "https://www.github.com/".into())));
        assert_eq!(c("GitH"), Some(("github.com".into(), "https://www.github.com/".into())), "any case");
        assert_eq!(c("github.com/b"), Some(("github.com/bang0711/Nook".into(), "https://github.com/bang0711/Nook".into())));
        assert_eq!(c("old"), Some(("old.example".into(), "http://old.example/".into())), "keeps http");
        assert_eq!(c("github.com"), None, "nothing left to fill in at the site");
        for none in ["", "git hub", "https://git", "zzz", "ü"] {
            assert_eq!(c(none), None, "{none}");
        }
    }

    #[test]
    fn imports_merge() {
        let dir = std::env::temp_dir().join(format!("nook-merge-{}", std::process::id()));
        let path = dir.join("history.json");
        write(&path, &json!([{ "url": "https://a/", "title": "A", "time": 50 }, { "url": "https://b/", "title": "B", "time": 10 }]));
        let added = merge_history(&path, vec![json!({ "url": "https://b/", "title": "", "time": 60 }), json!({ "url": "https://c/", "title": "C", "time": 5 })], 100, 0);
        let list = read_list(&path);
        assert_eq!(added, 1);
        assert_eq!(list.iter().map(|e| e["url"].as_str().unwrap()).collect::<Vec<_>>(), ["https://b/", "https://a/", "https://c/"]);
        assert_eq!(list[0]["title"], "B"); // Nook's title kept, imported visit time taken
        merge_history(&path, vec![], 40 + 86_400, 1);
        assert_eq!(read_list(&path).len(), 2); // retention applies to imports too

        let sites = dir.join("sites.json");
        write(&sites, &json!([{ "url": "https://a/", "icon": "", "visits": 2 }, { "url": "https://b/", "icon": "b.png", "visits": 5 }]));
        merge_sites(&sites, vec![json!({ "url": "https://a/", "icon": "a.png", "visits": 9 }), json!({ "url": "https://b/", "icon": "x.png", "visits": 1 })]);
        assert_eq!(read_list(&sites), vec![json!({ "url": "https://a/", "icon": "a.png", "visits": 11 }), json!({ "url": "https://b/", "icon": "b.png", "visits": 6 })]);
        let _ = std::fs::remove_dir_all(&dir);

        let mut marks = Vec::new();
        assert!(toggle_bookmark(&mut marks, "https://a/", "A", 1));
        let imported = vec![json!({ "url": "https://a/", "title": "A", "folder": "Bookmarks bar", "time": 0 }), json!({ "url": "https://n/", "title": "N", "folder": "", "time": 0 })];
        assert_eq!(add_bookmarks(&mut marks, imported.clone(), "Imported from Brave"), 1);
        assert_eq!(marks[1]["folder"], "Imported from Brave");
        assert!(!toggle_bookmark(&mut marks, "https://a/", "A", 2));
        let mut fresh = Vec::new();
        assert_eq!(add_bookmarks(&mut fresh, imported, "Imported from Brave"), 2);
        assert_eq!(fresh[0]["folder"], "Bookmarks bar"); // nothing to keep apart from
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
    }

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("nook-test-{}-{name}", std::process::id())).join(format!("{name}.json"))
    }

    #[test]
    fn settings_survive_restart() {
        let path = temp("settings");
        assert_eq!(Settings::load(&path), Settings::default(), "missing file means defaults");
        let mut s = Settings::default();
        s.sidebar_collapsed = true;
        assert!(s.set("search", "brave"));
        assert!(s.set("block_ads", "0"));
        assert!(!s.set("search", "evil"), "only known engines");
        assert!(!s.set("nope", "1"));
        assert!(s.set("history_days", "90") && s.set("webrtc", "disable_non_proxied_udp") && s.set("dnt", "1") && s.set("amp", "0"));
        assert!(!s.set("history_days", "5") && !s.set("webrtc", "evil") && !s.set("dns", "evil"), "only offered choices");
        assert!(s.set("dns", "quad9") && s.set("dns", "custom") && s.set("dns_custom", "https://doh.example/dns-query"));
        assert!(!s.set("dns_custom", "http://plain.example/"), "https only");
        write(&path, &s.to_json());
        assert_eq!(Settings::load(&path), s);
        assert_eq!(s.search_url(false), "https://search.brave.com/search?q=");
        assert!(s.set("search_private", "ecosia"));
        assert_eq!(s.engine(true).1, "Ecosia", "private windows have their own");
        assert_eq!(s.engine(false).1, "Brave Search");
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "corrupt file falls back to defaults");
        std::fs::write(&path, r#"{"sidebar_collapsed":true}"#).unwrap();
        assert!(Settings::load(&path).sidebar_collapsed, "older settings files still load");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn address_bar_input() {
        let ddg = ENGINES[0].2;
        assert_eq!(to_url("https://example.com/a?b", ddg), "https://example.com/a?b");
        assert_eq!(to_url("  example.com ", ddg), "https://example.com");
        assert_eq!(to_url("localhost:3000", ddg), "http://localhost:3000");
        assert_eq!(to_url("rust web view", ddg), "https://duckduckgo.com/?q=rust+web+view");
        assert_eq!(to_url("a&b=c", ddg), "https://duckduckgo.com/?q=a%26b%3Dc");
        assert_eq!(to_url("javascript:alert(1)", ddg), "https://duckduckgo.com/?q=javascript%3Aalert%281%29");
        assert_eq!(to_url("rust", "https://www.google.com/search?q="), "https://www.google.com/search?q=rust");
    }

    #[test]
    fn site_origins_and_hosts() {
        assert_eq!(origin("https://github.com/servo/servo?tab=1").as_deref(), Some("https://github.com/"));
        assert_eq!(origin("http://localhost:3000#x").as_deref(), Some("http://localhost:3000/"));
        assert_eq!(origin("file:///etc/passwd"), None);
        assert_eq!(origin("https://"), None);
        assert_eq!(host("https://a.b.com:8080/x"), Some("a.b.com"));
        assert_eq!(host("https://user:pw@ads.example.net/x"), Some("ads.example.net"));
        assert_eq!(host("nonsense"), None);
    }

    #[test]
    fn most_visited_sites() {
        let path = temp("sites");
        record_visit(&path, "https://a.com/", "https://a.com/favicon.ico", true);
        record_visit(&path, "https://b.com/", "https://b.com/favicon.ico", true);
        record_visit(&path, "https://b.com/", "https://b.com/new.ico", true);
        record_visit(&path, "https://c.com/", "https://c.com/late.ico", false);
        record_visit(&path, "https://a.com/", "https://a.com/late.ico", false);
        let sites = read_list(&path);
        assert_eq!(sites[0]["url"], "https://b.com/", "most visited first");
        assert_eq!(sites[0]["visits"], 2);
        assert_eq!(sites[0]["icon"], "https://b.com/new.ico", "keeps the latest icon");
        assert_eq!(sites.len(), 2, "a changed icon alone doesn't add a site");
        assert_eq!((sites[1]["icon"].as_str(), sites[1]["visits"].as_u64()), (Some("https://a.com/late.ico"), Some(1)), "nor count a visit");
        forget(&path, "https://b.com/");
        assert_eq!(read_list(&path).len(), 1);
        std::fs::write(&path, "not json").unwrap();
        assert!(read_list(&path).is_empty(), "corrupt file means no tiles");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn secure_dns_switches() {
        assert_eq!(dns_switches("off", ""), None);
        assert_eq!(dns_switches("evil", ""), None);
        assert_eq!(dns_switches("custom", ""), None, "custom without an address");
        assert!(dns_switches("custom", "https://doh.example/q?a=1").unwrap().ends_with("Templates/https%3A%2F%2Fdoh.example%2Fq%3Fa%3D1"));
        for bad in ["http://doh.example/q", "https://", "https:///x", "https://a b", "javascript:x", "https://a\n--x"] {
            assert!(!valid_doh(bad), "{bad:?}");
        }
        let google = dns_switches("google", "").unwrap();
        assert!(google.ends_with("Templates/https%3A%2F%2Fdns.google%2Fdns-query%7B%3Fdns%7D"), "{google}");
        assert!(google.contains("Fallback/false"), "no plain-DNS fallback");
        assert_eq!(google.split(' ').count(), 3, "three switches, nothing else");
    }

    #[test]
    fn redirect_pages_are_skipped() {
        let skip = |u| skip_redirect(u, true, true);
        assert_eq!(skip("https://www.google.com/url?sa=t&url=https%3A%2F%2Fa.com%2Fx%3Fy%3D1&usg=z").as_deref(), Some("https://a.com/x?y=1"));
        assert_eq!(skip("https://l.facebook.com/l.php?u=https%3A%2F%2Fb.org%2F&h=AT0").as_deref(), Some("https://b.org/"));
        assert_eq!(skip("https://out.reddit.com/t3_x?url=https%3A%2F%2Fc.io&token=1"), None, "path must match");
        assert_eq!(skip("https://l.instagram.com/?u=https%3A%2F%2Fd.net%2F").as_deref(), Some("https://d.net/"));
        assert_eq!(skip("https://www.google.com/amp/s/e.com/news/1.amp").as_deref(), Some("https://e.com/news/1.amp"));
        assert_eq!(skip("https://www.google.com/url?q=javascript%3Aalert(1)"), None, "only web addresses");
        assert_eq!(skip("https://www.google.com/search?q=https%3A%2F%2Fa.com"), None);
        assert_eq!(skip("https://www.google.com/url?q=%E0%A4"), None, "broken escapes");
        assert_eq!(skip_redirect("https://www.google.com/url?q=https%3A%2F%2Fa.com", false, true), None, "off");
        assert_eq!(skip_redirect("https://www.google.com/amp/s/e.com/", true, false), None, "AMP off");
    }

    #[test]
    fn history_and_suggestions() {
        let path = temp("history");
        record_history(&path, "https://a.com/", "Alpha Docs", 1, 0);
        record_history(&path, "https://b.com/rust", "", 2, 0);
        record_history(&path, "https://a.com/", "", 3, 0);
        let list = read_list(&path);
        assert_eq!(list.len(), 2, "one entry per URL");
        assert_eq!(list[0]["url"], "https://a.com/", "revisited moves to the top");
        assert_eq!(list[0]["title"], "Alpha Docs", "an empty title keeps the known one");
        assert_eq!(suggest(&list, "alpha", 5).len(), 1);
        assert_eq!(suggest(&list, "B.COM rust", 5)[0]["url"], "https://b.com/rust", "all words, any case");
        assert!(suggest(&list, "  ", 5).is_empty());
        set_history_icon(&path, "https://a.com/", "https://a.com/i.png");
        set_history_icon(&path, "https://nope.com/", "https://nope.com/i.png");
        record_history(&path, "https://a.com/", "", 4, 0);
        assert_eq!(read_list(&path)[0]["icon"], "https://a.com/i.png", "a revisit keeps the icon");
        assert!(read_list(&path).iter().all(|e| e["url"] != "https://nope.com/"), "no entry, nothing added");
        record_history(&path, "https://new.com/", "", 3 + 7 * 86_400, 7);
        assert_eq!(read_list(&path).len(), 2, "only a.com (time 4) is still within 7 days");
        for i in 0..MAX_HISTORY + 5 {
            record_history(&path, &format!("https://x.com/{i}"), "x", 10 + i as u64, 0);
        }
        assert_eq!(read_list(&path).len(), MAX_HISTORY);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
