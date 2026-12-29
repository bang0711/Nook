//! Split view: two tabs side by side. The pair stays one: picking either tab shows both, any other tab shows alone.

use crate::*;

/// The least of the page's room each side gets.
const LEAST: f64 = 0.2;

impl Win {
    /// The tabs side by side with tab `i` in it: left, right.
    pub(crate) fn pair(&self, i: usize) -> Option<(usize, usize)> {
        let tab = self.tabs.get(i)?;
        let &(left, right) = self.pairs.iter().find(|p| p.0 == tab.id || p.1 == tab.id)?;
        let at = |id| self.tabs.iter().position(|t| t.id == id && t.space == tab.space);
        Some((at(left)?, at(right)?))
    }

    /// The tab on screen next to the active one.
    pub(crate) fn partner(&self) -> Option<usize> {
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
        let Some((l, _)) = self.pair(i) else { return (left, all) };
        let both = all.saturating_sub(gap);
        let first = (f64::from(both) * self.split_at).round() as u32;
        if i == l { (left, first) } else { (left + first + gap, both - first) }
    }

    /// Where the page you're in starts and how wide it is.
    pub(crate) fn page_span(&self) -> (u32, u32) {
        self.span(self.active, self.sidebar_w())
    }

    /// Puts tab `i`'s page in its place beside a sidebar that's `left` px wide, including its rounded-corner layer.
    /// `sliding`: only moves it, while the sidebar's animation runs: it keeps its widest (rail) size, so the site lays
    /// out once instead of every frame. Its right edge briefly runs past the window.
    pub(crate) fn place_tab(&self, i: usize, left: u32, sliding: bool) -> wry::Result<()> {
        let Some(view) = self.tabs.get(i).and_then(|t| t.view.as_ref()) else { return Ok(()) };
        let ((w, h), top) = (self.host.size(), if self.full { 0 } else { self.top() });
        let (mut x, width) = self.span(i, if sliding { RAIL_W } else { left });
        if sliding {
            x += left - RAIL_W;
        }
        self.set_page_bounds(view, rect(x, top, width, h.saturating_sub(top + if self.full { 0 } else { GAP })))?;
        if sliding {
            return view.evaluate_script(&format!("window.__nookLayout?.({x}, {top})"));
        }
        // The glass's colours are the whole page area's: a side's inner corners have none.
        let inner = self.pair(i).map(|(l, _)| if i == l { [1, 3] } else { [0, 2] });
        let corners: Vec<_> = self.corners.iter().enumerate().map(|(k, c)| c.filter(|_| inner.is_none_or(|n| !n.contains(&k)))).collect();
        view.evaluate_script(&format!("window.__nookLayout?.({x}, {top}, {}, {}); window.__nookCorners?.({})", w.saturating_sub(x + width), self.full, json!(corners)))
    }

    /// The same for what's on screen: one tab, or two.
    pub(crate) fn place_pages(&self, left: u32, sliding: bool) -> wry::Result<()> {
        self.place_tab(self.active, left, sliding)?;
        // When a page asked for full screen there's only that one.
        let Some(p) = self.partner() else { return Ok(()) };
        self.tabs[p].view.as_ref().map_or(Ok(()), |v| v.set_visible(!self.solo()))?;
        if self.solo() { Ok(()) } else { self.place_tab(p, left, sliding) }
    }

    /// You went to the other page on screen.
    pub(crate) fn cross(&mut self, s: &mut Shared, i: usize) -> wry::Result<()> {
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
            // The line between them is being dragged: how much of the room is the left one's.
            "split-at" => {
                self.split_at = arg.parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.5).clamp(LEAST, 1.0 - LEAST);
                self.place_pages(self.sidebar_w(), false)?;
            }
            "split-done" => self.render(s)?,
            _ => {}
        }
        Ok(())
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
