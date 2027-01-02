//! Keyboard shortcuts (Settings › Keyboard shortcuts): what each does out of the box, and the ones you changed. A combo is
//! written as js/shortcuts.js reads it from a key press: "ctrl+shift+t", with ⌘ as "ctrl".

use crate::{Settings, scripts::SHORTCUTS_JS, shields};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};

/// Command, what Settings calls it, its keys (the first is the one shown). The commands are all in PAGE_SHORTCUTS.
/// Not here, as they can't change: F11 (platform::watch_f11) and Ctrl+1…9 (shortcuts.js).
pub const KEYS: &[(&str, &str, &[&str])] = &[
    ("new", "New tab", &["ctrl+t"]),
    ("close", "Close tab", &["ctrl+w"]),
    ("reopen", "Reopen what you closed last", &["ctrl+shift+t"]),
    ("next", "Next tab", &["ctrl+tab", "ctrl+shift+}"]),
    ("prev", "Previous tab", &["ctrl+shift+tab", "ctrl+shift+{"]),
    ("tabsearch", "Search tabs", &["ctrl+shift+a"]),
    ("window", "New window", &["ctrl+n"]),
    ("private", "New private window", &["ctrl+shift+n"]),
    ("focus", "Go to the address bar", &["ctrl+l"]),
    ("back", "Back", &["alt+arrowleft"]),
    ("forward", "Forward", &["alt+arrowright"]),
    ("reload", "Reload", &["ctrl+r", "f5"]),
    ("find", "Find in page", &["ctrl+f"]),
    ("zoom:in", "Zoom in", &["ctrl++", "ctrl+=", "ctrl+shift++"]),
    ("zoom:out", "Zoom out", &["ctrl+-", "ctrl+shift+_"]),
    ("zoom:reset", "Usual zoom", &["ctrl+0"]),
    ("reader", "Reader mode", &["f9"]),
    ("bookmark", "Bookmark the page", &["ctrl+d"]),
    ("bookmarks", "Bookmarks", &["ctrl+shift+o"]),
    ("marks-bar", "Show or hide the bookmarks bar", &["ctrl+shift+b"]),
    ("history", "History", &["ctrl+h"]),
    ("downloads", "Downloads", &["ctrl+j"]),
    ("settings", "Settings", &["ctrl+,"]),
    ("save", "Save page", &["ctrl+s"]),
    ("print", "Print", &["ctrl+p"]),
    #[cfg(target_os = "windows")]
    ("screenshot", "Take a screenshot", &["ctrl+shift+s"]),
    ("source", "View page source", &["ctrl+u"]),
    ("devtools", "Developer tools", &["f12", "ctrl+shift+i", "ctrl+alt+i"]),
];

/// A combo you may pick: Ctrl or Alt with one character, a function key, or one Nook has anyway. Not what edits text
/// everywhere, nor Ctrl+Alt, which types characters on many keyboards. settings.js checks the same.
fn valid(combo: &str) -> bool {
    if KEYS.iter().any(|k| k.2.contains(&combo)) {
        return true;
    }
    let (ctrl, rest) = combo.strip_prefix("ctrl+").map_or((false, combo), |r| (true, r));
    let (alt, rest) = rest.strip_prefix("alt+").map_or((false, rest), |r| (true, r));
    let (shift, key) = rest.strip_prefix("shift+").map_or((false, rest), |r| (true, r));
    if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
        return key == format!("f{n}") && (1..=12).contains(&n) && n != 11 && !(alt && n == 4);
    }
    let mut chars = key.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    let edits = ctrl && ("acvxyz".contains(c) || (!shift && ('1'..='9').contains(&c)));
    (ctrl != alt) && !edits && !c.is_whitespace() && !c.is_control() && !c.is_uppercase()
}

/// The changed ones as saved or sent: known commands, valid combos (or "" for none), each combo once.
pub fn read(v: &Value) -> BTreeMap<String, String> {
    let mut keys = BTreeMap::new();
    for (cmd, combo) in v.as_object().into_iter().flatten() {
        let combo = combo.as_str().unwrap_or("");
        if KEYS.iter().any(|k| k.0 == cmd) && (combo.is_empty() || valid(combo) && !keys.values().any(|c| c == combo)) {
            keys.insert(cmd.clone(), combo.to_string());
        }
    }
    keys
}

impl Settings {
    /// Command `cmd`'s keys now: yours, or Nook's without any you gave to another.
    fn combos(&self, cmd: &str) -> Vec<&str> {
        match self.keys.get(cmd) {
            Some(own) => Some(own.as_str()).into_iter().filter(|c| !c.is_empty()).collect(),
            None => KEYS.iter().filter(|k| k.0 == cmd).flat_map(|k| k.2).copied().filter(|c| !self.keys.values().any(|own| own == c)).collect(),
        }
    }

    /// How `cmd`'s keys read in a menu: "Ctrl+Shift+T", or "⌘⇧T"; "" if it has none.
    pub fn key(&self, cmd: &str) -> String {
        self.combos(cmd).first().map_or(String::new(), |c| label(c))
    }

    /// All of them, for the toolbar's tips and Settings: command -> label.
    pub fn key_labels(&self) -> Value {
        KEYS.iter().map(|k| (k.0.to_string(), Value::from(self.key(k.0)))).collect::<serde_json::Map<_, _>>().into()
    }

    /// combo -> command, for shortcuts.js.
    fn key_map(&self) -> Value {
        KEYS.iter().flat_map(|k| self.combos(k.0).into_iter().map(|c| (c.to_string(), Value::from(k.0)))).collect::<serde_json::Map<_, _>>().into()
    }
}

fn label(combo: &str) -> String {
    let mac = cfg!(target_os = "macos");
    let (mut out, mut rest) = (String::new(), combo);
    for (part, name, sign) in [("ctrl+", "Ctrl+", "⌘"), ("alt+", "Alt+", "⌥"), ("shift+", "Shift+", "⇧")] {
        if let Some(r) = rest.strip_prefix(part) {
            out += if mac { sign } else { name };
            rest = r;
        }
    }
    let key = match rest {
        "arrowleft" => "←".into(),
        "arrowright" => "→".into(),
        "tab" => "Tab".into(),
        "-" => "−".into(),
        _ => rest.to_uppercase(),
    };
    out + &key
}

/// Only Nook knows it, so a page can't change the shortcuts it runs with.
fn token() -> u64 {
    static TOKEN: OnceLock<u64> = OnceLock::new();
    *TOKEN.get_or_init(shields::random)
}

/// SHORTCUTS_JS for a new webview.
pub fn script(s: &Settings) -> String {
    String::from(SHORTCUTS_JS).replacen("/*KEYS*/{}", &s.key_map().to_string(), 1).replacen("/*TOKEN*/", &format!("'{}'", token()), 1)
}

/// What it says of a link clicked for a new tab ("word,behind,address"): whether that goes behind, and the address. None if a
/// page made it up.
pub fn link(said: &str) -> Option<(bool, &str)> {
    let (place, url) = said.strip_prefix(&token().to_string())?.strip_prefix(',')?.split_once(',')?;
    crate::is_web(url).then_some((place == "behind", url))
}

/// The shortcuts for a webview that has the script already, after a change.
pub fn change(s: &Settings) -> String {
    format!("window.__nookShortcuts?.('{}', {})", token(), s.key_map())
}

/// For Settings: [command, name, its own keys].
pub fn list() -> Value {
    KEYS.iter().map(|k| json!([k.0, k.1, k.2])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_only_from_nooks_own_script() {
        let says = |rest: &str| format!("{}{rest}", token());
        assert_eq!(link(&says(",behind,https://a.example/?x=1,2")), Some((true, "https://a.example/?x=1,2")));
        assert_eq!(link(&says(",front,http://a.example/")), Some((false, "http://a.example/")));
        for bad in [says(",behind,javascript:alert(1)"), says("1,behind,https://a.example/"), says(""), "1,behind,https://a.example/".into(), ",behind,https://a.example/".into()] {
            assert_eq!(link(&bad), None, "{bad}");
        }
    }

    #[test]
    fn combos_you_may_pick() {
        for ok in ["ctrl+k", "alt+d", "ctrl+shift++", "f8", "shift+f2", "ctrl+tab", "ctrl+é", "ctrl+shift+1"] {
            assert!(valid(ok), "{ok}");
        }
        for bad in ["", "k", "shift+k", "ctrl+c", "ctrl+shift+z", "ctrl+3", "f11", "f13", "f05", "alt+f4", "ctrl+alt+k", "ctrl+enter", "ctrl+K", "ctrl+ ", "ctrl+"] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn a_changed_shortcut_takes_over() {
        let mut s = Settings { keys: read(&json!({ "new": "ctrl+k", "find": "ctrl+t", "print": "", "evil": "ctrl+q", "save": "ctrl+c" })), ..Settings::default() };
        let map = s.key_map();
        assert_eq!((&map["ctrl+k"], &map["ctrl+t"]), (&json!("new"), &json!("find")));
        assert!(map["ctrl+p"].is_null() && map["ctrl+f"].is_null() && map["ctrl+q"].is_null());
        assert_eq!(map["ctrl+s"], "save", "Ctrl+C stays for copying");
        assert_eq!((s.key("print"), s.key("source").is_empty()), (String::new(), false));
        s.keys = read(&json!({ "next": "f5" }));
        assert_eq!(s.combos("reload"), ["ctrl+r"], "it has one left");
        assert!(KEYS.iter().all(|k| k.2.iter().all(|c| valid(c)) && crate::scripts::PAGE_SHORTCUTS.contains(&k.0.split(':').next().unwrap())));
    }
}
