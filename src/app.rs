//! The app: every window, the event loop's messages, and what pages and the toolbar send.

use crate::*;

pub(crate) enum Msg {
    /// From a window's toolbar or overlay (Nook's own pages, trusted).
    Ui(WindowId, String),
    Title(u32, String),
    /// A picture of a tab for its preview (platform::snapshot), as a data: URL.
    Thumb(u32, String),
    /// A tab started (true) or finished (false) loading.
    Load(u32, bool),
    /// From a page's injected scripts. Any page can post anything here, so it's checked.
    Page(u32, String),
    /// A tab was about to open a click-logging redirect: open where it leads instead (store::skip_redirect).
    Redirect(u32, String),
    /// A page opened a link in a new tab (target=_blank or window.open without a size).
    Popup(u32, String),
    /// A window's closing animation has played: close it now.
    Exit(WindowId),
    /// Once a minute: put tabs unused for SLEEP_AFTER to sleep.
    Tick,
    DownloadStarted(String, PathBuf),
    DownloadDone(String, Option<PathBuf>, bool),
    AdblockReady,
    /// An update finished downloading, or failed (update::install).
    UpdateDone,
    /// Another `nook` was started: open its links here (or a new window if it had none).
    #[cfg(unix)]
    Links(Vec<String>),
    /// Linux: a page asks for the camera, microphone, location... (tab, request, what).
    #[cfg(target_os = "linux")]
    Permission(u32, u32, &'static str),
}

pub(crate) struct App {
    pub(crate) wins: Vec<Win>,
    pub(crate) s: Shared,
    /// The last session written, to skip rewriting an unchanged file.
    pub(crate) saved: String,
}

impl App {
    pub(crate) fn win_index(&self, id: WindowId) -> Option<usize> {
        self.wins.iter().position(|w| w.id() == id)
    }

    /// The window and position of a tab.
    pub(crate) fn find_tab(&self, tab: u32) -> Option<(usize, usize)> {
        self.wins.iter().enumerate().find_map(|(w, win)| win.tabs.iter().position(|t| t.id == tab).map(|i| (w, i)))
    }

    /// Opens a window with saved tabs (asleep, except the active one) or a start page.
    pub(crate) fn new_window(&mut self, target: &EventLoopWindowTarget<Msg>, private: bool, saved: Saved) -> wry::Result<()> {
        let mut win = Win::new(target, &mut self.s, private)?;
        if saved.tabs.is_empty() {
            win.open(&mut self.s, &page("newtab"))?;
        } else {
            (win.tabs, win.groups, win.pins_collapsed) = (saved.tabs, saved.groups, saved.pins_collapsed);
            win.select(&mut self.s, saved.active.min(win.tabs.len() - 1))?;
        }
        self.wins.push(win);
        Ok(())
    }

    pub(crate) fn render_all(&self) -> wry::Result<()> {
        self.wins.iter().try_for_each(|w| w.render(&self.s))
    }

    /// Saves the downloads list and updates the toolbar and any open nook://downloads tabs.
    pub(crate) fn downloads_changed(&mut self) -> wry::Result<()> {
        Download::save(&self.s.downloads);
        for win in self.wins.iter_mut().filter(|w| w.bubble) {
            win.downloads_menu(&self.s, true)?;
        }
        let list = Download::list(&self.s.downloads);
        for view in self.wins.iter().flat_map(|w| &w.tabs).filter(|t| internal(&t.url()) == Some("downloads")).filter_map(|t| t.view.as_ref()) {
            view.evaluate_script(&format!("window.__nookDownloads?.({list})"))?;
        }
        self.render_all()
    }

    pub(crate) fn run(&mut self, w: usize, cmd: &str, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        match self.wins[w].command(&mut self.s, cmd, arg)? {
            Action::None => {}
            Action::CloseWindow => self.close_window(w),
            Action::NewWindow { private } => self.new_window(target, private, Saved::default())?,
        }
        Ok(())
    }

    pub(crate) fn close_window(&mut self, w: usize) {
        if !self.wins[w].start_close(&self.s) {
            self.wins.remove(w);
        }
    }

    /// Writes session.json when the open tabs changed. Skipped while no normal window is open, so closing the
    /// last window (or leaving only private ones) keeps its tabs for next time.
    pub(crate) fn save_session(&mut self) {
        let windows: Vec<_> = self.wins.iter().filter(|w| !w.quitting).filter_map(Win::session).collect();
        if windows.is_empty() {
            return;
        }
        let session = json!({ "windows": windows });
        let text = session.to_string();
        if text != self.saved {
            if let Some(path) = store::file("session.json") {
                store::write(&path, &session);
            }
            self.saved = text;
        }
    }

    /// Asks window `w`'s toolbar to download the ad blocking lists when they're due: Nook has no HTTP client
    /// of its own, so the web engine fetches them.
    fn fetch_lists(&self, w: usize) -> wry::Result<()> {
        match store::file("adblock") {
            Some(dir) if self.s.settings.block_ads && adblock::should_fetch(&dir) => self.wins[w].bar.evaluate_script(&format!("fetchLists({})", json!(adblock::LISTS))),
            _ => Ok(()),
        }
    }

    /// Asks window `w`'s toolbar to fetch the latest release when a check is due (daily, or `by_hand`).
    fn check_update(&mut self, w: usize, by_hand: bool) -> wry::Result<()> {
        if !update::should_check(by_hand) {
            return Ok(());
        }
        self.update_changed()?;
        self.wins[w].bar.evaluate_script(&format!("checkUpdate({})", json!(update::LATEST)))
    }

    /// Shows the update's progress on open Settings pages.
    fn update_changed(&self) -> wry::Result<()> {
        let state = update::to_json();
        for view in self.wins.iter().flat_map(|w| &w.tabs).filter(|t| internal(&t.url()) == Some("settings")).filter_map(|t| t.view.as_ref()) {
            view.evaluate_script(&format!("window.__nookUpdate?.({state})"))?;
        }
        Ok(())
    }

    pub(crate) fn handle(&mut self, msg: Msg, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        match msg {
            Msg::Exit(id) => {
                if let Some(w) = self.win_index(id) {
                    self.wins.remove(w);
                }
            }
            Msg::Tick => {
                for w in &mut self.wins {
                    w.sleep_idle_tabs(&self.s)?;
                }
                if let Some(w) = self.wins.iter().position(|w| !w.private) {
                    self.fetch_lists(w)?;
                    self.check_update(w, false)?;
                }
            }
            Msg::UpdateDone => self.update_changed()?,
            Msg::AdblockReady => {
                for view in self.wins.iter().flat_map(|w| &w.tabs).filter_map(|t| t.view.as_ref()) {
                    adblock::apply(view, self.s.settings.block_ads);
                }
            }
            Msg::DownloadStarted(url, path) => {
                self.s.downloads.push(Download { url, path, done: None, time: store::now_secs() });
                let extra = self.s.downloads.len().saturating_sub(MAX_DOWNLOADS);
                self.s.downloads.drain(..extra);
                self.downloads_changed()?;
                // Like Brave, the downloads bubble opens by itself, in the window being used, unless a menu is up.
                if let Some(win) = self.wins.iter_mut().find(|w| in_use(&w.host.window) && w.overlay_mode != Overlay::Menu) {
                    win.downloads_menu(&self.s, false)?;
                }
            }
            Msg::DownloadDone(url, path, ok) => {
                let d = self.s.downloads.iter_mut().rev().find(|d| d.done.is_none() && path.as_ref().map_or(d.url == url, |p| *p == d.path));
                if let Some(d) = d {
                    d.done = Some(ok);
                }
                self.downloads_changed()?;
            }
            #[cfg(target_os = "linux")]
            Msg::Permission(tab, request, what) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(permissions::answer(request, false)) };
                let site = store::host(&self.wins[w].tabs[i].url()).unwrap_or("This page").to_string();
                self.wins[w].prompts.push((tab, request, format!("{site} wants to use your {what}")));
                if self.wins[w].prompts.len() == 1 {
                    self.wins[w].show_prompt()?;
                }
            }
            #[cfg(unix)]
            Msg::Links(links) if links.is_empty() => self.new_window(target, false, Saved::default())?,
            #[cfg(unix)]
            Msg::Links(links) => self.open_links(links)?,
            Msg::Popup(tab, url) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].open(&mut self.s, &url)?;
                }
            }
            Msg::Redirect(tab, url) => {
                if let Some(view) = self.find_tab(tab).and_then(|(w, i)| self.wins[w].tabs[i].view.as_ref()) {
                    view.load_url(&url)?;
                }
            }
            Msg::Load(tab, started) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                win.tabs[i].loading = started;
                if !started {
                    if i == win.active {
                        win.layout()?;
                    }
                    let t = &win.tabs[i];
                    if !win.private {
                        record_history(&t.url(), &t.title, self.s.settings.history_days);
                    }
                }
                win.render(&self.s)?;
            }
            Msg::Thumb(tab, url) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].thumb(tab, &url)?;
                }
            }
            Msg::Title(tab, title) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                win.tabs[i].title = title;
                if !win.private {
                    record_history(&win.tabs[i].url(), &win.tabs[i].title, self.s.settings.history_days);
                }
                win.render(&self.s)?;
            }
            Msg::Page(tab, msg) => self.page_message(tab, &msg, target)?,
            Msg::Ui(id, msg) => {
                let Some(w) = self.win_index(id) else { return Ok(()) };
                let (cmd, arg) = msg.split_once(':').unwrap_or((&msg, ""));
                let win = &mut self.wins[w];
                match cmd {
                    "ready" => {
                        self.s.reduce_motion = arg == "reduce";
                        win.render(&self.s)?;
                        if !win.private {
                            self.fetch_lists(w)?;
                        }
                    }
                    // The ad blocking lists, downloaded by toolbar.html's fetchLists.
                    "adlists" => {
                        if let Some(dir) = store::file("adblock") {
                            let ready = self.s.proxy.clone();
                            adblock::update(&dir, arg, Box::new(move || drop(ready.send_event(Msg::AdblockReady))));
                        }
                    }
                    "collapse" => {
                        win.collapsed = !win.collapsed;
                        win.peek(false)?;
                        if win.overlay_mode == Overlay::Preview {
                            win.hide_overlay()?; // its tab's row is going (a shortcut can collapse while hovering)
                        }
                        self.s.settings.sidebar_collapsed = win.collapsed;
                        self.s.save_settings();
                        // toolbar.html animates the sidebar and reports its width each frame ("width:N"), then "width:done".
                        win.render(&self.s)?;
                    }
                    "width" => match arg.parse::<u32>() {
                        Ok(px) => {
                            if let Some(view) = win.active_view() {
                                win.slide(view, px.clamp(RAIL_W, SIDEBAR_W))?;
                            }
                        }
                        Err(_) => win.layout()?,
                    },
                    "peek" => win.peek(arg == "1")?,
                    // The downloads bubble's ✕ and "Clear all": same as the downloads page's (the tab index isn't used).
                    "forget-download" | "clear-downloads" => self.internal_message(w, 0, cmd, arg)?,
                    // The peek sidebar's drawer animation, one frame at a time (toolbar.html's drawer()).
                    "shown" => {
                        if let Some((seq, x, y, w, h)) = win.overlay_at {
                            if arg == seq.to_string() {
                                win.overlay_at = None;
                                win.overlay.set_bounds(rect(x, y, w, h))?;
                            }
                        }
                    }
                    // Windows: the panels on show (a submenu opened or closed), to clip the overlay to.
                    #[cfg(target_os = "windows")]
                    "region" => {
                        if let (Overlay::Menu, Ok(panels)) = (win.overlay_mode, serde_json::from_str::<Vec<(u32, u32, u32, u32)>>(arg)) {
                            round_corners(&win.overlay, &panels, win.host.window.scale_factor());
                        }
                    }
                    "peekw" => {
                        if win.overlay_mode == Overlay::Peek {
                            win.overlay.set_bounds(win.flyout_rect(arg.parse().unwrap_or(SIDEBAR_W)))?;
                        }
                    }
                    "drag" => drop(win.host.window.drag_window()),
                    "resize" => {
                        if let Some(dir) = resize_direction(arg) {
                            drop(win.host.window.drag_resize_window(dir));
                        }
                    }
                    "minimize" => win.host.window.set_minimized(true),
                    "maximize" => win.host.window.set_maximized(!win.host.window.is_maximized()),
                    "quit" => self.close_window(w),
                    "update-info" | "install-update" | "relaunch" => {
                        win.hide_overlay()?;
                        self.internal_message(w, 0, cmd, arg)?;
                    }
                    _ => self.run(w, cmd, arg, target)?,
                }
            }
        }
        Ok(())
    }

    pub(crate) fn page_message(&mut self, tab: u32, msg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
        let url = self.wins[w].tabs[i].url();
        let (cmd, arg) = msg.split_once(':').unwrap_or((msg, ""));
        if msg == "media:1" || msg == "media:0" {
            self.wins[w].tabs[i].playing = msg == "media:1";
        } else if let Some((changed, icon)) =
            msg.strip_prefix("icon:").map(|i| (false, i)).or_else(|| msg.strip_prefix("icon-change:").map(|i| (true, i))).filter(|(_, u)| valid_icon(u))
        {
            let win = &mut self.wins[w];
            win.tabs[i].icon = icon.to_string();
            // "icon:" comes once per page load, so it counts as a visit for the start page's tiles; "icon-change:"
            // is the page changing it later. Both go on the page's history entry.
            if let (Some(origin), false) = (store::origin(&url).filter(|_| internal(&url).is_none()), win.private) {
                if let Some(path) = store::file("sites.json") {
                    store::record_visit(&path, &origin, icon, !changed);
                }
                if let Some(path) = store::file("history.json") {
                    store::set_history_icon(&path, &url, icon);
                }
            }
            win.render(&self.s)?;
        } else if cmd == "ctx" {
            // CONTEXT_JS: a right-click. Like shortcuts, only from the tab you're looking at in the window you're using.
            let win = &mut self.wins[w];
            if let (true, Ok(c)) = (i == win.active && in_use(&win.host.window), serde_json::from_str::<Value>(arg)) {
                win.context_menu(&self.s, &c)?;
            }
        } else if cmd == "sourcetext" {
            // The reply to "source", from the tab that was asked, once.
            let win = &mut self.wins[w];
            if win.awaiting_source == Some(tab) {
                win.awaiting_source = None;
                let mut end = arg.len().min(SOURCE_LIMIT);
                while !arg.is_char_boundary(end) {
                    end -= 1;
                }
                *SOURCE.lock().unwrap_or_else(|e| e.into_inner()) = (url, arg[..end].to_string());
                win.open(&mut self.s, &page("source"))?;
            }
        } else if cmd == "found" {
            // FIND_JS's "current,total" for the find bar. Any page can post this, so: numbers only, active tab only.
            let win = &self.wins[w];
            let mut n = arg.split(',').map(str::parse::<u32>);
            if let (true, Some(Ok(at)), Some(Ok(total))) = (i == win.active, n.next(), n.next()) {
                win.bar.evaluate_script(&format!("found({at}, {total})"))?;
            }
        } else if PAGE_SHORTCUTS.contains(&cmd) {
            // Only from the tab you're looking at, in the window you're using; new windows at most once a second.
            let win = &self.wins[w];
            let opens_window = matches!(cmd, "window" | "private");
            let too_soon = opens_window && self.s.last_new_window.is_some_and(|t| t.elapsed() < Duration::from_secs(1));
            if i == win.active && in_use(&win.host.window) && !too_soon {
                if opens_window {
                    self.s.last_new_window = Some(Instant::now());
                }
                self.run(w, cmd, arg, target)?;
            }
        } else if internal(&url).is_some() {
            // Nook's own pages only: any website could post the same text.
            self.internal_message(w, i, cmd, arg)?;
        }
        Ok(())
    }

    pub(crate) fn internal_message(&mut self, w: usize, i: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let download = arg.parse::<usize>().ok().filter(|&d| d < self.s.downloads.len());
        match cmd {
            // nook://downloads
            "reveal" => {
                if let Some(path) = Download::finished(&self.s.downloads, arg) {
                    reveal(path);
                }
            }
            "open-download" => {
                if let Some(path) = Download::finished(&self.s.downloads, arg) {
                    open_path(path);
                }
            }
            "forget-download" => {
                if let Some(d) = download.filter(|&d| self.s.downloads[d].done.is_some()) {
                    self.s.downloads.remove(d);
                    self.downloads_changed()?;
                }
            }
            // Loads the link again in the downloads tab: the engine turns it into a new download and the tab stays.
            // If the link now leads to a web page instead (an expired link, say), the tab shows that page.
            "retry" => {
                if let Some(d) = download.filter(|&d| self.s.downloads[d].done == Some(false) && is_web(&self.s.downloads[d].url)) {
                    let url = self.s.downloads.remove(d).url;
                    self.downloads_changed()?;
                    if let Some(view) = &self.wins[w].tabs[i].view {
                        view.load_url(&url)?;
                    }
                }
            }
            // Updates: the toolbar's answer (checkUpdate), and Settings › About's and the menu's buttons.
            "update-info" => {
                update::checked(arg);
                self.update_changed()?;
            }
            "check-update" => {
                if let Some(w) = self.wins.iter().position(|w| !w.private) {
                    self.check_update(w, true)?;
                }
            }
            "install-update" => {
                let proxy = self.s.proxy.clone();
                update::install(Box::new(move || drop(proxy.send_event(Msg::UpdateDone))));
                self.update_changed()?;
            }
            "relaunch" => {
                if matches!(update::state(), update::State::Ready { .. }) && update::relaunch() {
                    self.save_session();
                    self.wins.clear(); // the event loop exits once no window is left
                }
            }
            "open-downloads" => open_path(&Download::folder(&self.s.downloads)),
            "clear-downloads" => {
                self.s.downloads.retain(|d| d.done.is_none()); // running ones stay
                self.downloads_changed()?;
            }
            "go" => {
                let target = store::to_url(arg, self.s.settings.search_url(self.wins[w].private));
                if let Some(view) = &self.wins[w].tabs[i].view {
                    view.load_url(&target)?;
                }
            }
            "forget" => {
                if let Some(path) = store::file("sites.json") {
                    store::forget(&path, arg);
                }
            }
            "forget-history" => {
                if let Some(path) = store::file("history.json") {
                    store::forget(&path, arg);
                }
            }
            // Settings' "Delete browsing data": `<seconds back, 0 = all time>,<what: h history, d downloads,
            // c cookies and site data, k cache>`.
            "clear-browsing" => {
                let (secs, what) = arg.split_once(',').unwrap_or(("0", arg));
                let secs: u64 = secs.parse().unwrap_or(0);
                let since = if secs == 0 { 0 } else { store::now_secs().saturating_sub(secs) };
                if what.contains('h') {
                    if secs == 0 {
                        for name in ["history.json", "sites.json"] {
                            if let Some(path) = store::file(name) {
                                let _ = std::fs::remove_file(path);
                            }
                        }
                    } else if let Some(path) = store::file("history.json") {
                        // shortcut: the start page's sites keep no times, so only "All time" clears them.
                        let mut list = store::read_list(&path);
                        list.retain(|e| e["time"].as_u64().unwrap_or(0) < since);
                        store::write(&path, &Value::Array(list));
                    }
                    self.s.closed.clear();
                }
                if what.contains('d') {
                    self.s.downloads.retain(|d| d.done.is_none() || d.time < since); // running ones stay
                    self.downloads_changed()?;
                }
                let (cookies, cache) = (what.contains('c'), what.contains('k'));
                // The profile is shared, so any normal webview clears it (the settings page itself is one).
                if (cookies || cache)
                    && let Some(view) = self.wins.iter().filter(|w| !w.private).flat_map(|w| &w.tabs).find_map(|t| t.view.as_ref())
                {
                    clear_site_data(view, cookies, cache, secs);
                }
            }
            "set" => {
                let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
                if self.s.settings.set(key, value) {
                    self.s.save_settings();
                    adblock::set_enabled(self.s.settings.block_ads);
                    for view in self.wins.iter().flat_map(|w| &w.tabs).filter_map(|t| t.view.as_ref()) {
                        adblock::apply(view, self.s.settings.block_ads);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Links handed to Nook by the system (another app, or `nook <url>`): open them in the last-used window.
    pub(crate) fn open_links(&mut self, urls: impl IntoIterator<Item = String>) -> wry::Result<()> {
        let Some(w) = self.wins.iter().rposition(|w| !w.private && !w.quitting) else { return Ok(()) };
        for url in urls.into_iter().filter(|u| u.starts_with("https://") || u.starts_with("http://") || u.starts_with("file://")) {
            self.wins[w].open(&mut self.s, &url)?;
        }
        Ok(())
    }
}

pub(crate) fn record_history(url: &str, title: &str, keep_days: u32) {
    if internal(url).is_none() && store::origin(url).is_some() {
        if let Some(path) = store::file("history.json") {
            store::record_history(&path, url, title, store::now_secs(), keep_days);
        }
    }
}

/// Tabs from session.json: every window's tabs when restoring is on, otherwise only pinned tabs (one window).
pub(crate) fn restore(s: &mut Shared) -> Vec<Saved> {
    let session = store::file("session.json").map(|p| store::read(&p)).unwrap_or(Value::Null);
    let mut windows = Vec::new();
    for w in session["windows"].as_array().into_iter().flatten() {
        let mut tabs = Vec::new();
        let mut active = w["active"].as_u64().unwrap_or(0) as usize;
        for (i, t) in w["tabs"].as_array().into_iter().flatten().enumerate() {
            let pinned = t["pinned"].as_bool().unwrap_or(false);
            let url = t["url"].as_str().unwrap_or_default();
            if url.is_empty() || (!s.settings.restore && !pinned) {
                if i < active && active > 0 {
                    active -= 1;
                }
                continue;
            }
            let mut tab = Tab::new(s.next_tab, url);
            s.next_tab += 1;
            tab.title = t["title"].as_str().unwrap_or_default().into();
            tab.icon = t["icon"].as_str().filter(|i| valid_icon(i)).unwrap_or_default().into();
            tab.pinned = pinned;
            tab.group = t["group"].as_u64().map(|g| g as u32);
            tabs.push(tab);
        }
        if !tabs.is_empty() {
            let active_id = tabs.get(active).map(|t| t.id);
            let mut groups: Vec<Group> = (w["groups"].as_array().into_iter().flatten())
                .filter_map(|g| {
                    let color = GROUP_COLORS.iter().find(|c| g["color"] == **c).unwrap_or(&GROUP_COLORS[0]);
                    Some(Group { id: g["id"].as_u64()? as u32, name: group_name(g["name"].as_str().unwrap_or("")), color, collapsed: g["collapsed"] == true })
                })
                .collect();
            tidy(&mut tabs, &mut groups); // also drops groups whose tabs weren't restored
            let active = tabs.iter().position(|t| Some(t.id) == active_id).unwrap_or(0);
            windows.push(Saved { tabs, active, groups, pins_collapsed: w["pinsCollapsed"] == true });
        }
    }
    if !s.settings.restore && !windows.is_empty() {
        // Pinned tabs only: gather them into one window, with a start page to begin on.
        let pins_collapsed = windows.iter().any(|w| w.pins_collapsed);
        let mut tabs: Vec<Tab> = windows.into_iter().flat_map(|w| w.tabs).collect();
        tabs.push(Tab::new(s.next_tab, &page("newtab")));
        s.next_tab += 1;
        let active = tabs.len() - 1;
        windows = vec![Saved { tabs, active, pins_collapsed, ..Saved::default() }];
    }
    windows
}
