//! Ad and tracker blocking, like Brave's: EasyList and EasyPrivacy's whole-domain rules (`||ads.example^`, ~100k) and
//! finer ones (filters.rs, ~21k) block requests, and their hiding rules, for every page (`##.ad-banner`, ~14k) or
//! one site (`news.example##.promo`, ~11k), hide the empty ad slots left behind. Each engine does the work: WebKit
//! content rules on Linux and macOS (compiled once, cached on disk by WebKit), a request filter and stylesheets on Windows.
//!
//! Nook has no HTTP client of its own, so the toolbar page downloads the lists with fetch() (their servers
//! allow it), every few days. Until the first download, the short built-in list below is used.
// shortcut: no rules that look at what a box says (`#?#…:has-text(Sponsored)`, ~300) or that run a script on the page
// (`#$#`). Upgrade to the adblock crate (+2.3 MB) for those.
use crate::filters::{self, Filters};
use std::path::Path;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

/// EasyList, EasyPrivacy, and EasyList's list against "turn off your ad blocker" walls.
pub const LISTS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
    "https://easylist-downloads.adblockplus.org/antiadblockfilters.txt",
];
/// Where Admiral's WordPress plugin gets its "you're using an adblock" wall, from the site itself. Its other
/// addresses change faster than the lists do; without this request it never starts.
const WALL: &str = "/wp-json/navy/";

/// The lists to download: the base ones above, then the optional ones chosen in Settings (store::FILTERS).
pub fn lists(filters: &[String]) -> Vec<&'static str> {
    LISTS.iter().copied().chain(crate::store::FILTERS.iter().filter(|f| filters.iter().any(|id| id == f.0)).map(|f| f.3)).collect()
}
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600); // what EasyList asks for ("Expires: 4 days")
const RETRY: Duration = Duration::from_secs(3600);

pub const DOMAINS: &[&str] = &[
    // Google ads and tracking
    "doubleclick.net", "googlesyndication.com", "googleadservices.com", "google-analytics.com",
    "googletagmanager.com", "googletagservices.com", "adservice.google.com", "pagead2.googlesyndication.com",
    // Big ad exchanges and networks
    "adnxs.com", "adsrvr.org", "amazon-adsystem.com", "criteo.com", "criteo.net", "rubiconproject.com",
    "pubmatic.com", "openx.net", "casalemedia.com", "indexww.com", "bidswitch.net", "3lift.com",
    "sharethrough.com", "smartadserver.com", "adform.net", "yieldmo.com", "media.net", "teads.tv",
    "outbrain.com", "taboola.com", "revcontent.com", "mgid.com", "zemanta.com", "adroll.com",
    "advertising.com", "ads.yahoo.com", "gemini.yahoo.com", "adcolony.com", "applovin.com",
    "inmobi.com", "smaato.net", "spotxchange.com", "springserve.com", "lijit.com", "sovrn.com",
    "33across.com", "gumgum.com", "contextweb.com", "districtm.io", "emxdgt.com", "adsafeprotected.com",
    "moatads.com", "doubleverify.com", "serving-sys.com", "flashtalking.com", "popads.net",
    "propellerads.com", "exoclick.com", "adsterra.com", "hilltopads.net",
    // Social ad pixels
    "ads-twitter.com", "ads.linkedin.com", "px.ads.linkedin.com", "analytics.tiktok.com", "ads.tiktok.com",
    "ads.reddit.com", "ct.pinterest.com", "connect.facebook.net",
    // Analytics and session recording
    "scorecardresearch.com", "quantserve.com", "quantcount.com", "hotjar.com", "hotjar.io",
    "mouseflow.com", "fullstory.com", "crazyegg.com", "clarity.ms", "bat.bing.com", "mixpanel.com",
    "segment.io", "chartbeat.com", "chartbeat.net", "newrelic.com", "nr-data.net", "kissmetrics.com",
    "optimizely.com", "branch.io", "app-measurement.com", "mc.yandex.ru",
];

/// Off in settings: the Windows filter checks this per request; Linux and macOS remove their rules instead.
pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// Aggressive: a site's own requests to listed domains are blocked too (Standard blocks only other sites').
pub static AGGRESSIVE: AtomicBool = AtomicBool::new(false);
/// Sites with Shields down, for the Windows filter (Linux and macOS take the rules off those tabs instead).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static DOWN: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Takes Settings' Shields choices. Returns whether Aggressive changed, which Linux and macOS compile into their
/// rules (the caller rebuilds them).
pub fn configure(s: &crate::store::Settings) -> bool {
    ENABLED.store(s.block_ads, Ordering::Relaxed);
    if let Ok(mut down) = DOWN.write() {
        down.clone_from(&s.shields_down);
    }
    AGGRESSIVE.swap(s.aggressive, Ordering::Relaxed) != s.aggressive
}

/// The downloaded lists, kept as files in Nook's adblock folder, one rule per line, sorted.
#[derive(Default)]
pub struct Rules {
    pub domains: Vec<String>,
    /// The finer blocking rules and the exceptions (filters.rs), in lower case.
    pub net: Vec<String>,
    pub hide: Vec<String>,
    /// Hiding rules for some sites (`a.example,b.example##.promo`), and what stays on show there (`#@#`).
    pub sites: Vec<String>,
}

/// Picks the rules Nook uses out of Adblock Plus filter lists; None unless every list looks like one.
pub fn parse(lists: &[String]) -> Option<Rules> {
    use std::collections::BTreeSet;
    let (mut block, mut net, mut hide, mut unhide, mut sites) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for (i, list) in lists.iter().enumerate() {
        if !list.starts_with("[Adblock Plus") {
            if i < LISTS.len() {
                return None;
            }
            continue; // an optional list that didn't download right doesn't hold up the others
        }
        for line in list.lines().map(str::trim).filter(|l| !l.starts_with(['!', '['])) {
            if let Some(domain) = line.strip_prefix("||").and_then(|r| r.strip_suffix('^')).filter(|d| valid_domain(d)) {
                block.insert(domain);
            } else if let Some(selector) = line.strip_prefix("##") {
                hide.extend(Some(selector).filter(|s| valid_selector(s)));
            } else if let Some((on, selector)) = line.split_once("#@#") {
                unhide.insert(selector); // shown on some site: not hidden on every page
                sites.extend(Some(line).filter(|_| !on.is_empty() && valid_selector(selector)));
            } else if let Some((on, selector)) = line.split_once("##") {
                // Only for sites it names: "everywhere but there" isn't worth the risk.
                sites.extend(Some(line).filter(|_| on.split(',').any(|s| !s.starts_with('~')) && valid_selector(selector)));
            } else if !["#?#", "#$#", "#@?#", "#@$#"].iter().any(|mark| line.contains(mark)) {
                let line = line.to_ascii_lowercase();
                if filters::parse(&line).is_some() || filters::shows_all(&line).is_some_and(valid_domain) {
                    net.insert(line);
                }
            }
        }
    }
    let rules = Rules {
        domains: block.into_iter().map(String::from).collect(),
        net: net.into_iter().collect(),
        hide: hide.difference(&unhide).map(|s| s.to_string()).collect(),
        sites: sites.into_iter().map(String::from).collect(),
    };
    (rules.domains.len() > 1000).then_some(rules) // a truncated download isn't worth swapping in
}

fn valid_domain(d: &str) -> bool {
    d.len() <= 253 && d.contains('.') && !d.starts_with(['.', '-']) && !d.ends_with(['.', '-']) && d.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}

/// Selectors go into a stylesheet on Windows: nothing that could end the rule or start another.
fn valid_selector(s: &str) -> bool {
    !s.is_empty() && s.len() <= 500 && !s.contains(['{', '}', ';', '@', '\\', '<']) && !s.contains("/*")
}

fn read_lines(dir: &Path, name: &str) -> Vec<String> {
    std::fs::read_to_string(dir.join(name)).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default()
}

/// The lists last downloaded, from the adblock folder (empty before the first download).
fn saved_rules(dir: &Path) -> Rules {
    Rules { domains: read_lines(dir, "domains.txt"), net: read_lines(dir, "net.txt"), hide: read_lines(dir, "hide.txt"), sites: read_lines(dir, "sites.txt") }
}

/// Saves freshly downloaded lists (`lists`: the JSON array of their texts, from toolbar.js's fetchLists) and
/// puts them to use; `ready` runs once the engines have them. Bad or partial downloads are ignored.
pub fn update(dir: &Path, lists: &str, wanted: &[&str], ready: Box<dyn FnOnce()>) {
    let Some(rules) = serde_json::from_str::<Vec<String>>(lists).ok().and_then(|l| parse(&l)) else {
        eprintln!("nook: ad blocking lists didn't download whole; trying again later");
        return;
    };
    let save = |name: &str, lines: &[String]| {
        let (path, tmp) = (dir.join(name), dir.join(format!("{name}.tmp")));
        std::fs::create_dir_all(dir).and_then(|_| std::fs::write(&tmp, lines.join("\n"))).and_then(|_| std::fs::rename(&tmp, &path))
    };
    let sources = wanted.iter().map(|u| u.to_string()).collect::<Vec<_>>();
    let files = [("hide.txt", &rules.hide), ("sites.txt", &rules.sites), ("net.txt", &rules.net), ("domains.txt", &rules.domains), ("lists.txt", &sources)];
    if let Err(e) = files.into_iter().try_for_each(|(name, lines)| save(name, lines)) {
        eprintln!("nook: could not save ad blocking lists: {e}");
        return;
    }
    rebuild(dir, rules, ready);
}

thread_local! {
    static NEXT_FETCH: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Whether to download the lists now: they're missing, four days old, or not the `wanted` ones (a list was turned on
/// or off in Settings). Asks at most once an hour, so a failed download (offline) is retried later rather than
/// every minute.
pub fn should_fetch(dir: &Path, wanted: &[&str]) -> bool {
    let now = Instant::now();
    if NEXT_FETCH.get().is_some_and(|next| now < next) {
        return false;
    }
    NEXT_FETCH.set(Some(now + RETRY));
    // Nook before 2.3 didn't keep net.txt.
    if read_lines(dir, "lists.txt") != wanted || !dir.join("net.txt").exists() {
        return true;
    }
    let modified = std::fs::metadata(dir.join("domains.txt")).and_then(|m| m.modified());
    modified.map_or(true, |t| SystemTime::now().duration_since(t).unwrap_or_default() > MAX_AGE)
}

/// The lists changed in Settings: the next should_fetch asks now, not after its hourly wait.
pub fn fetch_soon() {
    NEXT_FETCH.set(None);
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // used by the Windows filter and the tests
fn in_builtin(host: &str) -> bool {
    DOMAINS.iter().any(|d| host == *d || host.strip_suffix(*d).is_some_and(|rest| rest.ends_with('.')))
}

/// A sorted list of domains in one string, one per line, searched in place: about 2 MB for EasyList's 95k,
/// where a set of separate strings would take twice that.
#[derive(Default)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub struct Domains {
    text: String,
    starts: Vec<u32>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
impl Domains {
    pub const fn new() -> Self {
        Domains { text: String::new(), starts: Vec::new() }
    }

    pub fn from_sorted(text: String) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i as u32 + 1));
        if text.is_empty() {
            starts.clear();
        }
        Domains { text, starts }
    }

    fn contains(&self, domain: &str) -> bool {
        let line = |&start: &u32| self.text[start as usize..].split('\n').next().unwrap_or("");
        self.starts.binary_search_by(|s| line(s).cmp(domain)).is_ok()
    }

    /// The host or any domain it's under: ads.example.com is blocked by example.com.
    pub fn blocks(&self, host: &str) -> bool {
        let mut rest = host;
        loop {
            if self.contains(rest) {
                return true;
            }
            match rest.split_once('.') {
                Some((_, parent)) if parent.contains('.') => rest = parent,
                _ => return false,
            }
        }
    }
}

/// The downloaded domains, for the Windows request filter.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static LIST: RwLock<Domains> = RwLock::new(Domains::new());
/// The finer rules, for the same.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static NET: RwLock<Filters> = RwLock::new(Filters::new());
/// The hiding rules for the Windows stylesheets: every page's selectors, the sites that don't get those, and each site's.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static HIDE: RwLock<(String, Vec<String>, String)> = RwLock::new((String::new(), Vec::new(), String::new()));

#[cfg_attr(not(target_os = "windows"), allow(dead_code))] // used by the Windows filter and the tests
pub fn blocked(url: &str) -> bool {
    let Some(host) = crate::store::host(url) else { return false };
    let host = host.to_ascii_lowercase();
    in_builtin(&host) || LIST.read().is_ok_and(|list| list.blocks(&host))
}

/// Whether the Windows filter blocks a request for `url`, of a `kind` in filters.rs, by the page at `page`, or by `from`: the frame in it
/// that asks. Never with Shields down there. In Standard mode the page's own site may use its listed domains; the finer rules say
/// themselves whose requests they're about.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn blocks(page: &str, from: &str, url: &str, kind: u16) -> bool {
    if !ENABLED.load(Ordering::Relaxed) || DOWN.read().is_ok_and(|down| crate::store::listed(&down, page)) {
        return false;
    }
    if url.split(['?', '#']).next().is_some_and(|u| u.contains(WALL)) {
        return true;
    }
    let host = crate::store::host(from).unwrap_or_default().to_ascii_lowercase();
    let verdict = NET.read().ok().and_then(|net| net.verdict(url, &host, !crate::store::same_site(from, url), kind));
    // A new tab is only for the finer rules: a link to a listed site is still yours to follow.
    verdict.unwrap_or_else(|| kind != filters::POPUP && blocked(url) && (AGGRESSIVE.load(Ordering::Relaxed) || !crate::store::same_site(page, url)))
}

/// The selectors `rules` (Rules::sites) hide on `host`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn hidden_on<'a>(rules: &'a str, host: &str) -> Vec<&'a str> {
    let on = |mark: &str| rules.lines().filter_map(|l| l.split_once(mark)).filter(|(sites, _)| filters::lists_site(sites.split(','), host)).map(|r| r.1).collect::<Vec<_>>();
    let shown = on("#@#");
    let mut hide = on("##");
    hide.retain(|s| !shown.contains(s));
    hide
}

/// The rules as WebKit content rules (the format Safari content blockers use), in lists of at most 50,000
/// rules, the most older WebKits accept in one.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn webkit_rules(rules: &Rules, aggressive: bool) -> Vec<String> {
    let mut domains: Vec<&str> = DOMAINS.iter().copied().chain(rules.domains.iter().map(String::as_str)).collect();
    domains.sort_unstable();
    domains.dedup();
    // Written as text: a serde_json::Value per rule took ~330 MB for ~110k rules, which the allocator then kept.
    let text = |s: &str| serde_json::to_string(s).unwrap_or_default(); // a JSON string, quoted and escaped
    // Standard: other sites' requests only (WebKit's "third-party" is another registrable domain than the page's).
    let party = if aggressive { "" } else { r#","load-type":["third-party"]"# };
    let block = domains.into_iter().map(|d| {
        let filter = format!("^[^:]+://+([^:/]+\\.)?{}[:/]", d.replace('.', "\\."));
        format!(r#"{{"trigger":{{"url-filter":{}{party}}},"action":{{"type":"block"}}}}"#, text(&filter))
    });
    let (except, finer): (Vec<_>, Vec<_>) = rules.net.iter().filter_map(|l| filters::parse(l)).partition(|r| r.except);
    let mut except: Vec<_> = except.iter().flat_map(|r| r.webkit()).collect();
    except.push(format!(r#"{{"trigger":{{"url-filter":"^https?://[^?#]+{WALL}"}},"action":{{"type":"block"}}}}"#)); // no exception to this one
    // Web pages only, not Nook's own. WebKit skips any selector it can't parse, one rule each.
    let hide = |s: &str, on: &str| format!(r#"{{"trigger":{{"url-filter":"^https?://"{on}}},"action":{{"type":"css-display-none","selector":{}}}}}"#, text(s));
    let all_shown: Vec<_> = rules.net.iter().filter_map(|l| filters::shows_all(l)).map(|d| format!("*{d}")).collect();
    let but = if all_shown.is_empty() { Vec::new() } else { vec![format!(r#"{{"trigger":{{"url-filter":".*","if-domain":{}}},"action":{{"type":"ignore-previous-rules"}}}}"#, serde_json::json!(all_shown))] };
    // shortcut: a site's own "#@#" is left out, as WebKit can't show one thing again; such a rule for the same site is rare.
    let sites = rules.sites.iter().filter(|l| !l.contains("#@#")).filter_map(|l| l.split_once("##")).filter_map(|(on, selector)| {
        let on: Vec<_> = on.split(',').filter(|d| !d.is_empty() && !d.ends_with(".*")).collect();
        let named = !on.is_empty() && on.iter().all(|d| !d.starts_with('~')); // WebKit can't have both
        named.then(|| hide(selector, &format!(r#","if-domain":{}"#, serde_json::json!(on.iter().map(|d| format!("*{d}")).collect::<Vec<_>>()))))
    });
    // An exception only undoes what's in the same list as it, so each gets them all.
    let lists = |rules: Vec<String>, last: &[String]| rules.chunks(50_000 - last.len()).map(|chunk| format!("[{}]", chunk.iter().chain(last).map(String::as_str).collect::<Vec<_>>().join(","))).collect::<Vec<_>>();
    let mut out = lists(block.chain(finer.iter().flat_map(|r| r.webkit())).collect(), &except);
    out.extend(lists(rules.hide.iter().map(|s| hide(s, "")).collect(), &but));
    out.extend(lists(sites.collect(), &[]));
    out
}

/// The Windows stylesheet for every page, as a script for each new tab; None until the lists have downloaded, or when off.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn hide_script() -> Option<String> {
    let hide = HIDE.read().ok()?;
    let (all, but, _) = &*hide;
    if all.is_empty() || !ENABLED.load(Ordering::Relaxed) {
        return None;
    }
    // Nook's own pages aren't hidden from.
    let pages = crate::INTERNAL_PAGES.join("|");
    // Not on sites with Shields down (as they were when the tab opened: the Shields switch reopens its tab).
    let down = serde_json::json!(DOWN.read().ok()?.iter().chain(but).collect::<Vec<_>>());
    Some(format!("(() => {{ const h = location.hostname; if (/^nook\\.({pages})$/.test(h) || {down}.some((s) => h === s || h.endsWith('.' + s))) return; {} }})()", style(all)))
}

/// The same for what's hidden on the site at `url` only, run as its page starts.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn site_script(url: &str) -> Option<String> {
    let host = crate::store::host(url).filter(|_| crate::is_web(url) && crate::internal(url).is_none())?.to_ascii_lowercase();
    let hide = HIDE.read().ok()?;
    let hide = hidden_on(&hide.2, &host);
    (!hide.is_empty()).then(|| format!("(() => {{ {} }})()", style(&hide.join("\n"))))
}

/// One rule per selector: one Edge can't parse then drops only its own rule. Adopted, so it needs no <head> to exist yet.
fn style(selectors: &str) -> String {
    format!(
        "const s = new CSSStyleSheet(); s.replaceSync({}.split('\\n').map((x) => x + '{{display:none!important}}').join('')); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s];",
        serde_json::Value::from(selectors)
    )
}

/// Linux and macOS: WebKit caches the compiled lists on disk (as nook-ads-0, -1…), so they're compiled only
/// when the lists change. The "compiled" file says how many there are and which Nook made them (a new one
/// may have a new built-in list).
#[cfg(not(target_os = "windows"))]
mod cached {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Done = Box<dyn FnOnce(bool)>;
    const STAMP: &str = "compiled";

    /// Which Nook compiled the lists, and how (Aggressive or not): another means compiling them again.
    fn stamp() -> String {
        format!("{}{}", env!("CARGO_PKG_VERSION"), if AGGRESSIVE.load(Ordering::Relaxed) { "a" } else { "" })
    }

    /// Runs step(i)…step(n - 1) in turn, each once the one before succeeds; then done(whether all did).
    fn each(i: usize, n: usize, step: Rc<dyn Fn(usize, Done)>, done: Done) {
        if i == n {
            return done(true);
        }
        let next = step.clone();
        step(i, Box::new(move |ok| if ok { each(i + 1, n, next, done) } else { done(false) }));
    }

    pub fn start(dir: &Path, ready: Box<dyn FnOnce()>) {
        let stamp = std::fs::read_to_string(dir.join(STAMP)).unwrap_or_default();
        let count = stamp.strip_prefix(&self::stamp()).and_then(|n| n.trim().parse().ok());
        let dir = dir.to_path_buf();
        let from_files = move |dir: &Path, ready| rebuild(dir, saved_rules(dir), ready);
        let Some(n) = count else { return from_files(&dir, ready) };
        let store = dir.clone();
        let loaded: Done = Box::new(move |ok| {
            if ok {
                super::platform::keep(n);
                ready();
            } else {
                from_files(&dir, ready);
            }
        });
        each(0, n, Rc::new(move |i, done| super::platform::load(&store, i, done)), loaded);
    }

    /// Compiles the saved lists again (Aggressive changed).
    pub fn recompile(dir: &Path, ready: Box<dyn FnOnce()>) {
        rebuild(dir, saved_rules(dir), ready);
    }

    pub fn rebuild(dir: &Path, rules: Rules, ready: Box<dyn FnOnce()>) {
        let _ = std::fs::remove_file(dir.join(STAMP)); // out of date until the new lists have compiled
        let fallback = !rules.domains.is_empty();
        let lists = RefCell::new(webkit_rules(&rules, AGGRESSIVE.load(Ordering::Relaxed)));
        drop(rules);
        let n = lists.borrow().len();
        let (store, dir) = (dir.to_path_buf(), dir.to_path_buf());
        let compiled: Done = Box::new(move |ok| {
            if ok {
                let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(STAMP), format!("{} {n}", self::stamp())));
                super::platform::keep(n);
                ready();
            } else if fallback {
                eprintln!("nook: ad blocking lists failed to compile; using the built-in list");
                rebuild(&dir, Rules::default(), ready);
            } else {
                eprintln!("nook: ad blocking rules failed to compile");
            }
        });
        let step = move |i: usize, done| super::platform::save(&store, i, std::mem::take(&mut lists.borrow_mut()[i]), done);
        each(0, n, Rc::new(step), compiled);
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::{cell::RefCell, ffi::CString, path::Path, ptr::null_mut};
    use webkit2gtk::glib::translate::ToGlibPtr;
    use webkit2gtk::{ffi, gio, glib};
    use wry::{WebView, WebViewExtUnix};

    type Filter = *mut ffi::WebKitUserContentFilter;
    thread_local! {
        /// The compiled lists, by number; null where one hasn't loaded.
        static FILTERS: RefCell<Vec<Filter>> = const { RefCell::new(Vec::new()) };
    }

    struct Job {
        at: usize,
        done: Box<dyn FnOnce(bool)>,
    }

    /// SAFETY: `data` is a Job leaked by load() or save(), reclaimed exactly once here; `filter` and `error`
    /// come from GIO (either may be null).
    unsafe fn finish(data: glib::ffi::gpointer, filter: Filter, error: *mut glib::ffi::GError) {
        let job = unsafe { Box::from_raw(data as *mut Job) };
        if !error.is_null() {
            unsafe { glib::ffi::g_error_free(error) };
        }
        if filter.is_null() {
            return (job.done)(false);
        }
        FILTERS.with(|f| {
            let mut f = f.borrow_mut();
            if f.len() <= job.at {
                f.resize(job.at + 1, null_mut());
            }
            let old = std::mem::replace(&mut f[job.at], filter);
            if !old.is_null() {
                unsafe { ffi::webkit_user_content_filter_unref(old) };
            }
        });
        (job.done)(true)
    }
    unsafe extern "C" fn saved(store: *mut glib::gobject_ffi::GObject, result: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
        let mut error = null_mut();
        // SAFETY: GIO's own arguments, as finish() needs them.
        unsafe { finish(data, ffi::webkit_user_content_filter_store_save_finish(store as _, result, &mut error), error) }
    }
    unsafe extern "C" fn loaded(store: *mut glib::gobject_ffi::GObject, result: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
        let mut error = null_mut();
        // SAFETY: as above.
        unsafe { finish(data, ffi::webkit_user_content_filter_store_load_finish(store as _, result, &mut error), error) }
    }

    /// Runs `call` with the filter store in `dir`, the list's name and the Job its callback reclaims.
    fn with_store(dir: &Path, at: usize, done: Box<dyn FnOnce(bool)>, call: impl FnOnce(*mut ffi::WebKitUserContentFilterStore, &CString, glib::ffi::gpointer)) {
        let (Ok(path), Ok(id)) = (CString::new(dir.to_string_lossy().as_bytes()), CString::new(format!("nook-ads-{at}"))) else { return done(false) };
        // SAFETY: plain GObject calls; GIO keeps the store alive until the callback has run.
        unsafe {
            let store = ffi::webkit_user_content_filter_store_new(path.as_ptr());
            call(store, &id, Box::into_raw(Box::new(Job { at, done })) as _);
            glib::gobject_ffi::g_object_unref(store as _);
        }
    }

    pub fn load(dir: &Path, at: usize, done: Box<dyn FnOnce(bool)>) {
        // SAFETY: valid store and name; `loaded` reclaims the Job.
        with_store(dir, at, done, |store, id, job| unsafe { ffi::webkit_user_content_filter_store_load(store, id.as_ptr(), null_mut(), Some(loaded), job) });
    }

    pub fn save(dir: &Path, at: usize, json: String, done: Box<dyn FnOnce(bool)>) {
        let bytes = glib::Bytes::from_owned(json.into_bytes());
        with_store(dir, at, done, |store, id, job| {
            let source: *mut glib::ffi::GBytes = bytes.to_glib_none().0;
            // SAFETY: valid store, name and bytes (WebKit takes its own reference); `saved` reclaims the Job.
            unsafe { ffi::webkit_user_content_filter_store_save(store, id.as_ptr(), source, null_mut(), Some(saved), job) }
        });
    }

    /// Drops lists past the first `n` (left from a longer set).
    pub fn keep(n: usize) {
        FILTERS.with(|f| {
            let mut f = f.borrow_mut();
            let n = n.min(f.len());
            for old in f.drain(n..) {
                if !old.is_null() {
                    // SAFETY: a filter finish() stored, released once.
                    unsafe { ffi::webkit_user_content_filter_unref(old) };
                }
            }
        });
    }

    pub fn apply(view: &WebView, on: bool) {
        use webkit2gtk::WebViewExt;
        let Some(manager) = view.webview().user_content_manager() else { return };
        let manager: *mut ffi::WebKitUserContentManager = manager.to_glib_none().0;
        // SAFETY: `manager` is alive (held by the webview); FILTERS holds only valid filters or null.
        unsafe {
            ffi::webkit_user_content_manager_remove_all_filters(manager);
            if on {
                FILTERS.with(|f| f.borrow().iter().filter(|f| !f.is_null()).for_each(|&f| ffi::webkit_user_content_manager_add_filter(manager, f)));
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_foundation::{NSError, NSString};
    use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore};
    use std::{cell::{Cell, RefCell}, path::Path};
    use wry::{WebView, WebViewExtMacOS};

    type Done = Box<dyn FnOnce(bool)>;
    thread_local! {
        /// The compiled lists, by number.
        static RULES: RefCell<Vec<Option<Retained<WKContentRuleList>>>> = const { RefCell::new(Vec::new()) };
    }

    /// The completion handler for list number `at`: keeps the list, then reports.
    fn finished(at: usize, done: Done) -> block2::RcBlock<dyn Fn(*mut WKContentRuleList, *mut NSError)> {
        let done = Cell::new(Some(done));
        block2::RcBlock::new(move |list: *mut WKContentRuleList, _error: *mut NSError| {
            // SAFETY: WebKit passes a valid list (or null on failure) and retains it for the call.
            let ok = match unsafe { Retained::retain(list) } {
                Some(list) => {
                    RULES.with(|r| {
                        let mut r = r.borrow_mut();
                        if r.len() <= at {
                            r.resize(at + 1, None);
                        }
                        r[at] = Some(list);
                    });
                    true
                }
                None => false,
            };
            if let Some(done) = done.take() {
                done(ok);
            }
        })
    }

    fn store() -> Option<Retained<WKContentRuleListStore>> {
        // SAFETY: called on the main thread (checked).
        unsafe { WKContentRuleListStore::defaultStore(MainThreadMarker::new()?) }
    }

    pub fn load(_dir: &Path, at: usize, done: Done) {
        let Some(store) = store() else { return done(false) };
        // SAFETY: non-null arguments; the handler runs on the main thread.
        unsafe { store.lookUpContentRuleListForIdentifier_completionHandler(Some(&NSString::from_str(&format!("nook-ads-{at}"))), Some(&finished(at, done))) }
    }

    pub fn save(_dir: &Path, at: usize, json: String, done: Done) {
        let Some(store) = store() else { return done(false) };
        // SAFETY: as above.
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str(&format!("nook-ads-{at}"))),
                Some(&NSString::from_str(&json)),
                Some(&finished(at, done)),
            )
        }
    }

    pub fn keep(n: usize) {
        RULES.with(|r| r.borrow_mut().truncate(n));
    }

    pub fn apply(view: &WebView, on: bool) {
        // SAFETY: main-thread calls on a live webview's configuration.
        unsafe {
            let controller = view.webview().configuration().userContentController();
            controller.removeAllContentRuleLists();
            if on {
                RULES.with(|r| r.borrow().iter().flatten().for_each(|list| controller.addContentRuleList(list)));
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{Domains, HIDE, LIST, NET, Rules};
    use crate::filters::{self, Filters};
    use std::{cell::RefCell, path::Path, rc::Rc};
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler, WebResourceRequestedEventHandler, take_pwstr};
    use windows::core::{PWSTR, w};
    use wry::{WebView, WebViewExtWindows};

    pub fn start(dir: &Path, ready: Box<dyn FnOnce()>) {
        rebuild(dir, super::saved_rules(dir), ready);
    }

    pub fn rebuild(_dir: &Path, rules: Rules, ready: Box<dyn FnOnce()>) {
        let but = rules.net.iter().filter_map(|l| filters::shows_all(l)).map(String::from).collect();
        let net = Filters::of(rules.net.join("\n"));
        if let (Ok(mut list), Ok(mut hide), Ok(mut finer)) = (LIST.write(), HIDE.write(), NET.write()) {
            *list = Domains::from_sorted(rules.domains.join("\n"));
            *hide = (rules.hide.join("\n"), but, rules.sites.join("\n"));
            *finer = net;
        }
        ready();
    }

    fn kind(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> u16 {
        match context {
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => filters::FRAME,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => filters::STYLE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => filters::IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_TEXT_TRACK => filters::MEDIA,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => filters::FONT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => filters::SCRIPT,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE => filters::FETCH,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => filters::SOCKET,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => filters::PING,
            _ => filters::OTHER,
        }
    }

    /// Installs the request filter once per webview; ENABLED decides per request, so `on` isn't needed here.
    /// `blocked` runs for each request it blocks (the Shields button's count).
    pub fn install(view: &WebView, blocked: impl Fn() + 'static) {
        let (webview, env) = (view.webview(), view.environment());
        // Where the tab itself is going: that isn't blocked, only what pages ask for.
        let going = Rc::new(RefCell::new(String::new()));
        let to = going.clone();
        let starts = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let mut uri = PWSTR::null();
            // SAFETY: as below.
            unsafe { args.map_or(Ok(()), |a| a.Uri(&mut uri))? };
            to.replace(take_pwstr(uri));
            Ok(())
        }));
        let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| {
            let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
            if !super::ENABLED.load(super::Ordering::Relaxed) {
                return Ok(());
            }
            let (mut uri, mut page, mut from, mut context) = (PWSTR::null(), PWSTR::null(), PWSTR::null(), Default::default());
            // SAFETY: COM calls on objects WebView2 handed us; `take_pwstr` frees the strings.
            unsafe {
                let request = args.Request()?;
                request.Uri(&mut uri)?;
                args.ResourceContext(&mut context)?;
                sender.Source(&mut page)?; // the top page's address, whichever frame asked
                let _ = request.Headers()?.GetHeader(w!("Referer"), &mut from); // the frame's, unless its site keeps it to itself
                let (uri, page, from) = (take_pwstr(uri), take_pwstr(page), take_pwstr(from));
                let kind = kind(context);
                if kind == filters::FRAME && *going.borrow() == uri {
                    return Ok(());
                }
                if super::blocks(&page, if from.is_empty() { &page } else { &from }, &uri, kind) {
                    args.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?)?;
                    blocked();
                }
            }
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview.
        let result = unsafe {
            webview
                .AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                .and_then(|_| webview.add_WebResourceRequested(&handler, &mut token))
                .and_then(|_| webview.add_NavigationStarting(&starts, &mut token))
        };
        if let Err(e) = result {
            eprintln!("nook: ad blocking unavailable: {e}");
        }
    }

    /// Whether the new window or tab a page wants is an ad's.
    pub fn blocks_popup(opener: &ICoreWebView2, url: &str) -> bool {
        let mut page = PWSTR::null();
        // SAFETY: a COM call on the live webview that asks; `take_pwstr` frees the string.
        let page = unsafe { opener.Source(&mut page) }.map(|_| take_pwstr(page)).unwrap_or_default();
        super::blocks(&page, &page, url, filters::POPUP)
    }

    /// A page starts: what the lists hide on its site. (The rest is in each page already: hide_script.)
    pub fn apply(view: &WebView, on: bool) {
        if let Some(js) = view.url().ok().filter(|_| on).and_then(|url| super::site_script(&url)) {
            let _ = view.evaluate_script(&js);
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub use cached::{rebuild, recompile, start};
pub use platform::apply;
#[cfg(target_os = "windows")]
pub use platform::{blocks_popup, install, rebuild, start};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_listed_domains_and_subdomains_only() {
        assert!(blocked("https://doubleclick.net/x"));
        assert!(blocked("https://stats.g.doubleclick.net:443/x?y"));
        assert!(!blocked("https://notdoubleclick.net/"), "not a subdomain");
        assert!(!blocked("https://github.com/doubleclick.net"), "path doesn't count");
        let quoted = r#"a[title="x\y"]"#;
        let lists = webkit_rules(&Rules { hide: vec![".ad".into(), quoted.into()], sites: vec!["youtube.com,~m.youtube.com##.no".into(), "youtube.com###masthead-ad".into(), "youtube.com#@#.x".into()], net: vec!["@@||a.example^$generichide".into(), "/ads/*.js$script".into(), "@@/ads/ok.js".into()], ..Rules::default() }, true);
        assert_eq!(lists.len(), 3);
        let [rules, hide, sites]: [serde_json::Value; 3] = std::array::from_fn(|i| serde_json::from_str(&lists[i]).unwrap());
        assert_eq!(rules[0]["trigger"]["url-filter"], "^[^:]+://+([^:/]+\\.)?33across\\.com[:/]");
        assert_eq!(rules[0]["action"]["type"], "block");
        let rules = rules.as_array().unwrap();
        let last: Vec<_> = rules[rules.len() - 3..].iter().map(|r| r["action"]["type"].as_str().unwrap()).collect();
        assert_eq!(last, ["block", "ignore-previous-rules", "block"], "the finer rules, their exceptions, then WALL");
        assert_eq!((&hide[0]["action"]["selector"], &hide[1]["action"]["selector"]), (&".ad".into(), &quoted.into()), "escaped");
        assert_eq!(hide[1]["trigger"]["url-filter"], "^https?://");
        assert_eq!((&hide[2]["action"]["type"], &hide[2]["trigger"]["if-domain"][0]), (&"ignore-previous-rules".into(), &"*a.example".into()));
        assert_eq!(sites.as_array().unwrap().len(), 1);
        assert_eq!(sites[0]["trigger"]["if-domain"][0], "*youtube.com", "YouTube's only on YouTube");
    }

    #[test]
    fn sorts_a_lists_rules() {
        let mut list = String::from("[Adblock Plus 2.0]\n! comment\n||ads.example.com^\n||tracker.example^\n||safe.example^\n@@||safe.example/ok^\n@@||safe.example^$document\n/banner/*$image\n/^ads?[0-9]/\n");
        list += "||path.example/ads/\n||opts.example^$third-party\n||UPPER.example^\n||*.wild^\n";
        list += "##.ad-banner\n##div[id^=\"ad_\"]\n##.shown-somewhere\nsite.example#@#.shown-somewhere\nsite.example##.only-here\n##x{}\n##a;b\n";
        list += "youtube.com###masthead-ad\nm.youtube.com,youtube.com##ytd-ad-slot-renderer\nexample.com,~youtube.com##.no\na.example.com##.too\nexample.com#?#.x:has-text(Ad)\n~a.example##.everywhere-else\nyoutube.com#@#.shown-somewhere\n";
        list += &(0..1000).map(|i| format!("||filler{i}.example^\n")).collect::<String>();
        let rules = parse(&[list]).unwrap();
        assert!(rules.domains.contains(&"ads.example.com".into()) && rules.domains.contains(&"tracker.example".into()));
        for finer in ["path.example", "opts.example", "UPPER.example", "*.wild"] {
            assert!(!rules.domains.iter().any(|d| d.contains(finer)), "{finer}");
        }
        assert_eq!(rules.net, ["/banner/*$image", "@@||safe.example/ok^", "||*.wild^", "||opts.example^$third-party", "||path.example/ads/", "||upper.example^"]);
        assert_eq!(rules.hide, ["##.ad-banner", "##div[id^=\"ad_\"]"].map(|s| s[2..].to_string()));
        let sites = rules.sites.join("\n");
        assert_eq!(hidden_on(&sites, "www.youtube.com"), ["ytd-ad-slot-renderer", "#masthead-ad"], "YouTube's own, not other sites'");
        assert_eq!((hidden_on(&sites, "site.example"), hidden_on(&sites, "notsite.example")), (vec![".only-here"], vec![]));
        assert_eq!((hidden_on(&sites, "a.example.com"), hidden_on(&sites, "example.com")), (vec![".too", ".no"], vec![".no"]));
        assert!(rules.domains.windows(2).all(|w| w[0] < w[1]), "sorted, for Domains");
        assert!(parse(&["<html>".into()]).is_none(), "an error page isn't a list");
        assert!(parse(&["[Adblock Plus 2.0]\n||a.example^".into()]).is_none(), "a cut-off download isn't swapped in");
    }

    #[test]
    fn standard_blocks_other_sites_only() {
        let rules: serde_json::Value = serde_json::from_str(&webkit_rules(&Rules::default(), false)[0]).unwrap();
        assert_eq!(rules[0]["trigger"]["load-type"][0], "third-party");
        assert!(blocks("https://news.example/", "https://news.example/", "https://doubleclick.net/ad.js", filters::SCRIPT));
        assert!(!blocks("https://www.doubleclick.net/", "https://www.doubleclick.net/", "https://stats.doubleclick.net/x", filters::SCRIPT), "the site's own, in Standard");
        assert!(blocks("https://news.example/", "https://news.example/", "https://news.example/wp-json/navy/v1/tag?pid=1", filters::SCRIPT), "the ad block wall, even from the site itself");
        assert!(!blocks("https://news.example/", "https://news.example/", "https://news.example/wp-json/wp/v2/posts?from=/wp-json/navy/", filters::SCRIPT), "the rest of WordPress isn't");
        let wall = rules.as_array().unwrap().last().unwrap();
        assert_eq!(wall["trigger"]["url-filter"], "^https?://[^?#]+/wp-json/navy/");
        assert!(wall["trigger"]["load-type"].is_null(), "the site's own too");
        let base = format!("[Adblock Plus 2.0]\n{}", (0..1001).map(|i| format!("||f{i}.example^\n")).collect::<String>());
        assert!(parse(&[base.clone(), "[Adblock Plus 2.0]".into(), "[Adblock Plus 2.0]".into(), "<html>".into()]).is_some(), "a broken optional list is skipped");
        assert!(parse(&[base, "<html>".into()]).is_none(), "a broken EasyPrivacy isn't");
    }

    #[test]
    fn domains_match_hosts_and_their_subdomains() {
        let list = Domains::from_sorted(["ads.example.com", "b.example", "track.example"].join("\n"));
        assert!(list.blocks("ads.example.com") && list.blocks("x.y.ads.example.com") && list.blocks("b.example"));
        assert!(!list.blocks("example.com") && !list.blocks("notb.example") && !list.blocks("example"));
        assert!(!Domains::from_sorted(String::new()).blocks("b.example"));
    }

    #[test]
    fn rules_split_into_lists_webkit_accepts() {
        let domains = (0..60_000).map(|i| format!("d{i:05}.example")).collect();
        let lists = webkit_rules(&Rules { domains, ..Rules::default() }, false);
        assert_eq!(lists.len(), 2, "{:?}", lists.iter().map(String::len).collect::<Vec<_>>());
        let first: serde_json::Value = serde_json::from_str(&lists[0]).unwrap();
        assert_eq!(first.as_array().unwrap().len(), 50_000);
        let second: serde_json::Value = serde_json::from_str(&lists[1]).unwrap();
        assert_eq!(second.as_array().unwrap().last(), first.as_array().unwrap().last(), "the exceptions are in both");
    }
}
