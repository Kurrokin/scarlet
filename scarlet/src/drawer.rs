//! Aurora's two-column controls and four-column launch buttons. Geometry is
//! recomputed on settings or device changes, never during an animation.
use super::*;
use crate::customize::{shown, spec, Section};
fn contains(v: &Value, k: &str) -> bool {
    list(v).iter().any(|x| x == k)
}
pub(super) struct Button {
    pub id: String,
    pub icon: String,
    pub title: String,
    pub note: String,
    pub hint: String,
    pub art: String,
    pub q: Rect,
    pub on: bool,
    /// Full width, as the viewer chose it.
    pub wide: bool,
    /// What the last line of Blue Crimson's card says.
    pub line: String,
    pub group: &'static str,
}
#[derive(Default)]
pub(super) struct Drawer {
    pub dirty: bool,
    pub buttons: Vec<Button>,
    pub at: usize,
    pub height: f32,
    pub offset: f32,
    pub goal: f32,
    pub adjusting: bool,
    /// The wallpaper was changed since the icon beside the power button was pressed: OK keeps it, and does not open the gallery.
    pub swapped: bool,
    pub moving: bool,
    /// It was drawn while nothing was lit.
    pub dark: bool,
    pub avatar: String,
    pub avatar_color: [f32; 4],
    /// Tempest's deck along the bottom instead of the drawer on the right.
    pub deck: bool,
    /// Blue Crimson's card in the corner.
    pub card: bool,
    /// Square corners.
    pub square: bool,
}
pub(super) fn date(at: Option<i64>) -> String {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    let time = at
        .map(|t| (t / 1000) as _)
        .unwrap_or_else(|| unsafe { libc::time(std::ptr::null_mut()) });
    if unsafe { libc::localtime_r(&time, &mut tm) }.is_null() {
        return String::new();
    }
    let d = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][tm.tm_wday as usize];
    let m = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][tm.tm_mon as usize];
    if at.is_some() {
        format!("{} {m}, {:02}:{:02}", tm.tm_mday, tm.tm_hour, tm.tm_min)
    } else {
        format!("{d}, {} {m}", tm.tm_mday)
    }
}
fn history(at: Option<i64>) -> String {
    at.map(|ms| date(Some(ms)))
        .unwrap_or_else(|| "Not recorded".into())
}
use crate::picture::presets;
fn button(data: &Data, id: &str, icon: &str, group: &'static str, q: Rect) -> Button {
    let spec = spec();
    let cfg = get(data, "settings");
    let pic = get(data, "picture");
    let status = get(data, "status");
    // A connection's large tile and its round button are the same switch.
    let known = |id: &str| list(&spec["features"]).iter().any(|f| f == id);
    let base = id.strip_suffix("Big").filter(|b| known(b)).unwrap_or(id);
    let feature = &get(data, "features")[base];
    let mut title = strv(&spec["names"][id]).to_owned();
    // At a size that reads from the sofa, Aurora's sentence is wider than the panel.
    let mut hint = match id {
        "pictureCycle" => "◀ ▶ changes it · OK opens · hold OK to edit",
        _ => strv(&spec["hints"][id]),
    }
    .to_owned();
    let mut art = String::new();
    if let Some(app) = id.strip_prefix("app:") {
        if let Some(v) = list(&get(data, "apps")["apps"])
            .iter()
            .find(|a| a["id"] == app)
        {
            let entry = crate::model::app(v);
            title = entry.title;
            art = entry.icon;
        } else {
            title = app.to_owned()
        }
        hint = title.clone()
    }
    let game = pic["gameOptimizerActive"] == true;
    let on = match id {
        "wifi" => status["wifi"]["on"] == true || status["wired"] == true,
        "dnd" => cfg["dnd"] == true,
        "pointerLeaves" => cfg["pointerLeaves"] == true,
        // In use while something is connected, also when nothing new may come in.
        "bluetooth" => cfg["btOpen"] != false || list(&get(data, "bluetooth")["devices"]).iter().any(|d| d["connected"] == true),
        "uiDim" => crate::model::ui_light(cfg) < 100,
        "dashboard" | "game" => game,
        "eco" => pic["pictureMode"] == "eco",
        _ => feature["enabled"] == true,
    };
    let note = match id {
        "pictureCycle" => {
            let (opts, at) = presets(data);
            let name = at.map(|i| strv(&opts[i]["name"])).unwrap_or("");
            let mode = strv(&pic["pictureMode"]);
            if !name.is_empty() {
                name.into()
            } else if mode.is_empty() {
                "Loading…".into()
            } else {
                spec["modes"][mode].as_str().unwrap_or(mode).into()
            }
        }
        "wifi" => if status["wired"] == true {
            "Wired"
        } else if status["wifi"]["on"] == true {
            status["wifi"]["ssid"].as_str().unwrap_or("Wi-Fi")
        } else if status["wifi"]["enabled"] == false {
            "Wi-Fi off"
        } else if status.is_null() {
            "…"
        } else {
            "Offline"
        }
        .into(),
        "bluetooth" => list(&get(data, "bluetooth")["devices"])
            .iter()
            .find(|d| d["connected"] == true)
            .map_or(if on { "On" } else { "Off" }, |d| strv(&d["name"]))
            .into(),
        "dashboard" => format!("Optimizer {}", if game { "on" } else { "off" }),
        "wallpaperCycle" => "OK to adjust".into(),
        "sleep" => match get(data, "sleep")["minutesLeft"].as_u64().unwrap_or(0) {
            0 => "Off".into(),
            n => format!("Off in {n} min"),
        },
        "pixelCleaningBig" => match (get(data, "pixel")["activatedAt"].as_i64(), get(data, "pixel")["finishedAt"].as_i64()) {
            (None, None) => "No run recorded yet".into(),
            (from, to) => format!("Activated · {}\nFinished · {}", history(from), history(to)),
        },
        _ if base != id => if feature["available"] == false {
            "Unavailable"
        } else if feature.is_null() {
            "…"
        } else if on {
            "On"
        } else {
            "Off"
        }
        .into(),
        "brightness" => pic["backlight"]
            .as_u64()
            .map(|b| b.to_string())
            .unwrap_or_else(|| "--".into()),
        _ => String::new(),
    };
    if contains(&spec["features"], id) {
        hint = format!(
            "{} · {}",
            title,
            if feature["available"] != true {
                "Unavailable"
            } else if on {
                "On"
            } else {
                "Off"
            }
        )
    }
    if !group.is_empty() && !hint.contains("hold") {
        hint.push_str(" · hold OK to edit")
    }
    // The only sign that one was recorded: shortcuts of the remote say nothing on the screen.
    if let ("bug", Some(n @ 1..)) = (id, get(data, "bugs")["count"].as_u64()) {
        hint = format!("{title} · {n} kept on this TV")
    }
    let line = match (group, id) {
        (_, "bug") => hint.clone(),
        (_, "pictureCycle") => "◀ ▶ changes it · OK opens".to_owned(),
        (_, "brightness") => "◀ ▶ changes the brightness".into(),
        (_, "wallpaperCycle" | "wallTop") => "OK, then ◀ ▶ changes it".into(),
        ("grid", "voiceBig" | "webosBig") => "OK switches it · hold OK to edit".into(),
        ("grid", _) => "OK opens it · hold OK to edit".into(),
        (_, "volume") => get(data, "volume")["volume"].as_u64().map_or(title.clone(), |v| format!("{title} · {v}")),
        (_, "thumbs") => format!("{title} · {}", crate::settings::thumbs(cfg).1),
        (_, "dnd" | "uiDim" | "eco" | "game" | "pointerLeaves") => format!("{title} · {}", if on { "On" } else { "Off" }),
        _ if contains(&spec["features"], id) => hint.clone(),
        (_, "screenOff") => "Screen off".into(),
        (_, "profile") => "Profile".into(),
        _ => title.clone(),
    };
    Button {
        wide: q[2] > 200.,
        line,
        id: id.into(),
        icon: icon.into(),
        title,
        note,
        hint,
        art,
        q,
        on,
        group,
    }
}
impl Drawer {
    /// Where it lies on the screen. The buttons' places start from its corner.
    pub fn place(&self) -> Rect {
        if self.deck {
            [96., 1026. - self.height, 1728., self.height]
        } else if self.card {
            [1412., 28., 480., self.height.min(1024.)]
        } else {
            [1452., 28., 440., self.height.min(1024.)]
        }
    }
    /// The bar inside the brightness button, on the screen: where it starts and how long it is.
    pub fn brightness(&self) -> (f32, f32) {
        let b = self.buttons.iter().find(|b| b.id == "brightness").map_or([23., 0., 394., 0.], |b| b.q);
        (self.place()[0] + b[0] + 74., b[2] - 146.)
    }
    /// What ◀ ▶ and OK do while the wallpaper is being changed.
    pub fn adjust_hint(&self) -> &'static str {
        if self.swapped && self.buttons[self.at].id == "wallTop" {
            "◀ ▶ changes it · OK keeps it"
        } else {
            "◀ ▶ changes it · OK opens the gallery"
        }
    }
    /// The same buttons on the deck: tiles in four columns, brightness and the round buttons right of them.
    fn lay_deck(&mut self) {
        let (mut col, mut row, mut round) = (0, 0, 0);
        for b in &mut self.buttons {
            match (b.group, b.id.as_str()) {
                ("grid", _) => {
                    let wide = b.q[2] > 200.;
                    if wide && col == 3 {
                        (col, row) = (0, row + 1)
                    }
                    b.q = [340. + 188. * col as f32, 28. + 100. * row as f32, if wide { 364. } else { 176. }, 88.];
                    col += 1 + usize::from(wide);
                    if col > 3 {
                        (col, row) = (0, row + 1)
                    }
                }
                ("round", _) => {
                    b.q = [1116. + 75.14 * (round % 8) as f32, 108. + 74. * (round / 8) as f32, 58., 58.];
                    round += 1
                }
                (_, "brightness") => b.q = [1116., 28., 584., 64.],
                _ => {}
            }
        }
        let tiles = (row + usize::from(col > 0)) as f32 * 100. - 12.;
        let circles = 64. + usize::div_ceil(round, 8) as f32 * 74.;
        let inner = tiles.max(circles).max(212.);
        self.height = 28. + inner + 52.;
        let below = inner + 28. - 58.;
        let profile = self.buttons.iter().any(|b| b.id == "profile");
        for b in &mut self.buttons {
            match b.id.as_str() {
                "profile" => b.q = [28., below, 58., 58.],
                "screenOff" => b.q = [if profile { 98. } else { 28. }, below, 58., 58.],
                "wallTop" => b.q = [if profile { 168. } else { 98. }, below, 58., 58.],
                _ => {}
            }
        }
        (self.offset, self.goal) = (0., 0.)
    }
    /// A second city under the time.
    fn city(cfg: &Value) -> bool {
        cfg["ccTime"] != false && !strv(&cfg["ccClockZone"]).is_empty()
    }
    /// Blue Crimson's card: tiles in two columns without holes, brightness, round buttons six in a row, and a line with the name.
    fn lay_card(&mut self, data: &Data) {
        let cfg = get(data, "settings");
        let top = if Self::city(cfg) && cfg["ccDate"] != false { 136. } else { 112. };
        let mut y = top;
        // A half tile that would stand alone in its row takes the whole of it.
        let grid: Vec<usize> = (0..self.buttons.len()).filter(|i| self.buttons[*i].group == "grid").collect();
        let mut i = 0;
        while i < grid.len() {
            let pair = !self.buttons[grid[i]].wide && grid.get(i + 1).is_some_and(|j| !self.buttons[*j].wide);
            if pair {
                self.buttons[grid[i]].q = [20., y, 214., 72.];
                self.buttons[grid[i + 1]].q = [246., y, 214., 72.];
                i += 2
            } else {
                self.buttons[grid[i]].q = [20., y, 440., 72.];
                i += 1
            }
            y += 84.
        }
        let profile = self.buttons.iter().any(|b| b.id == "profile");
        let mut round = 0;
        for b in &mut self.buttons {
            match (b.group, b.id.as_str()) {
                ("round", _) => {
                    b.q = [20. + 76. * (round % 6) as f32, y + 76. + 76. * (round / 6) as f32, 60., 60.];
                    round += 1
                }
                (_, "brightness") => b.q = [20., y, 440., 60.],
                (_, "profile") => b.q = [400., 24., 60., 60.],
                (_, "screenOff") => b.q = [if profile { 328. } else { 400. }, 24., 60., 60.],
                (_, "wallTop") => b.q = [if profile { 256. } else { 328. }, 24., 60., 60.],
                _ => {}
            }
        }
        self.height = y + 76. * usize::div_ceil(round, 6) as f32 + 116.
    }
    pub fn rebuild(&mut self, data: &Data) {
        self.square = crate::model::layout_of(get(data, "settings"), "quick") == "square";
        self.deck = crate::model::tempest(get(data, "settings"), "quick");
        self.card = crate::model::crimson(get(data, "settings"), "quick");
        if self.deck {
            self.lay(data, 0);
            self.lay_deck();
            self.dirty = true;
            return;
        }
        self.lay(data, 0);
        if self.card {
            self.lay_card(data);
            return self.reveal();
        }
        for dense in 1..4 {
            if self.height > 1024. {
                self.lay(data, dense)
            }
        }
        self.reveal()
    }
    /// Aurora's own sizes, or smaller ones when the buttons need more room than the screen has: in the last ones the buttons a new
    /// installation starts with fit whole, with the line that names the one under focus.
    fn lay(&mut self, data: &Data, dense: usize) {
        let [first, tile, large, bar, pitch, gap] = [[99., 86., 96., 70., 70., 12.], [95., 80., 88., 64., 66., 12.], [93., 72., 80., 60., 70., 10.], [93., 72., 80., 60., 64., 10.]][dense];
        let prev = self.buttons.get(self.at).map(|b| b.id.clone());
        let cfg = get(data, "settings");
        let src = spec();
        let mut v = Vec::new();
        let profile = cfg["profilesOff"] != true;
        // The second city stands under the clock, so everything beside it moves up.
        let top = if Self::city(cfg) { 18. } else { 28. };
        let corner = |i: f32| [369. - 58. * i, top, 48., 48.];
        let last = f32::from(u8::from(profile));
        v.push(button(data, "wallTop", "image", "", corner(last + 1.)));
        v.push(button(data, "screenOff", "screenOff", "", corner(last)));
        if profile {
            v.push(button(data, "profile", "user", "", corner(0.)));
            let list = list(&cfg["profiles"]["list"]);
            let p = list
                .iter()
                .find(|p| p["id"] == cfg["activeProfile"])
                .or_else(|| list.first())
                .unwrap_or(&Value::Null);
            self.avatar_color =
                hex_color(strv(&p["color"])).unwrap_or([74. / 255., 125. / 255., 1., 1.]);
            self.avatar = if strv(&p["face"]).is_empty() {
                strv(&p["name"])
                    .chars()
                    .next()
                    .unwrap_or('M')
                    .to_uppercase()
                    .to_string()
            } else {
                strv(&p["face"]).into()
            };
        }
        let grid_shown = shown(cfg, true);
        let mut grid: Vec<&str> = [
            "pictureCycle",
            "wifi",
            "bluetooth",
            "sleep",
            "dashboard",
            "pixelCleaningBig",
            "wallpaperCycle",
            "airplayBig",
            "chromecastBig",
            "miracastBig",
            "discoveryBig",
            "voiceBig",
            "webosBig",
        ]
        .into_iter()
        .filter(|id| grid_shown.iter().any(|v| v == *id))
        .collect();
        let order = |group: &str, id: &str| {
            list(&cfg["ccOrder"][group])
                .iter()
                .position(|k| k == id)
                .unwrap_or(usize::MAX)
        };
        grid.sort_by_key(|id| order("grid", id));
        let mut y = first;
        let mut half = false;
        for id in grid {
            let wide = match strv(&cfg["ccGridWidths"][id]) {
                "full" => true,
                "half" => false,
                _ => matches!(id, "pictureCycle" | "pixelCleaningBig"),
            };
            if wide && half {
                y += tile + gap;
                half = false;
            }
            let icon = match id {
                "pictureCycle" => "picture",
                "sleep" => "recent",
                "dashboard" => "game",
                "pixelCleaningBig" => "spark",
                "wallpaperCycle" => "image",
                _ => id.strip_suffix("Big").unwrap_or(id),
            };
            v.push(button(
                data,
                id,
                icon,
                "grid",
                [
                    if half { 226. } else { 23. },
                    y,
                    if wide { 394. } else { 191. },
                    if wide { large } else { tile },
                ],
            ));
            if wide {
                y += large + gap;
            } else {
                if half {
                    y += tile + gap;
                }
                half = !half;
            }
        }
        if half {
            y += tile + gap;
        }
        v.push(button(data, "brightness", "sun", "", [23., y, 394., bar]));
        y += bar + 16.;
        let mut round = vec![];
        let shown = shown(cfg, false);
        for pair in list(&src["buttons"]) {
            let id = strv(&pair[0]);
            if shown.iter().any(|v| v == id) {
                round.push((id.to_string(), strv(&pair[1])));
            }
        }
        for id in list(&cfg["ccApps"]).iter().filter_map(Value::as_str) {
            round.push((format!("app:{id}"), ""));
        }
        round.sort_by_key(|(id, _)| order("round", id));
        let start = v.len();
        for (i, (id, icon)) in round.iter().enumerate() {
            v.push(button(
                data,
                id,
                icon,
                "round",
                [
                    45. + (i % 4) as f32 * 292. / 3.,
                    y + (i / 4) as f32 * pitch,
                    58.,
                    58.,
                ],
            ));
        }
        self.height = y + round.len().div_ceil(4) as f32 * pitch + 43.;
        self.at = v
            .iter()
            .position(|b| Some(&b.id) == prev.as_ref())
            .unwrap_or(if start < v.len() { start } else { 0 });
        self.buttons = v
    }
    pub fn reveal(&mut self) {
        self.dirty = true;
        if self.deck {
            return;
        }
        let [_, y, _, h] = self.buttons[self.at].q;
        // With more than fits, the line at the bottom stays in place and the buttons end above it.
        let end = if self.height > 1024. { if self.card { 968. } else { 969. } } else { 1012. };
        if y < self.goal + 12. {
            self.goal = y - 12.
        } else if y + h > self.goal + end {
            self.goal = y + h - end
        }
        self.goal = self.goal.clamp(0., (self.height - 1024.).max(0.));
    }
    /// How strong a button is drawn that starts at `top` of the panel's picture, `h` tall, above `end`: whole, or cut off at the bottom
    /// a hint that more follows.
    pub fn cut(&self, top: f32, h: f32, end: f32) -> f32 {
        let t = (((end - top) / h - 0.9) / 0.1).clamp(0., 1.);
        if self.height > 1024. { 0.2 + 0.8 * t * t * (3. - 2. * t) } else { 1. }
    }
    pub fn neighbor(&self, k: Key) -> usize {
        let [x, y, w, h] = self.buttons[self.at].q;
        let horizontal = matches!(k, Key::Left | Key::Right);
        let mut best = self.at;
        let mut cost = f32::INFINITY;
        for (i, item) in self.buttons.iter().enumerate() {
            let [l, t, a, b] = item.q;
            if !match k {
                Key::Left => l + a <= x + 4.,
                Key::Right => l >= x + w - 4.,
                Key::Up => t + b <= y + 4.,
                Key::Down => t >= y + h - 4.,
                _ => false,
            } {
                continue;
            }
            let dx = (l + a / 2. - x - w / 2.).abs();
            let dy = (t + b / 2. - y - h / 2.).abs();
            let score = if horizontal {
                dx + 3. * (t - y - h).max(y - t - b).max(0.) + dy * 0.3 + t * 0.05
            } else {
                dy + 3. * (l - x - w).max(x - l - a).max(0.) + dx * 0.3 + l * 0.05
            };
            if score < cost {
                cost = score;
                best = i
            }
        }
        best
    }
}

impl Shell {
    pub(super) fn refresh_drawer(&mut self) {
        if self.menus.iter().any(|m| m.kind == Quick) {
            self.drawer.rebuild(&self.data);
        }
    }
    pub(super) fn drawer_hold(&mut self) {
        use controls::choice;
        let d = &self.drawer;
        let b = &d.buttons[d.at];
        let mut items = vec![];
        match b.id.as_str() {
            "wallpaper" | "wallTop" => items.push(choice("Wallpaper gallery", "walls", Go(Walls))),
            "sleep" => items.push(choice("Cancel sleep timer", "recent", CancelSleep)),
            "screensaver" => items.push(choice("Screensaver settings", "spark", Show(Options(Section::Page("care-saver"))))),
            "screenOff" => return self.show(Options(Section::Ask("restart"))),
            _ => {}
        }
        if b.group == "grid" {
            let width = if b.wide { "half" } else { "full" };
            let mut widths = get(&self.data, "settings")["ccGridWidths"].clone();
            if !widths.is_object() {
                widths = json!({});
            }
            widths[&b.id] = json!(width);
            items.push(choice(
                &format!("Use {width} width"),
                "width",
                Save("ccGridWidths", widths),
            ));
        }
        let add = choice("Add to Quick Settings…", "add", Show(Options(Section::AddQuick)));
        if b.group.is_empty() {
            items.push(add);
            let [x, y, w, h] = b.q;
            let place = [d.place()[0] + x, d.place()[1] + y - d.offset, w, h];
            self.context_menu = Some(controls::Context::new(&b.title, place, items));
            return;
        }
        items.push(choice("Move", "move", MoveControl));
        let remove = if let Some(id) = b.id.strip_prefix("app:") {
            let mut apps = list(&get(&self.data, "settings")["ccApps"]).to_vec();
            apps.retain(|v| v != id);
            Save("ccApps", Value::Array(apps))
        } else {
            ToggleShortcut(b.group == "grid", b.id.clone())
        };
        items.push(choice("Remove from Quick Settings", "remove", remove));
        items.push(add);
        let [x, y, w, h] = b.q;
        self.context_menu = Some(controls::Context::new(
            &b.title,
            [d.place()[0] + x, d.place()[1] + y - d.offset, w, h],
            items,
        ));
    }
    fn drawer_move(&mut self, k: Key) {
        let d = &mut self.drawer;
        let group = d.buttons[d.at].group;
        if matches!(k, Key::Back | Key::Ok) {
            d.moving = false;
            let mut order = get(&self.data, "settings")["ccOrder"].clone();
            if !order.is_object() {
                order = json!({})
            }
            order[group] = Value::Array(
                d.buttons
                    .iter()
                    .filter(|b| b.group == group)
                    .map(|b| json!(b.id))
                    .collect(),
            );
            self.act(Save("ccOrder", order));
            return;
        }
        let target = if matches!(k, Key::Left | Key::Right) {
            step(
                d.at,
                if matches!(k, Key::Left) { -1 } else { 1 },
                d.buttons.len(),
            )
        } else {
            d.neighbor(k)
        };
        if target == d.at || d.buttons[target].group != group {
            return;
        }
        let mut order = get(&self.data, "settings")["ccOrder"].clone();
        if !order.is_object() {
            order = json!({})
        }
        let mut ids: Vec<_> = d.buttons.iter().map(|b| (&b.id, b.group)).collect();
        let entry = ids.remove(d.at);
        ids.insert(target, entry);
        order[group] = Value::Array(
            ids.into_iter()
                .filter(|(_, g)| *g == group)
                .map(|(id, _)| json!(id))
                .collect(),
        );
        self.data
            .entry("settings".into())
            .or_insert_with(|| json!({}))["ccOrder"] = order.clone();
        if let Some(own) = self.data.get_mut("look-quick") {
            own["ccOrder"] = order
        }
        d.rebuild(&self.data)
    }
    fn drawer_picture(&mut self, id: &str, dir: i32) {
        let change = if id == "brightness" {
            let Some(light) = get(&self.data, "picture")["backlight"].as_i64() else {
                return;
            };
            json!({"backlight":(light+dir as i64*5).clamp(0,100)})
        } else {
            let (options, at) = presets(&self.data);
            if options.is_empty() {
                return;
            }
            let next = at
                .map(|i| (i as i32 + dir).rem_euclid(options.len() as i32) as usize)
                .unwrap_or(0);
            crate::picture::change(&options[next])
        };
        self.submit_picture(change)
    }
    pub(super) fn apply_preset(&mut self, id: &str) {
        let Some(p) = crate::picture::all(&self.data)
            .into_iter()
            .find(|p| p["id"] == id)
        else {
            return;
        };
        if !contains(&get(&self.data, "picture")["modes"], strv(&p["mode"])) {
            return self.say("This preset is unavailable for the current picture");
        }
        self.back();
        self.submit_picture(crate::picture::change(&p))
    }
    pub(super) fn preset_menu(&mut self, id: &str) {
        let all = crate::picture::all(&self.data);
        let Some(p) = all.iter().find(|p| p["id"] == id) else {
            return;
        };
        let hidden = list(&get(&self.data, "settings")["pictureHidden"]);
        let hide = !hidden.iter().any(|v| v == id);
        let mut next = hidden
            .iter()
            .filter(|v| **v != id)
            .cloned()
            .collect::<Vec<_>>();
        if hide {
            next.push(json!(id))
        }
        let title = strv(&p["name"]).to_owned();
        let remaining = all
            .into_iter()
            .filter(|p| p["id"] != id)
            .collect::<Vec<_>>();
        let items = vec![
            controls::choice(
                "Rename",
                "user",
                Type(json!({"for":"preset","id":id,"draft":title})),
            ),
            controls::choice(
                if hide {
                    "Hide from the list"
                } else {
                    "Show in the list"
                },
                "picture",
                Save("pictureHidden", json!(next)),
            ),
            controls::choice(
                "Remove preset",
                "remove",
                Save("picturePresets", json!(remaining)),
            ),
        ];
        let anchor = self.option_anchor([1475., 125., 394., 60.]);
        self.context_menu = Some(controls::Context::new(&title, anchor, items));
    }
    pub(super) fn submit_picture(&mut self, change: Value) {
        let Some(pic) = self.data.get_mut("picture").and_then(Value::as_object_mut) else {
            return;
        };
        for (k, v) in change.as_object().unwrap() {
            pic.insert(k.clone(), v.clone());
        }
        if self.wait.contains("picture") {
            let queued = self.queued_picture.get_or_insert_with(|| json!({}));
            if change["pictureMode"].is_string() {
                *queued = change;
            } else {
                queued["backlight"] = change["backlight"].clone();
            }
        } else {
            self.request("picture", "/picture", Some(change))
        }
        self.refresh_drawer()
    }
    pub(super) fn drawer_key(&mut self, k: Key) {
        self.drawer.dirty = true;
        if self.drawer.moving {
            return self.drawer_move(k);
        }
        let d = &mut self.drawer;
        if matches!(k, Key::Back) {
            if d.adjusting {
                d.adjusting = false;
                return;
            }
            return self.back();
        }
        let id = d.buttons[d.at].id.clone();
        if matches!(k, Key::Left | Key::Right) {
            let dir = if matches!(k, Key::Left) { -1 } else { 1 };
            if matches!(id.as_str(), "brightness" | "pictureCycle") {
                return self.drawer_picture(&id, dir);
            }
            if d.adjusting && matches!(id.as_str(), "wallpaperCycle" | "wallTop") {
                d.swapped = true;
                if !self.writes.contains("wallpaper") {
                    self.request("wallpaper", "/wallpaper", Some(json!({"direction":dir})))
                }
                return;
            }
        }
        if !matches!(k, Key::Ok) {
            let to = d.neighbor(k);
            if to != d.at {
                d.adjusting = false
            }
            d.at = to;
            d.reveal();
            return;
        }
        match id.as_str() {
            "inputs" | "input" => self.show(Inputs),
            "recent" => self.show(Recent),
            "apps" => self.go(Apps),
            "walls" => self.go(Walls),
            "wallpaperCycle" | "wallTop" if !d.adjusting => (d.adjusting, d.swapped) = (true, false),
            "wallTop" if d.swapped => d.adjusting = false,
            "wallpaperCycle" | "wallTop" => {
                d.adjusting = false;
                self.go(Walls)
            }
            "wallpaper" => {
                if !self.writes.contains("wallpaper") {
                    self.request("wallpaper", "/wallpaper", Some(json!({"random":true})))
                }
            }
            "brightness" => {}
            "pictureCycle" | "picture" => self.show(Options(Section::Picture)),
            "volume" => self.show(Options(Section::Volume)),
            "sleep" => self.show(Options(Section::Sleep)),
            "settings" => self.show(Television),
            "profile" => self.show(Options(Section::Profiles)),
            "aurora" => self.show(Launcher),
            "bluetooth" => self.show(Options(Section::Bluetooth)),
            "screenOff" => {
                self.dismiss(Quick);
                self.act(Command("screen-off"));
            }
            "dashboard" => self.act(Command("dashboard")),
            "screensaver" => {
                self.dismiss(Quick);
                self.act(Command("screensaver-start"));
            }
            "eco" | "game" | "soundbar" => self.request("mode", &format!("/cmd/{id}"), None),
            "plexSync" => self.request("sync", "/plex/refresh", Some(json!({}))),
            "plex" => {
                let pc = crate::model::header(get(&self.data, "settings")).items.into_iter().find(|t| t.title == "PC");
                match pc {
                    Some(t) if self.panel.is_none() => self.act(t.action),
                    _ => self.go(Pc),
                }
            }
            "dnd" => self.act(Save("dnd", json!(get(&self.data, "settings")["dnd"] != true))),
            "pointerLeaves" => self.act(Save("pointerLeaves", json!(get(&self.data, "settings")["pointerLeaves"] != true))),
            // Quick Settings leaves the picture first.
            "bug" | "relaunch" => {
                self.dismiss(Quick);
                self.act(Command(if id == "bug" { "bug-later" } else { "restart-launcher" }))
            }
            // Through the four sizes there were first.
            "thumbs" => {
                let now = crate::settings::thumbs(get(&self.data, "settings")).0;
                let next = [2, 6, 9, 10].into_iter().find(|n| *n > now).unwrap_or(2);
                self.act(Save("youtubeThumbs", json!(next.to_string())))
            }
            "uiDim" => {
                let dimmed = crate::model::ui_light(get(&self.data, "settings")) < 100;
                self.act(Save("uiLight", json!(if dimmed { 100 } else { 30 })))
            }
            _ if id.starts_with("app:") => {
                if self.panel.is_none() {
                    self.dismiss(Quick)
                }
                self.send(&id[4..], json!({}));
            }
            "airplayBig" => self.show(Options(Section::Cast("airplay"))),
            "chromecastBig" => self.show(Options(Section::Cast("chromecast"))),
            "miracastBig" => self.show(Options(Section::Cast("miracast"))),
            "discoveryBig" => self.show(Options(Section::Cast("discovery"))),
            _ if contains(&spec()["features"], id.strip_suffix("Big").unwrap_or(&id)) => {
                let id = id.strip_suffix("Big").unwrap_or(&id);
                let f = &get(&self.data, "features")[id];
                if f["available"] == true {
                    let on = f["enabled"] != true;
                    self.act(Connection(id.to_owned(), on))
                }
            }
            "wifi" => self.show(Options(Section::Wifi)),
            "pixelCleaning" | "pixelCleaningBig" => self.show(Options(Section::Ask("pixel"))),
            // Search and Cinema look through TV's titles.
            _ => {
                self.go(Tv);
                if !self.panel_mode() && self.page == Tv {
                    self.show(Keyboard)
                }
            }
        }
    }
}
