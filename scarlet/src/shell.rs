#[path = "render.rs"]
mod render;
use crate::{
    gl::{Gpu, Rect, INK, SOFT, SUB, WHITE},
    model::*,
    service::{Reply, Service},
};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};
use Action::*;
use Page::*;
use Panel::*;
#[derive(Clone, Copy)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Ok,
    Back,
    Quick,
    Green,
    Inputs,
    Settings,
    Full,
}
#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Body(usize, usize),
    Category(usize),
    Option(usize, usize),
    Library,
}
struct Menu {
    kind: Panel,
    groups: Vec<Row>,
    group: usize,
    side: bool,
}
impl Menu {
    fn new(data: &Data, kind: Panel) -> Self {
        Self {
            kind,
            groups: panels(data, kind),
            group: 0,
            side: matches!(kind, Launcher | Television),
        }
    }
    fn current(&self) -> &Row {
        &self.groups[self.group]
    }
    fn refresh(&mut self, d: &Data) {
        let mut fresh = panels(d, self.kind);
        for (n, old) in fresh.iter_mut().zip(&self.groups) {
            n.restore(old)
        }
        self.groups = fresh;
        self.group = self.group.min(self.groups.len() - 1);
    }
}
fn step(i: usize, inc: i32, len: usize) -> usize {
    i.saturating_add_signed(inc as isize)
        .min(len.saturating_sub(1))
}
fn cycle<T: PartialEq + Clone>(values: &[T], current: &T, dir: i32) -> Option<T> {
    if values.is_empty() {
        return None;
    }
    let at = values.iter().position(|v| v == current).unwrap_or(0) as i32;
    Some(values[(at + dir).rem_euclid(values.len() as i32) as usize].clone())
}
// Frame-time exponential smoothing retains the current position on direction changes.
fn ease(pos: &mut f32, target: f32, dt: f32) -> bool {
    let delta = target - *pos;
    if delta.abs() < 0.35 {
        *pos = target;
        return false;
    }
    *pos += delta * (1. - (-dt * 22.).exp());
    true
}
pub struct Shell {
    serial: u64,
    svc: Service,
    data: Data,
    wait: HashSet<String>,
    pictures: HashSet<String>,
    failed: HashMap<String, Instant>,
    wall: String,
    loaded: String,
    rows: Vec<Row>,
    page: Page,
    at: usize,
    vertical: f32,
    episode_scroll: f32,
    menus: Vec<Menu>,
    slide: f32,
    closing: bool,
    library: bool,
    hits: Vec<(Rect, Focus)>,
    notice: Option<(String, Instant)>,
    clock: String,
    last_clock: Instant,
    reconnect: Option<Instant>,
    start: Instant,
    pub quit: bool,
}
impl Shell {
    pub fn new() -> Self {
        let mut s = Self::with_data(Service::start(), Data::new());
        s.resume();
        s
    }
    fn with_data(svc: Service, data: Data) -> Self {
        let now = Instant::now();
        Self {
            serial: 0,
            svc,
            rows: rows(&data, Home),
            data,
            wait: HashSet::new(),
            pictures: HashSet::new(),
            failed: HashMap::new(),
            wall: String::new(),
            loaded: String::new(),
            page: Home,
            at: 1,
            vertical: 0.,
            episode_scroll: 0.,
            menus: vec![],
            slide: 0.,
            closing: false,
            library: false,
            hits: Vec::with_capacity(60),
            notice: None,
            clock: String::new(),
            last_clock: now,
            reconnect: None,
            start: now,
            quit: false,
        }
    }
    pub fn resume(&mut self) {
        for (k, u) in [
            ("settings", "/settings"),
            ("home", "/home"),
            ("wallpaper", "/wallpaper"),
            ("apps", "/apps?home=1"),
            ("inputs", "/inputs"),
        ] {
            self.request(k, u, None)
        }
        if !self.menus.is_empty() {
            self.controls()
        }
    }
    fn say(&mut self, t: &str) {
        self.notice = Some((t.into(), Instant::now() + Duration::from_secs(3)))
    }
    fn request(&mut self, k: &str, u: &str, b: Option<Value>) {
        if b.is_none() && self.wait.contains(k) {
            return;
        }
        if k == "launch" && self.wait.contains(k) {
            return;
        }
        if self.svc.request(k, u, b) {
            self.wait.insert(k.into());
        } else {
            self.say("Please try again")
        }
    }
    fn controls(&mut self) {
        for k in ["picture", "volume", "sleep"] {
            self.request(k, &format!("/{k}"), None)
        }
    }
    fn send(&mut self, id: &str, v: Value) {
        self.request("launch", "/launch", Some(json!({"id":id,"params":v})))
    }
    fn aurora(&mut self, params: Value) {
        let launcher = strv(&get(&self.data, "home")["launcherId"]);
        let id = if launcher.is_empty() {
            "com.aurora.launcher".into()
        } else {
            launcher.to_owned()
        };
        self.send(&id, params)
    }
    fn load(&mut self) {
        let k = self.page.kind();
        if self.page.catalog() {
            if !self.wait.contains(k) {
                self.request(
                    k,
                    &format!("/catalog/{k}"),
                    Some(json!({"kind":"home","api":true})),
                )
            }
        } else if self.page == Walls {
            self.request(k, "/wallpapers", None)
        } else {
            self.resume()
        }
    }
    fn go(&mut self, p: Page) {
        if p.catalog() {
            let mode = strv(&get(&self.data, "settings")[format!("{}Tab", p.kind())]);
            match mode {
                "app" => {
                    return self.send(
                        if p == Anime {
                            "io.github.kurrokin.reanime"
                        } else {
                            "io.github.kurrokin.rewatched"
                        },
                        json!({}),
                    )
                }
                "browser" | "livetv" => return self.aurora(json!({"catalog":p.kind()})),
                _ => {}
            }
        }
        self.menus.clear();
        self.slide = 0.;
        self.closing = false;
        self.page = p;
        self.library = false;
        self.vertical = 0.;
        let tab = self.rows[0].at;
        self.rows = rows(&self.data, p);
        self.rows[0].at = self.rows[0]
            .items
            .iter()
            .position(|v| matches!(v.action,Go(x) if x==p))
            .unwrap_or(tab.min(self.rows[0].items.len() - 1));
        self.at = if p == Home {
            self.rows.len() - 1
        } else {
            1.min(self.rows.len() - 1)
        };
        if (p.catalog() || p == Walls) && !self.data.contains_key(p.kind()) {
            self.load()
        }
    }
    fn rebuild(&mut self) {
        let mut fresh = rows(&self.data, self.page);
        let dock = self.page == Home && self.at == self.rows.len() - 1;
        for r in &mut fresh {
            if !r.title.is_empty() {
                if let Some(old) = self.rows.iter().find(|v| v.title == r.title) {
                    r.restore(old)
                }
            }
        }
        if self.page != Home && self.rows.len() == 1 && fresh.len() > 1 {
            self.at = 1
        }
        self.at = if dock {
            fresh.len() - 1
        } else {
            self.at.min(fresh.len() - 1)
        };
        self.rows = fresh;
    }
    fn show(&mut self, p: Panel) {
        if p == Television && get(&self.data, "settings")["tvSettingsLayout"] == false {
            return self.send("com.palm.app.settings", json!({}));
        }
        if self.closing {
            self.menus.clear();
            self.closing = false
        }
        if self.menus.last().is_some_and(|m| m.kind == p) {
            self.back();
            return;
        }
        if let Some(i) = self.menus.iter().position(|m| m.kind == p) {
            self.menus.truncate(i + 1);
            return;
        }
        self.menus.push(Menu::new(&self.data, p));
        if p == Recent {
            self.request("recent", "/recent", None)
        }
        if p == Inputs {
            self.request("inputs", "/inputs", None)
        }
        if matches!(p, Quick | Television) {
            self.controls()
        }
    }
    fn back(&mut self) {
        if self.menus.len() > 1 {
            self.menus.pop();
        } else if !self.menus.is_empty() {
            self.closing = true
        } else if self.page != Home {
            self.go(Home)
        } else if self.at != self.rows.len() - 1 {
            self.at = self.rows.len() - 1
        } else {
            self.quit = true
        }
    }
    fn change(&mut self, k: &'static str, dir: i32) {
        let d = &self.data;
        let pic = get(d, "picture");
        let value = match k {
            "season" => {
                let detail = &get(d, "detail")["result"];
                let options: Vec<_> = list(&detail["seasons"])
                    .iter()
                    .map(|s| s["n"].clone())
                    .collect();
                let next = cycle(&options, &detail["title"]["season"], dir);
                if next.is_some() {
                    self.detail(next)
                }
                return;
            }
            "pictureMode" => cycle(list(&pic["modes"]), &pic[k], dir),
            "backlight" | "volume" => {
                let src = if k == "volume" { get(d, k) } else { pic };
                src[k].as_i64().map(|v| {
                    json!((v + (if k == "volume" { 1 } else { 5 }) * dir as i64).clamp(0, 100))
                })
            }
            "sleep" => {
                let n = get(d, k)["minutesLeft"].as_i64().unwrap_or(0);
                let options = [0, 15, 30, 45, 60, 90, 120, 180];
                Some(json!(if dir > 0 {
                    options.into_iter().find(|v| *v > n).unwrap_or(0)
                } else {
                    options.into_iter().rev().find(|v| *v < n).unwrap_or(180)
                }))
            }
            "screenGlass" => {
                let v = strv(&get(d, "settings")[k]);
                let next = cycle(
                    &["0", "10", "30", "50", "100"],
                    &if v.is_empty() { "30" } else { v },
                    dir,
                );
                return self.act(Save(k, json!(next)));
            }
            _ => None,
        };
        let Some(v) = value else {
            self.controls();
            self.say("Waiting for the TV");
            return;
        };
        let name = match k {
            "backlight" | "pictureMode" => "picture",
            _ => k,
        };
        if !self.wait.contains(name) {
            self.request(
                name,
                &format!("/{name}"),
                Some(json!({(if k=="sleep"{"minutes"}else{k}):v})),
            )
        }
    }
    fn detail(&mut self, season: Option<Value>) {
        let item = get(&self.data, "selection");
        let k = strv(&item["catalog"]);
        let id = strv(&item["initialId"]);
        let mut q = json!({"kind":"detail","id":id,"lang":"sub","api":true});
        if let Some(season) = season {
            q["season"] = season
        }
        self.serial += 1;
        self.request(
            &format!("detail-{}", self.serial),
            &format!("/catalog/{k}"),
            Some(q),
        )
    }
    fn act(&mut self, a: Action) {
        match a {
            Detail(item) => {
                self.data.insert("selection".into(), item);
                self.episode_scroll = 0.;
                self.data.remove("detail");
                self.show(Episodes);
                self.detail(None);
            }
            Go(p) => self.go(p),
            Show(p) => self.show(p),
            Launch(id) => self.send(&id, json!({})),
            Open(params) => self.aurora(params),
            Command(n) => self.request("cmd", &format!("/cmd/{n}"), None),
            Adjust(k) => self.change(k, 1),
            Save(k, v) => {
                if !self.wait.contains("settings") {
                    self.request("settings", "/settings", Some(json!({(k):v})))
                }
            }
            Wall(id) => self.request("wallpaper", "/wallpaper", Some(json!({"id":id}))),
            Pin(id) => {
                if self.wait.contains("dock") {
                    return;
                }
                let mut ids = list(&get(&self.data, "apps")["dock"]).to_vec();
                if ids.iter().any(|a| a == &id) {
                    ids.retain(|a| a != &id)
                } else {
                    ids.push(json!(id))
                }
                self.request("dock", "/dock", Some(json!({"dock":ids})))
            }
            Retry => self.load(),
        }
    }
    pub fn press(&mut self, k: Key) {
        if self.closing {
            if matches!(k, Key::Back) {
                return;
            }
            self.menus.clear();
            self.closing = false
        }
        match k {
            Key::Quick if self.menus.first().is_some_and(|m| m.kind == Quick) => {
                self.closing = true;
                return;
            }
            Key::Quick => return self.show(Quick),
            Key::Full => return self.aurora(json!({"home":true})),
            Key::Inputs => return self.show(Inputs),
            Key::Settings => return self.show(Launcher),
            _ => {}
        }
        let dir = if matches!(k, Key::Up | Key::Left) {
            -1
        } else {
            1
        };
        if let Some(m) = self.menus.last_mut() {
            let split = matches!(m.kind, Launcher | Television);
            if m.side {
                match k {
                    Key::Up | Key::Down => m.group = step(m.group, dir, m.groups.len()),
                    Key::Right | Key::Ok => m.side = false,
                    Key::Back | Key::Left => self.back(),
                    _ => {}
                }
                return;
            }
            let r = &mut m.groups[m.group];
            let Some(a) = r.selected().map(|v| v.action.clone()) else {
                return;
            };
            match k {
                Key::Up | Key::Down => r.at = step(r.at, dir, r.items.len()),
                Key::Back if split => m.side = true,
                Key::Back => self.back(),
                Key::Left | Key::Right if matches!(a, Adjust(_)) => {
                    if let Adjust(name) = a {
                        self.change(name, dir)
                    }
                }
                Key::Left if split => m.side = true,
                Key::Ok => self.act(a),
                _ => {}
            }
            return;
        }
        if matches!(k, Key::Back) {
            return self.back();
        }
        if self.library {
            match k {
                Key::Right => self.library = false,
                Key::Down if self.rows.len() > 1 => {
                    self.at = 1;
                    self.library = false
                }
                Key::Ok => self.full_page(),
                _ => {}
            }
            return;
        }
        let r = &mut self.rows[self.at];
        let Some(a) = r.selected().map(|v| v.action.clone()) else {
            return;
        };
        match k {
            Key::Left | Key::Right => {
                if self.page != Home && self.at == 0 && dir < 0 && r.at == 0 {
                    self.library = true
                } else {
                    r.at = step(r.at, dir, r.items.len())
                }
            }
            Key::Up | Key::Down => {
                let at = r.at;
                let next = step(self.at, dir, self.rows.len());
                if next != self.at
                    && self.at != 0
                    && next != 0
                    && !self.page.catalog()
                    && self.page != Home
                {
                    self.rows[next].at = at.min(self.rows[next].items.len() - 1)
                }
                self.at = next
            }
            Key::Ok => {
                if self.rows.len() == 1 && matches!(a,Go(p) if p==self.page) {
                    self.act(Retry)
                } else {
                    self.act(a)
                }
            }
            Key::Green => {
                if self.page.catalog() {
                    self.full_page()
                } else if self.page == Apps || r.title == "Dock" {
                    if let Launch(id) = a {
                        self.act(Pin(id))
                    }
                }
            }
            _ => {}
        }
    }
    fn full_page(&mut self) {
        let k = self.page.kind();
        self.aurora(if self.page.catalog() {
            json!({"catalog":k})
        } else {
            json!({"view":k})
        })
    }
    pub fn pointer(&mut self, x: f32, y: f32, click: bool) -> bool {
        let Some(&(_, f)) = self
            .hits
            .iter()
            .rev()
            .find(|([l, t, w, h], _)| x >= *l && x < l + w && y >= *t && y < t + h)
        else {
            return false;
        };
        self.library = false;
        match f {
            Focus::Body(i, j) => {
                if let Some(r) = self.rows.get_mut(i) {
                    if j >= r.items.len() {
                        return false;
                    }
                    self.at = i;
                    r.at = j
                } else {
                    return false;
                }
            }
            Focus::Category(i) => {
                if let Some(m) = self.menus.last_mut() {
                    if i >= m.groups.len() {
                        return false;
                    }
                    m.group = i;
                    m.side = true
                }
            }
            Focus::Option(i, j) => {
                if let Some(m) = self.menus.last_mut() {
                    if i != m.group || j >= m.current().items.len() {
                        return false;
                    }
                    m.side = false;
                    m.groups[i].at = j
                }
            }
            Focus::Library => self.library = true,
        }
        if click {
            self.press(Key::Ok)
        }
        true
    }
    pub fn pending(&self) -> bool {
        self.wait.len() > usize::from(self.wait.contains("keys")) || !self.pictures.is_empty()
    }
    pub fn update(&mut self, g: &mut Gpu) -> Result<bool, String> {
        // At cold boot webOS can start the native app before the local daemon.
        // Retry reads only. Never replay a launch, setting change or other action.
        if self.reconnect.is_some_and(|at| Instant::now() >= at) {
            self.reconnect = None;
            self.resume();
        }
        let mut dirty = false;
        if self.notice.as_ref().is_some_and(|v| Instant::now() >= v.1) {
            self.notice = None;
            dirty = true
        }
        if self.clock.is_empty() || self.last_clock.elapsed().as_secs() >= 1 {
            self.last_clock = Instant::now();
            let t = local_clock();
            if self.clock != t {
                self.clock = t;
                dirty = true
            }
        }
        while let Ok(reply) = self.svc.rx.try_recv() {
            match reply {
                Reply::Data(k, result) => {
                    self.wait.remove(&k);
                    let k = if k.starts_with("detail-") {
                        if k != format!("detail-{}", self.serial) {
                            continue;
                        }
                        "detail".into()
                    } else {
                        k
                    };
                    if k == "keys" {
                        if let Ok(event) = result {
                            self.request("keys", "/scarlet/keys", None);
                            match strv(&event["key"]) {
                                "home" => self.go(Home),
                                "quick" => self.press(Key::Quick),
                                "inputs" => self.press(Key::Inputs),
                                _ => continue,
                            }
                            dirty = true;
                        } else {
                            self.reconnect = Some(Instant::now() + Duration::from_secs(2));
                        }
                        continue;
                    }
                    dirty = true;
                    let v = match result {
                        Ok(v) => v,
                        Err(e) => {
                            if k == "home"
                                || ((k == "apps" || k == "settings") && !self.data.contains_key(&k))
                            {
                                self.reconnect = Some(Instant::now() + Duration::from_secs(2));
                            } else {
                                self.say(&e);
                            }
                            continue;
                        }
                    };
                    if k == "home" && v["scarlet"] == true {
                        self.request("keys", "/scarlet/keys", None)
                    }
                    match k.as_str() {
                        "wallpaper" => {
                            self.wall = strv(&v["url"]).to_owned();
                            if self.wall.is_empty() {
                                self.loaded.clear();
                                g.clear_wall()?
                            }
                        }
                        "dock" => {
                            self.say("Dock saved");
                            self.request("apps", "/apps?home=1", None)
                        }
                        "cmd" | "launch" => {}
                        _ => {
                            let rebuild = matches!(k.as_str(), "settings" | "inputs" | "apps")
                                || k == self.page.kind();
                            self.data.insert(k, v);
                            if rebuild {
                                self.rebuild()
                            }
                            for menu in &mut self.menus {
                                menu.refresh(&self.data)
                            }
                        }
                    }
                }
                Reply::Image(k, p) => {
                    dirty = true;
                    self.pictures.remove(&k);
                    if let Some(p) = p {
                        let wall = k == self.wall;
                        if wall {
                            self.loaded = k.clone()
                        }
                        if wall || !k.starts_with("/wallpaper.jpg") {
                            g.upload(k, p, wall)?
                        }
                    } else {
                        self.failed.insert(k, Instant::now());
                    }
                    break; // Never upload a burst of large textures in one frame.
                }
            }
        }
        Ok(dirty)
    }
}
fn local_clock() -> String {
    unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}", tm.tm_hour, tm.tm_min)
    }
}

#[cfg(feature = "diagnostics")]
pub fn check_frames(g: &mut Gpu, svc: Service, mut data: Data) {
    let cards: Vec<_> = (1..14)
        .map(|id| json!({"key":format!("tv-{id}"),"title":{"english":"Card"}}))
        .collect();
    let lanes: Vec<_> = (1..5)
        .map(|i| json!({"title":format!("Line {i}"),"items":cards}))
        .collect();
    data.insert(
        "tv".into(),
        json!({"result":{"trending":cards,"rows":lanes}}),
    );
    data.insert(
        "anime".into(),
        json!({"result":{"trending":[{"anime_id":"title-one","title":{"english":"Title"}}]}}),
    );
    data.insert("settings".into(), json!({}));
    let mut s = Shell::with_data(svc, data);
    let frame = |s: &mut Shell, g: &mut Gpu| {
        s.frame(g, 1. / 60.);
        g.flush();
    };
    frame(&mut s, g);
    for panel in [Quick, Inputs, Launcher, Television, Recent, Episodes] {
        s.menus = vec![Menu::new(&s.data, panel)];
        s.slide = 65.;
        frame(&mut s, g);
        s.press(Key::Down);
        frame(&mut s, g);
    }
    s.go(Apps);
    frame(&mut s, g);
    s.go(Anime);
    frame(&mut s, g);
    s.go(Tv);
    for _ in 0..8 {
        s.press(Key::Right)
    }
    frame(&mut s, g);
    assert!(s.rows[1].scroll > 0.);
    s.press(Key::Down);
    s.press(Key::Down);
    frame(&mut s, g);
    assert!(s.vertical > 0.);
    s.press(Key::Up);
    s.press(Key::Up);
    s.press(Key::Left);
    assert_eq!(s.rows[1].at, 7);
    s.press(Key::Back);
    assert_eq!(s.page, Home);
    frame(&mut s, g);
    assert!(s.wait.is_empty());
    println!("Offscreen Home, Apps, menus and two-axis scrolling OK");
}
