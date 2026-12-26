//! The overlay: one small webview above the page that shows the peek sidebar, menus, prompts and address
//! suggestions (toolbar.html draws them; see showMenu there).

use crate::*;

pub(crate) const MENU_ROW: u32 = 36; // must match .item in toolbar.html
const MENU_ROW2: u32 = 52; // a row with a second line (detail), must match .item.two in toolbar.html
pub(crate) const MENU_SEP: u32 = 9; // must match .sep in toolbar.html
pub(crate) const QR_H: u32 = 232; // must match .qr in toolbar.html
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) const MENU_RADIUS: u32 = 10; // must match #menu's border-radius in toolbar.html
const SUB_W: u32 = 340; // the ⋯ menu's History panel
const SUB_GAP: u32 = 4; // between it and the menu
const PREVIEW_W: u32 = 300; // the tab preview card, must match --preview-w in toolbar.html

/// Heights of menu rows, as toolbar.html draws them.
fn rows_height(items: &[Value]) -> u32 {
    items.iter().map(|it| if it["sep"] == true { MENU_SEP } else if it["detail"].is_string() { MENU_ROW2 } else { MENU_ROW }).sum()
}

/// A menu panel's height: its title, QR code and rows (one for the empty text), 6px padding and a 1px border.
fn menu_height(spec: &Value) -> u32 {
    let items = spec["items"].as_array().map_or(&[][..], |v| v);
    let rows = if items.is_empty() { MENU_ROW } else { rows_height(items) };
    let title = if spec["title"].is_string() { 44 } else { 0 };
    let qr = if spec["qr"].is_string() { QR_H } else { 0 };
    title + qr + rows + 14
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
    /// A hovered tab's preview card, right of the full sidebar; never takes focus.
    Preview,
}

impl Win {
    /// Where the peek sidebar goes: the full sidebar's spot, over the rail and the left of the page.
    /// `width` is less while it slides out or back.
    pub(crate) fn flyout_rect(&self, width: u32) -> Rect {
        let (_, h) = self.host.size();
        rect(0, TOP_H, width.clamp(RAIL_W, SIDEBAR_W), h.saturating_sub(TOP_H))
    }

    pub(crate) fn peek(&mut self, show: bool) -> wry::Result<()> {
        if show && self.collapsed && self.overlay_mode != Overlay::Menu {
            self.overlay_mode = Overlay::Peek;
            self.overlay_at = None;
            // Drawn parked; drawer()'s first "peekw" frame brings it in.
            self.overlay.set_bounds(parked(RAIL_W, self.host.size().1.saturating_sub(TOP_H)))?;
            #[cfg(target_os = "windows")]
            round_corners(&self.overlay, &[], 1.0);
            self.overlay.evaluate_script("peeked()")
        } else if !show && self.overlay_mode == Overlay::Peek {
            self.hide_overlay()
        } else {
            Ok(())
        }
    }

    /// Hovering a tab in the full sidebar: its preview card, right of the sidebar over the page and level with the
    /// tab. toolbar.html measured it (`top`, `height`: window coordinates). Menus and suggestions come first.
    pub(crate) fn preview(&mut self, id: u32, top: u32, height: u32) -> wry::Result<()> {
        if self.collapsed || !matches!(self.overlay_mode, Overlay::Hidden | Overlay::Preview) {
            return Ok(());
        }
        let h = self.host.size().1;
        let height = height.clamp(40, 400);
        let (x, y) = (SIDEBAR_W + GAP, top.saturating_sub(6).min(h.saturating_sub(height + GAP)).max(TOP_H));
        // Already showing: moves and changes in place. Otherwise drawn parked, then brought in ("shown").
        let seq = if self.overlay_mode == Overlay::Preview {
            self.overlay_at = None;
            self.overlay.set_bounds(rect(x, y, PREVIEW_W, height))?;
            0
        } else {
            self.overlay_seq += 1;
            self.overlay_at = Some((self.overlay_seq, x, y, PREVIEW_W, height));
            self.overlay.set_bounds(parked(PREVIEW_W, height))?;
            self.overlay_seq
        };
        self.overlay_mode = Overlay::Preview;
        #[cfg(target_os = "windows")]
        round_corners(&self.overlay, &[(0, 0, PREVIEW_W, height)], self.host.window.scale_factor());
        self.overlay.evaluate_script(&format!("previewCard({id}, {x}, {y}, {seq})"))
    }

    pub(crate) fn hide_overlay(&mut self) -> wry::Result<()> {
        self.overlay_mode = Overlay::Hidden;
        self.bubble = false;
        self.over_peek = false;
        self.overlay_at = None;
        self.overlay.set_bounds(parked(SIDEBAR_W, self.host.size().1.saturating_sub(TOP_H)))
    }

    /// Closes the menu (or suggestions). One opened over the peek sidebar goes back to the sidebar, which then
    /// closes too if the pointer has left it (toolbar.html's unmenu).
    pub(crate) fn close_menu(&mut self) -> wry::Result<()> {
        if !(self.over_peek && self.overlay_mode == Overlay::Menu) {
            return self.hide_overlay();
        }
        self.over_peek = false;
        self.overlay_mode = Overlay::Peek;
        self.overlay.evaluate_script("unmenu()")?;
        // Keys go back to the page, which had them before the right-click.
        self.active_view().map_or(Ok(()), |v| v.focus())
    }

    /// A tab's menu while the peek sidebar is out: drawn inside the sidebar, which stays out under it. The overlay
    /// keeps its place and size, so the sidebar doesn't move or flicker.
    pub(crate) fn peek_menu(&mut self, mut spec: Value, x: u32, y: u32, width: u32) -> wry::Result<()> {
        let height = self.host.size().1.saturating_sub(TOP_H);
        let menu_h = menu_height(&spec);
        let x = x.min(SIDEBAR_W.saturating_sub(width + 8)).max(8);
        let y = y.saturating_sub(TOP_H).min(height.saturating_sub(menu_h + 4));
        spec["layout"] = json!([(x, y, width, menu_h)]);
        spec["peeking"] = true.into();
        self.bubble = false;
        self.over_peek = true;
        self.overlay_mode = Overlay::Menu;
        spec["at"] = json!([0, TOP_H]); // the peek sidebar's place
        self.overlay.evaluate_script(&format!("showMenu({spec}, 0)"))?;
        self.overlay.focus()
    }

    /// Shows a menu (or prompt, or suggestions) in the overlay at (x, y), kept inside the window.
    pub(crate) fn menu(&mut self, mode: Overlay, mut spec: Value, x: u32, y: u32, width: u32) -> wry::Result<()> {
        self.bubble = false;
        self.over_peek = false;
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
        // Suggestions already showing, and menus marked "update", change in place; anything else is drawn parked,
        // then comes in ("shown").
        let seq = if (mode == Overlay::Suggest || spec["update"] == true) && self.overlay_mode == mode {
            if mode != Overlay::Suggest {
                self.overlay_at = None; // placed here, so a "shown" still on its way doesn't move it back
            }
            self.overlay.set_bounds(rect(x, y, width, height))?;
            0
        } else {
            self.overlay_seq += 1;
            self.overlay_at = Some((self.overlay_seq, x, y, width, height));
            self.overlay.set_bounds(parked(width, height))?;
            self.overlay_seq
        };
        self.overlay_mode = mode;
        spec["at"] = json!([x, y]); // where the overlay will sit, so the glass lines its backdrop up with the window's
        #[cfg(target_os = "windows")]
        round_corners(&self.overlay, &[panel], self.host.window.scale_factor());
        self.overlay.evaluate_script(&format!("showMenu({spec}, {seq})"))?;
        if mode == Overlay::Menu {
            self.overlay.focus()?;
        }
        Ok(())
    }

    /// The ⋯ menu, under its button at the right end of the address row.
    /// The page's right-click menu, from CONTEXT_JS: { x, y, link, image, text }, all from the page.
    pub(crate) fn context_menu(&mut self, s: &Shared, c: &Value) -> wry::Result<()> {
        // Only web addresses: a page could put javascript: or file: here.
        let web = |key: &str| c[key].as_str().filter(|u| is_web(u)).map(str::to_string);
        let text: String = c["text"].as_str().unwrap_or("").chars().take(2000).collect();
        let item = |icon: &str, label: &str, cmd: String| json!({ "icon": icon, "label": label, "cmd": cmd });
        // Copying happens in the overlay (toolbar.html's copyText), on the click itself.
        let copy = |label: &str, value: &str| json!({ "icon": "copy", "label": label, "cmd": "menu-close", "copy": value });
        let sep = json!({ "sep": true });
        let mut items = Vec::new();
        if let Some(link) = web("link") {
            items.extend([item("external", "Open link in new tab", format!("open:{link}")), copy("Copy link address", &link), sep.clone()]);
        }
        if let Some(image) = web("image") {
            items.extend([item("image", "Open image in new tab", format!("open:{image}")), copy("Copy image address", &image), sep.clone()]);
        }
        if !text.is_empty() {
            let short: String = text.chars().take(24).collect::<String>() + if text.chars().count() > 24 { "…" } else { "" };
            let engine = s.settings.engine(self.private).1;
            items.extend([copy("Copy", &text), item("search", &format!("Search {engine} for “{short}”"), format!("search:{text}")), sep.clone()]);
        }
        // Keys as SHORTCUTS_JS maps them.
        let (m, alt) = if cfg!(target_os = "macos") { ("⌘", "⌥") } else { ("Ctrl+", "Alt+") };
        let with_kbd = |mut it: Value, k: String| {
            it["kbd"] = k.into();
            it
        };
        let mut back = with_kbd(item("back", "Back", "back".into()), format!("{alt}←"));
        let mut forward = with_kbd(item("forward", "Forward", "forward".into()), format!("{alt}→"));
        back["disabled"] = (c["back"] == false).into();
        forward["disabled"] = (c["forward"] == false).into();
        items.extend([
            back,
            forward,
            with_kbd(item("reload", "Reload", "reload".into()), format!("{m}R")),
            sep.clone(),
            with_kbd(item("download", "Save page", "save".into()), format!("{m}S")),
            with_kbd(item("print", "Print…", "print".into()), format!("{m}P")),
            item("qr", "Create QR code for this page", "qr".into()),
            sep,
            with_kbd(item("source", "View page source", "source".into()), format!("{m}U")),
            with_kbd(item("devtools", "Inspect", "devtools".into()), "F12".into()),
        ]);
        // The page's coordinates are CSS pixels inside the page, which sits at the sidebar's edge and is zoomed.
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        let at = |key: &str, from: u32| from + (c[key].as_f64().unwrap_or(0.0).max(0.0) * zoom) as u32;
        let (x, y) = (at("x", self.sidebar_w()), at("y", TOP_H));
        self.menu(Overlay::Menu, json!({ "items": items }), x, y, 280)
    }

    /// "Create QR code for this page": the code, the address and a copy button, where the ⋯ menu opens.
    pub(crate) fn qr_card(&mut self) -> wry::Result<()> {
        let Some(url) = self.tabs.get(self.active).map(|t| t.url()).filter(|u| is_web(u)) else { return Ok(()) };
        // Fails only past ~2900 bytes, more than a QR code holds.
        let Ok(code) = qrcode::QrCode::new(url.as_bytes()) else { return Ok(()) };
        let svg = code.render::<qrcode::render::svg::Color>().max_dimensions(208, 208).quiet_zone(true).build();
        // Copying keeps the card open (toolbar.html shows "Copied" for a moment); its ✕ closes it.
        let copy = json!({ "icon": "copy", "label": "Copy link", "copy": url, "done": "Copied" });
        let (w, _) = self.host.size();
        let spec = json!({ "title": "Scan to open this page", "close": true, "qr": svg, "items": [copy], "origin": "top right" });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 280), TOP_H - 6, 280)
    }

    pub(crate) fn main_menu(&mut self, s: &Shared) -> wry::Result<()> {
        let zoom = self.tabs.get(self.active).map_or(1.0, |t| t.zoom);
        let m = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        // icon: a key of toolbar.html's SVG map.
        let item = |icon: &str, label: &str, cmd: &str, kbd: String| json!({ "icon": icon, "label": label, "cmd": cmd, "kbd": kbd });
        let update = match update::state() {
            update::State::Available { version, .. } => vec![item("update", &format!("Update Nook to {version}"), "install-update", String::new()), json!({ "sep": true })],
            update::State::Ready { version } => vec![item("update", &format!("Relaunch to finish updating to {version}"), "relaunch", String::new()), json!({ "sep": true })],
            _ => vec![],
        };
        let items = [update, vec![
            item("plus", "New tab", "new", format!("{m}T")),
            item("window", "New window", "window", format!("{m}N")),
            item("private", "New private window", "private", format!("{m}Shift+N")),
            item("search", "Find in page", "find", format!("{m}F")),
            item("zoomin", "Zoom in", "zoom:in", format!("{m}+")),
            item("zoomout", "Zoom out", "zoom:out", format!("{m}−")),
            item("actual", &format!("Actual size ({}%)", (zoom * 100.0).round()), "zoom:reset", format!("{m}0")),
            // Hovering shows its submenu; choosing it opens the history page.
            json!({ "icon": "history", "label": "History", "cmd": "history", "kbd": "›", "submenu": true }),
            item("download", "Downloads", "downloads", format!("{m}J")),
            item("settings", "Settings", "settings", format!("{m},")),
            item("devtools", "Developer tools", "devtools", "F12".into()),
        ]]
        .concat();
        let (w, _) = self.host.size();
        let spec = json!({ "items": items, "origin": "top right", "sub": { "items": self.history_items(s) } });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 260), TOP_H - 6, 260)
    }

    /// Brave's downloads bubble, under the toolbar's downloads button: the newest downloads and the full list.
    /// `update` redraws it in place when a download changes while it's open.
    pub(crate) fn downloads_menu(&mut self, s: &Shared, update: bool) -> wry::Result<()> {
        let m = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let mut items: Vec<Value> = (s.downloads.iter().enumerate().rev().take(5))
            .map(|(i, d)| {
                let (detail, cmd) = match d.done {
                    None => (format!("Downloading from {}…", store::host(&d.url).unwrap_or("the web")), "downloads".into()),
                    Some(false) => ("Failed · retry it from the downloads page".into(), "downloads".into()),
                    Some(true) => ("Done · click to open".into(), format!("open-download:{i}")),
                };
                // Finished or failed ones can come off the list (as on the downloads page); running ones can't.
                let remove = d.done.map(|_| format!("forget-download:{i}"));
                json!({ "icon": "file", "label": d.name(), "detail": detail, "cmd": cmd, "remove": remove })
            })
            .collect();
        if items.is_empty() {
            items.push(json!({ "label": "Files you download show up here", "disabled": true }));
        }
        items.push(json!({ "sep": true }));
        if s.downloads.iter().any(|d| d.done.is_some()) {
            items.push(json!({ "icon": "trash", "label": "Clear all", "cmd": "clear-downloads" }));
        }
        items.push(json!({ "icon": "external", "label": "Full download history", "cmd": "downloads", "kbd": format!("{m}J") }));
        let (w, _) = self.host.size();
        let spec = json!({ "title": "Recent downloads", "items": items, "origin": "top right", "update": update });
        self.menu(Overlay::Menu, spec, w.saturating_sub(GAP + 340), TOP_H - 6, 340)?;
        self.bubble = true;
        Ok(())
    }

    /// The ⋯ menu's History submenu: the history page, then recently closed tabs and the pages visited last.
    fn history_items(&self, s: &Shared) -> Vec<Value> {
        let m = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
        let name = |title: &str, url: &str| if title.is_empty() { store::host(url).unwrap_or(url).to_string() } else { title.to_string() };
        let mut items = vec![
            json!({ "icon": "history", "label": "Open history page", "cmd": "history", "kbd": format!("{m}H") }),
            json!({ "sep": true }),
            json!({ "heading": "Recently closed" }),
        ];
        for (k, (i, c)) in s.closed.iter().enumerate().rev().take(6).enumerate() {
            let mut it = json!({ "icon": "globe", "label": name(&c.title, &c.url), "cmd": format!("reopen:{i}") });
            if valid_icon(&c.icon) {
                it["img"] = c.icon.clone().into();
            }
            if k == 0 {
                it["kbd"] = format!("{m}Shift+T").into();
            }
            items.push(it);
        }
        if s.closed.is_empty() {
            items.push(json!({ "label": "Tabs you close show up here", "disabled": true }));
        }
        if self.private {
            return items;
        }
        let list = |name| store::file(name).map(|p| store::read_list(&p)).unwrap_or_default();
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
        let Some((_, _, question)) = self.prompts.first() else { return Ok(()) };
        let spec = json!({ "title": question, "items": [
            { "label": "Allow", "cmd": "perm:allow" },
            { "label": "Block", "cmd": "perm:deny" },
        ] });
        self.menu(Overlay::Menu, spec, self.sidebar_w() + 40, TOP_H - 6, 320)
    }

    pub(crate) fn suggest(&mut self, s: &Shared, x: u32, width: u32, text: &str) -> wry::Result<()> {
        if text.trim().is_empty() {
            self.bar.evaluate_script("suggested([])")?;
            return if self.overlay_mode == Overlay::Suggest { self.hide_overlay() } else { Ok(()) };
        }
        // Like Brave's: "text – Engine" with the engine's logo, or the address itself; then history, each with
        // its site's icon (from the start page's list: history keeps none).
        let (id, engine, search) = *s.settings.engine(self.private);
        let first = if store::to_url(text, search).starts_with(search) {
            json!({ "label": text, "sub": engine, "icon": "search", "img": engine_logo(id), "cmd": format!("go:{text}"), "value": text })
        } else {
            json!({ "label": text, "icon": "globe", "cmd": format!("go:{text}"), "value": text })
        };
        let mut items = vec![first];
        // Private windows don't show history either.
        let list = |name| if self.private { Vec::new() } else { store::file(name).map(|p| store::read_list(&p)).unwrap_or_default() };
        let sites = list("sites.json");
        let icon = |url: &str| {
            let origin = store::origin(url)?;
            sites.iter().find(|s| s["url"] == origin.as_str())?["icon"].as_str().filter(|i| valid_icon(i)).map(String::from)
        };
        for e in store::suggest(&list("history.json"), text, 6) {
            let url = e["url"].as_str().unwrap_or_default();
            let title = e["title"].as_str().filter(|t| !t.is_empty()).unwrap_or(url);
            // Shown without "https://", like Brave.
            let shown = url.strip_prefix("https://").unwrap_or(url);
            let img = e["icon"].as_str().filter(|i| valid_icon(i)).map(String::from).or_else(|| icon(url));
            items.push(json!({ "label": title, "sub": shown, "hl": true, "icon": "globe", "img": img, "cmd": format!("go:{url}"), "value": url }));
        }
        let values: Vec<_> = items.iter().map(|i| i["value"].clone()).collect();
        self.bar.evaluate_script(&format!("suggested({})", Value::Array(values)))?;
        self.menu(Overlay::Suggest, json!({ "items": items, "suggest": true, "query": text }), x, TOP_H - 6, width.max(320))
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
    }

    #[test]
    fn qr_code_svg_scales() {
        let svg = qrcode::QrCode::new(b"https://example.com/").unwrap().render::<qrcode::render::svg::Color>().max_dimensions(208, 208).build();
        assert!(svg.contains("<svg") && svg.contains("viewBox"), "{}", &svg[..120]);
    }
}
