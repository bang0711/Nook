//! Page translation: the button in the address bar, the right-click menu and Settings › Languages. Nothing leaves the
//! computer until you ask for a page to be translated. Then translate.js collects the page's text as it nears the
//! screen, the service you picked gets just that text (no address, no cookies, no account), through the system's curl
//! as sites don't let their pages talk to it, and translate.js puts the answer in as plain text. "On your computer"
//! sends nothing: packs.rs has it.

use crate::*;
use std::io::Write;
use std::process::{Command, Stdio};

/// (code as Google writes it, name). The page's language is found by the service.
pub(crate) const LANGUAGES: &[(&str, &str)] = &[
    ("sq", "Albanian"), ("ar", "Arabic"), ("az", "Azerbaijani"), ("eu", "Basque"), ("bn", "Bengali"), ("bg", "Bulgarian"), ("ca", "Catalan"),
    ("zh-CN", "Chinese (Simplified)"), ("zh-TW", "Chinese (Traditional)"), ("hr", "Croatian"), ("cs", "Czech"), ("da", "Danish"), ("nl", "Dutch"),
    ("en", "English"), ("et", "Estonian"), ("tl", "Filipino"), ("fi", "Finnish"), ("fr", "French"), ("gl", "Galician"), ("de", "German"),
    ("el", "Greek"), ("he", "Hebrew"), ("hi", "Hindi"), ("hu", "Hungarian"), ("id", "Indonesian"), ("ga", "Irish"), ("it", "Italian"),
    ("ja", "Japanese"), ("km", "Khmer"), ("ko", "Korean"), ("lo", "Lao"), ("lv", "Latvian"), ("lt", "Lithuanian"), ("ms", "Malay"), ("no", "Norwegian"),
    ("fa", "Persian"), ("pl", "Polish"), ("pt", "Portuguese"), ("ro", "Romanian"), ("ru", "Russian"), ("sr", "Serbian"), ("sk", "Slovak"),
    ("sl", "Slovenian"), ("es", "Spanish"), ("sw", "Swahili"), ("sv", "Swedish"), ("th", "Thai"), ("tr", "Turkish"), ("uk", "Ukrainian"),
    ("ur", "Urdu"), ("vi", "Vietnamese"),
];

/// (id, name). Not only online ones: "local" is this computer (packs.rs). Brave's own service isn't here: it answers only to Brave's private key.
pub(crate) const SERVICES: &[(&str, &str)] = &[("google", "Google"), ("local", "On your computer"), ("deepl", "DeepL"), ("libre", "LibreTranslate")];

/// What a page may have translated, so one that keeps making up text can't use up your DeepL allowance.
const PAGE_LIMIT: usize = 1_000_000;
const ASK_LIMIT: usize = 30_000;
const BUSY_LIMIT: u32 = 6; // translate.js asks five at a time

/// A tab's translation.
#[derive(Default)]
pub(crate) struct Translation {
    /// The language the page says it's in ("" if it doesn't).
    lang: String,
    /// The site being translated: links within it stay translated.
    on: Option<String>,
    error: Option<String>,
    /// Goes up each time it starts, so late answers for an earlier page are dropped.
    run: u32,
    sent: usize,
    busy: u32,
    /// Asked for, and waiting for its languages to download.
    waits: bool,
    /// What this computer is translating now, by the ask's number.
    asked: std::collections::HashMap<u32, Vec<Run>>,
}

/// A run of text on the page: its text nodes, and which of the block's elements (a link, bold...) each is in, from 1; 0
/// for none.
type Run = Vec<(String, u32)>;

/// The language without its country, in one spelling.
fn base(code: &str) -> String {
    let base = code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    match base.as_str() {
        "nb" | "nn" => "no".into(),
        "iw" => "he".into(),
        "in" => "id".into(),
        "fil" => "tl".into(),
        _ => base,
    }
}

/// The entry of LANGUAGES for a code like "en-US" or "zh-Hant-HK".
pub(crate) fn language(code: &str) -> Option<&'static (&'static str, &'static str)> {
    let low = code.to_ascii_lowercase();
    let base = match base(code).as_str() {
        "zh" if ["tw", "hk", "mo", "hant"].iter().any(|p| low.contains(p)) => "zh-TW".to_string(),
        "zh" => "zh-CN".to_string(),
        b => b.to_string(),
    };
    LANGUAGES.iter().find(|l| l.0 == base)
}

/// The language to translate to: the one picked, or the computer's.
fn target(s: &Shared) -> &'static (&'static str, &'static str) {
    language(&s.settings.translate_to).or_else(|| language(&s.locale)).unwrap_or(&("en", "English"))
}

fn service_name(s: &Shared) -> &'static str {
    SERVICES.iter().find(|e| e.0 == s.settings.translate_with).map_or("", |e| e.1)
}

/// A LibreTranslate server: https, or this computer.
pub(crate) fn valid_server(url: &str) -> bool {
    let local = ["http://localhost", "http://127.0.0.1"].iter().any(|h| url.strip_prefix(h).is_some_and(|r| r.is_empty() || r.starts_with([':', '/'])));
    store::valid_doh(url) || (local && url.len() <= 500 && !url.chars().any(|c| c.is_whitespace() || c.is_control()))
}

fn valid_key(key: &str) -> bool {
    key.len() <= 200 && key.bytes().all(|b| b.is_ascii_graphic())
}

struct Service {
    id: &'static str,
    /// The page's language, by its own word ("": none of LANGUAGES): for a page with too little text to tell.
    from: &'static str,
    to: &'static str,
    server: String,
    key: String,
}

impl Service {
    fn picked(s: &Shared, lang: &str) -> Result<Service, String> {
        let id = SERVICES.iter().find(|e| e.0 == s.settings.translate_with).map_or("google", |e| e.0);
        let service = Service { id, from: language(lang).map_or("", |l| l.0), to: target(s).0, server: s.settings.translate_server.clone(), key: s.vault.keys.get(id).cloned().unwrap_or_default() };
        match id {
            "deepl" if service.key.is_empty() => Err("Add your DeepL key in Settings".into()),
            "local" => {
                packs::path(service.from, service.to)?;
                match packs::needs(service.from, service.to) {
                    Some((_, what)) => Err(what),
                    None => Ok(service),
                }
            }
            "libre" if service.server.is_empty() => Err("Add a server in Settings".into()),
            _ => Ok(service),
        }
    }

    /// The request, as a curl config: it goes in on stdin, where other programs can't see the text or the key.
    fn request(&self, texts: &[String], from: &str) -> String {
        let quote = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let json = "header = \"Content-Type: application/json\"\n";
        let (url, headers, body) = match self.id {
            "deepl" => {
                let host = if self.key.ends_with(":fx") { "api-free.deepl.com" } else { "api.deepl.com" };
                let to = match self.to {
                    "en" => "EN-US".to_string(),
                    "pt" => "PT-BR".into(),
                    "zh-CN" => "ZH-HANS".into(),
                    "zh-TW" => "ZH-HANT".into(),
                    "no" => "NB".into(),
                    to => to.to_ascii_uppercase(),
                };
                let auth = format!("{json}header = \"Authorization: DeepL-Auth-Key {}\"\n", quote(&self.key));
                (format!("https://{host}/v2/translate"), auth, json!({ "text": texts, "target_lang": to, "tag_handling": "html" }).to_string())
            }
            "libre" => {
                let to = match self.to {
                    "zh-CN" => "zh-Hans",
                    "zh-TW" => "zh-Hant",
                    "no" => "nb",
                    to => to,
                };
                let mut body = json!({ "q": texts, "source": "auto", "target": to, "format": "html" });
                if !self.key.is_empty() {
                    body["api_key"] = self.key.as_str().into();
                }
                (format!("{}/translate", self.server.trim_end_matches('/').trim_end_matches("/translate")), json.into(), body.to_string())
            }
            _ => {
                let body: Vec<_> = texts.iter().map(|t| format!("q={}", store::encode_query(t))).collect();
                (format!("https://translate.googleapis.com/translate_a/t?client=gtx&sl={from}&tl={}&format=html", self.to), String::new(), body.join("&"))
            }
        };
        format!("url = \"{}\"\n{headers}data-raw = \"{}\"\n", quote(&url), quote(&body))
    }

    fn answers(&self, body: &str) -> Vec<String> {
        let v: Value = serde_json::from_str(body).unwrap_or_default();
        let list = match self.id {
            "deepl" => &v["translations"],
            "libre" => &v["translatedText"],
            _ => &v,
        };
        // DeepL: { text }. Google: [text, the language it found]. LibreTranslate: the text.
        list.as_array().into_iter().flatten().filter_map(|t| t.as_str().or_else(|| t["text"].as_str()).or_else(|| t[0].as_str())).map(String::from).collect()
    }

    fn translate(&self, runs: &[Run]) -> Result<Vec<Placed>, String> {
        let name = SERVICES.iter().find(|e| e.0 == self.id).map_or("", |e| e.1);
        let texts: Vec<_> = runs.iter().map(markup).collect();
        let config = self.request(&texts, "auto");
        let mut reply = curl(&config);
        if !(200..500).contains(&reply.0) {
            std::thread::sleep(Duration::from_secs(1));
            reply = curl(&config);
        }
        let mut answers = self.answers(&reply.1);
        if self.id == "google" && answers.len() == runs.len() {
            // It guesses each text's language by itself, and gets single words wrong ("Chat", a cat in French). Those again,
            // in the language most of the text is in.
            let (from, odd) = misread(runs, &serde_json::from_str(&reply.1).unwrap_or_default(), self.from);
            let again: Vec<_> = odd.iter().map(|i| texts[*i].clone()).collect();
            let better = if odd.is_empty() { Vec::new() } else { self.answers(&curl(&self.request(&again, &from)).1) };
            if better.len() == odd.len() {
                odd.into_iter().zip(better).for_each(|(i, text)| answers[i] = text);
            }
        }
        match reply.0 {
            200 if answers.len() == runs.len() => Ok(runs.iter().zip(&answers).map(|(run, text)| place(run, text)).collect()),
            401 | 403 => Err(format!("{name} didn’t accept your key")),
            429 | 456 => Err(format!("{name}’s limit is used up for now")),
            400 if self.id != "google" => Err(format!("{name} refused: check the key and language")),
            0 => Err(format!("Couldn’t reach {name}")),
            _ => Err(format!("{name} couldn’t translate this")),
        }
    }
}

/// The language most of `runs` is in, by Google's answer (`[[text, language], ...]`), or the page's own word when there's
/// little to go by; and which short runs it took for another one.
fn misread(runs: &[Run], answer: &Value, page: &str) -> (String, Vec<usize>) {
    let size = |i: usize| runs[i].iter().map(|n| n.0.chars().count()).sum::<usize>();
    let found = |i: usize| answer[i][1].as_str().unwrap_or("");
    let mut sizes: std::collections::BTreeMap<&str, usize> = Default::default();
    (0..runs.len()).for_each(|i| *sizes.entry(found(i)).or_default() += size(i));
    let most = sizes.iter().max_by_key(|s| s.1).map_or("", |s| s.0);
    let from = if sizes.values().sum::<usize>() < 60 && !page.is_empty() { page } else { most };
    let odd = if from.is_empty() { Vec::new() } else { (0..runs.len()).filter(|i| base(found(*i)) != base(from) && size(*i) < 40).collect() };
    (from.to_string(), odd)
}

/// The system's curl, without a console window.
pub(crate) fn plain_curl() -> Command {
    #[allow(unused_mut)]
    let mut curl = system("curl");
    #[cfg(target_os = "windows")]
    std::os::windows::process::CommandExt::creation_flags(&mut curl, 0x0800_0000); // CREATE_NO_WINDOW
    curl
}

/// The same through the proxy Nook started with (which looks the names up: socks5h).
pub(crate) fn hidden_curl() -> Command {
    let mut curl = plain_curl();
    if let Some(proxy) = STARTUP.get().and_then(Settings::proxy_url) {
        curl.args(["--proxy", &proxy.replacen("socks5:", "socks5h:", 1), "--noproxy", "localhost,127.0.0.1,::1"]);
    }
    curl
}

/// The answer's status (0: none came) and text.
fn curl(config: &str) -> (u32, String) {
    let mut curl = hidden_curl();
    // Not following redirects: the key goes to the address it's for only.
    curl.args(["-sS", "--proto", "=https,http", "--max-time", "20", "-A", "Mozilla/5.0", "-g", "-w", "\n%{http_code}", "-K", "-"]);
    let Ok(mut child) = curl.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return (0, String::new()) };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(config.as_bytes()); // curl reads it all before it answers
    }
    let out = child.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let (body, code) = out.rsplit_once('\n').unwrap_or(("", ""));
    (code.trim().parse().unwrap_or(0), body.to_string())
}

pub(crate) fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "<br>")
}

/// A run as HTML, each text node marked with its number, so the service sees whole sentences.
fn markup(run: &Run) -> String {
    if let [(text, _)] = &run[..] {
        return escape(text);
    }
    run.iter().enumerate().map(|(i, (text, _))| if text.trim().is_empty() { escape(text) } else { format!("<a i={i}>{}</a>", escape(text)) }).collect()
}

pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out += &rest[..at];
        rest = &rest[at..];
        let end = rest.find(';').filter(|e| *e <= 8);
        let known = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            n => n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        });
        match (known, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// A run's translation: each text node's text, and the order its elements (Run's numbers) now read in.
pub(crate) type Placed = (Vec<String>, Vec<u32>);

/// Languages order words differently, so the pieces come back in another order. Text in a link goes back into that link,
/// translate.js puts the links in their new order, and the plain text goes into the plain nodes between them.
fn place(run: &Run, html: &str) -> Placed {
    let mut units: Vec<u32> = run.iter().map(|n| n.1).filter(|u| *u > 0).collect();
    units.dedup();
    let mut out = vec![String::new(); run.len()];
    if run.len() < 2 {
        out.iter_mut().for_each(|o| *o = unescape(&html.replace("<br>", "\n")));
        return (out, units);
    }
    // The plain nodes after the first `n` elements (n from 0): what's read there goes into the first of them.
    let mut gaps: Vec<Option<usize>> = vec![None; units.len() + 1];
    let mut passed = 0;
    for (i, node) in run.iter().enumerate() {
        if node.1 == 0 {
            gaps[passed].get_or_insert(i);
        } else if i == 0 || run[i - 1].1 != node.1 {
            passed += 1;
        }
    }
    let mut order: Vec<u32> = Vec::new();
    let mut at: Option<usize> = None; // the node written last
    let mut lead = String::new(); // text before the first element, with no plain node there to hold it
    let mut inside: Option<usize> = None; // the marker being read
    let mut rest = html;
    while !rest.is_empty() {
        let (text, tag);
        (text, rest) = rest.split_at(rest.find('<').unwrap_or(rest.len()));
        (tag, rest) = rest.split_at(rest.find('>').map_or(rest.len(), |e| e + 1));
        let mut put = |text: &str| {
            // Services leave spaces around the marks: "a red car , and".
            let last = at.map_or(&mut lead, |i| &mut out[i]);
            let bare = text.trim_start_matches(' ');
            let mut next = bare.chars();
            let close = next.next().is_some_and(|c| ",.)]".contains(c)) && !next.next().is_some_and(char::is_alphanumeric) || bare.starts_with("'s") || bare.starts_with("’s");
            let open = last.trim_end_matches(' ').ends_with(['(', '[']);
            if close || open {
                last.truncate(last.trim_end_matches(' ').len());
            }
            let text = if close || open { bare } else { text };
            if text.is_empty() {
                return;
            }
            // An element met again after others: its text reads on as plain.
            let element = inside.filter(|i| run[*i].1 > 0 && (!order.contains(&run[*i].1) || order.last() == Some(&run[*i].1)));
            if let Some(i) = element
                && order.last() != Some(&run[i].1)
            {
                order.push(run[i].1);
            }
            match element.or(gaps[order.len()]).or(at) {
                Some(i) => {
                    out[i] += &std::mem::take(&mut lead);
                    out[i] += text;
                    at = Some(i);
                }
                None => lead += text,
            }
        };
        put(&unescape(text));
        if tag.starts_with("<br") {
            put("\n");
        } else if tag.starts_with("</a") {
            inside = None;
        } else if let Some(i) = tag.strip_prefix("<a i=") {
            inside = i.trim_matches(|c: char| !c.is_ascii_digit()).parse().ok().filter(|i| *i < run.len());
        }
    }
    out[0].insert_str(0, &lead);
    let left: Vec<u32> = units.into_iter().filter(|u| !order.contains(u)).collect();
    order.extend(left);
    (out, order)
}

/// translate.js's `{ run, id, runs: [[[text, element], ...], ...] }`. From the page, so checked.
fn parse(arg: &str) -> Option<(u32, u32, Vec<Run>)> {
    let v: Value = serde_json::from_str(arg).ok()?;
    let node = |n: &Value| Some((n[0].as_str()?.to_string(), n[1].as_u64()? as u32));
    let runs = v["runs"].as_array()?.iter().map(|r| r.as_array()?.iter().map(node).collect()).collect::<Option<Vec<Run>>>()?;
    let whole = !runs.is_empty() && runs.len() <= 50 && runs.iter().all(|r| !r.is_empty()); // 50: DeepL's most
    whole.then_some((v["run"].as_u64()? as u32, v["id"].as_u64()? as u32, runs))
}

/// What this page's translation needs downloaded first, when it's done on this computer.
fn needs(s: &Shared, tab: &Tab) -> Option<(Vec<String>, String)> {
    let from = language(&tab.translation.lang)?;
    (s.settings.translate_with == "local").then(|| packs::needs(from.0, target(s).0)).flatten()
}

impl Shared {
    /// Tells Nook that downloads got further, from their own thread.
    fn packs_changed(&self) -> impl Fn() + Send + 'static {
        let proxy = self.proxy.clone();
        move || drop(proxy.send_event(Msg::Packs))
    }
}

impl Win {
    /// For the toolbar's button: null when there's nothing to offer on this page.
    pub(crate) fn translate_state(&self, s: &Shared, tab: &Tab) -> Value {
        let (t, to) = (&tab.translation, target(s));
        let foreign = s.settings.translate_offer && !t.lang.is_empty() && base(&t.lang) != base(to.0);
        let url = tab.url();
        if !is_web(&url) || internal(&url).is_some() || !(foreign || t.on.is_some() || t.waits || t.error.is_some()) {
            return Value::Null;
        }
        json!({ "on": t.on.is_some(), "failed": t.error.is_some(), "to": to.1, "waits": if t.waits { packs::progress() } else { None } })
    }

    /// The right-click menu's and the button's item.
    pub(crate) fn translate_item(&self, s: &Shared) -> Option<Value> {
        let tab = self.tabs.get(self.active)?;
        let url = tab.url();
        if !is_web(&url) || internal(&url).is_some() {
            return None;
        }
        let mut item = json!({ "icon": "translate", "label": format!("Translate to {}", target(s).1), "cmd": "translate" });
        if tab.translation.waits {
            item = json!({ "icon": "close", "label": "Cancel download", "detail": packs::progress().unwrap_or_default(), "cmd": "translate-cancel" });
        } else if let Some((_, what)) = needs(s, tab) {
            item["detail"] = what.into();
        } else if tab.translation.on.is_some() {
            item = json!({ "icon": "translate", "label": "Show original", "cmd": "translate-off" });
        }
        Some(item)
    }

    /// Under the address bar's translate button (`right`: its right end, or 0 for the address bar's).
    fn translate_menu(&mut self, s: &Shared, right: u32) -> wry::Result<()> {
        let (Some(item), Some(tab)) = (self.translate_item(s), self.tabs.get(self.active)) else { return Ok(()) };
        let mut items = vec![item];
        let ready = items[0]["detail"].is_null();
        if tab.translation.on.is_none() && ready {
            items[0]["detail"] = if s.settings.translate_with == "local" { "Stays on your computer".into() } else { format!("The page’s text is sent to {}", service_name(s)).into() };
        }
        if let Some(error) = &tab.translation.error {
            items.insert(0, json!({ "icon": "reload", "label": if ready { "Try again" } else { "Download and translate" }, "detail": error, "cmd": "translate" }));
            items.truncate(1 + tab.translation.on.is_some() as usize);
        }
        items.extend([json!({ "sep": true }), json!({ "icon": "settings", "label": "Translation settings", "cmd": "translate-settings" })]);
        let right = if right > 0 { right + 8 } else { self.host.size().0.saturating_sub(GAP) };
        self.menu(Overlay::Menu, json!({ "items": items, "origin": "top right" }), right.saturating_sub(340), self.rows() - 6, 340)
    }

    fn translate_on(&mut self, s: &Shared, i: usize) -> wry::Result<()> {
        let tab = &mut self.tabs[i];
        let (on, t) = (store::origin(&tab.url()), &mut tab.translation);
        *t = Translation { lang: std::mem::take(&mut t.lang), on, run: t.run + 1, ..Default::default() };
        // This computer is slower than a service: less at a time, so what you're looking at comes soon.
        let little = if s.settings.translate_with == "local" { ", 600, 2" } else { "" };
        let script = format!("window.__nookTranslate?.({}{little})", t.run);
        tab.view.as_ref().map_or(Ok(()), |v| v.evaluate_script(&script))
    }

    /// You asked for this just now: say what went wrong.
    fn translate_failed(&self, i: usize) -> wry::Result<()> {
        let looking = i == self.active && in_use(&self.host.window) && self.overlay_mode == Overlay::Hidden;
        if looking { self.bar.evaluate_script("$('translate').click()") } else { Ok(()) }
    }

    /// Another language or service was picked: pages being translated start over with it.
    pub(crate) fn translate_again(&mut self, s: &Shared) -> wry::Result<()> {
        for i in 0..self.tabs.len() {
            if self.tabs[i].translation.on.is_some() {
                self.tabs[i].view.as_ref().map_or(Ok(()), |v| v.evaluate_script("window.__nookTranslate?.(0)"))?;
                self.translate_on(s, i)?;
            }
        }
        Ok(())
    }

    /// A new page came in: still translated if it's on the same site (it starts once the page says its language).
    pub(crate) fn translate_page(&mut self, i: usize) {
        let origin = store::origin(&self.tabs[i].url());
        let t = &mut self.tabs[i].translation;
        *t = Translation { on: t.on.take().filter(|o| origin.as_ref() == Some(o)), run: t.run + 1, ..Default::default() };
    }
}

impl App {
    /// From Nook's toolbar and menus.
    pub(crate) fn translate_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        let win = &mut self.wins[w];
        let i = win.active;
        match cmd {
            "locale" => self.s.locale = arg.chars().take(40).collect(),
            "translate-menu" => win.translate_menu(&self.s, arg.parse().unwrap_or(0))?,
            "translate-settings" => {
                win.hide_overlay()?;
                win.open(&mut self.s, &format!("{}#languages", page("settings")))?;
            }
            "translate-cancel" => {
                win.close_menu()?;
                packs::cancel();
                self.packs_changed()?;
            }
            "local-done" => self.local_done(arg)?,
            "translate" | "translate-off" => {
                win.close_menu()?;
                win.active_view().map_or(Ok(()), |v| v.focus())?;
                if win.translate_item(&self.s).is_none() {
                    return Ok(true);
                }
                let needs = needs(&self.s, &win.tabs[i]).filter(|_| cmd == "translate");
                if let Some((packs, _)) = needs {
                    let t = &mut win.tabs[i].translation;
                    (t.on, t.error, t.waits, t.run) = (None, None, true, t.run + 1);
                    packs::download(packs, self.s.packs_changed());
                } else if cmd == "translate" {
                    win.translate_on(&self.s, i)?;
                } else {
                    let t = &mut win.tabs[i].translation;
                    (t.on, t.error, t.run) = (None, None, t.run + 1);
                    win.active_view().map_or(Ok(()), |v| v.evaluate_script("window.__nookTranslate?.(0)"))?;
                }
                win.render(&self.s)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// From translate.js, in a website: any page can send these.
    pub(crate) fn translate_message(&mut self, w: usize, i: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let to = target(&self.s).0;
        let win = &mut self.wins[w];
        if cmd == "tr-lang" {
            let t = &mut win.tabs[i].translation;
            t.lang = if arg.len() <= 20 && arg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { arg.into() } else { String::new() };
            if t.on.is_some() {
                if base(&t.lang) == base(to) { t.on = None } else { win.translate_on(&self.s, i)? }
            }
            win.render_soon(&self.s);
            return Ok(());
        }
        let Some((run, id, runs)) = parse(arg) else { return Ok(()) };
        let tab = win.tabs[i].id;
        let t = &mut win.tabs[i].translation;
        let size: usize = runs.iter().flatten().map(|n| n.0.len()).sum();
        if cmd != "tr-text" || t.on.is_none() || t.error.is_some() || run != t.run || t.busy >= BUSY_LIMIT || size > ASK_LIMIT {
            return Ok(());
        }
        let service = Service::picked(&self.s, &t.lang).and_then(|s| if t.sent + size > PAGE_LIMIT { Err("This page is too long to translate all of it".into()) } else { Ok(s) });
        match service {
            Err(e) => self.translated(tab, run, id, Err(e)),
            Ok(service) => {
                t.sent += size;
                t.busy += 1;
                if service.id == "local" {
                    let base = if cfg!(target_os = "windows") { format!("http://{}.get/", packs::SCHEME) } else { format!("{}://get/", packs::SCHEME) };
                    let path = packs::path(service.from, service.to).unwrap_or_default();
                    let job = json!({ "tab": tab, "run": run, "id": id, "base": base, "pairs": packs::to_load(&path), "texts": runs.iter().map(markup).collect::<Vec<_>>() });
                    t.asked.insert(id, runs);
                    return win.bar.evaluate_script(&format!("localTranslate({job})"));
                }
                let proxy = self.s.proxy.clone();
                crate::spawn(move || drop(proxy.send_event(Msg::Translated(tab, run, id, service.translate(&runs)))));
                Ok(())
            }
        }
    }

    pub(crate) fn translated(&mut self, tab: u32, run: u32, id: u32, result: Result<Vec<Placed>, String>) -> wry::Result<()> {
        let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
        let win = &mut self.wins[w];
        let t = &mut win.tabs[i].translation;
        if t.run != run || t.on.is_none() {
            return Ok(());
        }
        t.busy = t.busy.saturating_sub(1);
        let first = result.is_err() && t.error.is_none();
        let script = format!("window.__nookTranslated?.({run}, {id}, {})", json!(result.as_ref().ok()));
        if let Err(e) = result {
            t.error = Some(e);
        }
        win.tabs[i].view.as_ref().map_or(Ok(()), |v| v.evaluate_script(&script))?;
        if first {
            win.render(&self.s)?;
            win.translate_failed(i)?;
        }
        Ok(())
    }

    /// local.js's answer: `{ tab, run, id, texts }`, texts null if it couldn't.
    fn local_done(&mut self, arg: &str) -> wry::Result<()> {
        let v: Value = serde_json::from_str(arg).unwrap_or_default();
        let [tab, run, id] = ["tab", "run", "id"].map(|k| v[k].as_u64().unwrap_or(0) as u32);
        let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
        let t = &mut self.wins[w].tabs[i].translation;
        let Some(runs) = Some(run).filter(|r| *r == t.run).and_then(|_| t.asked.remove(&id)) else { return Ok(()) };
        let texts: Vec<&str> = v["texts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let answer = if texts.len() == runs.len() { Ok(runs.iter().zip(texts).map(|(run, text)| place(run, text)).collect()) } else { Err("Couldn’t translate this. Is memory low?".into()) };
        self.translated(tab, run, id, answer)
    }

    /// Settings › Languages' list of what's on this computer.
    pub(crate) fn packs_message(&mut self, cmd: &str, arg: &str) -> wry::Result<()> {
        let to = target(&self.s).0;
        match cmd {
            "pack-add" => {
                if let Some((packs, _)) = language(arg).and_then(|l| packs::needs(l.0, to)) {
                    packs::download(packs, self.s.packs_changed());
                }
            }
            "pack-remove" => packs::remove(arg),
            "pack-cancel" => packs::cancel(),
            // Mozilla is only asked for its list once you've picked this.
            _ if self.s.settings.translate_with == "local" => packs::look_up(self.s.packs_changed()),
            _ => {}
        }
        self.packs_changed()
    }

    /// Downloads got further or ended: Settings shows it, and pages waiting for them are translated.
    pub(crate) fn packs_changed(&mut self) -> wry::Result<()> {
        self.tell_pages("settings", &format!("window.__nookPacks?.({})", packs::to_json(target(&self.s).0)))?;
        let over = packs::progress().is_none();
        for win in &mut self.wins {
            let waiting: Vec<_> = (0..win.tabs.len()).filter(|i| win.tabs[*i].translation.waits).collect();
            for i in waiting.iter().copied().filter(|_| over) {
                win.tabs[i].translation.waits = false;
                if let Some(error) = packs::error() {
                    win.tabs[i].translation.error = Some(error);
                } else if needs(&self.s, &win.tabs[i]).is_none() {
                    win.translate_on(&self.s, i)?;
                }
            }
            if waiting.contains(&win.active) {
                win.render(&self.s)?;
                if over && win.tabs[win.active].translation.error.is_some() {
                    win.translate_failed(win.active)?;
                }
            }
        }
        Ok(())
    }

    /// Settings › Languages: which services have a key (never the key itself), after "service=key" saved one.
    pub(crate) fn translate_keys(&mut self, arg: &str) -> wry::Result<()> {
        if let Some((id, key)) = arg.split_once('=').filter(|(id, key)| ["deepl", "libre"].contains(id) && valid_key(key)) {
            if key.is_empty() { self.s.vault.keys.remove(id); } else { self.s.vault.keys.insert(id.into(), key.into()); }
            self.s.vault.save();
        }
        let saved: Vec<_> = self.s.vault.keys.keys().collect();
        self.tell_pages("settings", &format!("window.__nookKeys?.({}, {})", json!(saved), self.s.vault.ready()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(nodes: &[(&str, u32)]) -> Run {
        nodes.iter().map(|(t, i)| (t.to_string(), *i)).collect()
    }

    fn placed(run: &Run, html: &str, texts: &[&str], order: &[u32]) {
        assert_eq!(place(run, html), (texts.iter().map(|t| t.to_string()).collect(), order.to_vec()), "{html}");
    }

    #[test]
    fn puts_words_back_where_they_belong() {
        let red = run(&[("Tôi thích ", 0), ("chiếc xe màu đỏ", 1), (" của anh ấy.", 0)]);
        assert_eq!(markup(&red), "<a i=0>Tôi thích </a><a i=1>chiếc xe màu đỏ</a><a i=2> của anh ấy.</a>");
        // As Google answered it: "his" now comes before the link, and stays out of it.
        placed(&red, "<a i=0>I like</a> <a i=2>his</a> <a i=1>red car</a> .", &["I like his ", "red car", "."], &[1]);
        // Two links that swap: they're reordered, and what's read between them stays between them.
        let two = run(&[("Le ", 0), ("chat", 1), (" de ", 0), ("Paul", 2), (" dort", 0)]);
        placed(&two, "<a i=3>Paul</a><a i=2>'s</a> <a i=1>cat</a> <a i=4>sleeps</a>", &["", "cat", "'s ", "Paul", " sleeps"], &[2, 1]);
        // An element in two halves: the second reads on as plain text. One left out keeps its place at the end.
        placed(&two, "<a i=1>x</a> <a i=3>y</a> <a i=1>z</a>", &["", "x", " ", "y", " z"], &[1, 2]);
        placed(&two, "<a i=3>y</a>", &["", "", "", "y", ""], &[2, 1]);
        // Two text nodes in one element, spaces the service added, and text read before the first element.
        placed(&run(&[("a", 1), ("b", 1), (" c", 0)]), "( <a i=0>x</a><a i=1>y</a> 's ) z .5", &["(x", "y", "'s ) z .5"], &[1]);
        // Quoted numbers, entities and a line break.
        let link = run(&[("ici", 1), (" & <là>\nfin", 0)]);
        assert_eq!(markup(&link), "<a i=0>ici</a><a i=1> &amp; &lt;là&gt;<br>fin</a>");
        placed(&link, "Right <a i=\"0\">here</a><a i=\"1\"> &amp; &lt;there&gt;<br>it&#39;s &#x41; &bad; end</a>", &["Right here", " & <there>\nit's A &bad; end"], &[1]);
        placed(&run(&[("a", 0)]), "x &lt;b&gt; y", &["x <b> y"], &[]);
        placed(&link, "<a i=9>odd</a><", &["odd", ""], &[1]);
    }

    #[test]
    fn finds_words_read_in_the_wrong_language() {
        let runs: Vec<Run> = ["Chat", "Le chat dort dans la maison de ma voisine depuis ce matin.", "Lait"].iter().map(|t| run(&[(t, 0)])).collect();
        let answer = json!([["Trò chuyện", "en"], ["...", "fr"], ["Lait", "fr"]]);
        assert_eq!(misread(&runs, &answer, "de"), ("fr".into(), vec![0]), "what most of it is in, whatever the page says");
        assert_eq!(misread(&runs[..1], &answer, "fr"), ("fr".into(), vec![0]), "one word: the page's own language");
        assert_eq!(misread(&runs[..1], &answer, ""), ("en".into(), vec![]));
    }

    #[test]
    fn asks_each_service_its_way() {
        let service = |id, key: &str| Service { id, from: "", to: "zh-CN", server: "https://t.example/".into(), key: key.into() };
        let texts = ["a \"b\"\\ & c".to_string()];
        assert_eq!(service("google", "").request(&texts, "auto"), "url = \"https://translate.googleapis.com/translate_a/t?client=gtx&sl=auto&tl=zh-CN&format=html\"\ndata-raw = \"q=a+%22b%22%5C+%26+c\"\n");
        let deepl = service("deepl", "k:fx").request(&texts, "auto");
        assert!(deepl.starts_with("url = \"https://api-free.deepl.com/v2/translate\"") && deepl.contains("DeepL-Auth-Key k:fx") && deepl.contains("ZH-HANS"), "{deepl}");
        assert!(deepl.contains(r#"[\"a \\\"b\\\"\\\\ & c\"]"#), "escaped for JSON, then for curl: {deepl}");
        assert!(service("deepl", "k").request(&texts, "auto").contains("https://api.deepl.com/"));
        let libre = service("libre", "").request(&texts, "auto");
        assert!(libre.contains("https://t.example/translate\"") && libre.contains("zh-Hans") && !libre.contains("api_key"), "{libre}");
        assert_eq!(service("google", "").answers(r#"[["x","fr"],["y","fr"]]"#), ["x", "y"]);
        assert_eq!(service("deepl", "").answers(r#"{"translations":[{"detected_source_language":"FR","text":"x"}]}"#), ["x"]);
        assert_eq!(service("libre", "").answers(r#"{"translatedText":["x","y"]}"#), ["x", "y"]);
        assert!(service("google", "").answers("<html>").is_empty());
    }

    #[test]
    fn checks_what_pages_and_people_send() {
        let (run, id, runs) = parse(r#"{"run":2,"id":7,"runs":[[["a",0],["b",1]]]}"#).unwrap();
        assert_eq!((run, id, runs), (2, 7, vec![vec![("a".to_string(), 0), ("b".to_string(), 1)]]));
        for bad in ["", "{}", r#"{"run":1,"id":1,"runs":[]}"#, r#"{"run":1,"id":1,"runs":[[]]}"#, r#"{"run":1,"id":1,"runs":[[[1,0]]]}"#] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        assert_eq!(["en-US", "zh-Hant-HK", "zh", "nb", "xx"].map(|c| language(c).map(|l| l.0)), [Some("en"), Some("zh-TW"), Some("zh-CN"), Some("no"), None]);
        assert!(valid_server("https://t.example") && valid_server("http://localhost:5000") && valid_server("http://127.0.0.1"));
        assert!(!valid_server("http://t.example") && !valid_server("http://localhost.evil.com") && !valid_server("file:///etc") && !valid_server("https://a b"));
        assert!(valid_key("abc:fx") && !valid_key("a\nurl = x") && !valid_key("a b"));
    }
}
