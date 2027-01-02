// Release builds on Windows: no console window next to the browser. Debug builds keep it for error output.
#![recursion_limit = "256"] // Settings::to_json's json! has more keys than the default allows
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
/// What build.rs made of a file, packed.
macro_rules! packed {
    ($path:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $path, ".z"))
    };
}
/// A page (src/ui, src/pages, with its CSS and JavaScript in it) or a style sheet: a String.
macro_rules! page {
    ($path:literal) => {
        crate::pages::unpack(packed!($path))
    };
}
macro_rules! script {
    ($path:literal) => {
        crate::scripts::Script(packed!($path))
    };
}

#[macro_use]
mod json;

mod actions;
mod adblock;
mod app;
mod apps;
mod bookmarks;
#[cfg(target_os = "windows")]
mod capture;
mod default;
mod dialogs;
mod downloads;
mod extensions;
mod filters;
mod heavy;
mod import;
mod keys;
mod mcp;
mod menus;
mod packs;
mod pages;
mod passwords;
mod picks;
mod platform;
#[cfg(target_os = "windows")]
mod profile;
mod scripts;
mod secure;
#[cfg(target_os = "windows")]
mod setup;
mod shields;
mod site;
mod spaces;
mod split;
mod sqlite;
mod start;
mod store;
mod suggest;
mod tear;
mod tor;
mod translate;
mod update;
mod window;

// Every module starts with `use crate::*;`, so these make their items visible to each other.
use actions::*;
use app::*;
use downloads::*;
use menus::*;
use pages::*;
use picks::*;
use platform::*;
use scripts::*;
use window::*;

use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use store::Settings;
use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    window::{Icon, Theme, Window, WindowBuilder, WindowId},
};
use wry::{
    NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    dpi::{LogicalPosition, LogicalSize},
};

/// Runs `work` beside everything else. Nook's only way to: each kind of work given to std's own spawn is another copy of it.
pub(crate) fn spawn(work: impl FnOnce() + Send + 'static) {
    fn start(work: Box<dyn FnOnce() + Send>) {
        std::thread::spawn(work);
    }
    start(Box::new(work));
}

fn main() -> wry::Result<()> {
    // On WSLg, WebKitGTK's DMA-BUF renderer kills the Wayland connection ("Error 71 (Protocol error)").
    // Turn it off rather than switching to X11: WSLg's X11 mode misplaces windows without an OS title bar
    // (maximize doesn't move them, clicks land offset). Set the variable yourself to override.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WSL_DISTRO_NAME").is_some() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: runs first in main, before GTK or any other thread starts.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }

    if std::env::args().nth(1).as_deref() == Some("mcp") {
        mcp::run();
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    setup::run()?;

    // After an update: let the old Nook (and its web engine) finish closing before taking over its profile.
    // shortcut: a fixed wait, not waiting on its process; enough for WebView2's shutdown in practice.
    let relaunched = std::env::args().nth(1).as_deref() == Some(update::RELAUNCHED);
    if relaunched {
        std::thread::sleep(Duration::from_secs(2));
    }
    update::cleanup();

    // One Nook at a time per profile: a second launch (say, a link clicked in another app) hands its links over.
    let links: Vec<String> = std::env::args().skip(1).map(link).collect();
    let socket = store::file("nook.sock");
    if !relaunched && socket.as_deref().is_some_and(|path| single::hand_off(path, &links)) {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    if let Some(dir) = store::config_dir() {
        profile::arrive(&dir);
    }
    #[cfg(target_os = "windows")]
    one_taskbar_button();
    let event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    #[cfg(target_os = "macos")]
    mac_menu();
    let proxy = event_loop.create_proxy();
    // A new profile gets the welcome page (import, search engine) instead of the start page, once.
    let first_run = store::file("settings.json").is_some_and(|p| !p.exists());
    let settings = Settings::saved();
    adblock::configure(&settings);
    // Linux: JavaScriptCore reads its options from the environment, and the engine's page processes inherit it.
    #[cfg(target_os = "linux")]
    if !settings.js_optimize {
        // SAFETY: no other thread has started yet to read the environment at the same time.
        unsafe { std::env::set_var("JSC_useJIT", "false") };
    }
    downloads::configure(&settings);
    let _ = STARTUP.set(settings.clone());
    let told = proxy.clone();
    tor::start(&settings, move || drop(told.send_event(Msg::Tor)));
    // Cookies, cache and site data live next to settings.json (on Windows that's %APPDATA%, which
    // is writable even when Nook is installed in Program Files).
    let context = WebContext::new(store::web_dir());
    let mut marks = store::saved_list("bookmarks.json");
    bookmarks::tidy(&mut marks);
    let s = Shared {
        proxy: proxy.clone(),
        settings,
        downloads: Download::load(),
        bookmarks: marks,
        vault: passwords::Vault::new(),
        locale: String::new(),
        closed: Vec::new(),
        heavy: heavy::Heavy::default(),
        extensions: extensions::Extensions::load(),
        private_permissions: store::Permissions::new(),
        private_zooms: Default::default(),
        next_tab: 0,
        keys_changed: false,
        reduce_motion: false,
        last_new_window: None,
        context,
    };
    Download::save(&s.downloads); // marks downloads cut off by the last quit as failed in the file too
    // Before any tab loads, so the first pages get the lists too (WebKit loads its cached copy in a few ms).
    if let Some(dir) = store::config_dir() {
        let ready = proxy.clone();
        adblock::start(&dir.join("adblock"), Box::new(move || drop(ready.send_event(Msg::AdblockReady))));
    }
    passwords::load(proxy.clone());
    let mut app = App { wins: Vec::new(), s, saved: String::new(), saving: false, titles: Vec::new(), pw_sent: None, pw_user: None, pw_offer: None, open_sites: Vec::new(), bookmarks_before: None, #[cfg(target_os = "windows")] profile: None, tearing: None, #[cfg(target_os = "windows")] started: Instant::now() };
    // Started for an app, Nook shows only that; your tabs come once you open Nook (App::normal).
    let as_app = links.iter().any(|l| l.starts_with(apps::ARG));
    let restored = if as_app { Vec::new() } else { restore(&mut app.s, relaunched) };
    let welcome = first_run && restored.is_empty() && !as_app;
    if restored.is_empty() && !as_app {
        app.new_window(&event_loop, false, Saved::default())?;
    }
    for saved in restored {
        app.new_window(&event_loop, false, saved)?;
    }
    if welcome {
        app.s.save_settings();
        if let Some(view) = app.wins.first().and_then(|w| w.active_view()) {
            view.load_url(&page("welcome"))?;
        }
    }
    if as_app { app.handle(Msg::Links(links), &event_loop)? } else { app.open_links(links)? }
    if let Some(path) = socket {
        single::listen(path, proxy.clone());
    }
    let tick = proxy.clone();
    crate::spawn(move || {
        // Sleep first: at startup the toolbar isn't loaded yet to run fetchLists (its "ready" asks instead).
        loop {
            std::thread::sleep(Duration::from_secs(60));
            if tick.send_event(Msg::Tick).is_err() {
                break;
            }
        }
    });

    event_loop.run(move |event, target, control_flow| {
        *control_flow = ControlFlow::Wait;
        // Not after these two, or it would go on forever.
        let settled = matches!(event, Event::UserEvent(Msg::Draw(_) | Msg::Save));
        let result = match event {
            Event::WindowEvent { window_id, event: WindowEvent::Resized(_), .. } => {
                app.win_index(window_id).map_or(Ok(()), |w| app.wins[w].resized())
            }
            #[cfg(target_os = "windows")]
            Event::WindowEvent { window_id, event: WindowEvent::Focused(true), .. } => {
                app.win_index(window_id).map_or(Ok(()), |w| app.wins[w].take_keys())
            }
            Event::WindowEvent { window_id, event: WindowEvent::CloseRequested, .. } => {
                if let Some(w) = app.win_index(window_id) {
                    app.close_window(w);
                }
                Ok(())
            }
            // macOS hands links to the running app as an event rather than as arguments.
            Event::Opened { urls } => app.handle(Msg::Links(urls.into_iter().map(|u| u.to_string()).collect()), target),
            Event::UserEvent(msg) => app.handle(msg, target),
            _ => return,
        };
        if let Err(e) = result.and_then(|_| app.wins.iter_mut().try_for_each(Win::show_dialogs)) {
            eprintln!("nook: {e}");
        }
        if !settled {
            app.save_soon();
        }
        app.forget_closed();
        if app.wins.is_empty() {
            tor::stop();
            *control_flow = ControlFlow::Exit;
        }
    });
}
