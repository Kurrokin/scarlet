//! Views are rebuilt on service replies and navigation, never per animation frame.
use serde_json::{json, Value};
pub fn strv(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or(&[])
}
fn has(v: &Value, id: &str) -> bool {
    list(v).iter().any(|s| s == id)
}
fn first<'a>(values: &[&'a Value]) -> &'a str {
    values
        .iter()
        .find_map(|v| v.as_str().filter(|s| !s.is_empty()))
        .unwrap_or("")
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Apps,
    Walls,
    Tv,
    Anime,
}
impl Page {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Apps => "apps",
            Self::Walls => "walls",
            Self::Tv => "tv",
            Self::Anime => "anime",
        }
    }
    pub fn catalog(self) -> bool {
        matches!(self, Self::Tv | Self::Anime)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Panel {
    Recent,
    Episodes,
    Quick,
    Inputs,
    Launcher,
    Television,
}
#[derive(Clone, Debug)]
pub enum Action {
    Detail(Value),
    Go(Page),
    Show(Panel),
    Open(Value),
    Launch(String),
    Pin(String),
    Wall(String),
    Adjust(&'static str),
    Save(&'static str, Value),
    Command(&'static str),
    Retry,
}
use Action::*;
use Page::*;
use Panel::*;
#[derive(Clone, Debug)]
pub struct Tile {
    pub title: String,
    pub note: String,
    pub icon: String,
    pub action: Action,
}
impl Tile {
    pub fn new(title: &str, action: Action) -> Self {
        Self {
            title: title.into(),
            action,
            note: String::new(),
            icon: String::new(),
        }
    }
    fn note(mut self, s: &str) -> Self {
        self.note = s.into();
        self
    }
    fn art(mut self, s: &str) -> Self {
        self.icon = s.into();
        self
    }
}
#[derive(Debug)]
pub struct Row {
    pub title: String,
    pub items: Vec<Tile>,
    pub at: usize,
    pub scroll: f32,
}
impl Row {
    pub fn new(title: &str, items: Vec<Tile>) -> Self {
        Self {
            title: title.into(),
            items,
            at: 0,
            scroll: 0.,
        }
    }
    pub fn restore(&mut self, old: &Self) {
        self.at = old.at.min(self.items.len().saturating_sub(1));
        self.scroll = old.scroll
    }
    pub fn selected(&self) -> Option<&Tile> {
        self.items.get(self.at)
    }
}
pub type Data = std::collections::HashMap<String, Value>;
pub fn get<'a>(data: &'a Data, key: &str) -> &'a Value {
    data.get(key).unwrap_or(&Value::Null)
}
pub fn header(cfg: &Value) -> Row {
    let mut tabs = vec![Tile::new("Home", Go(Home))];
    for (id, title, action) in [
        (
            "plex",
            "PC",
            if cfg["pcAppearance"] == "previous" || cfg.is_null() {
                Open(json!({"view":"plex"}))
            } else {
                Launch("com.aurora.pcplayer".into())
            },
        ),
        ("tv", "TV", Go(Tv)),
        ("anime", "Anime", Go(Anime)),
        ("apps", "Apps", Go(Apps)),
        ("walls", "Wallpapers", Go(Walls)),
    ] {
        if !has(&cfg["headerHidden"], id) {
            tabs.push(Tile::new(title, action))
        }
    }
    tabs.push(Tile::new("Quick Settings", Show(Quick)));
    Row::new("Header", tabs)
}
fn app(a: &Value) -> Tile {
    let id = strv(&a["id"]);
    let name = first(&[&a["title"], &a["id"]]);
    let yt = id == "youtube.leanback.v4"
        || id.starts_with("com.liskovsoft.smarttubetv")
        || name.to_ascii_lowercase().starts_with("smarttube");
    Tile::new(if yt { "YouTube" } else { name }, Launch(id.into())).art(if yt {
        "@youtube"
    } else {
        strv(&a["icon"])
    })
}
fn inputs(data: &Data, home: bool) -> Vec<Tile> {
    list(&get(data, "inputs")["inputs"])
        .iter()
        .filter(|v| v["hidden"] != true && (!home || v["port"].as_u64().unwrap_or(0) <= 3))
        .map(|v| {
            let port = format!("HDMI {}", v["port"]);
            let name = strv(&v["label"]);
            Tile::new(&port, Launch(strv(&v["id"]).into())).note(if name.is_empty() {
                strv(&v["deviceState"])
            } else {
                name
            })
        })
        .collect()
}
fn catalog(rows: &mut Vec<Row>, page: Page, title: &str, values: &Value) {
    let items: Vec<_> = list(values)
        .iter()
        .take(80)
        .filter_map(|v| {
            let id = first(&[&v["key"], &v["anime_id"]]);
            let t = &v["title"];
            let name = first(&[&t["english"], &t["romaji"], &t["original"], t]);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let art = first(&[
                &v["cover"],
                &v["cover_image"]["large"],
                &v["cover_image"]["extra_large"],
            ]);
            Some(
                Tile::new(
                    name,
                    Detail(json!({"catalog":page.kind(),"initialId":id,"title":name,"cover":art})),
                )
                .art(&art.replace("/t/p/original/", "/t/p/w342/")),
            )
        })
        .collect();
    if !items.is_empty() {
        rows.push(Row::new(title, items))
    }
}
pub fn rows(data: &Data, page: Page) -> Vec<Row> {
    let cfg = get(data, "settings");
    let apps = get(data, "apps");
    let available = || {
        list(&apps["apps"]).iter().filter(|a| {
            let id = strv(&a["id"]);
            !id.is_empty() && id != "com.aurora.scarlet" && !has(&cfg["hiddenLauncherApps"], id)
        })
    };
    let mut out = vec![header(cfg)];
    match page {
        Home => {
            let ports = inputs(data, true);
            if !ports.is_empty() {
                out.push(Row::new("Inputs", ports))
            }
            let mut tiles: Vec<_> = list(&apps["dock"])
                .iter()
                .filter_map(|id| available().find(|a| &a["id"] == id).map(app))
                .collect();
            if tiles.is_empty() {
                tiles.push(Tile::new("Apps", Go(Apps)))
            }
            out.push(Row::new("Dock", tiles))
        }
        Apps | Walls => {
            let mut tiles: Vec<_> = if page == Apps {
                available().map(app).collect()
            } else {
                list(&get(data, "walls")["list"])
                    .iter()
                    .map(|w| {
                        Tile::new(first(&[&w["title"], &w["id"]]), Wall(strv(&w["id"]).into()))
                            .art(strv(&w["thumb"]))
                    })
                    .collect()
            };
            let n = if page == Apps { 7 } else { 5 };
            while !tiles.is_empty() {
                let items = tiles.drain(..n.min(tiles.len())).collect();
                out.push(Row::new("", items))
            }
        }
        Tv | Anime => {
            let d = &get(data, page.kind())["result"];
            catalog(&mut out, page, "Trending", &d["trending"]);
            for row in list(&d["rows"]).iter().take(32) {
                catalog(&mut out, page, strv(&row["title"]), &row["items"])
            }
            for (field, label) in [
                ("latest_aired", "Latest episodes"),
                ("new_on_site", "Recently added"),
                ("upcoming", "Coming soon"),
            ] {
                catalog(&mut out, page, label, &d[field])
            }
        }
    }
    out
}
fn open(name: &str, key: &str) -> Tile {
    Tile::new(name, Open(json!({"open":key})))
}
fn lg(name: &str, id: &str) -> Tile {
    Tile::new(name, Launch(id.into()))
}
fn toggle(title: &str, id: &'static str, on: bool) -> Tile {
    Tile::new(title, Save(id, json!(!on))).note(if on { "On" } else { "Off" })
}
fn adjust(d: &Data, name: &str, k: &'static str) -> Tile {
    let value = match k {
        "volume" => &get(d, "volume")[k],
        "sleep" => &get(d, "sleep")["minutesLeft"],
        _ => &get(d, "picture")[k],
    };
    let note = match value {
        Value::Number(n) if k == "sleep" => {
            if n.as_i64() == Some(0) {
                "Off".into()
            } else {
                format!("{n} min")
            }
        }
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => "…".into(),
    };
    Tile::new(name, Adjust(k)).note(&note)
}
fn tab(cfg: &Value, name: &str, id: &'static str) -> Tile {
    let current = strv(&cfg[id]);
    let external = current == "app";
    Tile::new(
        name,
        Save(id, json!(if external { "integrated" } else { "app" })),
    )
    .note(match current {
        "app" => "App",
        "livetv" => "Live TV",
        "browser" => "Browser",
        _ => "Integrated",
    })
}
pub fn panels(data: &Data, p: Panel) -> Vec<Row> {
    let cfg = get(data, "settings");
    let picture = adjust(data, "Picture mode", "pictureMode");
    let light = adjust(data, "Brightness", "backlight");
    let volume = adjust(data, "Volume", "volume");
    let sleep = adjust(data, "Sleep timer", "sleep");
    let tv = Tile::new("TV settings", Show(Television));
    let launcher = Tile::new("Launcher settings", Show(Launcher));
    let ports = Tile::new("Inputs", Show(Inputs));
    let stock = lg("All LG settings", "com.palm.app.settings");
    match p {
        Episodes => episode_menu(data),
        Recent => {
            let apps = list(&get(data, "apps")["apps"]);
            let mut items: Vec<_> = list(&get(data, "recent")["recent"])
                .iter()
                .filter(|id| {
                    !has(&cfg["hiddenLauncherApps"], strv(id)) && strv(id) != "com.aurora.scarlet"
                })
                .filter_map(|id| apps.iter().find(|a| a["id"] == *id).map(app))
                .take(8)
                .collect();
            items.push(Tile::new(
                "Manage recent apps",
                Open(json!({"recents":true})),
            ));
            vec![Row::new("Recently opened", items)]
        }
        Quick => vec![Row::new(
            "Quick Settings",
            vec![
                picture,
                light,
                volume,
                sleep,
                ports,
                Tile::new("Recently opened", Show(Recent)),
                tv,
                launcher,
                Tile::new("All quick controls", Open(json!({"controlCenter":true}))),
            ],
        )],
        Inputs => {
            let mut v = inputs(data, false);
            v.push(Tile::new("All input options", Open(json!({"inputs":true}))));
            vec![Row::new("Inputs", v)]
        }
        Television => vec![
            Row::new(
                "Picture",
                vec![
                    picture,
                    light,
                    open("Picture presets", "picturePanel"),
                    lg("Picture settings", "com.webos.app.picturesettings"),
                ],
            ),
            Row::new(
                "Sound",
                vec![
                    volume,
                    lg("Sound settings", "com.webos.app.soundsettings"),
                    Tile::new("Soundbar power", Command("soundbar")),
                ],
            ),
            Row::new("Network", vec![open("Wi-Fi", "wifi"), stock.clone()]),
            Row::new(
                "Inputs",
                vec![ports, Tile::new("Home Dashboard", Command("dashboard"))],
            ),
            Row::new(
                "General",
                vec![
                    stock,
                    sleep,
                    open("Screensaver", "screensaverPanel"),
                    launcher,
                ],
            ),
            Row::new("Privacy", vec![open("Privacy controls", "privacy")]),
        ],
        Launcher => vec![
            Row::new(
                "Appearance",
                vec![
                    toggle(
                        "Use Launcher navigation in TV settings",
                        "tvSettingsLayout",
                        cfg["tvSettingsLayout"] != false,
                    ),
                    Tile::new(
                        "Overall theme",
                        Save(
                            "overallTheme",
                            json!(if cfg["overallTheme"] == "glass" {
                                "aurora"
                            } else {
                                "glass"
                            }),
                        ),
                    )
                    .note(if cfg["overallTheme"] == "glass" {
                        "Liquid Glass"
                    } else {
                        "Aurora"
                    }),
                    Tile::new("Screen glass", Adjust("screenGlass")).note(
                        match strv(&cfg["screenGlass"]) {
                            "0" => "Off",
                            "10" => "10%",
                            "50" => "50%",
                            "100" => "100%",
                            _ => "30%",
                        },
                    ),
                    open("All appearance options", "aurora"),
                ],
            ),
            Row::new(
                "Home",
                vec![
                    toggle(
                        "Use Scarlet for Home",
                        "scarletHome",
                        cfg["scarletHome"] == true,
                    ),
                    Tile::new("Apps", Go(Apps)),
                    Tile::new("Wallpapers", Go(Walls)),
                    ports,
                ],
            ),
            Row::new(
                "TV & streaming",
                vec![
                    tab(cfg, "TV tab", "tvTab"),
                    tab(cfg, "Anime tab", "animeTab"),
                    tv,
                ],
            ),
            Row::new(
                "Privacy",
                vec![
                    toggle("Do not disturb", "dnd", cfg["dnd"] == true),
                    open("Privacy controls", "privacy"),
                ],
            ),
            Row::new(
                "System",
                vec![
                    open("All Launcher settings", "aurora"),
                    Tile::new("Open Aurora", Open(json!({"home":true}))),
                    stock,
                ],
            ),
        ],
    }
}

fn episode_menu(d: &Data) -> Vec<Row> {
    let item = get(d, "selection");
    let details = &get(d, "detail")["result"];
    let mut route = json!({"catalog":item["catalog"],"initialId":item["initialId"]});
    let mut options = vec![Tile::new("Full details & library", Open(route.clone()))];
    let season = &details["title"]["season"];
    if list(&details["seasons"]).len() > 1 {
        options.push(Tile::new("Season", Adjust("season")).note(&season.to_string()))
    }
    route["season"] = season.clone();
    for e in list(&details["episodes"]).iter().take(5000) {
        let Some(n) = e["n"].as_u64() else { continue };
        if n == 0 || e["play"] == false {
            continue;
        }
        route["episode"] = json!(n);
        let title = if details["title"]["format"] == "Movie" {
            "Play movie".to_owned()
        } else {
            format!("{n}    {}", strv(&e["t"]))
        };
        options.push(Tile::new(&title, Open(route.clone())))
    }
    vec![Row::new(strv(&item["title"]), options)]
}
