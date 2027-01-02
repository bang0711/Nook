//! Code that differs per OS: focus, docked DevTools, rounded menus on Windows, Show in folder, the macOS
//! menu bar, Linux permission prompts, and the single-instance socket.

use crate::*;

/// What Windows knows Nook's windows and shortcuts by.
#[cfg(target_os = "windows")]
pub(crate) const APP_ID: &str = "app.nook.browser";

/// Tells the taskbar these windows are the app its shortcuts are for (setup.rs), so they
/// stack on one button, the pinned one, however Nook was started: by a link, or by its own update. Before any window opens.
#[cfg(target_os = "windows")]
pub(crate) fn one_taskbar_button() {
    // SAFETY: a constant, 0-terminated text. A failure only leaves the button Windows picks.
    let _ = unsafe { windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(&windows::core::HSTRING::from(APP_ID)) };
}

/// Windows: clips the overlay's window to rounded rectangles (`panels`: logical x, y, width, height), or back to
/// square for the peek sidebar (none). Must match the menu's border-radius in toolbar.css.
#[cfg(target_os = "windows")]
pub(crate) fn round_corners<'a>(view: impl Into<Option<&'a WebView>>, panels: &[(u32, u32, u32, u32)], scale: f64) {
    clip(view, &[], panels, scale);
}

/// Windows: rounds the corners of a page's own window, so they're round before the page has drawn anything. CORNERS_JS
/// then draws them smooth on top (this cut has hard edges, just outside its curve). Only when the size changed: it's
/// called for every frame of the sidebar's animation.
#[cfg(target_os = "windows")]
pub(crate) fn round_page(view: &WebView, bounds: &Rect, scale: f64) {
    use windows::Win32::{Foundation::{HWND, RECT}, Graphics::Gdi::GetWindowRgnBox};
    use wry::WebViewExtWindows;
    let (mut hwnd, mut now) = (HWND::default(), RECT::default());
    let size = bounds.size.to_logical::<u32>(scale);
    let px = |v: u32| (v as f64 * scale).round() as i32;
    // SAFETY: Win32 calls on the window wry made to hold this webview.
    unsafe {
        if view.controller().ParentWindow(&mut hwnd).is_ok() {
            GetWindowRgnBox(hwnd, &mut now);
        }
    }
    if (now.right, now.bottom) != (px(size.width), px(size.height)) {
        round_corners(view, &[(0, 0, size.width, size.height)], scale);
    }
}

/// Clips the overlay to some square panels (the peek sidebar) and some rounded ones (menus); none: no clip.
#[cfg(target_os = "windows")]
pub(crate) fn clip<'a>(view: impl Into<Option<&'a WebView>>, square: &[(u32, u32, u32, u32)], panels: &[(u32, u32, u32, u32)], scale: f64) {
    use windows::Win32::{Foundation::HWND, Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, RGN_OR}};
    use wry::WebViewExtWindows;
    let Some(view) = view.into() else { return };
    let mut hwnd = HWND::default();
    let px = |v: u32| (v as f64 * scale).round() as i32;
    // SAFETY: Win32 calls on the window wry made to hold this webview; once set, Windows owns the region.
    unsafe {
        if view.controller().ParentWindow(&mut hwnd).is_err() {
            return;
        }
        let mut region = None;
        let squares = square.iter().map(|&(x, y, w, h)| CreateRectRgn(px(x), px(y), px(x + w), px(y + h)));
        let rounded = panels.iter().map(|&(x, y, w, h)| CreateRoundRectRgn(px(x), px(y), px(x + w) + 1, px(y + h) + 1, px(MENU_RADIUS * 2), px(MENU_RADIUS * 2)));
        for r in squares.chain(rounded) {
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

/// Windows: calls `done` once `view`, just made visible, has something to show: two frames on, plus a moment for its
/// pictures. Through DevTools' evaluate because it waits for a promise, which ExecuteScript doesn't.
pub(crate) fn when_drawn(view: &WebView, done: impl FnOnce() + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        use windows::core::w;
        use wry::WebViewExtWindows;
        let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, _| {
            result.map(|_| done()) // an error: it moved on to another page before it drew
        }));
        let wait = w!(r#"{"awaitPromise":true,"expression":"new Promise((r) => { const go = () => requestAnimationFrame(location.href === 'about:blank' || !document.body ? go : () => requestAnimationFrame(() => setTimeout(r, 30))); go(); })"}"#);
        // SAFETY: a COM call on a live webview, on the UI thread, where WebView2 also calls the handler back.
        let _ = unsafe { view.webview().CallDevToolsProtocolMethod(w!("Runtime.evaluate"), wait, &handler) };
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (view, done);
}

/// Puts the page's video in a small window over everything, or back (PIP_JS). As if you had clicked in the page: browsers
/// only allow it then. Windows only: WebKitGTK has no such window, and wry's WKWebView doesn't turn it on.
pub(crate) fn pip(view: &WebView) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
        use windows::core::{HSTRING, w};
        use wry::WebViewExtWindows;
        let ask = HSTRING::from(json!({ "expression": String::from(PIP_JS), "userGesture": true }).to_string());
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
        // SAFETY: a COM call on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().CallDevToolsProtocolMethod(w!("Runtime.evaluate"), &ask, &done) };
    }
    #[cfg(not(target_os = "windows"))]
    let _ = view;
}

/// `open` runs before a page opens, with its address and whether a form is being sent there; false keeps it from opening. Not for
/// what wry's own handler, which runs first and can't tell forms, has stopped already.
#[cfg(target_os = "windows")]
pub(crate) fn before_page(view: &WebView, open: impl Fn(String, bool) -> bool + 'static) {
    use webview2_com::{NavigationStartingEventHandler, take_pwstr};
    use windows::core::{BOOL, PWSTR, w};
    use wry::WebViewExtWindows;
    let handler = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let (mut url, mut stopped, mut form) = (PWSTR::null(), BOOL(0), BOOL(0));
        // SAFETY: COM calls on the event WebView2 is raising, on its thread; `take_pwstr` frees the string.
        unsafe {
            args.Cancel(&mut stopped)?;
            args.Uri(&mut url)?;
            args.RequestHeaders()?.Contains(w!("Content-Type"), &mut form)?; // only something sent has one
            let url = take_pwstr(url);
            if !stopped.as_bool() && !open(url, form.as_bool()) {
                args.SetCancel(true)?;
            }
        }
        Ok(())
    }));
    // SAFETY: a COM call on a live webview.
    let _ = unsafe { view.webview().add_NavigationStarting(&handler, &mut Default::default()) };
}

/// Tells `changed` when the tab sets off for a page (true), which is before the site answers, and when it's done with
/// it or gave up (false). wry only says when the answer comes in.
/// shortcut: not on macOS, where wry has no such moment and says nothing when a site can't be reached: observe WKWebView's "loading" (KVO) if the button should change sooner there.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_loading(view: &WebView, changed: impl Fn(bool) + 'static) {
    #[cfg(target_os = "windows")]
    {
        use std::{cell::Cell, rc::Rc};
        use webview2_com::{NavigationCompletedEventHandler, NavigationStartingEventHandler};
        use wry::WebViewExtWindows;
        // Leaving for another page ends the one before, sometimes after the new one started: only the last counts.
        let (changed, last) = (Rc::new(changed), Rc::new(Cell::new(0)));
        let (changed2, last2) = (changed.clone(), last.clone());
        let starting = NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let mut id = 0;
            // SAFETY: reads a number from the event WebView2 is raising, on its thread.
            args.map_or(Ok(()), |a| unsafe { a.NavigationId(&mut id) })?;
            if last.replace(id) != id {
                changed(true); // once, not again for its redirects
            }
            Ok(())
        }));
        let completed = NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let mut id = 0;
            // SAFETY: as above.
            args.map_or(Ok(()), |a| unsafe { a.NavigationId(&mut id) })?;
            if last2.get() == id {
                changed2(false);
            }
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        unsafe {
            let _ = view.webview().add_NavigationStarting(&starting, &mut token);
            let _ = view.webview().add_NavigationCompleted(&completed, &mut token);
        }
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{LoadEvent, WebViewExt};
        use wry::WebViewExtUnix;
        view.webview().connect_load_changed(move |_, event| match event {
            LoadEvent::Started => changed(true),
            LoadEvent::Finished => changed(false), // also when it failed
            _ => {}
        });
    }
}

/// Shows Nook's own page (pages/failed.html) when a site can't be reached, at that site's address, so reload and Back
/// work. Certificate errors stay the engine's: its page has the way on.
/// shortcut: not on macOS, where wry keeps the moment to itself: the tab stays as it was. Take over the WKNavigationDelegate's didFailProvisionalNavigation if someone needs it.
#[cfg(not(target_os = "macos"))]
pub(crate) fn show_failed(view: &WebView) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{Microsoft::Web::WebView2::Win32::*, NavigationCompletedEventHandler, take_pwstr};
        use wry::WebViewExtWindows;
        let handler = NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
            let (Some(sender), Some(args)) = (sender, args) else { return Ok(()) };
            let (mut ok, mut status) = (windows::core::BOOL::default(), COREWEBVIEW2_WEB_ERROR_STATUS::default());
            let mut url = windows::core::PWSTR::null();
            // SAFETY: reads from the event WebView2 is raising and the webview it is about, on its thread.
            unsafe {
                args.IsSuccess(&mut ok)?;
                args.WebErrorStatus(&mut status)?;
                let why = match status {
                    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "name",
                    COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "slow",
                    COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "offline",
                    COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE | COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET => "down",
                    COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN if STARTUP.get().is_some_and(|s| s.proxy_url().is_some()) => "down", // the proxy is
                    _ => return Ok(()),
                };
                if ok.as_bool() {
                    return Ok(());
                }
                sender.Source(&mut url)?;
                // Only into the engine's own error page: a site can answer with an error and a page of its own. And once: writing
                // it ends the page before, which comes here again as an aborted one.
                // That page allows no scripts of its own, so this one's runs from here.
                let page = failed_page(&take_pwstr(url), why);
                let (html, rest) = page.split_once("<script>").unwrap_or((&page, ""));
                let script = format!("if (location.protocol === 'chrome-error:' && !window.__nookFailed) {{ window.__nookFailed = true; document.open(); document.write({}); document.close(); (() => {{ {} }})(); }}", json!(html), rest.split("</script>").next().unwrap_or(""));
                sender.ExecuteScript(&windows::core::HSTRING::from(script), None)
            }
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().add_NavigationCompleted(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{NetworkError, WebViewExt, gio};
        use wry::WebViewExtUnix;
        view.webview().connect_load_failed(|view, _, url, error| {
            let why = match error.kind::<gio::IOErrorEnum>() {
                _ if error.is::<gio::ResolverError>() => "name",
                _ if error.matches(NetworkError::Transport) => "down",
                Some(gio::IOErrorEnum::HostNotFound) => "name",
                Some(gio::IOErrorEnum::TimedOut) => "slow",
                Some(gio::IOErrorEnum::NetworkUnreachable) => "offline",
                Some(gio::IOErrorEnum::HostUnreachable | gio::IOErrorEnum::ConnectionRefused | gio::IOErrorEnum::BrokenPipe | gio::IOErrorEnum::PartialInput) => "down",
                _ => return false, // stopped, or a download, or the engine knows better
            };
            view.load_alternate_html(&failed_page(url, why), url, None);
            true
        });
    }
}

/// Gives `got` the text on the clipboard, "" when there's none.
pub(crate) fn clipboard(got: impl FnOnce(String) + 'static) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::{Foundation::HGLOBAL, System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Memory::{GlobalLock, GlobalSize, GlobalUnlock}}};
        const CF_UNICODETEXT: u32 = 13;
        let mut text = String::new();
        // SAFETY: the memory is the clipboard's, valid until it's closed; the read stops at its end or its first zero.
        unsafe {
            if OpenClipboard(None).is_ok() {
                if let Ok(data) = GetClipboardData(CF_UNICODETEXT) {
                    let memory = HGLOBAL(data.0);
                    let start = GlobalLock(memory).cast::<u16>();
                    if !start.is_null() {
                        let all = std::slice::from_raw_parts(start, GlobalSize(memory) / 2);
                        text = String::from_utf16_lossy(all.split(|c| *c == 0).next().unwrap_or_default());
                        let _ = GlobalUnlock(memory);
                    }
                }
                let _ = CloseClipboard();
            }
        }
        got(text);
    }
    #[cfg(target_os = "linux")]
    gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD).request_text(|_, text| got(text.unwrap_or_default().to_string()));
    #[cfg(target_os = "macos")]
    {
        use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
        // SAFETY: a constant AppKit sets before any program runs.
        let text = NSPasteboard::generalPasteboard().stringForType(unsafe { NSPasteboardTypeString });
        got(text.map_or(String::new(), |t| t.to_string()));
    }
}

/// Stops loading, also a page the site hasn't answered for yet, which window.stop() in the page before can't.
pub(crate) fn stop(view: &WebView) -> wry::Result<()> {
    #[cfg(target_os = "windows")]
    {
        use wry::WebViewExtWindows;
        // SAFETY: a COM call on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().Stop() };
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().stop_loading();
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        use wry::WebViewExtMacOS;
        // SAFETY: a plain method of a live WKWebView, on the main thread.
        unsafe { view.webview().stopLoading() };
        Ok(())
    }
}

/// Calls `changed` when the page's back and forward list changes, also by a site that switches pages without loading.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_history(view: &WebView, changed: impl Fn() + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::HistoryChangedEventHandler;
        use wry::WebViewExtWindows;
        let handler = HistoryChangedEventHandler::create(Box::new(move |_, _| {
            changed();
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().add_HistoryChanged(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{WebViewExt, glib::object::ObjectExt};
        use wry::WebViewExtUnix;
        if let Some(list) = view.webview().back_forward_list() {
            // By name: the bindings leave this signal out.
            list.connect_local("changed", false, move |_| {
                changed();
                None
            });
        }
    }
}

/// Tells when a page puts something in full screen, or ends it. macOS: WebKit gives it a window of its own.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_fullscreen(view: &WebView, changed: impl Fn(bool) + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::ContainsFullScreenElementChangedEventHandler;
        use wry::WebViewExtWindows;
        let handler = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
            let mut full = windows::core::BOOL::default();
            // SAFETY: a COM call on the webview WebView2 handed us, on its UI thread.
            sender.map_or(Ok(()), |s| unsafe { s.ContainsFullScreenElement(&mut full) })?;
            changed(full.as_bool());
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().add_ContainsFullScreenElementChanged(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        let changed = std::rc::Rc::new(changed);
        let left = changed.clone();
        view.webview().connect_enter_fullscreen(move |_| {
            changed(true);
            false
        });
        view.webview().connect_leave_fullscreen(move |_| {
            left(false);
            false
        });
    }
}

/// The engine's processes with the tabs whose pages (or frames in them) each one runs, and what it has used so far.
#[cfg(target_os = "windows")]
pub(crate) fn processes(views: &[(u32, &WebView)], done: impl FnOnce(Vec<heavy::Process>) + 'static) {
    use std::collections::HashMap;
    use webview2_com::{GetProcessExtendedInfosCompletedHandler, Microsoft::Web::WebView2::Win32::*};
    use windows::core::{BOOL, Interface};
    use wry::WebViewExtWindows;
    let Some((_, first)) = views.first() else { return };
    // Each tab's main frame, by the engine's number for it.
    let mut frames: HashMap<u32, u32> = HashMap::new();
    for (tab, view) in views {
        let mut id = 0;
        // SAFETY: COM calls on live webviews, on the UI thread that owns them.
        if unsafe { view.webview().cast::<ICoreWebView2_20>().and_then(|v| v.FrameId(&mut id)) }.is_ok() {
            frames.insert(id, *tab);
        }
    }
    let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |result, list| {
        result?;
        let Some(list) = list else { return Ok(()) };
        let (mut found, mut count) = (Vec::new(), 0);
        // SAFETY: COM calls on what WebView2 handed us, on its UI thread.
        unsafe {
            list.Count(&mut count)?;
            for i in 0..count {
                let info = list.GetValueAtIndex(i)?;
                let (mut pid, mut tabs, mut more) = (0, Vec::new(), BOOL::default());
                info.ProcessInfo()?.ProcessId(&mut pid)?;
                let inside = info.AssociatedFrameInfos()?.GetIterator()?;
                inside.HasCurrent(&mut more)?;
                while more.as_bool() {
                    let mut frame = inside.GetCurrent()?;
                    while let Ok(parent) = frame.cast::<ICoreWebView2FrameInfo2>().and_then(|f| f.ParentFrameInfo()) {
                        frame = parent;
                    }
                    let mut id = 0;
                    frame.cast::<ICoreWebView2FrameInfo2>()?.FrameId(&mut id)?;
                    if let Some(tab) = frames.get(&id).filter(|t| !tabs.contains(*t)) {
                        tabs.push(*tab);
                    }
                    inside.MoveNext(&mut more)?;
                }
                if !tabs.is_empty() {
                    found.extend(used(pid as u32).map(|(cpu, memory)| heavy::Process { pid: pid as u32, tabs, cpu, memory }));
                }
            }
        }
        done(found);
        Ok(())
    }));
    // SAFETY: as above.
    let _ = unsafe { first.environment().cast::<ICoreWebView2Environment13>().and_then(|e| e.GetProcessExtendedInfos(&handler)) };
}

/// A process's processor time so far (100 ns) and its memory now.
#[cfg(target_os = "windows")]
fn used(pid: u32) -> Option<(u64, u64)> {
    use windows::Win32::{Foundation::{CloseHandle, FILETIME}, System::{ProcessStatus::*, Threading::*}};
    let time = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    let (mut start, mut end, mut kernel, mut user) = Default::default();
    let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: Win32 calls that fill in the locals above, on a handle opened and closed here.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let read = GetProcessTimes(process, &mut start, &mut end, &mut kernel, &mut user)
            .and_then(|_| K32GetProcessMemoryInfo(process, (&raw mut memory).cast(), size).ok());
        let _ = CloseHandle(process);
        read.ok()?;
    }
    Some((time(kernel) + time(user), memory.PrivateUsage as u64))
}

/// Whether a mouse button is down: what it clicks gets the keyboard by itself.
#[cfg(target_os = "windows")]
pub(crate) fn clicking() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON};
    // SAFETY: a plain Win32 query. The top bit says it's down now.
    [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0.into()) } < 0)
}

/// Tells `got` when the page gets the keyboard: you clicked in it, say. For two of them side by side (split.rs), and to
/// know what had it last (Win::take_keys).
/// shortcut: not on macOS, where wry has no such moment: there a click on the tab says which page you're in. Subclass becomeFirstResponder if someone needs it.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_focus(view: &WebView, got: impl Fn() + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::FocusChangedEventHandler;
        use wry::WebViewExtWindows;
        let handler = FocusChangedEventHandler::create(Box::new(move |_, _| {
            got();
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.controller().add_GotFocus(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::{glib::Propagation, prelude::WidgetExt};
        use wry::WebViewExtUnix;
        view.webview().connect_focus_in_event(move |_, _| {
            got();
            Propagation::Proceed
        });
    }
}

/// Sends `msg()` when the process showing this webview's page crashes, or Msg::EngineGone when the whole engine does.
/// macOS: crash_handler, as wry has it.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_crash(view: &WebView, proxy: &EventLoopProxy<Msg>, msg: impl Fn() -> Msg + 'static) {
    let proxy = proxy.clone();
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED}, ProcessFailedEventHandler};
        use wry::WebViewExtWindows;
        let handler = ProcessFailedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = Default::default();
            // SAFETY: reads a number from the event WebView2 is raising, on its thread.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            // The others (a frame, the GPU…) the engine starts again by itself.
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                let _ = proxy.send_event(Msg::EngineGone);
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                let _ = proxy.send_event(msg());
            }
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.webview().add_ProcessFailed(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        view.webview().connect_web_process_terminated(move |_, _| drop(proxy.send_event(msg())));
    }
}

/// watch_crash, on macOS.
#[cfg(target_os = "macos")]
pub(crate) fn crash_handler<'a>(builder: WebViewBuilder<'a>, proxy: &EventLoopProxy<Msg>, msg: impl Fn() -> Msg + 'static) -> WebViewBuilder<'a> {
    let proxy = proxy.clone();
    wry::WebViewBuilderExtDarwin::with_on_web_content_process_terminate_handler(builder, move || drop(proxy.send_event(msg())))
}

/// Calls `pressed` for F11. Not in SHORTCUTS_JS: any page could send that, and take the whole screen by itself.
#[cfg(not(target_os = "macos"))]
pub(crate) fn watch_f11(view: &WebView, pressed: impl Fn() + 'static) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{AcceleratorKeyPressedEventHandler, Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS}};
        use wry::WebViewExtWindows;
        const VK_F11: u32 = 0x7a;
        let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut key, mut kind, mut status) = (0, Default::default(), COREWEBVIEW2_PHYSICAL_KEY_STATUS::default());
            // SAFETY: COM calls on the event WebView2 handed us, on its UI thread.
            unsafe {
                args.VirtualKey(&mut key)?;
                args.KeyEventKind(&mut kind)?;
                args.PhysicalKeyStatus(&mut status)?;
                if key == VK_F11 && kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN {
                    args.SetHandled(true)?;
                    if !status.WasKeyDown.as_bool() {
                        pressed(); // once, however long it's held
                    }
                }
            }
            Ok(())
        }));
        let mut token = Default::default();
        // SAFETY: COM calls on a live webview, on the UI thread that owns it.
        let _ = unsafe { view.controller().add_AcceleratorKeyPressed(&handler, &mut token) };
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::{glib::Propagation, prelude::WidgetExt};
        use wry::WebViewExtUnix;
        view.webview().connect_key_press_event(move |_, e| {
            if e.keyval() != gtk::gdk::keys::constants::F11 {
                return Propagation::Proceed;
            }
            pressed();
            Propagation::Stop
        });
    }
}

/// Puts `view` just under `top` among the window's webviews, leaving `top` where it is. Windows only.
#[cfg(not(target_os = "windows"))]
pub(crate) fn stack_under(_view: &WebView, _top: &WebView) {}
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

/// Windows: has the engine do something for a page, and gives its answer. `told` runs once, here if the engine can't be asked.
#[cfg(target_os = "windows")]
pub(crate) fn ask_engine(view: &WebView, method: &str, params: &Value, told: impl FnOnce(Result<Value, String>) + 'static) {
    ask_core(&wry::WebViewExtWindows::webview(view), method, params, told);
}

/// The same for what's asked from within an answer, where there's no WebView.
#[cfg(target_os = "windows")]
pub(crate) fn ask_core(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2, method: &str, params: &Value, told: impl FnOnce(Result<Value, String>) + 'static) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;
    let told = std::rc::Rc::new(Cell::new(Some(told)));
    let answer = told.clone();
    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
        if let Some(told) = answer.take() {
            told(result.map_err(|e| e.message()).and_then(|_| serde_json::from_str(&json).map_err(|e| e.to_string())));
        }
        Ok(())
    }));
    // SAFETY: a COM call on a live webview, on the UI thread, where WebView2 also calls the handler back.
    if let Err(e) = unsafe { webview.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params.to_string()), &handler) }
        && let Some(told) = told.take()
    {
        told(Err(e.message()));
    }
}

/// Windows: has the engine do something, without waiting for its answer. `session`: a worker or frame it told of, or "".
#[cfg(target_os = "windows")]
pub(crate) fn tell_engine(webview: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2, session: &str, method: &str, params: &Value) {
    use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2_11};
    use windows::core::{HSTRING, Interface};
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
    let (method, params) = (HSTRING::from(method), HSTRING::from(params.to_string()));
    // SAFETY: COM calls on a live webview, on the UI thread that owns it.
    let _ = unsafe {
        if session.is_empty() {
            webview.CallDevToolsProtocolMethod(&method, &params, &done)
        } else {
            webview.cast::<ICoreWebView2_11>().and_then(|w| w.CallDevToolsProtocolMethodForSession(&HSTRING::from(session), &method, &params, &done))
        }
    };
}

/// Windows: the engine every webview shares, started by the first with the switches `args`. wry would start one too, but
/// can't tell it about nook://, which has to be known from the start, nor turn on extensions for all of them.
#[cfg(target_os = "windows")]
pub(crate) fn engine(args: String) -> wry::Result<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment> {
    use webview2_com::{CoreWebView2CustomSchemeRegistration, CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler, Microsoft::Web::WebView2::Win32::*};
    use windows::{Win32::{Foundation::{E_POINTER, E_UNEXPECTED}, Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES}}, core::{Error, HSTRING, PCWSTR}};
    thread_local!(static ENGINE: RefCell<Option<ICoreWebView2Environment>> = const { RefCell::new(None) });
    if let Some(env) = ENGINE.with_borrow(Clone::clone) {
        return Ok(env);
    }
    let folder = store::web_dir().map(|dir| HSTRING::from(dir.as_path())).unwrap_or_default();
    let (options, scheme) = (CoreWebView2EnvironmentOptions::default(), CoreWebView2CustomSchemeRegistration::new("nook".into()));
    let (tx, rx) = std::sync::mpsc::channel();
    // SAFETY: plain values into our own option objects, before WebView2 sees them; then COM calls on this, the UI thread.
    unsafe {
        scheme.set_has_authority_component(true);
        scheme.set_treat_as_secure(true);
        options.set_scheme_registrations(vec![Some(scheme.into())]);
        options.set_additional_browser_arguments(args);
        options.set_are_browser_extensions_enabled(true);
        options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
        let mut lang = [0; 85]; // LOCALE_NAME_MAX_LENGTH
        let n = LCIDToLocaleName(GetUserDefaultUILanguage().into(), Some(&mut lang), LOCALE_ALLOW_NEUTRAL_NAMES);
        options.set_language(String::from_utf16_lossy(&lang[..(n as usize).saturating_sub(1)]));
        let done = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
            tx.send(result.and_then(|_| env.ok_or_else(|| Error::from(E_POINTER)))).map_err(|_| Error::from(E_UNEXPECTED))
        }));
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &folder, &ICoreWebView2EnvironmentOptions::from(options), &done).map_err(|e| wry::Error::WebView2Error(e.into()))?;
    }
    let env = webview2_com::wait_with_pump(rx).and_then(|env| Ok(env?)).map_err(wry::Error::WebView2Error)?;
    ENGINE.set(Some(env.clone()));
    Ok(env)
}

/// Windows: serves Nook's own pages (nook://<name>/, see engine()) in this webview.
#[cfg(target_os = "windows")]
pub(crate) fn serve_pages(view: &WebView) {
    serve(view, windows::core::w!("nook://*"), |uri| internal(uri).map(|_| nook_page(uri)));
}

/// Windows: answers this webview's requests for `what` itself. Not wry's with_custom_protocol, in any webview, the toolbar's
/// too: it also watches requests made by workers, and WebView2 (159) then freezes every shared worker a page starts after a
/// reload, in every tab. That left Facebook's encrypted chats loading for minutes.
#[cfg(target_os = "windows")]
pub(crate) fn serve(view: &WebView, what: windows::core::PCWSTR, answer: impl Fn(&str) -> Option<wry::http::Response<std::borrow::Cow<'static, [u8]>>> + 'static) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebResourceRequestedEventHandler, take_pwstr};
    use windows::{Win32::UI::Shell::SHCreateMemStream, core::{HSTRING, PWSTR}};
    use wry::WebViewExtWindows;
    let (webview, env, mut token) = (view.webview(), view.environment(), Default::default());
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        // SAFETY: COM calls on objects WebView2 handed us; `take_pwstr` frees the string, the stream copies the page.
        unsafe {
            args.Request()?.Uri(&mut uri)?;
            if let Some(page) = answer(&take_pwstr(uri)) {
                let headers: Vec<_> = page.headers().iter().map(|(k, v)| format!("{k}: {}", v.to_str().unwrap_or(""))).collect();
                let status = page.status();
                let reason = HSTRING::from(status.canonical_reason().unwrap_or(""));
                args.SetResponse(&env.CreateWebResourceResponse(SHCreateMemStream(Some(page.body())).as_ref(), status.as_u16().into(), &reason, &HSTRING::from(headers.join("\r\n")))?)?;
            }
        }
        Ok(())
    }));
    // SAFETY: COM calls on a live webview.
    let result = unsafe { webview.AddWebResourceRequestedFilter(what, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).and_then(|_| webview.add_WebResourceRequested(&handler, &mut token)) };
    if let Err(e) = result {
        eprintln!("nook: its own files are unavailable: {e}");
    }
}

/// A picture of what `view` shows, for the sidebar's tab previews: `done` gets it as a data: URL. Windows hands
/// back the full-size JPEG (toolbar.js shrinks it); Linux shrinks it here. macOS: none yet (WKWebView's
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
    picture(view, false, 448, /* a preview is 224 CSS px, at up to 2x */ move |png| done(format!("data:image/png;base64,{png}")));
    #[cfg(target_os = "macos")]
    let _ = (view, done);
}

/// Gives `done` a picture of the page (all of it, if `full`), at most `wide` pixels wide, as base64 PNG.
#[cfg(target_os = "linux")]
pub(crate) fn picture(view: &WebView, full: bool, wide: i32, done: impl FnOnce(String) + 'static) {
    use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt, gio};
    use wry::WebViewExtUnix;
    let region = if full { SnapshotRegion::FullDocument } else { SnapshotRegion::Visible };
    view.webview().snapshot(region, SnapshotOptions::NONE, None::<&gio::Cancellable>, move |result| {
        let Some(image) = result.ok().and_then(|s| cairo::ImageSurface::try_from(s).ok()).filter(|i| i.width() > 0) else { return };
        if let Some(png) = small_png(image.width(), image.height(), wide, |cr| {
            cr.set_source_surface(&image, 0.0, 0.0)?;
            cr.paint()
        }) {
            done(png);
        }
    });
}

/// What `draw` draws, w by h, at most `wide` pixels wide, as base64 PNG.
#[cfg(target_os = "linux")]
fn small_png(w: i32, h: i32, wide: i32, draw: impl FnOnce(&cairo::Context) -> Result<(), cairo::Error>) -> Option<String> {
    let k = (f64::from(wide) / w as f64).min(1.0);
    let small = cairo::ImageSurface::create(cairo::Format::Rgb24, (w as f64 * k) as i32, (h as f64 * k) as i32).ok()?;
    let cr = cairo::Context::new(&small).ok()?;
    cr.scale(k, k);
    draw(&cr).ok()?;
    drop(cr);
    let mut png = Vec::new();
    small.write_to_png(&mut png).ok()?;
    Some(store::base64(&png))
}

/// `snapshot` for a page that stands still behind its pop-up (dialogs.rs), so it can't be asked: what it last drew.
#[cfg(target_os = "linux")]
pub(crate) fn still(view: &WebView) -> Option<String> {
    use gtk::prelude::WidgetExt;
    use wry::WebViewExtUnix;
    let page = view.webview();
    small_png(page.allocated_width().max(1), page.allocated_height().max(1), 448, |cr| {
        page.draw(cr);
        Ok(())
    })
    .map(|png| format!("data:image/png;base64,{png}"))
}

/// The same on Windows, of a part of the whole window (logical x, y, width, height), as Windows has it on screen.
#[cfg(target_os = "windows")]
pub(crate) fn still(window: &Window, (x, y, w, h): (u32, u32, u32, u32)) -> Option<String> {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{Foundation::HWND, Graphics::Gdi::*, Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow}};
    let (hwnd, all, scale) = (HWND(window.hwnd() as _), window.inner_size(), window.scale_factor());
    let px = |v: u32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(w), px(h));
    if w <= 0 || h <= 0 || all.width == 0 || all.height == 0 {
        return None;
    }
    let row = (w as usize * 3).next_multiple_of(4);
    let mut pixels = vec![0u8; row * h as usize];
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: h, biPlanes: 1, biBitCount: 24, biSizeImage: pixels.len() as u32, ..Default::default() };
    // SAFETY: GDI calls on Nook's own window and on objects made and freed here; `pixels` holds h rows of w pixels.
    let lines = unsafe {
        let screen = GetDC(None);
        let (whole_dc, part_dc) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let (whole, part) = (CreateCompatibleBitmap(screen, all.width as i32, all.height as i32), CreateCompatibleBitmap(screen, w, h));
        let (old_whole, old_part) = (SelectObject(whole_dc, whole.into()), SelectObject(part_dc, part.into()));
        // 3: without the frame, and with what the graphics card draws (the pages).
        let drawn = PrintWindow(hwnd, whole_dc, PRINT_WINDOW_FLAGS(3)).as_bool() && BitBlt(part_dc, 0, 0, w, h, Some(whole_dc), px(x), px(y), SRCCOPY).is_ok();
        SelectObject(whole_dc, old_whole);
        SelectObject(part_dc, old_part);
        let lines = if drawn { GetDIBits(screen, part, 0, h as u32, Some(pixels.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) } else { 0 };
        let _ = (DeleteObject(whole.into()), DeleteObject(part.into()), DeleteDC(whole_dc), DeleteDC(part_dc));
        ReleaseDC(None, screen);
        lines
    };
    (lines == h).then(|| format!("data:image/bmp;base64,{}", store::base64(&bmp(w, h, &pixels))))
}

/// A .bmp file of 24-bit pixels, as GetDIBits gives them.
#[cfg(target_os = "windows")]
fn bmp(w: i32, h: i32, pixels: &[u8]) -> Vec<u8> {
    let mut file = b"BM".to_vec();
    for v in [54 + pixels.len() as u32, 0, 54, 40, w as u32, h as u32, 1 | 24 << 16, 0, pixels.len() as u32, 0, 0, 0, 0] {
        file.extend(v.to_le_bytes());
    }
    file.extend_from_slice(pixels);
    file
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

/// A program of the system's. On Windows by its whole path: by its name alone, one beside nook.exe would run instead, and that
/// folder may be the one sites download to.
pub(crate) fn system(name: &str) -> std::process::Command {
    if !cfg!(target_os = "windows") {
        return std::process::Command::new(name);
    }
    let root = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()));
    std::process::Command::new(if name == "explorer" { root } else { root.join("System32") }.join(name).with_extension("exe"))
}

/// Shows a finished download in the system file manager.
pub(crate) fn reveal(path: &std::path::Path) {
    #[cfg(not(target_os = "windows"))]
    use std::process::Command;
    #[cfg(target_os = "windows")]
    let result = {
        use std::os::windows::process::CommandExt;
        system("explorer").raw_arg(format!("/select,\"{}\"", path.display())).spawn()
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
    if let Err(e) = system(opener).arg(dir).spawn() {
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

    /// The store::PERMISSIONS a question (watch's `what`) is about. Sharing the screen is asked every time.
    // shortcut: WebKit itself remembers allowed notifications until Nook quits, so blocking them later in the same
    // session takes effect at the next start; its initialize-notification-permissions signal could fix that.
    pub fn kinds(what: &str) -> &'static [&'static str] {
        match what {
            "camera and microphone" => &["camera", "microphone"],
            "camera" => &["camera"],
            "microphone" => &["microphone"],
            "location" => &["location"],
            "notifications" => &["notifications"],
            _ => &[],
        }
    }

    pub fn answer(id: u32, allow: bool) {
        if let Some(request) = PENDING.with(|p| p.borrow_mut().1.remove(&id)) {
            if allow { request.allow() } else { request.deny() }
        }
    }
}

/// A link or file Nook was started with, as an address: Windows gives pages opened from a folder as a plain path.
pub(crate) fn link(arg: String) -> String {
    let path = std::path::Path::new(&arg);
    if !cfg!(target_os = "windows") || !path.is_absolute() {
        return arg;
    }
    let path = arg.replace('\\', "/").replace('%', "%25").replace('#', "%23").replace('?', "%3F").replace(' ', "%20");
    format!("file:{}{path}", if path.starts_with("//") { "" } else { "///" }) // "//server/share" already has its slashes
}

/// Where a running Nook takes links from later launches: a socket in the config folder, or on Windows a named pipe
/// called after that folder. Only the user can write to it (the folder isn't writable by others, and neither is a pipe by
/// default), and links still go through open_links' scheme check.
pub(crate) mod single {
    use super::Msg;
    use std::io::{BufRead, BufReader, Read, Write};
    #[cfg(unix)]
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::{Path, PathBuf};

    /// Sends the links (one per line) to a running Nook. False when none is running.
    pub fn hand_off(path: &Path, links: &[String]) -> bool {
        #[cfg(unix)]
        let stream = UnixStream::connect(path);
        #[cfg(windows)]
        let stream = connect(path);
        let Ok(mut stream) = stream else { return false };
        // In one piece: a Nook that's just closing takes it whole or not at all.
        stream.write_all(links.iter().map(|l| format!("{l}\n")).collect::<String>().as_bytes()).is_ok()
    }

    fn read(stream: impl Read) -> Msg {
        Msg::Links(BufReader::new(stream).lines().map_while(Result::ok).take(100).collect())
    }

    #[cfg(windows)]
    fn pipe(path: &Path) -> String {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        path.to_string_lossy().to_lowercase().hash(&mut hash);
        format!(r"\\.\pipe\nook-{:016x}", hash.finish())
    }

    #[cfg(windows)]
    fn connect(path: &Path) -> std::io::Result<std::fs::File> {
        use windows::Win32::{Foundation::ERROR_PIPE_BUSY, UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow}};
        let name = pipe(path);
        for _ in 0..100 {
            match std::fs::OpenOptions::new().write(true).open(&name) {
                // Another link is being handed over.
                Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32) => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(e) => return Err(e),
                Ok(pipe) => {
                    // The click gave this launch the right to come to the front: pass it on.
                    // SAFETY: a plain call.
                    let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
                    return Ok(pipe);
                }
            }
        }
        Err(std::io::ErrorKind::TimedOut.into())
    }

    #[cfg(windows)]
    pub fn listen(path: PathBuf, proxy: tao::event_loop::EventLoopProxy<Msg>) {
        use std::os::windows::io::FromRawHandle;
        use windows::{Win32::{Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_INBOUND}, System::Pipes::*}, core::HSTRING};
        let name = HSTRING::from(pipe(&path));
        crate::spawn(move || {
            // The Nook this one replaces after an update may still have it: until it's gone.
            let handle = loop {
                // SAFETY: a plain call with a 0-terminated name.
                let handle = unsafe { CreateNamedPipeW(&name, PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 0, 1 << 16, 0, None) };
                if !handle.is_invalid() {
                    break handle;
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            };
            // SAFETY: the handle is Nook's own; from here the file owns it.
            let pipe = unsafe { std::fs::File::from_raw_handle(handle.0) };
            loop {
                // An error means someone connected just before, which is as good, or left again, which reads as nothing.
                // SAFETY: waits for the next launch on a live handle, then lets go of it.
                let msg = unsafe {
                    let _ = ConnectNamedPipe(handle, None);
                    let msg = read(&pipe);
                    let _ = DisconnectNamedPipe(handle);
                    msg
                };
                if proxy.send_event(msg).is_err() {
                    break;
                }
            }
        });
    }

    #[cfg(unix)]
    pub fn listen(path: PathBuf, proxy: tao::event_loop::EventLoopProxy<Msg>) {
        let _ = std::fs::remove_file(&path); // left over from a Nook that crashed
        let listener = match path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| UnixListener::bind(&path)) {
            Ok(l) => l,
            Err(e) => return eprintln!("nook: can't take links from other launches: {e}"),
        };
        crate::spawn(move || {
            for stream in listener.incoming().flatten() {
                if proxy.send_event(read(stream)).is_err() {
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

/// The system's "Save as" dialog, starting at `path` (its folder and name). None when cancelled.
pub(crate) fn save_dialog(path: &std::path::Path) -> Option<PathBuf> {
    file_dialog(path, false)
}

/// The system's folder picker, starting in `dir`. None when cancelled.
pub(crate) fn folder_dialog(dir: &std::path::Path) -> Option<PathBuf> {
    file_dialog(dir, true)
}

#[cfg(target_os = "windows")]
fn file_dialog(path: &std::path::Path, folder: bool) -> Option<PathBuf> {
    dialog(path, folder, None)
}

/// The system's dialog to pick a file of a kind (`name`, for the ones like `pattern`: "*.a;*.b"), starting in `dir`.
#[cfg(target_os = "windows")]
pub(crate) fn open_dialog(dir: &std::path::Path, name: &str, pattern: &str) -> Option<PathBuf> {
    dialog(dir, false, Some((name, pattern)))
}

#[cfg(target_os = "windows")]
fn dialog(path: &std::path::Path, folder: bool, kind: Option<(&str, &str)>) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog, IFileDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    use windows::core::{HSTRING, PCWSTR};
    let open = folder || kind.is_some();
    let dir = if open { path } else { path.parent()? };
    // SAFETY: COM calls on the UI thread, which WebView2 already set up as a COM apartment; the path string
    // the dialog returns is freed with CoTaskMemFree, as its documentation says.
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(if open { &FileOpenDialog } else { &FileSaveDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_FORCEFILESYSTEM | if folder { FOS_PICKFOLDERS } else { Default::default() }).ok()?;
        if let Some((name, pattern)) = kind {
            let (name, pattern) = (HSTRING::from(name), HSTRING::from(pattern));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(name.as_ptr()), pszSpec: PCWSTR(pattern.as_ptr()) }]).ok()?;
        }
        if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir), None) {
            let _ = dialog.SetFolder(&item);
        }
        if let Some(name) = path.file_name().filter(|_| !open) {
            let _ = dialog.SetFileName(&HSTRING::from(name));
        }
        dialog.Show(Some(GetForegroundWindow())).ok()?;
        let chosen = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = chosen.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(chosen.0 as _));
        path
    }
}

#[cfg(target_os = "linux")]
fn file_dialog(path: &std::path::Path, folder: bool) -> Option<PathBuf> {
    use gtk::prelude::*;
    let (action, title, accept) = if folder { (gtk::FileChooserAction::SelectFolder, "Choose where downloads go", "Select") } else { (gtk::FileChooserAction::Save, "Save as", "Save") };
    // The portal's dialog when there is one (Flatpak, GNOME, KDE), else GTK's.
    let dialog = gtk::FileChooserNative::new(Some(title), None::<&gtk::Window>, action, Some(accept), Some("Cancel"));
    if folder {
        dialog.set_current_folder(path);
    } else {
        if let Some(dir) = path.parent() {
            dialog.set_current_folder(dir);
        }
        dialog.set_current_name(&path.file_name().unwrap_or_default().to_string_lossy());
        dialog.set_do_overwrite_confirmation(true);
    }
    let chosen = if dialog.run() == gtk::ResponseType::Accept { dialog.filename() } else { None };
    dialog.destroy();
    chosen
}

#[cfg(target_os = "macos")]
fn file_dialog(path: &std::path::Path, folder: bool) -> Option<PathBuf> {
    use objc2::{MainThreadMarker, rc::Retained};
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
    use objc2_foundation::{NSString, NSURL};
    let mtm = MainThreadMarker::new()?;
    let dir = if folder { path } else { path.parent()? };
    let panel: Retained<NSSavePanel> = if folder {
        let open = NSOpenPanel::openPanel(mtm);
        open.setCanChooseDirectories(true);
        open.setCanChooseFiles(false);
        open.setCanCreateDirectories(true);
        open.setPrompt(Some(&NSString::from_str("Select")));
        Retained::into_super(open)
    } else {
        let save = NSSavePanel::savePanel(mtm);
        save.setNameFieldStringValue(&NSString::from_str(&path.file_name().unwrap_or_default().to_string_lossy()));
        save
    };
    panel.setDirectoryURL(Some(&NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&dir.to_string_lossy()), true)));
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    panel.URL()?.path().map(|p| PathBuf::from(p.to_string()))
}

/// Opens the system's certificate manager: the one Chrome opens on Windows, Keychain Access on macOS. Linux
/// has no common one (Settings hides the row there).
pub(crate) fn certificates() {
    #[cfg(target_os = "macos")]
    use std::process::Command;
    #[cfg(target_os = "windows")]
    let result = system("rundll32").arg("cryptui.dll,CryptUIStartCertMgr").spawn();
    #[cfg(target_os = "macos")]
    let result = Command::new("open").args(["-b", "com.apple.keychainaccess"]).spawn();
    #[cfg(target_os = "linux")]
    let result: std::io::Result<()> = Ok(());
    if let Err(e) = result {
        eprintln!("nook: could not open the certificate manager: {e}");
    }
}

/// "Forget me when I close this site": deletes a site's cookies (its subdomains' too) and what its pages kept
/// (storage, caches, service workers). `hosts` are the ones seen on it, for engines that clear per origin.
pub(crate) fn forget_site(view: &WebView, site: &str, hosts: &[String]) {
    #[cfg(target_os = "windows")]
    {
        use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr};
        use windows::core::{HSTRING, Interface, PWSTR};
        use wry::WebViewExtWindows;
        let webview = view.webview();
        let mine = {
            let site = site.to_string();
            move |domain: &str| {
                let d = domain.trim_start_matches('.');
                d == site || d.ends_with(&format!(".{site}"))
            }
        };
        // SAFETY: COM calls on a live webview on its UI thread; `take_pwstr` frees the strings.
        unsafe {
            if let Ok(manager) = webview.cast::<ICoreWebView2_2>().and_then(|v| v.CookieManager()) {
                let deleter = manager.clone();
                let _ = manager.GetCookies(&HSTRING::new(), &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                    let Some(list) = list else { return Ok(()) };
                    let mut count = 0;
                    list.Count(&mut count)?;
                    for i in 0..count {
                        let cookie = list.GetValueAtIndex(i)?;
                        let mut domain = PWSTR::null();
                        cookie.Domain(&mut domain)?;
                        if mine(&take_pwstr(domain)) {
                            deleter.DeleteCookie(&cookie)?;
                        }
                    }
                    Ok(())
                })));
            }
            let mut names: Vec<String> = vec![site.to_string(), format!("www.{site}")];
            names.extend(hosts.iter().filter(|h| !names.contains(h)).cloned().collect::<Vec<_>>());
            for origin in names.iter().flat_map(|h| [format!("https://{h}"), format!("http://{h}")]) {
                let params = HSTRING::from(json!({ "origin": origin, "storageTypes": "all" }).to_string());
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())));
                let _ = webview.CallDevToolsProtocolMethod(&HSTRING::from("Storage.clearDataForOrigin"), &params, &done);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        // WebKit keeps data per site already (a record's name is the registrable domain).
        use webkit2gtk::{WebContextExt, WebViewExt, WebsiteDataManagerExt, WebsiteDataManagerExtManual, WebsiteDataTypes};
        use wry::WebViewExtUnix;
        let _ = hosts;
        let Some(manager) = view.webview().context().and_then(|c| c.website_data_manager()) else { return };
        let (site, remover) = (site.to_string(), manager.clone());
        manager.fetch(WebsiteDataTypes::ALL, None::<&webkit2gtk::gio::Cancellable>, move |records| {
            let mine: Vec<_> = records.unwrap_or_default().into_iter().filter(|r| r.name().is_some_and(|n| n == site)).collect();
            if !mine.is_empty() {
                remover.remove(WebsiteDataTypes::ALL, &mine.iter().collect::<Vec<_>>(), None::<&webkit2gtk::gio::Cancellable>, |_| {});
            }
        });
    }
    #[cfg(target_os = "macos")]
    {
        // WebKit keeps data per site already (a record's display name is the registrable domain).
        use objc2::{MainThreadMarker, rc::Retained};
        use objc2_foundation::NSArray;
        use objc2_web_kit::{WKWebsiteDataRecord, WKWebsiteDataStore};
        let _ = (view, hosts);
        let Some(mtm) = MainThreadMarker::new() else { return };
        // SAFETY: main-thread calls on the default store (the one Nook's tabs use); WebKit runs the blocks there.
        unsafe {
            let store = WKWebsiteDataStore::defaultDataStore(mtm);
            let types = WKWebsiteDataStore::allWebsiteDataTypes(mtm);
            let (site, remover, all) = (site.to_string(), store.clone(), types.clone());
            let found = block2::RcBlock::new(move |records: std::ptr::NonNull<NSArray<WKWebsiteDataRecord>>| {
                let mine: Vec<Retained<WKWebsiteDataRecord>> = records.as_ref().iter().filter(|r| r.displayName().to_string() == site).collect();
                if !mine.is_empty() {
                    remover.removeDataOfTypes_forDataRecords_completionHandler(&all, &NSArray::from_retained_slice(&mine), &block2::RcBlock::new(|| {}));
                }
            });
            store.fetchDataRecordsOfTypes_completionHandler(&types, &found);
        }
    }
}

/// Linux: Shields' "Block cookies" (store::COOKIES) for a tab's engine context.
#[cfg(target_os = "linux")]
pub(crate) fn cookie_policy(view: &WebView, choice: &str) {
    use webkit2gtk::{CookieAcceptPolicy, CookieManagerExt, WebContextExt, WebViewExt, WebsiteDataManagerExt};
    use wry::WebViewExtUnix;
    let policy = match choice {
        "all" => CookieAcceptPolicy::Never,
        "allow" => CookieAcceptPolicy::Always,
        _ => CookieAcceptPolicy::NoThirdParty,
    };
    if let Some(cookies) = view.webview().context().and_then(|c| c.website_data_manager()).and_then(|m| m.cookie_manager()) {
        cookies.set_accept_policy(policy);
    }
}

/// Makes a window invisible, or visible again, without hiding it: another one would come to the front, and the drag would no longer hear Esc.
pub(crate) fn out_of_sight(window: &Window, on: bool) {
    #[cfg(target_os = "windows")]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::{Foundation::HWND, Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute}};
        let on = i32::from(on);
        // SAFETY: our own window, and a BOOL as this attribute takes.
        let done = unsafe { DwmSetWindowAttribute(HWND(window.hwnd() as _), DWMWA_CLOAK, (&raw const on).cast(), 4) };
        done.unwrap_or_else(|e| eprintln!("nook: {e}"));
    }
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::WindowExtMacOS;
        // SAFETY: tao's own NSWindow, alive as long as `window`, on the main thread.
        let ns = unsafe { &*window.ns_window().cast::<objc2_app_kit::NSWindow>() };
        ns.setAlphaValue(if on { 0.0 } else { 1.0 });
    }
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::WidgetExt;
        use tao::platform::unix::WindowExtUnix;
        window.gtk_window().set_opacity(if on { 0.0 } else { 1.0 });
    }
}

/// Whether `window` is the one you see at `at`.
#[cfg(target_os = "windows")]
pub(crate) fn seen_at(window: &Window, at: tao::dpi::PhysicalPosition<f64>) -> bool {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::{Foundation::{POINT, RECT}, Graphics::{Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute}, Gdi::PtInRect}};
    use windows::Win32::UI::WindowsAndMessaging::{GW_HWNDNEXT, GWL_EXSTYLE, GetTopWindow, GetWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, WS_EX_TRANSPARENT};
    let point = POINT { x: at.x as i32, y: at.y as i32 };
    // SAFETY: Win32 queries; each only writes to the local it's given.
    unsafe {
        let mut next = GetTopWindow(None).ok();
        while let Some(hwnd) = next {
            // Cloaked: on another virtual desktop, or an app Windows keeps ready. Transparent: clicks go through it, a game overlay or the tab in your hand.
            let (mut place, mut cloaked) = (RECT::default(), 0u32);
            let _ = DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
            let there = cloaked == 0 && IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool();
            if there && GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 == 0 && GetWindowRect(hwnd, &mut place).is_ok() && PtInRect(&place, point).as_bool() {
                return hwnd.0 as isize == window.hwnd();
            }
            next = GetWindow(hwnd, GW_HWNDNEXT).ok();
        }
    }
    false
}
/// shortcut: elsewhere a window covered by another app's counts as seen; ask the system for the order if tabs join windows you can't see.
#[cfg(not(target_os = "windows"))]
pub(crate) fn seen_at(window: &Window, _at: tao::dpi::PhysicalPosition<f64>) -> bool {
    window.is_visible() && !window.is_minimized()
}
