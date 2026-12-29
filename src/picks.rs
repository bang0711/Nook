//! Several tabs at once: Ctrl+click or Shift+click picks them in the list (pick() in toolbar.js, which keeps which ones),
//! then the menu of any of them, or a drag, is for all. Commands: "tabs-close:value,id,id…".
use crate::*;

impl Win {
    /// The menu of tab `i`, picked together with others: `ids`, all of them in the list's order.
    pub(crate) fn picks_menu(&mut self, s: &Shared, i: usize, ids: &[u32], x: u32, y: u32) -> wry::Result<()> {
        let tabs: Vec<_> = self.tabs.iter().enumerate().filter(|(_, t)| ids.contains(&t.id)).collect();
        let (n, list) = (tabs.len(), ids.iter().map(u32::to_string).collect::<Vec<_>>().join(","));
        let item = |icon: &str, label: String, verb: &str, value: &str| json!({ "icon": icon, "label": label, "cmd": format!("tabs-{verb}:{value},{list}") });
        let pinned = tabs.iter().all(|(_, t)| t.pinned);
        let silent = tabs.iter().all(|(_, t)| t.silent(s.permissions(self.private), &t.url()));
        let mut unload = item("unload", format!("Unload {n} tabs"), "unload", "");
        unload["disabled"] = tabs.iter().all(|(i, t)| self.on_screen(*i) || t.view.is_none()).into();
        let mut items = vec![
            if pinned { item("pin", format!("Unpin {n} tabs"), "pin", "0") } else { item("pin", format!("Pin {n} tabs"), "pin", "1") },
            if silent { item("sound", format!("Unmute {n} tabs"), "mute", "0") } else { item("muted", format!("Mute {n} tabs"), "mute", "1") },
            unload,
            json!({ "sep": true }),
            item("group", "Add to new group".into(), "group", "new"),
        ];
        // The groups on show, but not one they're all in.
        let here = &self.tabs[..self.here()];
        for g in self.groups.iter().filter(|g| here.iter().any(|t| t.group == Some(g.id)) && !tabs.iter().all(|(_, t)| t.group == Some(g.id))) {
            let mut it = item("", format!("Add to {}", g.name), "group", &g.id.to_string());
            it["dot"] = g.color.into();
            items.push(it);
        }
        if tabs.iter().any(|(_, t)| t.group.is_some()) {
            items.push(item("ungroup", "Remove from group".into(), "group", ""));
        }
        items.push(json!({ "sep": true }));
        for space in s.settings.spaces.iter().filter(|x| x.id != self.space && !self.private) {
            items.push(json!({ "dot": space.color, "label": format!("Move to {}", space.name), "cmd": format!("tab-space:{},{list}", space.id) }));
        }
        items.extend([
            json!({ "icon": "window", "label": "Move to new window", "cmd": format!("tab-window:{list}"), "disabled": n == self.tabs.len() }),
            json!({ "sep": true }),
            item("stop", format!("Close {n} tabs"), "close", ""),
        ]);
        let key = format!("t{}", self.tabs[i].id);
        self.sidebar_menu(items.into(), x, y)?;
        self.hold(&key)
    }

    pub(crate) fn picks_command(&mut self, s: &mut Shared, cmd: &str, arg: &str) -> wry::Result<Action> {
        let (value, list) = arg.split_once(',').unwrap_or((arg, ""));
        let ids = tab_ids(list);
        let picked = |t: &Tab| ids.contains(&t.id);
        match cmd {
            "tabs-close" => return Ok(if self.close_all(s, &ids)? { Action::None } else { Action::CloseWindow }),
            "tabs-pin" => self.reorder(|tabs, _| tabs.iter_mut().filter(|t| picked(t)).for_each(|t| t.pinned = value == "1")),
            "tabs-mute" => {
                for i in (0..self.tabs.len()).filter(|&i| picked(&self.tabs[i])).collect::<Vec<_>>() {
                    self.mute(s, i, value == "1");
                }
            }
            "tabs-unload" => {
                for i in (0..self.tabs.len()).filter(|&i| picked(&self.tabs[i]) && !self.on_screen(i)).collect::<Vec<_>>() {
                    unload(&mut self.tabs[i]);
                    s.heavy.forget(self.tabs[i].id);
                }
            }
            "tabs-group" => {
                let new = (value == "new").then(|| self.new_group(s));
                let group = new.or(value.parse().ok()).filter(|id| self.groups.iter().any(|g| g.id == *id));
                self.reorder(|tabs, groups| {
                    // Together where the first one is, or at the end of the group they join.
                    let at = tabs.iter().position(picked);
                    tabs.iter_mut().filter(|t| picked(t) && (group.is_some() || t.group.is_some())).for_each(|t| (t.pinned, t.group) = (t.pinned && group.is_none(), group));
                    let before = at.and_then(|at| tabs[at..].iter().find(|t| !picked(t))).map(|t| t.id).filter(|_| new.is_some());
                    if group.is_some() {
                        put_before(tabs, picked, before);
                    }
                    groups.iter_mut().filter(|g| Some(g.id) == group).for_each(|g| g.collapsed = false);
                });
                self.render(s)?;
                if let Some(id) = new {
                    self.rename_group(id)?;
                }
                return Ok(Action::None);
            }
            _ => {}
        }
        self.render(s)?;
        Ok(Action::None)
    }
}

/// "3,7,12", as toolbar.js sends them.
pub(crate) fn tab_ids(list: &str) -> Vec<u32> {
    list.split(',').filter_map(|id| id.parse().ok()).collect()
}
