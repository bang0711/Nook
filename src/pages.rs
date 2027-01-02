//! Nook's own pages (nook://newtab, settings, history, downloads, source): their addresses and how they're served.

use crate::*;

/// Nook's own pages (newtab.html, settings.html, history.html), served by Nook itself at an address websites can't have and
/// extensions can't reach: they may only touch http, https and file.
pub(crate) fn page(name: &str) -> String {
    format!("nook://{name}/")
}

/// Settings, at its extensions.
pub(crate) const EXTENSIONS: &str = "nook://settings/#extensions";

/// For a session saved by an older Nook: Windows had its pages at http://nook.<name>/ until 2.0, and the extensions had
/// their own until 2.4.1.
pub(crate) fn moved(url: &str) -> String {
    let new = url.replacen("http://nook.", "nook://", 1);
    if new.starts_with("nook://extensions/") {
        return EXTENSIONS.into();
    }
    if internal(&new).is_some() { new } else { url.to_string() }
}

/// Which of Nook's pages a URL is, if any.
pub(crate) const INTERNAL_PAGES: &[&str] = &["newtab", "settings", "history", "source", "downloads", "bookmarks", "welcome", "passwords", "insecure", "crashed", "capture"];

pub(crate) fn internal(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("nook://")?;
    let name = rest.split(['/', '?', '#']).next()?;
    INTERNAL_PAGES.iter().copied().find(|p| *p == name)
}

/// The address bar shows `nook://settings` for Nook's own pages on every system, and nothing for the start page.
pub(crate) fn display_url(url: &str) -> String {
    match internal(url) {
        Some("crashed") => display_url(&before_crash(url.into())),
        Some("newtab") => String::new(),
        Some(name) => format!("nook://{name}"),
        None => url.to_string(),
    }
}

/// The page a tab showing "This page crashed" (nook://crashed/#address) is for; any other address stays the same.
pub(crate) fn before_crash(url: String) -> String {
    let real = url.strip_prefix("nook://crashed/").map(|rest| rest.trim_start_matches('#').to_string());
    real.map_or(url, |real| if real.is_empty() || internal(&real) == Some("crashed") { page("newtab") } else { real })
}

pub(crate) fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Icons go into an <img> in the sidebar: only web and inline images, and not huge inline ones.
pub(crate) fn valid_icon(url: &str) -> bool {
    url.len() <= 100_000 && ["https://", "http://", "data:image/"].iter().any(|p| url.starts_with(p))
}

/// The last "View page source": the page's address and HTML, served as nook://source. shortcut: one at a time,
/// so an older source tab shows the newest source after a reload; key it by tab if that ever matters.
pub(crate) static SOURCE: std::sync::Mutex<(String, String)> = std::sync::Mutex::new((String::new(), String::new()));

pub(crate) const SOURCE_LIMIT: usize = 10 << 20; // 10 MB of HTML

/// Each search engine's own logo (assets/engines, from the engine's site), as a data: URL for settings and suggestions.
pub(crate) fn engine_logo(id: &str) -> Option<String> {
    let (kind, bytes): (&str, &[u8]) = match id {
        "duckduckgo" => ("png", include_bytes!("../assets/engines/duckduckgo.png")),
        "google" => ("png", include_bytes!("../assets/engines/google.png")),
        "brave" => ("svg+xml", include_bytes!("../assets/engines/brave.svg")),
        "bing" => ("svg+xml", include_bytes!("../assets/engines/bing.svg")),
        "startpage" => ("png", include_bytes!("../assets/engines/startpage.png")),
        "qwant" => ("png", include_bytes!("../assets/engines/qwant.png")),
        "ecosia" => ("png", include_bytes!("../assets/engines/ecosia.png")),
        _ => return None,
    };
    Some(format!("data:image/{kind};base64,{}", store::base64(bytes)))
}

/// Logos of the browsers Nook imports from (assets/browsers, from their sites; Brave's is its search one).
fn browser_logo(id: &str) -> Option<String> {
    let (kind, bytes): (&str, &[u8]) = match id {
        "brave" => ("svg+xml", include_bytes!("../assets/engines/brave.svg")),
        "chrome" => ("png", include_bytes!("../assets/browsers/chrome.png")),
        "edge" => ("png", include_bytes!("../assets/browsers/edge.png")),
        "vivaldi" => ("png", include_bytes!("../assets/browsers/vivaldi.png")),
        "opera" | "opera-gx" => ("png", include_bytes!("../assets/browsers/opera.png")),
        "firefox" => ("png", include_bytes!("../assets/browsers/firefox.png")),
        _ => return None, // Chromium: the page's generic browser glyph
    };
    Some(format!("data:image/{kind};base64,{}", store::base64(bytes)))
}

/// Each secure DNS provider's logo (assets/dns, from the provider's site; Google's is its search one).
fn dns_logo(id: &str) -> Option<String> {
    let bytes: &[u8] = match id {
        "google" => include_bytes!("../assets/engines/google.png"),
        "cleanbrowsing" => include_bytes!("../assets/dns/cleanbrowsing.png"),
        "opendns" => include_bytes!("../assets/dns/opendns.png"),
        "cloudflare" => include_bytes!("../assets/dns/cloudflare.png"),
        "nextdns" => include_bytes!("../assets/dns/nextdns.png"),
        "quad9" => include_bytes!("../assets/dns/quad9.png"),
        _ => return None,
    };
    Some(format!("data:image/png;base64,{}", store::base64(bytes)))
}

/// A flag for each of translate::LANGUAGES, {code: svg} (assets/flags, from github.com/HatScripts/circle-flags; its choice of country).
fn flags() -> Value {
    serde_json::from_str(&page!("flags.json")).unwrap_or_default()
}

/// The accent colour (Win::accent) for the page about to be made, so it doesn't start in another one.
/// shortcut: a page reloaded in a window with another accent (a private one) has the wrong one until paint_page, moments later.
pub(crate) static ACCENT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// A script giving one of Nook's pages, or the toolbar, the accent colour (accent.css).
pub(crate) fn paint(accent: &str) -> String {
    format!("document.documentElement.dataset.accent = {}", json!(accent))
}

/// What page! packed (build.rs).
pub(crate) fn unpack(packed: &[u8]) -> String {
    miniz_oxide::inflate::decompress_to_vec(packed).ok().and_then(|text| String::from_utf8(text).ok()).unwrap_or_default()
}

/// `html`, one of Nook's pages, with what they share; build.rs has put its own CSS and script in already.
pub(crate) fn dress(html: &str) -> String {
    let accent = ACCENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let html = html.replacen(r#"href="../../assets/icon.svg""#, &format!("href=\"data:image/svg+xml;base64,{}\"", store::base64(page!("icon.svg").trim().as_bytes())), 1)
        .replacen(r#"<link rel="stylesheet" href="../styles/base.css">"#, &format!("<style>\n{}</style>", page!("styles/base.css")), 1)
        .replacen(r#"<script src="../scripts/page.js"></script>"#, &format!("<script>\n{}{}</script>", page!("scripts/page.js"), page!("scripts/tips.js")), 1)
        .replacen(r#"<script src="../scripts/pick.js"></script>"#, &format!("<script>\n{}</script>", page!("scripts/pick.js")), 1);
    html.replacen("<html>", &format!("<html data-accent=\"{accent}\">"), 1).replacen("</head>", &format!("<style>\n{}{}</style>\n</head>", page!("styles/accent.css"), page!("styles/tips.css")), 1)
}

/// What a tab shows instead of a page that couldn't be reached (platform::show_failed). `why`: a key of WHY in failed.js.
#[cfg(not(target_os = "macos"))]
pub(crate) fn failed_page(url: &str, why: &str) -> String {
    let state = json!({ "url": url, "why": why, "proxy": STARTUP.get().is_some_and(|s| s.proxy_url().is_some()) }).to_string().replace('<', "\\u003c");
    dress(&page!("pages/failed.html")).replacen("/*STATE*/{}", &state, 1)
}

/// What Nook's own pages start their commands with (app.rs's page_message), new each run. A tab's address isn't proof enough: it can
/// change before the page does, while a website is still the one talking.
pub(crate) fn key() -> &'static str {
    static KEY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    KEY.get_or_init(|| format!("{:016x}{:016x} ", shields::random(), shields::random()))
}

/// Nook's own pages, with their data filled in. Data goes inside a <script>, so `<` is escaped. The markers are filled
/// from the last in the file to the first, so a page titled like one can't be taken for it.
pub(crate) fn nook_page(uri: &str) -> wry::http::Response<std::borrow::Cow<'static, [u8]>> {
    if let Some(ours) = start::is_picture(uri) {
        let picture = store::file("start.jpg").filter(|_| ours).and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
        return wry::http::Response::builder().header("Content-Type", "image/jpeg").body(picture.into()).expect("static headers are valid");
    }
    let data = |v: Value| v.to_string().replace('<', "\\u003c");
    let list = store::saved_list;
    let html = match internal(uri) {
        Some("settings") => {
            let engines: Vec<_> = store::ENGINES.iter().map(|e| json!({ "id": e.0, "name": e.1, "logo": engine_logo(e.0) })).collect();
            let settings = Settings::saved();
            let webrtc: Vec<_> = store::WEBRTC.iter().map(|e| json!({ "id": e.0, "name": e.1 })).collect();
            // What the engine started with (it reads these switches only then), to say when a restart is due.
            let start = STARTUP.get().cloned().unwrap_or_default();
            let dns: Vec<_> = store::DNS.iter().map(|d| json!({ "id": d.0, "name": d.1, "policy": d.3, "logo": dns_logo(d.0) })).collect();
            let state = json!({
                "settings": settings.to_json(), "engines": engines, "webrtc": webrtc, "dns": dns, "languages": translate::LANGUAGES, "flags": flags(), "services": translate::SERVICES, "started": { "webrtc": start.webrtc, "dns": start.dns, "dns_custom": start.dns_custom, "proxy": start.proxy, "tor": tor::HERE.then(tor::to_json), "proxy_custom": start.proxy_custom, "safe_browsing": start.safe_browsing, "js_optimize": start.js_optimize, "cookies": start.cookies },
                "shortcuts": keys::list(), "colors": GROUP_COLORS, "windows": cfg!(target_os = "windows"), "os": std::env::consts::OS,
                // The first three lists are annoyances, the rest regional (store::FILTERS' order).
                "filters": store::FILTERS.iter().enumerate().map(|(i, f)| json!({ "id": f.0, "name": f.1, "about": f.2, "regional": i >= 3 })).collect::<Vec<_>>(), "folder": store::config_dir(), "program": mcp::program(), "download_place": downloads::place(&settings), "version": env!("CARGO_PKG_VERSION"), "update": update::to_json(),
            });
            page!("pages/settings.html").replacen("/*STATE*/{}", &data(state), 1)
        }
        Some("source") => {
            let (url, text) = SOURCE.lock().unwrap_or_else(|e| e.into_inner()).clone();
            page!("pages/source.html").replacen("/*SOURCE*/{}", &data(json!({ "url": url, "text": text })), 1)
        }
        Some("downloads") => page!("pages/downloads.html").replacen("/*DOWNLOADS*/[]", &data(Value::Array(list("downloads.json"))), 1),
        Some("history") => {
            // History keeps few icons; the start page's sites list has one per site.
            page!("pages/history.html").replacen("/*ICONS*/{}", &data(Value::Object(site_icons())), 1).replacen("/*HISTORY*/[]", &data(Value::Array(list("history.json"))), 1)
        }
        Some("bookmarks") => {
            let mut marks = list("bookmarks.json");
            bookmarks::tidy(&mut marks);
            page!("pages/bookmarks.html").replacen("/*ICONS*/{}", &data(Value::Object(site_icons())), 1).replacen("/*BOOKMARKS*/[]", &data(Value::Array(marks)), 1)
        }
        // Its logins come after it loads ("pw-list"), so the page's source never holds a password.
        Some("passwords") => page!("pages/passwords.html").replacen("/*ICONS*/{}", &data(Value::Object(site_icons())), 1),
        Some("insecure") => page!("pages/insecure.html"),
        Some("crashed") => page!("pages/crashed.html"),
        Some("capture") => page!("pages/capture.html"), // never a tab of its own: capture.rs
        Some("welcome") => {
            let sources: Vec<_> = import::sources().iter().map(|s| json!({ "id": s.id, "name": s.name, "logo": browser_logo(s.id) })).collect();
            let engines: Vec<_> = store::ENGINES.iter().map(|e| json!({ "id": e.0, "name": e.1, "logo": engine_logo(e.0) })).collect();
            let settings = Settings::saved();
            let state = json!({ "sources": sources, "engines": engines, "search": settings.search });
            page!("pages/welcome.html").replacen("/*STATE*/{}", &data(state), 1)
        }
        _ => {
            let start = start::read(&store::file("start.json").map(|p| store::read(&p)).unwrap_or_default());
            let state = json!({ "tiles": start::tiles(&start, &list("sites.json")), "background": start["background"], "most": start["most"], "picture": start::picture() });
            page!("pages/newtab.html").replacen("/*STATE*/{}", &data(state), 1)
        }
    };
    let html = dress(&html).replacen("<head>", &format!("<head>\n<script>const NOOK = '{}';</script>", key()), 1);
    wry::http::Response::builder()
        .header("Content-Type", "text/html; charset=utf-8")
        // No website or extension shows one inside its own page, and what you type in one can't be sent by its scripts.
        .header("Content-Security-Policy", "frame-ancestors 'none'; connect-src 'none'")
        .body(std::borrow::Cow::Owned(html.into_bytes()))
        .expect("static headers are valid")
}

/// `{origin: icon}` from the start page's sites list, for pages listing addresses.
pub(crate) fn site_icons() -> serde_json::Map<String, Value> {
    let sites = store::saved_list("sites.json");
    sites.into_iter().filter_map(|s| Some((s["url"].as_str()?.to_string(), s["icon"].as_str().filter(|i| valid_icon(i))?.into()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_search_engine_has_its_logo() {
        for (id, ..) in store::ENGINES {
            assert!(engine_logo(id).is_some_and(|url| url.len() > 400), "{id}");
        }
        for id in ["brave", "chrome", "edge", "vivaldi", "opera", "firefox"] {
            assert!(browser_logo(id).is_some_and(|url| url.len() > 400), "browser {id}");
        }
        for (id, ..) in store::DNS {
            assert!(dns_logo(id).is_some_and(|url| url.len() > 400), "DNS {id}");
        }
    }

    #[test]
    fn every_language_has_its_flag() {
        let flags = flags();
        for (code, name) in translate::LANGUAGES {
            assert!(flags[code].as_str().is_some_and(|svg| svg.starts_with("<svg") && svg.ends_with("</svg>")), "{name}");
        }
    }

    #[test]
    fn favicon_urls() {
        assert!(valid_icon("https://github.com/favicon.ico"));
        assert!(valid_icon("data:image/svg+xml,<svg/>"));
        assert!(!valid_icon("javascript:alert(1)"));
        assert!(!valid_icon("file:///etc/passwd"));
        assert!(!valid_icon(&format!("data:image/png;base64,{}", "A".repeat(100_000))));
    }

    #[test]
    fn nook_pages() {
        assert_eq!(internal(&page("settings")), Some("settings"));
        assert_eq!(internal(&format!("{}#x", page("history"))), Some("history"));
        assert_eq!(internal(&page("evil")), None, "only Nook's own pages");
        assert_eq!(internal("https://example.com/"), None);
        assert_eq!(internal("http://nook.settings/"), None, "an address on the web isn't ours");
        assert_eq!((moved("http://nook.settings/#dns").as_str(), moved("http://nook.example/").as_str()), ("nook://settings/#dns", "http://nook.example/"));
        assert_eq!((moved("nook://extensions/").as_str(), moved("http://nook.extensions/").as_str()), (EXTENSIONS, EXTENSIONS));
        assert_eq!((internal(EXTENSIONS), internal("nook://extensions/")), (Some("settings"), None));
        assert_eq!(display_url(&page("newtab")), "");
        assert_eq!(display_url(&page("settings")), "nook://settings");
        assert_eq!(display_url("https://a.com/"), "https://a.com/");
        let crashed = format!("{}#https://a.com/#top", page("crashed"));
        assert_eq!((before_crash(crashed.clone()), display_url(&crashed)), ("https://a.com/#top".to_string(), "https://a.com/#top".to_string()));
        assert_eq!((before_crash("https://a.com/".into()), before_crash(page("crashed"))), ("https://a.com/".to_string(), page("newtab")));
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_site_never_gets_the_key() {
        assert!(!failed_page("https://a.com/", "down").contains(key()), "it's shown at the site's own address");
        assert!(key().len() == 33 && !key().contains(':'));
    }

    #[test]
    fn page_source_is_text_not_markup() {
        *SOURCE.lock().unwrap() = ("https://a.com/".into(), "<script>alert(1)</script>\n</script>".into());
        let body = nook_page(&page("source")).into_body();
        let html = std::str::from_utf8(&body).unwrap();
        assert!(html.contains("https://a.com/"));
        assert!(!html.contains("<script>alert"), "the page's HTML can't close our script tag");
    }

    #[test]
    fn every_page_is_served() {
        for (uri, marker) in [("nook://settings/", "<title>Settings"), ("nook://history/", "<title>History"), ("nook://downloads/", "<title>Downloads"), (page("downloads").as_str(), "<title>Downloads"), ("nook://bookmarks/", "<title>Bookmarks")] {
            let body = nook_page(uri).into_body();
            let html = std::str::from_utf8(&body).unwrap().to_string();
            assert!(html.find(key()) < html.find("NOOK + ") && html.contains(key()), "{uri}: can send commands");
            assert!(html.contains(marker) && html.contains(".side a") && !html.contains("rel=\"stylesheet\"") && !html.contains("<script src"), "{uri}");
            assert_eq!(html.contains("<select"), html.contains("dropdown(select)"), "{uri}: its lists are glass (pick.js)");
        }
    }
}
