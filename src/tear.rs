//! Dragging a tab out of its window, as in Chrome: it becomes a window of its own that follows the pointer. Let go over
//! another window's tabs, it joins them right there. The page moves along as it is, without loading again. toolbar.js says when
//! ("tear", then "tear-move" and "tear-end" from the webview the drag began in, which keeps the mouse).
use crate::*;
use tao::dpi::{PhysicalPosition, PhysicalSize};

/// Where a new window goes. No size: the usual one.
pub(crate) struct Place {
    pub(crate) at: PhysicalPosition<i32>,
    pub(crate) size: Option<PhysicalSize<u32>>,
}

/// The window being dragged by its tab.
pub(crate) struct Tearing {
    win: WindowId,
    /// From its corner to the pointer.
    grab: (f64, f64),
    /// It has the mouse itself: its only tab is what's dragged.
    own: bool,
    /// The window whose tabs the pointer is over. The dragged one hides meanwhile: it would be in the way.
    over: Option<WindowId>,
    /// Where the pointer is in that window, in CSS pixels.
    at: (f64, f64),
}

/// Moves tab `i` of one window to another, page and all.
fn move_tab(s: &mut Shared, from: &mut Win, i: usize, to: &mut Win) -> wry::Result<()> {
    if let Some(view) = &from.tabs[i].view {
        to.host.adopt(view)?; // first: if it can't, the tab stays where it is
        #[cfg(target_os = "windows")]
        to.overlay.get().into_iter().for_each(|o| stack_under(view, o));
        #[cfg(not(target_os = "windows"))]
        to.overlay.get().map_or(Ok(()), |o| to.host.raise(o))?;
    }
    let mut tab = from.tabs.remove(i);
    let id = tab.id;
    tab.group = None;
    tab.space = to.space;
    tidy(&mut from.tabs, &mut from.groups, from.space); // only drops a group this emptied
    from.pairs.retain(|p| p.0 != id && p.1 != id);
    from.step_off(i);
    // What its page is asking goes with it.
    to.dialogs.waiting.extend(from.dialogs.take(|tab| tab == id));
    let (asked, kept) = std::mem::take(&mut from.prompts).into_iter().partition(|p| p.0 == id);
    from.prompts = kept;
    let first = to.prompts.is_empty();
    to.prompts.extend::<Vec<_>>(asked);
    to.reorder(|tabs, _| tabs.push(tab)); // the pinned ones stay on top
    to.select(s, to.tabs.iter().position(|t| t.id == id).unwrap_or(0))?;
    if first {
        to.show_prompt()?;
    }
    if from.tabs.is_empty() { Ok(()) } else { from.select(s, from.active) }
}

impl App {
    pub(crate) fn tear_command(&mut self, w: usize, cmd: &str, arg: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<bool> {
        match cmd {
            "tear" => self.tear(w, arg, target)?,
            "tear-move" => self.follow(target)?,
            "tear-end" => {
                self.follow(target)?;
                self.let_go()?;
            }
            // From the tab's menu: beside its old window.
            "tab-window" => {
                self.wins[w].close_menu()?;
                let window = &self.wins[w].host.window;
                let (at, step) = (window.outer_position().unwrap_or_default(), (40.0 * window.scale_factor()) as i32);
                if let Some(id) = self.own_window(w, arg, PhysicalPosition::new(at.x + step, at.y + step), target)? {
                    self.focus_window(id)?;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Gives tab `tab` of window `w` a window of its own, as big as that one, unless it's alone there already.
    fn own_window(&mut self, w: usize, tab: &str, at: PhysicalPosition<i32>, target: &EventLoopWindowTarget<Msg>) -> wry::Result<Option<WindowId>> {
        let from = &self.wins[w];
        let Some(i) = tab.parse().ok().and_then(|id: u32| from.tabs.iter().position(|t| t.id == id)).filter(|_| from.tabs.len() > 1) else { return Ok(None) };
        let size = (!from.host.window.is_maximized()).then(|| from.host.window.inner_size());
        let mut win = Win::new(target, &mut self.s, from.private, Some(&Place { at, size }))?;
        win.space = self.wins[w].tabs[i].space;
        let moved = move_tab(&mut self.s, &mut self.wins[w], i, &mut win);
        let id = win.id();
        if !win.tabs.is_empty() {
            win.finish(&mut self.s)?;
            self.wins.push(win);
        }
        moved.map(|_| Some(id))
    }

    fn tear(&mut self, w: usize, tab: &str, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let source = self.wins[w].id();
        self.let_go()?; // one whose end never came
        let Some(w) = self.win_index(source) else { return Ok(()) };
        let win = &self.wins[w];
        let (window, own) = (&win.host.window, win.tabs.len() == 1);
        // Wayland doesn't say where the pointer or the windows are, nor lets an app move one: it opens where it likes.
        #[cfg(target_os = "linux")]
        if tao::platform::unix::EventLoopWindowTargetExtUnix::is_wayland(target) {
            if let Some(id) = self.own_window(w, tab, PhysicalPosition::default(), target)? {
                self.focus_window(id)?;
            }
            return Ok(());
        }
        let (Ok(pointer), scale) = (target.cursor_position(), window.scale_factor()) else { return Ok(()) };
        // On its tab, in the new window.
        let (x, y) = if win.on_top { (90, 20) } else { (win.sidebar_w() / 2, win.top() + 18) };
        let mut grab = (f64::from(x) * scale, f64::from(y) * scale);
        if own {
            match window.outer_position() {
                Ok(at) if !window.is_maximized() => grab = (pointer.x - f64::from(at.x), pointer.y - f64::from(at.y)),
                _ => window.set_maximized(false),
            }
        }
        let at = PhysicalPosition::new((pointer.x - grab.0) as i32, (pointer.y - grab.1) as i32);
        let id = if own { source } else { self.own_window(w, tab, at, target)?.unwrap_or(source) };
        // Windows counts an unseen frame around the window as part of it.
        if let (false, Some(new)) = (own, self.win_index(id).map(|w| &self.wins[w].host.window))
            && let (Ok(outer), Ok(inner)) = (new.outer_position(), new.inner_position())
        {
            grab = (grab.0 + f64::from(inner.x - outer.x), grab.1 + f64::from(inner.y - outer.y));
        }
        self.tearing = Some(Tearing { win: id, grab, own, over: None, at: (0.0, 0.0) });
        Ok(())
    }

    fn follow(&mut self, target: &EventLoopWindowTarget<Msg>) -> wry::Result<()> {
        let (Some(t), Ok(pointer)) = (&self.tearing, target.cursor_position()) else { return Ok(()) };
        let (id, own, was) = (t.win, t.own, t.over);
        let Some(w) = self.win_index(id) else { return Ok(()) };
        let window = &self.wins[w].host.window;
        window.set_outer_position(PhysicalPosition::new((pointer.x - t.grab.0) as i32, (pointer.y - t.grab.1) as i32));
        let (over, at) = self.tabs_at(pointer, w).unzip();
        if !own && over.is_some() != was.is_some() {
            window.set_visible(over.is_none());
        }
        if let Some(w) = was.filter(|_| was != over).and_then(|id| self.win_index(id)) {
            self.wins[w].bar.evaluate_script("dropHere()")?;
        }
        if let (Some(w), Some((x, y)), false) = (over.and_then(|id| self.win_index(id)), at, own) {
            self.wins[w].bar.evaluate_script(&format!("dropHere({x}, {y})"))?;
        }
        if let Some(t) = &mut self.tearing {
            (t.over, t.at) = (over, at.unwrap_or_default());
        }
        // Hidden, it would lose the mouse: it joins them right away.
        if own && over.is_some() { self.let_go() } else { Ok(()) }
    }

    /// The end of a drag: the window stays where it is, or its tab joins the ones under the pointer.
    pub(crate) fn let_go(&mut self) -> wry::Result<()> {
        let Some(t) = self.tearing.take() else { return Ok(()) };
        let Some(w) = self.win_index(t.win) else { return Ok(()) };
        let Some(to) = t.over.and_then(|id| self.win_index(id)) else {
            self.wins[w].host.window.set_visible(true);
            return self.focus_window(t.win);
        };
        self.wins[to].bar.evaluate_script("dropHere()")?;
        if let Ok([from, to]) = self.wins.get_disjoint_mut([w, to]) {
            let first = from.tabs.first().map(|t| t.id);
            // All of them, should its page have opened another meanwhile.
            while !from.tabs.is_empty() {
                if let Err(e) = move_tab(&mut self.s, from, 0, to) {
                    from.host.window.set_visible(true);
                    return Err(e);
                }
            }
            if let Some(id) = first {
                to.bar.evaluate_script(&format!("landTab({id}, {}, {})", t.at.0, t.at.1))?;
            }
            self.wins.remove(w);
        }
        self.focus_window(t.over.unwrap_or(t.win))
    }

    fn focus_window(&self, id: WindowId) -> wry::Result<()> {
        let Some(w) = self.win_index(id) else { return Ok(()) };
        self.wins[w].host.window.set_focus();
        self.wins[w].active_view().map_or(Ok(()), |v| v.focus())
    }

    /// The window whose tabs are at `at`, and where that is in it, for a tab from window `w`. A private window's tabs stay among private ones.
    fn tabs_at(&self, at: PhysicalPosition<f64>, w: usize) -> Option<(WindowId, (f64, f64))> {
        let moving = &self.wins[w];
        self.wins.iter().filter(|win| win.id() != moving.id() && win.private == moving.private && !win.quitting).find_map(|win| {
            let (window, (width, height)) = (&win.host.window, win.host.size());
            let corner = window.inner_position().ok()?;
            let from = |a: f64, b: i32| (a - f64::from(b)) / window.scale_factor();
            let (x, y) = (from(at.x, corner.x), from(at.y, corner.y));
            // The title row (34px, as in toolbar.css) or the sidebar.
            let (right, bottom) = if win.on_top { (width, 34) } else { (win.sidebar_w(), height) };
            let here = (0.0..f64::from(right)).contains(&x) && (0.0..f64::from(bottom)).contains(&y) && seen_at(window, at, &moving.host.window);
            here.then_some((win.id(), (x, y)))
        })
    }
}
