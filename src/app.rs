//! The app: every window, the event loop's messages, and what pages and the toolbar send.

use crate::*;

pub(crate) enum Msg {
    /// From a window's toolbar or overlay (Nook's own pages, trusted).
    Ui(WindowId, String),
    Title(u32, String),
    /// A picture of a tab for its preview (platform::snapshot), as a data: URL.
    Thumb(u32, String),
    /// A tab has been on screen for a moment (Win::picture_soon): take its picture if it still is.
    Picture(u32),
    /// The page of a tab just switched to has drawn (Win::select).
    Drawn(u32),
    /// A tab's page came in (true: the site answered), or finished loading or failed to (false).
    Load(u32, bool),
    /// A tab set off for a page (true), before the site answers, or is done with it (platform::watch_loading).
    #[cfg(not(target_os = "macos"))]
    Loading(u32, bool),
    /// A tab's back and forward list changed, or its address within the page (platform::watch_history).
    #[cfg(not(target_os = "macos"))]
    History(u32),
    /// A tab's page went into full screen, or left it (platform::watch_fullscreen).
    #[cfg(not(target_os = "macos"))]
    Full(u32, bool),
    /// F11 in a tab's page (platform::watch_f11).
    #[cfg(not(target_os = "macos"))]
    F11(u32),
    /// A tab's page got the keyboard (platform::watch_focus).
    #[cfg(not(target_os = "macos"))]
    Front(u32),
    /// A window's toolbar did.
    #[cfg(target_os = "windows")]
    BarFront(WindowId),
    /// What the engine's processes use (heavy.rs).
    #[cfg(target_os = "windows")]
    Processes(Vec<heavy::Process>),
    /// Shields blocked more requests on a tab's page (Windows), for its button's count.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    Blocked(u32),
    /// From a page's injected scripts. Any page can post anything here, so it's checked.
    Page(u32, String),
    /// A tab was about to open a click-logging redirect: open where it leads instead (store::skip_redirect).
    Redirect(u32, String),
    /// A page opened a link in a new tab (target=_blank or window.open without a size).
    Popup(u32, String),
    /// Something to open from an app's window, which has no tabs (apps.rs).
    Elsewhere(String),
    /// A site to install as an app, in this window: { id, name, url, icon }, for toolbar.js to draw its icon.
    AppFound(WindowId, Value),
    /// A window's closing animation has played: close it now.
    Exit(WindowId),
    /// Once a minute: memory saver puts tabs unused for a while to sleep (Win::sleep_idle_tabs).
    Tick,
    /// render_soon()'s moment has come, for this window.
    Draw(WindowId),
    /// save_soon()'s has.
    Save,
    /// Runs a script in the open tabs of one of Nook's pages.
    Tell(&'static str, String),
    DownloadStarted(String, PathBuf),
    DownloadDone(String, Option<PathBuf>, bool),
    /// What a tab went to was a download, which has started or was cancelled.
    Fetched(u32),
    /// How far the download of a file is: bytes here, and all of them (0: unknown).
    #[cfg_attr(target_os = "macos", allow(dead_code))] // wry doesn't tell there
    DownloadProgress(PathBuf, u64, u64),
    /// The process showing a tab's page crashed.
    Crashed(u32),
    /// The one showing a window's toolbar and menus did.
    BarCrashed(WindowId),
    /// The whole web engine did, and every page with it (Windows).
    #[cfg(target_os = "windows")]
    EngineGone,
    AdblockReady,
    /// Something an AI wants done (`nook mcp` only).
    Agent(mcp::Job),
    /// What import::read found in another browser (its name), or why not.
    Imported(&'static str, Result<import::Imported, String>),
    /// The search engine's suggestions for what was typed in a window's address field (suggest.rs).
    Hints(WindowId, String, Vec<String>),
    /// Pages for it from the older history (store::suggest_older).
    Older(WindowId, String, Vec<Value>),
    /// An update finished downloading, or failed (update::install).
    UpdateDone,
    /// Exporting or importing everything got further (profile.rs).
    #[cfg(target_os = "windows")]
    Profile(profile::Event),
    /// A screenshot, an image to copy or a recording got further in this window (capture.rs).
    #[cfg(target_os = "windows")]
    Capture(WindowId, capture::Event),
    /// The installer's window (setup.rs), which has its own loop.
    #[cfg(target_os = "windows")]
    Setup(setup::Ask),
    /// The saved passwords, read from the system keystore (passwords::load), or why they couldn't be.
    Vault(Result<Value, String>),
    /// The service's answer (or why there's none) for a tab's page: the tab, its run, the ask's number (translate.rs).
    Translated(u32, u32, u32, Result<Vec<translate::Placed>, String>),
    /// Languages being downloaded for translating on this computer got further, or finished (packs.rs).
    Packs,
    /// "Hide my IP" got on, or has an address now (tor.rs). / Tor is downloaded: restart with it.
    Tor,
    TorReady,
    /// About a browser extension (extensions.rs).
    Extension(extensions::Event),
    /// Another `nook` was started: open its links here (or a new window if it had none).
    Links(Vec<String>),
    /// A tab started (true) or stopped playing sound (site.rs), and went quiet a moment ago (its Tab::sounds then).
    #[cfg(not(target_os = "macos"))]
    Sound(u32, bool),
    Quiet(u32, u32),
    /// Windows: what the engine lets a tab's site do, for its card (site.rs).
    #[cfg(target_os = "windows")]
    Site(u32, std::collections::BTreeMap<String, bool>),
    /// The text on the clipboard, for the address bar's right-click menu (what toolbar.js sent for it).
    Clipboard(WindowId, Value, String),
    /// A picture of the page for the glass of the menu over it: the window, the menu's number, a data: URL.
    Frost(WindowId, String, String),
    /// A page's alert(), confirm()... (dialogs.rs).
    #[cfg(not(target_os = "macos"))]
    Dialog(dialogs::Dialog),
    /// Linux: a page asks for the camera, microphone, location... (tab, request, what).
    #[cfg(target_os = "linux")]
    Permission(u32, u32, &'static str),
}

pub(crate) struct App {
    pub(crate) wins: Vec<Win>,
    pub(crate) s: Shared,
    /// The last session written, to skip rewriting an unchanged file.
    pub(crate) saved: String,
    /// A save_soon() is on its way, and the page titles for the history: (tab, address, title, whether it can wait
    /// for the next Tick).
    pub(crate) saving: bool,
    pub(crate) titles: Vec<(u32, String, String, bool)>,
    /// A sign-in a page sent, until the page moves on and Nook offers to save it (offer_login).
    pub(crate) pw_sent: Option<Sent>,
    /// The username from a two-step sign-in's first page: (tab, site, username).
    pub(crate) pw_user: Option<(u32, String, String)>,
    /// The site the "Save password?" card is showing for.
    pub(crate) pw_offer: Option<String>,
    /// The sites open in normal tabs, with the hosts seen on each, for "Forget me when I close this site".
    pub(crate) open_sites: Vec<(String, Vec<String>)>,
    /// The bookmarks before the last change made on nook://bookmarks, for its Undo; None once anything else changes them.
    pub(crate) bookmarks_before: Option<Vec<Value>>,
    /// The profile picked to import (profile.rs).
    #[cfg(target_os = "windows")]
    pub(crate) profile: Option<PathBuf>,
    /// The tab that follows the pointer, dragged out of its window (tear.rs).
    pub(crate) tearing: Option<tear::Tearing>,
    #[cfg(target_os = "windows")]
    pub(crate) started: Instant,
}

pub(crate) struct Sent {
    tab: u32,
    origin: String,
    username: String,
    password: String,
    at: Instant,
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
        let mut win = Win::new(target, &mut self.s, private, None)?;
        if saved.tabs.is_empty() {
            win.open(&mut self.s, &page("newtab"))?;
        } else {
            (win.tabs, win.groups, win.pins_collapsed) = (saved.tabs, saved.groups, saved.pins_collapsed);
            (win.space, win.pairs) = (saved.space, saved.pairs);
            win.select(&mut self.s, saved.active.min(win.tabs.len() - 1))?;
        }
        win.finish(&mut self.s)?;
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
        self.tell_pages("downloads", &format!("window.__nookDownloads?.({list})"))?;
        self.render_all()
    }

    pub(crate) fn run(&mut self, w: usize, cmd: &str, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        if self.app_command(w, cmd, arg, target)? || self.tear_command(w, cmd, arg, target)? || self.site_command(w, cmd, arg)? || self.bookmark_command(w, cmd, arg)? || self.translate_command(w, cmd, arg)? || self.space_command(w, cmd, arg)? || self.heavy_command(w, cmd, arg)? || self.extension_command(w, cmd, arg)? {
            return Ok(());
        }
        #[cfg(target_os = "windows")]
        if self.capture_command(w, cmd, arg)? {
            return Ok(());
        }
        match cmd {
            // The address bar's list (menus.rs's suggest, actions.rs).
            "suggest" => self.list_others(w),
            "goto-tab" => return arg.parse().map_or(Ok(()), |id| self.go_to_tab(w, id)),
            "act" => return self.act(w, arg, target),
            // Enter on what you typed yourself.
            "typed" => {
                return match self.wins[w].action(&self.s, arg) {
                    Some(inner) => self.act(w, &inner, target),
                    None => self.run(w, "go", arg, target),
                };
            }
            // The address bar's right-click menu says what's on the clipboard, which comes in a moment.
            "url-menu" => {
                let (id, proxy, menu) = (self.wins[w].id(), self.s.proxy.clone(), serde_json::from_str(arg).unwrap_or_default());
                clipboard(move |text| drop(proxy.send_event(Msg::Clipboard(id, menu, text))));
                return Ok(());
            }
            // The sidebar's edge, let go: every window's is this wide.
            "side-done" => {
                let side = self.wins[w].side;
                self.s.settings.sidebar_width = side;
                self.s.save_settings();
                for (i, win) in self.wins.iter_mut().enumerate().filter(|(_, win)| win.app.is_none()) {
                    win.side = side;
                    win.render(&self.s)?;
                    win.layout()?;
                    if i == w {
                        win.picture(&self.s); // the glass is made for the width it had
                    }
                }
                return Ok(());
            }
            // The toolbar's right-click menu, at `x,y`. Its items change a setting (`key=value`) and leave it open.
            "toolbar-menu" => {
                let at = arg.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
                return self.wins[w].toolbar_menu(&self.s, at);
            }
            "toolbar-set" => {
                self.internal_message(w, 0, "set", arg)?; // as nook://settings sends it (the tab isn't used)
                return self.wins[w].toolbar_menu(&self.s, None);
            }
            // Ctrl+D has no position: the bookmark button's click sends one, its left end, for the card to hang from.
            "bookmark" if arg.is_empty() => return self.wins[w].bar.evaluate_script("$('star').click()"),
            // The bookmark button: bookmarks the tab, then shows the card to rename, file or remove it (just the card when
            // it's bookmarked already).
            "bookmark" => {
                let win = &self.wins[w];
                let Some(tab) = win.tabs.get(win.active).filter(|t| store::origin(&t.url()).is_some()) else { return Ok(()) };
                let (url, icon) = (tab.url(), tab.icon.clone());
                let added = !self.s.bookmarks.iter().any(|b| b["url"] == url.as_str());
                if added {
                    bookmarks::toggle(&mut self.s.bookmarks, &url, &tab.title, store::now_secs());
                    bookmarks::set_icon(&mut self.s.bookmarks, &url, &icon, false);
                    self.bookmarks_changed(None)?;
                }
                return self.wins[w].bookmark_card(&self.s, added, arg.parse().unwrap_or(0));
            }
            // For every tab on the site, and the next time you're there.
            "zoom" => {
                let win = &self.wins[w];
                let Some(tab) = win.tabs.get(win.active) else { return Ok(()) };
                let (private, url, was, normal) = (win.private, tab.url(), tab.zoom, self.s.settings.zoom());
                let at = ZOOM_STEPS.iter().position(|z| *z >= was - 0.001).unwrap_or(5);
                let zoom = match arg {
                    "in" => ZOOM_STEPS[(at + 1).min(ZOOM_STEPS.len() - 1)],
                    "out" => ZOOM_STEPS[at.saturating_sub(1)],
                    _ => normal,
                };
                let Some(site) = store::zoom_site(&url) else { return Ok(()) };
                if private {
                    self.s.private_zooms.insert(site, zoom); // the usual one too: the normal windows' may differ
                } else {
                    if zoom == normal { self.s.settings.zooms.remove(&site) } else { self.s.settings.zooms.insert(site, zoom) };
                    self.s.save_settings();
                }
                return self.wins.iter_mut().try_for_each(|w| w.rezoom(&self.s));
            }
            // The Shields button (arg: its right edge) and its panel.
            "shields" => return self.wins[w].shields_card(&self.s, arg.parse().unwrap_or(0)),
            "shields-toggle" => {
                let win = &mut self.wins[w];
                let Some(url) = win.tabs.get(win.active).map(Tab::url) else { return Ok(()) };
                if self.s.settings.toggle_shields(&url).is_some() {
                    self.s.save_settings();
                    adblock::configure(&self.s.settings);
                    self.wins[w].reopen(&mut self.s)?; // the page again, with its site's new Shields
                    self.apply_shields();
                    return self.wins[w].shields_card(&self.s, 0);
                }
                return Ok(());
            }
            // The "Hide my IP" button (arg: its right edge).
            "hide-ip" => {
                let told = self.s.proxy.clone();
                tor::ask_ip(move || drop(told.send_event(Msg::Tor)));
                return self.wins[w].hide_ip_card(arg.parse().unwrap_or(0));
            }
            // From a tab's menu: the other of the two (Settings › Appearance › Tab layout).
            "tab-layout" => {
                let other = store::TAB_LAYOUTS.iter().find(|l| **l != self.s.settings.tab_layout).unwrap_or(&store::TAB_LAYOUTS[0]);
                self.s.settings.tab_layout = other.to_string();
                self.s.save_settings();
                return self.wins.iter_mut().try_for_each(|w| w.set_tab_layout(&self.s));
            }
            "shields-settings" | "settings-at" => {
                self.wins[w].hide_overlay()?;
                let url = format!("{}#{}", page("settings"), if arg.is_empty() { "shields" } else { arg });
                return self.wins[w].open(&mut self.s, &url);
            }
            // From the card, on each change: {url, title, folder}.
            "bookmark-set" => {
                let Ok(edit) = serde_json::from_str::<Value>(arg) else { return Ok(()) };
                let Some(b) = self.s.bookmarks.iter_mut().find(|b| b["url"] == edit["url"]) else { return Ok(()) };
                let clean = |v: &Value| v.as_str().unwrap_or("").trim().chars().take(500).collect::<String>();
                let (title, folder) = (clean(&edit["title"]), clean(&edit["folder"]));
                b["title"] = if title.is_empty() { b["title"].clone() } else { title.into() };
                b["folder"] = folder.into();
                return self.bookmarks_changed(None);
            }
            // The "Save password?" card. The site is the one Nook offered it for, not anything the card sends.
            "pw-save" => {
                let (Some(origin), Ok(v)) = (self.pw_offer.take(), serde_json::from_str::<Value>(arg)) else { return Ok(()) };
                let (user, pass) = (v["username"].as_str().unwrap_or(""), v["password"].as_str().unwrap_or(""));
                if !pass.is_empty() {
                    self.s.vault.remember(&origin, user.trim(), pass, store::now_secs());
                    self.passwords_changed()?;
                }
                return self.wins[w].close_menu();
            }
            "pw-never" => {
                if let Some(origin) = self.pw_offer.take().filter(|o| !self.s.vault.never.contains(o)) {
                    self.s.vault.never.push(origin);
                    self.passwords_changed()?;
                }
                return self.wins[w].close_menu();
            }
            // A login picked under a page's field: filled only if the tab is still on its site.
            "pw-fill" => {
                let win = &mut self.wins[w];
                win.hide_overlay()?;
                let origin = win.tabs.get(win.active).and_then(|t| store::origin(&t.url()));
                let login = arg.parse::<usize>().ok().and_then(|i| self.s.vault.logins.get(i)).filter(|l| origin.is_some_and(|o| l["origin"] == o.as_str()));
                if let (Some(login), Some(view)) = (login, win.active_view()) {
                    view.evaluate_script(&passwords::fill_script(login))?;
                    view.focus()?;
                }
                return Ok(());
            }
            "bookmark-remove" => {
                self.s.bookmarks.retain(|b| b["url"] != arg);
                self.wins[w].close_menu()?;
                return self.bookmarks_changed(None);
            }
            _ => {}
        }
        match self.wins[w].command(&mut self.s, cmd, arg)? {
            Action::None => {}
            Action::CloseWindow => self.close_window(w),
            Action::NewWindow { private } => self.new_window(target, private, Saved::default())?,
            Action::Restore(saved) => self.new_window(target, false, saved)?,
        }
        Ok(())
    }

    pub(crate) fn close_window(&mut self, w: usize) {
        self.save(true);
        self.cancel_tear().unwrap_or_else(|e| eprintln!("nook: {e}"));
        let win = &self.wins[w];
        if win.normal() && win.tabs.iter().any(|t| internal(&t.url()) != Some("newtab")) {
            self.s.remember(Closed::Window(win.saved()));
        }
        if !self.wins[w].start_close(&self.s) {
            self.wins.remove(w);
        }
    }

    /// save() in a second, however much happens until then: a page can change its title many times a second.
    pub(crate) fn save_soon(&mut self) {
        if !std::mem::replace(&mut self.saving, true) {
            let proxy = self.s.proxy.clone();
            crate::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                let _ = proxy.send_event(Msg::Save);
            });
        }
    }

    /// `all`: the titles that can wait too.
    pub(crate) fn save(&mut self, all: bool) {
        self.saving = false;
        let (now, later) = std::mem::take(&mut self.titles).into_iter().partition(|t| all || !t.3);
        self.titles = later;
        for (_, url, title, _) in now {
            record_history(&url, &title, self.s.settings.history_days);
        }
        self.save_session();
    }

    /// Starts Nook again, with everything going through Tor (tor.rs) or not any more. Its tabs come back (restore).
    fn hide_ip(&mut self, on: bool) {
        let s = &mut self.s.settings;
        let was = std::mem::replace(&mut s.proxy, if on { "nook".into() } else { s.proxy_before.clone() });
        if on && was != "nook" {
            s.proxy_before = was.clone();
        }
        self.s.save_settings();
        self.save(true);
        if update::relaunch() {
            self.wins.clear(); // the event loop exits once no window is left
        } else {
            self.s.settings.proxy = was;
            self.s.save_settings();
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
            Some(dir) if self.s.settings.block_ads && adblock::should_fetch(&dir, &adblock::lists(&self.s.settings.filters)) => {
                self.wins[w].bar.evaluate_script(&format!("fetchLists({})", json!(adblock::lists(&self.s.settings.filters))))
            }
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

    /// Saves bookmarks.json, redraws the bookmark buttons and updates any open nook://bookmarks tabs. `before`: the
    /// bookmarks its Undo brings back.
    fn bookmarks_changed(&mut self, before: Option<Vec<Value>>) -> wry::Result<()> {
        bookmarks::tidy(&mut self.s.bookmarks);
        self.bookmarks_before = before;
        self.save_bookmarks()?;
        // The first bookmark brings the bar, and deleting the last takes it away.
        let empty = bookmarks::bar_empty(&self.s.bookmarks);
        for win in self.wins.iter_mut().filter(|win| win.bar_empty != empty) {
            win.set_bar(&self.s)?;
        }
        self.render_all()
    }

    fn save_bookmarks(&self) -> wry::Result<()> {
        if let Some(path) = store::file("bookmarks.json") {
            store::write(&path, &Value::Array(self.s.bookmarks.clone()));
        }
        self.wins.iter().try_for_each(|w| w.show_bookmarks(&self.s))?;
        self.tell_pages("bookmarks", &format!("window.__nookBookmarks?.({}, {})", Value::Array(self.s.bookmarks.clone()), self.bookmarks_before.is_some()))
    }

    /// Runs `script` in every open tab showing Nook's page `name`.
    /// Not in a website whose tab is only on its way there.
    pub(crate) fn tell_pages(&self, name: &str, script: &str) -> wry::Result<()> {
        let script = &format!("if (location.protocol === 'nook:') {{ {script} }}");
        for view in self.wins.iter().flat_map(|w| &w.tabs).filter(|t| internal(&t.url()) == Some(name)).filter_map(|t| t.view.as_ref()) {
            view.evaluate_script(script)?;
        }
        Ok(())
    }

    /// Shows the update's progress on open Settings pages.
    fn update_changed(&self) -> wry::Result<()> {
        self.tell_pages("settings", &format!("window.__nookUpdate?.({})", update::to_json()))
    }

    pub(crate) fn handle(&mut self, msg: Msg, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        match msg {
            Msg::Exit(id) => {
                if let Some(w) = self.win_index(id) {
                    self.wins.remove(w);
                }
            }
            Msg::Draw(id) => {
                if let Some(w) = self.win_index(id) {
                    self.wins[w].draw(&self.s)?;
                }
            }
            Msg::Save => self.save(false),
            Msg::Tick => {
                self.save(true);
                for w in &mut self.wins {
                    w.sleep_idle_tabs(&self.s)?;
                }
                self.measure();
                if let Some(w) = self.wins.iter().position(|w| !w.private) {
                    self.fetch_lists(w)?;
                    self.check_update(w, false)?;
                }
                self.extensions_tick();
            }
            Msg::Extension(event) => self.extension_event(event)?,
            #[cfg(target_os = "windows")]
            Msg::Processes(now) => self.measured(&now)?,
            Msg::UpdateDone => self.update_changed()?,
            #[cfg(target_os = "windows")]
            Msg::Profile(event) => self.profile_event(event)?,
            #[cfg(target_os = "windows")]
            Msg::Capture(id, event) => self.capture_event(id, event)?,
            #[cfg(target_os = "windows")]
            Msg::Setup(_) => {}
            Msg::Tell(name, script) => self.tell_pages(name, &script)?,
            Msg::Packs => self.packs_changed()?,
            Msg::Tor => {
                for win in &mut self.wins {
                    win.render(&self.s)?;
                    if win.ip_card && win.overlay_mode == Overlay::Menu {
                        win.hide_ip_card(0)?;
                    }
                }
                self.tell_pages("settings", &format!("window.__nookTor?.({})", tor::to_json()))?;
            }
            Msg::TorReady => self.hide_ip(true),
            Msg::Translated(tab, run, id, result) => self.translated(tab, run, id, result)?,
            Msg::Hints(id, query, hints) => {
                if let Some(w) = self.win_index(id) {
                    self.wins[w].hints(&self.s, query, hints)?;
                }
            }
            Msg::Older(id, query, pages) => {
                if let Some(w) = self.win_index(id) {
                    self.wins[w].older_pages(&self.s, query, pages)?;
                }
            }
            Msg::Imported(name, result) => {
                let report = match result {
                    Ok(got) => {
                        let history = got.history.len();
                        if let Some(path) = store::file("history.json") {
                            store::merge_history(&path, got.history, store::now_secs(), self.s.settings.history_days);
                        }
                        if let Some(path) = store::file("sites.json") {
                            store::merge_sites(&path, got.sites);
                        }
                        let bookmarks = bookmarks::add(&mut self.s.bookmarks, got.bookmarks, &format!("Imported from {name}"));
                        self.bookmarks_changed(None)?;
                        json!({ "history": history, "bookmarks": bookmarks })
                    }
                    Err(error) => json!({ "error": error }),
                };
                self.tell_pages("welcome", &format!("window.__nookImported?.({report})"))?;
            }
            Msg::AdblockReady => self.apply_shields(),
            Msg::Agent(_) => {}
            Msg::Blocked(tab) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                self.wins[w].tabs[i].blocked.1.store(false, std::sync::atomic::Ordering::Relaxed);
                if i == self.wins[w].active && self.s.settings.blocked_count {
                    self.wins[w].render_soon(&self.s);
                }
            }
            Msg::DownloadStarted(url, path) => {
                self.s.downloads.retain(|d| d.done.is_some() || d.path != path); // the engine trying the same one again
                self.s.downloads.push(Download { url, path, time: store::now_secs(), ..Default::default() });
                let extra = self.s.downloads.len().saturating_sub(MAX_DOWNLOADS);
                self.s.downloads.drain(..extra);
                self.downloads_changed()?;
                // Like Brave, the downloads bubble opens by itself, in the window being used, unless a menu is up.
                let show = self.s.settings.download_show;
                if let Some(win) = self.wins.iter_mut().find(|w| show && in_use(&w.host.window) && w.overlay_mode != Overlay::Menu) {
                    win.downloads_menu(&self.s, false)?;
                }
            }
            Msg::Fetched(tab) => {
                if let Some((w, i)) = self.find_tab(tab) {
                    self.wins[w].fetched(&mut self.s, i)?;
                }
            }
            Msg::DownloadDone(url, path, ok) => {
                let replace = self.s.settings.download_ask;
                if let Some(d) = downloads::running(&mut self.s.downloads, &url, path.as_deref()) {
                    d.finish(ok, replace);
                }
                self.downloads_changed()?;
            }
            // Only the words and the bar change, so the pointer and the keys stay where they are.
            Msg::DownloadProgress(path, got, size) => {
                let Some(d) = downloads::running(&mut self.s.downloads, "", Some(&path)) else { return Ok(()) };
                d.progress(got, size);
                let list = Download::list(&self.s.downloads);
                for win in self.wins.iter().filter(|w| w.bubble) {
                    win.overlay.evaluate_script(&format!("progress({list})"))?;
                }
                self.tell_pages("downloads", &format!("window.__nookProgress?.({list})"))?;
            }
            Msg::Crashed(tab) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                let url = win.tabs[i].url();
                eprintln!("nook: a page crashed: {url}");
                if i != win.active && win.partner() != Some(i) {
                    unload(&mut win.tabs[i]); // it loads again when you go to it
                    win.render(&self.s)?;
                } else if let (Some(view), true) = (&win.tabs[i].view, internal(&url) != Some("crashed")) {
                    view.load_url(&format!("{}#{url}", page("crashed")))?;
                }
            }
            Msg::BarCrashed(id) => {
                let Some(w) = self.win_index(id) else { return Ok(()) };
                // Its menus' process is often the same one, which says so too; and not over and over if it can't run.
                let win = &mut self.wins[w];
                if !win.quitting && win.rebuilt.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
                    eprintln!("nook: the toolbar crashed");
                    win.rebuilt = Some(Instant::now());
                    win.rebuild(&mut self.s)?;
                    win.old_bar = None;
                }
            }
            // Nothing here works any more: start again, with the tabs in session.json (saved within a moment of each change).
            // Not when it came right after the start: that would go on forever.
            #[cfg(target_os = "windows")]
            Msg::EngineGone => {
                if !self.wins.is_empty() {
                    eprintln!("nook: the web engine crashed");
                    if self.started.elapsed() > Duration::from_secs(30) {
                        update::relaunch();
                    }
                    self.wins.clear(); // the event loop exits once no window is left
                }
            }
            #[cfg(not(target_os = "macos"))]
            Msg::Sound(tab, playing) => self.sound(tab, playing)?,
            Msg::Quiet(tab, sounds) => self.quiet(tab, sounds)?,
            #[cfg(target_os = "windows")]
            Msg::Site(tab, found) => self.site_found(tab, &found)?,
            Msg::Frost(id, menu, picture) => {
                if let Some(w) = self.win_index(id) {
                    let win = &self.wins[w];
                    let ((left, w), h) = (win.page_span(), win.host.size().1);
                    // The page's place, stretched over the thin gap right of and below it, so the glass has no seam there.
                    let (w, h) = (w + GAP, h.saturating_sub(win.top()));
                    win.overlay.evaluate_script(&format!("frost({}, {}, {left}, {}, {w}, {h})", json!(menu), json!(picture), win.top()))?;
                }
            }
            Msg::Clipboard(id, menu, text) => {
                if let Some(w) = self.win_index(id) {
                    self.wins[w].field_menu(&menu, &text)?;
                }
            }
            #[cfg(target_os = "linux")]
            Msg::Permission(tab, request, what) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(permissions::answer(request, false)) };
                let url = self.wins[w].tabs[i].url();
                // Answered before, or set on the site's card.
                let all = self.s.permissions(self.wins[w].private);
                let known: Vec<_> = permissions::kinds(what).iter().map(|k| store::permission(all, &url, k)).collect();
                if known.contains(&Some(false)) || (!known.is_empty() && known.iter().all(|k| *k == Some(true))) {
                    permissions::answer(request, !known.contains(&Some(false)));
                    return Ok(());
                }
                let site = store::host(&url).unwrap_or("This page").to_string();
                self.wins[w].prompts.push((tab, request, format!("{site} wants to use your {what}"), url, what));
                if self.wins[w].prompts.len() == 1 {
                    self.wins[w].show_prompt()?;
                }
            }
            #[cfg(not(target_os = "macos"))]
            Msg::Dialog(dialog) => self.dialog(dialog),
            Msg::Links(links) => {
                let (apps, links): (Vec<_>, Vec<_>) = links.into_iter().partition(|l| l.starts_with(apps::ARG));
                apps.iter().try_for_each(|a| self.open_app(&a[apps::ARG.len()..], target))?;
                if !self.wins.iter().any(Win::normal) && (apps.is_empty() || !links.is_empty()) {
                    self.normal(target)?; // never in a private one
                } else if apps.is_empty() && links.is_empty() {
                    self.new_window(target, false, Saved::default())?;
                }
                self.open_links(links)?;
            }
            Msg::Elsewhere(url) => self.elsewhere(&url, target)?,
            Msg::AppFound(id, app) => {
                let w = self.win_index(id).or_else(|| self.wins.iter().position(|w| !w.private));
                w.map_or(Ok(()), |w| self.wins[w].bar.evaluate_script(&format!("appIcon({app})")))?;
            }
            Msg::Popup(tab, url) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].open_from(&mut self.s, Some(tab), &url)?;
                }
            }
            Msg::Redirect(tab, url) => {
                if let Some(view) = self.find_tab(tab).and_then(|(w, i)| self.wins[w].tabs[i].view.as_ref()) {
                    view.load_url(&url)?;
                }
            }
            Msg::Vault(result) => {
                self.s.vault.loaded(result);
                self.passwords_changed()?;
            }
            Msg::Load(tab, started) => {
                self.offer_login(tab)?; // a page that sent a sign-in moved on
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                if started || cfg!(target_os = "macos") {
                    win.tabs[i].loading = started && win.tabs[i].view.is_some(); // not one put to sleep meanwhile
                    win.tabs[i].going = None;
                }
                if started {
                    win.new_page_dialogs(tab);
                    win.tabs[i].reader = 0;
                    self.s.heavy.forget(tab);
                    win.translate_page(i);
                    // A new page: its own count, and on Linux and macOS the rules for its site (Shields up or down).
                    win.tabs[i].blocked.0.store(0, std::sync::atomic::Ordering::Relaxed);
                    if let Some(view) = &win.tabs[i].view {
                        view.set_background_color(win.backdrop(&win.tabs[i].url()))?;
                        adblock::apply(view, self.s.settings.block_ads && self.s.settings.shields_up(&win.tabs[i].url()));
                    }
                    win.paint_page(&self.s, i)?;
                    if self.s.keys_changed && let Some(view) = &win.tabs[i].view {
                        view.evaluate_script(&keys::change(&self.s.settings))?; // it was made with the ones before
                    }
                    win.apply_site(&self.s, i); // it may have come from another site
                    win.apply_zoom(&self.s, i)?;
                    if i == win.active && win.under().is_some() {
                        win.place_tab(i, win.sidebar_w(), false)?; // Esc closes it from the start
                    }
                    // The bookmarks bar comes or goes with the start page.
                    if i == win.active && win.bar_when == "newtab" {
                        win.place_pages(win.sidebar_w(), false)?;
                    }
                }
                if i == win.active {
                    win.await_drawn(&self.s, i);
                }
                if !started {
                    if i == win.active {
                        win.layout()?;
                        win.picture_soon(&self.s);
                    } else if win.on_screen(i) {
                        win.place_tab(i, win.sidebar_w(), false)?;
                    }
                    let t = &win.tabs[i];
                    if !win.private {
                        record_history(&t.url(), &t.title, self.s.settings.history_days);
                    }
                }
                win.render_soon(&self.s);
            }
            #[cfg(not(target_os = "macos"))]
            Msg::Loading(tab, loading) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let t = &mut self.wins[w].tabs[i];
                t.loading = loading && t.view.is_some();
                match &mut t.going {
                    Some(going) if loading => going.1 = true,
                    Some((_, true)) => t.going = None,
                    _ => {} // the page before it, given up for this one
                }
                self.wins[w].render_soon(&self.s);
            }
            #[cfg(not(target_os = "macos"))]
            Msg::Full(tab, full) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                self.wins[w].tabs[i].full = full;
                self.wins[w].fit_full()?;
            }
            #[cfg(not(target_os = "macos"))]
            Msg::F11(tab) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].command(&mut self.s, "fullscreen", "")?;
                }
            }
            // Of two side by side, the page you clicked in is the one the toolbar is for.
            #[cfg(not(target_os = "macos"))]
            Msg::Front(tab) => {
                #[cfg(target_os = "windows")]
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].bar_keys = false;
                }
                if let Some((w, i)) = self.find_tab(tab).filter(|&(w, i)| self.wins[w].partner() == Some(i) && self.wins[w].under().is_none()) {
                    self.wins[w].select(&mut self.s, i)?;
                }
            }
            #[cfg(target_os = "windows")]
            Msg::BarFront(id) => {
                if let Some(w) = self.win_index(id) {
                    self.wins[w].bar_keys = true;
                }
            }
            #[cfg(not(target_os = "macos"))]
            Msg::History(tab) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                let now = (win.tabs[i].can_go(), win.tabs[i].url());
                // Some pages rewrite their history all the time without going anywhere.
                if win.tabs[i].history != now {
                    win.tabs[i].history = now;
                    win.render_soon(&self.s);
                }
            }
            Msg::Picture(tab) => {
                if let Some((w, _)) = self.find_tab(tab).filter(|&(w, i)| i == self.wins[w].active) {
                    self.wins[w].picture(&self.s);
                }
            }
            Msg::Drawn(tab) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].drawn(tab)?;
                }
            }
            Msg::Thumb(tab, url) => {
                if let Some((w, _)) = self.find_tab(tab) {
                    self.wins[w].thumb(tab, &url)?;
                }
            }
            Msg::Title(tab, title) => {
                let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
                let win = &mut self.wins[w];
                if internal(&win.tabs[i].url()) == Some("crashed") {
                    return Ok(()); // it keeps the name of the page that crashed
                }
                win.tabs[i].title = title;
                if !win.private {
                    let t = &mut win.tabs[i];
                    let url = t.url();
                    t.titled = (url.clone(), if t.titled.0 == url { t.titled.1.saturating_add(1) } else { 1 });
                    self.titles.retain(|t| (t.0, &t.1) != (tab, &url));
                    self.titles.push((tab, url, t.title.clone(), t.titled.1 > 5));
                }
                win.render_soon(&self.s);
            }
            Msg::Page(tab, msg) => self.page_message(tab, &msg, target)?,
            Msg::Ui(id, msg) => {
                let Some(w) = self.win_index(id) else { return Ok(()) };
                let (cmd, arg) = msg.split_once(':').unwrap_or((&msg, ""));
                let win = &mut self.wins[w];
                match cmd {
                    "ready" => {
                        self.s.reduce_motion = arg.starts_with("reduce");
                        win.show_keys(&self.s)?;
                        win.render(&self.s)?;
                        win.show_bookmarks(&self.s)?;
                        win.show_extensions(&self.s)?;
                        win.fit()?;
                        if !win.private {
                            if arg.ends_with(",bar") {
                                win.old_bar = None;
                                self.ext_give_waiting();
                            }
                            self.extensions_start();
                            self.fetch_lists(w)?;
                        }
                    }
                    // The ad blocking lists, downloaded by toolbar.js's fetchLists.
                    "adlists" => {
                        if let Some(dir) = store::file("adblock") {
                            let ready = self.s.proxy.clone();
                            adblock::update(&dir, arg, &adblock::lists(&self.s.settings.filters), Box::new(move || drop(ready.send_event(Msg::AdblockReady))));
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
                        // toolbar.js animates the sidebar and reports its width each frame ("width:N"), then "width:done".
                        win.render(&self.s)?;
                    }
                    "width" => match arg.parse::<u32>() {
                        Ok(px) => {
                            win.place_pages(px.clamp(RAIL_W, win.side), true)?;
                        }
                        Err(_) => win.layout()?,
                    },
                    "peek" => win.peek(arg == "1")?,
                    // The downloads bubble's ✕ and "Clear all": same as the downloads page's (the tab index isn't used).
                    "forget-download" | "cancel-download" | "clear-downloads" => self.internal_message(w, 0, cmd, arg)?,
                    // The peek sidebar's drawer animation, one frame at a time (toolbar.js's drawer()).
                    "shown" => {
                        if let Some((seq, x, y, w, h)) = win.overlay_at {
                            if arg == seq.to_string() {
                                win.overlay_at = None;
                                win.overlay.set_bounds(rect(x, y, w, h))?;
                                #[cfg(target_os = "windows")]
                                if let Some(menu) = win.over_peek { // the peek sidebar was here already
                                    clip(win.overlay.get(), &[(0, 0, win.side, h)], &[menu], win.host.window.scale_factor());
                                }
                                win.overlay.evaluate_script("cameIn()")?;
                            }
                        }
                    }
                    // A menu over the page is opening: a picture of the page, to blur behind it (toolbar.js's frost()).
                    "frost" => {
                        // Two pages side by side: the window as it is has both.
                        if win.waits() || (cfg!(target_os = "windows") && win.partner().is_some()) {
                            return win.frost_still(arg);
                        }
                        if let Some(view) = win.active_view() {
                            let (proxy, menu) = (self.s.proxy.clone(), arg.to_string());
                            snapshot(view, move |picture| drop(proxy.send_event(Msg::Frost(id, menu, picture))));
                        }
                    }
                    // Room for the bookmarks panel and the right-click menu over it (menus.rs's menu_over).
                    "over-size" => {
                        if let (true, Some((width, height))) = (win.over_panel, arg.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))) {
                            win.overlay.set_bounds(rect(win.menu_at.0, win.menu_at.1, width, height))?;
                        }
                    }
                    // Windows: the panels on show (a submenu opened or closed), to clip the overlay to.
                    #[cfg(target_os = "windows")]
                    "region" => {
                        if let (Overlay::Menu, Ok(panels)) = (win.overlay_mode, serde_json::from_str::<Vec<(u32, u32, u32, u32)>>(arg)) {
                            round_corners(win.overlay.get(), &panels, win.host.window.scale_factor());
                        }
                    }
                    "peekw" => {
                        if win.overlay_mode == Overlay::Peek {
                            win.place_peek(arg.parse().unwrap_or(win.side))?;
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
                    "update-info" | "install-update" | "relaunch" | "tor" => {
                        if cmd != "update-info" && cmd != "tor" { // nobody clicked that: a menu that's open stays
                            win.hide_overlay()?;
                        }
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
        let ours = msg.strip_prefix(key());
        let msg = ours.unwrap_or(msg);
        let (cmd, arg) = msg.split_once(':').unwrap_or((msg, ""));
        if cfg!(target_os = "macos") && cmd == "media" {
            self.sound(tab, arg == "1")?; // MEDIA_JS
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
                if bookmarks::set_icon(&mut self.s.bookmarks, &url, icon, changed) {
                    self.save_bookmarks()?;
                }
            }
            self.wins[w].render_soon(&self.s);
        } else if cmd == "ctx" {
            // CONTEXT_JS: a right-click. Like shortcuts, only from the tab you're looking at in the window you're using.
            let win = &mut self.wins[w];
            if let (true, Ok(c)) = (i == win.active && in_use(&win.host.window), serde_json::from_str::<Value>(arg)) {
                win.context_menu(&self.s, &c)?;
            }
        } else if cmd == "link" {
            // SHORTCUTS_JS: Ctrl+click or a middle click on a link.
            if let Some((behind, link)) = keys::link(arg) {
                self.wins[w].open_link(&mut self.s, tab, link, behind)?;
            }
        } else if matches!(cmd, "peek-link" | "peek-close" | "peek-tab" | "peek-split" | "peek-tip") {
            // PEEK_JS, in the page on top or the one under it.
            if self.wins[w].on_screen(i) && in_use(&self.wins[w].host.window) {
                self.wins[w].peek_command(&mut self.s, cmd, arg)?;
            }
        } else if cmd == "ext-store" {
            // STORE_JS. Any page can post this; extension_command looks at the tab's address itself.
            if i == self.wins[w].active && in_use(&self.wins[w].host.window) {
                self.extension_command(w, cmd, "")?;
            }
        } else if cmd == "app-info" {
            if self.wins[w].awaiting_app == Some(tab) {
                self.app_found(w, &url, arg); // js/app.js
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
        } else if cmd == "reader" && is_web(&url) {
            self.wins[w].tabs[i].reader = arg.parse().unwrap_or(0).min(2); // READER_JS
            self.wins[w].render_soon(&self.s);
        } else if cmd.starts_with("tr-") {
            if is_web(&url) && internal(&url).is_none() {
                self.translate_message(w, i, cmd, arg)?;
            }
        } else if cmd.starts_with("pw-") && is_web(&url) {
            self.login_message(w, i, cmd, arg)?;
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
        } else if ours.is_some() && internal(&url).is_some() {
            // Nook's own pages only: any website could post the same text.
            self.internal_message(w, i, cmd, arg)?;
        }
        Ok(())
    }

    /// PASSWORDS_JS. Any page can post these, so the site is always the tab's own address, and a page only ever
    /// gets back a login you picked for that site.
    fn login_message(&mut self, w: usize, i: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let win = &mut self.wins[w];
        let (id, url) = (win.tabs[i].id, win.tabs[i].url());
        let Some(origin) = store::origin(&url) else { return Ok(()) };
        let here = i == win.active && in_use(&win.host.window);
        let saving = here && !win.private && self.s.settings.save_passwords;
        let clip = |s: &str| s.chars().take(1000).collect::<String>();
        match cmd {
            "pw-user" if saving => self.pw_user = Some((id, origin, clip(arg.trim()))),
            "pw-sent" if saving => {
                let Ok(v) = serde_json::from_str::<Value>(arg) else { return Ok(()) };
                let mut username = clip(v["username"].as_str().unwrap_or("").trim());
                if let (true, Some((t, o, u))) = (username.is_empty(), &self.pw_user)
                    && *t == id
                    && *o == origin
                {
                    username = u.clone();
                }
                let password = clip(v["password"].as_str().unwrap_or(""));
                self.pw_sent = Some(Sent { tab: id, origin, username, password, at: Instant::now() });
            }
            "pw-done" if here => self.offer_login(id)?,
            "pw-field" if here => {
                if let Ok(c) = serde_json::from_str::<Value>(arg) {
                    win.login_list(&self.s, &origin, &c)?;
                }
            }
            "pw-blur" if win.logins && win.overlay_mode == Overlay::Suggest => win.hide_overlay()?,
            // Down arrow in the field: into the list, which then works like a menu.
            "pw-keys" if here && win.logins => {
                win.overlay_mode = Overlay::Menu;
                win.overlay.focus()?;
                win.overlay.evaluate_script("isSuggest = false; $('menu').querySelector('.item')?.focus()")?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Shows "Save password?" for the sign-in `tab` sent, if it's new or changed and wasn't sent long ago.
    fn offer_login(&mut self, tab: u32) -> wry::Result<()> {
        let Some(sent) = self.pw_sent.take_if(|s| s.tab == tab) else { return Ok(()) };
        let offer = self.s.vault.offer(&sent.origin, &sent.username, &sent.password).filter(|_| sent.at.elapsed() < Duration::from_secs(60));
        if let (Some(offer), Some((w, _))) = (offer, self.find_tab(tab)) {
            self.wins[w].login_card(&sent.origin, &sent.username, &sent.password, offer == passwords::Offer::Update)?;
            self.pw_offer = Some(sent.origin);
        }
        Ok(())
    }

    /// Saves the passwords and updates any open nook://passwords tabs.
    fn passwords_changed(&self) -> wry::Result<()> {
        self.s.vault.save();
        self.tell_pages("passwords", &format!("window.__nookPasswords?.({})", self.s.vault.to_page()))
    }

    /// Writes a file next to the downloads, and says where (`{path}`) or why not (`{error}`).
    fn export(&self, name: &str, text: &str) -> Value {
        let dir = Download::folder(&self.s.downloads);
        let path = downloads::unique(&dir, name.as_ref());
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)) {
            Ok(()) => json!({ "path": path }),
            Err(e) => json!({ "error": e.to_string() }),
        }
    }

    pub(crate) fn internal_message(&mut self, w: usize, i: usize, cmd: &str, arg: &str) -> wry::Result<()> {
        let download = arg.parse::<usize>().ok().filter(|&d| d < self.s.downloads.len());
        match cmd {
            // nook://bookmarks
            "open" => drop(self.wins[w].command(&mut self.s, cmd, arg)?),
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
            "cancel-download" => {
                if let Some(d) = download.map(|d| &mut self.s.downloads[d]).filter(|d| d.done.is_none()) {
                    d.cancelled = downloads::cancel(&d.path); // Msg::DownloadDone comes next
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
            // nook://welcome and nook://bookmarks
            "import" => {
                let (id, what) = arg.split_once(',').unwrap_or((arg, "hb"));
                if let Some(source) = import::find(id) {
                    let (history, bookmarks, proxy) = (what.contains('h'), what.contains('b'), self.s.proxy.clone());
                    crate::spawn(move || drop(proxy.send_event(Msg::Imported(source.name, import::read(&source, history, bookmarks)))));
                }
            }
            #[cfg(target_os = "windows")]
            "profile" => self.profile_message(arg)?,
            // nook://passwords. Its logins come only on request, to that page (internal pages only reach here).
            "pw-list" => {
                if let Some(view) = &self.wins[w].tabs[i].view {
                    view.evaluate_script(&format!("window.__nookPasswords?.({})", self.s.vault.to_page()))?;
                }
            }
            "pw-edit" => {
                // {origin, username (the one it had), new_username, password}
                let Ok(e) = serde_json::from_str::<Value>(arg) else { return Ok(()) };
                let (new_user, pass) = (e["new_username"].as_str().unwrap_or("").trim(), e["password"].as_str().unwrap_or(""));
                let taken = e["username"] != new_user && self.s.vault.logins.iter().any(|l| l["origin"] == e["origin"] && l["username"] == new_user);
                if let (false, false, Some(l)) = (pass.is_empty(), taken, self.s.vault.logins.iter_mut().find(|l| l["origin"] == e["origin"] && l["username"] == e["username"])) {
                    l["username"] = new_user.into();
                    l["password"] = pass.into();
                    l["time"] = store::now_secs().into();
                }
                self.passwords_changed()?;
            }
            "pw-delete" => {
                let Ok(e) = serde_json::from_str::<Value>(arg) else { return Ok(()) };
                self.s.vault.logins.retain(|l| !(l["origin"] == e["origin"] && l["username"] == e["username"]));
                self.passwords_changed()?;
            }
            "pw-unnever" => {
                self.s.vault.never.retain(|o| o != arg);
                self.passwords_changed()?;
            }
            "pw-import" => {
                let n = self.s.vault.import_csv(arg, store::now_secs());
                self.passwords_changed()?;
                self.tell_pages("passwords", &format!("window.__nookImportedPasswords?.({n})"))?;
            }
            // Next to the downloads, as Chrome's format; the page warns that the file isn't encrypted.
            "pw-export" => {
                let result = self.export("Nook passwords.csv", &self.s.vault.to_csv());
                self.tell_pages("passwords", &format!("window.__nookExported?.({result})"))?;
            }
            // The warning before an http:// site (secure.rs): load it after all, and don't ask again this session.
            "insecure-continue" if arg.starts_with("http://") => {
                secure::allow(arg);
                if let Some(view) = self.wins[w].tabs.get(i).and_then(|t| t.view.as_ref()) {
                    view.load_url(arg)?;
                }
            }
            // Settings › Security › Manage certificates: the system's own certificate manager.
            "certificates" => certificates(),
            // Settings › Downloads › Change: the system's folder picker.
            "download-dir" => {
                if let Some(dir) = folder_dialog(&downloads::place(&self.s.settings)) {
                    self.s.settings.download_dir = dir.to_string_lossy().into_owned();
                    self.s.save_settings();
                    downloads::configure(&self.s.settings);
                    self.tell_pages("settings", &format!("window.__nookDownloadDir?.({})", Value::from(self.s.settings.download_dir.as_str())))?;
                }
            }
            // nook://bookmarks
            "bookmark-edit" => {
                let Ok(change) = serde_json::from_str::<Value>(arg) else { return Ok(()) };
                let before = self.s.bookmarks.clone();
                if bookmarks::edit(&mut self.s.bookmarks, &change, store::now_secs()) {
                    self.bookmarks_changed(Some(before))?;
                }
            }
            "bookmark-export" => {
                let result = self.export("Nook bookmarks.html", &bookmarks::to_html(&self.s.bookmarks));
                self.tell_pages("bookmarks", &format!("window.__nookExported?.({result})"))?;
            }
            "bookmark-undo" => {
                if let Some(before) = self.bookmarks_before.take() {
                    self.s.bookmarks = before;
                    self.bookmarks_changed(None)?;
                }
            }
            // Settings › Get started › Default browser, which asks again when you come back to it.
            "translate-keys" => self.translate_keys(arg)?,
            "packs" | "pack-add" | "pack-remove" | "pack-cancel" => self.packs_message(cmd, arg)?,
            cmd if cmd.starts_with("ext-") => self.extension_message(w, cmd, arg)?,
            "default-browser" | "make-default" => {
                if cmd == "make-default" {
                    default::make();
                }
                self.tell_pages("settings", &format!("window.__nookDefault?.({})", json!(default::status())))?;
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
                    self.save(true);
                    self.wins.clear(); // the event loop exits once no window is left
                }
            }
            // "Hide my IP", from its card or Settings.
            "tor" => match arg {
                "on" => {
                    let (told, ready) = (self.s.proxy.clone(), self.s.proxy.clone());
                    tor::turn_on(move || drop(told.send_event(Msg::Tor)), move || drop(ready.send_event(Msg::TorReady)));
                }
                "off" => self.hide_ip(false),
                "cancel" => tor::cancel(),
                "new" => tor::stop_process(),
                _ => {}
            },
            "open-downloads" => open_path(&Download::folder(&self.s.downloads)),
            // Settings › AI assistants: the folder it may give websites files from; "ai-folder:" with "none" takes it back.
            "ai-folder" => {
                let now = PathBuf::from(&self.s.settings.ai_folder);
                let dir = if arg == "none" { Some(PathBuf::new()) } else { folder_dialog(&if now.is_dir() { now } else { downloads::place(&self.s.settings) }) };
                if let Some(dir) = dir {
                    self.s.settings.ai_folder = dir.to_string_lossy().into_owned();
                    self.s.save_settings();
                    self.tell_pages("settings", &format!("window.__nookAiFolder?.({})", Value::from(self.s.settings.ai_folder.as_str())))?;
                }
            }
            "ai-forget" => {
                let ok = mcp::forget();
                self.tell_pages("settings", &format!("window.__nookForgot?.({ok})"))?;
            }
            "clear-downloads" => {
                self.s.downloads.retain(|d| d.done.is_none()); // running ones stay
                self.downloads_changed()?;
            }
            "go" => {
                let target = self.s.settings.go_url(arg, self.wins[w].private);
                if let Some(view) = &self.wins[w].tabs[i].view {
                    view.load_url(&target)?;
                }
            }
            // The start page as you arranged it (start.rs), and a picture of yours behind it.
            "start" => {
                if let (Some(path), Ok(v)) = (store::file("start.json"), serde_json::from_str(arg)) {
                    store::write(&path, &start::read(&v));
                }
            }
            "start-picture" => {
                let saved = store::file("start.jpg").is_some_and(|path| start::save_picture(&path, arg));
                self.tell_pages("newtab", &format!("window.__nookPicture?.({})", json!(start::picture().filter(|_| saved))))?;
            }
            "forget" => {
                if let Some(path) = store::file("sites.json") {
                    store::forget(&path, arg);
                }
            }
            "forget-history" => {
                let urls: std::collections::HashSet<String> = serde_json::from_str::<Vec<String>>(arg).unwrap_or_default().into_iter().collect();
                self.titles.retain(|t| !urls.contains(&t.1));
                if let Some(path) = store::file("history.json") {
                    store::forget_history(&path, |e| e["url"].as_str().is_some_and(|u| urls.contains(u)));
                }
            }
            // The history page has the newest ones; the rest can be many, so they're read meanwhile.
            "older-history" => {
                let (proxy, days) = (self.s.proxy.clone(), self.s.settings.history_days);
                crate::spawn(move || {
                    let older = store::file("history.json").map(|p| store::older_history(&p, store::now_secs(), days)).unwrap_or_default();
                    drop(proxy.send_event(Msg::Tell("history", format!("window.__nookOlder?.({})", Value::Array(older)))));
                });
            }
            // Settings' "Delete browsing data": `<seconds back, 0 = all time>,<what: h history, d downloads,
            // c cookies and site data, k cache>`.
            "clear-browsing" => {
                let (secs, what) = arg.split_once(',').unwrap_or(("0", arg));
                let secs: u64 = secs.parse().unwrap_or(0);
                let since = if secs == 0 { 0 } else { store::now_secs().saturating_sub(secs) };
                if what.contains('h') {
                    self.titles.clear();
                    if let Some(path) = store::file("history.json") {
                        store::clear_history(&path, since);
                    }
                    // shortcut: the start page's sites keep no times, so only "All time" clears them.
                    if let (0, Some(path)) = (secs, store::file("sites.json")) {
                        let _ = std::fs::remove_file(path);
                    }
                    self.s.closed.clear();
                }
                if what.contains('d') {
                    self.s.downloads.retain(|d| d.done.is_none() || d.time < since); // running ones stay
                    self.downloads_changed()?;
                }
                let (cookies, cache) = (what.contains('c'), what.contains('k'));
                // The profile is shared, so any normal webview clears it (the settings page itself is one). The toolbar's (apart())
                // keeps the sites' icons.
                if cookies || cache {
                    let normal = || self.wins.iter().filter(|w| !w.private);
                    let views = [normal().flat_map(|w| &w.tabs).find_map(|t| t.view.as_ref()), normal().map(|w| &w.bar).next().filter(|_| cfg!(target_os = "windows"))];
                    views.into_iter().flatten().for_each(|view| clear_site_data(view, cookies, cache, secs));
                }
            }
            "set" => {
                let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
                if self.s.settings.set(key, value) {
                    self.s.save_settings();
                    self.s.keys_changed |= key == "keys";
                    for w in &mut self.wins {
                        match key {
                            "theme" => w.set_theme(theme(&self.s.settings.theme))?,
                            "tab_layout" => w.set_tab_layout(&self.s)?,
                            "bookmarks_bar" => w.set_bar(&self.s)?,
                            "page_zoom" => w.rezoom(&self.s)?,
                            "keys" => {
                                w.change_keys(&self.s)?;
                                w.render(&self.s)?;
                            }
                            "accent" | "accent_space" | "home_button" | "tab_search_button" | "hidden_buttons" | "tab_slide" | "translate_offer" => w.render(&self.s)?,
                            "translate_to" | "translate_with" => {
                                w.translate_again(&self.s)?;
                                w.render(&self.s)?;
                            }
                            "tab_pictures" | "sidebar_glass" | "toolbar_glass" => {
                                w.render(&self.s)?;
                                w.picture(&self.s);
                            }
                            _ => {}
                        }
                    }
                    downloads::configure(&self.s.settings);
                    let _aggressive_changed = adblock::configure(&self.s.settings);
                    // Linux and macOS compile Aggressive into their rules.
                    #[cfg(not(target_os = "windows"))]
                    if _aggressive_changed && let Some(dir) = store::file("adblock") {
                        let ready = self.s.proxy.clone();
                        adblock::recompile(&dir, Box::new(move || drop(ready.send_event(Msg::AdblockReady))));
                    }
                    self.apply_shields();
                    #[cfg(target_os = "linux")]
                    for view in self.wins.iter().flat_map(|w| &w.tabs).filter_map(|t| t.view.as_ref()) {
                        cookie_policy(view, &self.s.settings.cookies);
                    }
                    if key == "filters" || key == "trackers" {
                        adblock::fetch_soon();
                        if let Some(w) = self.wins.iter().position(|w| !w.private) {
                            self.fetch_lists(w)?;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Puts the ad blocking rules on every tab (Linux and macOS: off on sites with Shields down).
    fn apply_shields(&self) {
        for tab in self.wins.iter().flat_map(|w| &w.tabs) {
            if let Some(view) = &tab.view {
                adblock::apply(view, self.s.settings.block_ads && self.s.settings.shields_up(&tab.url()));
            }
        }
    }

    /// "Forget me when I close this site": a site no normal tab has open any more loses its cookies and data.
    /// Runs after every event, so it's a few string compares per tab.
    pub(crate) fn forget_closed(&mut self) {
        if !self.wins.iter().any(|w| w.private) {
            self.s.private_permissions.clear();
            self.s.private_zooms.clear();
        }
        if !self.s.settings.forget_sites {
            self.open_sites.clear();
            return;
        }
        let mut open: Vec<(String, Vec<String>)> = Vec::new();
        for url in self.wins.iter().filter(|w| !w.private).flat_map(|w| &w.tabs).map(|t| before_crash(t.url())).filter(|u| is_web(u) && internal(u).is_none()) {
            let Some(host) = store::host(&url).map(str::to_ascii_lowercase) else { continue };
            let site = store::site(&host);
            match open.iter_mut().find(|(s, _)| *s == site) {
                Some((_, hosts)) if !hosts.contains(&host) => hosts.push(host),
                Some(_) => {}
                None => open.push((site, vec![host])),
            }
        }
        // Hosts seen earlier on a site still open are kept, so its data on all of them goes when it closes.
        for (site, hosts) in &mut open {
            if let Some((_, before)) = self.open_sites.iter().find(|(s, _)| s == site) {
                hosts.extend(before.iter().filter(|h| !hosts.contains(h)).cloned().collect::<Vec<_>>());
            }
        }
        let gone: Vec<(String, Vec<String>)> = self.open_sites.drain(..).filter(|(s, _)| !open.iter().any(|(o, _)| o == s)).collect();
        self.open_sites = open;
        // shortcut: with no normal tab left to ask (the last window closing), the data stays.
        let Some(view) = self.wins.iter().filter(|w| !w.private).flat_map(|w| &w.tabs).find_map(|t| t.view.as_ref()) else { return };
        for (site, hosts) in gone {
            forget_site(view, &site, &hosts);
        }
    }

    /// Links handed to Nook by the system (another app, or `nook <url>`): open them in the last-used window.
    pub(crate) fn open_links(&mut self, urls: impl IntoIterator<Item = String>) -> wry::Result<()> {
        let Some(w) = self.wins.iter().rposition(Win::normal) else { return Ok(()) };
        for url in urls.into_iter().filter(|u| u.starts_with("https://") || u.starts_with("http://") || u.starts_with("file://")) {
            if is_web(&url) {
                self.wins[w].command(&mut self.s, "arrive", &url)?;
            } else {
                self.wins[w].open(&mut self.s, &url)?;
            }
            // In front, wherever the link was clicked.
            self.front(w);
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

/// Tabs from session.json: every window's tabs when restoring is on or Nook started itself `again`, otherwise only pinned tabs (one window).
pub(crate) fn restore(s: &mut Shared, again: bool) -> Vec<Saved> {
    let session = store::file("session.json").map(|p| store::read(&p)).unwrap_or(Value::Null);
    let all = s.settings.restore || again;
    let mut windows = Vec::new();
    for w in session["windows"].as_array().into_iter().flatten() {
        let (mut tabs, mut ids) = (Vec::new(), Vec::new());
        let mut active = w["active"].as_u64().unwrap_or(0) as usize;
        for (i, t) in w["tabs"].as_array().into_iter().flatten().enumerate() {
            let pinned = t["pinned"].as_bool().unwrap_or(false);
            let url = t["url"].as_str().unwrap_or_default();
            if url.is_empty() || (!all && !pinned) {
                if i < active && active > 0 {
                    active -= 1;
                }
                continue;
            }
            let mut tab = Tab { zoom: s.zoom(false, url), ..Tab::new(s.next_tab, &moved(url)) };
            s.next_tab += 1;
            tab.title = t["title"].as_str().unwrap_or_default().into();
            tab.icon = t["icon"].as_str().filter(|i| valid_icon(i)).unwrap_or_default().into();
            tab.pinned = pinned;
            tab.muted = t["muted"] == true;
            tab.group = t["group"].as_u64().map(|g| g as u32);
            tab.space = s.settings.space(t["space"].as_u64().unwrap_or(0) as u32);
            ids.push((i, tab.id));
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
            let space = s.settings.space(w["space"].as_u64().unwrap_or(0) as u32);
            tidy(&mut tabs, &mut groups, space); // also drops groups whose tabs weren't restored
            let id = |i: &Value| ids.iter().find(|x| Some(x.0 as u64) == i.as_u64()).map(|x| x.1);
            let pairs = w["pairs"].as_array().into_iter().flatten().filter_map(|p| Some((id(&p[0])?, id(&p[1])?))).filter(|(l, r)| l != r).collect();
            let active = tabs.iter().position(|t| Some(t.id) == active_id).unwrap_or(0);
            windows.push(Saved { tabs, active, groups, pins_collapsed: w["pinsCollapsed"] == true, space, pairs });
        }
    }
    if !all && !windows.is_empty() {
        // Pinned tabs only: gather them into one window, with a start page to begin on.
        let pins_collapsed = windows.iter().any(|w| w.pins_collapsed);
        let mut tabs: Vec<Tab> = windows.into_iter().flat_map(|w| w.tabs).collect();
        let space = s.settings.space(0);
        tabs.push(Tab { zoom: s.settings.zoom(), space, ..Tab::new(s.next_tab, &page("newtab")) });
        s.next_tab += 1;
        let new = s.next_tab - 1;
        tidy(&mut tabs, &mut Vec::new(), space);
        let active = tabs.iter().position(|t| t.id == new).unwrap_or(0);
        windows = vec![Saved { tabs, active, pins_collapsed, space, ..Saved::default() }];
    }
    windows
}
