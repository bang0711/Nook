//! Translation on this computer: Firefox's translator (Bergamot) and Mozilla's language files, in `translate/` next to
//! the settings. They're downloaded when you ask, with the system's curl, and checked against their SHA-256. Every
//! language is paired with English, so French to Vietnamese takes two packs: fr-en, then en-vi. The translator runs in
//! the toolbar's page (src/scripts/local.js); this keeps its files and hands them to it.
// shortcut: a downloaded pack stays at its version. Compare with the list's if Mozilla's updates start to matter.

use crate::translate::{hidden_curl, language};
use crate::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Mozilla's list of language files, and where they are.
const LIST: &str = "https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models/records";
const FILES: &str = "https://firefox-settings-attachments.cdn.mozilla.net/";
/// The translator itself, as a pack: two files that belong together, so both are pinned.
const ENGINE: &str = "engine";
const ENGINE_FILES: [(&str, &str, u64, &str); 2] = [
    ("bergamot.wasm", "https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-wasm/05082c31-aee8-4249-9e01-c1865afd7520.wasm", 4_960_506, "a3a89d9ad0a4ed8f27bf3e403701b23f5709816f6376438503f2fa5b0182c2dc"),
    ("bergamot.js", "https://raw.githubusercontent.com/mozilla-firefox/firefox/48d55cf7ec80093903e2ef7f58b61a84a22ef716/toolkit/components/translations/bergamot-translator/bergamot-translator.js", 100_187, "faff1ef6285b0d26f01787776fd49299dfb756ecb9688aa990c250e66797b47d"),
];
/// Written last into a pack's folder: without it, the download didn't finish.
const DONE: &str = "done";

#[derive(Clone, Debug, PartialEq)]
struct File {
    name: String,
    url: String,
    size: u64,
    sha256: String,
}

struct State {
    /// Mozilla's list, by pair ("fr-en"). Empty until it's been fetched once.
    list: BTreeMap<String, Vec<File>>,
    /// Packs to download, the first one under way.
    queue: Vec<String>,
    running: bool,
    stop: bool,
    done: u64,
    total: u64,
    error: String,
}

static STATE: Mutex<State> = Mutex::new(State { list: BTreeMap::new(), queue: Vec::new(), running: false, stop: false, done: 0, total: 0, error: String::new() });

/// The state, with the list as last fetched.
fn state() -> std::sync::MutexGuard<'static, State> {
    let mut s = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if s.list.is_empty()
        && let Some(path) = folder("list.json")
    {
        s.list = newest(&store::read(&path));
    }
    s
}

fn folder(name: &str) -> Option<PathBuf> {
    Some(store::file("translate")?.join(name))
}

/// A language of translate::LANGUAGES, as Mozilla writes it.
fn code(lang: &str) -> &str {
    match lang {
        "no" => "nb",
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        lang => lang,
    }
}

/// Each pair's newest finished files. The list has older versions too, trial ones ("2.0a1") and some for phones.
fn newest(list: &Value) -> BTreeMap<String, Vec<File>> {
    let mut found: BTreeMap<String, ((u32, u32), Vec<File>)> = BTreeMap::new();
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b));
    for r in list["data"].as_array().into_iter().flatten() {
        let (text, file) = (|key: &str| r[key].as_str().unwrap_or(""), &r["attachment"]);
        let filter = text("filter_expression");
        let version = text("version").split_once('.').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        let (Some(version), Some(at), Some(size), Some(sha256)) = (version, file["location"].as_str(), file["size"].as_u64(), file["hash"].as_str()) else { continue };
        let (from, to, name) = (text("fromLang"), text("toLang"), text("name"));
        if !(filter.is_empty() || filter.contains("OS != 'Android'")) || ![from, to, name].iter().all(|s| plain(s)) || name == DONE {
            continue;
        }
        let best = found.entry(format!("{from}-{to}")).or_default();
        if version > best.0 {
            *best = (version, Vec::new());
        }
        if version == best.0 {
            best.1.push(File { name: name.into(), url: format!("{FILES}{at}"), size, sha256: sha256.into() });
        }
    }
    found.into_iter().map(|(pair, (_, files))| (pair, files)).filter(|(_, files)| files.len() >= 3).collect()
}

impl State {
    fn files(&self, pack: &str) -> Vec<File> {
        if pack == ENGINE {
            return ENGINE_FILES.iter().map(|(name, url, size, sha256)| File { name: (*name).into(), url: (*url).into(), size: *size, sha256: (*sha256).into() }).collect();
        }
        self.list.get(pack).cloned().unwrap_or_default()
    }

    fn size(&self, packs: &[String]) -> u64 {
        packs.iter().flat_map(|p| self.files(p)).map(|f| f.size).sum()
    }

    /// The packs a translation goes through, or None when Mozilla has none for it.
    fn path(&self, from: &str, to: &str) -> Option<Vec<String>> {
        let path: Vec<String> = [(from, "en"), ("en", to)].iter().filter(|(a, b)| a != b).map(|(a, b)| format!("{}-{}", code(a), code(b))).collect();
        (self.list.is_empty() || path.iter().all(|p| self.list.contains_key(p) || kept(p))).then_some(path)
    }
}

fn kept(pack: &str) -> bool {
    folder(pack).is_some_and(|d| d.join(DONE).exists())
}

fn missing(path: &[String]) -> Vec<String> {
    std::iter::once(ENGINE.to_string()).chain(path.iter().cloned()).filter(|p| !kept(p)).collect()
}

/// The packs from one language to another, or why there are none.
pub(crate) fn path(from: &str, to: &str) -> Result<Vec<String>, String> {
    let name = |code: &str| language(code).map_or("This language", |l| l.1);
    if from.is_empty() {
        return Err("This page doesn’t say its language".into());
    }
    if from == to {
        return Err(format!("This page is already in {}", name(to)));
    }
    state().path(from, to).ok_or_else(|| format!("On your computer: no {} to {}", name(from), name(to)))
}

/// What has to be downloaded first to translate this way: the packs, and how to say so (the size first, as a menu cuts long text).
pub(crate) fn needs(from: &str, to: &str) -> Option<(Vec<String>, String)> {
    let packs = path(from, to).map(|p| missing(&p)).ok().filter(|p| !p.is_empty())?;
    let sized = packs.iter().all(|p| p == ENGINE) || !state().list.is_empty();
    let text = if sized { format!("Downloads {} first: {}", megabytes(state().size(&packs)), names(&packs)) } else { format!("Downloads {} first", names(&packs)) };
    Some((packs, text))
}

/// "French and Vietnamese": the languages of these packs.
fn names(packs: &[String]) -> String {
    let list: Vec<_> = packs.iter().filter_map(|p| p.strip_suffix("-en").or(p.strip_prefix("en-"))).filter_map(language).map(|l| l.1).collect();
    if list.is_empty() { "the translator".into() } else { list.join(" and ") }
}

fn megabytes(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000))
}

/// "French and Vietnamese: 42%" while downloading.
pub(crate) fn progress() -> Option<String> {
    let s = state();
    (!s.queue.is_empty()).then(|| format!("{}: {}%", names(&s.queue), percent(&s)))
}

fn percent(s: &State) -> u64 {
    (s.done * 100).checked_div(s.total).unwrap_or(0).min(99)
}

pub(crate) fn error() -> Option<String> {
    Some(state().error.clone()).filter(|e| !e.is_empty())
}

/// Downloads these packs, one after another. `changed` runs as it goes along.
pub(crate) fn download(packs: Vec<String>, changed: impl Fn() + Send + 'static) {
    let mut s = state();
    if s.queue.is_empty() {
        (s.done, s.total) = (0, 0);
    }
    for pack in packs {
        if !s.queue.contains(&pack) {
            s.queue.push(pack);
        }
    }
    (s.stop, s.error) = (false, String::new());
    if s.queue.is_empty() || std::mem::replace(&mut s.running, true) {
        return;
    }
    drop(s);
    crate::spawn(move || {
        refresh();
        loop {
            let mut s = state();
            s.total = s.done + s.size(&s.queue);
            let Some(pack) = s.queue.first().cloned() else {
                s.running = false;
                break;
            };
            drop(s);
            let result = fetch(&pack, &changed);
            let mut s = state();
            s.queue.retain(|p| *p != pack);
            if let Err(e) = result
                && !e.is_empty()
            {
                s.queue.clear();
                s.error = e;
            }
            drop(s);
            changed();
        }
        changed();
    });
}

/// Fetches Mozilla's list if there's none yet or it's a day old.
fn refresh() {
    let Some(path) = folder("list.json") else { return };
    let old = |t: std::time::SystemTime| t.elapsed().is_ok_and(|e| e > Duration::from_secs(24 * 60 * 60));
    if std::fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| !old(t)) && !state().list.is_empty() {
        return;
    }
    let new = path.with_extension("new");
    let _ = path.parent().map(std::fs::create_dir_all);
    let got = hidden_curl().args(["-fsSL", "--proto", "=https", "--max-time", "30", "-o"]).arg(&new).arg(LIST).status().is_ok_and(|s| s.success());
    let list = if got { newest(&store::read(&new)) } else { BTreeMap::new() };
    if !list.is_empty() {
        state().list = list;
        let _ = std::fs::rename(&new, &path);
    }
}

/// The list for Settings, fetched aside.
pub(crate) fn look_up(changed: impl Fn() + Send + 'static) {
    crate::spawn(move || {
        refresh();
        let mut s = state();
        s.error = if s.list.is_empty() { "No list of languages. Are you online?".into() } else { String::new() };
        drop(s);
        changed();
    });
}

/// Downloads one pack. An empty error: it was cancelled.
fn fetch(pack: &str, changed: &impl Fn()) -> Result<(), String> {
    let files = state().files(pack);
    let before = state().done;
    let dir = folder(pack).filter(|_| !files.is_empty()).ok_or("No list of languages. Are you online?")?;
    let failed = |why: &str| {
        let _ = std::fs::remove_dir_all(&dir);
        Err(why.to_string())
    };
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Err(format!("Couldn’t save it: {e}"));
    }
    let mut start = before;
    for f in &files {
        let path = dir.join(&f.name);
        let mut curl = hidden_curl();
        curl.args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "1000", "--speed-time", "30", "-o"]).arg(&path).arg(&f.url);
        let Ok(mut child) = curl.spawn() else { return failed("Couldn’t run curl, which Nook downloads with") };
        let status = loop {
            if let Ok(Some(status)) = child.try_wait() {
                break status;
            }
            std::thread::sleep(Duration::from_millis(200));
            let mut s = state();
            if s.stop {
                drop(s);
                let _ = child.kill();
                let _ = child.wait();
                return failed("");
            }
            let was = percent(&s);
            s.done = start + std::fs::metadata(&path).map_or(0, |m| m.len());
            if percent(&s) != was {
                drop(s);
                changed();
            }
        };
        let hash = std::fs::read(&path).map(|bytes| Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect::<String>());
        if !status.success() || hash.ok().as_ref() != Some(&f.sha256) {
            state().done = before;
            return failed("The download didn’t finish. Are you online?");
        }
        start += f.size;
        state().done = start;
    }
    std::fs::write(dir.join(DONE), "").map_err(|e| format!("Couldn’t save it: {e}"))
}

pub(crate) fn cancel() {
    let mut s = state();
    (s.stop, s.queue) = (true, Vec::new());
}

/// Deletes a pack, and the translator with the last one.
pub(crate) fn remove(pack: &str) {
    if !downloaded().iter().any(|p| p == pack) {
        return;
    }
    let delete = |pack: &str| folder(pack).map(|dir| std::fs::remove_file(dir.join(DONE)).and_then(|_| std::fs::remove_dir_all(dir)));
    let _ = delete(pack);
    if downloaded().is_empty() && state().queue.is_empty() {
        let _ = delete(ENGINE);
    }
}

/// The finished packs, without the translator.
fn downloaded() -> Vec<String> {
    let dirs = store::file("translate").and_then(|d| std::fs::read_dir(d).ok());
    let mut packs: Vec<_> = dirs.into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|p| p != ENGINE && kept(p)).collect();
    packs.sort();
    packs
}

fn files_in(pack: &str) -> Vec<(String, u64)> {
    let dir = folder(pack).and_then(|d| std::fs::read_dir(d).ok());
    dir.into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len()))).filter(|f| f.0 != DONE).collect()
}

/// For Settings › Languages: what's downloaded, and what could be, to translate to `to`.
pub(crate) fn to_json(to: &str) -> Value {
    let bytes = |pack: &str| files_in(pack).iter().map(|f| f.1).sum::<u64>();
    let have = downloaded();
    let title = |pack: &str| match (pack.strip_suffix("-en").and_then(language), pack.strip_prefix("en-").and_then(language)) {
        (Some(l), _) => format!("{} to English", l.1),
        (_, Some(l)) => format!("English to {}", l.1),
        _ => pack.to_string(),
    };
    // The one that isn't English, for its flag.
    let code = |pack: &str| pack.strip_suffix("-en").or_else(|| pack.strip_prefix("en-")).and_then(language).map(|l| l.0);
    let s = state();
    let more = translate::LANGUAGES.iter().filter(|l| l.0 != to && !s.list.is_empty()).filter_map(|l| {
        let packs: Vec<_> = missing(&s.path(l.0, to)?).into_iter().filter(|p| !s.queue.contains(p)).collect();
        packs.iter().any(|p| p != ENGINE).then(|| json!([l.0, l.1, megabytes(s.size(&packs))]))
    });
    json!({
        "have": have.iter().map(|p| json!([p, title(p), megabytes(bytes(p)), code(p)])).collect::<Vec<_>>(),
        "total": megabytes(have.iter().map(|p| bytes(p)).sum::<u64>() + bytes(ENGINE)),
        "more": more.collect::<Vec<_>>(),
        "ready": !s.list.is_empty(),
        "without": s.path("en", to).is_none().then(|| language(to).map(|l| l.1)),
        "busy": (!s.queue.is_empty()).then(|| json!([names(&s.queue), percent(&s)])),
        "error": s.error,
    })
}

/// What local.js needs to load these packs.
pub(crate) fn to_load(path: &[String]) -> Value {
    path.iter().map(|p| json!({ "name": p, "files": files_in(p).into_iter().map(|f| f.0).collect::<Vec<_>>() })).collect()
}

/// Where the toolbar's page gets the files. Only that page: a website that could ask would learn which you have.
pub(crate) const SCHEME: &str = "nookpacks";
pub(crate) const BAR: &str = "bar";

pub(crate) fn serve(view: &str, uri: &str) -> wry::http::Response<std::borrow::Cow<'static, [u8]>> {
    let mut parts = uri.rsplit('/');
    let (name, pack) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let known = view == BAR && kept(pack) && (pack == ENGINE || downloaded().iter().any(|p| p == pack)) && files_in(pack).iter().any(|f| f.0 == name);
    let bytes = known.then(|| folder(pack).and_then(|d| std::fs::read(d.join(name)).ok())).flatten();
    let reply = wry::http::Response::builder().status(if bytes.is_some() { 200 } else { 404 });
    let reply = reply.header("Content-Type", "application/octet-stream").header("Access-Control-Allow-Origin", "*").header("Cache-Control", "no-store");
    reply.body(bytes.unwrap_or_default().into()).expect("a valid response")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(pair: (&str, &str), version: &str, name: &str, filter: &str) -> Value {
        json!({ "fromLang": pair.0, "toLang": pair.1, "version": version, "name": name, "filter_expression": filter,
            "attachment": { "location": format!("x/{version}-{name}"), "size": 2_000_000, "hash": "ab" } })
    }

    #[test]
    fn takes_the_newest_finished_files() {
        let (fr, ja) = (("fr", "en"), ("ja", "en"));
        let mut list: Vec<Value> = ["1.0", "2.0", "2.1a1"].iter().flat_map(|v| ["model.bin", "lex.bin", "vocab.spm"].map(|n| record(fr, v, n, ""))).collect();
        list.extend(["model.bin", "lex.bin", "srcvocab.spm", "trgvocab.spm"].map(|n| record(ja, "2.0", n, "env.appinfo.OS != 'Android' || env.channel != 'release'")));
        list.extend(["model.bin", "lex.bin", "vocab.spm"].map(|n| record(ja, "2.1", n, "env.appinfo.OS == 'Android' ")));
        list.extend(["../model.bin", "lex.bin", "vocab.spm"].map(|n| record(("de", "en"), "2.0", n, "")));
        let found = newest(&json!({ "data": list }));
        assert_eq!(found.keys().collect::<Vec<_>>(), ["fr-en", "ja-en"], "a file name that leaves its folder doesn't count");
        assert_eq!(found["fr-en"][0], File { name: "model.bin".into(), url: format!("{FILES}x/2.0-model.bin"), size: 2_000_000, sha256: "ab".into() });
        assert_eq!((found["fr-en"].len(), found["ja-en"].len()), (3, 4));
        assert!(newest(&Value::Null).is_empty());
    }

    #[test]
    fn goes_through_english() {
        let files = vec![File { name: "m".into(), url: String::new(), size: 1_500_000, sha256: String::new() }];
        let list = ["fr-en", "en-vi", "zh-Hans-en", "en-nb"].iter().map(|p| (p.to_string(), files.clone())).collect();
        let s = State { list, queue: Vec::new(), running: false, stop: false, done: 0, total: 0, error: String::new() };
        let path = |from, to| s.path(from, to).map(|p| p.join(" "));
        assert_eq!(path("fr", "vi").as_deref(), Some("fr-en en-vi"));
        assert_eq!((path("en", "vi").as_deref(), path("fr", "en").as_deref()), (Some("en-vi"), Some("fr-en")));
        assert_eq!(path("zh-CN", "no").as_deref(), Some("zh-Hans-en en-nb"));
        assert_eq!(path("fr", "km"), None);
        assert_eq!(names(&["engine".into(), "zh-Hans-en".into(), "en-nb".into()]), "Chinese (Simplified) and Norwegian");
        assert_eq!((s.size(&["fr-en".into(), "en-vi".into()]), megabytes(1_500_000)), (3_000_000, "2 MB".into()));
        assert!(super::path("fr", "fr").is_err() && super::path("", "fr").is_err());
    }

    #[test]
    fn only_the_toolbar_gets_files() {
        for (view, uri) in [("", "nookpacks://get/engine/bergamot.js"), (BAR, "nookpacks://get/../settings.json"), (BAR, "nookpacks://get/engine/..")] {
            assert_eq!(serve(view, uri).status(), 404, "{uri}");
        }
    }
}
