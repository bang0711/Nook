//! Split view: two tabs side by side. The pair stays one: picking either tab shows both, any other tab shows alone.
//! And Peek: a link opened in a tab that floats over the one it came from, whenever it's the active one.

use crate::*;

/// The least of the page's room each side gets.
const LEAST: f64 = 0.2;
/// The room around a peek: at its sides (the buttons are in the right one) at least, above and below.
const PEEK: (u32, u32) = (72, 28);

impl Win {
    /// The tabs side by side with tab `i` in it: left, right.
    pub(crate) fn pair(&self, i: usize) -> Option<(usize, usize)> {
        let tab = self.tabs.get(i)?;
        let &(left, right) = self.pairs.iter().find(|p| p.0 == tab.id || p.1 == tab.id)?;
        let at = |id| self.tabs.iter().position(|t| t.id == id && t.space == tab.space);
        Some((at(left)?, at(right)?))
    }

    /// The tab the active one floats over.
    /// shortcut: alone, also if it's in split view itself, until the peek closes; place all three if that bothers someone.
    pub(crate) fn under(&self) -> Option<usize> {
        let tab = self.tabs.get(self.active).filter(|t| t.peek)?;
        self.tabs.iter().position(|t| Some(t.id) == tab.opener && t.space == tab.space)
    }

    /// The tab on screen next to the active one, or under it.
    pub(crate) fn partner(&self) -> Option<usize> {
        if let Some(under) = self.under() {
            return Some(under);
        }
        self.pair(self.active).map(|(l, r)| if l == self.active { r } else { l })
    }

    pub(crate) fn on_screen(&self, i: usize) -> bool {
        i == self.active || self.partner() == Some(i)
    }

    /// Where tab `i`'s page goes across, with a sidebar `left` px wide: x, width.
    fn span(&self, i: usize, left: u32) -> (u32, u32) {
        let w = self.host.size().0;
        if self.solo() {
            return (0, w);
        }
        let gap = if self.full { 0 } else { GAP };
        let all = w.saturating_sub(left + gap);
        if self.under().is_some() {
            let side = if i == self.active { PEEK.0.max(all / 12) } else { 0 };
            return (left + side, all.saturating_sub(side * 2));
        }
        let Some((l, _)) = self.pair(i) else { return (left, all) };
        let both = all.saturating_sub(gap);
        let first = (f64::from(both) * self.split_at).round() as u32;
        // Trading places: each goes from the other side to its own, as wide as it is.
        let way = |from: u32, to: u32| (f64::from(from) + (f64::from(to) - f64::from(from)) * self.swap).round() as u32;
        if i == l { (way(left + both - first + gap, left), first) } else { (way(left, left + first + gap), both - first) }
    }

    /// Where the page you're in starts and how wide it is.
    pub(crate) fn page_span(&self) -> (u32, u32) {
        self.span(self.active, self.sidebar_w())
    }

    /// And how far down.
    pub(crate) fn page_top(&self) -> u32 {
        self.top() + if self.under().is_some() && !self.solo() { PEEK.1 } else { 0 }
    }

    /// Puts tab `i`'s page in its place beside a sidebar that's `left` px wide, including its rounded-corner layer.
    /// `sliding`: only moves it, while the sidebar's animation runs: it keeps its widest (rail) size, so the site lays
    /// out once instead of every frame. Its right edge briefly runs past the window.
    pub(crate) fn place_tab(&self, i: usize, left: u32, sliding: bool) -> wry::Result<()> {
        let Some(view) = self.tabs.get(i).and_then(|t| t.view.as_ref()) else { return Ok(()) };
        let ((w, h), room) = (self.host.size(), if self.full { 0 } else { self.top() });
        let under = self.under().filter(|_| !self.solo());
        let above = if under.is_some() { PEEK.1 } else { 0 };
        let inset = if i == self.active { above } else { 0 };
        let (top, tall) = (room + inset, h.saturating_sub(room + inset * 2 + if self.full { 0 } else { GAP }));
        let (mut x, width) = self.span(i, if sliding { RAIL_W } else { left });
        if sliding {
            x += left - RAIL_W;
        }
        self.set_page_bounds(view, rect(x, top, width, tall))?;
        if sliding {
            return view.evaluate_script(&format!("window.__nookLayout?.({x}, {top})"));
        }
        if self.swap < 1.0 {
            return Ok(()); // the rest once it's there
        }
        let peek = match under {
            Some(_) if i == self.active => json!(true),
            Some(u) if i == u => {
                let ((over, wide), from) = (self.span(self.active, left), x);
                json!({ "x": over - from, "y": above, "w": wide, "h": tall.saturating_sub(above * 2), "zoom": self.tabs[i].zoom })
            }
            _ => Value::Null,
        };
        // The glass's colours are the whole page area's: a side's inner corners have none.
        let inner = self.pair(i).filter(|_| under.is_none()).map(|(l, _)| if i == l { [1, 3] } else { [0, 2] });
        let corners: Vec<_> = self.corners.iter().enumerate().map(|(k, c)| c.filter(|_| inner.is_none_or(|n| !n.contains(&k)))).collect();
        view.evaluate_script(&format!("window.__nookLayout?.({x}, {top}, {}, {}); window.__nookCorners?.({}); window.__nookPeek?.({peek})", w.saturating_sub(x + width), self.full || peek == true, json!(corners)))
    }

    /// The same for what's on screen: one tab, or two.
    pub(crate) fn place_pages(&mut self, left: u32, sliding: bool) -> wry::Result<()> {
        #[cfg(target_os = "windows")]
        if self.shot.as_ref().is_some_and(|shot| shot.spot != self.spot()) {
            self.shot = None; // it lies over the page where that was
        }
        self.place_tab(self.active, left, sliding)?;
        // When a page asked for full screen there's only that one.
        let Some(p) = self.partner() else { return Ok(()) };
        self.tabs[p].view.as_ref().map_or(Ok(()), |v| v.set_visible(!self.solo()))?;
        if self.solo() { Ok(()) } else { self.place_tab(p, left, sliding) }
    }

    /// You went to the other page on screen.
    pub(crate) fn cross(&mut self, s: &mut Shared, i: usize) -> wry::Result<()> {
        #[cfg(target_os = "windows")]
        self.shot.take(); // it's the other page's
        self.leave_full()?;
        self.tabs[self.active].last_used = Instant::now();
        self.tabs[i].last_used = Instant::now();
        self.active = i;
        self.drawn(self.tabs[i].id)?;
        self.fit_full()?;
        self.render(s)
    }

    /// Puts the tabs with these ids side by side, and shows them.
    fn join_pair(&mut self, s: &mut Shared, left: u32, right: u32) -> wry::Result<()> {
        self.pairs.retain(|p| [p.0, p.1].iter().all(|id| *id != left && *id != right));
        self.pairs.push((left, right));
        self.select(s, self.active)?;
        self.layout()
    }

    /// A link to look at over the page you're on, and what to do with the one that's there.
    pub(crate) fn peek_command(&mut self, s: &mut Shared, cmd: &str, arg: &str) -> wry::Result<()> {
        let (here, under) = (self.tabs[self.active].id, self.under().map(|u| self.tabs[u].id));
        match (cmd, under) {
            // From the peek itself: there.
            ("peek-link", Some(_)) if is_web(arg) => self.active_view().map_or(Ok(()), |v| v.load_url(arg))?,
            ("peek-link", None) if is_web(arg) => {
                self.open_as(s, Some(here), arg, true)?;
                self.active_view().map_or(Ok(()), |v| v.focus())?;
            }
            ("peek-close", Some(_)) => drop(self.close(s, self.active)?),
            ("peek-tab", Some(_)) => {
                self.tabs[self.active].peek = false;
                self.select(s, self.active)?;
            }
            ("peek-split", Some(under)) => {
                self.tabs[self.active].peek = false;
                self.join_pair(s, under, here)?;
            }
            // Resting on one of peek.js's buttons, beside the page on top; or no longer.
            ("peek-tip", _) => {
                const TIPS: [(&str, &str); 3] = [("Close", "Esc"), ("Open as a tab", ""), ("Open side by side", "")];
                match arg.parse::<usize>().ok().and_then(|i| Some((i as u32, TIPS.get(i)?))).filter(|_| under.is_some()) {
                    Some((i, (name, key))) => {
                        let (x, wide) = self.page_span();
                        let at = json!({ "left": x + wide + 14, "y": self.page_top() + i * 46 + 19 }); // as peek.js lays them out
                        self.bar.evaluate_script(&format!("drawTip({name:?}, {key:?}, {at}, document.body)"))?;
                    }
                    None if self.overlay_mode == Overlay::Preview => self.hide_overlay()?,
                    None => {}
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn split_command(&mut self, s: &mut Shared, cmd: &str, arg: &str) -> wry::Result<()> {
        let (here, index) = (self.tabs[self.active].id, arg.parse::<usize>().ok().filter(|&i| i < self.tabs.len()));
        match cmd {
            // Beside the tab you're on: another tab, or (that one itself) a new one.
            "split" => match index {
                Some(i) if i != self.active => self.join_pair(s, here, self.tabs[i].id)?,
                Some(_) => {
                    self.open_from(s, Some(here), &page("newtab"))?;
                    self.join_pair(s, here, self.tabs[self.active].id)?;
                    self.focus_url()?;
                }
                None => {}
            },
            "split-link" if is_web(arg) => {
                self.open_from(s, Some(here), arg)?;
                self.join_pair(s, here, self.tabs[self.active].id)?;
            }
            "unsplit" => {
                if let Some((l, r)) = index.and_then(|i| self.pair(i)) {
                    let (l, r) = (self.tabs[l].id, self.tabs[r].id);
                    self.pairs.retain(|p| *p != (l, r));
                    self.select(s, self.active)?;
                    self.layout()?;
                }
            }
            // They trade places. toolbar.js sees that and says how far they are, each frame ("swap-at"), up to 1.
            "swap" => {
                let Some((l, r)) = index.and_then(|i| self.pair(i)) else { return Ok(()) };
                let (left, right) = (self.tabs[l].id, self.tabs[r].id);
                self.pairs.iter_mut().filter(|p| **p == (left, right)).for_each(|p| *p = (right, left));
                if self.pair(self.active) == Some((r, l)) {
                    self.split_at = 1.0 - self.split_at;
                    self.swap = 1.0 - self.swap; // back from where they are, if they were still on their way
                    if let (Some(over), Some(under)) = (self.active_view(), self.partner().and_then(|p| self.tabs[p].view.as_ref())) {
                        stack_under(under, over);
                    }
                }
                self.render(s)?;
            }
            "swap-at" => {
                self.swap = arg.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(1.0).clamp(0.0, 1.0);
                self.place_pages(self.sidebar_w(), false)?;
            }
            // The line between them is being dragged: how much of the room is the left one's.
            "split-at" => {
                self.split_at = arg.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.5).clamp(LEAST, 1.0 - LEAST);
                self.place_pages(self.sidebar_w(), false)?;
            }
            "split-done" => self.render(s)?,
            "halves" => {
                self.split_at = 0.5;
                self.place_pages(self.sidebar_w(), false)?;
                self.render(s)?;
            }
            "divide-menu" => {
                let mut at = arg.split(',').map(|p| p.parse::<u32>().unwrap_or(0));
                self.divide_menu(at.next().unwrap_or(0), at.next().unwrap_or(0))?;
            }
            _ => {}
        }
        Ok(())
    }

    /// The right-click menu of the line between them.
    pub(crate) fn divide_menu(&mut self, x: u32, y: u32) -> wry::Result<()> {
        let i = self.active;
        let items = json!([Win::swap_item(i), { "icon": "split", "label": "Equal halves", "cmd": "halves" }, { "sep": true }, self.split_item(i)]);
        self.menu(Overlay::Menu, json!({ "items": items }), x, y, 220)
    }

    pub(crate) fn swap_item(i: usize) -> Value {
        json!({ "icon": "swap", "label": "Swap sides", "cmd": format!("swap:{i}") })
    }

    /// For the tab menu's part about it.
    pub(crate) fn split_item(&self, i: usize) -> Value {
        let item = |label: &str, cmd: &str| json!({ "icon": "split", "label": label, "cmd": format!("{cmd}:{i}") });
        if self.pair(i).is_some() {
            item("Close split view", "unsplit")
        } else if i == self.active {
            item("Split view with a new tab", "split")
        } else {
            item("Open in split view", "split")
        }
    }
}
