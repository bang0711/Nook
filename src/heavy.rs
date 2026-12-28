//! Heavy tabs: once a minute, looks at what each tab's processes used, and marks the ones in the background that keep
//! the computer busy. The toolbar then has a button for them, whose card offers to unload them. Nothing leaves Nook.
//! What a tab writes to the disk isn't in it: a process all tabs share does that, which doesn't say for whom.
//! Windows only: WebKitGTK and WKWebView don't say which process a page runs in.

use crate::*;
use std::collections::{HashMap, HashSet};

/// From here on a background tab is heavy: this much of one processor core over a minute, or this much memory.
const CPU: f64 = 0.25;
const MEMORY: u64 = 1 << 30;

/// One engine process: the tabs with a page or frame in it, the processor time it used since it started (100 ns), and its memory now.
pub(crate) struct Process {
    pub(crate) pid: u32,
    pub(crate) tabs: Vec<u32>,
    pub(crate) cpu: u64,
    pub(crate) memory: u64,
}

/// What a tab uses: cores and bytes.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Use {
    pub(crate) cpu: f64,
    pub(crate) memory: u64,
}

impl Use {
    fn heavy(&self) -> bool {
        self.cpu >= CPU || self.memory >= MEMORY
    }

    /// For the card: only what's a lot.
    fn text(&self) -> String {
        let mut parts = Vec::new();
        if self.cpu >= CPU {
            parts.push(format!("{:.0}% of a processor core", self.cpu * 100.0));
        }
        if self.memory >= MEMORY {
            parts.push(format!("{:.1} GB of memory", self.memory as f64 / f64::from(1 << 30)));
        }
        parts.join(" · ")
    }
}

#[derive(Default)]
pub(crate) struct Heavy {
    /// Each process's processor time the last time, and when that was.
    before: HashMap<u32, u64>,
    at: Option<Instant>,
    pub(crate) tabs: Vec<(u32, Use)>,
    /// Ignored from the card, until their page changes.
    ignored: HashSet<u32>,
}

impl Heavy {
    /// What each tab used since the last call. A process several tabs share counts for each of them: which one is busy
    /// can't be told.
    fn uses(&mut self, now: &[Process], secs: f64) -> HashMap<u32, Use> {
        let mut tabs: HashMap<u32, Use> = HashMap::new();
        for p in now {
            let cpu = self.before.get(&p.pid).map_or(0, |b| p.cpu.saturating_sub(*b));
            for tab in &p.tabs {
                let u = tabs.entry(*tab).or_default();
                u.cpu += cpu as f64 / 1e7 / secs;
                u.memory += p.memory;
            }
        }
        self.before = now.iter().map(|p| (p.pid, p.cpu)).collect();
        tabs
    }

    /// Tab `id` went to another page, was unloaded or closed.
    pub(crate) fn forget(&mut self, id: u32) {
        self.ignored.remove(&id);
        self.tabs.retain(|t| t.0 != id);
    }
}

impl App {
    /// Every minute (Msg::Tick): asks the engine what its processes use. The answer comes as Msg::Processes.
    pub(crate) fn measure(&mut self) {
        #[cfg(target_os = "windows")]
        if self.s.settings.heavy_tabs {
            // Only when there's one it could find: in the background, quiet, a website.
            let maybe = |w: &Win, i: usize, t: &Tab| t.view.is_some() && !t.playing && !w.on_screen(i) && is_web(&t.url()) && internal(&t.url()).is_none();
            if self.s.heavy.tabs.is_empty() && !self.wins.iter().any(|w| w.tabs.iter().enumerate().any(|(i, t)| maybe(w, i, t))) {
                return;
            }
            let views = self.wins.iter().flat_map(|w| &w.tabs).filter_map(|t| Some((t.id, t.view.as_ref()?))).collect::<Vec<_>>();
            let proxy = self.s.proxy.clone();
            processes(&views, move |found| drop(proxy.send_event(Msg::Processes(found))));
        }
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub(crate) fn measured(&mut self, now: &[Process]) -> wry::Result<()> {
        let secs = self.s.heavy.at.replace(Instant::now()).map_or(60.0, |at| at.elapsed().as_secs_f64().max(1.0));
        let uses = self.s.heavy.uses(now, secs);
        let mut found = Vec::new();
        for win in &self.wins {
            for (i, t) in win.tabs.iter().enumerate() {
                // Only ones in the background all that time, and quiet: what you're looking at or listening to may be busy.
                let idle = !win.on_screen(i) && !t.playing && t.last_used.elapsed().as_secs_f64() >= secs.min(60.0);
                let Some(u) = uses.get(&t.id).filter(|u| idle && u.heavy()) else { continue };
                // It shares its process with a tab you're using, which may be the busy one.
                let shared = now.iter().filter(|p| p.tabs.contains(&t.id)).flat_map(|p| &p.tabs).any(|id| self.find_tab(*id).is_some_and(|(w, i)| self.wins[w].on_screen(i)));
                if !shared && is_web(&t.url()) && internal(&t.url()).is_none() && !self.s.heavy.ignored.contains(&t.id) {
                    found.push((t.id, *u));
                }
            }
        }
        self.s.heavy.tabs = found;
        self.wins.iter().for_each(|w| w.render_soon(&self.s));
        Ok(())
    }

    pub(crate) fn heavy_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        match cmd {
            // The button; `arg` is its right edge.
            "heavy" => self.wins[w].heavy_card(&self.s, arg.parse().unwrap_or(0))?,
            "heavy-unload" => {
                self.wins[w].close_menu()?;
                if let Some((w, i)) = arg.parse().ok().and_then(|id| self.find_tab(id)) {
                    self.wins[w].command(&mut self.s, "unload", &i.to_string())?;
                }
                self.render_all()?;
            }
            "heavy-ignore" => {
                self.wins[w].close_menu()?;
                let tabs = std::mem::take(&mut self.s.heavy.tabs);
                self.s.heavy.ignored.extend(tabs.iter().map(|t| t.0));
                self.render_all()?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Win {
    fn heavy_card(&mut self, s: &Shared, right: u32) -> wry::Result<()> {
        let mut items: Vec<Value> = Vec::new();
        for (id, used) in &s.heavy.tabs {
            let Some(tab) = self.tabs.iter().find(|t| t.id == *id) else { continue };
            let url = tab.url();
            let name = if tab.title.is_empty() { store::host(&url).unwrap_or("this tab") } else { &tab.title };
            items.push(json!({ "icon": "unload", "label": format!("Unload “{name}”"), "detail": used.text(), "cmd": format!("heavy-unload:{id}") }));
        }
        let title = if items.len() == 1 { "A background tab is using a lot" } else { "Background tabs are using a lot" };
        items.extend([json!({ "sep": true }), json!({ "icon": "stop", "label": "Ignore", "cmd": "heavy-ignore" })]);
        let right = if right > 0 { right + 8 } else { self.host.size().0.saturating_sub(GAP) };
        self.menu(Overlay::Menu, json!({ "title": title, "close": true, "items": items, "origin": "top right" }), right.saturating_sub(340), self.rows() - 6, 340)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_tab_uses_is_since_last_time() {
        let process = |pid, tabs: &[u32], cpu, memory| Process { pid, tabs: tabs.to_vec(), cpu, memory };
        let mut h = Heavy::default();
        // Never seen before: its processor time so far says nothing about now, its memory does.
        let first = h.uses(&[process(7, &[1], 900_000_000, 2 << 30)], 60.0);
        assert_eq!(first[&1], Use { cpu: 0.0, memory: 2 << 30 });
        assert_eq!(first[&1].text(), "2.0 GB of memory");
        // 30 s of processor time in a minute; a frame in another process adds to it; 8 holds two tabs.
        let next = h.uses(&[process(7, &[1], 1_200_000_000, 1 << 20), process(8, &[1, 2], 5, 1 << 20)], 60.0);
        assert!((next[&1].cpu - 0.5).abs() < 1e-9 && next[&1].memory == 2 << 20 && next[&1].heavy());
        assert_eq!(next[&1].text(), "50% of a processor core");
        assert!(!next[&2].heavy());
        // Another process with an old one's number.
        assert_eq!(h.uses(&[process(7, &[1], 10, 0)], 60.0)[&1], Use::default());
    }
}
