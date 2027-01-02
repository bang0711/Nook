//! What Nook itself can do, typed in the address bar: "dark", "split", "clear history". And the tabs that are open already.

use crate::*;

/// Icon, name, command, and what you can type for it, separated by "|".
type Action = (&'static str, &'static str, String, &'static str);

/// Enter runs these right away, and anything of several words: they name what Nook has. Other single words ("print",
/// "mute") are searched for as before, with the action under that.
const AT_ONCE: &[&str] = &["dark", "split", "unsplit", "swap", "history", "downloads", "bookmarks", "passwords", "extensions", "settings"];

/// The action `text` names exactly, if Enter is to run it, and up to two others it could be the start of.
fn matching(all: Vec<Action>, text: &str) -> (Option<Action>, Vec<Action>) {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if text.chars().count() < 3 {
        return (None, Vec::new());
    }
    let (named, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| (text.contains(' ') || AT_ONCE.contains(&text.as_str())) && a.3.split('|').any(|w| w == text));
    let more = rest.into_iter().filter(|a| a.3.split('|').any(|w| w.starts_with(&text))).take(2).collect();
    (named.into_iter().next(), more)
}

impl Win {
    fn actions(&self, s: &Shared) -> Vec<Action> {
        let i = self.active;
        let Some(tab) = self.tabs.get(i) else { return Vec::new() };
        let web = is_web(&tab.url());
        let split = self.pair(self.active).is_some();
        let all = [
            (true, ("moon", "Dark theme", "set:theme=dark".into(), "dark|dark mode|dark theme|night mode|theme")),
            (true, ("sun", "Light theme", "set:theme=light".into(), "light|light mode|light theme|theme")),
            (true, ("theme", "Same theme as your computer", "set:theme=system".into(), "system theme|automatic theme")),
            (true, ("theme", "Accent colour and other looks", "settings-at:appearance".into(), "accent|accent colour|accent color|appearance|colours|colors")),
            (!split, ("split", "Split view with a new tab", format!("split:{i}"), "split|split view|side by side")),
            (split, ("swap", "Swap sides", format!("swap:{i}"), "swap|swap sides|split view|switch sides|flip split view")),
            (split, ("split", "Close split view", format!("unsplit:{i}"), "split|split view|close split view|unsplit")),
            (true, ("trash", "Delete browsing data…", "settings-at:clear".into(), "clear history|delete history|clear browsing data|delete browsing data|clear cache|clear cookies|clear data")),
            (true, ("history", "History", "history".into(), "history|browsing history")),
            (true, ("download", "Downloads", "downloads".into(), "downloads|download list")),
            (true, ("bookmarks", "Bookmarks", "bookmarks".into(), "bookmarks|bookmark manager")),
            (true, ("key", "Passwords", "passwords".into(), "passwords|saved passwords|password manager")),
            (cfg!(target_os = "windows"), ("puzzle", "Extensions", "extensions".into(), "extensions|add-ons|addons")),
            (true, ("settings", "Settings", "settings".into(), "settings|preferences|options")),
            (true, ("settings", "Keyboard shortcuts", "settings-at:shortcuts".into(), "keyboard shortcuts|shortcuts|hotkeys")),
            (true, ("update", "Check for updates", "settings-at:about".into(), "check for updates|update nook|about nook")),
            (true, ("window", "New window", "window".into(), "new window")),
            (true, ("private", "New private window", "private".into(), "private window|new private window|incognito|incognito window")),
            (!self.private, ("space", "New workspace", "space-new".into(), "new workspace|workspace")),
            (!s.closed.is_empty() && !self.private, ("history", "Reopen what you closed last", "reopen".into(), "reopen|reopen tab|reopen closed tab|undo close|closed tabs")),
            (true, ("fullscreen", "Full screen", "fullscreen".into(), "full screen|fullscreen")),
            (!self.on_top, ("sidebar", if self.collapsed { "Expand sidebar" } else { "Collapse sidebar" }, "collapse".into(), "sidebar|hide sidebar|show sidebar|collapse sidebar|expand sidebar")),
            (true, ("sidebar", if self.on_top { "Tabs in the sidebar" } else { "Tabs on top" }, "tab-layout".into(), "tabs on top|vertical tabs|horizontal tabs|tab layout|tabs in the sidebar")),
            (true, ("search", "Find in page", "find".into(), "find in page|find")),
            (self.app_item().is_some_and(|a| a.1 == "app-install"), ("app", "Install this site as an app", "app-install".into(), "app|install|install app|install as an app|site as an app")),
            (web, ("bookmarks", "Bookmark this page", "bookmark".into(), "bookmark this page|bookmark page|add bookmark")),
            (web, ("print", "Print this page", "print".into(), "print|print page|save as pdf")),
            (cfg!(target_os = "windows"), ("screenshot", "Take a screenshot", "screenshot".into(), "screenshot|take a screenshot|screen capture|capture page")),
            (cfg!(target_os = "windows") && self.app.is_none(), ("camera", "Record screen", "record".into(), "record|record screen|screen recording|screen recorder")),
            (web, ("download", "Save page", "save".into(), "save page|save this page")),
            (web, ("qr", "QR code for this page", "qr".into(), "qr|qr code")),
            (web, ("translate", "Translate this page", "translate".into(), "translate|translate page|translate this page")),
            (tab.reader > 0, ("reader", "Reader mode", "reader".into(), "reader|reader mode")),
            (cfg!(target_os = "windows") && web && tab.playing, ("pip", "Picture in picture", "pip".into(), "pip|picture in picture")),
            (web, ("source", "View page source", "source".into(), "view source|page source|view page source")),
            (true, ("devtools", "Developer tools", "devtools".into(), "developer tools|devtools|inspect")),
            (true, ("pin", if tab.pinned { "Unpin this tab" } else { "Pin this tab" }, format!("pin:{i}"), if tab.pinned { "unpin|unpin tab" } else { "pin tab|pin this tab" })),
            (true, ("muted", if tab.muted { "Unmute this tab" } else { "Mute this tab" }, format!("mute-tab:{i}"), if tab.muted { "unmute|unmute tab" } else { "mute|mute tab|mute this tab" })),
            (true, ("duplicate", "Duplicate this tab", format!("dup:{i}"), "duplicate|duplicate tab")),
            (true, ("close", "Close other tabs", format!("close-others:{i}"), "close other tabs|close others")),
        ];
        all.into_iter().filter(|a| a.0).map(|a| a.1).collect()
    }

    /// The command for what was typed, when Enter is to run it.
    pub(crate) fn action(&self, s: &Shared, text: &str) -> Option<String> {
        matching(self.actions(s), text).0.map(|a| a.2)
    }

    /// Rows for the suggestions: the one Enter runs, and others.
    pub(crate) fn action_rows(&self, s: &Shared, text: &str) -> (Option<Value>, Vec<Value>) {
        let (named, more) = matching(self.actions(s), text);
        let row = |a: Action| json!({ "label": a.1, "sub": "Nook", "icon": a.0, "cmd": format!("act:{}", a.2), "value": text });
        (named.map(row), more.into_iter().map(row).collect())
    }
}

/// An open tab in the suggestions, from App's list for them (Win::others).
pub(crate) fn tab_row(t: &Value, icon: Option<String>) -> Value {
    let url = t["url"].as_str().unwrap_or_default();
    let title = t["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(url);
    json!({ "label": title, "sub": url.strip_prefix("https://").unwrap_or(url), "hl": true, "icon": "globe", "img": icon, "kbd": "Switch to tab", "cmd": format!("goto-tab:{}", t["id"]), "value": url })
}

/// The open tab the address being filled in ("youtube.com", which goes to `url`) stands for: that very page, or the one
/// on its site you used last. `tabs`: last used first.
pub(crate) fn open_already<'a>(tabs: &'a [Value], typed: &str, url: &str) -> Option<&'a Value> {
    let bare = |u: &str| store::host(u).map(|h| h.trim_start_matches("www.").to_ascii_lowercase());
    let same = |t: &&Value| t["url"].as_str().is_some_and(|u| u.trim_end_matches('/') == url.trim_end_matches('/'));
    let site = |t: &&Value| !typed.contains('/') && t["url"].as_str().and_then(bare).is_some_and(|h| Some(h) == bare(url));
    tabs.iter().find(same).or_else(|| tabs.iter().find(site))
}

impl App {
    /// The other tabs, for window `w`'s suggestions: in every window of its kind, last used first.
    pub(crate) fn list_others(&mut self, w: usize) {
        let private = self.wins[w].private;
        let here = self.wins[w].tabs.get(self.wins[w].active).map(|t| t.id);
        let mut tabs: Vec<_> = self.wins.iter().filter(|x| x.private == private && !x.quitting).flat_map(|x| &x.tabs).filter(|t| Some(t.id) != here).collect();
        tabs.sort_by_key(|t| std::cmp::Reverse(t.last_used));
        let list = tabs.into_iter().map(|t| (t, t.url())).filter(|(_, url)| is_web(url));
        self.wins[w].others = list.map(|(t, url)| json!({ "id": t.id, "title": t.title, "url": url, "icon": t.icon })).collect();
    }

    /// Something other than a page was picked in window `w`'s address bar: it shows the page's address again.
    pub(crate) fn leave_field(&mut self, w: usize) -> wry::Result<()> {
        self.wins[w].hide_overlay()?;
        self.wins[w].bar.evaluate_script("leaveField()")
    }

    /// The command of a row that isn't a page's, or typed out: it runs as from its button or its shortcut.
    pub(crate) fn act(&mut self, w: usize, inner: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        self.leave_field(w)?;
        self.wins[w].to_page()?;
        match inner.strip_prefix("set:") {
            Some(set) => self.internal_message(w, 0, "set", set), // as nook://settings sends it (the tab isn't used)
            None => self.handle(Msg::Ui(self.wins[w].id(), inner.to_string()), target),
        }
    }

    /// Goes to tab `id`, in whichever window it is. An empty tab you typed in closes: you didn't need it.
    pub(crate) fn go_to_tab(&mut self, w: usize, id: u32) -> wry::Result<()> {
        self.leave_field(w)?;
        let Some((to, i)) = self.find_tab(id) else { return Ok(()) };
        let empty = self.wins[w].tabs.get(self.wins[w].active).filter(|t| t.id != id && internal(&t.url()) == Some("newtab")).map(|t| t.id);
        if to != w {
            self.front(to);
        }
        self.wins[to].select(&mut self.s, i)?;
        if let Some(at) = empty.and_then(|id| self.wins[w].tabs.iter().position(|t| t.id == id)).filter(|_| self.wins[w].tabs.len() > 1) {
            self.wins[w].close(&mut self.s, at)?;
        }
        self.wins[to].to_page()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_for_actions() {
        let all = || vec![("moon", "Dark theme", "dark".to_string(), "dark|dark mode"), ("print", "Print", "print".to_string(), "print|print page"), ("trash", "Clear", "clear".to_string(), "clear history")];
        let run = |text| {
            let (named, more) = matching(all(), text);
            (named.map(|a| a.2), more.into_iter().map(|a| a.2).collect::<Vec<_>>())
        };
        assert_eq!(run("Dark"), (Some("dark".into()), vec![]));
        assert_eq!(run(" clear  history "), (Some("clear".into()), vec![]));
        assert_eq!(run("print"), (None, vec!["print".to_string()]), "a word you may want to search for");
        assert_eq!(run("cle"), (None, vec!["clear".to_string()]));
        assert_eq!(run("dark matter"), (None, vec![]));
        assert_eq!(run("da"), (None, vec![]));
    }

    #[test]
    fn a_page_thats_open_already() {
        let tabs = [json!({ "id": 1, "url": "https://www.youtube.com/watch?v=1" }), json!({ "id": 2, "url": "https://www.youtube.com/" }), json!({ "id": 3, "url": "https://a.com/x" })];
        let id = |typed, url| open_already(&tabs, typed, url).map(|t| t["id"].clone());
        assert_eq!(id("you", "https://www.youtube.com/"), Some(json!(2)), "the page itself first");
        assert_eq!(id("a.c", "https://a.com/"), Some(json!(3)));
        assert_eq!(id("a.com/", "https://a.com/y"), None, "another page of it");
        assert_eq!(id("b", "https://b.com/"), None);
    }
}
