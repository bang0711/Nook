//! Everything Nook remembers between runs, as small JSON files next to each other in the config folder.
use crate::translate;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Visited sites remembered for the start page's tiles.
pub const MAX_SITES: usize = 100;
/// The newest history entries, in history.json: rewritten per page visit and read for each suggestion, so it stays small.
/// The ones before them move to older_file(), which only grows by a line.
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

/// The engine's folder: cookies, cache and site data. Another one for an AI (mcp.rs), so it isn't signed in as you.
pub static WEB: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
pub fn web_dir() -> Option<PathBuf> {
    file(WEB.get().unwrap_or(&"web"))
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

pub fn saved_list(name: &str) -> Vec<Value> {
    file(name).map(|p| read_list(&p)).unwrap_or_default()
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

/// Search shortcuts a new Nook has: [what's typed first, name, address with %s for the words].
const SEARCH_KEYS: &[[&str; 3]] = &[
    ["w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search=%s"],
    ["yt", "YouTube", "https://www.youtube.com/results?search_query=%s"],
    ["gh", "GitHub", "https://github.com/search?q=%s"],
    ["rd", "Reddit", "https://www.reddit.com/search/?q=%s"],
    ["maps", "Google Maps", "https://www.google.com/maps/search/%s"],
];

/// The search shortcuts among `list`: valid ones only, each once, at most 100. The settings page checks the same.
fn search_keys(list: &Value) -> Vec<[String; 3]> {
    let mut keys: Vec<[String; 3]> = Vec::new();
    for item in list.as_array().into_iter().flatten() {
        let [key, name, url] = [0, 1, 2].map(|i| item[i].as_str().unwrap_or("").trim().to_string());
        let key = key.to_lowercase();
        let ok = (1..=20).contains(&key.chars().count()) && (1..=60).contains(&name.chars().count()) && url.len() <= 500 && url.contains("%s") && origin(&url).is_some();
        if ok && !(key.contains(char::is_whitespace) || url.contains(char::is_whitespace) || keys.iter().any(|k| k[0] == key)) {
            keys.push([key, name, url]);
        }
    }
    keys.truncate(100);
    keys
}

#[derive(Clone, PartialEq, Debug)]
pub struct Settings {
    pub sidebar_collapsed: bool,
    /// How wide the full sidebar is, in CSS pixels: within SIDEBAR.
    pub sidebar_width: u32,
    /// An id from ENGINES, for normal windows and for private ones.
    pub search: String,
    pub search_private: String,
    /// "w cats" searches Wikipedia for cats (see SEARCH_KEYS).
    pub search_keys: Vec<[String; 3]>,
    /// Sites with a zoom of their own (zoom_site).
    pub zooms: BTreeMap<String, f64>,
    /// Keyboard shortcuts you changed (keys.rs): command -> its keys, "" for none.
    pub keys: BTreeMap<String, String>,
    pub block_ads: bool,
    /// Shields. Aggressive: ads and trackers are blocked on a site's own domains too, not only on others'.
    pub aggressive: bool,
    /// Pages' own scripts don't run (Nook's still do).
    pub block_scripts: bool,
    /// Canvas, audio and processor count are slightly randomized per site and session, like Brave's.
    pub fingerprinting: bool,
    /// One of COOKIES. Windows (read when its engine starts) and Linux; macOS's engine decides on its own.
    pub cookies: String,
    /// "Forget me when I close this site": its cookies and data go once no tab has it open.
    pub forget_sites: bool,
    /// The Shields button shows how many items it blocked (Windows: the other engines don't report them).
    pub blocked_count: bool,
    /// Optional filter lists, ids from FILTERS.
    pub filters: Vec<String>,
    /// Sites with Shields down (valid_site, each covering its subdomains): nothing above applies there.
    pub shields_down: Vec<String>,
    /// What each site may do, set from its card (menus.rs's site_card). On Windows only its sound: the engine keeps
    /// the rest itself.
    pub permissions: Permissions,
    /// Reopen the last session's tabs on start (pinned tabs always come back).
    pub restore: bool,
    /// Days of history kept; 0 keeps it all. One of HISTORY_DAYS.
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
    /// Memory saver: background tabs unused for `sleep_minutes` (one of SLEEP_MINUTES) are put to sleep, except
    /// pinned ones, ones playing sound and `keep_active` sites (valid_site, each covering its subdomains).
    pub memory_saver: bool,
    pub sleep_minutes: u32,
    pub keep_active: Vec<String>,
    /// The workspaces (spaces.rs); none until you make one.
    pub(crate) spaces: Vec<crate::spaces::Space>,
    /// Windows: a button in the toolbar for background tabs that keep the computer busy (heavy.rs).
    pub heavy_tabs: bool,
    /// Where downloads go: a folder chosen in Settings › Downloads, or "" for the engine's (your Downloads folder).
    pub download_dir: String,
    /// Windows: Microsoft Defender SmartScreen checks sites and downloads (it sends their addresses to Microsoft).
    pub safe_browsing: bool,
    /// "Always use secure connections" (secure.rs): one of SECURE.
    pub secure_connections: String,
    /// V8's optimizing compilers (JIT); off is slower but harder to attack. Read when the engine starts.
    pub js_optimize: bool,
    /// Ask where to save each download instead.
    pub download_ask: bool,
    /// The downloads bubble opens by itself when a download starts.
    pub download_show: bool,
    /// AI apps may use Nook (mcp.rs), look in your bookmarks and history, and give websites files from this folder ("": none).
    pub ai: bool,
    pub ai_bookmarks: bool,
    pub ai_history: bool,
    pub ai_folder: String,
    /// Appearance: one of THEMES ("system" follows the computer's light or dark mode).
    pub theme: String,
    /// The colour of highlights, buttons and links: one of window::GROUP_COLORS. Instead, the workspace's, with `accent_space`.
    pub accent: String,
    pub accent_space: bool,
    /// One of TAB_LAYOUTS: tabs in the sidebar, or in a row at the top of the window.
    pub tab_layout: String,
    /// One of BOOKMARKS_BARS: when the bookmarks bar shows.
    pub bookmarks_bar: String,
    /// A home button next to reload, which opens the start page.
    pub home_button: bool,
    /// The tab search button next to the sidebar button (Ctrl+Shift+A works either way).
    pub tab_search_button: bool,
    /// The other toolbar buttons you took off (BUTTONS), from its right-click menu.
    pub hidden_buttons: Vec<String>,
    /// Tab hover cards show a picture of the page (taking it costs a little each time the pointer enters the tabs).
    pub tab_pictures: bool,
    /// The active tab's highlight glides to the tab you pick.
    pub tab_slide: bool,
    /// The sidebar as a pane of glass in the page's own colours (from the same pictures; not on macOS, which has none).
    pub sidebar_glass: bool,
    /// The same for the title row, the toolbar and the bookmarks bar.
    pub toolbar_glass: bool,
    /// The zoom new tabs start at, in percent: one of window::ZOOM_STEPS.
    pub page_zoom: u32,
    /// Windows: send "DNT: 1".
    pub dnt: bool,
    /// Global Privacy Control: pages are told not to sell or share your data (Windows: each request says so too).
    pub gpc: bool,
    /// Take out what ties a link to you (TRACKERS) before the page opens.
    pub clean_links: bool,
    /// Windows and Linux: an id from PROXIES, "custom" (proxy_custom) or "off", read when the engine starts.
    pub proxy: String,
    /// A proxy of your own (valid_proxy), for proxy "custom".
    pub proxy_custom: String,
    /// What `proxy` was before the "Hide my IP" button turned Tor on, to go back to.
    pub proxy_before: String,
    /// Windows: "off" (the system's DNS), "custom" (dns_custom) or an id from DNS, read when the engine starts.
    pub dns: String,
    /// A DNS over HTTPS address of your own (valid_doh), for dns "custom".
    pub dns_custom: String,
    /// Page translation (translate.rs): one of its SERVICES, a code from its LANGUAGES or "auto" (the computer's), your
    /// LibreTranslate server (valid_server), and whether pages in another language show the button.
    pub translate_with: String,
    pub translate_to: String,
    pub translate_server: String,
    pub translate_offer: bool,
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

fn proxy_ok(id: &str) -> bool {
    id == "off" || id == "custom" || PROXIES.iter().any(|p| p.0 == id)
}

/// Proxies with an address everyone has: Nook's own Tor (tor.rs), Tor's, which Tor Browser opens while it runs, and Tor by itself.
pub const PROXIES: &[(&str, &str)] = &[("nook", crate::tor::ADDRESS), ("tor-browser", "socks5://127.0.0.1:9150"), ("tor", "socks5://127.0.0.1:9050")];

/// A proxy address someone typed: socks5:// or http://, a host and a port, nothing else (it goes in a command line).
pub fn valid_proxy(url: &str) -> bool {
    let Some((host, port)) = url.strip_prefix("socks5://").or_else(|| url.strip_prefix("http://")).and_then(|rest| rest.rsplit_once(':')) else { return false };
    let named = !host.is_empty() && host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    let v6 = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).is_some_and(|h| h.parse::<std::net::Ipv6Addr>().is_ok());
    url.len() <= 300 && (named || v6) && port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0)
}

/// Chromium's switches for a proxy. It never goes around one that's down. The rules stop it from looking names up itself
/// (the proxy does), and the policy stops calls from going straight out, which would show your address.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn proxy_switches(proxy: &str) -> String {
    let host = proxy.split_once("://").and_then(|(_, at)| at.rsplit_once(':')).map_or("", |(host, _)| host);
    // This computer's own addresses never go through a proxy.
    let own = ["localhost", "*.localhost", "127.0.0.1", "[::1]", "::1", host, host.trim_matches(['[', ']'])].map(|h| format!(" , EXCLUDE {h}")).concat();
    format!("--proxy-server={proxy} --webrtc-ip-handling-policy=disable_non_proxied_udp --host-resolver-rules=\"MAP * ~NOTFOUND{own}\"")
}

fn translate_to_ok(code: &str) -> bool {
    code == "auto" || translate::LANGUAGES.iter().any(|l| l.0 == code)
}

/// Chromium's switches for secure DNS with provider `id` ("custom" uses `custom`); None for "off", an unknown id
/// or an invalid custom address. DNS over HTTPS only, no fallback to the system's lookups, as Brave does when you
/// pick a provider.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // only WebView2 takes these
pub fn dns_switches(id: &str, custom: &str) -> Option<String> {
    let template = doh_template(id, custom)?;
    let escaped: String = template
        .bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect();
    Some(format!(
        "--enable-features=DnsOverHttps<NookDoH --force-fieldtrials=NookDoH/On --force-fieldtrial-params=NookDoH.On:Fallback/false/Templates/{escaped}"
    ))
}

/// What sites may do: origin (as store::origin) -> kind -> allowed (true) or blocked (false). Not there: asks, or
/// for "sound", plays.
pub type Permissions = BTreeMap<String, BTreeMap<String, bool>>;

/// The kinds a site's card offers, as far as each engine can: WebKit has no clipboard permission, and WKWebView
/// asks an app about the camera and microphone only.
pub const PERMISSIONS: &[&str] = if cfg!(target_os = "windows") {
    &["location", "camera", "microphone", "notifications", "clipboard", "sound"]
} else if cfg!(target_os = "macos") {
    &["camera", "microphone", "sound"]
} else {
    &["location", "camera", "microphone", "notifications", "sound"]
};

/// Permissions as saved: web origins and known kinds only.
fn permissions(v: &Value) -> Permissions {
    let kinds = |v: &Value| v.as_object().into_iter().flatten().filter(|(k, _)| PERMISSIONS.contains(&k.as_str())).filter_map(|(k, v)| Some((k.clone(), v.as_bool()?))).collect::<BTreeMap<_, _>>();
    v.as_object().into_iter().flatten().filter(|(o, _)| origin(o).as_ref() == Some(o)).map(|(o, v)| (o.clone(), kinds(v))).filter(|(_, k)| !k.is_empty()).collect()
}

/// Whether `url`'s site is allowed (true) or blocked (false) to use `kind`; None if it wasn't decided.
pub fn permission(all: &Permissions, url: &str, kind: &str) -> Option<bool> {
    all.get(&origin(url)?)?.get(kind).copied()
}

/// Allows or blocks `kind` for `url`'s site, or forgets the choice (None).
pub fn set_permission(all: &mut Permissions, url: &str, kind: &str, allow: Option<bool>) {
    let Some(origin) = origin(url) else { return };
    let site = all.entry(origin.clone()).or_default();
    match allow {
        Some(allow) => drop(site.insert(kind.to_string(), allow)),
        None => drop(site.remove(kind)),
    }
    if site.is_empty() {
        all.remove(&origin);
    }
}

/// Shields' "Block cookies": third-party ones (the default), all, or none.
pub const COOKIES: &[&str] = &["third_party", "all", "allow"];

/// Optional filter lists (Settings › Shields › Content filtering): id, name, what it's for, address. All from
/// EasyList's servers, which let a page download them. Annoyances includes cookie notices and social widgets.
pub const FILTERS: &[(&str, &str, &str, &str)] = &[
    ("annoyances", "Annoyances", "Cookie notices, pop-ups, newsletter prompts, social widgets and other clutter", "https://easylist-downloads.adblockplus.org/fanboy-annoyance.txt"),
    ("cookies", "Cookie notices", "Only the cookie consent banners", "https://easylist-downloads.adblockplus.org/fanboy-cookiemonster.txt"),
    ("social", "Social media widgets", "Like, share and follow buttons, which track you across sites", "https://easylist-downloads.adblockplus.org/fanboy-social.txt"),
    ("china", "Chinese", "EasyList China", "https://easylist-downloads.adblockplus.org/easylistchina.txt"),
    ("dutch", "Dutch", "EasyList Dutch", "https://easylist-downloads.adblockplus.org/easylistdutch.txt"),
    ("french", "French", "Liste FR", "https://easylist-downloads.adblockplus.org/liste_fr.txt"),
    ("german", "German", "EasyList Germany", "https://easylist.to/easylistgermany/easylistgermany.txt"),
    ("indonesian", "Indonesian", "ABPindo", "https://easylist-downloads.adblockplus.org/abpindo.txt"),
    ("italian", "Italian", "EasyList Italy", "https://easylist-downloads.adblockplus.org/easylistitaly.txt"),
    ("japanese", "Japanese", "ABP Japanese filters", "https://raw.githubusercontent.com/k2jp/abp-japanese-filters/master/abpjf.txt"),
    ("korean", "Korean", "KoreanList", "https://easylist-downloads.adblockplus.org/koreanlist.txt"),
    ("polish", "Polish", "EasyList Polish", "https://easylist-downloads.adblockplus.org/easylistpolish.txt"),
    ("portuguese", "Portuguese", "EasyList Portuguese", "https://easylist-downloads.adblockplus.org/easylistportuguese.txt"),
    ("spanish", "Spanish", "EasyList Spanish", "https://easylist-downloads.adblockplus.org/easylistspanish.txt"),
    ("vietnamese", "Vietnamese", "ABPVN", "https://easylist-downloads.adblockplus.org/abpvn.txt"),
];

/// Known filter list ids, each once, in FILTERS' order.
fn filters<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let ids: Vec<&str> = ids.collect();
    FILTERS.iter().filter(|f| ids.contains(&f.0)).map(|f| f.0.to_string()).collect()
}

/// Whether a URL's host is one of `sites` (valid_site entries) or under one.
pub fn listed(sites: &[String], url: &str) -> bool {
    let Some(host) = host(url).map(str::to_ascii_lowercase) else { return false };
    sites.iter().any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

/// A host's site, the part a company registers: news.example.co.uk -> example.co.uk. Used to tell a page's own
/// requests from other sites', and what "Forget me" clears.
// shortcut: guesses the public suffix (two letters after a short label, like co.uk or com.au, count as one)
// instead of shipping the Public Suffix List; good enough for first- vs third-party, wrong for a few hosts.
pub fn site(host: &str) -> String {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.parse::<std::net::IpAddr>().is_ok() || host.starts_with('[') {
        return host;
    }
    let labels: Vec<&str> = host.split('.').collect();
    let n = labels.len();
    let keep = if n >= 3 && labels[n - 1].len() == 2 && labels[n - 2].len() <= 3 { 3 } else { 2 };
    labels[n.saturating_sub(keep)..].join(".")
}

/// Whether two URLs are on the same site.
pub fn same_site(a: &str, b: &str) -> bool {
    matches!((host(a), host(b)), (Some(a), Some(b)) if site(a) == site(b))
}

/// "Always use secure connections": off, warn before insecure public sites, or before private ones too.
pub const SECURE: &[&str] = &["off", "public", "all"];

/// Settings › Appearance › Theme.
pub const THEMES: &[&str] = &["system", "light", "dark"];

/// The sidebar's narrowest and widest, and MIN and MAX in toolbar.js's grip.
pub const SIDEBAR: std::ops::RangeInclusive<u32> = 180..=400;

/// Settings › Appearance › Tab layout.
pub const TAB_LAYOUTS: &[&str] = &["vertical", "horizontal"];
/// When the bookmarks bar shows: always, only on the start page, or never.
pub const BOOKMARKS_BARS: &[&str] = &["always", "newtab", "never"];

/// Toolbar buttons that can be hidden, by their ids in toolbar.html. Not ⋯: it's the way to Settings. Home and tab
/// search have settings of their own.
pub const BUTTONS: &[&str] = &["collapse", "back", "forward", "reload", "star", "shields", "hide-ip", "all-exts", "all-marks", "dl"];

/// The hidden_buttons list from what was sent or saved: known ones only, once each.
fn buttons<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<String> {
    let ids: Vec<_> = ids.collect();
    BUTTONS.iter().filter(|b| ids.contains(b)).map(|b| b.to_string()).collect()
}

/// A default page zoom (percent) the zoom buttons can also reach.
fn page_zoom_ok(n: u32) -> bool {
    crate::window::ZOOM_STEPS.iter().any(|z| (z * 100.0).round() as u32 == n)
}

/// Whether a URL's host is on your own computer or network, as Chrome counts it for HTTPS-First mode: localhost,
/// private and link-local addresses, one-word names (an intranet's) and the .local, .lan, .internal, .home.arpa,
/// .test and .localhost names.
pub fn private_host(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |r| r.1);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || (ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1])),
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unspecified() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
        Err(_) => !host.contains('.') || [".localhost", ".local", ".lan", ".internal", ".home.arpa", ".test"].iter().any(|end| host.ends_with(end)),
    }
}

/// The DNS over HTTPS address for a `dns` setting, if it's one.
pub fn doh_template<'a>(id: &str, custom: &'a str) -> Option<&'a str> {
    if id == "custom" { Some(custom).filter(|c| valid_doh(c)) } else { DNS.iter().find(|d| d.0 == id).map(|d| d.2) }
}

/// Memory saver's choices for when tabs sleep, in minutes.
pub const SLEEP_MINUTES: &[u32] = &[15, 60, 240];

/// A site for "Always keep these sites active", as typed: lowercased, without the scheme, path, port or "www.".
/// None unless it looks like a host name.
pub fn valid_site(typed: &str) -> Option<String> {
    let t = typed.trim().to_lowercase();
    let t = t.split_once("://").map_or(t.as_str(), |(_, rest)| rest);
    let host = t.split(['/', '?', '#', ':']).next()?;
    let host = host.strip_prefix("*.").unwrap_or(host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    let label_ok = |l: &str| l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    (host.len() <= 253 && (host.contains('.') || host == "localhost") && host.split('.').all(label_ok)).then(|| host.to_string())
}

/// The keep_active list from what was typed or saved: valid sites only, once each, at most 100.
fn sites<'a>(typed: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for site in typed.filter_map(valid_site) {
        if !out.contains(&site) && out.len() < 100 {
            out.push(site);
        }
    }
    out
}

/// Choices for keeping history, in days (0 = forever).
pub const HISTORY_DAYS: &[u32] = &[7, 30, 90, 365, 0];

/// Chromium's WebRTC IP handling policies (the --webrtc-ip-handling-policy values) and their names.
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
            sidebar_width: crate::window::SIDEBAR_W,
            search: "duckduckgo".into(),
            search_private: "duckduckgo".into(),
            search_keys: SEARCH_KEYS.iter().map(|k| k.map(String::from)).collect(),
            zooms: BTreeMap::new(),
            keys: BTreeMap::new(),
            block_ads: true,
            aggressive: false,
            block_scripts: false,
            fingerprinting: true,
            cookies: "third_party".into(),
            forget_sites: false,
            blocked_count: true,
            filters: Vec::new(),
            shields_down: Vec::new(),
            permissions: Permissions::new(),
            restore: true,
            history_days: 0,
            webrtc: "default_public_interface_only".into(), // calls work, and can't tell your other networks' addresses (around a VPN, say)
            amp: true,
            debounce: true,
            one_language: true,
            search_suggest: false, // what you type goes to the engine: only once you turn it on
            save_passwords: true,
            memory_saver: false, // off: every tab keeps running (and notifying) until you turn it on
            sleep_minutes: 15,
            keep_active: Vec::new(),
            heavy_tabs: true,
            spaces: Vec::new(),
            download_dir: String::new(),
            download_ask: false,
            safe_browsing: false, // SmartScreen sends the addresses you visit to Microsoft: only once you turn it on
            secure_connections: "public".into(),
            js_optimize: true,
            download_show: true,
            ai: false,
            ai_bookmarks: false,
            ai_history: false,
            ai_folder: String::new(),
            theme: "system".into(),
            accent: crate::window::GROUP_COLORS[0].into(),
            accent_space: false,
            tab_layout: "vertical".into(),
            bookmarks_bar: "always".into(),
            home_button: false,
            hidden_buttons: Vec::new(),
            tab_search_button: true,
            tab_pictures: true,
            tab_slide: true,
            sidebar_glass: true,
            toolbar_glass: true,
            page_zoom: 100,
            dnt: false,
            gpc: true,
            clean_links: true,
            proxy: "off".into(),
            proxy_custom: String::new(),
            proxy_before: "off".into(),
            dns: "off".into(),
            dns_custom: String::new(),
            translate_with: "google".into(),
            translate_to: "auto".into(),
            translate_server: String::new(),
            translate_offer: true,
        }
    }
}

/// Settings by name, which load, to_json and set all go through.
macro_rules! named {
    ($($field:ident $(: $ok:expr)?),* $(,)?) => { &[$((stringify!($field), |s| &mut s.$field $(, $ok)?)),*] };
}
type Field<T> = fn(&mut Settings) -> &mut T;

/// The on/off ones the settings page can change. A new one only has to be added here (and in Default).
const SWITCHES: &[(&str, Field<bool>)] = named![
    block_ads, aggressive, block_scripts, fingerprinting, forget_sites, blocked_count, restore, amp, debounce, one_language, search_suggest,
    save_passwords, memory_saver, heavy_tabs, safe_browsing, js_optimize, download_ask, download_show, ai, ai_bookmarks, ai_history,
    accent_space, home_button, tab_search_button, tab_pictures, tab_slide, sidebar_glass, toolbar_glass, dnt, gpc, clean_links,
    translate_offer,
];

/// The ones with a word or an address, and what it may be.
const TEXTS: &[(&str, Field<String>, fn(&str) -> bool)] = named![
    search: |t| ENGINES.iter().any(|e| e.0 == t),
    search_private: |t| ENGINES.iter().any(|e| e.0 == t),
    cookies: |t| COOKIES.contains(&t),
    webrtc: |t| WEBRTC.iter().any(|e| e.0 == t),
    secure_connections: |t| SECURE.contains(&t),
    theme: |t| THEMES.contains(&t),
    accent: |t| crate::window::GROUP_COLORS.contains(&t),
    tab_layout: |t| TAB_LAYOUTS.contains(&t),
    bookmarks_bar: |t| BOOKMARKS_BARS.contains(&t),
    proxy: proxy_ok,
    proxy_custom: valid_proxy,
    dns: |t| t == "off" || t == "custom" || DNS.iter().any(|e| e.0 == t),
    dns_custom: valid_doh,
    translate_with: |t| translate::SERVICES.iter().any(|e| e.0 == t),
    translate_to: translate_to_ok,
    translate_server: |t| t.is_empty() || translate::valid_server(t),
];

impl Settings {
    pub fn saved() -> Settings {
        file("settings.json").map(|p| Settings::load(&p)).unwrap_or_default()
    }

    pub fn load(path: &Path) -> Settings {
        let v = read(path);
        let d = Settings::default();
        let number = |key: &str, ok: &dyn Fn(u32) -> bool, or: u32| v[key].as_u64().map(|n| n as u32).filter(|n| ok(*n)).unwrap_or(or);
        let words = |key: &str| v[key].as_array().into_iter().flatten().filter_map(Value::as_str);
        let mut s = Settings {
            sidebar_collapsed: v["sidebar_collapsed"].as_bool().unwrap_or(d.sidebar_collapsed),
            sidebar_width: number("sidebar_width", &|n| SIDEBAR.contains(&n), d.sidebar_width),
            sleep_minutes: number("sleep_minutes", &|n| SLEEP_MINUTES.contains(&n), d.sleep_minutes),
            history_days: number("history_days", &|n| HISTORY_DAYS.contains(&n), d.history_days),
            page_zoom: number("page_zoom", &page_zoom_ok, d.page_zoom),
            search_keys: if v["search_keys"].is_array() { search_keys(&v["search_keys"]) } else { d.search_keys },
            zooms: v["zooms"].as_object().into_iter().flatten().filter_map(|(site, z)| Some((site.clone(), z.as_f64().filter(|z| (0.25..=5.0).contains(z))?))).collect(),
            keys: crate::keys::read(&v["keys"]),
            filters: filters(words("filters")),
            shields_down: sites(words("shields_down")),
            keep_active: sites(words("keep_active")),
            hidden_buttons: buttons(words("hidden_buttons")),
            permissions: permissions(&v["permissions"]),
            spaces: crate::spaces::read(&v["spaces"]),
            download_dir: v["download_dir"].as_str().unwrap_or_default().into(),
            ai_folder: v["ai_folder"].as_str().unwrap_or_default().into(),
            proxy_before: v["proxy_before"].as_str().filter(|p| proxy_ok(p)).map_or(d.proxy_before, String::from),
            ..d
        };
        for (key, field) in SWITCHES {
            if let Some(on) = v[key].as_bool() {
                *field(&mut s) = on;
            }
        }
        // "default" was webrtc's default before gpc came: only what was chosen since counts.
        for (key, field, ok) in TEXTS.iter().filter(|t| t.0 != "webrtc" || v[t.0] != "default" || v["gpc"].is_boolean()) {
            if let Some(text) = v[key].as_str().filter(|t| ok(t)) {
                *field(&mut s) = text.into();
            }
        }
        s
    }

    /// The zoom new tabs start at (page_zoom as a factor).
    pub fn zoom(&self) -> f64 {
        f64::from(self.page_zoom) / 100.0
    }

    /// Whether memory saver leaves this page's tab awake: a keep_active site or one of its subdomains.
    pub fn keeps_active(&self, url: &str) -> bool {
        listed(&self.keep_active, url)
    }

    /// Whether Shields are up on this page's site (they're down on shields_down sites and their subdomains).
    pub fn shields_up(&self, url: &str) -> bool {
        !listed(&self.shields_down, url)
    }

    /// The Shields panel's switch: puts Shields down on the page's site, or back up. Returns whether they're up
    /// now, or None for a page with no site.
    pub fn toggle_shields(&mut self, url: &str) -> Option<bool> {
        let host = host(url)?.to_ascii_lowercase();
        if self.shields_up(url) {
            let site = valid_site(&host)?;
            self.shields_down = sites(self.shields_down.iter().map(String::as_str).chain([site.as_str()]));
            Some(false)
        } else {
            self.shields_down.retain(|s| host != *s && !host.ends_with(&format!(".{s}")));
            Some(true)
        }
    }

    pub fn to_json(&self) -> Value {
        let mut all = json!({
            "sidebar_collapsed": self.sidebar_collapsed, "sidebar_width": self.sidebar_width, "sleep_minutes": self.sleep_minutes, "history_days": self.history_days, "page_zoom": self.page_zoom,
            "search_keys": self.search_keys, "zooms": self.zooms, "keys": self.keys, "filters": self.filters, "shields_down": self.shields_down, "keep_active": self.keep_active,
            "hidden_buttons": self.hidden_buttons, "permissions": self.permissions, "spaces": crate::spaces::json(&self.spaces),
            "download_dir": self.download_dir, "ai_folder": self.ai_folder, "proxy_before": self.proxy_before,
        });
        let mut s = self.clone(); // the lists' fields are &mut
        for (key, field) in SWITCHES {
            all[key] = Value::Bool(*field(&mut s));
        }
        for (key, field, _) in TEXTS {
            all[key] = Value::String(std::mem::take(field(&mut s)));
        }
        all
    }

    /// Applies one `key=value` from the settings page. Returns false for anything unknown.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        if let Some((_, field)) = SWITCHES.iter().find(|s| s.0 == key) {
            *field(self) = value == "1";
            return true;
        }
        if let Some((_, field, ok)) = TEXTS.iter().find(|t| t.0 == key) {
            if ok(value) {
                *field(self) = value.into();
            }
            return ok(value);
        }
        match key {
            // The whole list, as JSON.
            "search_keys" => match serde_json::from_str::<Value>(value) {
                Ok(list) if list.is_array() => self.search_keys = search_keys(&list),
                _ => return false,
            },
            "keys" => match serde_json::from_str::<Value>(value) { // the whole list too
                Ok(list) if list.is_object() => self.keys = crate::keys::read(&list),
                _ => return false,
            },
            "trackers" => match value {
                "off" => self.block_ads = false,
                "standard" | "aggressive" => (self.block_ads, self.aggressive) = (true, value == "aggressive"),
                _ => return false,
            },
            // The whole set, comma-separated; unknown ids are dropped.
            "filters" => self.filters = filters(value.split(',')),
            // The whole list, comma-separated; what isn't a site is dropped.
            "keep_active" => self.keep_active = sites(value.split(',')),
            "sleep_minutes" => match value.parse() {
                Ok(n) if SLEEP_MINUTES.contains(&n) => self.sleep_minutes = n,
                _ => return false,
            },
            "hidden_buttons" => self.hidden_buttons = buttons(value.split(',')), // the whole list, comma-separated
            "page_zoom" => match value.parse() {
                Ok(n) if page_zoom_ok(n) => self.page_zoom = n,
                _ => return false,
            },
            "history_days" => match value.parse() {
                Ok(n) if HISTORY_DAYS.contains(&n) => self.history_days = n,
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    /// The proxy everything goes through, if any.
    pub fn proxy_url(&self) -> Option<&str> {
        match self.proxy.as_str() {
            "nook" => Some(crate::tor::address()),
            "custom" => Some(self.proxy_custom.as_str()).filter(|p| !p.is_empty()),
            id => PROXIES.iter().find(|p| p.0 == id).map(|p| p.1),
        }
    }

    /// The search engine (an ENGINES entry) for normal or private windows.
    pub fn engine(&self, private: bool) -> &'static (&'static str, &'static str, &'static str) {
        let id = if private { &self.search_private } else { &self.search };
        ENGINES.iter().find(|e| e.0 == id).unwrap_or(&ENGINES[0])
    }

    pub fn search_url(&self, private: bool) -> &'static str {
        self.engine(private).2
    }

    /// Where a search shortcut and some words ("w cats") lead: [the words, the shortcut's name, the address].
    pub fn keyed(&self, input: &str) -> Option<[String; 3]> {
        let (key, words) = input.trim().split_once(char::is_whitespace)?;
        let [_, name, url] = self.search_keys.iter().find(|k| k[0] == key.to_lowercase())?;
        let words = words.trim();
        Some([words.into(), name.clone(), url.replace("%s", &encode_query(words).replace('+', "%20"))]) // %20 works in a path too
    }

    /// Where the address bar goes for what was typed in it.
    pub fn go_url(&self, input: &str, private: bool) -> String {
        self.keyed(input).map_or_else(|| to_url(input, self.search_url(private)), |[.., url]| url)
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

/// Whether the address bar goes to this as an address instead of searching for it (see to_url). Addresses are
/// never sent for search suggestions: they can be private (a router's page, an intranet, a private repo).
pub fn is_address(input: &str) -> bool {
    const SEARCH: &str = "\0";
    !to_url(input, SEARCH).starts_with(SEARCH)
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

/// What a page's zoom is kept under: its host. Your own files share one ("file").
pub fn zoom_site(url: &str) -> Option<String> {
    let host = host(url).or(url.split_once(':').map(|u| u.0))?.to_ascii_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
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

/// Removes entries whose `url` matches, from sites.json.
pub fn forget(path: &Path, url: &str) {
    let mut list = read_list(path);
    list.retain(|s| s["url"] != url);
    write(path, &Value::Array(list));
}

/// Newest first, one entry per URL. A visit with an empty title keeps the title already known. Entries older
/// than `keep_days` go (0 keeps them all).
pub fn record_history(path: &Path, url: &str, title: &str, now: u64, keep_days: u32) {
    let mut list = read_list(path);
    let cutoff = history_cutoff(now, keep_days);
    list.retain(|e| time(e) >= cutoff);
    // Older ones go a day's worth at a time: that file is long, and older_history() leaves them out already.
    if first_line(&older_file(path)).is_some_and(|e| time(&e) + 86_400 < cutoff) {
        retain_older(path, |e| time(e) >= cutoff);
    }
    let old = list.iter().position(|e| e["url"] == url).map(|i| list.remove(i));
    let old_title = old.as_ref().map(|e| e["title"].clone()).filter(|t| t.as_str().is_some_and(|t| !t.is_empty()));
    let title = if title.is_empty() { old_title.unwrap_or_else(|| "".into()) } else { title.into() };
    let mut entry = json!({ "url": url, "title": title, "time": now });
    if let Some(icon) = old.as_ref().map(|e| &e["icon"]).filter(|i| i.is_string()) {
        entry["icon"] = icon.clone(); // set_history_icon's, kept across visits
    }
    list.insert(0, entry);
    if list.len() > MAX_HISTORY {
        match add_older(path, &list[MAX_HISTORY..]) {
            Ok(()) => list.truncate(MAX_HISTORY),
            Err(e) => eprintln!("nook: could not save older history: {e}"), // they stay where they are
        }
    }
    write(path, &Value::Array(list));
}

fn time(entry: &Value) -> u64 {
    entry["time"].as_u64().unwrap_or(0)
}

fn history_cutoff(now: u64, keep_days: u32) -> u64 {
    if keep_days > 0 { now.saturating_sub(keep_days as u64 * 86_400) } else { 0 }
}

/// What history.json has no room for: an entry per line, oldest first. A page visited again later is in it more than
/// once, or in both files; the last visit counts.
fn older_file(history: &Path) -> PathBuf {
    history.with_file_name("history-older.jsonl")
}

fn first_line(path: &Path) -> Option<Value> {
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(std::fs::File::open(path).ok()?), &mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// `entries` (newest first) as older_file()'s lines, without the pictures some carry: the history page has its site's.
fn older_lines(entries: &[Value]) -> String {
    let mut text = String::new();
    for e in entries.iter().rev() {
        let mut e = e.clone();
        if e["icon"].as_str().is_some_and(|i| i.starts_with("data:")) {
            e.as_object_mut().map(|o| o.remove("icon"));
        }
        text += &format!("{e}\n");
    }
    text
}

fn add_older(history: &Path, entries: &[Value]) -> std::io::Result<()> {
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(older_file(history))?;
    std::io::Write::write_all(&mut file, older_lines(entries).as_bytes())
}

/// Every history entry that isn't in history.json, newest first, one per URL.
pub fn older_history(history: &Path, now: u64, keep_days: u32) -> Vec<Value> {
    let cutoff = history_cutoff(now, keep_days);
    let mut seen: std::collections::HashSet<String> = read_list(history).iter().filter_map(|e| e["url"].as_str().map(String::from)).collect();
    let text = std::fs::read(older_file(history)).unwrap_or_default();
    let mut list: Vec<Value> = String::from_utf8_lossy(&text).lines().rev().filter_map(|l| serde_json::from_str(l).ok()).collect();
    list.retain(|e: &Value| time(e) >= cutoff && e["url"].as_str().is_some_and(|u| seen.insert(u.into())));
    list
}

fn retain_older(history: &Path, keep: impl Fn(&Value) -> bool) {
    let path = older_file(history);
    let Ok(text) = std::fs::read(&path) else { return };
    let text = String::from_utf8_lossy(&text);
    let kept: String = text.split_inclusive('\n').filter(|l| serde_json::from_str(l).is_ok_and(|e| keep(&e))).collect();
    if kept.len() < text.len() {
        write_older(history, &kept);
    }
}

fn write_older(history: &Path, text: &str) {
    let path = older_file(history);
    let tmp = path.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
        eprintln!("nook: could not save {}: {e}", path.display());
    }
}

/// Removes the entries `gone` says, from all of the history.
pub fn forget_history(path: &Path, gone: impl Fn(&Value) -> bool) {
    let mut list = read_list(path);
    list.retain(|e| !gone(e));
    write(path, &Value::Array(list));
    retain_older(path, |e| !gone(e));
}

/// Removes the entries from `since` on (0: all of them).
pub fn clear_history(path: &Path, since: u64) {
    if since == 0 {
        let _ = std::fs::remove_file(path);
        let _ = std::fs::remove_file(older_file(path));
    } else {
        forget_history(path, |e| time(e) >= since);
    }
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

/// What ad and mail companies add to links to know who clicked, and utm_… (which campaign it was from).
pub const TRACKERS: &[&str] = &[
    "fbclid", "gclid", "dclid", "gbraid", "wbraid", "gad_source", "gad_campaignid", "srsltid", "msclkid", "twclid", "ttclid", "yclid", "ysclid", "li_fat_id", "igshid", "igsh", "epik", "ScCid", "rdt_cid", "mc_eid", "mkt_tok",
    "_hsenc", "_hsmi", "__hssc", "__hstc", "__hsfp", "hsCtaTracking", "oly_anon_id", "oly_enc_id", "vero_id", "vero_conv", "wickedid", "rb_clickid", "ml_subscriber", "ml_subscriber_hash", "_openstat",
];

/// The address without TRACKERS, the rest of it as it was. None when it has none of them. Links to unsubscribe keep
/// them: some mail companies find you by nothing else.
pub fn clean_link(url: &str) -> Option<String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return None;
    }
    let (bare, hash) = url.split_at(url.find('#').unwrap_or(url.len()));
    let (page, query) = bare.split_once('?')?;
    let tracks = |p: &&str| {
        let name = p.split('=').next().unwrap_or(p);
        name.starts_with("utm_") || TRACKERS.contains(&name)
    };
    if page.to_ascii_lowercase().contains("unsubscribe") || !query.split('&').any(|p| tracks(&p)) {
        return None;
    }
    let kept: Vec<_> = query.split('&').filter(|p| !tracks(p)).collect();
    Some(format!("{page}{}{}{hash}", if kept.is_empty() { "" } else { "?" }, kept.join("&")))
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

/// Icons longer than this (big data: URLs) aren't copied into every history entry or bookmark; the page falls back to the
/// start page's list for those.
pub const MAX_HISTORY_ICON: usize = 8_000;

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

/// The same from the entries older than history.json's, one per URL. There can be very many, so only lines with the words
/// in them are parsed. For a thread: it still takes a moment.
pub fn suggest_older(history: &Path, query: &str, limit: usize, now: u64, keep_days: u32) -> Vec<Value> {
    // As they are in the file: in JSON, with a backslash before quotes.
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(|w| Value::from(w).to_string().trim_matches('"').to_string()).collect();
    let cutoff = history_cutoff(now, keep_days);
    let text = std::fs::read(older_file(history)).unwrap_or_default();
    let mut found: Vec<Value> = Vec::new();
    for line in String::from_utf8_lossy(&text).lines().rev() {
        if found.len() == limit {
            break;
        }
        let lower = line.to_lowercase();
        if !words.iter().all(|w| lower.contains(w.as_str())) {
            continue;
        }
        let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
        if time(&e) >= cutoff && !found.iter().any(|f| f["url"] == e["url"]) {
            found.extend(suggest(&[e], query, 1)); // the words may have been in the line's other parts
        }
    }
    found
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Imported history (`{url, title, time}`) into Nook's: one entry per URL at its latest visit, within `keep_days`.
/// Returns how many it added.
pub fn merge_history(path: &Path, imported: Vec<Value>, now: u64, keep_days: u32) -> usize {
    let mut list = read_list(path);
    list.extend(older_history(path, now, keep_days));
    let before = list.len();
    let mut at: std::collections::HashMap<String, usize> = list.iter().enumerate().filter_map(|(i, e)| Some((e["url"].as_str()?.to_string(), i))).collect();
    for e in imported {
        let Some(url) = e["url"].as_str() else { continue };
        match at.get(url) {
            Some(&i) if time(&list[i]) < time(&e) => list[i]["time"] = e["time"].clone(),
            Some(_) => {}
            None => {
                at.insert(url.into(), list.len());
                list.push(e);
            }
        }
    }
    let cutoff = history_cutoff(now, keep_days);
    list.retain(|e| time(e) >= cutoff);
    list.sort_by_key(|e| std::cmp::Reverse(time(e)));
    let added = list.len().saturating_sub(before);
    let older = list.split_off(list.len().min(MAX_HISTORY));
    write(path, &Value::Array(list)); // makes the folder
    if !older.is_empty() || older_file(path).exists() {
        write_older(path, &older_lines(&older));
    }
    added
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

/// The bytes of that; None if it isn't.
pub(crate) fn unbase64(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_end_matches('=');
    let mut out = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for chunk in text.as_bytes().chunks(4) {
        let mut n = 0;
        for (i, b) in chunk.iter().enumerate() {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return None,
            };
            n |= u32::from(v) << (18 - 6 * i);
        }
        out.extend_from_slice(&n.to_be_bytes()[1..chunk.len()]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_not_searches() {
        for a in ["github.com/me/private", "192.168.1.1/admin", "localhost:3000", "https://x", "about:blank", "intranet.corp"] {
            assert!(is_address(a), "{a}");
        }
        for q in ["rust borrow checker", "github", "what is 1.5 + 2", ""] {
            assert!(!is_address(q), "{q}");
        }
        assert!(!Settings::default().search_suggest, "off until you turn it on");
    }

    #[test]
    fn private_hosts() {
        for url in ["http://localhost:3000/", "http://192.168.1.1/admin", "http://10.0.0.5", "http://[::1]:8080/", "http://router/", "http://nas.local/", "http://user@172.20.1.1/", "http://100.64.0.1/", "http://[fd00::1]/"] {
            assert!(private_host(url), "{url}");
        }
        for url in ["http://example.com/", "http://8.8.8.8/", "http://172.32.0.1/", "http://[2001:db8::1]/", "http://localhost.example.com/"] {
            assert!(!private_host(url), "{url}");
        }
        let mut s = Settings::default();
        assert_eq!(s.secure_connections, "public", "warns before insecure public sites by default");
        assert!(!s.safe_browsing && s.js_optimize);
        assert!(!s.set("secure_connections", "strict") && s.set("secure_connections", "all"));
    }

    #[test]
    fn shields_settings() {
        let mut s = Settings::default();
        assert!(s.block_ads && !s.aggressive && s.fingerprinting && !s.block_scripts && s.cookies == "third_party" && s.blocked_count);
        assert!(s.set("trackers", "aggressive") && s.block_ads && s.aggressive);
        assert!(s.set("trackers", "off") && !s.block_ads);
        assert!(!s.set("trackers", "max") && !s.set("cookies", "some"));
        assert!(s.set("filters", "german,nope,annoyances") && s.filters == ["annoyances", "german"], "known ids, in list order");
        assert_eq!(s.toggle_shields("https://www.youtube.com/watch"), Some(false));
        assert!(!s.shields_up("https://m.youtube.com/") && s.shields_up("https://example.com/"));
        assert_eq!(s.toggle_shields("https://music.youtube.com/"), Some(true), "back up from a subdomain");
        assert!(s.shields_down.is_empty() && s.toggle_shields("nook://settings").is_none());
        assert_eq!(site("news.example.co.uk"), "example.co.uk");
        assert_eq!(site("a.b.github.com"), "github.com");
        assert_eq!(site("localhost"), "localhost");
        assert!(same_site("https://www.youtube.com/", "https://i.ytimg.com/") == false && same_site("https://www.youtube.com/", "https://s.youtube.com/x"));
    }

    #[test]
    fn site_permissions() {
        let mut all = Permissions::new();
        set_permission(&mut all, "https://meet.example.com/abc?x=1", "camera", Some(true));
        set_permission(&mut all, "https://meet.example.com/", "sound", Some(false));
        set_permission(&mut all, "nook://settings", "camera", Some(true));
        assert_eq!(permission(&all, "https://meet.example.com/other", "camera"), Some(true));
        assert_eq!(permission(&all, "http://meet.example.com/", "camera"), None, "not over an insecure connection");
        assert_eq!(permission(&all, "https://example.com/", "camera"), None, "nor its other hosts");
        assert_eq!(permissions(&json!(all)), all, "survives a restart");
        set_permission(&mut all, "https://meet.example.com/", "camera", None);
        set_permission(&mut all, "https://meet.example.com/", "sound", None);
        assert!(all.is_empty(), "nothing left behind, so nothing says you were there");
        assert!(permissions(&json!({ "file:///x": { "camera": true }, "https://a.b/": { "root": true, "camera": "yes" } })).is_empty());
    }

    #[test]
    fn appearance_settings() {
        let mut s = Settings::default();
        assert!(s.bookmarks_bar == "always" && !s.set("bookmarks_bar", "maybe") && s.set("bookmarks_bar", "newtab"));
        assert!(s.tab_layout == "vertical" && !s.set("tab_layout", "round") && s.set("tab_layout", "horizontal"));
        assert!(s.theme == "system" && !s.home_button && s.tab_pictures && s.sidebar_glass && s.set("sidebar_glass", "0") && !s.sidebar_glass && s.toolbar_glass && s.set("toolbar_glass", "0") && !s.toolbar_glass && s.tab_slide && s.set("tab_slide", "0") && !s.tab_slide && s.page_zoom == 100);
        assert!(!s.ai && s.set("ai", "1") && s.ai, "AI apps only once you say so");
        assert!(!s.ai_bookmarks && !s.ai_history && s.set("ai_history", "1") && s.ai_history && !s.ai_bookmarks, "each by itself");
        assert!(s.ai_folder.is_empty() && !s.set("ai_folder", "/"), "only through the system's own window");
        assert!(s.hidden_buttons.is_empty() && s.set("hidden_buttons", "star,more,back,star"));
        assert_eq!(s.hidden_buttons, ["back", "star"], "known buttons once each; never the ⋯ menu");
        assert!(s.set("hidden_buttons", "") && s.hidden_buttons.is_empty());
        assert!(s.set("theme", "dark") && !s.set("theme", "blue") && s.theme == "dark");
        assert!(s.set("page_zoom", "67") && s.set("page_zoom", "125") && s.page_zoom == 125);
        assert!(!s.set("page_zoom", "120") && !s.set("page_zoom", "x"), "only the zoom buttons' steps");
    }

    #[test]
    fn memory_saver_sites() {
        assert_eq!(valid_site(" https://WWW.Facebook.com:443/messages?x "), Some("facebook.com".into()));
        assert_eq!(valid_site("*.slack.com"), Some("slack.com".into()));
        assert_eq!(valid_site("localhost"), Some("localhost".into()));
        for bad in ["", "facebook", "face book.com", "a..com", "-x.com/", "évil.com"] {
            assert_eq!(valid_site(bad), None, "{bad:?}");
        }
        let mut s = Settings::default();
        assert!(!s.memory_saver && s.sleep_minutes == 15, "off by default; 15 minutes once on");
        assert!(s.set("keep_active", "facebook.com,nope,Facebook.com,mail.google.com"));
        assert_eq!(s.keep_active, ["facebook.com", "mail.google.com"]);
        assert!(s.keeps_active("https://www.facebook.com/messages/t/1"));
        assert!(s.keeps_active("https://facebook.com/"));
        assert!(!s.keeps_active("https://notfacebook.com/"), "not a subdomain");
        assert!(!s.keeps_active("https://google.com/"), "only the listed subdomain");
        assert!(!s.set("sleep_minutes", "5"), "only the offered choices");
        assert!(s.set("sleep_minutes", "60") && s.sleep_minutes == 60);
    }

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
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe, 0x00]), "//4A");
        for bytes in [&b""[..], b"f", b"fo", b"foo", &[0xff, 0xfe, 0x00, 0x10]] {
            assert_eq!(unbase64(&base64(bytes)).as_deref(), Some(bytes));
        }
        assert_eq!(unbase64("a b="), None);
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
        assert!(s.set("translate_with", "libre") && s.set("translate_to", "vi") && s.set("translate_server", "http://localhost:5000") && s.set("translate_offer", "0"));
        assert!(!s.set("translate_with", "brave") && !s.set("translate_to", "xx") && !s.set("translate_server", "ftp://x"));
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
    fn search_shortcuts() {
        let mut s = Settings::default();
        assert_eq!(s.go_url("w big cats & dogs", false), "https://en.wikipedia.org/w/index.php?search=big%20cats%20%26%20dogs");
        assert_eq!(s.go_url(" YT  music ", true), "https://www.youtube.com/results?search_query=music", "any case, private too");
        for plain in ["w", "w ", "web cats"] {
            assert!(s.go_url(plain, false).starts_with(ENGINES[0].2), "{plain}: a normal search");
        }
        assert_eq!(s.go_url("example.com", false), "https://example.com");
        let list = json!([["Docs", " Rust docs ", "https://docs.rs/%s"], ["docs", "twice", "https://a.example/%s"], ["a b", "space", "https://a.example/%s"], ["x", "no %s", "https://a.example/"], ["y", "not web", "javascript:%s"], ["z", "", "https://a.example/%s"], 3]);
        assert!(s.set("search_keys", &list.to_string()));
        assert_eq!(s.search_keys, [["docs", "Rust docs", "https://docs.rs/%s"]]);
        assert_eq!(s.go_url("docs a+b", false), "https://docs.rs/a%2Bb");
        assert!(!s.set("search_keys", "nope"));
        s.zooms.insert("example.com".into(), 1.5);
        let path = std::env::temp_dir().join(format!("nook-keys-{}.json", std::process::id()));
        write(&path, &s.to_json());
        assert_eq!(Settings::load(&path), s);
        assert!(s.set("search_keys", "[]"));
        write(&path, &s.to_json());
        assert!(Settings::load(&path).search_keys.is_empty(), "all removed: they stay gone");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(zoom_site("https://WWW.Example.com:8080/a").as_deref(), Some("example.com"));
        assert_eq!(zoom_site("file:///C:/a.pdf").as_deref(), Some("file"));
        assert_eq!(zoom_site("https://m.example.com/").as_deref(), Some("m.example.com"));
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
    fn links_are_cleaned() {
        let clean = |u| clean_link(u);
        assert_eq!(clean("https://a.com/x?fbclid=1&id=a%20b&utm_source=n#top").as_deref(), Some("https://a.com/x?id=a%20b#top"));
        assert_eq!(clean("https://a.com/?gclid=1").as_deref(), Some("https://a.com/"), "no ? left behind");
        for same in ["https://a.com/x?id=1", "https://a.com/x", "https://a.com/?q=fbclid", "https://a.com/#a?fbclid=1", "https://a.com/Unsubscribe?mkt_tok=1", "nook://settings/?utm_a=1"] {
            assert_eq!(clean(same), None, "{same}");
        }
    }

    #[test]
    fn proxies() {
        for good in ["socks5://127.0.0.1:1080", "http://proxy.example:3128", "socks5://[::1]:9050"] {
            assert!(valid_proxy(good), "{good}");
        }
        for bad in ["127.0.0.1:1080", "socks5://a", "socks5://:1", "socks5://a:0", "socks5://a:+1", "socks5://a:1 --no-sandbox", "http://u:p@a:1", "http://a:1/", "http://a\"b:1", "https://a:1"] {
            assert!(!valid_proxy(bad), "{bad}");
        }
        let mut s = Settings::default();
        assert!(s.proxy_url().is_none() && !s.set("proxy", "evil") && !s.set("proxy_custom", "evil"));
        assert!(s.set("proxy", "custom") && s.proxy_url().is_none(), "no address yet");
        assert!(s.set("proxy_custom", "http://a:1") && s.proxy_url() == Some("http://a:1"));
        assert!(s.set("proxy", "tor") && s.proxy_url() == Some("socks5://127.0.0.1:9050"));
        assert!(proxy_switches("socks5://[fd00::2]:9050").contains("EXCLUDE [fd00::2] , EXCLUDE fd00::2\""));
        assert!(proxy_switches("http://proxy.example:3128").contains("EXCLUDE proxy.example"));
        let path = temp("proxy");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"webrtc":"default"}"#).unwrap();
        assert_eq!(Settings::load(&path).webrtc, "default_public_interface_only", "the old default");
        std::fs::write(&path, r#"{"webrtc":"default","gpc":true}"#).unwrap();
        assert_eq!(Settings::load(&path).webrtc, "default", "chosen since");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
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
        // Nearly full already: visiting this many is slow on Windows, whose virus scanner looks at each write.
        let mut full: Vec<_> = (0..MAX_HISTORY - 5).rev().map(|i| json!({ "url": format!("https://x.com/{i}"), "title": "x", "time": 10 + i })).collect();
        full.last_mut().unwrap()["icon"] = "data:image/png;base64,AA".into();
        full.extend(read_list(&path));
        write(&path, &Value::Array(full));
        for i in MAX_HISTORY - 5..MAX_HISTORY + 5 {
            record_history(&path, &format!("https://x.com/{i}"), "x", 10 + i as u64, 0);
        }
        assert_eq!(read_list(&path).len(), MAX_HISTORY);
        let urls = |now, days| older_history(&path, now, days).iter().map(|e| e["url"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let x = |n: usize| format!("https://x.com/{n}");
        assert_eq!(urls(0, 0)[..5], [x(4), x(3), x(2), x(1), x(0)], "none is lost");
        let older = |query, limit, now, days| suggest_older(&path, query, limit, now, days).iter().map(|e| e["url"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(older("X.com x", 2, 0, 0), urls(0, 0)[..2], "the newest of them first");
        assert!(older("title", 9, 0, 0).is_empty() && older("x.com nothere", 9, 0, 0).is_empty(), "words of the page, not of the file");
        assert!(older("x.com", 9, 90 * 86_400, 30).is_empty(), "not past what Settings keeps");
        assert!(older_history(&path, 0, 0).iter().all(|e| e["icon"].as_str().is_none_or(|i| !i.starts_with("data:"))), "without the pictures");
        // Visited again: once, as a recent one; the next oldest makes room.
        record_history(&path, &x(3), "", 9_000, 0);
        assert_eq!((urls(0, 0)[0].clone(), urls(0, 0).contains(&x(3))), (x(5), false));
        forget_history(&path, |e| e["url"] == x(3).as_str() || e["url"] == x(4).as_str());
        assert!(!urls(0, 0).contains(&x(4)) && !urls(0, 0).contains(&x(3)), "gone from both files");
        assert_eq!(merge_history(&path, vec![json!({ "url": x(0), "title": "", "time": 1 }), json!({ "url": "https://old.com/", "title": "", "time": 2 })], 0, 0), 1);
        assert_eq!(urls(0, 0).last().unwrap(), "https://old.com/");
        assert!(!urls(86_400 + 5, 1).contains(&"https://old.com/".to_string()), "too old to show");
        record_history(&path, &x(9), "", 2 * 86_400 + 5, 1);
        assert!(!urls(0, 0).contains(&"https://old.com/".to_string()), "and off the disk a day later");
        clear_history(&path, 10);
        assert!(read_list(&path).is_empty());
        clear_history(&path, 0);
        assert!(!path.exists() && urls(0, 0).is_empty());
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
