//! Code that differs per OS: focus, docked DevTools, rounded menus on Windows, Show in folder, the macOS
//! menu bar, Linux permission prompts, and the single-instance socket.

use crate::*;

/// Windows: clips the overlay's window to rounded rectangles (`panels`: logical x, y, width, height), or back to
/// square for the peek sidebar (none). Must match the menu's border-radius in toolbar.html.
#[cfg(target_os = "windows")]
pub(crate) fn round_corners(view: &WebView, panels: &[(u32, u32, u32, u32)], scale: f64) {
    use windows::Win32::{Foundation::HWND, Graphics::Gdi::{CombineRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, RGN_OR}};
    use wry::WebViewExtWindows;
    let mut hwnd = HWND::default();
    let px = |v: u32| (v as f64 * scale).round() as i32;
    // SAFETY: Win32 calls on the window wry made to hold this webview; once set, Windows owns the region.
    unsafe {
        if view.controller().ParentWindow(&mut hwnd).is_err() {
            return;
        }
        let mut region = None;
        for &(x, y, w, h) in panels {
            let r = CreateRoundRectRgn(px(x), px(y), px(x + w) + 1, px(y + h) + 1, px(MENU_RADIUS * 2), px(MENU_RADIUS * 2));
            match region {
                None => region = Some(r),
                Some(all) => {
                    CombineRgn(Some(all), Some(all), Some(r), RGN_OR);
                    let _ = DeleteObject(r.into());
                }
            }
        }
        SetWindowRgn(hwnd, region, true);
    }
}

/// Whether this is the window you're using. On Windows tao's is_focused turns false as soon as a page (a
/// WebView2 child window) takes the keyboard, which dropped every shortcut typed in a page; ask for the
/// foreground window instead.
pub(crate) fn in_use(window: &Window) -> bool {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        // SAFETY: a plain Win32 query with no arguments.
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize == window.hwnd()
    }
    #[cfg(not(target_os = "windows"))]
    window.is_focused()
}

/// Windows: tells WebView2 a hidden tab may give memory back (it trims caches and collects garbage sooner), and
/// an active one may not. Runtimes older than this API (2023) just ignore it. Other engines manage this themselves.
pub(crate) fn set_background(view: &WebView, background: bool) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        let level = if background { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL };
        // SAFETY: COM calls on the webview's own controller, on the UI thread that owns it.
        let _ = unsafe { view.controller().CoreWebView2().and_then(|core| core.cast::<ICoreWebView2_19>()).and_then(|core| core.SetMemoryUsageTargetLevel(level)) };
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (view, background);
}

/// Windows: puts `view` just under `top` among the window's webviews, leaving `top` where it is.
#[cfg(target_os = "windows")]
pub(crate) fn stack_under(view: &WebView, top: &WebView) {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos}};
    use wry::WebViewExtWindows;
    let (mut below, mut above) = (HWND::default(), HWND::default());
    // SAFETY: Win32 calls on the windows wry made to hold these two webviews, siblings in Nook's window.
    unsafe {
        if view.controller().ParentWindow(&mut below).is_ok() && top.controller().ParentWindow(&mut above).is_ok() {
            // "Insert after" `above` in the z-order: just beneath it.
            let _ = SetWindowPos(below, Some(above), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
}

/// Windows: the link bubble in a page's bottom-left corner, showing where a link under the pointer goes.
/// WebView2 has it built in, but wry turns it off.
#[cfg(target_os = "windows")]
pub(crate) fn status_bubble(view: &WebView) {
    use wry::WebViewExtWindows;
    // SAFETY: COM calls on the webview's own controller, on the UI thread that owns it.
    let _ = unsafe { view.controller().CoreWebView2().and_then(|core| core.Settings()).and_then(|settings| settings.SetIsStatusBarEnabled(true)) };
}

/// Clears cookies and site data and/or the cache for the whole (shared) profile, from the last `secs` seconds
/// (0 = all time). macOS clears everything either way.
pub(crate) fn clear_site_data(view: &WebView, cookies: bool, cache: bool, secs: u64) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{ClearBrowsingDataCompletedHandler, Microsoft::Web::WebView2::Win32::*};
        use windows::core::Interface;
        use wry::WebViewExtWindows;
        let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(0);
        if cookies {
            kinds.0 |= COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0;
        }
        if cache {
            kinds.0 |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
        }
        let done = ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(())));
        let now = store::now_secs() as f64;
        // SAFETY: COM calls on the webview's own profile, on the UI thread that owns it.
        let _ = unsafe {
            view.webview().cast::<ICoreWebView2_13>().and_then(|v| v.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile2>()).and_then(|p| {
                if secs == 0 { p.ClearBrowsingData(kinds, &done) } else { p.ClearBrowsingDataInTimeRange(kinds, now - secs as f64, now + 60.0, &done) }
            })
        };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{WebContextExt, WebViewExt, WebsiteDataManagerExtManual, WebsiteDataTypes};
        use wry::WebViewExtUnix;
        let caches = WebsiteDataTypes::MEMORY_CACHE | WebsiteDataTypes::DISK_CACHE;
        let mut types = WebsiteDataTypes::empty();
        if cookies {
            types |= WebsiteDataTypes::ALL - caches;
        }
        if cache {
            types |= caches;
        }
        if let Some(manager) = view.webview().context().and_then(|c| c.website_data_manager()) {
            manager.clear(types, webkit2gtk::glib::TimeSpan::from_seconds(secs as i64), None::<&webkit2gtk::gio::Cancellable>, |_| {});
        }
    }
    #[cfg(target_os = "macos")]
    {
        // shortcut: WKWebView can clear by type and time too, but wry only offers "everything"; wire it up if asked.
        let _ = (cookies, cache, secs);
        let _ = view.clear_all_browsing_data();
    }
}

/// Windows: adds "DNT: 1" to every request `view` makes (the setting's script sets navigator.doNotTrack).
#[cfg(target_os = "windows")]
pub(crate) fn do_not_track(view: &WebView) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler};
    use windows::core::w;
    use wry::WebViewExtWindows;
    let handler = WebResourceRequestedEventHandler::create(Box::new(|_, args| {
        // SAFETY: COM calls on the request WebView2 handed us.
        if let Some(args) = args {
            unsafe { args.Request()?.Headers()?.SetHeader(w!("DNT"), w!("1"))? };
        }
        Ok(())
    }));
    let (webview, mut token) = (view.webview(), Default::default());
    // SAFETY: COM calls on a live webview. The "*" filter is also added for ad blocking; adding it twice is fine.
    let _ = unsafe {
        webview.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).and_then(|_| webview.add_WebResourceRequested(&handler, &mut token))
    };
}

/// A picture of what `view` shows, for the sidebar's tab previews: `done` gets it as a data: URL. Windows hands
/// back the full-size JPEG (toolbar.html shrinks it); Linux shrinks it here. macOS: none yet (WKWebView's
/// takeSnapshot needs more AppKit than Nook pulls in), so its previews have no picture.
pub(crate) fn snapshot(view: &WebView, done: impl FnOnce(String) + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::*};
        use windows::Win32::{Foundation::HGLOBAL, System::Com::{STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET, StructuredStorage::CreateStreamOnHGlobal}};
        use wry::WebViewExtWindows;
        // SAFETY: COM calls on the webview's own controller and a stream Nook made, on the UI thread, where
        // WebView2 also calls the handler back; `bytes` is as long as the read asks for.
        unsafe {
            let (Ok(core), Ok(stream)) = (view.controller().CoreWebView2(), CreateStreamOnHGlobal(HGLOBAL::default(), true)) else { return };
            let back = stream.clone();
            let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                result?;
                let mut stat = STATSTG::default();
                back.Stat(&mut stat, STATFLAG_NONAME)?;
                back.Seek(0, STREAM_SEEK_SET, None)?;
                let mut bytes = vec![0u8; stat.cbSize as usize];
                let mut read = 0;
                back.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut read)).ok()?;
                bytes.truncate(read as usize);
                done(format!("data:image/jpeg;base64,{}", store::base64(&bytes)));
                Ok(())
            }));
            let _ = core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &handler);
        }
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt, gio};
        use wry::WebViewExtUnix;
        view.webview().snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, None::<&gio::Cancellable>, move |result| {
            let Some(image) = result.ok().and_then(|s| cairo::ImageSurface::try_from(s).ok()).filter(|i| i.width() > 0) else { return };
            // 448px wide: the preview is 224 CSS px, at up to 2x.
            let k = (448.0 / image.width() as f64).min(1.0);
            let Ok(small) = cairo::ImageSurface::create(cairo::Format::Rgb24, (image.width() as f64 * k) as i32, (image.height() as f64 * k) as i32) else { return };
            let mut png = Vec::new();
            let painted = cairo::Context::new(&small).and_then(|cr| {
                cr.scale(k, k);
                cr.set_source_surface(&image, 0.0, 0.0)?;
                cr.paint()
            });
            if painted.is_ok() && small.write_to_png(&mut png).is_ok() {
                done(format!("data:image/png;base64,{}", store::base64(&png)));
            }
        });
    }
    #[cfg(target_os = "macos")]
    let _ = (view, done);
}

/// Windows: freezes a hidden tab, like Edge's sleeping tabs. Its timers stop and Windows can reuse its memory, but
/// the page stays put, and showing the tab resumes it. WebView2 refuses pages that play sound or hold a connection
/// open. Other engines have no such call.
pub(crate) fn suspend(view: &WebView) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{Microsoft::Web::WebView2::Win32::*, TrySuspendCompletedHandler};
        use windows::core::{BOOL, Interface};
        use wry::WebViewExtWindows;
        // SAFETY: COM calls on the webview's own controller, on the UI thread that owns it.
        let _ = unsafe {
            view.controller().CoreWebView2().and_then(|core| core.cast::<ICoreWebView2_3>()).and_then(|core| {
                let mut suspended = BOOL(0);
                core.IsSuspended(&mut suspended)?;
                if suspended.as_bool() {
                    return Ok(());
                }
                core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))
            })
        };
    }
    #[cfg(not(target_os = "windows"))]
    let _ = view;
}

/// Opens DevTools docked inside the tab, where the engine can: WebKitGTK and WKWebView dock it, while
/// WebView2 has no API for that and always opens its own window.
pub(crate) fn open_devtools(view: &WebView) {
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{WebInspectorExt, WebViewExt};
        use wry::WebViewExtUnix;
        if let Some(inspector) = view.webview().inspector() {
            inspector.show();
            inspector.attach();
        }
    }
    #[cfg(target_os = "macos")]
    unsafe {
        use objc2::{msg_send, rc::Retained, runtime::AnyObject};
        use wry::WebViewExtMacOS;
        // WKWebView's private inspector, the same one wry's open_devtools shows (_WKInspector).
        let inspector: Option<Retained<AnyObject>> = msg_send![&*view.webview(), _inspector];
        if let Some(inspector) = inspector {
            let () = msg_send![&inspector, show];
            let () = msg_send![&inspector, attach];
        }
    }
    #[cfg(windows)]
    view.open_devtools();
}

/// Shows a finished download in the system file manager.
pub(crate) fn reveal(path: &std::path::Path) {
    use std::process::Command;
    #[cfg(target_os = "windows")]
    let result = {
        use std::os::windows::process::CommandExt;
        Command::new("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn()
    };
    #[cfg(target_os = "macos")]
    let result = Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let result = Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn();
    if let Err(e) = result {
        eprintln!("nook: could not show {}: {e}", path.display());
    }
}

/// Opens a file in its default app, or a folder in the file manager. Windows still asks before running a
/// program from the web (its downloads carry the internet zone mark).
pub(crate) fn open_path(dir: &std::path::Path) {
    let opener = if cfg!(target_os = "windows") { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(opener).arg(dir).spawn() {
        eprintln!("nook: could not open {}: {e}", dir.display());
    }
}

/// Linux: WebKitGTK denies camera, microphone and location requests unless the app asks the user, so Nook
/// asks in a prompt under the address bar. (WebView2 and WebKit on macOS show their own prompts.)
#[cfg(target_os = "linux")]
pub(crate) mod permissions {
    use super::Msg;
    use std::{cell::RefCell, collections::HashMap};
    use webkit2gtk::{
        GeolocationPermissionRequest, NotificationPermissionRequest, PermissionRequest, PermissionRequestExt, UserMediaPermissionRequest,
        UserMediaPermissionRequestExt, WebViewExt,
    };
    use wry::WebViewExtUnix;
    use tao::event_loop::EventLoopProxy;
    use webkit2gtk::glib::prelude::*;

    thread_local! {
        static PENDING: RefCell<(u32, HashMap<u32, PermissionRequest>)> = RefCell::new((0, HashMap::new()));
    }

    pub fn watch(view: &wry::WebView, tab: u32, proxy: EventLoopProxy<Msg>) {
        view.webview().connect_permission_request(move |_, request| {
            let what = if let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() {
                match (media.is_for_audio_device(), media.is_for_video_device()) {
                    (true, true) => "camera and microphone",
                    (false, true) => "camera",
                    (true, false) => "microphone",
                    (false, false) => "screen",
                }
            } else if request.is::<GeolocationPermissionRequest>() {
                "location"
            } else if request.is::<NotificationPermissionRequest>() {
                "notifications"
            } else {
                return false; // anything else: WebKitGTK's default
            };
            let id = PENDING.with(|p| {
                let mut p = p.borrow_mut();
                p.0 += 1;
                let id = p.0;
                p.1.insert(id, request.clone());
                id
            });
            let _ = proxy.send_event(Msg::Permission(tab, id, what));
            true
        });
    }

    pub fn answer(id: u32, allow: bool) {
        if let Some(request) = PENDING.with(|p| p.borrow_mut().1.remove(&id)) {
            if allow { request.allow() } else { request.deny() }
        }
    }
}

/// Linux and macOS: a socket in the config folder that a running Nook listens on. Only the user can reach it
/// (the folder isn't writable by others), and links still go through open_links' scheme check.
// shortcut: Windows has no handoff yet (std has no named pipes); a second launch there opens a second Nook.
#[cfg(unix)]
pub(crate) mod single {
    use super::Msg;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    /// Sends the links (one per line) to a running Nook. False when none is running.
    pub fn hand_off(path: &Path, links: impl Iterator<Item = String>) -> bool {
        let Ok(mut stream) = UnixStream::connect(path) else { return false };
        links.for_each(|l| drop(writeln!(stream, "{l}")));
        true
    }

    pub fn listen(path: PathBuf, proxy: tao::event_loop::EventLoopProxy<Msg>) {
        let _ = std::fs::remove_file(&path); // left over from a Nook that crashed
        let listener = match path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| UnixListener::bind(&path)) {
            Ok(l) => l,
            Err(e) => return eprintln!("nook: can't take links from other launches: {e}"),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let links = BufReader::new(stream).lines().map_while(Result::ok).take(100).collect();
                if proxy.send_event(Msg::Links(links)).is_err() {
                    break;
                }
            }
        });
    }
}

/// macOS sends Cmd+C/V/X/A/Z and Cmd+Q to the menu bar, not the page, so without one they do nothing.
/// The other shortcuts aren't in it: they fall through to SHORTCUTS_JS like on the other systems.
#[cfg(target_os = "macos")]
pub(crate) fn mac_menu() {
    use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, sel};
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
    use objc2_foundation::NSString;
    let mtm = MainThreadMarker::new().expect("menu is built on the main thread");
    let item = |title: &str, action, key: &str| unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(action), &NSString::from_str(key))
    };
    let submenu = |title: &str, items: &[Retained<NSMenuItem>]| {
        let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(title));
        items.iter().for_each(|i| menu.addItem(i));
        let holder = NSMenuItem::new(mtm);
        holder.setSubmenu(Some(&menu));
        holder
    };
    let bar = NSMenu::new(mtm);
    // The first menu is always shown under the app's name, whatever its title.
    bar.addItem(&submenu("Nook", &[item("Hide Nook", sel!(hide:), "h"), item("Quit Nook", sel!(terminate:), "q")]));
    let edit = [
        item("Undo", sel!(undo:), "z"),
        item("Redo", sel!(redo:), "Z"), // uppercase key = Shift+Cmd+Z
        item("Cut", sel!(cut:), "x"),
        item("Copy", sel!(copy:), "c"),
        item("Paste", sel!(paste:), "v"),
        item("Select All", sel!(selectAll:), "a"),
    ];
    bar.addItem(&submenu("Edit", &edit));
    bar.addItem(&submenu("Window", &[item("Minimize", sel!(performMiniaturize:), "m")]));
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&bar));
}
