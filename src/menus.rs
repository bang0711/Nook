//! The overlay: one small webview above the page that shows the peek sidebar, menus, prompts and address
//! suggestions (toolbar.js draws them; see showMenu there).

use crate::*;

pub(crate) const MENU_ROW: u32 = 36; // must match .item in toolbar.css
const MENU_ROW2: u32 = 52; // a row with a second line (detail), must match .item.two in toolbar.css
pub(crate) const MENU_SEP: u32 = 9; // must match .sep in toolbar.css
pub(crate) const QR_H: u32 = 232; // must match .qr in toolbar.css
const BOOKMARK_H: u32 = 132 + 176; // the bookmark card's picture and form, must match .bm-pic and .bm in toolbar.css
const BOOKMARK_W: u32 = 320;
const LOGIN_H: u32 = 176; // the "Save password?" card's form, .bm in toolbar.css
const SHIELDS_H: u32 = 176; // the Shields panel, .sh in toolbar.css
const SHIELDS_W: u32 = 300;
const IP_H: u32 = 206; // the "Hide my IP" panel, .ip in toolbar.css
const SITE_H: u32 = 36 + 9 + 36; // the site card's connection line, separator and Reset, .sc in toolbar.css
const SITE_ROW: u32 = 40; // and each permission
pub(crate) const SITE_W: u32 = 320;
const TABSEARCH_H: u32 = 520; // the tab search panel at most (less in a short window), .ts in toolbar.css
const TABSEARCH_W: u32 = 360;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) const MENU_RADIUS: u32 = 10; // must match #menu's border-radius in toolbar.css
const SUB_W: u32 = 340; // the ⋯ menu's History panel
const SUB_GAP: u32 = 4; // between it and the menu
const PREVIEW_W: u32 = 300; // the tab preview card, must match --preview-w in toolbar.css

/// Heights of menu rows, as toolbar.html draws them.
pub(crate) fn rows_height(items: &[Value]) -> u32 {
    items.iter().map(|it| if it["sep"] == true { MENU_SEP } else if it["detail"].is_string() { MENU_ROW2 } else { MENU_ROW }).sum()
}

/// A menu panel's height: its title, QR code and rows (one for the empty text), 6px padding and a 1px border.
fn menu_height(spec: &Value) -> u32 {
    let items = spec["items"].as_array().map_or(&[][..], |v| v);
    let rows = if let Some(h) = spec["h"].as_u64() {
        h as u32
    } else if spec["bookmark"].is_object() {
        BOOKMARK_H
    } else if spec["login"].is_object() {
        LOGIN_H
    } else if spec["shields"].is_object() {
        SHIELDS_H
    } else if spec["ip"].is_object() {
        IP_H
    } else if let Some(perms) = spec["site"]["perms"].as_array() {
        SITE_H + SITE_ROW * perms.len() as u32
    } else if let Some(h) = spec["tabsearch"]["h"].as_u64() {
        h as u32
    } else if items.is_empty() { MENU_ROW } else { rows_height(items) };
    let title = if spec["title"].is_string() { 44 } else { 0 };
    let qr = if spec["qr"].is_string() { QR_H } else { 0 };
    title + qr + rows + 14
}

/// Copied text for the address bar: a link broken over several lines is one again, and other lines go one after another.
fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let link = text.trim().lines().count() > 1 && words.first().is_some_and(|w| is_web(w)) && !text.contains(' ');
    words.join(if link { "" } else { " " }).chars().take(10_000).collect()
}

/// What the overlay webview (a second copy of toolbar.html floating over the page) is showing.
#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Overlay {
    Hidden,
    /// The expanded sidebar, while the pointer rests on the collapsed rail.
    Peek,
    /// A menu or prompt; closes when it loses focus.
    Menu,
    /// Address bar suggestions; focus stays in the address bar.
    Suggest,
    /// A hovered tab's preview card, right of the full sidebar, or a tooltip; never takes focus.
    Preview,
}

impl Win {
    /// Where the peek sidebar goes: the full sidebar's spot, over the rail and the left of the page.
    /// `width` is less while it slides out or back. On Windows it's uncovered rather than widened: a webview made wider
    /// shows a blank strip (white or black) until it has painted the new part.
    pub(crate) fn place_peek(&self, width: u32) -> wry::Result<()> {
        let (width, h) = (width.clamp(RAIL_W, self.side), self.host.size().1.saturating_sub(self.top()));
        #[cfg(target_os = "windows")]
        let width = {
            let part = [(0, 0, width, h)];
            clip(self.overlay.get(), if width < self.side { &part } else { &[] }, &[], self.host.window.scale_factor());
            self.side
        };
        self.overlay.set_bounds(rect(0, self.top(), width, h))
    }

    pub(crate) fn peek(&mut self, show: bool) -> wry::Result<()> {
        if show && self.rail() && self.overlay_mode != Overlay::Menu {
            self.overlay_mode = Overlay::Peek;
            self.overlay_at = None;
            // Drawn parked; drawer()'s first "peekw" frame brings it in.
            let width = if cfg!(target_os = "windows") { self.side } else { RAIL_W }; // see place_peek
            self.overlay.set_bounds(parked(width, self.host.size().1.saturating_sub(self.top())))?;
            #[cfg(target_os = "windows")]
            round_corners(self.overlay.get(), &[], 1.0);
            self.overlay.evaluate_script("peeked()")
        } else if !show && self.overlay_mode == Overlay::Peek {
            self.hide_overlay()
        } else {
            Ok(())
        }
    }

    /// Hovering a tab in the full sidebar: its preview card, right of the sidebar over the page and level with the
    /// tab; with the tabs on top, under the tab, at `left`. toolbar.js measured it (`left`, `top`, `height`: window
    /// coordinates). Menus and suggestions come first.
    pub(crate) fn preview(&mut self, id: u32, left: u32, top: u32, height: u32) -> wry::Result<()> {
        if self.rail() || !matches!(self.overlay_mode, Overlay::Hidden | Overlay::Preview) {
            return Ok(());
        }
        let (w, h) = self.host.size();
        let height = height.clamp(40, 400);
        let (x, y) = if self.on_top {
            (left.min(w.saturating_sub(PREVIEW_W + GAP)), top)
        } else {
            (self.side + GAP, top.saturating_sub(6).min(h.saturating_sub(height + GAP)).max(self.top()))
        };
        self.card(&format!("previewCard({id}"), x, y, PREVIEW_W, height)
    }

    /// The tooltip of something in the toolbar's page, which measured and placed it (toolbar.js's drawTip): "x,y,w,h,[text, shortcut]".
    pub(crate) fn tip(&mut self, arg: &str) -> wry::Result<()> {
        if !matches!(self.overlay_mode, Overlay::Hidden | Overlay::Preview) {
            return Ok(());
        }
        let mut parts = arg.splitn(5, ',');
        let mut next = || parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        let (x, y, w, h) = (next(), next(), next().clamp(10, 400), next().clamp(10, 400));
        self.card(&format!("tipCard({}", serde_json::from_str::<Value>(parts.next().unwrap_or_default()).unwrap_or_default()), x, y, w, h)
    }

    /// A card in the overlay that never takes the focus. `script`: its function in toolbar.js and what it shows.
    fn card(&mut self, script: &str, x: u32, y: u32, w: u32, h: u32) -> wry::Result<()> {
        let seq = self.place_overlay(self.overlay_mode == Overlay::Preview, x, y, w, h)?;
        self.overlay_mode = Overlay::Preview;
        #[cfg(target_os = "windows")]
        round_corners(self.overlay.get(), &[(0, 0, w, h)], self.host.window.scale_factor());
        self.overlay.evaluate_script(&format!("{script}, {x}, {y}, {seq}, {w}, {h})"))
    }

    /// Puts the overlay at its place. What it already shows (`open`) moves and changes there; anything else is drawn
    /// parked, then comes in when it's ready ("shown"), wherever its place is by then. Returns the number toolbar.js
    /// says that with, or 0 for a change.
    fn place_overlay(&mut self, open: bool, x: u32, y: u32, w: u32, h: u32) -> wry::Result<u32> {
        if open && self.overlay_at.is_none() {
            self.overlay.set_bounds(rect(x, y, w, h))?;
            return Ok(0);
        }
        self.overlay_seq += !open as u32;
        self.overlay_at = Some((self.overlay_seq, x, y, w, h));
        self.overlay.set_bounds(parked(w, h))?;
        Ok(if open { 0 } else { self.overlay_seq })
    }

    pub(crate) fn hide_overlay(&mut self) -> wry::Result<()> {
        self.let_go()?;
        self.close_popup()?;
        if self.overlay_mode == Overlay::Peek || self.over_peek.is_some() {
            self.overlay.evaluate_script("document.body.classList.remove('open')")?; // see peeked()
        }
        if self.overlay_mode == Overlay::Menu {
            self.bar.evaluate_script("menuIs(false)")?;
        }
        self.overlay_mode = Overlay::Hidden;
        self.over_panel = false;
        self.dialog = None;
        self.bubble = false;
        self.logins = false;
        self.ip_card = false;
        self.older = Default::default(); // not kept: what's in it may be deleted meanwhile
        self.over_peek = None;
        self.overlay_at = None;
        self.overlay.set_bounds(parked(self.side, self.host.size().1.saturating_sub(self.top())))
    }

    /// Keeps what the menu just opened is for lit, as if still hovered, until it closes: "t<tab id>", "g<group id>",
    /// "u<bookmark's url>" or "f<bookmarks folder>". In both webviews: the peek sidebar is in the overlay.
    pub(crate) fn hold(&mut self, key: &str) -> wry::Result<()> {
        self.held = !key.is_empty();
        let script = format!("hold({})", json!(key));
        self.bar.evaluate_script(&script)?;
        self.overlay.evaluate_script(&script)
    }

    fn let_go(&mut self) -> wry::Result<()> {
        if let (Some(n), Some(view)) = (self.page_menu.take(), self.active_view()) {
            view.evaluate_script(&format!("window.__nookMenuClosed?.({n})"))?;
        }
        if self.held { self.hold("") } else { Ok(()) }
    }

    /// Closes the menu (or suggestions). One opened over the peek sidebar goes back to the sidebar, which then
    /// closes too if the pointer has left it (toolbar.js's unmenu).
    pub(crate) fn close_menu(&mut self) -> wry::Result<()> {
        if !(self.over_peek.is_some() && self.overlay_mode == Overlay::Menu) {
            return self.hide_overlay();
        }
        self.let_go()?;
        self.over_peek = None;
        self.overlay_at = None;
        self.overlay_mode = Overlay::Peek;
        self.place_peek(self.side)?; // back from peek_menu's width
        self.overlay.evaluate_script("unmenu()")?;
        // Keys go back to the page, which had them before the right-click.
        self.active_view().map_or(Ok(()), |v| v.focus())
    }

    /// A tab's menu while the peek sidebar is out: beside the sidebar, which stays out under it. The overlay widens
    /// to the right to hold both (its left part doesn't move, so the sidebar doesn't flicker); close_menu narrows it.
    pub(crate) fn peek_menu(&mut self, mut spec: Value, y: u32, width: u32) -> wry::Result<()> {
        self.let_go()?;
        let height = self.host.size().1.saturating_sub(self.top());
        let menu_h = menu_height(&spec);
        let panel = (self.side - GAP / 2, y.saturating_sub(self.top()).min(height.saturating_sub(menu_h + 4)), width, menu_h);
        spec["layout"] = json!([panel]);
        spec["peeking"] = true.into();
        self.bubble = false;
        self.over_peek = Some(panel);
        self.overlay_mode = Overlay::Menu;
        spec["at"] = json!([0, self.top(), panel.0 + width, height]); // the peek sidebar's place
        // Windows can't see through the overlay: clipped to the sidebar, and to the menu too once that's ready
        // ("shown"), the page shows around them. Elsewhere the menu is see-through until then.
        #[cfg(target_os = "windows")]
        clip(self.overlay.get(), &[(0, 0, self.side, height)], &[], self.host.window.scale_factor());
        self.overlay.set_bounds(rect(0, self.top(), panel.0 + width, height))?;
        self.overlay_seq += 1;
        self.overlay_at = Some((self.overlay_seq, 0, self.top(), panel.0 + width, height));
        self.overlay.evaluate_script(&format!("showMenu({spec}, {})", self.overlay_seq))?;
        self.overlay.focus()
    }

    /// Shows a menu (or prompt, or suggestions) in the overlay at (x, y), kept inside the window.
    pub(crate) fn menu(&mut self, mode: Overlay, mut spec: Value, x: u32, y: u32, width: u32) -> wry::Result<()> {
        self.let_go()?;
        self.bubble = false;
        self.logins = false;
        self.ip_card = false;
        self.over_peek = None;
        self.over_panel = false;
        self.dialog = spec["dialog"]["id"].as_u64().map(|id| id as u32);
        let (w, h) = self.host.size();
        let menu_h = menu_height(&spec);
        let (mut x, mut width, mut height) = (x, width, menu_h);
        let mut panel = (0, 0, width, menu_h); // the menu's own panel, where the overlay is clipped on Windows
        // A submenu (spec.sub, opened from the item marked "submenu") goes to the menu's left. Its room is part
        // of the overlay from the start, so showing it on hover needs no resize. Panels: x, y, w, h in the overlay.
        let sub_w = SUB_W.min(x.saturating_sub(GAP + SUB_GAP));
        if spec["sub"].is_object() && sub_w >= 200 {
            let sub_h = menu_height(&spec["sub"]).min(h.saturating_sub(y + 4));
            let items = spec["items"].as_array().map_or(&[][..], |v| v);
            let at = items.iter().position(|it| it["submenu"] == true).unwrap_or(0);
            // Level with its item, moved up when it would run past the window's bottom.
            let top = rows_height(&items[..at]).min(h.saturating_sub(y + sub_h + 4));
            panel.0 = sub_w + SUB_GAP;
            spec["layout"] = json!([panel, (0, top, sub_w, sub_h)]);
            x -= sub_w + SUB_GAP;
            width += sub_w + SUB_GAP;
            height = height.max(top + sub_h);
        }
        let x = x.min(w.saturating_sub(width + 4));
        let y = y.min(h.saturating_sub(height + 4));
        // Suggestions already showing, and menus marked "update", change in place.
        let open = (mode == Overlay::Suggest || spec["update"] == true) && self.overlay_mode == mode;
        let seq = self.place_overlay(open, x, y, width, height)?;
        self.overlay_mode = mode;
        if !open {
            self.bar.evaluate_script(&format!("menuIs({})", mode == Overlay::Menu))?;
        }
        self.menu_at = (x, y, width, height);
        spec["at"] = json!([x, y, width, height]); // where the overlay will sit, so the glass lines its backdrop up with the window's
        #[cfg(target_os = "windows")]
        round_corners(self.overlay.get(), &[panel], self.host.window.scale_factor());
        self.overlay.evaluate_script(&format!("showMenu({spec}, {seq})"))?;
        // A page can put up a dialog while you're in another program: that doesn't take the keyboard.
        if mode == Overlay::Menu && (self.dialog.is_none() || in_use(&self.host.window)) {
            self.overlay.focus()?;
        }
        Ok(())
    }

    /// The right-click menu of something in the open panel (the bookmarks), at (x, y) in the window: over the panel,
    /// which stays. The overlay grows to hold both, to the right and down only, so the panel doesn't move; toolbar.js's
    /// overMenu says when ("over-size"), and resize_menu takes it back.
    pub(crate) fn menu_over(&mut self, items: Vec<Value>, x: u32, y: u32, width: u32) -> wry::Result<()> {
        let (w, h) = self.host.size();
        let (left, top, panel_w, panel_h) = self.menu_at;
        let mut spec = json!({ "items": items });
        let height = menu_height(&spec).min(h.saturating_sub(top + 4));
        let at = (x.min(w.saturating_sub(width + 4)).saturating_sub(left), y.min(h.saturating_sub(height + 4)).saturating_sub(top), width, height);
        spec["layout"] = json!([(0, 0, panel_w, panel_h), at]);
        self.over_panel = true;
        self.overlay.evaluate_script(&format!("overMenu({spec})"))
    }

    /// The open card is `rows` px tall now, without its padding (the bookmarks panel's, as its folders open).
    /// `shown`: how much of that Windows shows, while a folder slides open or shut.
    #[cfg_attr(not(target_os = "windows"), allow(unused_variables))]
    pub(crate) fn resize_menu(&mut self, rows: u32, shown: u32) -> wry::Result<()> {
        if self.overlay_mode != Overlay::Menu {
            return Ok(());
        }
        let (x, y, width, _) = self.menu_at;
        let height = (rows + 14).min(self.host.size().1.saturating_sub(y + GAP));
        self.menu_at.3 = height;
        self.over_panel = false;
        #[cfg(target_os = "windows")]
        round_corners(self.overlay.get(), &[(0, 0, width, height.min(shown + 14))], self.host.window.scale_factor());
        match &mut self.overlay_at {
            Some(at) => { // still drawn off the window: it comes in at this size
                at.4 = height;
                self.overlay.set_bounds(parked(width, height))
            }
            None => self.overlay.set_bounds(rect(x, y, width, height)),
        }
    }

    /// The ⋯ menu, under its button at the right end of the address row.
    /// The page's right-click menu, from CONTEXT_JS: { x, y, link, image, text }, all from the page.
    pub(crate) fn context_menu(&mut self, s: &Shared, c: &Value) -> wry::Result<()> {
        // Only web addresses: a page could put javascript: or file: here.
        let web = |key: &str| c[key].as_str().filter(|u| is_web(u)).map(str::to_string);
        let text: String = c["text"].as_str().unwrap_or("").chars().take(2000).collect();
        let item = |icon: &str, label: &str, cmd: String| json!({ "icon": icon, "label": label, "cmd": cmd });
        // Copying happens in the overlay (toolbar.js's copyText), on the click itself.
        let copy = |label: &str, value: &str| json!({ "icon": "copy", "label": label, "cmd": "menu-close:here", "copy": value });
        let sep = json!({ "sep": true });
        let mut items = Vec::new();
        if let Some(link) = web("link") {
            items.extend([item("external", "Open link in new tab", format!("open:{link}")), item("peek", "Peek at link", format!("peek-link:{link}")), item("split", "Open link in split view", format!("split-link:{link}")), copy("Copy link address", &link), sep.clone()]);
        }
        if let Some(image) = web("image") {
            items.extend([item("image", "Open image in new tab", format!("open:{image}")), item("image", "Copy image", format!("copy-image:{image}")), copy("Copy image address", &image), sep.clone()]);
        }
        // shortcut: not the ones a page makes itself (blob:), which only it can read.
        if let Some(image) = c["image"].as_str().filter(|u| cfg!(target_os = "windows") && u.starts_with("data:image/") && u.contains(";base64,")) {
            items.extend([item("image", "Copy image", format!("copy-image:{image}")), sep.clone()]); // in the page itself: no address
        }
        items.retain(|it| cfg!(target_os = "windows") || it["label"] != "Copy image");
        if cfg!(target_os = "windows") && c["video"] == true {
            items.extend([item("pip", "Picture in picture", "pip".into()), sep.clone()]);
        }
        if !text.is_empty() {
            let short: String = text.chars().take(24).collect::<String>() + if text.chars().count() > 24 { "…" } else { "" };
            let engine = s.settings.engine(self.private).1;
            items.extend([copy("Copy", &text), item("search", &format!("Search {engine} for “{short}”"), format!("search:{text}")), sep.clone()]);
        }
        let with_kbd = |mut it: Value| {
            it["kbd"] = s.settings.key(it["cmd"].as_str().unwrap_or("")).into();
            it
        };
        let mut back = with_kbd(item("back", "Back", "back".into()));
        let mut forward = with_kbd(item("forward", "Forward", "forward".into()));
        back["disabled"] = (c["back"] == false).into();
        forward["disabled"] = (c["forward"] == false).into();
        items.extend([
            back,
            forward,
            with_kbd(item("reload", "Reload", "reload".into())),
            sep.clone(),
            with_kbd(item("download", "Save page", "save".into())),
            with_kbd(item("print", "Print…", "print".into())),
            item("qr", "Create QR code for this page", "qr".into()),
        ]);
        if let Some(reader) = self.tabs.get(self.active).map(|t| t.reader).filter(|r| *r > 0) {
            items.push(with_kbd(item("reader", if reader == 2 { "Close reader mode" } else { "Reader mode" }, "reader".into())));
        }
        items.extend(self.translate_item(s));
        items.extend([
            sep,
            with_kbd(item("source", "View page source", "source".into())),
            with_kbd(item("devtools", "Inspect", "devtools".into())),
        ]);
        if self.app.is_some() {
            items.retain(|it| !it["cmd"].as_str().is_some_and(|c| c.starts_with("peek-") || c.starts_with("split-"))); // it has one page
        }
        // The page's coordinates are CSS pixels inside the page, which sits at the sidebar's edge and is zoomed.
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        let at = |key: &str, from: u32| from + (c[key].as_f64().unwrap_or(0.0).max(0.0) * zoom) as u32;
        let (x, y) = (at("x", self.page_span().0), at("y", self.page_top()));
        self.menu(Overlay::Menu, json!({ "items": items }), x, y, 280)?;
        self.page_menu = c["n"].as_u64();
        Ok(())
    }

    /// The address bar's right-click menu, at `v`'s x, y: { x, y, text: what's selected, all: whether there's any text }.
    /// `clip`: the text on the clipboard.
    pub(crate) fn field_menu(&mut self, v: &Value, clip: &str) -> wry::Result<()> {
        let at = |key: &str| v[key].as_f64().unwrap_or(0.0).max(0.0) as u32;
        let picked = v["text"].as_str().unwrap_or("");
        let clip = one_line(clip);
        let item = |icon: &str, label: String, what: &str, off: bool| json!({ "icon": icon, "label": label, "cmd": format!("url-edit:{what}"), "disabled": off });
        // Copying happens in the overlay, on the click itself (toolbar.js's copyText).
        let copy = |mut it: Value| {
            it["copy"] = picked.into();
            it
        };
        let short: String = clip.chars().take(28).collect::<String>() + if clip.chars().count() > 28 { "…" } else { "" };
        let go = if clip.is_empty() { "Paste and go".into() } else if store::is_address(&clip) { format!("Paste and go to {}", short.trim_start_matches("https://").trim_start_matches("http://")) } else { format!("Paste and search for “{short}”") };
        let m = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let kbd = |mut it: Value, key: &str| {
            it["kbd"] = format!("{m}{key}").into();
            it
        };
        let mut paste_go = item("external", go, "", clip.is_empty());
        paste_go["cmd"] = format!("go:{clip}").into();
        let items = json!([
            kbd(copy(item("cut", "Cut".into(), "cut", picked.is_empty())), "X"),
            kbd(copy(item("copy", "Copy".into(), "copy", picked.is_empty())), "C"),
            kbd(item("clipboard", "Paste".into(), &format!("paste{clip}"), clip.is_empty()), "V"),
            paste_go,
            { "sep": true },
            kbd(item("select", "Select all".into(), "all", v["all"] != true), "A"),
        ]);
        self.menu(Overlay::Menu, json!({ "items": items }), at("x"), at("y"), 300)
    }

    /// "Create QR code for this page": the code, the address and a copy button, where the ⋯ menu opens.
    pub(crate) fn qr_card(&mut self) -> wry::Result<()> {
        let Some(url) = self.tabs.get(self.active).map(|t| t.url()).filter(|u| is_web(u)) else { return Ok(()) };
        // Fails only past ~2900 bytes, more than a QR code holds.
        let Ok(code) = qrcode::QrCode::new(url.as_bytes()) else { return Ok(()) };
        let svg = code.render::<qrcode::render::svg::Color>().max_dimensions(208, 208).quiet_zone(true).build();
        // Copying keeps the card open (toolbar.js shows "Copied" for a moment); its ✕ closes it.
        let copy = json!({ "icon": "copy", "label": "Copy link", "copy": url, "done": "Copied" });
        let (w, _) = self.host.size();
        let spec = json!({ "title": "Scan to open this page", "close": true, "qr": svg, "items": [copy], "origin": "top right" });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 280), self.rows() - 6, 280)
    }

    /// The bookmark button's card, like Brave's: a picture of the page, its name and folder to edit, Remove and Done.
    /// `left`: the button's left end, which the card lines up with.
    pub(crate) fn bookmark_card(&mut self, s: &Shared, added: bool, left: u32) -> wry::Result<()> {
        let Some(tab) = self.tabs.get(self.active) else { return Ok(()) };
        let url = tab.url();
        let Some(mark) = s.bookmarks.iter().find(|b| b["url"] == url.as_str()) else { return Ok(()) };
        let folders: Vec<&Value> = s.bookmarks.iter().filter(|b| bookmarks::is_folder(b)).map(|b| &b["folder"]).collect();
        let card = json!({ "tab": tab.id, "url": url, "name": mark["title"], "folder": mark["folder"], "folders": folders });
        let title = if added { "Bookmark added" } else { "Edit bookmark" };
        let spec = json!({ "title": title, "close": true, "items": [], "bookmark": card, "origin": "top left" });
        // A fresh picture of the page for the card (the overlay's thumb() puts it in).
        if let Some(view) = self.active_view() {
            let (proxy, id) = (s.proxy.clone(), tab.id);
            snapshot(view, move |pic| drop(proxy.send_event(Msg::Thumb(id, pic))));
        }
        self.menu(Overlay::Menu, spec, left.saturating_sub(8), self.rows() - 6, BOOKMARK_W)
    }

    /// The Shields panel, under its button (`right`: the button's right edge; 0 redraws it where it is): Shields up
    /// or down on this site, and what they blocked on this page (Windows).
    pub(crate) fn shields_card(&mut self, s: &Shared, right: u32) -> wry::Result<()> {
        let Some(tab) = self.tabs.get(self.active) else { return Ok(()) };
        let url = tab.url();
        if !is_web(&url) || internal(&url).is_some() {
            return Ok(());
        }
        let card = json!({
            "site": store::host(&url).unwrap_or(""),
            "up": s.settings.shields_up(&url),
            "blocked": tab.blocked.0.load(std::sync::atomic::Ordering::Relaxed),
            "count": cfg!(target_os = "windows"),
        });
        let update = right == 0 && self.overlay_mode == Overlay::Menu;
        if right > 0 {
            self.shields_right = right;
        }
        let spec = json!({ "title": "Shields", "close": true, "items": [], "shields": card, "origin": "top right", "update": update });
        let x = if self.shields_right > 0 { self.shields_right + 8 } else { self.host.size().0.saturating_sub(GAP) };
        self.menu(Overlay::Menu, spec, x.saturating_sub(SHIELDS_W), self.rows() - 6, SHIELDS_W)
    }

    /// The "Hide my IP" panel, under its button (`right`: the button's right edge; 0 redraws it where it is).
    pub(crate) fn hide_ip_card(&mut self, right: u32) -> wry::Result<()> {
        let update = right == 0 && self.ip_card;
        if right > 0 {
            self.shields_right = right;
        }
        let spec = json!({ "title": "Hide my IP", "close": true, "items": [], "ip": tor::to_json(), "origin": "top right", "update": update });
        self.menu(Overlay::Menu, spec, (self.shields_right + 8).saturating_sub(SHIELDS_W), self.rows() - 6, SHIELDS_W)?;
        self.ip_card = true;
        Ok(())
    }

    /// Tab search (its toolbar button, or Ctrl+Shift+A): this window's tabs, then recently closed ones, which
    /// toolbar.js filters as you type. Under its button, the toolbar's second (8px padding, 32px buttons, 2px gaps).
    /// shortcut: one window's tabs, not every window's as in Brave; fine while most people use one window.
    pub(crate) fn tab_search(&mut self, s: &Shared, update: bool) -> wry::Result<()> {
        let name = |title: &str, url: &str| if title.is_empty() { store::host(url).unwrap_or(url).to_string() } else { title.to_string() };
        let row = |title: &str, url: &str, icon: &str, cmd: String| {
            // Sites by their host, Nook's pages as nook://name (the start page's address shows empty elsewhere).
            let detail = match internal(url) {
                Some(name) => format!("nook://{name}"),
                None => store::host(url).unwrap_or(url).to_string(),
            };
            let mut it = json!({ "label": name(title, url), "detail": detail, "icon": "globe", "cmd": cmd });
            if valid_icon(icon) {
                it["img"] = icon.into();
            }
            it
        };
        let open: Vec<_> = self.tabs.iter().enumerate().map(|(i, t)| {
            let mut it = row(&t.title, &t.url(), &t.icon, format!("switch:{i}"));
            if let Some(space) = s.settings.spaces.iter().find(|x| x.id == t.space && x.id != self.space) {
                it["detail"] = format!("{} · {}", space.name, it["detail"].as_str().unwrap_or("")).into();
            }
            it["remove"] = format!("tabsearch-close:{i}").into();
            it["active"] = (i == self.active).into();
            it
        }).collect();
        let closed: Vec<_> = s.closed.iter().enumerate().rev().take(10).map(|(i, c)| {
            let mut it = c.item(|title, url, icon| row(title, url, icon, String::new()));
            it["cmd"] = format!("reopen:{i}").into();
            it
        }).collect();
        let h = TABSEARCH_H.min(self.host.size().1.saturating_sub(self.rows() + GAP));
        let spec = json!({ "items": [], "tabsearch": { "open": open, "closed": closed, "h": h - 14 }, "origin": "top left", "update": update });
        // Under its button, which has the sidebar's before it, unless that's hidden or the tabs are on top.
        let second = s.settings.tab_search_button && !self.on_top && !s.settings.hidden_buttons.iter().any(|b| b == "collapse");
        let x = if second { GAP + 34 } else { GAP };
        self.menu(Overlay::Menu, spec, x - 4, self.rows() - 6, TABSEARCH_W)
    }

    /// The toolbar's right-click menu: which buttons it shows, in their order. `at` is None when an item was just
    /// switched, which redraws the menu where it is.
    pub(crate) fn toolbar_menu(&mut self, s: &Shared, at: Option<(u32, u32)>) -> wry::Result<()> {
        let hidden = &s.settings.hidden_buttons;
        let own = |id: &str, label: &str, key: &str, on: bool| json!({ "icon": id, "label": label, "on": on, "cmd": format!("toolbar-set:{key}={}", u8::from(!on)) });
        let item = |id: &str, label: &str| {
            let on = !hidden.iter().any(|b| b == id);
            let mut list: Vec<&str> = hidden.iter().map(String::as_str).filter(|b| *b != id).collect();
            if on {
                list.push(id);
            }
            json!({ "icon": id, "label": label, "on": on, "cmd": format!("toolbar-set:hidden_buttons={}", list.join(",")) })
        };
        // These two aren't always there to see, even when they're on.
        let sometimes = |mut it: Value, when: &str| {
            it["sub"] = when.into();
            it
        };
        let mut items = vec![json!({ "heading": "Show in the toolbar" })];
        if !self.on_top {
            items.push(item("collapse", "Sidebar"));
        }
        items.extend([
            own("tabsearch", "Tab search", "tab_search_button", s.settings.tab_search_button),
            item("back", "Back"),
            item("forward", "Forward"),
            item("reload", "Reload"),
            own("home", "Home", "home_button", s.settings.home_button),
            item("star", "Bookmark this tab"),
            sometimes(item("shields", "Shields"), "on websites"),
            item("hide-ip", "Hide my IP"),
            item("all-exts", "Extensions"),
            item("all-marks", "All bookmarks"),
            sometimes(item("dl", "Downloads"), "when there are any"),
            json!({ "sep": true }),
            sometimes(json!({ "icon": "window", "label": "Bookmarks bar", "on": self.bar_on(), "cmd": "marks-bar" }), if self.bar_empty { "when not empty" } else { "" }),
        ]);
        items.retain(|it| tor::HERE || it["label"] != "Hide my IP");
        items.retain(|it| (cfg!(target_os = "windows") && !self.private) || it["label"] != "Extensions");
        let (x, y) = at.unwrap_or((self.menu_at.0, self.menu_at.1));
        self.menu(Overlay::Menu, json!({ "items": items, "update": at.is_none() }), x, y, 270)
    }

    /// After a sign-in: "Save password?" (or "Update password?") with the username and password to check, under
    /// the ⋯ menu's button. App remembers which site it's for.
    pub(crate) fn login_card(&mut self, origin: &str, username: &str, password: &str, update: bool) -> wry::Result<()> {
        let title = if update { "Update password?" } else { "Save password?" };
        let site = store::host(origin).unwrap_or(origin);
        let login = json!({ "site": site, "username": username, "password": password, "update": update });
        let spec = json!({ "title": title, "close": true, "items": [], "login": login, "origin": "top right" });
        let (w, _) = self.host.size();
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + BOOKMARK_W), self.rows() - 6, BOOKMARK_W)
    }

    /// The saved logins for the site, under the login field that got the focus (PASSWORDS_JS's `{x, y, w}`, the
    /// field's bottom left and width in the page). Shown like address suggestions: the focus stays in the page.
    pub(crate) fn login_list(&mut self, s: &Shared, origin: &str, c: &Value) -> wry::Result<()> {
        let logins = s.vault.matching(origin);
        if logins.is_empty() || self.overlay_mode == Overlay::Menu {
            return Ok(());
        }
        let mut items: Vec<Value> = logins
            .iter()
            .map(|(i, l)| {
                let name = l["username"].as_str().filter(|u| !u.is_empty()).unwrap_or("No username");
                json!({ "icon": "key", "label": name, "sub": "••••••••", "cmd": format!("pw-fill:{i}") })
            })
            .collect();
        items.extend([json!({ "sep": true }), json!({ "icon": "key", "label": "Manage passwords", "cmd": "passwords" })]);
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        let at = |key: &str, from: u32| from + (c[key].as_f64().unwrap_or(0.0).max(0.0) * zoom) as u32;
        let width = (c["w"].as_f64().unwrap_or(0.0) * zoom).clamp(260.0, 420.0) as u32;
        self.typing.2.clear(); // late address suggestions mustn't replace these
        self.menu(Overlay::Suggest, json!({ "items": items, "suggest": true }), at("x", self.page_span().0), at("y", self.page_top()) + 4, width)?;
        self.logins = true;
        Ok(())
    }

    pub(crate) fn main_menu(&mut self, s: &Shared) -> wry::Result<()> {
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        // icon: a key of toolbar.js's SVG map.
        let item = |icon: &str, label: &str, cmd: &str| json!({ "icon": icon, "label": label, "cmd": cmd, "kbd": s.settings.key(cmd) });
        if let Some(app) = &self.app {
            let items = json!([
                item("external", "Open in a tab", "app-tab"), item("window", "New Nook window", "window"), { "sep": true },
                item("search", "Find in page", "find"), item("zoomin", "Zoom in", "zoom:in"), item("zoomout", "Zoom out", "zoom:out"),
                item("actual", &format!("Actual size ({}%)", (zoom * 100.0).round()), "zoom:reset"), item("print", "Print", "print"),
                item("download", "Downloads", "downloads"), item("settings", "Settings", "settings"), { "sep": true },
                item("trash", &format!("Uninstall {}", app.name), "app-remove"),
            ]);
            return self.menu(Overlay::Menu, json!({ "items": items, "origin": "top right" }), self.host.size().0.saturating_sub(GAP + 260), self.rows() - 6, 260);
        }
        let update = match update::state() {
            update::State::Available { version, .. } => vec![item("update", &format!("Update Nook to {version}"), "install-update"), json!({ "sep": true })],
            update::State::Ready { version } => vec![item("update", &format!("Relaunch to finish updating to {version}"), "relaunch"), json!({ "sep": true })],
            _ => vec![],
        };
        #[cfg(target_os = "windows")]
        let recording = self.recording.is_some();
        #[cfg(not(target_os = "windows"))]
        let recording = false;
        let mut items = [update, vec![
            item("plus", "New tab", "new"),
            item("window", "New window", "window"),
            item("private", "New private window", "private"),
            item("space", "New workspace", "space-new"),
            item("search", "Find in page", "find"),
            item("zoomin", "Zoom in", "zoom:in"),
            item("zoomout", "Zoom out", "zoom:out"),
            item("actual", &format!("Actual size ({}%)", (zoom * 100.0).round()), "zoom:reset"),
            item("screenshot", "Take a screenshot", "screenshot"),
            item(if recording { "stop-square" } else { "camera" }, if recording { "Stop recording" } else { "Record screen" }, "record"),
            // Hovering shows its submenu; choosing it opens the history page.
            json!({ "icon": "history", "label": "History", "cmd": "history", "kbd": "›", "submenu": true }),
            item("bookmarks", "Bookmarks", "bookmarks"),
            item("key", "Passwords", "passwords"),
            item("download", "Downloads", "downloads"),
            item("puzzle", "Extensions", "extensions"),
            item("settings", "Settings", "settings"),
            item("fullscreen", "Full screen", "fullscreen"),
            item("devtools", "Developer tools", "devtools"),
        ]]
        .concat();
        if cfg!(not(target_os = "macos")) && let Some(it) = items.iter_mut().find(|it| it["cmd"] == "fullscreen") {
            it["kbd"] = "F11".into();
        }
        items.retain(|it| !self.private || it["cmd"] != "space-new");
        if let (Some((label, cmd)), Some(at)) = (self.app_item(), items.iter().position(|it| it["cmd"] == "find")) {
            items.insert(at, item("app", &label, &cmd));
        }
        items.retain(|it| cfg!(target_os = "windows") || !["extensions", "screenshot", "record"].iter().any(|c| it["cmd"] == *c));
        let (w, _) = self.host.size();
        let spec = json!({ "items": items, "origin": "top right", "sub": { "items": self.history_items(s) } });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 260), self.rows() - 6, 260)
    }

    /// Brave's downloads bubble, under the toolbar's downloads button: the newest downloads and the full list.
    /// `update` redraws it in place when a download changes while it's open.
    pub(crate) fn downloads_menu(&mut self, s: &Shared, update: bool) -> wry::Result<()> {
        let mut items: Vec<Value> = (s.downloads.iter().enumerate().rev().take(5))
            .map(|(i, d)| {
                let (detail, cmd) = match d.done {
                    None => (d.detail(), "downloads".into()),
                    Some(false) if d.cancelled => ("Cancelled".into(), "downloads".into()),
                    Some(false) => ("Failed · retry it from the downloads page".into(), "downloads".into()),
                    Some(true) => ("Done · click to open".into(), format!("open-download:{i}")),
                };
                // ✕ takes finished and failed ones off the list (as on the downloads page), and stops running ones.
                let (remove, tip) = match d.done {
                    Some(_) => (Some(format!("forget-download:{i}")), "Remove from list"),
                    None => (downloads::CAN_CANCEL.then(|| format!("cancel-download:{i}")), "Cancel download"),
                };
                json!({ "icon": "file", "label": d.name(), "detail": detail, "cmd": cmd, "remove": remove, "tip": tip })
            })
            .collect();
        if items.is_empty() {
            items.push(json!({ "label": "Files you download show up here", "disabled": true }));
        }
        items.push(json!({ "sep": true }));
        if s.downloads.iter().any(|d| d.done.is_some()) {
            items.push(json!({ "icon": "trash", "label": "Clear all", "cmd": "clear-downloads" }));
        }
        items.push(json!({ "icon": "external", "label": "Full download history", "cmd": "downloads", "kbd": s.settings.key("downloads") }));
        let (w, _) = self.host.size();
        let spec = json!({ "title": "Recent downloads", "items": items, "origin": "top right", "update": update });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 340), self.rows() - 6, 340)?;
        self.bubble = true;
        Ok(())
    }

    /// The ⋯ menu's History submenu: the history page, then what was closed recently and the pages visited last.
    fn history_items(&self, s: &Shared) -> Vec<Value> {
        let name = |title: &str, url: &str| if title.is_empty() { store::host(url).unwrap_or(url).to_string() } else { title.to_string() };
        let mut items = vec![
            json!({ "icon": "history", "label": "Open history page", "cmd": "history", "kbd": s.settings.key("history") }),
            json!({ "sep": true }),
            json!({ "heading": "Recently closed" }),
        ];
        for (k, (i, c)) in s.closed.iter().enumerate().rev().take(6).enumerate() {
            let mut it = c.item(|title, url, icon| {
                let mut it = json!({ "icon": "globe", "label": name(title, url) });
                if valid_icon(icon) {
                    it["img"] = icon.into();
                }
                it
            });
            it["cmd"] = format!("reopen:{i}").into();
            if k == 0 {
                it["kbd"] = s.settings.key("reopen").into();
            }
            items.push(it);
        }
        if s.closed.is_empty() {
            items.push(json!({ "label": "Tabs you close show up here", "disabled": true }));
        }
        if self.private {
            return items;
        }
        let list = store::saved_list;
        // History keeps no icons; the start page's sites list has one per site.
        let sites = list("sites.json");
        let icon = |url: &str| {
            let origin = store::origin(url)?;
            sites.iter().find(|s| s["url"] == origin.as_str())?["icon"].as_str().filter(|i| valid_icon(i))
        };
        let recent = list("history.json");
        let recent: Vec<_> = recent.iter().filter_map(|e| Some((e["url"].as_str()?, e["title"].as_str().unwrap_or("")))).filter(|(u, _)| is_web(u)).take(6).collect();
        if !recent.is_empty() {
            items.push(json!({ "sep": true }));
            items.push(json!({ "heading": "Recently visited" }));
            for (url, title) in recent {
                let mut it = json!({ "icon": "globe", "label": name(title, url), "cmd": format!("visit:{url}") });
                if let Some(img) = icon(url) {
                    it["img"] = img.into();
                }
                items.push(it);
            }
        }
        items
    }

    pub(crate) fn show_prompt(&mut self) -> wry::Result<()> {
        let Some((_, _, question, ..)) = self.prompts.first() else { return Ok(()) };
        let spec = json!({ "title": question, "items": [
            { "label": "Allow", "cmd": "perm:allow" },
            { "label": "Block", "cmd": "perm:deny" },
        ] });
        self.menu(Overlay::Menu, spec, self.sidebar_w() + 40, self.rows() - 6, 320)
    }

    pub(crate) fn suggest(&mut self, s: &Shared, x: u32, width: u32, text: &str) -> wry::Result<()> {
        self.typing = (x, width, text.to_string());
        if text.trim().is_empty() {
            self.bar.evaluate_script("suggested([])")?;
            return if self.overlay_mode == Overlay::Suggest { self.hide_overlay() } else { Ok(()) };
        }
        // Private windows don't show history either.
        let list = |name| if self.private { Vec::new() } else { store::saved_list(name) };
        let (sites, history) = (list("sites.json"), list("history.json"));
        let icon = |url: &str| {
            let origin = store::origin(url)?;
            sites.iter().find(|s| s["url"] == origin.as_str())?["icon"].as_str().filter(|i| valid_icon(i)).map(String::from)
        };
        // Like Brave's: an address you've been to, filled in as you type (most visited sites first); then
        // "text – Engine" with the engine's logo, or the address itself.
        let urls = |list: &[Value]| list.iter().filter_map(|e| e["url"].as_str().map(String::from)).collect::<Vec<_>>();
        let known = if self.private { Vec::new() } else { [urls(&sites), urls(&s.bookmarks), urls(&history)].concat() };
        // What Nook does itself ("dark"): first when it's called just that, with a search for the word second.
        let (named, actions) = self.action_rows(s, text);
        let inline = store::complete(text, known.iter().map(String::as_str)).filter(|_| named.is_none());
        let (id, engine, search) = *s.settings.engine(self.private);
        let mut items = Vec::new();
        let tab_icon = |t: &Value| t["icon"].as_str().filter(|i| valid_icon(i)).map(String::from);
        // Open in a tab already: Enter goes there, and the address is second.
        let open = inline.as_ref().and_then(|(_, url)| open_already(&self.others, text, url));
        items.extend(open.map(|t| tab_row(t, tab_icon(t))));
        items.extend(named);
        if let Some((shown, url)) = &inline {
            items.push(json!({ "label": shown, "icon": "globe", "img": icon(url), "cmd": format!("go:{url}"), "value": shown }));
        }
        // A search shortcut ("w cats") first, then the same words as a normal search.
        let keyed = s.settings.keyed(text);
        if let Some([words, name, url]) = &keyed {
            items.push(json!({ "label": words, "sub": name, "icon": "search", "img": icon(url), "cmd": format!("go:{url}"), "value": text }));
        }
        items.push(if keyed.is_some() {
            let plain = format!("{search}{}", store::encode_query(text.trim()));
            json!({ "label": text, "sub": engine, "icon": "search", "img": engine_logo(id), "cmd": format!("go:{plain}"), "value": plain })
        } else if store::to_url(text, search).starts_with(search) {
            json!({ "label": text, "sub": engine, "icon": "search", "img": engine_logo(id), "cmd": format!("go:{text}"), "value": text })
        } else {
            json!({ "label": text, "icon": "globe", "cmd": format!("go:{text}"), "value": text })
        });
        items.extend(actions);
        // Other open tabs with these words. A page that's open isn't suggested again below.
        let mut open: Vec<&Value> = open.into_iter().collect();
        for t in &store::suggest(&self.others, text, 3) {
            if open.len() < 2 && !open.iter().any(|o| o["url"] == t["url"]) {
                open.extend(self.others.iter().find(|o| o["id"] == t["id"]));
                items.push(tab_row(t, tab_icon(t)));
            }
        }
        let is_open = |url: &Value| open.iter().any(|t| t["url"] == *url);
        // Bookmarks, with their icon, like Brave; then history not already shown, each with its site's icon.
        let mut marks = store::suggest(&s.bookmarks, text, 3);
        marks.retain(|b| !is_open(&b["url"]));
        for b in &marks {
            let url = b["url"].as_str().unwrap_or_default();
            let title = b["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(url);
            items.push(json!({ "label": title, "sub": url.strip_prefix("https://").unwrap_or(url), "hl": true, "icon": "bookmarks", "cmd": format!("go:{url}"), "value": url }));
        }
        let mut pages = store::suggest(&history, text, 6 + marks.len());
        // Room left: older pages too. Like the engine's suggestions below, the last ones stay until the new ones are here.
        if pages.len() < 5 && !self.private {
            if self.older.0 != text {
                let (proxy, win, query, days) = (s.proxy.clone(), self.host.window.id(), text.to_string(), s.settings.history_days);
                crate::spawn(move || {
                    let found = store::file("history.json").map(|p| store::suggest_older(&p, &query, 10, store::now_secs(), days)).unwrap_or_default();
                    drop(proxy.send_event(Msg::Older(win, query, found)));
                });
            }
            let older: Vec<_> = store::suggest(&self.older.1, text, 10).into_iter().filter(|o| !pages.iter().any(|p| p["url"] == o["url"])).collect();
            pages.extend(older);
        }
        for e in pages.iter().filter(|e| !is_open(&e["url"]) && !marks.iter().any(|b| b["url"] == e["url"])).take(5 - marks.len().min(5)) {
            let url = e["url"].as_str().unwrap_or_default();
            let title = e["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(url);
            // Shown without "https://", like Brave.
            let shown = url.strip_prefix("https://").unwrap_or(url);
            let img = e["icon"].as_str().filter(|i| valid_icon(i)).map(String::from).or_else(|| icon(url));
            items.push(json!({ "label": title, "sub": shown, "hl": true, "icon": "globe", "img": img, "cmd": format!("go:{url}"), "value": url }));
        }
        // The engine's suggested searches (suggest.rs): asked for each new text, shown once they're back. Until
        // then the last ones stay while they still fit what's typed, so the list doesn't jump.
        if !self.private && s.settings.search_suggest && keyed.is_none() && !store::is_address(text) {
            if self.hints.0 != text {
                suggest::ask(&s.proxy, self.host.window.id(), id, text);
            }
            let lower = text.to_lowercase();
            let fresh = self.hints.0 == text;
            let hints = self.hints.1.iter().filter(|h| (fresh || h.to_lowercase().starts_with(&lower)) && !h.eq_ignore_ascii_case(text.trim()));
            for hint in hints.take(4) {
                items.push(json!({ "label": hint, "icon": "search", "hl": true, "cmd": format!("go:{search}{}", store::encode_query(hint)), "value": hint }));
            }
        }
        let rows: Vec<_> = items.iter().map(|i| json!([i["value"], i["cmd"]])).collect();
        let (shown, url) = inline.unwrap_or_default();
        let to = if items[0]["kbd"].is_string() { items[0]["cmd"].clone() } else { format!("go:{url}").into() };
        self.bar.evaluate_script(&format!("suggested({}, {}, {}, {to})", Value::Array(rows), json!(text), json!(shown)))?;
        self.menu(Overlay::Suggest, json!({ "items": items, "suggest": true, "query": text }), x, self.rows() - 6, width.max(320))
    }

    /// The older history's pages for `query` are here: shown if it's still what's typed.
    pub(crate) fn older_pages(&mut self, s: &Shared, query: String, pages: Vec<Value>) -> wry::Result<()> {
        if self.typing.2 != query || self.overlay_mode != Overlay::Suggest {
            return Ok(());
        }
        let same = pages == self.older.1;
        self.older = (query, pages);
        if same {
            return Ok(());
        }
        let (x, width, text) = self.typing.clone();
        self.suggest(s, x, width, &text)
    }

    /// The engine's suggestions for `query` are back: shown if it's still what's typed.
    pub(crate) fn hints(&mut self, s: &Shared, query: String, hints: Vec<String>) -> wry::Result<()> {
        if self.typing.2 != query {
            return Ok(());
        }
        self.hints = (query, hints);
        if self.overlay_mode != Overlay::Suggest {
            return Ok(());
        }
        let (x, width, text) = self.typing.clone();
        self.suggest(s, x, width, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_heights_match_the_drawn_rows() {
        // Rows 36px, separators 9px, plus 6px padding and a 1px border each side; an empty menu has its empty-text row.
        assert_eq!(menu_height(&json!({ "items": [{ "label": "a" }, { "sep": true }, { "heading": "b" }] })), 36 + 9 + 36 + 14);
        assert_eq!(menu_height(&json!({ "items": [] })), 36 + 14);
        assert_eq!(menu_height(&json!({ "title": "t", "items": [{ "label": "a" }] })), 44 + 36 + 14);
        assert_eq!(menu_height(&json!({ "items": [{ "label": "a", "detail": "b" }] })), 52 + 14, "two-line rows");
        assert_eq!(menu_height(&json!({ "title": "t", "items": [], "site": { "perms": [["camera", null], ["sound", false]] } })), 44 + 36 + 2 * 40 + 9 + 36 + 14);
        assert_eq!(menu_height(&json!({ "items": [], "tabsearch": { "h": 300 } })), 300 + 14, "tab search says its own");
    }

    #[test]
    fn qr_code_svg_scales() {
        let svg = qrcode::QrCode::new(b"https://example.com/").unwrap().render::<qrcode::render::svg::Color>().max_dimensions(208, 208).build();
        assert!(svg.contains("<svg") && svg.contains("viewBox"), "{}", &svg[..120]);
    }
}
