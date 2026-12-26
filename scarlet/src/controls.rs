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
                        ("ps5", "PS5", "playstation"),
                        ("switch", "Switch", "switch"),
                        ("switch2", "Switch 2", "switch2"),
                        ("xbox", "Xbox", "xbox"),
                        ("appletv", "Apple TV", "appletv"),
                        ("pc", "PC", "windows"),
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
                    let page = PORTS.iter().position(|p| p == id).map_or("hdmi1", |i| ["hdmi1", "hdmi2", "hdmi3", "hdmi4"][i]);
                    items.push(choice("Logos…", "image", Show(Options(Section::Page(page)))));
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
                        items.push(choice("Delete app", "remove", DeleteApp(id.clone(), title.clone())));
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
            Detail(item) => {
                let id = strv(&item["initialId"]);
                let saved = get(&self.data, &format!("list-{}", self.page.kind()));
                let has = |k: &str| list(&saved[k]).iter().any(|v| v["key"] == id || v["anime_id"] == id);
                let listed = has("items");
                items.push(choice("Go to title", "media-info", tile.action.clone()));
                items.push(choice(
                    if listed { "Remove from My list" } else { "Add to My list" },
                    if listed { "media-check" } else { "media-plus" },
                    ListTitle(item.clone()),
                ));
                if has("recent") {
                    items.push(choice("Remove from Continue watching/Recently watched", "remove", ForgetTitle(id.into())))
                }
                if self.page == Anime {
                    let gone = shelves::hidden(&self.data, id);
                    items.push(choice(if gone { "Show this anime again" } else { "Hide this anime" }, if gone { "add" } else { "hidden" }, HideAnime(id.into(), title.clone(), !gone)))
                }
            }
            HiddenApps => {
                let apps = list(&get(&self.data, "apps")["apps"]);
                for id in list(&get(&self.data, "settings")["hiddenLauncherApps"])
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|id| !crate::model::helper(id))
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
    /// A held OK in the settings: a setting that differs from its default can go back to it, everything else moves at once.
    pub(super) fn setting_menu(&mut self) {
        let anchor = self.option_anchor([1200., 128., 600., 70.]);
        let Some(m) = self.menus.last_mut() else { return };
        if !m.side && shelves::fixed(m.current().key) {
            return;
        }
        let row = m.current().selected().filter(|_| !m.side);
        let Some((title, key)) = row.and_then(|t| if let Choice(key) = t.action { Some((t.title.clone(), key)) } else { None }) else {
            m.reordering = true;
            return;
        };
        let theme = key == "overallTheme";
        let mut items = vec![choice("Move", "move", MoveRow)];
        if let Some(value) = crate::settings::usual(key).filter(|v| *v != crate::settings::current(&self.data, key)) {
            items.push(choice("Back to the default", "sync", Store(key, value)))
        }
        if theme && get(&self.data, "settings")["mylookBase"].is_string() {
            items.push(choice("Restore Default’s saved look", "image", CopyStyle(None)));
            for (id, name) in [("aurora", "Scarlet"), ("glass", "Liquid Glass"), ("midnight", "Midnight")] {
                items.push(choice(&format!("Copy {name} to Default"), "image", CopyStyle(Some(id))))
            }
        }
        if items.len() == 1 {
            m.reordering = true;
            return;
        }
        self.context_menu = Some(Context::new(&title, anchor, items))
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
            .find(|(_, f)| matches!(f, Focus::Option(_, i) if *i == at))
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
            Key::Ok => self.show(Options(Section::Page("rotation"))),
            _ => {}
        }
    }
}

impl Shell {
    pub(super) fn recent_key(&mut self, k: Key) {
        if matches!(k, Key::Back) {
            return self.back();
        }
        // Tempest's list runs down.
        let list_down = crate::model::tempest(get(&self.data, "settings"), "recents");
        let m = self.menus.last_mut().unwrap();
        let row = &mut m.groups[0];
        if row.items.is_empty() {
            if matches!(k, Key::Ok) {
                self.back();
            }
            return;
        }
        let n = row.items.len();
        // Right is the row's own ×, Up from the first row is Close all.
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
            Key::Down if crate::model::crimson(get(&self.data, "settings"), "recents") => self.recent_lane = 0,
            Key::Down => {
                if self.recent_lane == 2 {
                    row.at = 0;
                }
                self.recent_lane = self.recent_lane.saturating_sub(1);
            }
            Key::Ok => {
                let Some(Launch(id)) = row.selected().map(|t| t.action.clone()) else {
                    return;
                };
                // Another app can be closed meanwhile; opening one waits, or Close all would take it as well.
                if self.recent_lane != 1 && self.writes.contains("recent") {
                    return self.say("One moment…");
                }
                match self.recent_lane {
                    2 => self.request("recent", "/recent/close-all", Some(json!({}))),
                    1 => self.request("recent", "/recent/close", Some(json!({"id":id}))),
                    _ => {
                        if self.panel.is_none() {
                            self.dismiss(Recent)
                        }
                        self.act(Launch(id));
                    }
                }
            }
            _ => {}
        }
    }
}

impl Shell {
    /// Keeps a choice made in a list. Most keys are a setting of that name; a point leads into a group of them.
    pub(super) fn store(&mut self, k: &'static str, v: &'static str) {
        let cfg = get(&self.data, "settings");
        let with = |group: &str, key: &str, value: &str| {
            let mut all = if cfg[group].is_object() { cfg[group].clone() } else { json!({}) };
            let map = all.as_object_mut().unwrap();
            if value.is_empty() {
                map.remove(key);
            } else {
                map.insert(key.into(), json!(value));
            }
            all
        };
        let own = matches!(v, "crimson" | "tempest");
        match k {
            "idleSeconds" | "pausedIdleSeconds" => self.act(Save(k, json!(v.parse::<u32>().unwrap_or(15)))),
            "fwSpeed" => self.act(StartSaver(Some(v))),
            "overallTheme" => {
                let was = crate::model::theme(cfg) == "crimson";
                let layouts = &cfg["layouts"];
                let all = crate::model::PARTS.iter().filter(|p| layouts[p.0] == "crimson").count();
                self.save_settings(json!({(k):v}));
                self.rebuild();
                if v == "crimson" && all < crate::model::PARTS.len() {
                    self.show(Options(Section::Ask("skin-on")))
                } else if was && !matches!(v, "crimson" | "dynamic") && all > 0 {
                    self.show(Options(Section::Ask("skin-off")))
                }
            }
            // Square corners lie over the layouts and change none of them.
            "layouts.all" if v == "square" => {
                let all: serde_json::Map<String, Value> = crate::model::PARTS.iter().map(|p| (p.0.to_owned(), json!(true))).collect();
                self.save_settings(json!({"squares":all}));
                self.rebuild()
            }
            _ if k.starts_with("layouts.") && k != "layouts.all" && v == "square" => {
                let mut all = if cfg["squares"].is_object() { cfg["squares"].clone() } else { json!({}) };
                all[&k[8..]] = json!(true);
                self.save_settings(json!({"squares":all}));
                self.rebuild()
            }
            "layouts.all" if v == "dynamic" => {
                self.save_settings(json!({"squares":{},"layouts":crate::settings::dynamic_default()["look"]["layouts"]}));
                self.rebuild()
            }
            "layouts.all" => {
                let mut all = with("layouts", "home", v);
                for part in ["quick", "picker", "recents"] {
                    if v.is_empty() {
                        all.as_object_mut().unwrap().remove(part);
                    } else {
                        all[part] = json!(v)
                    }
                }
                // Tempest has these four; Blue Crimson and Standard go for every part.
                if v != "tempest" {
                    for part in ["tv", "anime", "pc", "settings"] {
                        if v.is_empty() {
                            all.as_object_mut().unwrap().remove(part);
                        } else {
                            all[part] = json!(v)
                        }
                    }
                }
                self.save_settings(json!({"layouts":all,"squares":{}}));
                self.rebuild()
            }
            _ if k.starts_with("layouts.") => {
                let part = &k[8..];
                let own = own || part == "home" && matches!(v, "stillwater" | "icons");
                let layouts = with("layouts", part, if own || part == "quick" { v } else { "" });
                let mut body = json!({"layouts":layouts});
                // Another layout has its own corners.
                if crate::model::square(cfg, part) {
                    let mut all = cfg["squares"].clone();
                    all.as_object_mut().unwrap().remove(part);
                    body["squares"] = all
                }
                match part {
                    "home" if !own => body["theme"] = json!(v),
                    "picker" => body["inputPickerTheme"] = json!("overall"),
                    "pc" if !own => body["pcTheme"] = json!(v),
                    "settings" if !own => body["settingsDesign"] = json!(v),
                    _ => {}
                }
                self.save_settings(body);
                match part {
                    "tv" | "anime" => {
                        let p = if part == "tv" { Tv } else { Anime };
                        if !own {
                            self.save_pref(p, "layout", json!(v))
                        }
                        self.places.retain(|x| !x.is(p));
                        self.catalog_changed(p, false)
                    }
                    "pc" => {
                        self.places.retain(|x| !x.is(Pc));
                        if self.page == Pc {
                            self.rebuild()
                        }
                    }
                    _ => self.rebuild(),
                }
            }
            _ if k.starts_with("themes.") => {
                let part = &k[7..];
                self.save_settings(json!({"themes":with("themes", part, v)}));
                // The web player has a look of its own for each catalog.
                if matches!(part, "tv" | "anime") {
                    let name = match crate::model::theme(crate::model::look(&self.data, part)) {
                        "midnight" | "black" => "Midnight",
                        "glass" => "Liquid Glass",
                        _ => "Aurora Liquid Glass",
                    };
                    self.save_pref(if part == "tv" { Tv } else { Anime }, "theme", json!(name))
                }
                self.rebuild()
            }
            // The glass comes or goes as it does between two pages.
            _ if k.starts_with("header.") => self.save_settings(json!({"headerModes":with("headerModes", &k[7..], v)})),
            _ if k.starts_with("logo.") || k.starts_with("symbol.") => {
                let port = PORTS.iter().position(|p| k.ends_with(&p[14..])).unwrap_or(0);
                self.act(SetLogo(port, k.starts_with("logo."), v))
            }
            _ if k.starts_with("port.") => self.act(SetInput(format!("com.webos.app.{}", &k[5..]), v)),
            "rotate.minutes" => self.act(Rotate("minutes", json!(v.parse::<u32>().unwrap_or(60)))),
            "rotate.category" => self.act(Rotate("category", json!(v))),
            _ => self.act(Save(k, json!(v))),
        }
        self.redraw_menus()
    }
    /// A page opened from the settings page on screen.
    pub(super) fn open_page(&mut self, id: &'static str) {
        let row = crate::settings::sub(&self.data, id);
        let Some(m) = self.menus.last_mut().filter(|m| matches!(m.kind, Launcher | Television)) else {
            return self.show(Options(Section::Page(id)));
        };
        m.sub.push(row);
        m.side = false;
        m.scroll = 0.;
        m.turned = Instant::now();
        self.hits.clear()
    }
    pub(super) fn settings_key(&mut self, k: Key) {
        let page = |m: &Menu| (m.side, m.group);
        let (before, place) = (self.menus.last().map(page), self.settings_place());
        self.settings_press(k);
        self.read_privacy(place);
        let Some(m) = self.menus.last_mut() else { return };
        if before != Some(page(m)) {
            // Running through the categories the page beside them never goes out completely.
            m.turned = if before.is_some_and(|b| b.0 && m.side) { Instant::now() - Duration::from_millis(25) } else { Instant::now() }
        }
    }
    /// The settings page on screen, and whether the focus is in it.
    pub(super) fn settings_place(&self) -> Option<(&'static str, bool)> {
        self.menus.last().filter(|m| matches!(m.kind, Launcher | Television)).map(|m| (m.current().key, !m.side))
    }
    /// The Privacy page asks the TV each time the focus goes into it, whichever way, and shows what is known meanwhile. Passing
    /// its category asks only when nothing is known.
    pub(super) fn read_privacy(&mut self, before: Option<(&'static str, bool)>) {
        let now = self.settings_place();
        let Some(("privacy", inside)) = now.filter(|_| now != before) else { return };
        let st = get(&self.data, "privacy");
        if inside || !st.is_object() || st["failed"] == true {
            self.privacy_status()
        }
    }
    fn settings_press(&mut self, k: Key) {
        // The arrows go on from the category the pointer has marked.
        self.take_hover();
        let look = crate::settings::design(&self.data, self.menus.last().unwrap().kind);
        let m = self.menus.last_mut().unwrap();
        let side = matches!(look, "sidebar" | "columns");
        if m.reordering && matches!(k, Key::Back | Key::Ok) {
            m.reordering = false;
            if matches!(k, Key::Back) {
                // The fresh rows are in the order from before.
                return m.refresh(&self.data);
            }
            let (key, ids): (&str, Vec<_>) = if m.side {
                (crate::settings::order_key(&self.data, m.kind), m.groups.iter().filter(|r| r.key != "power").map(|r| json!(r.key)).collect())
            } else {
                (crate::settings::rows_of(m.kind, m.current().key), m.current().items.iter().filter(|t| !t.id.is_empty()).map(|t| json!(t.id)).collect())
            };
            let mut all = get(&self.data, "settings")["settingsRows"].clone();
            if !all.is_object() {
                all = json!({})
            }
            let mut ids = ids;
            if key == hdmi::SIDES.0 {
                // "This menu" has no switch there, and keeps its place.
                let old = list(&all[key]).to_vec();
                let at = old.iter().position(|v| v == "menu").or_else(|| hdmi::PAGES.iter().position(|p| p.0 == "menu")).unwrap_or(0);
                ids.insert(at.min(ids.len()), json!("menu"))
            }
            all[key] = json!(ids);
            return self.act(Save("settingsRows", all));
        }
        if m.side {
            let cols = if side { 1 } else { 2 };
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
            // Power stays last where there is one; the settings of PC, TV and Anime have none.
            let end = m.groups.len() - usize::from(m.reordering && m.groups.last().is_some_and(|r| r.key == "power"));
            if j as usize >= end && !matches!(k, Key::Down) {
                return;
            }
            let j = (j as usize).min(end - 1);
            if m.reordering && i != j {
                let row = m.groups.remove(i);
                m.groups.insert(j, row);
            }
            m.turn_to(j);
            return;
        }
        let cols = if look == "tiles" { 4 } else { 1 };
        // One page up: the one this was opened from, then the categories.
        if matches!(k, Key::Back) || (matches!(k, Key::Left) && side && !m.reordering) {
            if m.sub.pop().is_none() {
                m.side = true
            }
            m.scroll = 0.;
            m.turned = Instant::now();
            return;
        }
        let moving = m.reordering;
        let row = m.page_mut();
        let (at, n) = (row.at, row.items.len());
        let to = match k {
            Key::Up if at >= cols => at - cols,
            Key::Down if at / cols + 1 < n.div_ceil(cols) => (at + cols).min(n - 1),
            Key::Left if !at.is_multiple_of(cols) => at - 1,
            Key::Right if at % cols < cols - 1 && at + 1 < n => at + 1,
            Key::Ok => {
                if let Some(a) = row.selected().map(|t| t.action.clone()) {
                    self.act(a)
                }
                return;
            }
            _ => return,
        };
        if moving {
            row.shift(at, to)
        } else {
            row.at = to
        }
    }
}
