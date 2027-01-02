//! Scripts Nook injects into every web page (see Win::build_view). They live in src/js so editors and
//! `node --check` can read them; script! still compiles them into the binary (see build.rs).

/// A script from src/js, packed: `String::from` and `{}` unpack it, which takes far less than opening a tab.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Script(pub(crate) &'static [u8]);

impl From<Script> for String {
    fn from(script: Script) -> String {
        crate::pages::unpack(script.0)
    }
}

impl std::fmt::Display for Script {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&String::from(*self))
    }
}

/// Keyboard shortcuts, and links clicked for a new tab. Injected into the sidebar and every page, since whichever webview has focus gets the keys.
/// Pages can post these messages themselves, so Nook only takes them from the tab you're looking at.
pub(crate) const SHORTCUTS_JS: Script = script!("js/shortcuts.js");

/// Shortcut messages a web page may send (see SHORTCUTS_JS).
pub(crate) const PAGE_SHORTCUTS: &[&str] = &[
    "new", "close", "focus", "reopen", "window", "private", "devtools", "prev", "next", "reload", "find", "history",
    "downloads", "settings", "zoom", "tab", "back", "forward", "save", "print", "source", "bookmark", "bookmarks",
    "tabsearch", "marks-bar", "reader", "screenshot",
];

/// What a site says about itself as an app (apps.rs). Run once, when you ask.
pub(crate) const APP_JS: Script = script!("js/app.js");

/// Rounds the page's corners, and provides the "veil" window animations fade in to dissolve the page
/// into the browser background (CSS can't fade the native page view itself). A native webview can't be clipped from GTK (WebKit's GL drawing ignores
/// clips and window shapes), so the page paints the browser background over its own corners, lined up
/// with the sidebar layer behind it. Isolated in a closed shadow root so the site's CSS and scripts can't
/// reach it. The colors, 12px radius and 8px gap must match toolbar.css.
pub(crate) const CORNERS_JS: Script = script!("js/corners.js");

/// Find in page (Ctrl+F): highlights every match in yellow and the current one in orange, marks them on a strip
/// down the page's right edge (click a mark to jump there), and reports "current,total" for the find bar.
/// Main.rs calls window.__nookFindRun(query, backwards); an empty query clears it all.
pub(crate) const FIND_JS: Script = script!("js/find.js");

/// Right-click: tells Nook what's under the pointer, which shows its own menu (Win::context_menu). Left to the
/// engine: pages with their own menu (they cancel the event), text fields (spellcheck, paste), frames, and
/// Shift+right-click anywhere.
pub(crate) const CONTEXT_JS: Script = script!("js/context.js");

/// Saved passwords: tells Nook when a sign-in is sent or a login field gets the focus, and fills a login you pick
/// (see passwords.rs). Main frame only, on web pages only.
pub(crate) const PASSWORDS_JS: Script = script!("js/passwords.js");

/// Page translation (translate.rs): the page's language, then its text once you ask. Main frame only.
pub(crate) const TRANSLATE_JS: Script = script!("js/translate.js");

/// Reader mode (see the file). Main frame only.
pub(crate) const READER_JS: Script = script!("js/reader.js");

/// Peek: a link opened over its page (see the file). Main frame only.
pub(crate) const PEEK_JS: Script = script!("js/peek.js");

/// Picture in picture, run when asked for (platform::pip).
#[cfg(target_os = "windows")]
pub(crate) const PIP_JS: Script = script!("js/pip.js");

/// macOS: tells Nook whether the page is playing sound, for the tab's speaker and so it isn't put to sleep (the other
/// engines say so themselves: site.rs's watch_sound). Muted or paused media doesn't count. Starts at "not playing"
/// on every new page. shortcut: sees only the page's own <video> and <audio>, not Web Audio or frames.
#[cfg(target_os = "macos")]
pub(crate) const MEDIA_JS: Script = script!("js/media.js");

/// Reports the page's favicon so the tab can show it. Falls back to /favicon.ico like other browsers.
pub(crate) const ICON_JS: Script = script!("js/icon.js");

/// What an AI sees and does in a page, and what goes wrong in it (mcp.rs). Main frame only.
pub(crate) const AGENT_JS: Script = script!("js/agent.js");
pub(crate) const ERRORS_JS: Script = script!("js/errors.js");

/// YouTube's video ads (see the file). Every frame, so embeds on other sites are covered; it returns at once
/// anywhere but YouTube.
pub(crate) const YOUTUBE_JS: Script = script!("js/youtube.js");

/// The Chrome Web Store's own "Add" button (see the file).
#[cfg(target_os = "windows")]
pub(crate) const STORE_JS: Script = script!("js/store.js");

/// "Auto-redirect AMP pages" (see the file).
pub(crate) const AMP_JS: Script = script!("js/amp.js");

/// Clean links where the engine can't be asked to (see the file); T is store::TRACKERS.
#[cfg(not(target_os = "windows"))]
pub(crate) const CLEAN_JS: Script = script!("js/clean.js");

/// "Prevent fingerprinting by language": pages see just the main language instead of the whole list, which
/// tells sites apart. shortcut: off Windows, workers still see the list; Brave also varies Accept-Language, Nook doesn't.
pub(crate) const ONE_LANGUAGE_JS: &str =
    "{const one=Object.freeze([navigator.language]);Object.defineProperty(Object.getPrototypeOf(navigator),'languages',{get:()=>one,configurable:true});}";

/// "Do Not Track", for scripts that ask (Windows also sends the header: shields::install).
pub(crate) const DNT_JS: &str = "Object.defineProperty(Navigator.prototype,'doNotTrack',{get:()=>'1',configurable:true});";

/// Global Privacy Control, the same way.
pub(crate) const GPC_JS: &str = "Object.defineProperty(Object.getPrototypeOf(navigator),'globalPrivacyControl',{get:()=>true,configurable:true,enumerable:true});";
