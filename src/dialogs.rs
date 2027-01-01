//! A page's own pop-ups (alert, confirm, prompt, "Leave this page?") as a glass card over it, instead of the engine's
//! plain boxes. The page stands still until it's answered. (macOS: wry doesn't hand them over.)
use crate::*;
use std::collections::HashMap;

#[derive(Debug)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) struct Dialog {
    tab: u32,
    id: u32,
    /// "alert", "confirm", "prompt" or "leave".
    kind: &'static str,
    /// The address asking, where the engine says (it can be a frame's).
    url: Option<String>,
    text: String,
    /// What a prompt's field starts with.
    value: String,
}

/// A window's pop-ups that wait for an answer, and how many each tab's page has shown.
#[derive(Default)]
pub(crate) struct Dialogs {
    pub(crate) waiting: Vec<Dialog>,
    shown: HashMap<u32, u32>,
}

/// In Dialogs::shown: the user has had enough of this page's.
const SILENCED: u32 = u32::MAX;
const DIALOG_W: u32 = 400;

impl Dialogs {
    /// Takes in a page's pop-up, or gives it back when its page may not show any more. Leaving a page is always asked,
    /// as something unsaved could be lost.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    fn push(&mut self, dialog: Dialog) -> Option<Dialog> {
        let shown = self.shown.entry(dialog.tab).or_default();
        if dialog.kind != "leave" {
            if *shown == SILENCED {
                return Some(dialog);
            }
            *shown += 1;
        }
        self.waiting.push(dialog);
        None
    }

    /// Takes out those of the tabs `gone` says.
    pub(crate) fn take(&mut self, gone: impl Fn(u32) -> bool) -> Vec<Dialog> {
        let (gone, waiting) = std::mem::take(&mut self.waiting).into_iter().partition(|d| gone(d.tab));
        self.waiting = waiting;
        gone
    }
}

impl App {
    #[cfg(not(target_os = "macos"))]
    pub(crate) fn dialog(&mut self, dialog: Dialog) {
        let refused = match self.find_tab(dialog.tab) {
            Some((w, _)) => self.wins[w].dialogs.push(dialog),
            None => Some(dialog),
        };
        if let Some(d) = refused {
            answer(d.id, None);
        }
    }
}

impl Win {
    /// After each event: shows the pop-up the tab on screen waits with, once no menu is in its place, and takes away
    /// one that isn't this tab's.
    pub(crate) fn show_dialogs(&mut self) -> wry::Result<()> {
        if self.dialogs.waiting.is_empty() && self.dialog.is_none() {
            return Ok(());
        }
        let tabs = &self.tabs;
        for d in self.dialogs.take(|tab| !tabs.iter().any(|t| t.id == tab && t.view.is_some())) {
            answer(d.id, None);
        }
        let active = self.tabs.get(self.active).map(|t| t.id);
        let next = self.dialogs.waiting.iter().find(|d| Some(d.tab) == active);
        if self.dialog.is_some() && self.dialog != next.map(|d| d.id) {
            self.hide_overlay()?;
            return self.show_dialogs();
        }
        let Some(d) = next.filter(|_| self.dialog.is_none() && !self.quitting && !matches!(self.overlay_mode, Overlay::Menu | Overlay::Suggest)) else { return Ok(()) };
        let site = d.url.clone().unwrap_or_else(|| self.tabs[self.active].url());
        let spec = json!({ "items": [], "h": 120, "origin": "top center", "dialog": {
            "id": d.id, "kind": d.kind, "site": store::host(&site), "text": d.text, "value": d.value,
            "again": d.kind != "leave" && self.dialogs.shown.get(&d.tab).is_some_and(|n| *n > 1),
        } });
        let (x, y, width) = self.dialog_place();
        self.menu(Overlay::Menu, spec, x, y, width)
    }

    /// Whether the page on screen stands still, waiting for an answer.
    pub(crate) fn waits(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|t| self.dialogs.waiting.iter().any(|d| d.tab == t.id))
    }

    /// The picture for the glass of menu number `menu` over a page that stands still (toolbar.js's frost()).
    pub(crate) fn frost_still(&self, menu: &str) -> wry::Result<()> {
        #[cfg(target_os = "windows")]
        let (picture, (x, y, w, h)) = {
            // Where it's about to come in. A tab's preview card isn't a menu: it has no menu_at.
            let (x, y, w, h) = self.overlay_at.map_or(self.menu_at, |(_, x, y, w, h)| (x, y, w, h));
            let h = if self.dialog.is_some() { h.max(480) } else { h }; // it says how tall it is only later
            (still(&self.host.window, (x, y, w, h)), (x, y, w + GAP, h + GAP)) // frost() takes the gap beside the page off again
        };
        #[cfg(target_os = "linux")]
        let (picture, (x, y, w, h)) = {
            let ((left, w), top) = (self.page_span(), self.page_top());
            (self.active_view().and_then(still), (left, top, w + GAP, self.host.size().1.saturating_sub(top)))
        };
        #[cfg(target_os = "macos")]
        let (picture, (x, y, w, h)) = (None::<String>, (0, 0, 0, 0));
        picture.map_or(Ok(()), |p| self.overlay.evaluate_script(&format!("frost({}, {}, {x}, {y}, {w}, {h})", json!(menu), json!(p))))
    }

    /// In the middle of the page, near its top: x, y, width.
    fn dialog_place(&self) -> (u32, u32, u32) {
        let ((left, page), w) = (self.page_span(), self.host.size().0);
        let width = DIALOG_W.min(w.saturating_sub(2 * GAP));
        ((left + page.saturating_sub(width) / 2).min(w.saturating_sub(width + GAP)), self.top() + 2 * GAP, width)
    }

    /// The window changed size: the card stays up, in its place.
    pub(crate) fn place_dialog(&mut self) -> wry::Result<()> {
        let ((x, y, _), (_, _, width, height)) = (self.dialog_place(), self.menu_at);
        self.menu_at = (x, y, width, height);
        match &mut self.overlay_at {
            Some(at) => {
                (at.1, at.2) = (x, y);
                Ok(())
            }
            None => self.overlay.set_bounds(rect(x, y, width, height)),
        }
    }

    /// The card's answer: `{id, ok, text, stop}`.
    pub(crate) fn dialog_answered(&mut self, v: &Value) -> wry::Result<()> {
        let Some(i) = self.dialogs.waiting.iter().position(|d| v["id"] == d.id) else { return Ok(()) };
        let d = self.dialogs.waiting.remove(i);
        if v["stop"] == true {
            self.dialogs.shown.insert(d.tab, SILENCED);
        }
        answer(d.id, (v["ok"] == true).then(|| v["text"].as_str().unwrap_or_default()));
        self.hide_overlay()?;
        self.active_view().map_or(Ok(()), |v| v.focus())
    }

    /// The user is taking tab `tab` elsewhere: its page can't until its pop-ups are gone, nor may it show more meanwhile.
    pub(crate) fn drop_dialogs(&mut self, tab: u32) {
        let gone = self.dialogs.take(|t| t == tab);
        if !gone.is_empty() {
            self.dialogs.shown.insert(tab, SILENCED);
        }
        for d in gone {
            answer(d.id, None);
        }
    }

    /// A new page came in: it starts afresh.
    pub(crate) fn new_page_dialogs(&mut self, tab: u32) {
        self.drop_dialogs(tab);
        self.dialogs.shown.remove(&tab);
    }
}

#[cfg(target_os = "windows")]
type Asked = (webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2ScriptDialogOpeningEventArgs, webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral);
#[cfg(target_os = "linux")]
type Asked = webkit2gtk::ScriptDialog;

#[cfg(not(target_os = "macos"))]
thread_local! {
    /// The engine's side of each pop-up that waits, by its number.
    static ASKED: std::cell::RefCell<(u32, HashMap<u32, Asked>)> = Default::default();
}

#[cfg(not(target_os = "macos"))]
fn keep(asked: Asked) -> u32 {
    ASKED.with(|a| {
        let mut a = a.borrow_mut();
        a.0 += 1;
        let id = a.0;
        a.1.insert(id, asked);
        id
    })
}

#[cfg(not(target_os = "macos"))]
fn message(text: String) -> String {
    text.chars().take(5000).collect()
}

/// Has the engine hand over the pop-ups of tab `tab`'s page.
#[cfg(target_os = "windows")]
pub(crate) fn watch(view: &WebView, tab: u32, proxy: EventLoopProxy<Msg>) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, ScriptDialogOpeningEventHandler, take_pwstr};
    use wry::WebViewExtWindows;
    let handler = ScriptDialogOpeningEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let (mut kind, mut url, mut text, mut value) = (COREWEBVIEW2_SCRIPT_DIALOG_KIND::default(), Default::default(), Default::default(), Default::default());
        // SAFETY: COM calls on what WebView2 handed over; `take_pwstr` frees the strings.
        let (url, text, value, deferral) = unsafe {
            args.Kind(&mut kind)?;
            args.Uri(&mut url)?;
            args.Message(&mut text)?;
            args.DefaultText(&mut value)?;
            (take_pwstr(url), take_pwstr(text), take_pwstr(value), args.GetDeferral()?)
        };
        let kind = match kind {
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_CONFIRM => "confirm",
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_PROMPT => "prompt",
            COREWEBVIEW2_SCRIPT_DIALOG_KIND_BEFOREUNLOAD => "leave",
            _ => "alert",
        };
        let id = keep((args, deferral));
        let _ = proxy.send_event(Msg::Dialog(Dialog { tab, id, kind, url: Some(url), text: message(text), value }));
        Ok(())
    }));
    let mut token = Default::default();
    // SAFETY: COM calls on a live webview, on the UI thread that owns it.
    unsafe {
        let webview = view.webview();
        // Its own boxes only go once Nook's can take their place.
        if webview.add_ScriptDialogOpening(&handler, &mut token).is_ok() {
            let _ = webview.Settings().and_then(|s| s.SetAreDefaultScriptDialogsEnabled(false));
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn watch(view: &WebView, tab: u32, proxy: EventLoopProxy<Msg>) {
    use webkit2gtk::{ScriptDialogType, WebViewExt};
    use wry::WebViewExtUnix;
    view.webview().connect_script_dialog(move |_, dialog| {
        let kind = match dialog.dialog_type() {
            ScriptDialogType::Confirm => "confirm",
            ScriptDialogType::Prompt => "prompt",
            ScriptDialogType::BeforeUnloadConfirm => "leave",
            _ => "alert",
        };
        let value = if kind == "prompt" { dialog.prompt_get_default_text() } else { None };
        let text = message(dialog.message().unwrap_or_default().into());
        let id = keep(dialog.clone()); // kept, the page waits for its close()
        let _ = proxy.send_event(Msg::Dialog(Dialog { tab, id, kind, url: None, text, value: value.unwrap_or_default().into() }));
        true
    });
}

/// For an AI (mcp.rs): answers right away, with no unless `reply` says otherwise, and tells what was asked.
#[cfg(not(target_os = "macos"))]
pub(crate) fn answer_alone(d: Dialog, reply: Option<&str>) -> String {
    let reply = if matches!(d.kind, "alert" | "leave") { Some("") } else { reply.filter(|r| !r.eq_ignore_ascii_case("no")) };
    answer(d.id, reply);
    let how = match (d.kind, reply) {
        ("alert" | "leave", _) => "",
        (_, None) => " It was answered with no; do it again with answer to say otherwise.",
        _ => " It was answered as you said.",
    };
    format!("The page showed a pop-up ({}): “{}”.{how}", d.kind, d.text)
}

/// Lets the page go on: with OK (and a prompt's text), or Cancel for None.
#[cfg(target_os = "windows")]
fn answer(id: u32, ok: Option<&str>) {
    let Some((args, deferral)) = ASKED.with(|a| a.borrow_mut().1.remove(&id)) else { return };
    // SAFETY: COM calls on what WebView2 handed over, on its thread. They fail harmlessly once the page is gone.
    unsafe {
        if let Some(text) = ok {
            let _ = args.SetResultText(&windows::core::HSTRING::from(text));
            let _ = args.Accept();
        }
        let _ = deferral.Complete();
    }
}

#[cfg(target_os = "linux")]
fn answer(id: u32, ok: Option<&str>) {
    use webkit2gtk::ScriptDialogType;
    let Some(dialog) = ASKED.with(|a| a.borrow_mut().1.remove(&id)) else { return };
    match dialog.dialog_type() {
        ScriptDialogType::Confirm | ScriptDialogType::BeforeUnloadConfirm => dialog.confirm_set_confirmed(ok.is_some()),
        ScriptDialogType::Prompt => {
            if let Some(text) = ok {
                dialog.prompt_set_text(text);
            }
        }
        _ => {}
    }
    dialog.close();
}

#[cfg(target_os = "macos")]
fn answer(_id: u32, _ok: Option<&str>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silenced_page_shows_no_more_but_still_asks_before_leaving() {
        let mut all = Dialogs::default();
        let new = |tab, id, kind| Dialog { tab, id, kind, url: None, text: String::new(), value: String::new() };
        assert!(all.push(new(1, 1, "alert")).is_none());
        assert!(all.push(new(2, 2, "confirm")).is_none());
        all.shown.insert(1, SILENCED);
        assert_eq!(all.push(new(1, 3, "alert")).map(|d| d.id), Some(3), "refused, to be answered");
        assert!(all.push(new(1, 4, "leave")).is_none());
        assert_eq!(all.shown[&1], SILENCED);
        assert_eq!(all.take(|tab| tab == 1).iter().map(|d| d.id).collect::<Vec<_>>(), [1, 4]);
        assert_eq!(all.waiting.iter().map(|d| d.id).collect::<Vec<_>>(), [2], "the other tab's stays");
    }
}
