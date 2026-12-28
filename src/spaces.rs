//! Workspaces: sets of tabs, for work and personal say, one shown at a time. Their names are in the settings, shared by
//! every window; each window has its own tabs in each. A window's tabs stay in one list (Win::tabs), with those of the
//! workspace on show first (window.rs's tidy), so pages in the others go on running and hear about everything.
//! They share cookies and logins.

use crate::*;

const CARD_W: u32 = 300;
/// As drawn (toolbar.js's spaceCard): the name's field, the colours, the buttons.
const CARD_H: u32 = 64 + 62 + 48;

/// A workspace, as kept in the settings.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Space {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) color: &'static str,
}

fn color(name: &Value) -> &'static str {
    GROUP_COLORS.iter().find(|c| *name == **c).unwrap_or(&GROUP_COLORS[0])
}

/// From settings.json.
pub(crate) fn read(list: &Value) -> Vec<Space> {
    let mut spaces: Vec<Space> = Vec::new();
    for v in list.as_array().into_iter().flatten() {
        let Some(id) = v["id"].as_u64().and_then(|id| u32::try_from(id).ok()).filter(|id| !spaces.iter().any(|s| s.id == *id)) else { continue };
        let name = group_name(v["name"].as_str().unwrap_or(""));
        spaces.push(Space { id, name: if name.is_empty() { "Workspace".into() } else { name }, color: color(&v["color"]) });
    }
    spaces
}

pub(crate) fn json(spaces: &[Space]) -> Value {
    spaces.iter().map(|s| json!({ "id": s.id, "name": s.name, "color": s.color })).collect()
}

impl Settings {
    /// `id` if there's such a workspace, else the first one. (None at all, as before the first is made: 0.)
    pub(crate) fn space(&self, id: u32) -> u32 {
        self.spaces.iter().find(|s| s.id == id).or(self.spaces.first()).map_or(0, |s| s.id)
    }

    /// Adds one and says which. The first also gives a name to the tabs there were without.
    fn add_space(&mut self, name: String, color: &'static str) -> u32 {
        if self.spaces.is_empty() {
            let first = if color == GROUP_COLORS[1] { GROUP_COLORS[0] } else { GROUP_COLORS[1] };
            self.spaces.push(Space { id: 0, name: "Personal".into(), color: first });
        }
        let id = self.spaces.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.spaces.push(Space { id, name, color });
        id
    }
}

impl App {
    pub(crate) fn space_command(&mut self, w: usize, cmd: &str, arg: &str) -> wry::Result<bool> {
        if !matches!(cmd, "space" | "space-menu" | "space-new" | "space-edit" | "space-save" | "space-delete" | "tab-space") {
            return Ok(false);
        }
        self.wins[w].close_menu()?;
        if self.wins[w].private || self.wins[w].tabs.is_empty() {
            return Ok(true);
        }
        let id = arg.parse::<u32>().ok().filter(|id| self.s.settings.spaces.iter().any(|s| s.id == *id));
        match cmd {
            "space-menu" => self.wins[w].space_menu(&self.s, arg)?,
            "space-new" => self.wins[w].space_card(&self.s, None)?,
            "space-edit" => self.wins[w].space_card(&self.s, id)?,
            "space" => {
                if let Some(id) = id {
                    self.wins[w].enter(&mut self.s, id)?;
                }
            }
            // From the card: { id (none: a new one), name, color }.
            "space-save" => {
                let v: Value = serde_json::from_str(arg).unwrap_or_default();
                let (name, color) = (group_name(v["name"].as_str().unwrap_or("")), color(&v["color"]));
                if name.is_empty() {
                    return Ok(true);
                }
                let known = v["id"].as_u64().and_then(|id| self.s.settings.spaces.iter_mut().find(|s| u64::from(s.id) == id));
                let new = match known {
                    Some(space) => {
                        (space.name, space.color) = (name, color);
                        None
                    }
                    None => Some(self.s.settings.add_space(name, color)),
                };
                self.s.save_settings();
                if let Some(id) = new {
                    self.wins[w].enter(&mut self.s, id)?;
                    self.wins[w].focus_url()?;
                }
                self.render_all()?;
            }
            // Its tabs go to the first one left, in every window: nothing closes.
            "space-delete" if self.s.settings.spaces.len() > 1 => {
                let Some(id) = id else { return Ok(true) };
                self.s.settings.spaces.retain(|s| s.id != id);
                self.s.save_settings();
                let to = self.s.settings.space(id);
                for win in self.wins.iter_mut().filter(|w| !w.private && !w.tabs.is_empty()) {
                    win.tabs.iter_mut().filter(|t| t.space == id).for_each(|t| t.space = to);
                    if win.space == id {
                        win.space = to;
                    }
                    win.reorder(|_, _| {});
                    win.render(&self.s)?;
                }
            }
            // "tab,workspace", from the tab's menu.
            "tab-space" => {
                let (tab, to) = arg.split_once(',').unwrap_or_default();
                let to = to.parse::<u32>().ok().filter(|id| self.s.settings.spaces.iter().any(|s| s.id == *id));
                let win = &mut self.wins[w];
                if let (Some(to), Some(i)) = (to, tab.parse().ok().and_then(|id: u32| win.tabs.iter().position(|t| t.id == id))) {
                    win.send_to(&mut self.s, i, to)?;
                }
            }
            _ => {}
        }
        Ok(true)
    }
}

impl Win {
    /// How many tabs the workspace on show has: they're the first ones.
    pub(crate) fn here(&self) -> usize {
        self.tabs.iter().take_while(|t| t.space == self.space).count()
    }

    /// Shows workspace `id` with the tab you last used there, or a start page.
    fn enter(&mut self, s: &mut Shared, id: u32) -> wry::Result<()> {
        if self.space == id {
            return Ok(());
        }
        match self.last_in(id) {
            Some(i) => self.select(s, i),
            None => {
                self.space = id;
                self.open(s, &page("newtab"))
            }
        }
    }

    fn last_in(&self, space: u32) -> Option<usize> {
        self.tabs.iter().enumerate().filter(|(_, t)| t.space == space).max_by_key(|(_, t)| t.last_used).map(|(i, _)| i)
    }

    /// Tab `i` goes to workspace `to`. You stay here, unless it was the only one.
    fn send_to(&mut self, s: &mut Shared, i: usize, to: u32) -> wry::Result<()> {
        if self.tabs[i].space == to {
            return Ok(());
        }
        let (id, was) = (self.tabs[i].id, i == self.active);
        let next = self.partner().or(if i + 1 < self.here() { Some(i + 1) } else { i.checked_sub(1) }).filter(|_| was).map(|n| self.tabs[n].id);
        if let Some(n) = next.and_then(|n| self.tabs.iter().position(|t| t.id == n)) {
            self.select(s, n)?; // off it first
        }
        self.reorder(|tabs, _| {
            for t in tabs.iter_mut().filter(|t| t.id == id) {
                (t.space, t.group) = (to, None);
            }
        });
        if was && next.is_none() {
            return self.select(s, self.active); // follows it
        }
        self.layout()?; // it may have been beside this one
        self.drawn(self.tabs[self.active].id)?;
        self.render(s)
    }

    /// The button under the tabs: "x,y", as for a tab's menu.
    fn space_menu(&mut self, s: &Shared, at: &str) -> wry::Result<()> {
        let (x, y) = at.split_once(',').and_then(|(x, y)| Some((x.parse::<f64>().ok()?, y.parse::<f64>().ok()?))).unwrap_or_default();
        let mut items: Vec<Value> = Vec::new();
        for space in &s.settings.spaces {
            let tabs = self.tabs.iter().filter(|t| t.space == space.id);
            let (count, loud) = (tabs.clone().count(), tabs.clone().any(|t| t.speaker));
            let sub = format!("{count} {}{}", if count == 1 { "tab" } else { "tabs" }, if loud { ", playing" } else { "" });
            items.push(json!({ "dot": space.color, "label": space.name, "sub": sub, "on": space.id == self.space, "cmd": format!("space:{}", space.id) }));
        }
        items.extend([
            json!({ "sep": true }),
            json!({ "icon": "edit", "label": "Edit this workspace", "cmd": format!("space-edit:{}", self.space) }),
            json!({ "icon": "plus", "label": "New workspace", "cmd": "space-new" }),
        ]);
        self.sidebar_menu(items.into(), x.max(0.0) as u32, y.max(0.0) as u32)
    }

    /// The card to name workspace `id`, or a new one, and give it a colour.
    fn space_card(&mut self, s: &Shared, id: Option<u32>) -> wry::Result<()> {
        let all = &s.settings.spaces;
        let space = all.iter().find(|x| Some(x.id) == id);
        let fresh = GROUP_COLORS.iter().skip(1).find(|c| !all.iter().any(|x| x.color == **c)).unwrap_or(&GROUP_COLORS[1]);
        // Deleting says where the tabs go.
        let to = all.iter().find(|x| Some(x.id) != id).filter(|_| space.is_some()).map(|x| &x.name);
        let card = json!({ "id": space.map(|x| x.id), "name": space.map_or("", |x| &x.name), "color": space.map_or(fresh, |x| &x.color), "colors": GROUP_COLORS, "to": to });
        let title = if space.is_some() { "Edit workspace" } else { "New workspace" };
        let (w, h) = self.host.size();
        let (x, y) = if self.on_top { (GAP, self.rows() - 6) } else { (self.sidebar_w().saturating_sub(GAP / 2), h) }; // menu() keeps it inside
        self.menu(Overlay::Menu, json!({ "title": title, "close": true, "items": [], "space": card, "h": CARD_H, "origin": if self.on_top { "top left" } else { "bottom left" } }), x.min(w), y, CARD_W)
    }

    /// For the toolbar: nothing while there's just the one.
    pub(crate) fn space_json(&self, s: &Shared) -> Value {
        let spaces = &s.settings.spaces;
        spaces.iter().find(|x| x.id == self.space).filter(|_| spaces.len() > 1 && !self.private).map_or(Value::Null, |x| json!({ "id": x.id, "name": x.name, "color": x.color }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspaces_are_read_back_as_saved() {
        let mut s = Settings::default();
        assert_eq!(s.space(5), 0, "none yet");
        assert_eq!(s.add_space("Work".into(), "green"), 1);
        assert_eq!(s.spaces.iter().map(|x| (x.id, x.name.as_str())).collect::<Vec<_>>(), [(0, "Personal"), (1, "Work")]);
        assert_eq!(read(&json(&s.spaces)), s.spaces);
        assert_eq!((s.space(1), s.space(7)), (1, 0));
        let odd = json!([{ "id": 3, "name": " ", "color": "x" }, { "id": 3, "name": "again" }, { "name": "no number" }, 7]);
        assert_eq!(read(&odd), [Space { id: 3, name: "Workspace".into(), color: GROUP_COLORS[0] }]);
    }
}
