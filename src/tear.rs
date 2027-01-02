//! Dragging a tab out of its window, or several, or a group: a small copy of it follows the pointer, and no tab moves until it's let go.
//! A window that has nothing else to show, or hides the others, is out of sight meanwhile (steps_aside()).
//! Over another window's tabs, it's dragged among those (dropHere() in toolbar.js), and joins them there; over nothing, it gets a window of its own there;
//! back over its own, it's dragged among them again. The page moves along as it is, without loading again. toolbar.js says
//! when ("tear", then "tear-move" and "tear-end" from the webview the drag began in, which keeps the mouse).
use crate::*;
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};

/// Where a new window goes. No size: the usual one.
pub(crate) struct Place {
    pub(crate) at: PhysicalPosition<i32>,
    pub(crate) size: Option<PhysicalSize<u32>>,
}

/// What's in your hand.
pub(crate) struct Tearing {
    from: WindowId,
    /// The one you took hold of first.
    tabs: Vec<u32>,
    /// It's this whole group.
    group: Option<u32>,
    /// Its copy, in a window of its own, and from that one's corner to the pointer, in CSS pixels. None: it couldn't be made.
    chip: Option<(WebView, Host)>,
    grab: (f64, f64),
    /// What it looks like, for chip.js and the tabs it's held over.
    look: Value,
    /// Its window is out of sight, and whether that's because these are all its tabs.
    aside: Option<bool>,
    /// The window whose tabs the pointer is over.
    over: Option<WindowId>,
}

/// Room around the copy for its shadow (chip.css), and how tall it is, in CSS pixels.
const EDGE: f64 = 12.0;
const CHIP_H: f64 = 36.0;

/// Moves tabs `ids` of one window to another, pages and all. Their group goes along when it's `group` that you dragged. Of
/// them, the one you were on shows there, or else the first.
fn move_tabs(s: &mut Shared, from: &mut Win, ids: &[u32], group: Option<u32>, to: &mut Win) -> wry::Result<()> {
    let front = from.tabs.get(from.active).map(|t| t.id).filter(|id| ids.contains(id)).or(ids.first().copied());
    let new = to.free_group(s); // its number may be taken there
    let group = from.groups.iter().find(|g| Some(g.id) == group).map(|g| (g.id, Group { id: new, collapsed: false, ..g.clone() }));
    let (mut moved, mut result) = (Vec::new(), Ok(()));
    for id in ids {
        let Some(i) = from.tabs.iter().position(|t| t.id == *id) else { continue };
        if let Some(view) = &from.tabs[i].view {
            result = to.host.adopt(view);
            if result.is_err() {
                break; // it stays where it is, and so do the rest
            }
            #[cfg(target_os = "windows")]
            to.overlay.get().into_iter().for_each(|o| stack_under(view, o));
            #[cfg(not(target_os = "windows"))]
            to.overlay.get().map_or(Ok(()), |o| to.host.raise(o))?;
        }
        let mut tab = from.tabs.remove(i);
        tab.group = group.as_ref().filter(|g| tab.group == Some(g.0)).map(|_| new);
        tab.space = to.space;
        from.step_off(i);
        moved.push(tab);
    }
    if moved.is_empty() {
        return result;
    }
    let here: Vec<_> = moved.iter().map(|t| t.id).collect();
    let gone = |id: &u32| here.contains(id);
    tidy(&mut from.tabs, &mut from.groups, from.space); // only drops groups this emptied
    // Two side by side stay so if both went.
    to.pairs.extend(from.pairs.iter().filter(|p| gone(&p.0) && gone(&p.1)));
    from.pairs.retain(|p| !gone(&p.0) && !gone(&p.1));
    // What their pages are asking goes with them.
    to.dialogs.waiting.extend(from.dialogs.take(|tab| gone(&tab)));
    let (asked, kept) = std::mem::take(&mut from.prompts).into_iter().partition(|p| gone(&p.0));
    from.prompts = kept;
    let first = to.prompts.is_empty();
    to.prompts.extend::<Vec<_>>(asked);
    to.reorder(|tabs, groups| {
        groups.extend(group.map(|g| g.1));
        tabs.extend(moved); // the pinned ones stay on top
    });
    to.select(s, to.tabs.iter().position(|t| Some(t.id) == front).unwrap_or(0))?;
    if first {
        to.show_prompt()?;
    }
    if !from.tabs.is_empty() {
        from.select(s, from.active)?;
    }
    result
}

impl App {
    pub(crate) fn tear_command(&mut self, w: usize, cmd: &str, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<bool> {
        match cmd {
            "tear" => self.tear(w, arg, target)?,
            "tear-move" => self.follow(target)?,
            "tear-cancel" => self.cancel_tear()?,
            "tear-end" => {
                let from = self.wins[w].id();
                let done = self.follow(target).and_then(|_| self.let_go(target));
                self.tell_tabs(from, "settle()")?; // whatever came of it: its list waits for this
                done?;
            }
            // From the menu of a tab, several ("id,id…") or a group (its id): beside the old window.
            "tab-window" | "group-window" => {
                self.wins[w].close_menu()?;
                let mut ids = tab_ids(arg);
                let group = ids.first().copied().filter(|_| cmd == "group-window");
                if group.is_some() {
                    ids = self.wins[w].tabs.iter().filter(|t| t.group == group).map(|t| t.id).collect();
                }
                let window = &self.wins[w].host.window;
                let (at, step) = (window.outer_position().unwrap_or_default(), (40.0 * window.scale_factor()) as i32);
                self.own_window(w, &ids, group, PhysicalPosition::new(at.x + step, at.y + step), target)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Gives tabs `ids` of window `w` (and `group`, if they're all of it) a window of their own, as big as that one, unless
    /// they're alone there already.
    fn own_window(&mut self, w: usize, ids: &[u32], group: Option<u32>, at: PhysicalPosition<i32>, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let from = &self.wins[w];
        let Some(space) = from.tabs.iter().find(|t| ids.contains(&t.id)).map(|t| t.space) else { return Ok(()) };
        if from.tabs.iter().all(|t| ids.contains(&t.id)) {
            return Ok(());
        }
        let size = (!from.host.window.is_maximized()).then(|| from.host.window.inner_size());
        let mut win = Win::new(target, &mut self.s, from.private, Some(&Place { at, size }))?;
        win.space = space;
        let moved = move_tabs(&mut self.s, &mut self.wins[w], ids, group, &mut win);
        let id = win.id();
        if !win.tabs.is_empty() {
            win.finish(&mut self.s)?;
            self.wins.push(win);
        }
        moved.and_then(|_| self.focus_window(id))
    }

    /// `arg`: where on it the pointer is, how wide it is in the list, the group if it's a whole one, and the tabs' ids.
    fn tear(&mut self, w: usize, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        self.cancel_tear()?; // one whose end never came
        let mut parts = arg.splitn(5, ',');
        let mut n = parts.by_ref().take(3).map(|v| v.parse::<f64>().unwrap_or(0.0));
        let (x, y, width) = (n.next().unwrap_or(0.0), n.next().unwrap_or(0.0), n.next().unwrap_or(0.0));
        let (group, tabs) = (parts.next().and_then(|id| id.parse().ok()), tab_ids(parts.next().unwrap_or("")));
        let width = width.clamp(160.0, if group.is_some() { 240.0 } else { 400.0 }); // on top, a group is as long as all its tabs
        let win = &self.wins[w];
        let Some(tab) = win.tabs.iter().find(|t| Some(&t.id) == tabs.first()) else { return Ok(()) };
        let from = win.id();
        // Wayland doesn't say where the pointer or the windows are, nor lets an app place one: it opens where it likes.
        #[cfg(target_os = "linux")]
        if tao::platform::unix::EventLoopWindowTargetExtUnix::is_wayland(target) {
            self.own_window(w, &tabs, group, PhysicalPosition::default(), target)?;
            return self.tell_tabs(from, "settle()");
        }
        let url = tab.url();
        let host = store::origin(&url).unwrap_or_default();
        let letter = host.split("://").nth(1).map_or(host.as_str(), |h| h.trim_start_matches("www.")).chars().next().unwrap_or('N');
        let title = if tab.title.is_empty() { display_url(&url) } else { tab.title.clone() };
        let mut look = json!({ "title": if title.is_empty() { "New tab".into() } else { title }, "icon": tab.icon, "letter": letter.to_string(), "url": url, "count": tabs.len(), "grab": [x, y], "dark": win.private || win.host.window.theme() == Theme::Dark });
        if let Some(g) = win.groups.iter().find(|g| Some(g.id) == group) {
            (look["title"], look["color"]) = (g.name.as_str().into(), g.color.into());
        }
        let (grab, scale) = ((x.clamp(0.0, width) + EDGE, y.clamp(0.0, CHIP_H) + EDGE), win.host.window.scale_factor());
        let at = target.cursor_position().unwrap_or_default();
        let at = PhysicalPosition::new((at.x - grab.0 * scale) as i32, (at.y - grab.1 * scale) as i32);
        let chip = chip(target, &mut self.s, self.wins[w].private, at, width, &look).inspect_err(|e| eprintln!("nook: {e}")).ok();
        let aside = self.steps_aside(w, &tabs);
        self.tearing = Some(Tearing { from, tabs, group, chip, grab, look, aside, over: None });
        if aside.is_some() {
            out_of_sight(&self.wins[w].host.window, true);
        }
        self.follow(target)
    }

    /// Whether window `w` goes out of sight while its tabs `ids` are held, as it would cover what's behind it: they're all it
    /// shows (true), or it fills the screen and another window is there too (false).
    fn steps_aside(&self, w: usize, ids: &[u32]) -> Option<bool> {
        let (win, screen) = (&self.wins[w], |w: &Win| w.host.window.current_monitor());
        if win.tabs[..win.here()].iter().all(|t| ids.contains(&t.id)) {
            return Some(true);
        }
        let other = |o: &Win| o.id() != win.id() && o.private == win.private && !o.quitting && !o.full && !o.host.window.is_minimized() && screen(o) == screen(win);
        (win.host.window.is_maximized() && self.wins.iter().any(other)).then_some(false)
    }

    /// The copy goes where the pointer is, and the tabs under it make room.
    fn follow(&mut self, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let (Some(t), Ok(pointer)) = (&self.tearing, target.cursor_position()) else { return Ok(()) };
        let (from, was) = (t.from, t.over);
        let Some(w) = self.win_index(from) else { return self.cancel_tear() };
        if let Some((_, host)) = &t.chip {
            let scale = host.window.scale_factor();
            host.window.set_outer_position(PhysicalPosition::new((pointer.x - t.grab.0 * scale) as i32, (pointer.y - t.grab.1 * scale) as i32));
        }
        let (over, at) = self.tabs_at(pointer, w).unzip();
        if over == Some(from) {
            self.cancel_tear()?;
            return self.tell_tabs(from, "tearBack()");
        }
        if let Some(w) = was.filter(|_| was != over).and_then(|id| self.win_index(id)) {
            self.wins[w].bar.evaluate_script("dropHere()")?;
        }
        let Some(t) = &mut self.tearing else { return Ok(()) };
        t.over = over;
        if let Some((view, _)) = &t.chip {
            view.evaluate_script(&format!("within({})", over.is_some()))?; // those tabs have a copy of their own
        }
        if let (Some(w), Some((x, y))) = (over.and_then(|id| self.win_index(id)), at) {
            let look = if was == over { String::new() } else { format!(", {}", self.tearing.as_ref().map_or(&Value::Null, |t| &t.look)) };
            self.wins[w].bar.evaluate_script(&format!("dropHere({x}, {y}{look})"))?;
        }
        Ok(())
    }

    /// The end of a drag. Its window is back in sight once everything is in place.
    fn let_go(&mut self, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let Some(t) = self.tearing.take() else { return Ok(()) }; // its copy goes when this is done
        let (from, aside) = (t.from, t.aside);
        let done = self.put_down(t, target);
        self.back_in_sight(from, aside);
        done
    }

    fn back_in_sight(&self, from: WindowId, aside: Option<bool>) {
        if let (Some(w), true) = (self.win_index(from), aside.is_some()) {
            out_of_sight(&self.wins[w].host.window, false);
        }
    }

    /// What you held joins the tabs under the pointer, or gets a window there.
    fn put_down(&mut self, t: Tearing, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let Some(w) = self.win_index(t.from) else { return Ok(()) };
        let ids: Vec<_> = t.tabs.into_iter().filter(|id| self.wins[w].tabs.iter().any(|x| x.id == *id)).collect(); // a page can close itself
        if ids.is_empty() {
            return Ok(());
        }
        if let Some(to) = t.over.and_then(|id| self.win_index(id)).filter(|to| *to != w) {
            let Ok([from, to]) = self.wins.get_disjoint_mut([w, to]) else { return Ok(()) };
            let moved = move_tabs(&mut self.s, from, &ids, t.group, to);
            let id = to.id();
            let landed: Vec<_> = to.tabs.iter().filter(|x| ids.contains(&x.id)).collect();
            let group = landed.first().and_then(|x| x.group);
            let landed: Vec<_> = landed.iter().map(|x| x.id).collect();
            to.bar.evaluate_script(&if landed.is_empty() { "dropHere()".into() } else { format!("landTabs({}, {})", json!(landed), json!(group)) })?;
            if from.tabs.is_empty() {
                self.wins.remove(w);
            }
            return moved.and_then(|_| self.focus_window(id));
        }
        let (Ok(pointer), win) = (target.cursor_position(), &self.wins[w]) else { return Ok(()) };
        // On its tab, in the new window.
        let (window, scale) = (&win.host.window, win.host.window.scale_factor());
        let (x, y) = if win.on_top { (90, 20) } else { (win.sidebar_w() / 2, win.top() + 18) };
        let at = PhysicalPosition::new((pointer.x - f64::from(x) * scale) as i32, (pointer.y - f64::from(y) * scale) as i32);
        if win.tabs.len() > ids.len() {
            return self.own_window(w, &ids, t.group, at, target);
        }
        // All its window has: that one moves there.
        window.set_maximized(false);
        window.set_outer_position(at);
        Ok(())
    }

    /// It stays where it was.
    pub(crate) fn cancel_tear(&mut self) -> wry::Result<()> {
        let Some(t) = self.tearing.take() else { return Ok(()) };
        self.back_in_sight(t.from, t.aside);
        t.over.and_then(|id| self.win_index(id)).map_or(Ok(()), |w| self.wins[w].bar.evaluate_script("dropHere()"))
    }

    /// Runs `script` in both of a window's tab lists: the drag may have begun in either.
    fn tell_tabs(&self, id: WindowId, script: &str) -> wry::Result<()> {
        let Some(w) = self.win_index(id) else { return Ok(()) };
        self.wins[w].bar.evaluate_script(script)?;
        self.wins[w].overlay.evaluate_script(script)
    }

    fn focus_window(&self, id: WindowId) -> wry::Result<()> {
        let Some(w) = self.win_index(id) else { return Ok(()) };
        self.wins[w].host.window.set_focus();
        self.wins[w].active_view().map_or(Ok(()), |v| v.focus())
    }

    /// The window whose tabs are at `at`, and where that is in it, for a tab from window `w`. A private window's tabs stay among private ones.
    fn tabs_at(&self, at: PhysicalPosition<f64>, w: usize) -> Option<(WindowId, (f64, f64))> {
        let (home, aside) = (self.wins[w].id(), self.tearing.as_ref().and_then(|t| t.aside));
        // One that's out of sight comes last, and not at all when these are all its tabs: it goes where they go.
        let own = self.wins.iter().filter(|win| win.id() == home && aside != Some(true));
        let others = self.wins.iter().filter(|win| win.id() != home && win.private == self.wins[w].private && win.app.is_none() && !win.quitting && !win.full);
        others.chain(own).find_map(|win| {
            let (window, (width, height)) = (&win.host.window, win.host.size());
            let corner = window.inner_position().ok()?;
            let from = |a: f64, b: i32| (a - f64::from(b)) / window.scale_factor();
            let (x, y) = (from(at.x, corner.x), from(at.y, corner.y));
            // The title row (34px, as in toolbar.css) or the sidebar, slid out or not.
            let side = if win.overlay_mode == Overlay::Peek { win.side } else { win.sidebar_w() };
            let (right, bottom) = if win.on_top { (width, 34) } else { (side, height) };
            let here = (0.0..f64::from(right)).contains(&x) && (0.0..f64::from(bottom)).contains(&y) && (seen_at(window, at) || (aside.is_some() && win.id() == home));
            here.then_some((win.id(), (x, y)))
        })
    }
}

/// The copy of a tab that follows the pointer: `look` is what chip.js shows. Clicks go through it.
fn chip(target: &EventLoopWindowTarget<Msg>, s: &mut Shared, private: bool, at: PhysicalPosition<i32>, width: f64, look: &Value) -> wry::Result<(WebView, Host)> {
    let size = LogicalSize::new(width + 2.0 * EDGE, CHIP_H + 2.0 * EDGE);
    let window = WindowBuilder::new().with_title("Nook").with_inner_size(size).with_decorations(false).with_transparent(true).with_resizable(false);
    let window = window.with_position(at).with_always_on_top(true).with_focused(false).with_focusable(false);
    #[cfg(target_os = "windows")]
    let window = {
        use tao::platform::windows::WindowBuilderExtWindows;
        window.with_skip_taskbar(true).with_undecorated_shadow(false)
    };
    #[cfg(target_os = "linux")]
    let window = tao::platform::unix::WindowBuilderExtUnix::with_skip_taskbar(window, true);
    #[cfg(target_os = "macos")]
    let window = tao::platform::macos::WindowBuilderExtMacOS::with_has_shadow(window, false);
    let window = window.build(target).map_err(|e| wry::Error::Io(std::io::Error::other(e)))?;
    let _ = window.set_ignore_cursor_events(true);
    let host = Host::of(window, theme(&s.settings.theme));
    let page = apart(WebViewBuilder::new_with_web_context(&mut s.context), private)
        .with_bounds(Rect { position: LogicalPosition::new(0, 0).into(), size: size.into() })
        .with_focused(false)
        .with_transparent(true)
        .with_initialization_script(format!("window.__nookTab = {look};"))
        .with_html(page!("ui/chip.html"));
    Ok((host.build(page)?, host))
}
