//! Suggested searches from the search engine for the address bar, like Brave's. The engines' answers can't be
//! read from a page (they don't allow it, no CORS) and Nook has no HTTP client, so the system's curl fetches
//! them, on one thread that always takes the newest query: fast typing doesn't queue up requests.
use crate::*;
use std::sync::{Condvar, Mutex, Once};

struct Ask {
    win: WindowId,
    query: String,
    url: String,
}

static NEXT: Mutex<Option<Ask>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
static STARTED: Once = Once::new();

/// Asks `engine` for suggestions for `query`; they come back as Msg::Hints for window `win`. An ask that hasn't
/// started yet is replaced. Engines without suggestions (store::SUGGEST) are never asked.
pub fn ask(proxy: &EventLoopProxy<Msg>, win: WindowId, engine: &str, query: &str) {
    let Some((_, base)) = store::SUGGEST.iter().find(|s| s.0 == engine) else { return };
    let url = format!("{base}{}", store::encode_query(query));
    *NEXT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ask { win, query: query.to_string(), url });
    WAKE.notify_one();
    STARTED.call_once(|| {
        let proxy = proxy.clone();
        std::thread::spawn(move || loop {
            let ask = {
                let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    match next.take() {
                        Some(ask) => break ask,
                        None => next = WAKE.wait(next).unwrap_or_else(|e| e.into_inner()),
                    }
                }
            };
            if proxy.send_event(Msg::Hints(ask.win, ask.query, fetch(&ask.url).map_or_else(Vec::new, |t| parse(&t)))).is_err() {
                break; // Nook is closing
            }
        });
    });
}

fn fetch(url: &str) -> Option<String> {
    let mut curl = std::process::Command::new("curl");
    curl.args(["-fsSL", "--proto", "=https", "--max-time", "3", "-A", "Mozilla/5.0", url]);
    #[cfg(target_os = "windows")]
    std::os::windows::process::CommandExt::creation_flags(&mut curl, 0x0800_0000); // CREATE_NO_WINDOW
    let out = curl.output().ok().filter(|o| o.status.success())?;
    String::from_utf8(out.stdout).ok()
}

/// OpenSearch's `["query", ["suggestion", ...]]`: the suggestions, at most 6, plain one-line text.
fn parse(text: &str) -> Vec<String> {
    let value: Value = serde_json::from_str(text).unwrap_or_default();
    let mut hints: Vec<String> = Vec::new();
    for hint in value[1].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let hint: String = hint.trim().chars().filter(|c| !c.is_control()).take(200).collect();
        if !hint.is_empty() && !hints.contains(&hint) {
            hints.push(hint);
        }
    }
    hints.truncate(6);
    hints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_opensearch_suggestions() {
        assert_eq!(parse(r#"["rust",["rust lang","rust","rust lang"," rust\ngame ",3,""]]"#), ["rust lang", "rust", "rustgame"]);
        assert!(parse("<html>").is_empty());
        assert!(parse(r#"{"error":1}"#).is_empty());
        assert_eq!(parse(&format!(r#"["a",[{}]]"#, (0..9).map(|i| format!("\"a{i}\"")).collect::<Vec<_>>().join(","))).len(), 6);
        assert_eq!(store::encode_query("rúst & co"), "r%C3%BAst+%26+co");
    }
}
