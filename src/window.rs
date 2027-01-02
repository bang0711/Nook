//! A browser window: its tabs, the sidebar/toolbar webview, page layout and the commands they run.

use crate::*;
use std::sync::atomic::AtomicBool;

pub(crate) const SIDEBAR_W: u32 = 240; // to start with (Settings::sidebar_width); must match --sidebar in toolbar.css and SIDE in toolbar.js
pub(crate) const RAIL_W: u32 = 52; // collapsed sidebar; must match --rail in toolbar.css
pub(crate) const GAP: u32 = 8; // must match --gap in toolbar.css
/// The toolbar: one row with the window buttons at its end, or two with the tabs on top. Must match --top in toolbar.css
/// and TOP in toolbar.js. Pages start at Win::top().
const ROW_H: u32 = 48;
const TWO_ROWS_H: u32 = 72;
pub(crate) const ZOOM_STEPS: &[f64] = &[0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// Settings as Nook started with them: the engine reads its switches (WebRTC policy, secure DNS) only then.
pub(crate) static STARTUP: std::sync::OnceLock<Settings> = std::sync::OnceLock::new();

/// The closing animation plays inside the window, so it looks the same on every OS. Minimize and
/// maximize are left to the OS, which animates the live window (animating the contents first left
/// an empty window growing or shrinking). Keep in sync with the .15s "out" transition in toolbar.css.
pub(crate) const LEAVE_MS: u64 = 160;

pub(crate) struct Tab {
    pub(crate) id: u32,
    /// None while the tab is asleep.
    pub(crate) view: Option<WebView>,
    /// Where the tab was when it went to sleep (the live URL comes from `view` while awake).
    pub(crate) url: String,
    pub(crate) title: String,
    pub(crate) icon: String,
    pub(crate) last_used: Instant,
    /// The page's address and how many titles it has had there: a blinking one shouldn't rewrite the history each time.
    pub(crate) titled: (String, u32),
    /// The page is playing sound: keep it awake.
    pub(crate) playing: bool,
    /// Its speaker shows in the sidebar: while it plays and a moment after (App::sound). `sounds` counts the changes.
    pub(crate) speaker: bool,
    pub(crate) sounds: u32,
    /// Muted from its menu or speaker, wherever it goes.
    pub(crate) muted: bool,
    /// The muted site (store::origin) this tab was unmuted on by hand.
    pub(crate) loud: Option<String>,
    /// Pinned tabs stay at the top of the sidebar and always come back after a restart.
    pub(crate) pinned: bool,
    /// The tab group it's in (a Group's id). Pinned tabs are never in one.
    pub(crate) group: Option<u32>,
    /// The workspace it's in (spaces.rs).
    pub(crate) space: u32,
    /// Its page can be shown in reader mode (1), or is (2): js/reader.js.
    pub(crate) reader: u8,
    /// The tab whose page it was opened from (see beside()).
    pub(crate) opener: Option<u32>,
    /// It floats over its opener (split.rs), until you make it a tab like the others.
    pub(crate) peek: bool,
    pub(crate) loading: bool,
    /// Its page put something, a video say, in full screen (platform::watch_fullscreen).
    pub(crate) full: bool,
    /// The address you entered, shown until its page comes in, and whether the tab has set off for it.
    pub(crate) going: Option<(String, bool)>,
    pub(crate) zoom: f64,
    pub(crate) blocked: Blocked,
    pub(crate) translation: translate::Translation,
    /// can_go() and the address when they last changed (Msg::History).
    #[cfg(not(target_os = "macos"))]
    pub(crate) history: ((bool, bool), String),
}

/// Requests Shields blocked on a tab's page (Windows only: the other engines don't say), and whether Nook was told
/// of new ones it hasn't shown yet (one Msg::Blocked per burst, not one per request).
pub(crate) type Blocked = std::sync::Arc<(std::sync::atomic::AtomicU32, std::sync::atomic::AtomicBool)>;

/// Colours a tab group can have; toolbar.css's .g-<name> classes hold the shades.
pub(crate) const GROUP_COLORS: [&str; 8] = ["purple", "blue", "cyan", "green", "yellow", "orange", "red", "pink"];

/// A named, coloured set of tabs that sit together in the sidebar and can be folded away.
#[derive(Clone)]
pub(crate) struct Group {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) color: &'static str,
    pub(crate) collapsed: bool,
}

impl Group {
    pub(crate) fn json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "color": self.color, "collapsed": self.collapsed })
    }
}

/// A window's tabs and how they're arranged, as restored from session.json (or empty for a new window).
#[derive(Default)]
pub(crate) struct Saved {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) groups: Vec<Group>,
    pub(crate) pins_collapsed: bool,
    pub(crate) space: u32,
    /// Tabs side by side (split.rs), by their ids.
    pub(crate) pairs: Vec<(u32, u32)>,
}

/// Group names come from the sidebar's text field or session.json: trimmed and kept short.
pub(crate) fn group_name(name: &str) -> String {
    name.trim().chars().filter(|c| !c.is_control()).take(40).collect()
}

/// Keeps the sidebar's order: workspace `space`'s tabs, then the others'; in each, pinned tabs first (never in a group), then each group's tabs together where its
/// first tab is, everything else in its current order. Drops groups left without tabs.
pub(crate) fn tidy(tabs: &mut Vec<Tab>, groups: &mut Vec<Group>, space: u32) {
    for t in tabs.iter_mut() {
        if t.pinned || t.group.is_some_and(|g| !groups.iter().any(|x| x.id == g)) {
            t.group = None;
        }
    }
    let first = |g: Option<u32>, i: usize| g.and_then(|g| tabs.iter().position(|t| t.group == Some(g))).unwrap_or(i);
    let mut order: Vec<(bool, u32, bool, usize, usize)> = tabs.iter().enumerate().map(|(i, t)| (t.space != space, t.space, !t.pinned, first(t.group, i), i)).collect();
    order.sort(); // the original index last: ties keep their order
    let mut old: Vec<Option<Tab>> = tabs.drain(..).map(Some).collect();
    tabs.extend(order.into_iter().filter_map(|(.., i)| old[i].take()));
    groups.retain(|g| tabs.iter().any(|t| t.group == Some(g.id)));
}

/// Moves group `id`'s tabs to tab `to`'s place: before that tab (or its whole group) when moving up, after it when
/// moving down. Dropped on a pinned tab, it goes to the top of the unpinned ones. Groups never split or nest.
pub(crate) fn move_group(tabs: &mut Vec<Tab>, id: u32, to: usize) {
    let (Some(first), Some(target)) = (tabs.iter().position(|t| t.group == Some(id)), tabs.get(to)) else { return };
    if target.group == Some(id) {
        return;
    }
    let (down, target_id, target_group, pinned) = (to > first, target.id, target.group, target.pinned);
    let (members, mut rest): (Vec<Tab>, Vec<Tab>) = tabs.drain(..).partition(|t| t.group == Some(id));
    let in_block = |t: &Tab| t.id == target_id || (target_group.is_some() && t.group == target_group);
    let at = if pinned {
        rest.iter().take_while(|t| t.pinned).count()
    } else if down {
        rest.iter().rposition(in_block).map_or(rest.len(), |p| p + 1)
    } else {
        rest.iter().position(in_block).unwrap_or(0)
    };
    rest.splice(at..at, members);
    *tabs = rest;
}

/// Moves the tabs `moving` picks to just before tab `before`, or to the end (tidy() then keeps them in their section).
pub(crate) fn put_before(tabs: &mut Vec<Tab>, moving: impl Fn(&Tab) -> bool, before: Option<u32>) {
    let (moved, rest): (Vec<Tab>, Vec<Tab>) = tabs.drain(..).partition(|t| moving(t));
    *tabs = rest;
    let at = before.and_then(|id| tabs.iter().position(|t| t.id == id)).unwrap_or(tabs.len());
    tabs.splice(at..at, moved);
}

/// The tab to go to when `gone`, which was number `at`, has closed: the next one opened from the same tab, then that tab
/// itself. None: the one beside it (step_off).
fn back_to(tabs: &[Tab], gone: &Tab, at: usize) -> Option<usize> {
    let opener = gone.opener?;
    let next = tabs.iter().skip(at).position(|t| t.opener == Some(opener) && t.space == gone.space).map(|i| at + i);
    next.or_else(|| tabs.iter().position(|t| t.id == opener && t.space == gone.space))
}

/// Where a tab opened from tab `opener` goes: right after it, past the ones it opened there before, so several links
/// opened in a row keep their order. After the pinned tabs when it's one of those.
fn beside(tabs: &[Tab], opener: u32) -> usize {
    let Some(i) = tabs.iter().position(|t| t.id == opener) else { return tabs.len() };
    let from = if tabs[i].pinned { tabs.iter().take_while(|t| t.pinned).count() } else { i + 1 };
    from + tabs[from..].iter().take_while(|t| t.opener == Some(opener)).count()
}

impl Tab {
    pub(crate) fn new(id: u32, url: &str) -> Tab {
        Tab { id, view: None, url: url.into(), title: String::new(), icon: String::new(), last_used: Instant::now(), titled: Default::default(), playing: false, speaker: false, sounds: 0, muted: false, loud: None, pinned: false, group: None, space: 0, reader: 0, opener: None, peek: false, loading: false, full: false, going: None, zoom: 1.0, blocked: Blocked::default(), translation: Default::default(), #[cfg(not(target_os = "macos"))] history: Default::default() }
    }

    /// Whether there's a page to go back and forward to, for the toolbar's buttons.
    /// shortcut: always on macOS, where nothing tells Nook when that changes within a page; WKWebView's canGoBack can be observed (KVO) if someone needs it.
    pub(crate) fn can_go(&self) -> (bool, bool) {
        let can = |ask: fn(&WebView) -> wry::Result<bool>| cfg!(target_os = "macos") || self.view.as_ref().is_some_and(|v| ask(v).unwrap_or(true));
        (can(WebView::can_go_back), can(WebView::can_go_forward))
    }

    pub(crate) fn url(&self) -> String {
        // Show what it's opening instead.
        self.view.as_ref().and_then(|v| v.url().ok()).filter(|u| !u.is_empty() && u != "about:blank").unwrap_or_else(|| self.url.clone())
    }

    /// No page came in yet: a new view reports about:blank until its first one commits.
    fn blank(&self) -> bool {
        self.view.as_ref().and_then(|v| v.url().ok()).is_none_or(|u| u.is_empty() || u == "about:blank")
    }
}

/// Settings › Appearance › Theme for tao: None follows the computer.
pub(crate) fn theme(name: &str) -> Option<Theme> {
    match name {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

/// WebView2 takes light or dark from its profile, not the window: this sets what pages' prefers-color-scheme says.
#[cfg(target_os = "windows")]
fn webview_theme(theme: Option<Theme>) -> wry::Theme {
    match theme {
        Some(Theme::Light) => wry::Theme::Light,
        Some(Theme::Dark) => wry::Theme::Dark,
        _ => wry::Theme::Auto,
    }
}

/// The native window plus, on Linux, the GTK container webviews live in (needed for Wayland).
pub(crate) struct Host {
    pub(crate) window: Window,
    /// Settings › Appearance › Theme; None follows the computer.
    pub(crate) theme: Option<Theme>,
    #[cfg(target_os = "linux")]
    pub(crate) fixed: gtk::Fixed,
}

/// Nook's, for the taskbar.
pub(crate) fn icon() -> Option<Icon> {
    Icon::from_rgba(miniz_oxide::inflate::decompress_to_vec(packed!("icon-64.rgba")).ok()?, 64, 64).ok()
}

impl Host {
    fn new(target: &EventLoopWindowTarget<Msg>, private: bool, theme: Option<Theme>, torn: Option<&tear::Place>) -> Host {
        let mut window = WindowBuilder::new()
            .with_theme(theme)
            .with_title(if private { "Nook Private" } else { "Nook" })
            .with_window_icon(icon())
            .with_inner_size(tao::dpi::LogicalSize::new(1200.0, 800.0))
            .with_min_inner_size(tao::dpi::LogicalSize::new(640.0, 400.0))
            // No OS title bar: toolbar.html draws the window buttons and is what you drag it by (macOS: see below).
            .with_decorations(cfg!(target_os = "macos"));
        if let Some(place) = torn {
            // Shown first, focused once its tab is in it (tear.rs).
            window = window.with_position(place.at).with_focused(false);
            window = place.size.map_or(window.clone(), |size| window.with_inner_size(size));
        }
        // macOS: keep the native red/yellow/green buttons (and full screen), floating over toolbar.html's first row.
        #[cfg(target_os = "macos")]
        let window = {
            use tao::platform::macos::WindowBuilderExtMacOS;
            window.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true)
        };
        let window = window.build(target).expect("failed to create window");
        if let Some(place) = torn {
            window.set_outer_position(place.at); // Windows puts one whose corner is off the screen somewhere else
        }
        Host::of(window, theme)
    }

    /// `window`, ready for webviews.
    pub(crate) fn of(window: Window, theme: Option<Theme>) -> Host {
        #[cfg(target_os = "linux")]
        let fixed = {
            use gtk::prelude::*;
            use tao::platform::unix::WindowExtUnix;
            let fixed = gtk::Fixed::new();
            // A GtkFixed asks for room for all its children, so a page sliding past the edge would grow the window.
            // A scroller without scrollbars (External) stops that request from reaching the window.
            let scroller = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
            scroller.set_policy(gtk::PolicyType::External, gtk::PolicyType::External);
            scroller.add(&fixed);
            window.default_vbox().expect("tao window has a GTK box").pack_start(&scroller, true, true, 0);
            scroller.show_all();
            fixed
        };
        Host {
            window,
            theme,
            #[cfg(target_os = "linux")]
            fixed,
        }
    }

    /// Takes in a page from another of Nook's windows, as it is.
    pub(crate) fn adopt(&self, view: &WebView) -> wry::Result<()> {
        #[cfg(target_os = "windows")]
        {
            use tao::platform::windows::WindowExtWindows;
            use wry::WebViewExtWindows;
            view.reparent(self.window.hwnd())
        }
        #[cfg(not(target_os = "windows"))]
        self.raise(view)
    }

    /// macOS: its red/yellow/green buttons in the middle of the first row, which is lower with the tabs on top.
    #[cfg(target_os = "macos")]
    fn place_buttons(&self, on_top: bool) {
        use tao::platform::macos::WindowExtMacOS;
        self.window.set_traffic_light_inset(LogicalPosition::new(12.0, if on_top { 17.0 } else { f64::from(ROW_H / 2) }));
    }

    pub(crate) fn build(&self, builder: WebViewBuilder) -> wry::Result<WebView> {
        #[cfg(target_os = "linux")]
        {
            use webkit2gtk::{SettingsExt, WebViewExt};
            use wry::{ProxyConfig, ProxyEndpoint, WebViewBuilderExtUnix, WebViewExtUnix};
            // shortcut: localhost goes through it too (Windows leaves that out); WebKit can, but wry gives no way to say so.
            let builder = match STARTUP.get().and_then(Settings::proxy_url).and_then(|p| p.split_once("://")).and_then(|(kind, at)| Some((kind, at.rsplit_once(':')?))) {
                Some((kind, (host, port))) => {
                    let end = ProxyEndpoint { host: host.into(), port: port.into() };
                    builder.with_proxy_config(if kind == "http" { ProxyConfig::Http(end) } else { ProxyConfig::Socks5(end) })
                }
                None => builder,
            };
            let view = builder.build_gtk(&self.fixed)?;
            // WebKit's back/forward cache, off as on Windows (below). WebKitGTK has no GPU memory cap.
            if let Some(settings) = WebViewExt::settings(&view.webview()) {
                settings.set_enable_page_cache(false);
            }
            Ok(view)
        }
        // Windows: the engine switches, only read when the first window starts it (engine()). wry's own defaults (msWebOOUI, msPdfOOUI, msSmartScreenProtection, autoplay) are repeated here.
        // BackForwardCache: a tab no longer keeps the page you left alive for Back; Back reloads it instead.
        // force-gpu-mem-available-mb: each page keeps at most this much already drawn (Chromium's own is 512+).
        // webrtc-ip-handling-policy, secure DNS, SmartScreen (msSmartScreenProtection, off unless Safe Browsing
        // is on) and jitless (no JavaScript optimization): settings as Nook started (STARTUP).
        #[cfg(target_os = "windows")]
        let builder = {
            use wry::WebViewBuilderExtWindows;
            let start = STARTUP.get();
            let smartscreen = if start.is_some_and(|s| s.safe_browsing) { "" } else { ",msSmartScreenProtection" };
            let mut args = format!(
                "--disable-features=msWebOOUI,msPdfOOUI,BackForwardCache{smartscreen} \
                 --autoplay-policy=no-user-gesture-required --force-gpu-mem-available-mb=128"
            );
            if let Some(start) = start {
                if !start.js_optimize {
                    args += " --js-flags=--jitless";
                }
                // Chromium's switch for testing the end of third-party cookies: blocks them all, as Brave does.
                if start.cookies == "third_party" {
                    args += " --test-third-party-cookie-phaseout";
                }
                if let Some(proxy) = start.proxy_url() {
                    args += &format!(" {}", store::proxy_switches(proxy));
                } else if start.webrtc != "default" {
                    args += &format!(" --webrtc-ip-handling-policy={}", start.webrtc);
                }
                if let Some(dns) = store::dns_switches(&start.dns, &start.dns_custom) {
                    args += &format!(" {dns}");
                }
            }
            builder.with_environment(engine(args)?).with_theme(webview_theme(self.theme))
        };
        #[cfg(not(target_os = "linux"))]
        builder.build_as_child(&self.window)
    }

    /// Puts `view` above every other webview. New webviews always land on top, so the overlay is raised after each
    /// one (Windows stacks new ones under it instead: platform::stack_under).
    #[cfg(not(target_os = "windows"))]
    pub(crate) fn raise(&self, view: &WebView) -> wry::Result<()> {
        #[cfg(target_os = "linux")]
        {
            use wry::WebViewExtUnix;
            view.reparent(&self.fixed)
        }
        #[cfg(target_os = "macos")]
        {
            use tao::platform::macos::WindowExtMacOS;
            use wry::WebViewExtMacOS;
            view.reparent(self.window.ns_window() as _)
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        let s = self.window.inner_size().to_logical::<u32>(self.window.scale_factor());
        (s.width, s.height)
    }
}

pub(crate) fn rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w, h).into() }
}

/// Just off the window's left edge. The overlay waits there instead of being hidden: a hidden webview stops
/// painting, then shows a blank or stale frame when shown again (the glitch on a window's first menu).
/// Parked, it keeps painting, and comes in once the next menu is drawn.
pub(crate) fn parked(w: u32, h: u32) -> Rect {
    Rect { position: LogicalPosition::new(-(w as i32) - 100, 0).into(), size: LogicalSize::new(w, h).into() }
}

/// Something only the app (not one window) can do.
pub(crate) enum Action {
    None,
    CloseWindow,
    NewWindow { private: bool },
    /// A closed window comes back.
    Restore(Saved),
}

/// What was closed in one go, for Ctrl+Shift+T and the History menu: it comes back in one go too.
pub(crate) enum Closed {
    /// Tabs of window `win`, each with its place at that moment, in the order they went, and the groups they were in.
    Tabs { win: WindowId, tabs: Vec<(usize, Tab)>, groups: Vec<Group> },
    Window(Saved),
}

impl Closed {
    /// As they were in the list.
    pub(crate) fn tabs(&self) -> Vec<&Tab> {
        match self {
            Closed::Tabs { tabs, .. } => tabs.iter().rev().map(|t| &t.1).collect(),
            Closed::Window(saved) => saved.tabs.iter().collect(),
        }
    }

    /// Its row in a menu, which `row` makes for a tab (title, address, icon).
    pub(crate) fn item(&self, row: impl Fn(&str, &str, &str) -> Value) -> Value {
        let tabs = self.tabs();
        if let (Closed::Tabs { .. }, [t]) = (self, &tabs[..]) {
            return row(&t.title, &t.url, &t.icon);
        }
        let count = format!("{} {}", tabs.len(), if tabs.len() == 1 { "tab" } else { "tabs" });
        let (icon, label) = match self {
            Closed::Window(_) => ("window", format!("Window with {count}")),
            Closed::Tabs { groups, .. } => match &groups[..] {
                [g] if tabs.iter().all(|t| t.group == Some(g.id)) => ("group", format!("{}: {count}", g.name)),
                _ => ("duplicate", count),
            },
        };
        let names: Vec<_> = tabs.iter().map(|t| if t.title.is_empty() { store::host(&t.url).unwrap_or(&t.url) } else { &t.title }).collect();
        json!({ "icon": icon, "label": label, "detail": names.join(", ") })
    }
}

/// State shared by every window.
pub(crate) struct Shared {
    /// Settings › Keyboard shortcuts changed since the start: tabs from before then get the new ones with each page.
    pub(crate) keys_changed: bool,
    pub(crate) proxy: EventLoopProxy<Msg>,
    pub(crate) settings: Settings,
    pub(crate) downloads: Vec<Download>,
    /// bookmarks.json (bookmarks.rs), kept here for the bookmark button and suggestions.
    pub(crate) bookmarks: Vec<Value>,
    /// Saved passwords (passwords.rs), read from the system keystore at startup.
    pub(crate) vault: passwords::Vault,
    /// The computer's language (toolbar.js says it), what pages are translated to unless you pick another.
    pub(crate) locale: String,
    /// The last 20 things closed, for Ctrl+Shift+T. Not kept for private windows.
    pub(crate) closed: Vec<Closed>,
    /// Background tabs that use a lot (heavy.rs).
    pub(crate) heavy: heavy::Heavy,
    pub(crate) extensions: extensions::Extensions,
    /// Private windows' version of Settings::permissions: only in memory, gone when the last one closes.
    pub(crate) private_permissions: store::Permissions,
    /// The same for Settings::zooms.
    pub(crate) private_zooms: std::collections::BTreeMap<String, f64>,
    pub(crate) next_tab: u32,
    /// The system asks for less motion (reported by toolbar.js): no closing fade.
    pub(crate) reduce_motion: bool,
    /// Pages may ask for new windows via shortcut messages: at most one a second.
    pub(crate) last_new_window: Option<Instant>,
    /// One engine context for every normal webview: one network process, and shared cookies and cache.
    /// Declared last so it's dropped after the webviews that use it.
    pub(crate) context: WebContext,
}

impl Shared {
    pub(crate) fn remember(&mut self, closed: Closed) {
        self.closed.push(closed);
        let extra = self.closed.len().saturating_sub(20);
        self.closed.drain(..extra);
    }

    /// A page's zoom: its site's, or the usual one.
    pub(crate) fn zoom(&self, private: bool, url: &str) -> f64 {
        let site = store::zoom_site(url).unwrap_or_default();
        let own = self.private_zooms.get(&site).filter(|_| private).or_else(|| self.settings.zooms.get(&site));
        own.copied().unwrap_or_else(|| self.settings.zoom())
    }

    pub(crate) fn save_settings(&self) {
        if let Some(path) = store::file("settings.json") {
            store::write(&path, &self.settings.to_json());
        }
    }
}

/// The overlay's webview, which isn't there yet while the window's first page is opened (Win::finish). It asks for what it
/// missed itself ("ready").
pub(crate) struct Late(Option<WebView>);

impl Late {
    pub(crate) fn get(&self) -> Option<&WebView> {
        self.0.as_ref()
    }

    pub(crate) fn evaluate_script(&self, js: &str) -> wry::Result<()> {
        self.get().map_or(Ok(()), |v| v.evaluate_script(js))
    }

    pub(crate) fn set_bounds(&self, bounds: Rect) -> wry::Result<()> {
        self.get().map_or(Ok(()), |v| v.set_bounds(bounds))
    }

    pub(crate) fn focus(&self) -> wry::Result<()> {
        self.get().map_or(Ok(()), WebView::focus)
    }
}

/// One browser window: its toolbar, overlay and tabs.
pub(crate) struct Win {
    pub(crate) host: Host,
    pub(crate) bar: WebView,
    /// When its toolbar was built again after a crash.
    pub(crate) rebuilt: Option<Instant>,
    /// See rebuild().
    pub(crate) old_bar: Option<WebView>,
    pub(crate) overlay: Late,
    pub(crate) overlay_mode: Overlay,
    /// A menu drawn while parked, waiting for toolbar.js's "shown:N" to come in: N, then its x, y, w, h.
    pub(crate) overlay_at: Option<(u32, u32, u32, u32, u32)>,
    pub(crate) overlay_seq: u32,
    /// The overlay shows the downloads bubble, which redraws as downloads change.
    pub(crate) bubble: bool,
    /// It shows the "Hide my IP" panel, which redraws as Tor gets on.
    pub(crate) ip_card: bool,
    /// The overlay shows the saved logins under a page's login field (menus.rs's login_list).
    pub(crate) logins: bool,
    /// Where the Shields button's right edge is, so its panel stays put when its switch redraws it.
    pub(crate) shields_right: u32,
    /// Where the address bar's lock is, for the site card under it (site.rs).
    pub(crate) site_x: u32,
    /// The address field's place and text at the last keystroke (x, width, text), for redrawing suggestions.
    pub(crate) typing: (u32, u32, String),
    /// The search engine's suggestions (suggest.rs), and the text they're for.
    pub(crate) hints: (String, Vec<String>),
    /// The other open tabs, for the suggestions (actions.rs).
    pub(crate) others: Vec<Value>,
    /// The same from the older history.
    pub(crate) older: (String, Vec<Value>),
    /// The toolbar had the keyboard last, not a page (take_keys).
    #[cfg(target_os = "windows")]
    pub(crate) bar_keys: bool,
    /// The menu showing was opened over the peek sidebar, which comes back when it closes (close_menu):
    /// its panel in the overlay (x, y, w, h).
    pub(crate) over_peek: Option<(u32, u32, u32, u32)>,
    /// The tab whose source was asked for ("source"): only its reply is accepted.
    pub(crate) awaiting_source: Option<u32>,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) groups: Vec<Group>,
    /// The sidebar's Pinned section is folded away.
    pub(crate) pins_collapsed: bool,
    /// The workspace on show (spaces.rs).
    pub(crate) space: u32,
    /// Tabs side by side, left and right, by their ids, and how much of the room the left one has (split.rs).
    pub(crate) pairs: Vec<(u32, u32)>,
    pub(crate) split_at: f64,
    /// It's this site's own window (apps.rs).
    pub(crate) app: Option<apps::WebApp>,
    /// Asked what it is as an app: this tab's site (js/app.js).
    pub(crate) awaiting_app: Option<u32>,
    /// How far the two on screen are on their way to each other's place: 1 when they're there.
    pub(crate) swap: f64,
    /// The sidebar is folded to a rail of icons (only while it's showing: see rail()).
    pub(crate) collapsed: bool,
    /// How wide the full sidebar is (Settings::sidebar_width).
    pub(crate) side: u32,
    /// Settings › Appearance › Tab layout: the tabs are in the title row and there's no sidebar.
    pub(crate) on_top: bool,
    /// The window is in full screen, with only the page in it (see fit_full()): for the tab on screen, or by F11.
    pub(crate) full: bool,
    f11: bool,
    /// The tab whose page is on screen: not yet the active one while that draws (see select()).
    pub(crate) shown: u32,
    /// The page on screen, if its tab was closed or put to sleep meanwhile.
    pub(crate) leaving: Option<WebView>,
    /// Something is marked as what the open menu is for (menus.rs's hold).
    pub(crate) held: bool,
    /// The page's right-click menu is up: its number there (js/context.js), to tell the page when it closes.
    pub(crate) page_menu: Option<u64>,
    /// Settings › Appearance › Bookmarks bar, and whether there's nothing on it (see has_bar()).
    pub(crate) bar_when: String,
    pub(crate) bar_empty: bool,
    /// Where the open menu is, and its width (menus.rs's resize_menu).
    pub(crate) menu_at: (u32, u32, u32, u32),
    /// An extension's pop-up is open (extensions.rs).
    pub(crate) popup: Option<extensions::Popup>,
    /// A right-click menu is open over the bookmarks panel (menu_over).
    pub(crate) over_panel: bool,
    /// Private windows: no history, no saved session, and site data that's forgotten when they close.
    pub(crate) private: bool,
    pub(crate) quitting: bool,
    /// Permission requests waiting for an answer (Linux; WebView2 and WebKit on macOS show their own): (tab, request,
    /// question, the page asking, what it wants).
    pub(crate) prompts: Vec<(u32, u32, String, String, &'static str)>,
    /// Pages' pop-ups (dialogs.rs), and the one whose card is up.
    pub(crate) dialogs: dialogs::Dialogs,
    pub(crate) dialog: Option<u32>,
    /// The glass's colour at the page's corners (top left, top right, bottom left, bottom right), where it isn't plain.
    pub(crate) corners: Vec<Option<[u8; 3]>>,
    /// What the toolbar was last told, and whether a render_soon() is on its way.
    pub(crate) sent: RefCell<String>,
    /// The accent colour Nook's pages in its tabs have (paint_pages).
    painted: RefCell<String>,
    pub(crate) drawing: Cell<bool>,
    /// A screenshot being taken, or an image copied; the recording going on; and whether your microphone goes with one
    /// (capture.rs).
    #[cfg(target_os = "windows")]
    pub(crate) shot: Option<capture::Capture>,
    #[cfg(target_os = "windows")]
    pub(crate) recording: Option<capture::Recording>,
    #[cfg(target_os = "windows")]
    pub(crate) record_mic: bool,
}

/// Settings › Appearance › Glass sidebar. macOS gives no pictures of pages to make it from (platform::snapshot).
fn glass(s: &Shared) -> bool {
    s.settings.sidebar_glass && !cfg!(target_os = "macos")
}

/// Settings › Appearance › Glass toolbar, made the same way.
fn bar_glass(s: &Shared) -> bool {
    s.settings.toolbar_glass && !cfg!(target_os = "macos")
}

/// There are extensions (extensions.rs), so what isn't a page has a profile of its own. Without any it hasn't: that takes 8 MB.
pub(crate) static APART: AtomicBool = AtomicBool::new(false);

/// Windows: the profile for what isn't a page. Extensions belong to the tabs' profile: they'd see these as tabs too, and
/// could send one, which Nook trusts, to another address. A private window has its own, which they aren't in.
pub(crate) fn apart(builder: WebViewBuilder, private: bool) -> WebViewBuilder {
    #[cfg(target_os = "windows")]
    let builder = match builder.with_incognito(private) {
        builder if APART.load(std::sync::atomic::Ordering::Relaxed) && !private => wry::WebViewBuilderExtWindows::with_profile_name(builder, "ui"),
        builder => builder,
    };
    #[cfg(not(target_os = "windows"))]
    let _ = private;
    builder
}

/// Loads toolbar.html. On Windows a short page writes it: given to WebView2 to load, a text this long costs its main process
/// about 11 MB for as long as Nook runs.
fn toolbar(builder: WebViewBuilder, private: bool) -> WebViewBuilder {
    let builder = apart(builder, private);
    let html = format!("{}<script>\n{}</script>", page!("ui/toolbar.html"), page!("scripts/tips.js"));
    if cfg!(not(target_os = "windows")) {
        return builder.with_html(html);
    }
    builder.with_initialization_script(format!("window.__nookHtml = {};", Value::from(html))).with_html("<!doctype html><script>document.write(__nookHtml); delete window.__nookHtml</script>")
}

impl Win {
    pub(crate) fn new(target: &EventLoopWindowTarget<Msg>, s: &mut Shared, private: bool, torn: Option<&tear::Place>) -> wry::Result<Win> {
        let host = Host::new(target, private, theme(&s.settings.theme), torn);
        let on_top = s.settings.tab_layout == "horizontal";
        #[cfg(target_os = "macos")]
        host.place_buttons(on_top);
        let bar = Win::bar(&host, s, private, torn.is_none())?;
        let space = s.settings.space(0);
        Ok(Win { space, pairs: Vec::new(), split_at: 0.5, app: None, awaiting_app: None, swap: 1.0, host, bar, rebuilt: None, old_bar: None, overlay: Late(None), overlay_mode: Overlay::Hidden, overlay_at: None, overlay_seq: 0, bubble: false, ip_card: false, logins: false, shields_right: 0, site_x: 0, typing: (0, 0, String::new()), hints: (String::new(), Vec::new()), others: Vec::new(), older: Default::default(), #[cfg(target_os = "windows")] bar_keys: torn.is_none(), over_peek: None, awaiting_source: None, tabs: Vec::new(), active: 0, groups: Vec::new(), pins_collapsed: false, collapsed: s.settings.sidebar_collapsed, side: s.settings.sidebar_width, painted: RefCell::default(), on_top, full: false, f11: false, bar_when: s.settings.bookmarks_bar.clone(), bar_empty: bookmarks::bar_empty(&s.bookmarks), menu_at: (0, 0, 0, 0), over_panel: false, popup: None, shown: 0, leaving: None, held: false, page_menu: None, private, quitting: false, prompts: Vec::new(), dialogs: Default::default(), dialog: None, corners: Vec::new(), sent: RefCell::default(), drawing: Cell::new(false),
            #[cfg(target_os = "windows")]
            shot: None,
            #[cfg(target_os = "windows")]
            recording: None,
            #[cfg(target_os = "windows")]
            record_mic: false,
        })
    }

    fn bar(host: &Host, s: &mut Shared, private: bool, focused: bool) -> wry::Result<WebView> {
        let id = host.window.id();
        let (w, h) = host.size();
        let flags = format!("window.__nookPrivate = {private};");
        let ui = s.proxy.clone();
        // WebKitGTK registers a scheme once, for every webview: packs::serve looks at which one asks.
        #[cfg(not(target_os = "windows"))]
        let packs = cfg!(target_os = "macos") || !s.context.is_custom_protocol_registered(packs::SCHEME);
        let builder = WebViewBuilder::new_with_web_context(&mut s.context).with_id(packs::BAR);
        #[cfg(not(target_os = "windows"))]
        let builder = if packs { builder.with_custom_protocol(packs::SCHEME.into(), |view, req| packs::serve(view, &req.uri().to_string())) } else { builder };
        #[cfg(target_os = "macos")]
        let builder = crash_handler(builder, &s.proxy, move || Msg::BarCrashed(id));
        let bar = host.build(
            toolbar(downloads(builder, &s.proxy, None), private)
                .with_bounds(rect(0, 0, w, h))
                .with_focused(focused)
                .with_initialization_script(&flags)
                .with_initialization_script(keys::script(&s.settings))
                .with_ipc_handler(move |req| drop(ui.send_event(Msg::Ui(id, req.into_body())))),
        )?;
        #[cfg(not(target_os = "macos"))]
        {
            let key = s.proxy.clone();
            watch_f11(&bar, move || drop(key.send_event(Msg::Ui(id, "fullscreen".into()))));
        }
        #[cfg(not(target_os = "macos"))]
        watch_crash(&bar, &s.proxy, move || Msg::BarCrashed(id));
        #[cfg(target_os = "windows")]
        {
            let keys = s.proxy.clone();
            watch_focus(&bar, move || drop(keys.send_event(Msg::BarFront(id))));
        }
        #[cfg(target_os = "linux")]
        if packs {
            downloads::watch_end(&bar, &s.proxy); // the first webview of the shared engine context
        }
        #[cfg(target_os = "windows")]
        serve(&bar, windows::core::w!("http://nookpacks.get/*"), |uri| Some(packs::serve(packs::BAR, uri))); // packs::SCHEME, as translate.rs asks for it
        Ok(bar)
    }

    /// Its toolbar and overlay again, for APART. The old toolbar stays over the new one until that's ready (see there).
    pub(crate) fn rebuild(&mut self, s: &mut Shared) -> wry::Result<()> {
        self.hide_overlay()?;
        let bar = Win::bar(&self.host, s, self.private, false)?;
        stack_under(&bar, &self.bar);
        self.old_bar = Some(std::mem::replace(&mut self.bar, bar));
        self.sent.replace(String::new());
        self.finish(s)
    }

    /// Builds the overlay, over the window's first page, which is on its way by now: it shows that much sooner.
    pub(crate) fn finish(&mut self, s: &mut Shared) -> wry::Result<()> {
        let (ui, id, h) = (s.proxy.clone(), self.id(), self.host.size().1);
        let builder = WebViewBuilder::new_with_web_context(&mut s.context);
        #[cfg(target_os = "macos")]
        let builder = crash_handler(builder, &s.proxy, move || Msg::BarCrashed(id));
        let overlay = self.host.build(
            toolbar(downloads(builder, &s.proxy, None), self.private)
                .with_bounds(parked(self.side, h.saturating_sub(ROW_H)))
                .with_focused(false)
                // See-through, so menus can have round corners and fade in over the page. WebView2 can't show
                // another webview through itself, so on Windows round_corners clips the window instead.
                .with_transparent(cfg!(not(target_os = "windows")))
                .with_initialization_script(format!("window.__nookPrivate = {};", self.private))
                .with_initialization_script("window.__nookFlyout = true;")
                .with_initialization_script(keys::script(&s.settings))
                .with_ipc_handler(move |req| drop(ui.send_event(Msg::Ui(id, req.into_body())))),
        )?;
        #[cfg(not(target_os = "macos"))]
        {
            let key = s.proxy.clone();
            watch_f11(&overlay, move || drop(key.send_event(Msg::Ui(id, "fullscreen".into()))));
        }
        #[cfg(not(target_os = "macos"))]
        watch_crash(&overlay, &s.proxy, move || Msg::BarCrashed(id));
        self.overlay = Late(Some(overlay));
        Ok(())
    }

    pub(crate) fn id(&self) -> WindowId {
        self.host.window.id()
    }

    pub(crate) fn sidebar_w(&self) -> u32 {
        if self.full { 0 } else if self.on_top { GAP } else if self.collapsed { RAIL_W } else { self.side }
    }

    /// Whether the sidebar shows as a rail of icons, which opens the peek sidebar.
    pub(crate) fn rail(&self) -> bool {
        self.collapsed && !self.on_top
    }

    /// How tall the toolbar is, without the bookmarks bar.
    pub(crate) fn rows(&self) -> u32 {
        if self.on_top { TWO_ROWS_H } else { ROW_H }
    }

    /// Moves the tabs to where the setting says: the sidebar, or the title row.
    pub(crate) fn set_tab_layout(&mut self, s: &Shared) -> wry::Result<()> {
        self.on_top = s.settings.tab_layout == "horizontal" && self.app.is_none();
        #[cfg(target_os = "macos")]
        self.host.place_buttons(self.on_top);
        self.hide_overlay()?;
        self.layout()?;
        self.render(s)
    }

    /// Where pages go when the sidebar is `left` px wide.
    pub(crate) fn page_rect(&self, left: u32) -> Rect {
        let (w, h) = self.host.size();
        if self.full {
            return rect(0, 0, w, h);
        }
        rect(left, self.top(), w.saturating_sub(left + GAP), h.saturating_sub(self.top() + GAP))
    }

    pub(crate) fn content_rect(&self) -> Rect {
        self.page_rect(self.sidebar_w())
    }

    pub(crate) fn set_page_bounds(&self, view: &WebView, bounds: Rect) -> wry::Result<()> {
        view.set_bounds(bounds)?;
        #[cfg(target_os = "windows")]
        if self.full {
            clip(view, &[], &[], self.host.window.scale_factor()); // no round corners
        } else {
            round_page(view, &bounds, self.host.window.scale_factor());
        }
        Ok(())
    }

    /// The page on screen has something in full screen: there's nothing but that.
    pub(crate) fn solo(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|t| t.full)
    }

    /// In or out of full screen, as the page on screen wants, or F11.
    pub(crate) fn fit_full(&mut self) -> wry::Result<()> {
        let full = self.f11 || self.solo();
        if self.full == full {
            return if full && self.partner().is_some() { self.layout() } else { Ok(()) }; // solo() may have changed
        }
        self.full = full;
        self.hide_overlay()?;
        self.host.window.set_fullscreen(full.then_some(tao::window::Fullscreen::Borderless(None)));
        self.layout()
    }

    /// F11: only the pages, on the whole screen, and back. Also ends a page's own full screen.
    fn toggle_full(&mut self) -> wry::Result<()> {
        // macOS has a full screen of its own, which keeps the toolbar.
        if cfg!(target_os = "macos") {
            let window = &self.host.window;
            window.set_fullscreen(window.fullscreen().is_none().then_some(tao::window::Fullscreen::Borderless(None)));
            return Ok(());
        }
        if self.full {
            return self.leave_f11();
        }
        self.f11 = true;
        self.fit_full()?;
        self.active_view().map_or(Ok(()), |v| {
            v.focus()?;
            v.evaluate_script("window.__nookFull?.('Press F11 to leave full screen')")
        })
    }

    fn leave_f11(&mut self) -> wry::Result<()> {
        self.leave_full()?;
        if std::mem::take(&mut self.f11) {
            self.fit_full()?;
            self.active_view().map_or(Ok(()), |v| v.evaluate_script("window.__nookFull?.()"))?;
        }
        Ok(())
    }

    /// Asks the page on screen to leave full screen; the window follows once it has.
    pub(crate) fn leave_full(&self) -> wry::Result<()> {
        match self.active_view() {
            Some(view) if self.solo() => view.evaluate_script("document.exitFullscreen?.()"),
            _ => Ok(()),
        }
    }

    /// What shows behind a page that says nothing about it, and until it has drawn: Nook's own pages start on their
    /// colour (--base in newtab.css), as white flashed on every new tab. Websites count on white.
    pub(crate) fn backdrop(&self, url: &str) -> wry::RGBA {
        match (internal(url).is_some(), self.host.window.theme() == Theme::Dark) {
            (false, _) => (255, 255, 255, 255),
            (true, true) => (0x21, 0x1b, 0x25, 255),
            (true, false) => (0xf3, 0xeb, 0xf0, 255),
        }
    }

    pub(crate) fn active_view(&self) -> Option<&WebView> {
        self.tabs.get(self.active).and_then(|t| t.view.as_ref())
    }

    /// Fades the active page into the browser background (1.0) or back (0.0), via its corner layer.
    pub(crate) fn veil(&self, opacity: f64, ms: u64) -> wry::Result<()> {
        match self.active_view() {
            Some(view) => view.evaluate_script(&format!("window.__nookVeil?.({opacity}, {ms})")),
            None => Ok(()),
        }
    }

    /// Starts the closing animation. Returns false when there's nothing to animate and the window should close now.
    pub(crate) fn start_close(&mut self, s: &Shared) -> bool {
        if self.quitting || s.reduce_motion {
            return false;
        }
        self.quitting = true;
        let result = self.hide_overlay().and_then(|_| self.bar.evaluate_script("leave()")).and_then(|_| self.veil(1.0, LEAVE_MS));
        if let Err(e) = result {
            eprintln!("nook: {e}");
            return false;
        }
        let (proxy, id) = (s.proxy.clone(), self.id());
        crate::spawn(move || {
            std::thread::sleep(Duration::from_millis(LEAVE_MS));
            let _ = proxy.send_event(Msg::Exit(id));
        });
        true
    }

    /// Adds a tab after the pinned ones (or at the end) and shows it.
    pub(crate) fn open(&mut self, s: &mut Shared, url: &str) -> wry::Result<()> {
        self.open_from(s, None, url)
    }

    /// The same for a link and the like in tab `opener`: next to that tab, and in its group.
    pub(crate) fn open_from(&mut self, s: &mut Shared, opener: Option<u32>, url: &str) -> wry::Result<()> {
        self.open_as(s, opener, url, false)
    }

    /// The same, or with `peek` over that tab.
    pub(crate) fn open_as(&mut self, s: &mut Shared, opener: Option<u32>, url: &str, peek: bool) -> wry::Result<()> {
        // An app's window has its one page: the rest goes to one with tabs.
        if self.app.is_some() && !self.tabs.is_empty() {
            let _ = s.proxy.send_event(Msg::Elsewhere(url.to_string()));
            return Ok(());
        }
        let id = self.add(s, opener, url, peek)?;
        self.select(s, self.tabs.iter().position(|t| t.id == id).unwrap_or(0))
    }

    /// A link in tab `opener`, in a new tab: `behind` loads it while you stay where you are.
    pub(crate) fn open_link(&mut self, s: &mut Shared, opener: u32, url: &str, behind: bool) -> wry::Result<()> {
        if !behind || self.app.is_some() {
            return self.open_from(s, Some(opener), url);
        }
        self.add(s, Some(opener), url, false)?;
        self.render(s)
    }

    /// Makes a tab, hidden, and gives its id.
    fn add(&mut self, s: &mut Shared, opener: Option<u32>, url: &str, peek: bool) -> wry::Result<u32> {
        let (group, space) = self.tabs.iter().find(|t| Some(t.id) == opener).map_or((None, self.space), |t| (t.group, t.space));
        let mut tab = Tab { zoom: s.zoom(self.private, url), opener, peek, group, space, ..Tab::new(s.next_tab, url) };
        let id = tab.id;
        s.next_tab += 1;
        tab.view = Some(self.build_view(s, id, url, tab.zoom, tab.blocked.clone())?);
        self.reorder(|tabs, _| tabs.insert(opener.map_or(tabs.len(), |o| beside(tabs, o)), tab));
        Ok(id)
    }

    pub(crate) fn build_view(&mut self, s: &mut Shared, id: u32, url: &str, zoom: f64, blocked: Blocked) -> wry::Result<WebView> {
        let (p1, p2, p3, p4) = (s.proxy.clone(), s.proxy.clone(), s.proxy.clone(), s.proxy.clone());
        let bounds = self.content_rect();
        let private = self.private;
        pages::ACCENT.lock().unwrap_or_else(|e| e.into_inner()).replace_range(.., self.accent(s));
        // WebKitGTK registers a scheme once per engine context (private views each get a fresh one); WebKit on macOS
        // needs it on every webview. Windows: platform::serve_pages instead.
        let register = cfg!(target_os = "macos") || cfg!(target_os = "linux") && (private || !s.context.is_custom_protocol_registered("nook"));
        // Linux private tabs: no shared context, so wry gives each one a fresh throwaway (ephemeral) one.
        let mut builder = if cfg!(target_os = "linux") && private { WebViewBuilder::new() } else { WebViewBuilder::new_with_web_context(&mut s.context) };
        builder = downloads(builder.with_incognito(private), &s.proxy, Some(id));
        if register {
            builder = builder.with_custom_protocol("nook".into(), |_, req| nook_page(&req.uri().to_string()));
        }
        if internal(url).is_some() {
            builder = builder.with_background_color(self.backdrop(url)); // Msg::Load changes it with the page
        }
        // Windows hides ad slots with a stylesheet each page gets (WebKit does it in its content rules).
        #[cfg(target_os = "windows")]
        if let Some(js) = adblock::hide_script() {
            builder = builder.with_initialization_script(js);
        }
        #[cfg(target_os = "windows")]
        {
            builder = builder.with_initialization_script(STORE_JS);
        }
        // shortcut: set when the tab opens, so switching these reaches open tabs only once they reopen.
        // Shields' page protections, in every frame (shields.rs).
        if s.settings.block_scripts {
            builder = builder.with_initialization_script_for_main_only(shields::scripts_js(&s.settings.shields_down), false);
        }
        if s.settings.fingerprinting {
            builder = builder.with_initialization_script_for_main_only(shields::fingerprint_js(&s.settings.shields_down), false);
        }
        if s.settings.block_ads {
            builder = builder.with_initialization_script_for_main_only(shields::youtube_js(&s.settings.shields_down), false);
        }
        if s.settings.amp {
            builder = builder.with_initialization_script(AMP_JS);
        }
        if s.settings.one_language {
            builder = builder.with_initialization_script_for_main_only(ONE_LANGUAGE_JS, false);
        }
        #[cfg(target_os = "macos")]
        {
            builder = crash_handler(builder, &s.proxy, move || Msg::Crashed(id));
            builder = builder.with_initialization_script(MEDIA_JS).with_permission_handler(move |kind| site::capture::answer(id, kind));
        }
        let dnt = cfg!(target_os = "windows") && s.settings.dnt;
        if dnt {
            builder = builder.with_initialization_script_for_main_only(DNT_JS, false);
        }
        if s.settings.gpc {
            builder = builder.with_initialization_script_for_main_only(GPC_JS, false);
        }
        let clean = s.settings.clean_links;
        // WebKit asks about frames' addresses too, and doesn't say which are, so there a page is cleaned as it opens: its
        // scripts don't see the trackers, but after a click in the same tab its server did.
        let cleaned = store::clean_link(url).filter(|_| clean && cfg!(not(target_os = "windows")));
        let url = cleaned.as_deref().unwrap_or(url);
        #[cfg(not(target_os = "windows"))]
        if clean {
            builder = builder.with_initialization_script(format!("(() => {{ const T = {}; {CLEAN_JS} }})()", json!(store::TRACKERS)));
        }
        let (debounce, amp, p5) = (s.settings.debounce, s.settings.amp, s.proxy.clone());
        let secure = s.settings.secure_connections.clone();
        let doh = store::doh_template(&s.settings.dns, &s.settings.dns_custom).map(String::from);
        #[cfg(not(target_os = "windows"))]
        {
            builder = builder.with_url(url);
        }
        let view = self.host.build(
            builder
                .with_bounds(bounds)
                // Hidden until select() shows it: a new webview lands on top, and a visible one would cover the
                // peek sidebar under the pointer while it's built, which then slid shut as if the pointer had left.
                .with_visible(false)
                .with_devtools(true)
                .with_back_forward_navigation_gestures(true) // two fingers on a touchpad, or one on a touch screen
                .with_initialization_script(&format!("window.__nookPrivate = {private};"))
                .with_initialization_script(keys::script(&s.settings))
                .with_initialization_script(ICON_JS)
                .with_initialization_script(CORNERS_JS)
                .with_initialization_script(FIND_JS)
                .with_initialization_script(CONTEXT_JS)
                .with_initialization_script(PASSWORDS_JS)
                .with_initialization_script(TRANSLATE_JS)
                .with_initialization_script(READER_JS)
                .with_initialization_script(PEEK_JS)
                .with_ipc_handler(move |req| drop(p4.send_event(Msg::Page(id, req.into_body()))))
                // "Auto-redirect tracking URLs" and Google's AMP viewer: go straight to where the link leads.
                // Then "Always use secure connections" (secure.rs).
                .with_navigation_handler(move |url| {
                    if let Some(target) = store::skip_redirect(&url, debounce, amp) {
                        return p5.send_event(Msg::Redirect(id, target)).is_err();
                    }
                    secure::check(&url, &secure, doh.as_deref(), id, &p5)
                })
                .with_on_page_load_handler(move |e, _| drop(p1.send_event(Msg::Load(id, matches!(e, PageLoadEvent::Started)))))
                .with_document_title_changed_handler(move |t| drop(p2.send_event(Msg::Title(id, t))))
                // Sign-in popups (window.open with a size) open as real popups, so they can talk back to the
                // page that opened them. Links that ask for a new window get a new tab instead.
                .with_new_window_req_handler(move |url, features| {
                    #[cfg(target_os = "windows")]
                    if adblock::blocks_popup(&features.opener.webview, &url) {
                        return NewWindowResponse::Deny;
                    }
                    if features.size.is_some() {
                        return NewWindowResponse::Allow;
                    }
                    let _ = p3.send_event(Msg::Popup(id, url));
                    NewWindowResponse::Deny
                }),
        )?;
        #[cfg(target_os = "windows")]
        {
            let p6 = s.proxy.clone();
            let blocked = blocked.clone();
            adblock::install(&view, move || {
                blocked.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if !blocked.1.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    let _ = p6.send_event(Msg::Blocked(id));
                }
            });
            status_bubble(&view);
            shields::install(&view, &s.settings);
            if clean {
                // Only links to another site: in its own, a site may need its trackers.
                // Where the tab is, and what it was last cleaned to: a site that sends you back to the address with trackers gets its way.
                // Addresses that loaded with theirs keep them, or Back would open a new page instead and get stuck there.
                let (here, last, kept) = (RefCell::new(String::new()), RefCell::new((String::new(), std::time::Instant::now())), RefCell::new(Vec::new()));
                let p12 = s.proxy.clone();
                before_page(&view, move |url, form| {
                    if !form && !kept.borrow().contains(&url) && let Some(target) = store::clean_link(&url) {
                        if !store::same_site(&here.borrow(), &url) {
                            let (was, when) = last.replace((target.clone(), std::time::Instant::now()));
                            if was != target || when.elapsed() > Duration::from_secs(5) {
                                return p12.send_event(Msg::Redirect(id, target)).is_err();
                            }
                        }
                        kept.borrow_mut().push(url.clone());
                    }
                    here.replace(url);
                    true
                });
            }
        }
        // Only now, so the filters above see the page's first request.
        #[cfg(target_os = "windows")]
        {
            serve_pages(&view);
            downloads::watch_end(&view, &s.proxy);
            dialogs::watch(&view, id, s.proxy.clone());
            let p9 = s.proxy.clone();
            watch_loading(&view, move |loading| drop(p9.send_event(Msg::Loading(id, loading))));
            show_failed(&view);
            view.load_url(url)?;
        }
        #[cfg(not(target_os = "macos"))]
        watch_crash(&view, &s.proxy, move || Msg::Crashed(id));
        #[cfg(target_os = "linux")]
        gtk::prelude::WidgetExt::set_widget_name(&wry::WebViewExtUnix::webview(&view), &id.to_string()); // downloads::watch_end
        #[cfg(target_os = "linux")]
        if private {
            downloads::watch_end(&view, &s.proxy); // a context of its own
        }
        drop(blocked); // Windows' filter has its own handle
        #[cfg(not(target_os = "macos"))]
        {
            let p7 = s.proxy.clone();
            site::watch_sound(&view, move |playing| drop(p7.send_event(Msg::Sound(id, playing))));
            let p8 = s.proxy.clone();
            watch_history(&view, move || drop(p8.send_event(Msg::History(id))));
            let p9 = s.proxy.clone();
            watch_fullscreen(&view, move |full| drop(p9.send_event(Msg::Full(id, full))));
            let p10 = s.proxy.clone();
            watch_focus(&view, move || drop(p10.send_event(Msg::Front(id))));
            let p11 = s.proxy.clone();
            watch_f11(&view, move || drop(p11.send_event(Msg::F11(id))));
        }
        adblock::apply(&view, s.settings.block_ads && s.settings.shields_up(url));
        #[cfg(target_os = "linux")]
        {
            let p9 = s.proxy.clone();
            watch_loading(&view, move |loading| drop(p9.send_event(Msg::Loading(id, loading))));
            show_failed(&view);
            permissions::watch(&view, id, s.proxy.clone());
            dialogs::watch(&view, id, s.proxy.clone());
            cookie_policy(&view, &s.settings.cookies);
        }
        if zoom != 1.0 {
            view.zoom(zoom)?;
        }
        // Under the overlay. Windows slides the page in beneath it without moving the overlay (re-attaching the
        // overlay to raise it could make it lose the pointer too); elsewhere the overlay is raised again.
        #[cfg(target_os = "windows")]
        self.overlay.get().into_iter().for_each(|o| stack_under(&view, o));
        #[cfg(not(target_os = "windows"))]
        self.overlay.get().map_or(Ok(()), |o| self.host.raise(o))?;
        Ok(view)
    }

    pub(crate) fn select(&mut self, s: &mut Shared, mut i: usize) -> wry::Result<()> {
        if self.tabs[i].space != self.space {
            // In another workspace: that one comes to the front.
            let id = self.tabs[i].id;
            self.space = self.tabs[i].space;
            self.reorder(|_, _| {});
            i = self.tabs.iter().position(|t| t.id == id).unwrap_or(0);
        }
        if self.partner() == Some(i) && self.under().is_none() && self.tabs[i].view.is_some() {
            return self.cross(s, i); // it's on screen already
        }
        let now = Instant::now();
        // How the tab looks as you leave it, unless it hasn't had time to draw.
        if self.active != i && self.tabs.get(self.active).is_some_and(|t| t.last_used.elapsed() > Duration::from_millis(500)) {
            self.picture(s);
        }
        if self.active != i {
            self.leave_full()?;
        }
        let stays = self.partner() == Some(i);
        if let Some(previous) = self.tabs.get_mut(self.active) {
            previous.last_used = now;
            // Nook's own pages reload instantly, so a background one sleeps at once: each awake tab is a browser
            // process (~15 MB on Windows). Not downloads: a download it retried may still be running.
            if self.active != i && !stays && matches!(internal(&previous.url()), Some("newtab" | "settings" | "history")) {
                let page = unload(previous);
                if self.shown == previous.id {
                    self.leaving = page;
                }
            }
        }
        self.active = i;
        self.fit_full()?;
        for i in [Some(i), self.partner()].into_iter().flatten() {
            // Waking a sleeping tab: load its page again.
            if self.tabs[i].view.is_none() {
                let (id, url, zoom, blocked) = (self.tabs[i].id, self.tabs[i].url.clone(), self.tabs[i].zoom, self.tabs[i].blocked.clone());
                self.tabs[i].view = Some(self.build_view(s, id, &url, zoom, blocked)?);
            }
            self.tabs[i].last_used = now;
            self.apply_site(s, i);
        }
        // In place, and round, before it shows.
        self.swap = 1.0;
        self.place_pages(self.sidebar_w(), false)?;
        // A page that was hidden takes a moment to draw again, and shows blank until then: the one on screen stays over
        // it meanwhile. So does one still to load, if it's Nook's own (those take no time; a site could take seconds).
        // Windows only: when_drawn can't tell elsewhere.
        let id = self.tabs[i].id;
        let unloaded = self.tabs[i].blank();
        let soon = cfg!(target_os = "windows") && (!unloaded || internal(&self.tabs[i].url()).is_some());
        let over = self.leaving.as_ref().or_else(|| self.tabs.iter().find(|t| t.id == self.shown && t.id != id)?.view.as_ref());
        match (&self.tabs[i].view, over) {
            (Some(view), Some(over)) if soon => {
                stack_under(view, over);
                view.set_visible(true)?;
                let beside = self.partner().map(|p| self.tabs[p].id);
                for tab in self.tabs.iter().filter(|t| t.id != id && t.id != self.shown && Some(t.id) != beside) {
                    tab.view.as_ref().map_or(Ok(()), |v| v.set_visible(false))?;
                }
                if !unloaded {
                    self.await_drawn(s, i); // else once it starts to load (Msg::Load)
                }
                // A page too busy to answer: show it as it is.
                let late = s.proxy.clone();
                crate::spawn(move || {
                    std::thread::sleep(Duration::from_millis(400));
                    let _ = late.send_event(Msg::Drawn(id));
                });
            }
            _ => self.drawn(id)?,
        }
        self.picture_soon(s);
        self.render(s)
    }

    /// Sends Msg::Drawn once the page of tab `i` has something to show, if it isn't on screen yet.
    pub(crate) fn await_drawn(&self, s: &Shared, i: usize) {
        if let (Some(view), id) = (&self.tabs[i].view, self.tabs[i].id) && id != self.shown {
            let proxy = s.proxy.clone();
            when_drawn(view, move || drop(proxy.send_event(Msg::Drawn(id))));
        }
    }

    /// The page of tab `id` is ready to be seen: if it's still the one selected, the others go.
    pub(crate) fn drawn(&mut self, id: u32) -> wry::Result<()> {
        if self.tabs.get(self.active).is_none_or(|t| t.id != id) {
            return Ok(());
        }
        self.shown = id;
        for (i, tab) in self.tabs.iter().enumerate() {
            if let Some(view) = &tab.view {
                let on = i == self.active || (self.on_screen(i) && !self.solo());
                view.set_visible(on)?;
                set_background(view, !on);
            }
        }
        self.leaving = None;
        if let (Some(over), Some(under)) = (self.active_view(), self.under().and_then(|u| self.tabs[u].view.as_ref())) {
            stack_under(under, over);
            #[cfg(not(target_os = "windows"))]
            [Some(over), self.overlay.get()].into_iter().flatten().try_for_each(|v| self.host.raise(v))?;
        }
        Ok(())
    }

    /// For tab hover cards, and for the sidebar's and toolbar's glass.
    fn takes_pictures(&self, s: &Shared) -> bool {
        s.settings.tab_pictures || bar_glass(s) || (glass(s) && !self.on_top)
    }

    /// Takes a picture of the tab on screen for its preview (only a tab that's showing has one to take).
    pub(crate) fn picture(&self, s: &Shared) {
        if let (Some(view), true, false) = (self.active_view(), self.takes_pictures(s), self.tabs[self.active].loading) {
            let (proxy, id) = (s.proxy.clone(), self.tabs[self.active].id);
            snapshot(view, move |url| drop(proxy.send_event(Msg::Thumb(id, url))));
        }
    }

    /// The same in half a second, once the page has drawn. This is the one to count on: a picture asked for on leaving
    /// a tab is fresher, but often comes too late, the tab being hidden right after.
    pub(crate) fn picture_soon(&self, s: &Shared) {
        let (Some(tab), true) = (self.tabs.get(self.active), self.takes_pictures(s)) else { return };
        let (proxy, id) = (s.proxy.clone(), tab.id);
        crate::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            let _ = proxy.send_event(Msg::Picture(id));
        });
    }

    /// Memory saver, like Chrome's: closes the page of a background tab unused for the chosen time, and reloads it
    /// when you switch back (scroll position and unsaved form text are lost). Until then tabs keep running (the
    /// engine already slows hidden pages), so chats and mail still notify. Pinned tabs, tabs playing sound and the
    /// sites you keep active stay awake. (Freezing tabs after a minute left Messenger stuck on its return.)
    pub(crate) fn sleep_idle_tabs(&mut self, s: &Shared) -> wry::Result<()> {
        if !s.settings.memory_saver {
            return Ok(());
        }
        let after = Duration::from_secs(u64::from(s.settings.sleep_minutes) * 60);
        let mut changed = false;
        let on_screen = [self.active, self.partner().unwrap_or(self.active)];
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if on_screen.contains(&i) || tab.playing || tab.pinned || tab.view.is_none() {
                continue;
            }
            if tab.last_used.elapsed() >= after && !s.settings.keeps_active(&tab.url()) {
                unload(tab);
                changed = true;
            }
        }
        if changed { self.render(s) } else { Ok(()) }
    }

    /// Settings › Appearance › Theme, live: the window (and on Linux and macOS, through it, every page), and on
    /// Windows each webview's profile.
    pub(crate) fn set_theme(&mut self, theme: Option<Theme>) -> wry::Result<()> {
        self.host.theme = theme;
        self.host.window.set_theme(theme);
        #[cfg(target_os = "windows")]
        {
            use wry::WebViewExtWindows;
            for view in [Some(&self.bar), self.overlay.get()].into_iter().flatten().chain(self.tabs.iter().filter_map(|t| t.view.as_ref())) {
                view.set_theme(webview_theme(theme))?;
            }
        }
        Ok(())
    }

    /// The colour of highlights and buttons: a GROUP_COLORS. Private windows keep their purple, which tells them apart.
    pub(crate) fn accent<'a>(&self, s: &'a Shared) -> &'a str {
        let space = s.settings.spaces.iter().find(|x| s.settings.accent_space && x.id == self.space);
        if self.private { GROUP_COLORS[0] } else { space.map_or(&s.settings.accent, |x| x.color) }
    }

    /// Nook's own pages in the tabs take on the accent colour, when it changed.
    fn paint_pages(&self, accent: &str) -> wry::Result<()> {
        if *self.painted.borrow() == accent {
            return Ok(());
        }
        self.painted.replace(accent.to_string());
        self.tabs.iter().filter(|t| internal(&t.url()).is_some()).filter_map(|t| t.view.as_ref()).try_for_each(|v| v.evaluate_script(&paint(accent)))
    }

    /// The same for tab `i`, whose page has just come in.
    pub(crate) fn paint_page(&self, s: &Shared, i: usize) -> wry::Result<()> {
        match &self.tabs[i].view {
            Some(view) if internal(&self.tabs[i].url()).is_some() => view.evaluate_script(&paint(self.accent(s))),
            _ => Ok(()),
        }
    }

    /// The shortcuts' names for the toolbar's tips.
    pub(crate) fn show_keys(&self, s: &Shared) -> wry::Result<()> {
        let script = format!("keyNames({})", s.settings.key_labels());
        self.overlay.evaluate_script(&script)?;
        self.bar.evaluate_script(&script)
    }

    /// The shortcuts changed: every webview takes them on.
    pub(crate) fn change_keys(&self, s: &Shared) -> wry::Result<()> {
        let script = keys::change(&s.settings);
        for view in [Some(&self.bar), self.overlay.get()].into_iter().flatten().chain(self.tabs.iter().filter_map(|t| t.view.as_ref())) {
            view.evaluate_script(&script)?;
        }
        self.show_keys(s)
    }

    /// Gives tab `i` its page's zoom.
    pub(crate) fn apply_zoom(&mut self, s: &Shared, i: usize) -> wry::Result<()> {
        let tab = &mut self.tabs[i];
        let zoom = s.zoom(self.private, &tab.url());
        if zoom == tab.zoom {
            return Ok(());
        }
        tab.zoom = zoom;
        tab.view.as_ref().map_or(Ok(()), |v| v.zoom(zoom))
    }

    /// The usual zoom changed, or a site's.
    pub(crate) fn rezoom(&mut self, s: &Shared) -> wry::Result<()> {
        (0..self.tabs.len()).try_for_each(|i| self.apply_zoom(s, i))?;
        self.render(s)
    }

    /// The window itself has the keyboard: you came back to it (Alt+Tab), or what had it is gone. Windows leaves it there, so
    /// on to the open menu, the field you were typing in, or the page.
    #[cfg(target_os = "windows")]
    pub(crate) fn take_keys(&self) -> wry::Result<()> {
        if clicking() {
            return Ok(());
        }
        if self.overlay_mode == Overlay::Menu {
            return self.overlay.focus();
        }
        if self.bar_keys {
            self.bar.focus()?;
            return self.bar.evaluate_script("back()"); // sends "page" if you weren't typing there
        }
        self.to_page()
    }

    pub(crate) fn to_page(&self) -> wry::Result<()> {
        self.active_view().map_or(Ok(()), |v| v.focus())
    }

    /// Opens the active tab's page again in a fresh webview, which takes the Shields settings as they are now.
    pub(crate) fn reopen(&mut self, s: &mut Shared) -> wry::Result<()> {
        let i = self.active;
        unload(&mut self.tabs[i]);
        self.select(s, i)
    }

    /// Returns false when the last tab is closed.
    pub(crate) fn close(&mut self, s: &mut Shared, i: usize) -> wry::Result<bool> {
        self.close_all(s, &[self.tabs[i].id])
    }

    /// Closes tabs `ids` (in the list's order), to come back together. Returns false when none is left.
    pub(crate) fn close_all(&mut self, s: &mut Shared, ids: &[u32]) -> wry::Result<bool> {
        let stays = |t: &Tab| !ids.contains(&t.id);
        if ids.len() > 1 && !stays(&self.tabs[self.active]) {
            // Off them first, so closing them one by one doesn't wake each in turn.
            if let Some(next) = self.next_to(stays) {
                self.select(s, next)?;
            }
        }
        let (mut tabs, mut groups) = (Vec::new(), Vec::new());
        let mut left = Ok(true);
        for id in ids.iter().rev() {
            let Some(i) = self.tabs.iter().position(|t| t.id == *id) else { continue };
            left = self.shut(s, i, &mut tabs, &mut groups);
            if !matches!(left, Ok(true)) {
                break;
            }
        }
        if !self.private && self.app.is_none() && !tabs.is_empty() {
            s.remember(Closed::Tabs { win: self.id(), tabs, groups });
        }
        left
    }

    /// The address tab `i` went to was a download: closes the tab, if it has no page to show. It can't be reopened, which
    /// would only download the file again.
    pub(crate) fn fetched(&mut self, s: &mut Shared, i: usize) -> wry::Result<()> {
        match &self.tabs[i].view {
            Some(view) if self.tabs[i].blank() && !self.tabs[i].pinned => {
                if self.tabs.len() == 1 {
                    return view.load_url(&page("newtab")); // without a tab the window would close, and the download end
                }
                self.shut(s, i, &mut Vec::new(), &mut Vec::new()).map(drop)
            }
            _ => Ok(()),
        }
    }

    /// The nearest tab to the active one, in this workspace, that `stays`: below it, else above.
    pub(crate) fn next_to(&self, stays: impl Fn(&Tab) -> bool) -> Option<usize> {
        let here = self.here();
        (self.active..here).chain((0..self.active.min(here)).rev()).find(|&i| stays(&self.tabs[i]))
    }

    /// Closes tab `i`, and adds it and its group to what was closed with it.
    fn shut(&mut self, s: &mut Shared, i: usize, tabs: &mut Vec<(usize, Tab)>, groups: &mut Vec<Group>) -> wry::Result<bool> {
        let beside = self.partner().filter(|_| i == self.active).map(|p| self.tabs[p].id);
        let mut tab = self.tabs.remove(i);
        if let Some(g) = self.groups.iter().find(|g| Some(g.id) == tab.group && !groups.iter().any(|x| x.id == g.id)) {
            groups.push(g.clone());
        }
        tidy(&mut self.tabs, &mut self.groups, self.space); // only drops a group this emptied: the order stays
        self.pairs.retain(|p| p.0 != tab.id && p.1 != tab.id);
        s.heavy.forget(tab.id);
        self.prompts.retain(|p| p.0 != tab.id);
        let (id, view) = (tab.id, unload(&mut tab));
        let back = if i == self.active { back_to(&self.tabs, &tab, i) } else { None };
        if internal(&tab.url) != Some("newtab") {
            tab.peek = false; // it comes back as a tab
            tabs.push((i, tab));
        }
        if self.tabs.is_empty() {
            return Ok(false);
        }
        if id == self.shown {
            self.leaving = view; // until the next tab has drawn
        }
        self.step_off(i);
        // The one it was side by side with stays.
        self.active = beside.and_then(|id| self.tabs.iter().position(|t| t.id == id)).or(back).unwrap_or(self.active);
        self.select(s, self.active)?;
        Ok(true)
    }

    /// Brings back what was closed as number `at`, where it was. Only the first tab loads; the others do when you open them.
    fn reopen_closed(&mut self, s: &mut Shared, at: usize) -> wry::Result<Action> {
        let (win, mut closed, groups) = match s.closed.remove(at) {
            Closed::Tabs { win, tabs, groups } => (win, tabs, groups),
            Closed::Window(mut saved) => {
                saved.tabs.iter_mut().for_each(|t| t.space = s.settings.space(t.space)); // it may have been deleted
                saved.space = s.settings.space(saved.space);
                return Ok(Action::Restore(saved));
            }
        };
        let same = win == self.id();
        for mut g in groups {
            let known = self.groups.iter().any(|x| x.id == g.id);
            if known && same {
                continue; // still there: back into it
            }
            if known {
                let id = self.free_group(s);
                closed.iter_mut().filter(|t| t.1.group == Some(g.id)).for_each(|t| t.1.group = Some(id));
                g.id = id;
            }
            g.collapsed = false;
            self.groups.push(g);
        }
        let first = closed.last().map(|t| t.1.id);
        let space = |id| if self.private { self.space } else { s.settings.space(id) };
        closed.iter_mut().for_each(|t| t.1.space = space(t.1.space));
        self.reorder(|tabs, _| {
            for (i, tab) in closed.into_iter().rev() {
                tabs.insert(if same { i.min(tabs.len()) } else { tabs.len() }, tab);
            }
        });
        if let Some(i) = self.tabs.iter().position(|t| Some(t.id) == first) {
            self.select(s, i)?;
        }
        Ok(Action::None)
    }

    /// The tabs "Close other tabs" closes, from tab `i`'s menu, or just those after it: the workspace's, but not the pinned.
    fn others(&self, i: usize, after: bool) -> Vec<u32> {
        let here = self.tabs[..self.here()].iter().enumerate();
        here.filter(|(k, t)| !t.pinned && if after { *k > i } else { *k != i }).map(|(_, t)| t.id).collect()
    }

    /// A number for a new group, not one that a closed group would come back with.
    pub(crate) fn free_group(&self, s: &Shared) -> u32 {
        let closed = s.closed.iter().flat_map(|c| if let Closed::Tabs { groups, .. } = c { &groups[..] } else { &[] });
        self.groups.iter().chain(closed).map(|g| g.id).max().unwrap_or(0) + 1
    }

    /// The window as it could come back (Closed::Window).
    pub(crate) fn saved(&self) -> Saved {
        let tabs = self.tabs.iter().map(|t| Tab { title: t.title.clone(), icon: t.icon.clone(), pinned: t.pinned, group: t.group, space: t.space, muted: t.muted, zoom: t.zoom, ..Tab::new(t.id, &before_crash(t.url())) });
        Saved { tabs: tabs.collect(), active: self.active, groups: self.groups.clone(), pins_collapsed: self.pins_collapsed, space: self.space, pairs: self.pairs.clone() }
    }

    /// Tab `i` has just gone from the list: which one is active now. One of its workspace, or if that's empty the one
    /// you last used in another.
    pub(crate) fn step_off(&mut self, i: usize) {
        let here = self.here();
        if here == 0 {
            self.active = self.tabs.iter().enumerate().max_by_key(|(_, t)| t.last_used).map_or(0, |(i, _)| i);
        } else if i < self.active || self.active >= here {
            self.active = self.active.saturating_sub(1);
        }
    }

    /// render() in a moment, for what pages do: loading one tells its address, title, icon, language… one by one, and
    /// some change their title all the time. What you do yourself shows at once (render()).
    pub(crate) fn render_soon(&self, s: &Shared) {
        if !self.drawing.replace(true) {
            let (proxy, id) = (s.proxy.clone(), self.id());
            crate::spawn(move || {
                std::thread::sleep(Duration::from_millis(30));
                let _ = proxy.send_event(Msg::Draw(id));
            });
        }
    }

    /// The end of render_soon(): nothing to do if a render() came meanwhile, or nothing on show changed.
    pub(crate) fn draw(&self, s: &Shared) -> wry::Result<()> {
        if self.drawing.replace(false) { self.render_if(s, |now| *self.sent.borrow() != now) } else { Ok(()) }
    }

    pub(crate) fn render(&self, s: &Shared) -> wry::Result<()> {
        self.render_if(s, |_| true)
    }

    fn render_if(&self, s: &Shared, wanted: impl Fn(&str) -> bool) -> wry::Result<()> {
        let permissions = s.permissions(self.private);
        let here = &self.tabs[..self.here()]; // the workspace on show
        let tabs: Vec<_> = (here.iter())
            .map(|t| {
                let url = t.url();
                json!({ "id": t.id, "title": t.title, "url": display_url(&url), "icon": t.icon, "asleep": t.view.is_none(), "pinned": t.pinned, "group": t.group, "split": self.pairs.iter().any(|p| p.0 == t.id || p.1 == t.id), "loading": t.loading, "speaker": t.speaker, "muted": t.silent(permissions, &url) })
            })
            .collect();
        let Some(active) = self.tabs.get(self.active) else { return Ok(()) };
        let url = active.url();
        // On its way to an address you entered: that one, with no lock until it's there.
        let secure = if active.going.is_some() { "" } else if internal(&url).is_some() { "internal" } else if url.starts_with("https://") { "https" } else if url.starts_with("http://") { "http" } else { "" };
        let (back, forward) = active.can_go();
        let state = json!({
            "tabs": tabs,
            "active": self.active,
            // The start page leaves the address bar empty for typing, like other browsers.
            "url": self.app.as_ref().map_or_else(|| display_url(active.going.as_ref().map_or(&url, |g| &g.0)), |a| a.says(&url, &active.title)),
            "app": self.app.is_some(),
            "secure": secure,
            "title": active.title,
            "loading": active.loading,
            "back": back,
            "forward": forward,
            "zoom": active.zoom,
            "zoomDefault": s.settings.zoom(),
            "home": s.settings.home_button,
            "tabSearch": s.settings.tab_search_button,
            "hiddenButtons": s.settings.hidden_buttons,
            "pictures": s.settings.tab_pictures,
            "glass": glass(s) && self.app.is_none(),
            "barGlass": bar_glass(s),
            "slide": s.settings.tab_slide,
            "collapsed": self.rail(),
            "side": self.side,
            "accent": self.accent(s),
            "top": self.on_top,
            "bar": self.has_bar(),
            "groups": self.groups.iter().filter(|g| here.iter().any(|t| t.group == Some(g.id))).map(Group::json).collect::<Vec<_>>(),
            "space": self.space_json(s),
            // Side by side: both tabs' places in the list, and the left one's part of the room.
            "split": self.pair(self.active).map(|(l, r)| json!({ "left": l, "right": r, "at": self.split_at })),
            "reader": active.reader,
            "pip": cfg!(target_os = "windows") && active.playing && internal(&url).is_none(),
            "heavy": s.heavy.tabs.iter().filter(|h| self.tabs.iter().any(|t| t.id == h.0)).count(),
            "pinsCollapsed": self.pins_collapsed,
            "maximized": self.host.window.is_maximized(),
            "downloads": s.downloads.len(),
            "downloading": s.downloads.iter().any(|d| d.done.is_none()),
            "bookmarked": s.bookmarks.iter().any(|b| b["url"] == url.as_str()),
            "translate": self.translate_state(s, active),
            "store": s.extensions.store_button(&url).filter(|_| !self.private),
            "tor": tor::HERE.then(tor::now),
            // The Shields button, for websites only.
            "shields": (is_web(&url) && internal(&url).is_none()).then(|| json!({
                "site": store::host(&url).unwrap_or(""),
                "up": s.settings.shields_up(&url),
                "blocked": active.blocked.0.load(std::sync::atomic::Ordering::Relaxed),
                "count": cfg!(target_os = "windows") && s.settings.blocked_count,
            })),
        });
        self.paint_pages(self.accent(s))?;
        let name = if self.private { "Nook Private" } else { "Nook" };
        let title = match &self.app {
            Some(app) => app.says(&url, &active.title),
            None if active.title.is_empty() => name.to_string(),
            None => format!("{} — {name}", active.title),
        };
        self.host.window.set_title(&title);
        let script = format!("render({state})");
        if !wanted(&script) {
            return Ok(());
        }
        self.drawing.set(false);
        self.overlay.evaluate_script(&script)?;
        self.bar.evaluate_script(&script)?;
        self.sent.replace(script);
        Ok(())
    }

    /// Lets the overlay line its background up with the window's gradient.
    pub(crate) fn fit(&self) -> wry::Result<()> {
        let (w, h) = self.host.size();
        self.overlay.evaluate_script(&format!("fit({w}, {h})"))
    }

    pub(crate) fn layout(&mut self) -> wry::Result<()> {
        let (w, h) = self.host.size();
        self.bar.set_bounds(rect(0, 0, w, h))?;
        // Menus and suggestions are placed for the old size: close them; the peek sidebar just follows.
        if self.dialog.is_some() {
            self.place_dialog()?;
        } else if matches!(self.overlay_mode, Overlay::Menu | Overlay::Suggest | Overlay::Preview) {
            self.close_menu()?;
        }
        if self.overlay_mode == Overlay::Peek {
            self.place_peek(self.side)?;
        }
        self.fit()?;
        // Only what's on screen: background tabs are fitted when selected, so a resize lays out one site, not all.
        self.place_pages(self.sidebar_w(), false)
    }

    /// Window resized: refit the page and update the maximize button, without rebuilding the tab list.
    pub(crate) fn resized(&mut self) -> wry::Result<()> {
        self.layout()?;
        self.bar.evaluate_script(&format!("setMaximized({})", self.host.window.is_maximized()))
    }

    pub(crate) fn focus_url(&self) -> wry::Result<()> {
        self.bar.focus()?;
        self.bar.evaluate_script("url.focus(); url.select()")
    }

    /// Opens one of Nook's pages, or switches to it if a tab already shows it.
    pub(crate) fn open_page(&mut self, s: &mut Shared, name: &str) -> wry::Result<()> {
        match self.tabs.iter().position(|t| t.space == self.space && internal(&t.url()) == Some(name)) {
            Some(i) => {
                if let Some(view) = &self.tabs[i].view {
                    view.reload()?; // fresh data (history changes while it sits in the background)
                }
                self.select(s, i)
            }
            None => self.open(s, &page(name)),
        }
    }

    /// Moves tab `from` to `to`. Dropping it among pinned tabs pins it, among the others unpins it.
    /// Changes the tabs' order or grouping, then tidies it, keeping the same tab active.
    pub(crate) fn reorder(&mut self, change: impl FnOnce(&mut Vec<Tab>, &mut Vec<Group>)) {
        let active = self.tabs.get(self.active).map(|t| t.id);
        change(&mut self.tabs, &mut self.groups);
        tidy(&mut self.tabs, &mut self.groups, self.space);
        self.active = self.tabs.iter().position(|t| Some(t.id) == active).unwrap_or(0);
    }

    /// Makes a group, still without tabs, in a colour that's free.
    pub(crate) fn new_group(&mut self, s: &Shared) -> u32 {
        let id = self.free_group(s);
        let color = GROUP_COLORS.iter().find(|c| !self.groups.iter().any(|g| g.color == **c)).unwrap_or(&GROUP_COLORS[self.groups.len() % GROUP_COLORS.len()]);
        self.groups.push(Group { id, name: format!("Group {id}"), color, collapsed: false });
        id
    }

    /// Puts tab `i` at the end of group `id`.
    fn join(&mut self, i: usize, id: u32) {
        self.reorder(|tabs, groups| {
            let mut tab = tabs.remove(i);
            (tab.pinned, tab.group) = (false, Some(id));
            tabs.push(tab); // tidy() moves it to the group's end
            groups.iter_mut().filter(|g| g.id == id).for_each(|g| g.collapsed = false);
        });
    }

    /// Starts editing group `id`'s name in whichever sidebar is showing: the peek one, or the full one. The rail
    /// has no room for it.
    pub(crate) fn rename_group(&self, id: u32) -> wry::Result<()> {
        let view = if let (Overlay::Peek, Some(overlay)) = (self.overlay_mode, self.overlay.get()) { overlay } else if !self.rail() { &self.bar } else { return Ok(()) };
        view.evaluate_script(&format!("renameGroup({id})"))?;
        view.focus()
    }

    /// Opens a menu right next to the tabs, level with the pointer (like Zen's), so it never covers them: they end
    /// GAP before the sidebar does, and it starts halfway into that. The peek sidebar stays out under it. With the
    /// tabs on top it opens at (x, y), which toolbar.js puts right under the tab.
    pub(crate) fn sidebar_menu(&mut self, items: Value, x: u32, y: u32) -> wry::Result<()> {
        if self.on_top {
            return self.menu(Overlay::Menu, json!({ "items": items }), x, y, 220);
        }
        if self.overlay_mode == Overlay::Peek { self.peek_menu(json!({ "items": items }), y, 220) } else { self.menu(Overlay::Menu, json!({ "items": items }), self.sidebar_w().saturating_sub(GAP / 2), y, 220) }
    }

    pub(crate) fn find(&self, text: &str, backwards: bool) -> wry::Result<()> {
        let Some(view) = self.active_view() else { return Ok(()) };
        let q = Value::from(text);
        view.evaluate_script(&format!("window.__nookFindRun?.({q}, {backwards})")) // FIND_JS
    }

    /// Runs a toolbar, overlay or shortcut command against this window.
    pub(crate) fn command(&mut self, s: &mut Shared, cmd: &str, arg: &str) -> wry::Result<Action> {
        let index = arg.parse::<usize>().ok().filter(|&i| i < self.tabs.len());
        // No tabs while the last one's close animation plays: nothing to command.
        if self.tabs.is_empty() {
            return Ok(Action::None);
        }
        // Choosing a menu item closes the menu (commands that open another menu show it again).
        // The sidebar's hover messages (previews, pictures) come while a menu is open too: they leave it alone.
        if self.overlay_mode == Overlay::Menu && !matches!(cmd, "perm" | "dialog" | "menu-close" | "unsuggest" | "pick" | "snap" | "corners" | "preview" | "preview-off" | "tip" | "tabsearch-close" | "side-at") {
            let page = self.page_menu.is_some();
            self.close_menu()?;
            if page {
                self.active_view().map_or(Ok(()), |v| v.focus())?; // the keyboard goes back to the page, as from any browser's menu
            }
        }
        if matches!(cmd, "back" | "forward" | "reload" | "stop" | "go" | "visit" | "arrive") {
            self.drop_dialogs(self.tabs[self.active].id);
        }
        // These are in the toolbar.
        if matches!(cmd, "focus" | "find" | "tabsearch" | "new") {
            self.leave_f11()?;
        }
        match cmd {
            "dialog" => self.dialog_answered(&serde_json::from_str(arg).unwrap_or_default())?,
            "back" => self.active_view().map_or(Ok(()), |v| v.go_back())?,
            "forward" => self.active_view().map_or(Ok(()), |v| v.go_forward())?,
            "reload" => self.active_view().map_or(Ok(()), |v| v.reload())?,
            "stop" => {
                self.active_view().map_or(Ok(()), stop)?;
                (self.tabs[self.active].loading, self.tabs[self.active].going) = (false, None);
                self.render(s)?;
            }
            "go" => {
                let target = match arg.trim().strip_prefix("nook://") {
                    Some(name) => match moved(&page(name.trim_end_matches('/'))) {
                        url if url == EXTENSIONS => url,
                        url => page(internal(&url).unwrap_or("newtab")),
                    },
                    None => s.settings.go_url(arg, self.private),
                };
                self.hide_overlay()?;
                // Focusing the page doesn't blur the field in the toolbar's webview (WebView2), and render() leaves
                // a focused field alone: it would keep the typed text instead of showing the page's address.
                self.bar.evaluate_script("url.blur()")?;
                if let Some(view) = self.active_view() {
                    view.load_url(&target)?;
                    view.focus()?;
                    // Not on macOS, where nothing says it couldn't be reached (watch_loading).
                    self.tabs[self.active].going = cfg!(not(target_os = "macos")).then_some((target, false));
                }
            }
            "fullscreen" => self.toggle_full()?,
            "new" => {
                self.open(s, &page("newtab"))?;
                self.focus_url()?;
            }
            // From the right-click menu: a link or image in a new tab behind this one, or a search for the selection.
            "open" | "search" => {
                let url = if cmd == "open" { arg.to_string() } else { store::to_url(arg, s.settings.search_url(self.private)) };
                if is_web(&url) {
                    self.open_link(s, self.tabs[self.active].id, &url, cmd == "open")?;
                }
            }
            "print" => self.active_view().map_or(Ok(()), |v| v.print())?,
            "qr" => self.qr_card()?,
            // Downloads the page itself, so it goes through the usual downloads (folder, list, Show in folder).
            // The link is never added to the page, so the site's click handlers don't see it.
            "save" => self.active_view().map_or(Ok(()), |v| {
                v.evaluate_script(r#"(() => { const a = document.createElement('a'); a.href = location.href;
                  a.download = ((document.title || location.hostname).replace(/[\\/:*?"<>|]+/g, ' ').trim().slice(0, 100) || 'page') + '.html';
                  a.click(); })()"#)
            })?,
            // The page fetches its own HTML (as the site sent it, not as scripts changed it) and posts it back
            // ("sourcetext", see App::page_message), which opens it in nook://source.
            "source" => {
                if let Some(tab) = self.tabs.get(self.active).filter(|t| is_web(&t.url())) {
                    self.awaiting_source = Some(tab.id);
                    if let Some(v) = &tab.view {
                        v.evaluate_script("fetch(location.href, { cache: 'force-cache' }).then((r) => r.text()).catch(() => document.documentElement.outerHTML).then((t) => window.ipc.postMessage('sourcetext:' + t))")?;
                    }
                }
            }
            "close" => {
                let i = index.unwrap_or(self.active);
                if !self.close(s, i)? {
                    return Ok(Action::CloseWindow);
                }
            }
            // The tab you clicked stays, so there's always one left.
            "close-others" | "close-after" if index.is_some() => {
                let ids = self.others(index.unwrap_or(0), cmd == "close-after");
                self.close_all(s, &ids)?;
            }
            "focus" => self.focus_url()?,
            "tabsearch" => {
                self.bar.evaluate_script("asked = ['tabsearch', Date.now()]")?; // from the keyboard too, it's this button's
                self.tab_search(s, false)?;
            }
            // Its ✕ (or Delete): the panel stays, without that tab.
            "tabsearch-close" if index.is_some() => {
                if !self.close(s, index.unwrap_or(0))? {
                    return Ok(Action::CloseWindow);
                }
                self.tab_search(s, true)?;
            }
            "switch" if index.is_some() => self.select(s, index.unwrap_or(0))?,
            "page" => {} // toolbar.js's back(): see below
            "preview" => {
                // "tab id,top,height,left" from the full sidebar or the tabs on top.
                let mut parts = arg.split(',').map(|p| p.parse::<f64>().unwrap_or(0.0).max(0.0) as u32);
                let mut next = || parts.next().unwrap_or(0);
                let (id, top, height, left) = (next(), next(), next(), next());
                if self.tabs.iter().any(|t| t.id == id) {
                    self.preview(id, left, top, height)?;
                }
            }
            "tip" => self.tip(arg)?,
            // The sidebar's edge, dragged (toolbar.js's grip): "side-done" ends it (App::run).
            "side-at" => {
                self.side = arg.parse::<u32>().unwrap_or(SIDEBAR_W).clamp(*store::SIDEBAR.start(), *store::SIDEBAR.end());
                self.place_pages(self.sidebar_w(), false)?;
            }
            // The address bar's right-click menu (menus.rs's field_menu): what's to happen to the text there.
            "url-edit" => {
                self.bar.focus()?;
                self.bar.evaluate_script(&format!("urlEdit({})", json!(arg)))?;
            }
            "preview-off" if self.overlay_mode == Overlay::Preview => self.hide_overlay()?,
            // The pointer came into the tab list: a fresh picture of the tab on screen, which you may be about to leave.
            "snap" => self.picture(s),
            // The glass behind the page's corners, which the page draws (toolbar.js's pageCorners).
            "corners" => {
                self.corners = serde_json::from_str(arg).unwrap_or_default();
                self.place_pages(self.sidebar_w(), false)?;
            }
            "next" => self.select(s, (self.active + 1) % self.here().max(1))?,
            "prev" => self.select(s, (self.active + self.here().max(1) - 1) % self.here().max(1))?,
            // Ctrl+1..8 pick that tab, Ctrl+9 the last one, like other browsers.
            "tab" => {
                let n = arg.parse::<usize>().unwrap_or(1);
                let last = self.here().max(1) - 1;
                let i = if n == 9 { last } else { n.saturating_sub(1).min(last) };
                self.select(s, i)?;
            }
            // Ctrl+Shift+T brings back what was closed last; the History menu any of them by index.
            "reopen" => {
                let at = arg.parse::<usize>().unwrap_or(usize::MAX).min(s.closed.len().wrapping_sub(1));
                if at < s.closed.len() {
                    return self.reopen_closed(s, at);
                }
            }
            // A bookmark, or a page from the History menu: in a tab next to this one, or in this one while it's the empty
            // start page. A link from another app ("arrive"): the same, but last in the list.
            "visit" | "arrive" if is_web(arg) => {
                if internal(&self.tabs[self.active].url()) == Some("newtab") {
                    return self.command(s, "go", arg);
                }
                let opener = (cmd == "visit").then(|| self.tabs[self.active].id);
                self.open_from(s, opener, arg)?;
                self.bar.evaluate_script("url.blur()")?; // as "go" does
                self.active_view().map_or(Ok(()), |v| v.focus())?;
            }
            "window" => return Ok(Action::NewWindow { private: false }),
            "private" => return Ok(Action::NewWindow { private: true }),
            "find" => {
                self.bar.focus()?;
                self.bar.evaluate_script("openFind()")?;
            }
            "findnext" | "findprev" => self.find(arg, cmd == "findprev")?,
            "findclose" => {
                self.find("", false)?;
                self.active_view().map_or(Ok(()), |v| v.focus())?;
            }
            "devtools" => {
                if let Some(view) = self.active_view() {
                    open_devtools(view);
                }
            }
            "history" => self.open_page(s, "history")?,
            "settings" => self.open_page(s, "settings")?,
            "downloads" => self.open_page(s, "downloads")?,
            "bookmarks" => self.open_page(s, "bookmarks")?,
            "passwords" => self.open_page(s, "passwords")?,
            "downloads-menu" => self.downloads_menu(s, false)?,
            "open-download" => {
                if let Some(path) = Download::finished(&s.downloads, arg) {
                    open_path(path);
                }
            }
            "menu" => self.main_menu(s)?,
            "menu-close" => {
                self.close_popup()?;
                if self.overlay_mode == Overlay::Menu {
                    // Reached with the keys from a login field: back to it. Or the page's own menu, closed with the
                    // keyboard still in it ("here"), not by a click elsewhere.
                    let back = self.logins || (arg == "here" && self.page_menu.is_some());
                    self.close_menu()?;
                    if back {
                        self.active_view().map_or(Ok(()), |v| v.focus())?;
                    }
                    // Dismissing a permission prompt blocks the request, like closing the bubble in other browsers.
                    if !self.prompts.is_empty() {
                        return self.command(s, "perm", "dismiss");
                    }
                }
            }
            "perm" => {
                if !self.prompts.is_empty() {
                    let (_, _request, _, _url, _what) = self.prompts.remove(0);
                    #[cfg(target_os = "linux")]
                    {
                        permissions::answer(_request, arg == "allow");
                        // An answer is remembered, like in other browsers; just closing the question isn't one.
                        for kind in permissions::kinds(_what).iter().filter(|_| arg != "dismiss") {
                            s.permit(self.private, &_url, kind, Some(arg == "allow"));
                        }
                    }
                    self.hide_overlay()?;
                    self.show_prompt()?;
                }
            }
            "tabmenu" => {
                // "i,x,y" in window coordinates (x only for tabs on top: else the menu goes beside the sidebar), then the
                // ids of all the picked tabs when it's one of those.
                let mut parts = arg.split(',').map(|p| p.parse::<f64>().unwrap_or(0.0) as u32);
                let (i, x, y) = (parts.next().unwrap_or(0) as usize, parts.next().unwrap_or(0), parts.next().unwrap_or(0));
                let Some(tab) = self.tabs.get(i) else { return Ok(Action::None) };
                let ids: Vec<_> = parts.filter(|id| self.tabs.iter().any(|t| t.id == *id)).collect();
                if ids.len() > 1 {
                    self.picks_menu(s, i, &ids, x, y)?;
                    return Ok(Action::None);
                }
                let mut items = vec![
                    json!({ "icon": "pin", "label": if tab.pinned { "Unpin tab" } else { "Pin tab" }, "cmd": format!("pin:{i}") }),
                    json!({ "icon": "duplicate", "label": "Duplicate tab", "cmd": format!("dup:{i}") }),
                    // Like Chrome's memory saver, by hand: not the tab you're on, nor one already unloaded.
                    json!({ "icon": "unload", "label": "Unload tab", "cmd": format!("unload:{i}"), "disabled": self.on_screen(i) || tab.view.is_none() }),
                    json!({ "sep": true }),
                ];
                let (url, all) = (tab.url(), s.permissions(self.private));
                let sound = |mute: bool| if mute { ("muted", "Mute") } else { ("sound", "Unmute") };
                let (icon, verb) = sound(!tab.silent(all, &url));
                items.push(json!({ "icon": icon, "label": format!("{verb} tab"), "cmd": format!("mute-tab:{i}") }));
                if is_web(&url) && internal(&url).is_none() {
                    let (icon, verb) = sound(store::permission(all, &url, "sound") != Some(false));
                    items.push(json!({ "icon": icon, "label": format!("{verb} site"), "cmd": format!("mute-site:{i}") }));
                    items.push(json!({ "icon": "settings", "label": "Site permissions", "cmd": format!("site-tab:{i}") }));
                }
                items.extend([json!({ "sep": true }), json!({ "icon": "group", "label": "Add to new group", "cmd": format!("group-new:{i}") })]);
                for g in self.groups.iter().filter(|g| Some(g.id) != tab.group && self.tabs[..self.here()].iter().any(|t| t.group == Some(g.id))) {
                    items.push(json!({ "dot": g.color, "label": format!("Add to {}", g.name), "cmd": format!("group-add:{i},{}", g.id) }));
                }
                if tab.group.is_some() {
                    items.push(json!({ "icon": "ungroup", "label": "Remove from group", "cmd": format!("group-leave:{i}") }));
                }
                items.push(json!({ "sep": true }));
                if self.pair(i).is_some() {
                    items.push(Win::swap_item(i));
                }
                items.push(self.split_item(i));
                for space in s.settings.spaces.iter().filter(|x| x.id != self.space && !self.private) {
                    items.push(json!({ "dot": space.color, "label": format!("Move to {}", space.name), "cmd": format!("tab-space:{},{}", space.id, tab.id) }));
                }
                items.extend([
                    json!({ "icon": "window", "label": "Move to new window", "cmd": format!("tab-window:{}", tab.id), "disabled": self.tabs.len() == 1 }),
                    json!({ "icon": if self.on_top { "sidebar" } else { "window" }, "label": if self.on_top { "Use vertical tabs" } else { "Use horizontal tabs" }, "cmd": "tab-layout" }),
                    json!({ "sep": true }),
                    json!({ "icon": "stop", "label": "Close tab", "cmd": format!("close:{i}") }),
                    json!({ "icon": "stop", "label": "Close other tabs", "cmd": format!("close-others:{i}"), "disabled": self.others(i, false).is_empty() }),
                    json!({ "icon": "stop", "label": if self.on_top { "Close tabs to the right" } else { "Close tabs below" }, "cmd": format!("close-after:{i}"), "disabled": self.others(i, true).is_empty() }),
                ]);
                let key = format!("t{}", self.tabs[i].id);
                self.sidebar_menu(items.into(), x, y)?;
                self.hold(&key)?;
            }
            "groupmenu" => {
                // "id,x,y" in window coordinates.
                let mut parts = arg.split(',').map(|p| p.parse::<f64>().unwrap_or(0.0) as u32);
                let (id, x, y) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0));
                let Some(g) = self.groups.iter().find(|g| g.id == id) else { return Ok(Action::None) };
                let swatches: Vec<_> = GROUP_COLORS.iter().map(|c| json!({ "color": c, "on": *c == g.color, "cmd": format!("group-color:{id},{c}") })).collect();
                let mut items = vec![json!({ "swatches": swatches }), json!({ "sep": true })];
                if self.overlay_mode == Overlay::Peek || !self.rail() {
                    items.push(json!({ "icon": "edit", "label": "Rename group", "cmd": format!("group-rename:{id}") }));
                }
                let first = self.tabs.iter().position(|t| t.group == Some(id)).unwrap_or(0);
                let last = self.tabs.iter().rposition(|t| t.group == Some(id)).unwrap_or(0);
                items.extend([
                    json!({ "icon": "plus", "label": "New tab in group", "cmd": format!("group-tab:{id}") }),
                    json!({ "icon": "up", "label": "Move group up", "cmd": format!("group-up:{id}"), "disabled": first == 0 || self.tabs[first - 1].pinned }),
                    json!({ "icon": "down", "label": "Move group down", "cmd": format!("group-down:{id}"), "disabled": last + 1 >= self.here() }),
                    json!({ "icon": "window", "label": "Move group to new window", "cmd": format!("group-window:{id}"), "disabled": self.tabs.iter().all(|t| t.group == Some(id)) }),
                    json!({ "icon": "ungroup", "label": "Ungroup", "cmd": format!("group-ungroup:{id}") }),
                    json!({ "sep": true }),
                    json!({ "icon": "stop", "label": "Close group", "cmd": format!("group-close:{id}") }),
                ]);
                self.sidebar_menu(items.into(), x, y)?;
                self.hold(&format!("g{id}"))?;
            }
            "group-new" if index.is_some() => {
                let i = index.unwrap_or(0);
                let id = self.new_group(s);
                self.reorder(|tabs, _| (tabs[i].pinned, tabs[i].group) = (false, Some(id))); // stays where it is
                self.render(s)?;
                self.rename_group(id)?;
            }
            "group-add" => {
                // "tab,group", from the tab's menu.
                let (i, id) = arg.split_once(',').unwrap_or(("", ""));
                if let (Ok(i), Ok(id)) = (i.parse::<usize>(), id.parse::<u32>())
                    && i < self.tabs.len()
                    && self.groups.iter().any(|g| g.id == id)
                {
                    self.join(i, id);
                    self.render(s)?;
                }
            }
            "group-leave" if index.is_some() => {
                let i = index.unwrap_or(0);
                self.reorder(|tabs, _| tabs[i].group = None); // tidy() puts it just after the group
                self.render(s)?;
            }
            "group-toggle" | "group-rename" | "group-color" | "group-name" | "group-tab" | "group-ungroup" | "group-close" | "group-move" | "group-up" | "group-down" => {
                // "id" or "id,value".
                let (id, value) = arg.split_once(',').unwrap_or((arg, ""));
                let Some(k) = id.parse::<u32>().ok().and_then(|id| self.groups.iter().position(|g| g.id == id)) else { return Ok(Action::None) };
                let id = self.groups[k].id;
                let inside = move |t: &Tab| t.group == Some(id);
                match cmd {
                    "group-toggle" => self.groups[k].collapsed = !self.groups[k].collapsed,
                    "group-rename" => return self.rename_group(id).map(|_| Action::None),
                    "group-color" => {
                        if let Some(c) = GROUP_COLORS.iter().find(|c| **c == value) {
                            self.groups[k].color = c;
                        }
                    }
                    "group-name" => {
                        let name = group_name(value);
                        if !name.is_empty() {
                            self.groups[k].name = name;
                        }
                    }
                    "group-tab" => {
                        self.groups[k].collapsed = false;
                        self.open(s, &page("newtab"))?;
                        let new = self.active;
                        self.reorder(|tabs, _| tabs[new].group = Some(id)); // tidy() moves it to the group's end
                    }
                    "group-ungroup" => self.reorder(|tabs, _| tabs.iter_mut().filter(|t| inside(t)).for_each(|t| t.group = None)),
                    // Dragged by its header to just before tab `value` (none: the end).
                    "group-move" => self.reorder(|tabs, _| put_before(tabs, inside, value.parse().ok())),
                    // One step past the tab (or group) above or below it.
                    "group-up" | "group-down" => {
                        let (first, last) = (self.tabs.iter().position(inside).unwrap_or(0), self.tabs.iter().rposition(inside).unwrap_or(0));
                        let to = match cmd {
                            "group-up" => first.checked_sub(1).filter(|&i| !self.tabs[i].pinned),
                            _ => Some(last + 1),
                        };
                        if let Some(to) = to.filter(|&to| to < self.here()) {
                            self.reorder(|tabs, _| move_group(tabs, id, to));
                        }
                    }
                    _ => {
                        // Close group.
                        let ids: Vec<_> = self.tabs.iter().filter(|t| inside(t)).map(|t| t.id).collect();
                        if !self.close_all(s, &ids)? {
                            return Ok(Action::CloseWindow);
                        }
                    }
                }
                self.render(s)?;
            }
            "pins-toggle" => {
                self.pins_collapsed = !self.pins_collapsed;
                self.render(s)?;
            }
            "pin" if index.is_some() => {
                let i = index.unwrap_or(0);
                // tidy(): a newly pinned tab ends up last among the pinned (out of its group), an unpinned one first
                // among the rest.
                self.reorder(|tabs, _| tabs[i].pinned = !tabs[i].pinned);
                self.render(s)?;
            }
            "peek-link" | "peek-close" | "peek-tab" | "peek-split" => self.peek_command(s, cmd, arg)?,
            "split" | "split-link" | "unsplit" | "swap" | "swap-at" | "split-at" | "split-done" | "halves" | "divide-menu" => self.split_command(s, cmd, arg)?,
            "reader" => self.active_view().map_or(Ok(()), |v| {
                v.focus()?; // so Esc and the arrow keys reach it
                v.evaluate_script("window.__nookReader?.()")
            })?,
            "pip" => self.active_view().map_or((), pip),
            "unload" if index.is_some_and(|i| !self.on_screen(i)) => {
                let i = index.unwrap_or(0);
                unload(&mut self.tabs[i]);
                s.heavy.forget(self.tabs[i].id);
                self.render(s)?;
            }
            "dup" if index.is_some() => {
                let (id, url) = (self.tabs[index.unwrap_or(0)].id, self.tabs[index.unwrap_or(0)].url());
                self.open_from(s, Some(id), &url)?;
            }
            // Tabs dragged to a new place: "before,section,id,id…". `before`: the tab they're in front of now (none: they're
            // the section's last). Section: "pinned", a group's id, or none.
            "tab-drop" => {
                let mut parts = arg.splitn(3, ',');
                let (before, section) = (parts.next().and_then(|p| p.parse().ok()), parts.next().unwrap_or(""));
                let (group, ids) = (section.parse::<u32>().ok(), tab_ids(parts.next().unwrap_or("")));
                let dropped = |t: &Tab| ids.contains(&t.id);
                self.reorder(|tabs, groups| {
                    tabs.iter_mut().filter(|t| dropped(t)).for_each(|t| (t.pinned, t.group) = (section == "pinned", group));
                    put_before(tabs, dropped, before);
                    groups.iter_mut().filter(|g| Some(g.id) == group).for_each(|g| g.collapsed = false);
                });
                self.render(s)?;
            }
            _ if cmd.starts_with("tabs-") => return self.picks_command(s, cmd, arg),
            "suggest" => {
                // "x,width,text": where the address field is, and what's typed in it.
                let mut parts = arg.splitn(3, ',');
                let x = parts.next().and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0) as u32;
                let width = parts.next().and_then(|p| p.parse::<f64>().ok()).unwrap_or(400.0) as u32;
                let text = parts.next().unwrap_or("");
                self.suggest(s, x, width, text)?;
            }
            // Not the logins under a page's field: the address field lets go of the focus when you click into the page.
            "unsuggest" if self.overlay_mode == Overlay::Suggest && !self.logins => self.hide_overlay()?,
            "pick" if self.overlay_mode == Overlay::Suggest => self.overlay.evaluate_script(&format!("pick({})", arg.parse::<i32>().unwrap_or(0)))?,
            _ => eprintln!("nook: unknown command {cmd:?}"),
        }
        // The page you're on now gets the keyboard, not the tab you clicked or the page you left: Space pauses its video, say.
        if matches!(cmd, "switch" | "next" | "prev" | "tab" | "close" | "page") {
            self.to_page()?;
        }
        Ok(Action::None)
    }

    /// Hands a tab's picture to both sidebars (the full one and the peek one). They keep a shrunk copy in memory
    /// only; nothing is saved.
    pub(crate) fn thumb(&self, tab: u32, url: &str) -> wry::Result<()> {
        let script = format!("thumb({tab}, {})", Value::from(url));
        self.bar.evaluate_script(&script)?;
        self.overlay.evaluate_script(&script)
    }

    /// The tabs to bring back next time (None for private windows).
    pub(crate) fn session(&self) -> Option<Value> {
        if self.private || self.app.is_some() {
            return None;
        }
        let tabs: Vec<_> = self.tabs.iter().map(|t| json!({ "url": before_crash(t.url()), "title": t.title, "icon": t.icon, "pinned": t.pinned, "group": t.group, "space": t.space, "muted": t.muted })).collect();
        let groups: Vec<_> = self.groups.iter().map(Group::json).collect();
        let pairs: Vec<_> = (0..self.tabs.len()).filter_map(|i| self.pair(i).filter(|p| p.0 == i)).collect();
        Some(json!({ "tabs": tabs, "active": self.active, "space": self.space, "pairs": pairs, "groups": groups, "pinsCollapsed": self.pins_collapsed }))
    }
}

/// The window has no OS title bar, so the sidebar finds the window edges and asks for a resize.
pub(crate) fn resize_direction(name: &str) -> Option<tao::window::ResizeDirection> {
    use tao::window::ResizeDirection::*;
    Some(match name {
        "North" => North,
        "South" => South,
        "East" => East,
        "West" => West,
        "NorthEast" => NorthEast,
        "NorthWest" => NorthWest,
        "SouthEast" => SouthEast,
        "SouthWest" => SouthWest,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(spec: &[(bool, Option<u32>)]) -> Vec<Tab> {
        spec.iter().enumerate().map(|(i, &(pinned, group))| Tab { pinned, group, ..Tab::new(i as u32, "") }).collect()
    }
    fn group(id: u32) -> Group {
        Group { id, name: String::new(), color: GROUP_COLORS[0], collapsed: false }
    }
    fn ids(tabs: &[Tab]) -> Vec<u32> {
        tabs.iter().map(|t| t.id).collect()
    }

    #[test]
    fn tidy_keeps_pinned_first_and_groups_together() {
        // 0 ungrouped, 1 in A, 2 ungrouped, 3 pinned, 4 in A, 5 in a group that doesn't exist, 6 pinned "in" A.
        let mut t = tabs(&[(false, None), (false, Some(1)), (false, None), (true, None), (false, Some(1)), (false, Some(9)), (true, Some(1))]);
        let mut g = vec![group(1), group(2)];
        tidy(&mut t, &mut g, 0);
        assert_eq!(ids(&t), [3, 6, 0, 1, 4, 2, 5]); // A's tabs gather where its first one was
        assert_eq!(t.iter().map(|t| t.group).collect::<Vec<_>>(), [None, None, None, Some(1), Some(1), None, None]);
        assert_eq!(g.iter().map(|g| g.id).collect::<Vec<_>>(), [1]); // group 2 had no tabs
    }

    #[test]
    fn groups_move_whole_and_never_split_another() {
        // 0 pinned, 1 ungrouped, 2-3 in A, 4 ungrouped, 5-6 in B, 7 ungrouped
        let spec = [(true, None), (false, None), (false, Some(1)), (false, Some(1)), (false, None), (false, Some(2)), (false, Some(2)), (false, None)];
        let moved = |id, to| {
            let mut t = tabs(&spec);
            move_group(&mut t, id, to);
            ids(&t)
        };
        assert_eq!(moved(1, 4), [0, 1, 4, 2, 3, 5, 6, 7]); // down onto a tab: after it
        assert_eq!(moved(1, 5), [0, 1, 4, 5, 6, 2, 3, 7]); // down onto B's first tab: after all of B
        assert_eq!(moved(2, 3), [0, 1, 5, 6, 2, 3, 4, 7]); // up onto A's last tab: before all of A
        assert_eq!(moved(2, 0), [0, 5, 6, 1, 2, 3, 4, 7]); // onto a pinned tab: top of the unpinned
        assert_eq!(moved(1, 2), [0, 1, 2, 3, 4, 5, 6, 7]); // onto itself: nothing
    }

    #[test]
    fn dragged_tabs_land_where_they_were_let_go() {
        // 0 pinned, 1 ungrouped, 2-3 in A, 4 ungrouped
        let spec = [(true, None), (false, None), (false, Some(1)), (false, Some(1)), (false, None)];
        let dropped = |id: u32, before, pinned, group| {
            let (mut t, mut g) = (tabs(&spec), vec![self::group(1)]);
            (t[id as usize].pinned, t[id as usize].group) = (pinned, group);
            put_before(&mut t, |t| t.id == id, before);
            tidy(&mut t, &mut g, 0);
            ids(&t)
        };
        assert_eq!(dropped(4, Some(1), false, None), [0, 4, 1, 2, 3]);
        assert_eq!(dropped(1, Some(3), false, Some(1)), [0, 2, 1, 3, 4]); // into A
        assert_eq!(dropped(1, None, false, Some(1)), [0, 2, 3, 1, 4]); // A's end
        assert_eq!(dropped(2, Some(4), false, None), [0, 1, 3, 2, 4]); // out of A, just after it
        assert_eq!(dropped(4, Some(0), true, None), [4, 0, 1, 2, 3]); // pinned, first
        assert_eq!(dropped(4, None, true, None), [0, 4, 1, 2, 3]); // pinned, last
        assert_eq!(dropped(0, None, false, None), [1, 2, 3, 4, 0]); // unpinned, last
        let mut t = tabs(&spec);
        put_before(&mut t, |t| t.group == Some(1), Some(1));
        assert_eq!(ids(&t), [0, 2, 3, 1, 4]); // a whole group
    }

    #[test]
    fn what_closed_together_is_one_row() {
        let row = |title: &str, _: &str, _: &str| json!({ "label": title });
        let named = |id, title: &str, group| Tab { title: title.into(), group, ..Tab::new(id, "https://a.com/x") };
        let work = Group { name: "Work".into(), ..group(1) };
        // SAFETY: only compared, never used as a window.
        let win = unsafe { WindowId::dummy() };
        let one = Closed::Tabs { win, tabs: vec![(3, named(1, "One", None))], groups: vec![] };
        assert_eq!(one.item(row), json!({ "label": "One" }));
        // Closed from the last to the first, shown in the list's order.
        let two = |g| vec![(2, named(2, "", g)), (1, named(1, "One", g))];
        let item = Closed::Tabs { win, tabs: two(Some(1)), groups: vec![work.clone()] }.item(row);
        assert_eq!((&item["label"], &item["detail"]), (&json!("Work: 2 tabs"), &json!("One, a.com")));
        assert_eq!(Closed::Tabs { win, tabs: two(None), groups: vec![work] }.item(row)["label"], "2 tabs");
        assert_eq!(Closed::Window(Saved { tabs: vec![named(1, "One", None)], ..Saved::default() }).item(row)["label"], "Window with 1 tab");
    }

    #[test]
    fn links_open_next_to_their_tab() {
        // 0 pinned, 1 pinned, 2 ungrouped, 3-4 in A, 5 ungrouped
        let mut t = tabs(&[(true, None), (true, None), (false, None), (false, Some(1)), (false, Some(1)), (false, None)]);
        assert_eq!(beside(&t, 2), 3);
        assert_eq!(beside(&t, 5), 6);
        assert_eq!(beside(&t, 0), 2); // from a pinned tab: first of the others
        assert_eq!(beside(&t, 9), 6); // its tab is gone: the end
        t.insert(3, Tab { opener: Some(2), ..Tab::new(6, "") });
        assert_eq!(beside(&t, 2), 4); // a second link: after the first
        assert_eq!(beside(&t, 6), 4); // one from that page: right after it
    }

    #[test]
    fn closing_a_link_goes_back_to_where_it_came_from() {
        let from = |id, opener| Tab { opener, ..Tab::new(id, "") };
        // 1 opened 2 and 3; 4 is on its own.
        let tabs = [from(1, None), from(4, None), from(3, Some(1))];
        assert_eq!(back_to(&tabs, &from(2, Some(1)), 1), Some(2)); // the next of its links first
        assert_eq!(back_to(&tabs[..2], &from(3, Some(1)), 2), Some(0)); // then their page
        assert_eq!(back_to(&tabs[1..], &from(2, Some(9)), 0), None); // which has gone
        assert_eq!(back_to(&tabs, &from(5, None), 1), None);
    }

    #[test]
    fn the_workspace_on_show_comes_first() {
        // 0 and 3 in workspace 1, 1 pinned in 2, 2 and 4 (in A) in 2
        let mut t = tabs(&[(false, None), (true, None), (false, None), (false, None), (false, Some(1))]);
        for (tab, space) in t.iter_mut().zip([1, 2, 2, 1, 2]) {
            tab.space = space;
        }
        let mut g = vec![group(1)];
        tidy(&mut t, &mut g, 1);
        assert_eq!(ids(&t), [0, 3, 1, 2, 4]);
        tidy(&mut t, &mut g, 2);
        assert_eq!(ids(&t), [1, 2, 4, 0, 3]); // its pinned one first, the rest as they were
        assert_eq!(g.len(), 1);
    }

    #[test]
    fn leaving_a_group_lands_just_after_it() {
        let mut t = tabs(&[(false, Some(1)), (false, Some(1)), (false, Some(1)), (false, None)]);
        let mut g = vec![group(1)];
        t[1].group = None;
        tidy(&mut t, &mut g, 0);
        assert_eq!(ids(&t), [0, 2, 1, 3]);
    }
}

/// Closes a background tab's page to free its memory (once what this returns is dropped); it loads again when you
/// switch to it.
pub(crate) fn unload(tab: &mut Tab) -> Option<WebView> {
    tab.url = before_crash(tab.url());
    (tab.loading, tab.going, tab.full) = (false, None, false);
    (tab.playing, tab.speaker, tab.reader) = (false, false, 0);
    tab.view.take()
}
