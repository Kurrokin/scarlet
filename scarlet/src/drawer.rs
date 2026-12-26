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
    /// An HDMI input's tab.
    pub tab: Option<Tab>,
}
/// An HDMI input above the tiles (quick.rs draws it, also for the menu of an input).
#[derive(Clone)]
pub(super) struct Tab {
    pub id: String,
    pub logo: &'static str,
    pub glyph: &'static str,
    /// A picture of the owner's own instead of the logo.
    pub art: String,
    pub name: String,
    /// "HDMI 1 · On".
    pub state: String,
    pub dot: Option<[f32; 4]>,
    /// It is on the screen now.
    pub here: bool,
    /// How far it has grown in a row that is dynamic, 0 to 1.
    pub grown: f32,
}
impl Tab {
    pub fn port(&self) -> u64 {
        crate::model::PORTS.iter().position(|p| *p == self.id).map_or(0, |i| i as u64 + 1)
    }
}
/// The tabs there are now.
pub(super) fn tabs(data: &Data) -> Vec<Tab> {
    made(data, crate::model::tabs(data))
}
/// Every input, also those without a tab.
pub(super) fn all_tabs(data: &Data) -> Vec<Tab> {
    made(data, crate::model::every_port(data))
}
fn made(data: &Data, tiles: Vec<Tile>) -> Vec<Tab> {
    let here = crate::model::port_here(data);
    let dots = get(data, "settings")["hdmiTabDot"] != false;
    tiles.into_iter().filter_map(|t| {
        let Launch(id) = t.action else { return None };
        let mut tab = Tab { id, logo: t.logo, glyph: t.glyph, art: t.icon, name: t.title, state: t.about, dot: t.dot.filter(|_| dots), here: false, grown: 0. };
        tab.here = tab.port() == here;
        Some(tab)
    }).collect()
}
/// `n` parts with the same gap that fill `room` to the pixel, the same from both ends: what is left over goes to the middle ones.
pub(super) fn share(room: f32, n: usize, gap: f32) -> Vec<(f32, f32)> {
    let free = (room - gap * n.saturating_sub(1) as f32) as i32;
    let each = free / n.max(1) as i32;
    let mut widths = vec![each; n];
    let mut left = free - each * n as i32;
    // Pairs at the same distance from the middle; a single pixel only where there is a middle one.
    let mut i = 0;
    while left > 0 && i <= n / 2 {
        let (a, b) = if n % 2 == 1 { (n / 2 - i.min(n / 2), n / 2 + i) } else { (n / 2 - 1 - i.min(n / 2 - 1), n / 2 + i) };
        if b >= n {
            break;
        }
        let need = if a == b { 1 } else { 2 };
        if left >= need {
            widths[a] += 1;
            if a != b {
                widths[b] += 1
            }
            left -= need
        }
        i += 1
    }
    let mut x = 0.;
    let mut out = vec![];
    for (i, w) in widths.iter().enumerate() {
        // The last one takes what no pair could share: half a pixel is not seen, a crooked edge is.
        let w = if i + 1 == n { room - x } else { *w as f32 };
        out.push((x, w));
        x += w + gap
    }
    out
}
/// How high the tabs are, by their size and the heights of a tile and a large tile.
pub(super) fn thickness(cfg: &Value, tile: f32, large: f32) -> f32 {
    if cfg["hdmiTabDynamic"] == true {
        // Those begin slim, and grow where there is room.
        return 44.;
    }
    match strv(&cfg["hdmiTabSize"]) {
        "medium" => 56.,
        "large" => 72f32.min(tile),
        "full" => large,
        _ => 44.,
    }
}
/// The sizes of Quick Settings, five steps. The fourth is as large as it always was.
pub(super) const SIZES: [f32; 5] = [0.85, 0.9, 0.95, 1., 1.1];
pub(super) fn size_step(cfg: &Value) -> usize {
    strv(&cfg["quickSize"]).parse::<usize>().ok().filter(|n| (1..=5).contains(n)).unwrap_or(4)
}
pub(super) fn scale(cfg: &Value) -> f32 {
    SIZES[size_step(cfg) - 1]
}
/// As much smaller it may get before it scrolls.
const GIVE: f32 = 0.95;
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
    /// How much larger or smaller than usual it is.
    pub scale: f32,
    /// Its most height at that size, in its own pixels.
    pub most: f32,
    /// At the left side of the screen.
    pub left: bool,
    /// The line about the picture at the bottom.
    pub info: bool,
    /// The tabs grow and shrink; and they have their logos in colour.
    pub dynamic: bool,
    pub coloured: bool,
    /// How a tab looks at the thickness they have now.
    pub look: crate::marks::TabStyle,
    /// Which of the three styles the slider of the size has.
    pub style: &'static str,
    /// The row of the tabs, as it is when none is grown: where it starts, how wide and high it is.
    pub tabs: Rect,
    /// The slider of the size was pressed: the arrows and the pointer belong to it until the next press.
    pub sizing: bool,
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
        "quickSize" | "sizeBar" => false,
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
        "quickSize" | "sizeBar" => size_step(cfg).to_string(),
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
        (_, "quickSize" | "sizeBar") => "OK, then ◀ ▶ changes the size".into(),
        ("grid", "voiceBig" | "webosBig") => "OK switches it · hold OK to edit".into(),
        ("grid", _) => "OK opens it · hold OK to edit".into(),
        (_, "volume") => get(data, "volume")["volume"].as_u64().map_or(title.clone(), |v| format!("{title} · {v}")),
        (_, "hdmiLayout") => format!("{title} · {}", crate::settings::label(data, "hdmiMenuLayout")),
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
        tab: None,
    }
}
impl Drawer {
    /// The clock and the round buttons beside it stay where they are while the rest scrolls below them.
    pub fn stands(&self, b: &Button) -> bool {
        b.group.is_empty() && matches!(b.id.as_str(), "wallTop" | "screenOff" | "profile")
    }
    /// Where the part that scrolls begins, and how far a button of it has gone up.
    pub fn top(&self) -> f32 {
        if self.height > self.most && !self.deck { self.tabs[1] - 8. } else { 1. }
    }
    pub fn shift(&self, b: &Button) -> f32 {
        if self.stands(b) { 0. } else { self.offset }
    }
    /// Something stands below what is seen. A sign says so, and has its own room.
    pub fn more(&self) -> bool {
        let end = self.goal + self.most - self.pinned();
        self.height > self.most && !self.deck && self.buttons.iter().any(|b| !self.stands(b) && b.q[1] + b.q[3] > end - 4.)
    }
    /// Where it lies on the screen. The buttons' places start from its corner.
    pub fn place(&self) -> Rect {
        let w = if self.card { 480. } else { 440. };
        if self.deck {
            [96., 1026. - self.height, 1728., self.height]
        } else {
            [if self.left { 28. } else { 1892. - w }, 28., w, self.height.min(self.most)]
        }
    }
    /// The point that stays where it is when the size changes: the corner of the screen it hangs in, or the middle of its lower edge.
    pub fn corner(&self) -> [f32; 2] {
        if self.deck { [960., 1026.] } else if self.left { [28., 28.] } else { [1892., 28.] }
    }
    /// A place of its own on the screen.
    pub fn on_screen(&self, q: Rect) -> Rect {
        let [x, y] = self.corner();
        crate::gl::fitted([self.scale, x, y], q)
    }
    /// What stays in place at the bottom while the rest scrolls.
    pub fn pinned(&self) -> f32 {
        if self.height <= self.most || self.deck { return 0. }
        let line = if self.card { 52. } else { 44. };
        line + if self.info { 42. } else { 0. }
    }
    /// Where the line about the picture stands.
    pub fn info_place(&self) -> Option<Rect> {
        let [x, y, _, h] = self.place();
        self.info.then_some(if self.deck { [x + 1116., y + h - 46., 584., 28.] } else if self.card { [x + 20., y + h - 82., 440., 28.] } else { [x + 23., y + h - 80., 394., 26.] })
    }
    /// The bar inside the brightness button, on the screen: where it starts and how long it is.
    pub fn brightness(&self) -> (f32, f32) {
        self.track("brightness")
    }
    /// The bar in one of its buttons, on the screen.
    pub fn track(&self, id: &str) -> (f32, f32) {
        let b = self.buttons.iter().find(|b| b.id == id).map_or([23., 0., 394., 0.], |b| b.q);
        let q = self.on_screen([self.place()[0] + b[0] + 74., 0., b[2] - 146., 1.]);
        (q[0], q[2])
    }
    /// What ◀ ▶ and OK do while the wallpaper is being changed.
    pub fn adjust_hint(&self) -> &'static str {
        if self.sizing {
            "◀ ▶ changes the size · OK or BACK when done"
        } else if self.swapped && self.buttons[self.at].id == "wallTop" {
            "◀ ▶ changes it · OK keeps it"
        } else {
            "◀ ▶ changes it · OK opens the gallery"
        }
    }
    /// The same buttons on the deck: tiles in four columns, brightness and the round buttons right of them.
    fn lay_deck(&mut self, cfg: &Value) {
        let (mut col, mut row, mut round) = (0, 0, 0);
        // The inputs over all four columns; the tiles start below them.
        let high = thickness(cfg, 88., 88.);
        let down = if self.place_tabs([340., 28., 740., high]) { high + 12. } else { 0. };
        let slider = self.buttons.iter().any(|b| b.id == "sizeBar");
        let below = if slider { 72. } else { 0. };
        for b in &mut self.buttons {
            match (b.group, b.id.as_str()) {
                ("grid", _) => {
                    let wide = b.q[2] > 200.;
                    if wide && col == 3 {
                        (col, row) = (0, row + 1)
                    }
                    b.q = [340. + 188. * col as f32, 28. + down + 100. * row as f32, if wide { 364. } else { 176. }, 88.];
                    col += 1 + usize::from(wide);
                    if col > 3 {
                        (col, row) = (0, row + 1)
                    }
                }
                ("round", _) => {
                    b.q = [1116. + 75.14 * (round % 8) as f32, 108. + below + 74. * (round / 8) as f32, 58., 58.];
                    round += 1
                }
                (_, "brightness") => b.q = [1116., 28., 584., 64.],
                (_, "sizeBar") => b.q = [1116., 100., 584., 64.],
                _ => {}
            }
        }
        let tiles = down + (row + usize::from(col > 0)) as f32 * 100. - 12.;
        let circles = 64. + below + usize::div_ceil(round, 8) as f32 * 74.;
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
        // Usual sizes, and closer ones where it would be higher than the screen.
        for (tile, gap, bar, after, pitch) in [(72., 12., 60., 16., 76.), (64., 10., 56., 14., 70.)] {
            self.lay_card_as(cfg, top, [tile, gap, bar, after, pitch]);
            if self.height <= self.most {
                break;
            }
        }
    }
    fn lay_card_as(&mut self, cfg: &Value, top: f32, [tile, gap, bar, after, pitch]: [f32; 5]) {
        let mut y = top;
        let high = thickness(cfg, tile, tile);
        if self.place_tabs([20., y, 440., high]) {
            y += high + gap
        }
        // A half tile that would stand alone in its row takes the whole of it.
        let grid: Vec<usize> = (0..self.buttons.len()).filter(|i| self.buttons[*i].group == "grid").collect();
        let mut i = 0;
        while i < grid.len() {
            let pair = !self.buttons[grid[i]].wide && grid.get(i + 1).is_some_and(|j| !self.buttons[*j].wide);
            if pair {
                self.buttons[grid[i]].q = [20., y, 214., tile];
                self.buttons[grid[i + 1]].q = [246., y, 214., tile];
                i += 2
            } else {
                self.buttons[grid[i]].q = [20., y, 440., tile];
                i += 1
            }
            y += tile + gap
        }
        let profile = self.buttons.iter().any(|b| b.id == "profile");
        let start = y;
        if self.buttons.iter().any(|b| b.id == "sizeBar") {
            y += bar + gap
        }
        let mut round = 0;
        for b in &mut self.buttons {
            match (b.group, b.id.as_str()) {
                ("round", _) => {
                    b.q = [20. + 76. * (round % 6) as f32, y + bar + after + pitch * (round / 6) as f32, 60., 60.];
                    round += 1
                }
                (_, "brightness") => b.q = [20., start, 440., bar],
                (_, "sizeBar") => b.q = [20., y, 440., bar],
                (_, "profile") => b.q = [400., 24., 60., 60.],
                (_, "screenOff") => b.q = [if profile { 328. } else { 400. }, 24., 60., 60.],
                (_, "wallTop") => b.q = [if profile { 256. } else { 328. }, 24., 60., 60.],
                _ => {}
            }
        }
        self.height = y + bar + after + pitch * usize::div_ceil(round, 6) as f32 + if self.info { 82. } else { 40. }
    }
    /// The tabs into their row, all as wide as each other. False: there are none.
    fn place_tabs(&mut self, row: Rect) -> bool {
        self.tabs = row;
        let n = self.buttons.iter().filter(|b| b.tab.is_some()).count();
        for (b, (x, w)) in self.buttons.iter_mut().filter(|b| b.tab.is_some()).zip(share(row[2], n, 12.)) {
            b.q = [row[0] + x, row[1], w, row[3]]
        }
        n > 0
    }
    /// The active tab grows and the others shrink. True while one of them moves.
    pub fn grow_tabs(&mut self, dt: f32) -> bool {
        if !self.dynamic {
            return false;
        }
        let lit = self.buttons.get(self.at).filter(|b| b.tab.is_some()).map(|b| b.id.clone());
        let of = |f: &dyn Fn(&Button) -> bool| self.buttons.iter().position(|b| b.tab.is_some() && f(b));
        let active = lit.and_then(|id| of(&|b| b.id == id)).or_else(|| of(&|b| b.tab.as_ref().unwrap().here)).or_else(|| of(&|_| true));
        let mut moving = false;
        for (i, b) in self.buttons.iter_mut().enumerate() {
            let Some(t) = &mut b.tab else { continue };
            let mut z = t.grown * 100.;
            moving |= ease(&mut z, if Some(i) == active { 100. } else { 0. }, dt);
            if t.grown * 100. != z {
                t.grown = z / 100.;
                self.dirty = true
            }
        }
        moving
    }
    /// The places of the tabs as they are drawn: where they are dynamic, the active one has the room the others leave.
    pub fn tab_places(&self) -> Vec<Rect> {
        let all: Vec<&Button> = self.buttons.iter().filter(|b| b.tab.is_some()).collect();
        let n = all.len();
        if !self.dynamic || n < 2 {
            return all.iter().map(|b| b.q).collect();
        }
        let [x, y, w, h] = self.tabs;
        crate::shell::render::spread([x, y, w, h], &all.iter().map(|b| b.tab.as_ref().unwrap().grown).collect::<Vec<_>>())
    }
    pub fn rebuild(&mut self, data: &Data) {
        let cfg = get(data, "settings");
        self.square = crate::model::square(cfg, "quick");
        self.deck = crate::model::tempest(cfg, "quick");
        self.card = crate::model::crimson(cfg, "quick");
        self.left = cfg["quickSide"] == "left";
        self.info = cfg["quickInfo"] != false;
        self.dynamic = cfg["hdmiTabDynamic"] == true;
        self.coloured = cfg["hdmiTabColour"] != false;
        self.look = crate::marks::TabStyle::of(cfg);
        self.style = match strv(&cfg["quickSliderStyle"]) { "steps" => "steps", "beads" => "beads", _ => "" };
        self.scale = scale(cfg);
        // Larger than usual there is less room for it, and it draws closer together instead of leaving the screen.
        self.most = 1024f32.min((1024. / self.scale).floor());
        if self.deck {
            // As wide as the screen allows.
            self.scale = self.scale.min(1.05);
            self.lay(data, 0, 0.);
            self.lay_deck(cfg);
            self.dirty = true;
            return;
        }
        self.lay(data, 0, 0.);
        if self.card {
            self.lay_card(data);
            self.squeeze();
            return self.reveal();
        }
        let mut dense = 0;
        while self.height > self.most && dense < 5 {
            dense += 1;
            self.lay(data, dense, 0.)
        }
        let tabs = self.buttons.iter().any(|b| b.tab.is_some());
        if tabs && self.height > self.most {
            // The thickness was chosen: all of the panel gets a little smaller for it (`squeeze`). Where that is not enough, the tabs
            // give up their height before anything is cut.
            // Only where that helps: a panel that scrolls anyway keeps the tabs as they were chosen.
            let least = self.height - (self.tabs[3] - 44.).max(0.);
            if self.height * GIVE > self.most && least * GIVE <= self.most {
                let over = self.height - self.most / GIVE;
                self.lay(data, dense, (self.tabs[3] - over).max(44.))
            }
        } else if tabs && self.dynamic {
            // The room that is left over makes them higher, up to a tile.
            let tile = [86., 80., 72., 72., 72., 64.][dense];
            let h = (44. + ((self.most - self.height) * 0.5).max(0.)).min(tile).floor();
            if h > self.tabs[3] {
                self.lay(data, dense, h)
            }
        }
        self.squeeze();
        self.reveal()
    }
    /// A few pixels too many are no reason to scroll: all of it is drawn a little smaller. Not by more, or the largest size would be no
    /// larger than the usual one.
    fn squeeze(&mut self) {
        if self.height > self.most && self.height * GIVE <= self.most {
            self.scale *= self.most / self.height;
            self.most = self.height
        }
    }
    /// Aurora's own sizes, or smaller ones when the buttons need more room than the screen has: in the last ones the buttons a new
    /// installation starts with fit whole, with the line that names the one under focus.
    fn lay(&mut self, data: &Data, dense: usize, high: f32) {
        let [first, tile, large, bar, pitch, gap] = [[99., 86., 96., 70., 70., 12.], [95., 80., 88., 64., 66., 12.], [93., 72., 80., 60., 70., 10.], [93., 72., 80., 60., 64., 10.], [90., 72., 80., 58., 66., 10.],
            [90., 64., 72., 56., 64., 10.]][dense];
        // The closest ones have six round buttons in a line instead of four.
        let six = dense > 3;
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
            "quickSize",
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
        let found = tabs(data);
        let thick = if high > 0. { high } else { thickness(cfg, tile, large.min(80.)) };
        let row = [23., first, 394., thick];
        let mut y = first + if found.is_empty() { 0. } else { thick + gap };
        let mut half = false;
        for id in grid {
            let wide = match strv(&cfg["ccGridWidths"][id]) {
                "full" => true,
                "half" => false,
                _ => matches!(id, "pictureCycle" | "pixelCleaningBig" | "quickSize"),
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
                "quickSize" => "size",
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
        y += bar;
        if cfg["quickSlider"] != false {
            y += gap;
            v.push(button(data, "sizeBar", "size", "", [23., y, 394., bar]));
            y += bar
        }
        y += if six { 14. } else { 16. };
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
                if six { [23. + (i % 6) as f32 * 67.2, y + (i / 6) as f32 * pitch, 58., 58.] } else { [45. + (i % 4) as f32 * 292. / 3., y + (i / 4) as f32 * pitch, 58., 58.] },
            ));
        }
        let lines = round.len().div_ceil(if six { 6 } else { 4 }) as f32;
        self.height = y + lines * pitch + if self.info { 152. - pitch } else { 43. };
        // The tabs come last: the first tile is where it always was in the list.
        let press = if cfg["hdmiTabPress"] == "switch" { ("OK switches to it", "hold OK for its menu") } else { ("OK opens its menu", "hold OK for more") };
        let was: Vec<(String, f32)> = self.buttons.iter().filter_map(|b| b.tab.as_ref()).map(|t| (t.id.clone(), t.grown)).collect();
        for mut t in found {
            t.grown = was.iter().find(|w| w.0 == t.id).map_or(0., |w| w.1);
            let mut b = button(data, "", "", "port", [0.; 4]);
            b.id = format!("port:{}", t.id);
            b.title = t.name.clone();
            b.hint = format!("{} · {} · {}", t.name, press.0, press.1);
            b.line = format!("{} · {}", t.name, press.0);
            b.tab = Some(t);
            v.push(b)
        }
        self.at = v
            .iter()
            .position(|b| Some(&b.id) == prev.as_ref())
            // An input that was unplugged while it had the focus: the tile below it.
            .or_else(|| prev.as_ref().filter(|p| p.starts_with("port:")).and_then(|_| v.iter().position(|b| b.group == "grid")))
            .unwrap_or(if start < v.len() && v[start].group == "round" { start } else { 0 });
        self.buttons = v;
        self.place_tabs(row);
    }
    pub fn reveal(&mut self) {
        self.dirty = true;
        if self.deck {
            return;
        }
        if self.height <= self.most || self.stands(&self.buttons[self.at]) {
            self.goal = 0.;
            return;
        }
        // The clock and the lines at the bottom stand; between them whole rows go by.
        let [_, y, _, h] = self.buttons[self.at].q;
        let first = self.tabs[1];
        let end = self.most - self.pinned() - 24.;
        if y - self.goal >= first - 1. && y + h - self.goal <= end + 1. && self.rows().any(|t| (t - first - self.goal).abs() < 1.) {
            return;
        }
        let need = if y - self.goal < first { y - first } else { y + h - end };
        // Up to the edge of a row.
        self.goal = self.rows().map(|t| t - first).filter(|t| *t >= need - 1.).fold(f32::MAX, f32::min).min((y - first).max(0.)).max(0.)
    }
    /// The upper edges of what scrolls.
    fn rows(&self) -> impl Iterator<Item = f32> + '_ {
        self.buttons.iter().filter(|b| !self.stands(b)).map(|b| b.q[1])
    }
    /// How strong a button is drawn that starts at `top` of the panel's picture, `h` tall, above `end`: a row that has no room fades away,
    /// and the sign for more stands in its place.
    pub fn cut(&self, top: f32, h: f32, end: f32) -> f32 {
        if self.height <= self.most {
            return 1.;
        }
        let end = end - if self.more() { 20. } else { 0. };
        let t = (((end - top) / h - 0.8) / 0.2).clamp(0., 1.);
        t * t * (3. - 2. * t)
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
            // Beside means in the same row, however near something above is.
            let far = if horizontal && (t + b <= y || t >= y + h) { 2000. } else { 0. };
            let dx = (l + a / 2. - x - w / 2.).abs();
            let dy = (t + b / 2. - y - h / 2.).abs();
            let score = if horizontal {
                far + dx + 3. * (t - y - h).max(y - t - b).max(0.) + dy * 0.3 + t * 0.05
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
        if let Some(t) = b.tab.clone() {
            let q = d.tab_places()[d.buttons[..d.at].iter().filter(|b| b.tab.is_some()).count()];
            return self.tab_menu(t, q);
        }
        if b.group.is_empty() {
            items.push(add);
            let [x, y, w, h] = b.q;
            let place = d.on_screen([d.place()[0] + x, d.place()[1] + y - d.shift(&d.buttons[d.at]), w, h]);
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
            d.on_screen([d.place()[0] + x, d.place()[1] + y - d.shift(&d.buttons[d.at]), w, h]),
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
    /// One of the five sizes. The panel follows at once; the usual one is stored as none.
    pub(super) fn set_size(&mut self, step: usize) {
        if step != size_step(get(&self.data, "settings")) {
            self.act(Save("quickSize", json!(if step == 4 { String::new() } else { step.to_string() })))
        }
    }
    fn drawer_picture(&mut self, id: &str, dir: i32) {
        let change = if id == "brightness" {
            // Of another input, or of the mode before: a step would start from the wrong value.
            let pic = get(&self.data, "picture");
            let old = pic["old"] == true || pic["front"].is_string() && self.panel.as_ref().is_some_and(|p| !p.front.is_empty() && pic["front"] != p.front.as_str());
            let Some(light) = pic["backlight"].as_i64().filter(|_| !old) else {
                return;
            };
            json!({"backlight":(light+dir as i64*hdmi::bright_step(get(&self.data, "settings"))).clamp(0,100)})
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
    pub(super) fn submit_picture(&mut self, mut change: Value) {
        let over = self.panel.as_ref().map(|p| p.front.clone()).filter(|f| !f.is_empty());
        let Some(pic) = self.data.get_mut("picture").and_then(Value::as_object_mut) else {
            return;
        };
        let known = |k: &str| pic.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_owned);
        let (front, raw) = (known("front"), known("raw"));
        for (k, v) in change.as_object().unwrap() {
            pic.insert(k.clone(), v.clone());
        }
        if change["pictureMode"].is_string() {
            // Its brightness is known when the TV answers, or comes with the preset.
            pic.remove("raw");
            pic.insert("old".into(), json!(change["backlight"].is_null()));
        }
        // What the viewer saw when choosing: the service leaves a change for another picture alone.
        if raw.is_some() && (over.is_none() || over == front) {
            change["raw"] = json!(raw)
        }
        if let Some(front) = over.or(front) {
            change["front"] = json!(front)
        }
        if self.wait.contains("picture") {
            let queued = self.queued_picture.get_or_insert_with(|| json!({}));
            if change["pictureMode"].is_string() {
                *queued = change;
            } else {
                for k in ["backlight", "front", "raw"] {
                    // A mode that waits was chosen on the picture before it.
                    if k == "backlight" || queued["pictureMode"].is_null() && !change[k].is_null() {
                        queued[k] = change[k].clone()
                    }
                }
            }
        } else {
            self.request("picture", "/picture", Some(change))
        }
        // The lists of TV settings show the same.
        self.picture_known();
        self.refresh_drawer()
    }
    pub(super) fn drawer_key(&mut self, k: Key) {
        self.drawer.dirty = true;
        if self.drawer.moving {
            return self.drawer_move(k);
        }
        let d = &mut self.drawer;
        if matches!(k, Key::Back) {
            if d.adjusting || d.sizing {
                (d.adjusting, d.sizing) = (false, false);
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
            if d.sizing && matches!(id.as_str(), "sizeBar" | "quickSize") {
                let now = size_step(get(&self.data, "settings"));
                return self.set_size((now as i32 + dir).clamp(1, 5) as usize);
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
            // The slider keeps the arrows until it is left.
            if d.sizing {
                return;
            }
            let to = d.neighbor(k);
            if to != d.at {
                d.adjusting = false
            }
            d.at = to;
            d.reveal();
            return;
        }
        match id.as_str() {
            "sizeBar" | "quickSize" => d.sizing = !d.sizing,
            "hdmiLayout" => {
                let now = strv(&get(&self.data, "settings")["hdmiMenuLayout"]);
                let next = match now { "original" => "hybrid", "hybrid" => "", _ => "original" };
                self.act(Save("hdmiMenuLayout", json!(next)))
            }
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
            "settings" => match strv(&get(&self.data, "settings")["tvButton"]) {
                "page" => self.show(Television),
                _ if get(&self.data, "settings")["nativeTvSettings"] == false => self.show(Television),
                _ => {
                    // About the input that is on, when one is.
                    let port = crate::model::port_here(&self.data);
                    self.show_hdmi((port > 0).then_some(port))
                }
            },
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
            _ if id.starts_with("port:") => {
                let Some((app, menu)) = hdmi::tab_opens(&d.buttons[d.at], get(&self.data, "settings")) else { return };
                let port = PORTS.iter().position(|p| *p == app).map_or(0, |i| i as u64 + 1);
                if menu {
                    self.show_hdmi(Some(port))
                } else if crate::model::port_here(&self.data) == port {
                    // It is on the screen already.
                    self.dismiss(Quick)
                } else {
                    if self.panel.is_none() {
                        self.dismiss(Quick)
                    }
                    self.send(&app, json!({}))
                }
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
