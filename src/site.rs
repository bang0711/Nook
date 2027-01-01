//! What a site may do: the card under the address bar's lock (location, camera, notifications, sound…), muted
//! tabs and sites, and the speaker a tab shows while it plays. WebView2 keeps the permissions itself, asks for
//! them and remembers the answers; for the other engines Nook does (Settings::permissions). Muting is Nook's.

use crate::*;
use std::collections::BTreeMap;
use store::{PERMISSIONS, Permissions, permission, set_permission};

/// How long a tab's speaker stays after its last sound, so a short one (a message coming in) can be traced.
const SPEAKER_STAYS: Duration = Duration::from_secs(3);

impl Shared {
    /// The sites' permissions for a normal or a private window; private ones are never saved.
    pub(crate) fn permissions(&self, private: bool) -> &Permissions {
        if private { &self.private_permissions } else { &self.settings.permissions }
    }

    pub(crate) fn permit(&mut self, private: bool, url: &str, kind: &str, allow: Option<bool>) {
        if private {
            set_permission(&mut self.private_permissions, url, kind, allow);
        } else {
            set_permission(&mut self.settings.permissions, url, kind, allow);
            self.save_settings();
        }
    }
}

impl Tab {
    /// Whether the tab (at `url`) is muted: itself, or with its site unless it was unmuted by hand there.
    pub(crate) fn silent(&self, all: &Permissions, url: &str) -> bool {
        self.muted || (permission(all, url, "sound") == Some(false) && self.loud != store::origin(url))
    }
}

impl Win {
    /// Gives tab `i`'s page its site's permissions: when it opens, wakes or goes somewhere else, and when they change.
    pub(crate) fn apply_site(&self, s: &Shared, i: usize) {
        let Some(tab) = self.tabs.get(i) else { return };
        let (Some(view), url, all) = (&tab.view, tab.url(), s.permissions(self.private)) else { return };
        mute(view, tab.silent(all, &url));
        #[cfg(target_os = "macos")]
        capture::set(tab.id, permission(all, &url, "camera"), permission(all, &url, "microphone"));
    }

    /// Mutes tab `i`, or lets it be heard, even if its site is muted.
    pub(crate) fn mute(&mut self, s: &Shared, i: usize, on: bool) {
        let url = self.tabs[i].url();
        let site = permission(s.permissions(self.private), &url, "sound") == Some(false);
        (self.tabs[i].muted, self.tabs[i].loud) = (on, if site && !on { store::origin(&url) } else { None });
        self.apply_site(s, i);
    }

    /// The card under the lock. `found`: what the site is allowed or blocked now, besides its sound.
    fn site_card(&mut self, s: &Shared, found: &BTreeMap<String, bool>) -> wry::Result<()> {
        let Some(url) = self.tabs.get(self.active).map(Tab::url).filter(|u| is_web(u) && internal(u).is_none()) else { return Ok(()) };
        let sound = permission(s.permissions(self.private), &url, "sound");
        let perms: Vec<_> = PERMISSIONS.iter().map(|&k| json!([k, if k == "sound" { sound } else { found.get(k).copied() }])).collect();
        // Still open: "Reset permissions" redraws it in place.
        let update = self.overlay_mode == Overlay::Menu;
        let card = json!({ "secure": url.starts_with("https://"), "perms": perms });
        let spec = json!({ "title": store::host(&url), "close": true, "items": [], "site": card, "origin": "top left", "update": update });
        self.menu(Overlay::Menu, spec, self.site_x.saturating_sub(8), self.rows() - 6, SITE_W)
    }
}

impl App {
    /// The site card's commands, and muting from a tab's menu or its speaker. False: not one of them.
    pub(crate) fn site_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        if !matches!(cmd, "site" | "site-tab" | "site-set" | "site-reset" | "mute-tab" | "mute-site") {
            return Ok(false);
        }
        let win = &mut self.wins[w];
        if win.overlay_mode == Overlay::Menu && !matches!(cmd, "site-set" | "site-reset") {
            win.close_menu()?;
        }
        let private = win.private;
        // The tab in the message, or the one on screen for the card's own.
        let i = if matches!(cmd, "site-tab" | "mute-tab" | "mute-site") { arg.parse().unwrap_or(usize::MAX) } else { win.active };
        let Some(url) = win.tabs.get(i).map(Tab::url) else { return Ok(true) };
        let muted = permission(self.s.permissions(private), &url, "sound") == Some(false);
        match cmd {
            "site" => {
                win.site_x = arg.parse().unwrap_or(0);
                self.show_site(w)?;
            }
            // From a tab's menu: that tab, then its card as if its lock was clicked (which knows where it is).
            "site-tab" => {
                win.select(&mut self.s, i)?;
                win.bar.evaluate_script("$('site').click()")?;
            }
            "mute-tab" => {
                win.mute(&self.s, i, !win.tabs[i].silent(self.s.permissions(private), &url));
                win.render(&self.s)?;
            }
            "mute-site" => self.set_site(w, &url, "sound", if muted { None } else { Some(false) })?,
            // "kind,allow", "kind,block" or "kind,ask".
            "site-set" => {
                let (kind, value) = arg.split_once(',').unwrap_or((arg, ""));
                if PERMISSIONS.contains(&kind) {
                    self.set_site(w, &url, kind, match value { "allow" => Some(true), "block" => Some(false), _ => None })?;
                }
            }
            _ => {
                for kind in PERMISSIONS {
                    self.set_site(w, &url, kind, None)?;
                }
                self.show_site(w)?;
            }
        }
        Ok(true)
    }

    /// Reads what the site on screen may do, then shows its card.
    fn show_site(&mut self, w: usize) -> wry::Result<()> {
        let win = &mut self.wins[w];
        let Some(tab) = win.tabs.get(win.active) else { return Ok(()) };
        #[cfg(target_os = "windows")]
        if let (Some(view), Some(origin)) = (&tab.view, store::origin(&tab.url())) {
            let (proxy, id) = (self.s.proxy.clone(), tab.id);
            engine::read(view, origin, move |found| drop(proxy.send_event(Msg::Site(id, found))));
        }
        #[cfg(not(target_os = "windows"))]
        {
            let found = store::origin(&tab.url()).and_then(|o| self.s.permissions(win.private).get(&o).cloned()).unwrap_or_default();
            win.site_card(&self.s, &found)?;
        }
        Ok(())
    }

    /// Windows: the engine's answer to show_site, for `tab` if it's still the one on screen.
    #[cfg(target_os = "windows")]
    pub(crate) fn site_found(&mut self, tab: u32, found: &BTreeMap<String, bool>) -> wry::Result<()> {
        match self.find_tab(tab) {
            Some((w, i)) if i == self.wins[w].active => self.wins[w].site_card(&self.s, found),
            _ => Ok(()),
        }
    }

    fn set_site(&mut self, w: usize, url: &str, kind: &str, allow: Option<bool>) -> wry::Result<()> {
        #[cfg(target_os = "windows")]
        if kind != "sound" {
            if let (Some(view), Some(origin)) = (self.wins[w].active_view(), store::origin(url)) {
                engine::write(view, &origin, kind, allow);
            }
            return Ok(());
        }
        let private = self.wins[w].private;
        self.s.permit(private, url, kind, allow);
        for win in self.wins.iter_mut().filter(|win| win.private == private) {
            if kind == "sound" {
                // A fresh choice for the site: tabs unmuted by hand follow it again.
                win.tabs.iter_mut().filter(|t| t.loud == store::origin(url)).for_each(|t| t.loud = None);
            }
            (0..win.tabs.len()).for_each(|i| win.apply_site(&self.s, i));
        }
        self.render_all()
    }

    /// A tab started or stopped playing sound: its speaker shows at once, and goes SPEAKER_STAYS after the last one.
    pub(crate) fn sound(&mut self, tab: u32, playing: bool) -> wry::Result<()> {
        let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
        let t = &mut self.wins[w].tabs[i];
        if t.playing == playing {
            return Ok(());
        }
        t.playing = playing;
        t.sounds += 1;
        if !playing {
            let (proxy, sounds) = (self.s.proxy.clone(), t.sounds);
            std::thread::spawn(move || {
                std::thread::sleep(SPEAKER_STAYS);
                let _ = proxy.send_event(Msg::Quiet(tab, sounds));
            });
        } else if !t.speaker {
            t.speaker = true;
            self.wins[w].render_soon(&self.s);
        }
        Ok(())
    }

    /// SPEAKER_STAYS after a tab went quiet (`sounds`: its count then): hides its speaker unless it played again.
    pub(crate) fn quiet(&mut self, tab: u32, sounds: u32) -> wry::Result<()> {
        let Some((w, i)) = self.find_tab(tab) else { return Ok(()) };
        let t = &mut self.wins[w].tabs[i];
        if t.sounds != sounds || !t.speaker {
            return Ok(());
        }
        t.speaker = false;
        self.wins[w].render_soon(&self.s);
        Ok(())
    }
}

/// Mutes or unmutes a page. It keeps playing, just not out loud.
pub(crate) fn mute(view: &WebView, on: bool) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        // SAFETY: a COM call on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().cast::<ICoreWebView2_8>().and_then(|v| v.SetIsMuted(on)) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().set_is_muted(on);
    }
    #[cfg(target_os = "macos")]
    unsafe {
        use objc2::{msg_send, sel};
        use wry::WebViewExtMacOS;
        // WKWebView can only mute through a private method (_WKMediaMutedState: 0 none, 1 audio), so ask for it first.
        let view = view.webview();
        let has: bool = msg_send![&*view, respondsToSelector: sel!(_setPageMuted:)];
        if has {
            let () = msg_send![&*view, _setPageMuted: usize::from(on)];
        }
    }
}

/// Calls `changed` when the page starts or stops making sound, muted or not. The engine knows about all of it (Web
/// Audio, frames, sounds not in the page); macOS's doesn't say, so there MEDIA_JS reports what it can see.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_sound(view: &WebView, changed: impl Fn(bool) + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{IsDocumentPlayingAudioChangedEventHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_8};
        use windows::core::{BOOL, Interface};
        use wry::WebViewExtWindows;
        let Ok(webview) = view.webview().cast::<ICoreWebView2_8>() else { return };
        let handler = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |sender, _| {
            let mut playing = BOOL::default();
            if let Some(sender) = sender {
                // SAFETY: a COM call on the webview WebView2 handed us, on its UI thread.
                unsafe { sender.cast::<ICoreWebView2_8>()?.IsDocumentPlayingAudio(&mut playing)? };
            }
            changed(playing.as_bool());
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { webview.add_IsDocumentPlayingAudioChanged(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().connect_is_playing_audio_notify(move |v| changed(v.is_playing_audio()));
    }
}

/// WebView2's own record of what each site may do. It also holds the answers to the engine's own prompts, and a
/// private window's profile has a separate one that goes with it.
#[cfg(target_os = "windows")]
mod engine {
    use super::*;
    use webview2_com::{GetNonDefaultPermissionSettingsCompletedHandler, Microsoft::Web::WebView2::Win32::*, SetPermissionStateCompletedHandler, take_pwstr};
    use windows::core::{HSTRING, Interface, PWSTR};
    use wry::WebViewExtWindows;

    const KINDS: &[(&str, COREWEBVIEW2_PERMISSION_KIND)] = &[
        ("location", COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION),
        ("camera", COREWEBVIEW2_PERMISSION_KIND_CAMERA),
        ("microphone", COREWEBVIEW2_PERMISSION_KIND_MICROPHONE),
        ("notifications", COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS),
        ("clipboard", COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ),
    ];

    fn profile(view: &WebView) -> windows::core::Result<ICoreWebView2Profile4> {
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        unsafe { view.webview().cast::<ICoreWebView2_13>()?.Profile()?.cast() }
    }

    /// What `origin` is allowed or blocked. Nothing on a runtime too old to say (before 2023).
    pub fn read(view: &WebView, origin: String, done: impl FnOnce(BTreeMap<String, bool>) + 'static) {
        let Ok(profile) = profile(view) else { return done(BTreeMap::new()) };
        let handler = GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
            let mut found = BTreeMap::new();
            // SAFETY: COM calls on the list WebView2 handed us; take_pwstr frees the string.
            unsafe {
                let mut count = 0;
                if let Some(list) = &list {
                    list.Count(&mut count)?;
                }
                for setting in list.iter().flat_map(|list| (0..count).filter_map(|i| list.GetValueAtIndex(i).ok())) {
                    let (mut kind, mut state, mut site) = (Default::default(), Default::default(), PWSTR::null());
                    setting.PermissionKind(&mut kind)?;
                    setting.PermissionState(&mut state)?;
                    setting.PermissionOrigin(&mut site)?;
                    let site = take_pwstr(site);
                    if site.trim_end_matches('/') == origin.trim_end_matches('/')
                        && let Some((name, _)) = KINDS.iter().find(|k| k.1 == kind)
                    {
                        found.insert(name.to_string(), state == COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                    }
                }
            }
            done(found);
            Ok(())
        }));
        // SAFETY: a COM call on the webview's own profile; it calls the handler back on this thread.
        let _ = unsafe { profile.GetNonDefaultPermissionSettings(&handler) };
    }

    pub fn write(view: &WebView, origin: &str, kind: &str, allow: Option<bool>) {
        let Some((_, kind)) = KINDS.iter().find(|k| k.0 == kind) else { return };
        let state = match allow {
            Some(true) => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
            Some(false) => COREWEBVIEW2_PERMISSION_STATE_DENY,
            None => COREWEBVIEW2_PERMISSION_STATE_DEFAULT,
        };
        let done = SetPermissionStateCompletedHandler::create(Box::new(|result| result));
        // SAFETY: a COM call on the webview's own profile, on the UI thread that owns it.
        let result = profile(view).and_then(|p| unsafe { p.SetPermissionState(*kind, &HSTRING::from(origin), state, &done) });
        if let Err(e) = result {
            eprintln!("nook: could not change a site's permission: {e}");
        }
    }
}

/// macOS: what each tab's site may capture, for the engine to ask about (wry says only which tab's page wants it).
/// Without an answer the system asks; with no handler at all, wry lets every site use the camera and microphone.
#[cfg(target_os = "macos")]
pub(crate) mod capture {
    use std::{collections::HashMap, sync::Mutex};
    use wry::{PermissionKind, PermissionResponse};

    static TABS: Mutex<Option<HashMap<u32, [Option<bool>; 2]>>> = Mutex::new(None);

    pub fn set(tab: u32, camera: Option<bool>, microphone: Option<bool>) {
        TABS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(tab, [camera, microphone]);
    }

    pub fn answer(tab: u32, kind: PermissionKind) -> PermissionResponse {
        let [camera, microphone] = TABS.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|t| t.get(&tab).copied()).unwrap_or_default();
        let known = match kind { PermissionKind::Camera => camera, PermissionKind::Microphone => microphone, _ => None };
        match known {
            Some(true) => PermissionResponse::Allow,
            Some(false) => PermissionResponse::Deny,
            None => PermissionResponse::Default,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn muted_tabs_and_sites() {
        let mut all = Permissions::new();
        let mut tab = Tab::new(1, "");
        let (here, elsewhere) = ("https://music.example.com/a", "https://example.org/");
        assert!(!tab.silent(&all, here));
        set_permission(&mut all, here, "sound", Some(false));
        assert!(tab.silent(&all, here) && !tab.silent(&all, elsewhere), "with its site");
        tab.loud = store::origin(here);
        assert!(!tab.silent(&all, here), "unmuted by hand");
        set_permission(&mut all, elsewhere, "sound", Some(false));
        assert!(tab.silent(&all, elsewhere), "which counts for that site only");
        tab.muted = true;
        assert!(tab.silent(&all, here) && tab.silent(&Permissions::new(), "nook://newtab"), "a muted tab stays muted anywhere");
    }
}
