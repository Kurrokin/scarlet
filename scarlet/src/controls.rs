//! Home shortcut editors and gallery controls. Keep the target tied to its stable ID.
use super::*;

pub(super) struct Context {
    pub title: String,
    pub anchor: Rect,
    pub items: Vec<Tile>,
    pub at: usize,
    pub opened: Instant,
    pub shown: bool,
}
impl Context {
    pub fn new(title: &str, anchor: Rect, items: Vec<Tile>) -> Self {
        Self {
            title: title.into(),
            anchor,
            items,
            at: 0,
            opened: Instant::now(),
            shown: false,
        }
    }
}
pub(super) fn choice(label: &str, glyph: &'static str, action: Action) -> Tile {
    let mut tile = Tile::new(label, action);
    tile.glyph = glyph;
    tile
}
impl Shell {
    pub(super) fn anchor(&self) -> Rect {
        self.hits
            .iter()
            .find_map(|(q, f)| (*f == Focus::Body(self.at, self.rows[self.at].at)).then_some(*q))
            .unwrap_or([830., 700., 260., 80.])
    }
    pub(super) fn context(&mut self) {
        let Some(tile) = self.rows[self.at].selected() else {
            return;
        };
        let mut title = tile.title.clone();
        let mut items = vec![];
        match &tile.action {
            Launch(id) => {
                items.push(choice("Open", "open", tile.action.clone()));
                if self.rows[self.at].title == "Inputs" {
                    let Some(input) = list(&get(&self.data, "inputs")["inputs"])
                        .iter()
                        .find(|v| v["id"] == *id)
                    else {
                        return;
                    };
                    title = tile.note.clone();
                    for (kind, label, icon) in [
                        ("ps5", "PS5", "ps5"),
                        ("pc", "PC", "pc"),
                        ("streamer", "Streamer", "streamer"),
                        ("tv", "TV’s own icon", "hdmi"),
                        ("hdmi", "HDMI", "hdmi"),
                        ("auto", "Automatic", "hdmi"),
                    ] {
                        if kind == "tv" && strv(&input["tvIcon"]).is_empty() {
                            continue;
                        }
                        let mut item = choice(label, icon, SetInput(id.clone(), kind));
                        item.checked = input["kind"] == kind;
                        items.push(item)
                    }
                    items.push(choice("Manage inputs", "input", Show(ManageInputs)));
                } else if self.page == Home {
                    items.extend([
                        choice("Move", "move", MoveDock),
                        choice("Remove from dock", "remove", Pin(id.clone())),
                        choice("Add apps…", "add", PickApps),
                    ]);
                } else {
                    items.push(if tile.checked {
                        choice("Remove from dock", "remove", Pin(id.clone()))
                    } else {
                        choice("Add to dock", "add", Pin(id.clone()))
                    });
                    items.push(choice("Hide from Apps", "remove", Hide(id.clone())));
                    if list(&get(&self.data, "apps")["apps"])
                        .iter()
                        .any(|a| a["id"] == *id && a["removable"] == true)
                    {
                        // The existing launcher owns authorization and the confirmation prompt.
                        items.push(choice(
                            "Delete app",
                            "remove",
                            Open(json!({"confirmAppRemoval":id})),
                        ));
                    }
                }
            }
            Wall(id) => {
                items.push(choice(
                    if tile.favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    },
                    "star",
                    EditWall(json!({"action":"favorite","id":id,"favorite":!tile.favorite})),
                ));
                items.push(choice(
                    "Remove wallpaper",
                    "remove",
                    EditWall(json!({"action":"remove","id":id})),
                ));
            }
            HiddenApps => {
                let apps = list(&get(&self.data, "apps")["apps"]);
                for id in list(&get(&self.data, "settings")["hiddenLauncherApps"])
                    .iter()
                    .filter_map(Value::as_str)
                {
                    let name = apps
                        .iter()
                        .find(|a| a["id"] == id)
                        .and_then(|a| a["title"].as_str())
                        .unwrap_or(id);
                    items.push(choice(&format!("Show   {name}"), "add", Restore(id.into())));
                }
            }
            _ => return,
        }
        if !items.is_empty() {
            self.context_menu = Some(Context::new(&title, self.anchor(), items));
        }
    }
    pub(super) fn context_key(&mut self, k: Key) {
        let menu = self.context_menu.as_mut().unwrap();
        let n = menu.items.len();
        match k {
            Key::Up => menu.at = (menu.at + n - 1) % n,
            Key::Down => menu.at = (menu.at + 1) % n,
            Key::Ok => {
                let action = menu.items[menu.at].action.clone();
                self.close_context();
                self.act(action)
            }
            Key::Left | Key::Right | Key::Back => self.close_context(),
            _ => {}
        }
    }
    /// Closes the popup with Aurora's fade; a new one replaces it at once.
    pub(super) fn close_context(&mut self) {
        self.context_out = self.context_menu.take().map(|m| (m, Instant::now()));
        self.hits.clear()
    }
    /// Where the focused option was drawn, for a popup beside it.
    pub(super) fn option_anchor(&self, fallback: Rect) -> Rect {
        let at = self.menus.last().map_or(0, |m| m.current().at);
        self.hits
            .iter()
            .find(|(_, f)| *f == Focus::Option(0, at))
            .map_or(fallback, |(q, _)| *q)
    }
    pub(super) fn set_hidden(&mut self, id: String, hidden: bool) {
        let mut ids = list(&get(&self.data, "settings")["hiddenLauncherApps"]).to_vec();
        ids.retain(|v| *v != id);
        if hidden {
            ids.push(json!(id));
        }
        self.act(Save("hiddenLauncherApps", Value::Array(ids)))
    }
    pub(super) fn move_dock(&mut self, k: Key) {
        if matches!(k, Key::Left | Key::Right) {
            let r = &mut self.rows[self.at];
            let to = step(
                r.at,
                if matches!(k, Key::Left) { -1 } else { 1 },
                r.items.len(),
            );
            r.items.swap(to, r.at);
            r.prepare_zoom();
            r.zoom.swap(to, r.at);
            r.at = to;
        } else if matches!(k, Key::Back | Key::Ok) {
            self.moving_dock = false;
            let mut ids = list(&get(&self.data, "apps")["dock"]).to_vec();
            let visible: Vec<&str> = self.rows[self.at]
                .items
                .iter()
                .filter_map(|t| match &t.action {
                    Launch(id) => Some(id.as_str()),
                    _ => None,
                })
                .collect();
            let mut order = visible.iter();
            for id in &mut ids {
                if visible.contains(&strv(id)) {
                    if let Some(next) = order.next() {
                        *id = json!(next)
                    }
                }
            }
            self.save_dock(ids);
        }
    }
    pub(super) fn save_dock(&mut self, ids: Vec<Value>) {
        if let Some(apps) = self.data.get_mut("apps") {
            apps["dock"] = Value::Array(ids);
            let body = json!({"dock":apps["dock"]});
            self.rebuild();
            // Preserve rapid pin/unpin edits while a previous write is in flight.
            if self.wait.contains("dock") {
                self.queued_dock = Some(body);
            } else {
                self.request("dock", "/dock", Some(body))
            }
        }
    }
    pub(super) fn gallery_key(&mut self, k: Key) {
        let Some(i) = self.wall_control else {
            return;
        };
        match k {
            Key::Right => self.wall_control = Some((i + 1).min(7)),
            Key::Left => self.wall_control = Some(i.saturating_sub(1)),
            Key::Down if self.rows.len() > 1 => {
                self.wall_control = None;
                self.at = 1;
                // The picture under the button, not the one with the same number.
                self.rows[1].at = [0, 0, 1, 1, 1, 1, 3, 3][i.min(7)].min(self.rows[1].items.len() - 1);
            }
            Key::Up => {
                self.wall_control = None;
                self.at = 0;
            }
            Key::Back => self.go(Home),
            Key::Ok if i < FILTERS.len() => {
                self.data.insert("filter".into(), json!(FILTERS[i].0));
                self.rows = rows(&self.data, Walls);
                self.at = 0;
                self.vertical = 0.;
                self.scroll_goal = 0.;
            }
            Key::Ok if i == 6 => {
                if get(&self.data, "walls")["refreshing"] != true {
                    self.act(EditWall(json!({"action":"refresh"})));
                }
            }
            Key::Ok => self.show(Options(Section::Rotation)),
            _ => {}
        }
    }
}

impl Shell {
    pub(super) fn recent_key(&mut self, k: Key) {
        if matches!(k, Key::Back) {
            return self.back();
        }
        let list_down = self.layout("recents");
        let m = self.menus.last_mut().unwrap();
        let row = &mut m.groups[0];
        if row.items.is_empty() {
            if matches!(k, Key::Ok) {
                self.back();
            }
            return;
        }
        let n = row.items.len();
        // Blue Crimson's list runs down: Right is the row's own ×, Up from the first row is Close all.
        if list_down {
            let lane = self.recent_lane;
            match k {
                Key::Down if lane == 2 => self.recent_lane = 0,
                Key::Down => (row.at, self.recent_lane) = ((row.at + 1).min(n - 1), 0),
                Key::Up if row.at == 0 || lane == 2 => self.recent_lane = 2,
                Key::Up => (row.at, self.recent_lane) = (row.at - 1, 0),
                Key::Right if lane == 0 => self.recent_lane = 1,
                Key::Left if lane == 1 => self.recent_lane = 0,
                _ => {}
            }
            if !matches!(k, Key::Ok) {
                return;
            }
        }
        match k {
            Key::Left | Key::Right if self.recent_lane != 2 => {
                row.at = step(row.at, if matches!(k, Key::Left) { -1 } else { 1 }, n)
            }
            Key::Up => self.recent_lane = (self.recent_lane + 1).min(2),
            Key::Down => {
                if self.recent_lane == 2 {
                    row.at = 0;
                }
                self.recent_lane = self.recent_lane.saturating_sub(1);
            }
            Key::Ok if !self.wait.contains("recent") => {
                let Some(Launch(id)) = row.selected().map(|t| t.action.clone()) else {
                    return;
                };
                match self.recent_lane {
                    2 => self.request("recent", "/recent/close-all", Some(json!({}))),
                    1 => self.request("recent", "/recent/close", Some(json!({"id":id}))),
                    _ => {
                        if self.panel.is_none() {
                            self.menus.clear();
                            self.slide = 0.;
                        }
                        self.send(&id, json!({}));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Shell {
    pub(super) fn setting_choices(&mut self, k: &'static str) {
        let Some(m) = self.menus.last() else { return };
        let Some(t) = m.current().selected() else {
            return;
        };
        let pick = json!({"title":t.title,"value":t.note});
        self.data.insert("pick".into(), pick);
        self.show(Options(Section::Pick(k)))
    }
    pub(super) fn settings_key(&mut self, k: Key) {
        let page = |m: &Menu| (m.side, m.group);
        let before = self.menus.last().map(page);
        self.settings_press(k);
        if let Some(m) = self.menus.last_mut() {
            if before != Some(page(m)) {
                m.turned = Instant::now()
            }
        }
    }
    fn settings_press(&mut self, k: Key) {
        let look = crate::settings::design(&self.data);
        let m = self.menus.last_mut().unwrap();
        let side = matches!(look, "sidebar" | "columns");
        if m.side {
            let cols = if side { 1 } else { 2 };
            if m.reordering && matches!(k, Key::Back | Key::Ok) {
                m.reordering = false;
                if matches!(k, Key::Back) {
                    m.refresh(&self.data);
                } else {
                    let ids: Vec<_> = m
                        .groups
                        .iter()
                        .filter(|r| r.key != "power")
                        .map(|r| r.key)
                        .collect();
                    let key = crate::settings::order_key(m.kind);
                    self.act(Save(key, json!(ids)));
                }
                return;
            }
            let delta = match k {
                Key::Up => -cols,
                Key::Down => cols,
                Key::Left if !side && m.group % 2 == 1 => -1,
                Key::Right if !side && m.group.is_multiple_of(2) => 1,
                Key::Back => return self.back(),
                Key::Ok | Key::Right if matches!(k, Key::Ok) || side => {
                    if m.reordering {
                        return;
                    }
                    if m.current().key == "remote" {
                        let a = m.current().items[0].action.clone();
                        return self.act(a);
                    }
                    m.side = false;
                    m.scroll = 0.;
                    m.groups[m.group].at = 0;
                    return;
                }
                _ => return,
            };
            let i = m.group;
            let j = i as i32 + delta;
            if j < 0 {
                return;
            }
            let end = m.groups.len() - usize::from(m.reordering);
            if j as usize >= end && !matches!(k, Key::Down) {
                return;
            }
            let j = (j as usize).min(end - 1);
            if m.reordering && i != j {
                let row = m.groups.remove(i);
                m.groups.insert(j, row);
            }
            m.group = j;
            m.scroll = 0.;
        } else {
            let row = &mut m.groups[m.group];
            let cols = if look == "tiles" { 4 } else { 1 };
            match k {
                Key::Back => m.side = true,
                Key::Left if side => m.side = true,
                Key::Up if row.at >= cols => row.at -= cols,
                Key::Down if row.at / cols + 1 < row.items.len().div_ceil(cols) => {
                    row.at = (row.at + cols).min(row.items.len() - 1)
                }
                Key::Left if !row.at.is_multiple_of(cols) => row.at -= 1,
                Key::Right if row.at % cols < cols - 1 && row.at + 1 < row.items.len() => {
                    row.at += 1
                }
                Key::Ok => {
                    if let Some(t) = row.selected() {
                        let a = t.action.clone();
                        self.act(a)
                    }
                }
                _ => {}
            }
        }
    }
}
