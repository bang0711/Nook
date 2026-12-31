//! The ad lists' finer blocking rules, beyond whole domains (adblock.rs): parts of addresses (`||site.example/ads/`,
//! `-ad-banner.`), kinds of requests (`$script`), certain sites (`$domain=…`), and the exceptions (`@@…`). They stay the text they came as,
//! with an index of one word of each, so a request is only held against the few rules that share a word with it.
// shortcut: no regular expressions (about 30 rules), nor rules that change an answer instead of blocking (`$redirect`, `$csp`).
use std::collections::HashMap;

pub const SCRIPT: u16 = 1;
pub const IMAGE: u16 = 1 << 1;
pub const STYLE: u16 = 1 << 2;
pub const FETCH: u16 = 1 << 3;
pub const FRAME: u16 = 1 << 4;
pub const FONT: u16 = 1 << 5;
pub const MEDIA: u16 = 1 << 6;
pub const SOCKET: u16 = 1 << 7;
pub const PING: u16 = 1 << 8;
pub const OTHER: u16 = 1 << 9;
pub const POPUP: u16 = 1 << 10;
/// What a rule that names no kind is about.
const ANY: u16 = POPUP - 1;
const KINDS: &[(&str, u16)] = &[
    ("script", SCRIPT), ("image", IMAGE), ("stylesheet", STYLE), ("xmlhttprequest", FETCH), ("subdocument", FRAME), ("font", FONT),
    ("media", MEDIA), ("websocket", SOCKET), ("ping", PING), ("other", OTHER), ("object", OTHER), ("popup", POPUP),
];

pub struct Rule<'a> {
    pub except: bool,
    pattern: &'a str,
    kinds: u16,
    /// Only for other sites' requests, or only for the page's own.
    third: Option<bool>,
    /// The sites it's for, or (`~`) not for: `a.example|~b.example`.
    domains: &'a str,
}

/// A rule's text and its options.
fn split(line: &str) -> (&str, &str) {
    let option = |o: &str| o.split('=').next().is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'~')));
    line.rfind('$').filter(|&i| line[i + 1..].split(',').all(option)).map_or((line, ""), |i| (&line[..i], &line[i + 1..]))
}

/// `line` (in lower case) as a rule; None for one Nook can't keep to, which is then left out whole.
pub fn parse(line: &str) -> Option<Rule<'_>> {
    let (except, rest) = line.strip_prefix("@@").map_or((false, line), |r| (true, r));
    let (pattern, options) = split(rest);
    let (mut only, mut not, mut third, mut domains, mut page) = (0, 0, None, "", false);
    for option in options.split(',').filter(|o| !o.is_empty()) {
        let kind = |name: &str| KINDS.iter().find(|k| k.0 == name).map(|k| k.1);
        match option {
            "third-party" => third = Some(true),
            "~third-party" => third = Some(false),
            "document" => page = true, // where you go yourself isn't blocked
            "~document" | "match-case" | "important" => {}
            _ => match (option.strip_prefix("domain="), option.strip_prefix('~')) {
                (Some(d), _) => domains = d,
                (_, Some(name)) => not |= kind(name)?,
                _ => only |= kind(option)?,
            },
        }
    }
    let kinds = if only != 0 { only } else if page { 0 } else { ANY } & !not;
    let regex = pattern.len() > 1 && pattern.starts_with('/') && pattern.ends_with('/');
    let everything = pattern.trim_matches(['*', '|', '^']).is_empty() && !domains.split('|').any(|d| !d.is_empty() && !d.starts_with('~'));
    (kinds != 0 && !regex && !everything && line.is_ascii()).then_some(Rule { except, pattern, kinds, third, domains })
}

/// `@@||site.example^$generichide`: a site the page-wide hiding rules break.
pub fn shows_all(line: &str) -> Option<&str> {
    line.strip_prefix("@@||")?.strip_suffix("^$generichide")
}

/// Whether `domain` from a list is `host` or one it's under; `site.*` is that name in any country.
pub fn covers(domain: &str, host: &str) -> bool {
    match domain.strip_suffix(".*") {
        Some(name) => crate::store::site(host).strip_prefix(name).is_some_and(|rest| rest.starts_with('.')),
        None => host.strip_suffix(domain).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')),
    }
}

/// Whether a list of sites (`a.example`, `~b.example`) means `host`; one with only `~` means all the others.
pub fn lists_site<'a>(sites: impl Iterator<Item = &'a str>, host: &str) -> bool {
    let (mut named, mut found) = (false, false);
    for site in sites.filter(|s| !s.is_empty()) {
        match site.strip_prefix('~') {
            Some(not) if covers(not, host) => return false,
            Some(_) => {}
            None => (named, found) = (true, found || covers(site, host)),
        }
    }
    found || !named
}

/// Whether `pattern` (`*`: anything, `^`: a character that ends a word, or the address' end) fits the start of `url`,
/// or with `anywhere` a later part; with `whole`, up to its end.
fn fits(pattern: &[u8], url: &[u8], anywhere: bool, whole: bool) -> bool {
    let same = |p: u8, u: u8| if p == b'^' { !u.is_ascii_alphanumeric() && !matches!(u, b'_' | b'-' | b'.' | b'%') } else { p == u };
    let (mut p, mut u, mut again) = (0, 0, anywhere.then_some((0, 0)));
    loop {
        if p == pattern.len() {
            if !whole || u == url.len() {
                return true;
            }
        } else if pattern[p] == b'*' {
            p += 1;
            again = Some((p, u));
            continue;
        } else if u == url.len() {
            return pattern[p..].iter().all(|c| matches!(c, b'^' | b'*'));
        } else if same(pattern[p], url[u]) {
            (p, u) = (p + 1, u + 1);
            continue;
        }
        match again {
            Some((from, at)) if at < url.len() => (p, u, again) = (from, at + 1, Some((from, at + 1))),
            _ => return false,
        }
    }
}

/// Where the host is in `url`.
fn host_at(url: &str) -> std::ops::Range<usize> {
    let start = url.find("://").map_or(0, |i| i + 3);
    start..url[start..].find(['/', '?', ':']).map_or(url.len(), |i| start + i)
}

impl Rule<'_> {
    /// `url` in lower case, asked for by a page (or frame) at `host`.
    fn matches(&self, url: &str, host: &str, third: bool, kind: u16) -> bool {
        if self.kinds & kind == 0 || self.third.is_some_and(|t| t != third) || !lists_site(self.domains.split('|'), host) {
            return false;
        }
        let (pattern, whole) = self.pattern.strip_suffix('|').map_or((self.pattern, false), |p| (p, true));
        if let Some(rest) = pattern.strip_prefix("||") {
            let at = host_at(url);
            let dots = url[at.clone()].match_indices('.').map(|(i, _)| at.start + i + 1);
            return std::iter::once(at.start).chain(dots).any(|i| fits(rest.as_bytes(), &url.as_bytes()[i..], false, whole));
        }
        let (pattern, anywhere) = pattern.strip_prefix('|').map_or((pattern, true), |p| (p, false));
        fits(pattern.as_bytes(), url.as_bytes(), anywhere, whole)
    }

    /// The same as WebKit content rules. A frame's address isn't looked at there.
    #[cfg_attr(target_os = "windows", allow(dead_code))]
    pub fn webkit(&self) -> Vec<String> {
        let kinds: Vec<_> = [(SCRIPT, "script"), (IMAGE, "image"), (STYLE, "style-sheet"), (FETCH | SOCKET | OTHER, "raw"), (FONT, "font"), (MEDIA, "media"), (PING, "ping"), (POPUP, "popup")]
            .iter().filter(|k| self.kinds & k.0 != 0).map(|k| k.1).collect();
        let sites = |not: bool| self.domains.split('|').filter(|d| !d.is_empty() && !d.ends_with(".*") && d.starts_with('~') == not).map(|d| format!("*{}", d.trim_start_matches('~'))).collect::<Vec<_>>();
        let (on, off) = (sites(false), sites(true));
        // WebKit takes one of the two, and a rule for sites it can't name would be for all of them.
        if kinds.is_empty() || !on.is_empty() && !off.is_empty() || on.is_empty() && off.is_empty() && !self.domains.is_empty() {
            return Vec::new();
        }
        let (pattern, whole) = self.pattern.strip_suffix('|').map_or((self.pattern, false), |p| (p, true));
        let (start, pattern) = match (pattern.strip_prefix("||"), pattern.strip_prefix('|')) {
            (Some(rest), _) => ("^[^:]+://+([^:/]+\\.)?", rest),
            (_, Some(rest)) => ("^", rest),
            _ => ("", pattern),
        };
        // Its expressions have no "this or the end", so that takes a second rule. Not after a host, which a "/" follows.
        let ends = if whole { vec![(pattern, "$")] } else if let Some(p) = pattern.strip_suffix('^').filter(|p| p.contains('/')) { vec![(pattern, ""), (p, "$")] } else { vec![(pattern.trim_end_matches('*'), "")] };
        ends.into_iter().map(|(pattern, end)| {
            let mut filter = start.to_string();
            for c in pattern.trim_start_matches(if start.is_empty() { '*' } else { '\0' }).chars() {
                match c {
                    '*' => filter.push_str(".*"),
                    '^' => filter.push_str("[^a-z0-9_.%-]"),
                    c if c.is_ascii_alphanumeric() || "/_-%&=:;,~!@#'\" ".contains(c) => filter.push(c),
                    c => filter.extend(['\\', c]),
                }
            }
            filter.push_str(end);
            if filter.is_empty() {
                filter.push_str(".*");
            }
            let mut trigger = serde_json::json!({ "url-filter": filter, "resource-type": kinds });
            if let Some(third) = self.third {
                trigger["load-type"] = serde_json::json!([if third { "third-party" } else { "first-party" }]);
            }
            match (on.is_empty(), off.is_empty()) {
                (false, _) => trigger["if-domain"] = on.clone().into(),
                (_, false) => trigger["unless-domain"] = off.clone().into(),
                _ => {}
            }
            serde_json::json!({ "trigger": trigger, "action": { "type": if self.except { "ignore-previous-rules" } else { "block" } } }).to_string()
        }).collect()
    }
}

/// The words in `text`: where each starts and ends.
fn words(text: &[u8]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'%';
    let mut at = 0;
    std::iter::from_fn(move || {
        let start = at + text[at..].iter().position(|&b| word(b))?;
        at = text[start..].iter().position(|&b| !word(b)).map_or(text.len(), |n| start + n);
        Some((start, at))
    })
}

/// FNV-1a; two words with one number only cost a comparison.
fn number(word: &[u8]) -> u32 {
    word.iter().fold(0x811c_9dc5, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// The words an address has to have, whole, for `pattern` to fit it.
fn sure_words(pattern: &str) -> impl Iterator<Item = u32> + '_ {
    let bare = pattern.trim_start_matches('|').trim_end_matches('|');
    let (starts, ends) = (pattern.starts_with('|'), pattern.ends_with('|'));
    let bytes = bare.as_bytes();
    words(bytes).filter(move |&(a, b)| (if a == 0 { starts } else { bytes[a - 1] != b'*' }) && (if b == bytes.len() { ends } else { bytes[b] != b'*' })).map(|(a, b)| number(&bytes[a..b]))
}

/// The number of rules that have no such word: held against every request.
const NONE: u32 = 0;

/// Rules, one per line in lower case, ready to match.
#[derive(Default)]
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub struct Filters {
    text: String,
    /// A word's number and where the line of a rule with it starts, sorted.
    index: Vec<(u32, u32)>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
impl Filters {
    pub const fn new() -> Self {
        Filters { text: String::new(), index: Vec::new() }
    }

    pub fn of(text: String) -> Self {
        let mut seen: HashMap<u32, u32> = HashMap::new();
        let lines = || text.lines().filter_map(|l| Some((l, parse(l)?.pattern)));
        lines().flat_map(|(_, p)| sure_words(p)).for_each(|w| *seen.entry(w).or_default() += 1);
        // Each under its rarest word, so few share one.
        let mut index: Vec<_> = lines().map(|(line, p)| (sure_words(p).min_by_key(|w| seen[w]).unwrap_or(NONE), (line.as_ptr() as usize - text.as_ptr() as usize) as u32)).collect();
        index.sort_unstable();
        index.shrink_to_fit();
        Filters { text, index }
    }

    /// Whether the rules say to block `url` (true), or not to whatever else says so (false).
    pub fn verdict(&self, url: &str, host: &str, third: bool, kind: u16) -> Option<bool> {
        let url = url.split('#').next().unwrap_or("").to_ascii_lowercase();
        let mut verdict = None;
        for word in words(url.as_bytes()).map(|(a, b)| number(&url.as_bytes()[a..b])).chain([NONE]) {
            let from = self.index.partition_point(|i| i.0 < word);
            for (_, at) in self.index[from..].iter().take_while(|i| i.0 == word) {
                let rule = self.text[*at as usize..].lines().next().and_then(parse);
                match rule.filter(|r| (r.except || verdict.is_none()) && r.matches(&url, host, third, kind)) {
                    Some(rule) if rule.except => return Some(false),
                    Some(_) => verdict = Some(true),
                    None => {}
                }
            }
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(rules: &str, url: &str, page: &str, kind: u16) -> Option<bool> {
        let third = crate::store::site(crate::store::host(url).unwrap()) != crate::store::site(page);
        Filters::of(rules.into()).verdict(url, page, third, kind)
    }

    #[test]
    fn matches_addresses_as_the_lists_mean_them() {
        for (rule, url, fits) in [
            ("||site.example/ads/", "https://www.site.example/ads/x.js", true),
            ("||site.example/ads/", "https://notsite.example/ads/x.js", false),
            ("||site.example/ads/", "https://other.example/?u=https://site.example/ads/", false),
            ("||site.example^", "https://site.example:8080/x", true),
            ("||site.example^", "https://site.example.evil.example/", false),
            ("-ad-banner.", "https://a.example/img/Top-Ad-Banner.png", true),
            ("-ad-banner.", "https://a.example/img/top-ad-bannerette.png", false),
            ("/ads/*.js", "https://a.example/ads/v2/show.js?x", true),
            ("/ads/*.js", "https://a.example/js/ads.js", false),
            ("&ad_id=*&pos=", "https://a.example/p?q=1&ad_id=5&pos=2", true),
            ("|https://ads.", "https://ads.a.example/", true),
            ("|https://ads.", "https://a.example/?https://ads.", false),
            ("/banner.gif|", "https://a.example/banner.gif", true),
            ("/banner.gif|", "https://a.example/banner.gif?v=2", false),
            ("/adserv^", "https://a.example/adserv", true),
            ("/adserv^", "https://a.example/adserver", false),
            ("/a^b^*^c^", "https://a.example/a/b/x/c/", true),
            ("/a*b*c|", "https://a.example/a/b/b/c/c", true),
        ] {
            assert_eq!(says(rule, url, "news.example", IMAGE), fits.then_some(true), "{rule} {url}");
        }
    }

    #[test]
    fn keeps_to_kinds_sites_and_exceptions() {
        let url = "https://cdn.example/track.js";
        assert_eq!(says("/track.js$script", url, "a.example", SCRIPT), Some(true));
        assert_eq!(says("/track.js$script", url, "a.example", IMAGE), None);
        assert_eq!(says("/track.js$~script", url, "a.example", SCRIPT), None);
        assert_eq!(says("/track.js", url, "a.example", POPUP), None, "a new tab only when it says so");
        assert_eq!(says("||cdn.example^$popup", url, "a.example", POPUP), Some(true));
        assert_eq!(says("/track.js$third-party", url, "www.cdn.example", SCRIPT), None);
        assert_eq!(says("/track.js$third-party", url, "a.example", SCRIPT), Some(true));
        assert_eq!(says("/track.js$~third-party", url, "a.example", SCRIPT), None);
        assert_eq!(says("/track.js$domain=a.example|~shop.a.example", url, "www.a.example", SCRIPT), Some(true));
        assert_eq!(says("/track.js$domain=a.example|~shop.a.example", url, "shop.a.example", SCRIPT), None);
        assert_eq!(says("/track.js$domain=~b.example", url, "a.example", SCRIPT), Some(true));
        assert_eq!(says("/track.js$domain=google.*", url, "www.google.co.uk", SCRIPT), Some(true));
        assert_eq!(says("/track.js\n@@||cdn.example/track.js$domain=a.example", url, "a.example", SCRIPT), Some(false));
        assert_eq!(says("/track.js\n@@||cdn.example/track.js$domain=a.example", url, "b.example", SCRIPT), Some(true));
        for skipped in ["/^https?:\\/\\/[a-z]+/$script", "||a.example^$document", "||a.example/x$redirect=noop.js", "||a.example/x$csp=script-src", "@@||a.example^$generichide", "*", "||*^$third-party", "*$domain=~a.example"] {
            assert!(parse(skipped).is_none(), "{skipped}");
        }
        assert!(parse("*$script,domain=a.example").is_some());
        assert_eq!(parse("/price$list/ad.js").unwrap().pattern, "/price$list/ad.js", "a $ of its own");
        assert_eq!(shows_all("@@||a.example^$generichide"), Some("a.example"));
    }

    #[test]
    fn writes_webkits_rules() {
        let rules = |line: &str| parse(line).unwrap().webkit().iter().map(|r| serde_json::from_str::<serde_json::Value>(r).unwrap()).collect::<Vec<_>>();
        let r = &rules("||a.example/ads/*.js$script,third-party,domain=b.example")[0];
        assert_eq!(r["trigger"]["url-filter"], "^[^:]+://+([^:/]+\\.)?a\\.example/ads/.*\\.js");
        assert_eq!((&r["trigger"]["resource-type"][0], &r["trigger"]["load-type"][0], &r["trigger"]["if-domain"][0]), (&"script".into(), &"third-party".into(), &"*b.example".into()));
        assert_eq!(rules("@@/x.js$domain=~b.example")[0]["action"]["type"], "ignore-previous-rules");
        assert_eq!(rules("/adserv^").iter().map(|r| r["trigger"]["url-filter"].as_str().unwrap().to_string()).collect::<Vec<_>>(), ["/adserv[^a-z0-9_.%-]", "/adserv$"]);
        assert!(rules("/x$subdocument").is_empty() && rules("/x$domain=a.example|~b.a.example").is_empty() && rules("/x$domain=google.*").is_empty());
    }
}
