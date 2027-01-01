//! Scripts Nook injects into every web page (see Win::build_view). They live in src/js so editors and
//! `node --check` can read them; asset! still compiles them into the binary (see build.rs).

/// Keyboard shortcuts. Injected into the sidebar and every page, since whichever webview has focus gets the keys.
/// Pages can post these messages themselves, so Nook only takes them from the tab you're looking at.
pub(crate) const SHORTCUTS_JS: &str = asset!("js/shortcuts.js");

/// Shortcut messages a web page may send (see SHORTCUTS_JS).
pub(crate) const PAGE_SHORTCUTS: &[&str] = &[
    "new", "close", "focus", "reopen", "window", "private", "devtools", "prev", "next", "reload", "find", "history",
    "downloads", "settings", "zoom", "tab", "back", "forward", "save", "print", "source", "bookmark", "bookmarks",
    "tabsearch", "marks-bar", "reader",
];

/// Rounds the page's corners, and provides the "veil" window animations fade in to dissolve the page
/// into the browser background (CSS can't fade the native page view itself). A native webview can't be clipped from GTK (WebKit's GL drawing ignores
/// clips and window shapes), so the page paints the browser background over its own corners, lined up
/// with the sidebar layer behind it. Isolated in a closed shadow root so the site's CSS and scripts can't
/// reach it. The colors, 12px radius and 8px gap must match toolbar.css.
pub(crate) const CORNERS_JS: &str = asset!("js/corners.js");

/// Find in page (Ctrl+F): highlights every match in yellow and the current one in orange, marks them on a strip
/// down the page's right edge (click a mark to jump there), and reports "current,total" for the find bar.
/// Main.rs calls window.__nookFindRun(query, backwards); an empty query clears it all.
pub(crate) const FIND_JS: &str = asset!("js/find.js");

/// Right-click: tells Nook what's under the pointer, which shows its own menu (Win::context_menu). Left to the
/// engine: pages with their own menu (they cancel the event), text fields (spellcheck, paste), frames, and
/// Shift+right-click anywhere.
pub(crate) const CONTEXT_JS: &str = asset!("js/context.js");

/// Saved passwords: tells Nook when a sign-in is sent or a login field gets the focus, and fills a login you pick
/// (see passwords.rs). Main frame only, on web pages only.
pub(crate) const PASSWORDS_JS: &str = asset!("js/passwords.js");

/// Page translation (translate.rs): the page's language, then its text once you ask. Main frame only.
pub(crate) const TRANSLATE_JS: &str = asset!("js/translate.js");

/// Reader mode (see the file). Main frame only.
pub(crate) const READER_JS: &str = asset!("js/reader.js");

/// Peek: a link opened over its page (see the file). Main frame only.
pub(crate) const PEEK_JS: &str = asset!("js/peek.js");

/// Picture in picture, run when asked for (platform::pip).
#[cfg(target_os = "windows")]
pub(crate) const PIP_JS: &str = asset!("js/pip.js");

/// macOS: tells Nook whether the page is playing sound, for the tab's speaker and so it isn't put to sleep (the other
/// engines say so themselves: site.rs's watch_sound). Muted or paused media doesn't count. Starts at "not playing"
/// on every new page. shortcut: sees only the page's own <video> and <audio>, not Web Audio or frames.
#[cfg(target_os = "macos")]
pub(crate) const MEDIA_JS: &str = asset!("js/media.js");

/// Reports the page's favicon so the tab can show it. Falls back to /favicon.ico like other browsers.
pub(crate) const ICON_JS: &str = asset!("js/icon.js");

/// What an AI sees and does in a page, and what goes wrong in it (mcp.rs). Main frame only.
pub(crate) const AGENT_JS: &str = asset!("js/agent.js");
pub(crate) const ERRORS_JS: &str = asset!("js/errors.js");

/// YouTube's video ads (see the file). Every frame, so embeds on other sites are covered; it returns at once
/// anywhere but YouTube.
pub(crate) const YOUTUBE_JS: &str = asset!("js/youtube.js");

/// The Chrome Web Store's own "Add" button (see the file).
#[cfg(target_os = "windows")]
pub(crate) const STORE_JS: &str = asset!("js/store.js");

/// "Auto-redirect AMP pages" (see the file).
pub(crate) const AMP_JS: &str = asset!("js/amp.js");

/// "Prevent fingerprinting by language": pages see just the main language instead of the whole list, which
/// tells sites apart. shortcut: workers still see the list; Brave also varies Accept-Language, Nook doesn't.
pub(crate) const ONE_LANGUAGE_JS: &str =
    "{const one=Object.freeze([navigator.language]);Object.defineProperty(Navigator.prototype,'languages',{get:()=>one,configurable:true});}";

/// "Do Not Track", for scripts that ask (Windows also sends the header: platform::do_not_track).
pub(crate) const DNT_JS: &str = "Object.defineProperty(Navigator.prototype,'doNotTrack',{get:()=>'1',configurable:true});";
