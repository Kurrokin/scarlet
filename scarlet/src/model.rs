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
    Pc,
    Walls,
    Tv,
    Anime,
}
impl Page {
    pub fn kind(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Apps => "apps",
            Self::Pc => "plex",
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
    Options(crate::customize::Section),
    Recent,
    Episodes,
    Quick,
    Inputs,
    ManageInputs,
    Launcher,
    Television,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Library(String),
    MorePc,
    PcSettings,
    PcTitle(String, bool),
    PcSeries(String, String),
    Detail(Value),
    Browse(&'static str),
    SetFilter(&'static str, String),
    ApplyFilters(bool),
    Remap(Value),
    Go(Page),
    Show(Panel),
    Open(Value),
    Launch(String),
    Pin(String),
    PickApps,
    MoveDock,
    MoveControl,
    CancelSleep,
    StartSaver(Option<&'static str>),
    ConfirmPower,
    SetInput(String, &'static str),
    Visibility(String, bool),
    EditWall(Value),
    Rotate(&'static str, Value),
    Preset(String),
    AdvancedPicture,
    Hide(String),
    HiddenApps,
    Restore(String),
    Wall(String),
    Adjust(&'static str),
    Save(&'static str, Value),
    Choice(&'static str),
    ToggleShortcut(bool, String),
    AddShortcut(String),
    SetZone(&'static str, &'static str),
    SwitchProfile(String),
    ClosePanel,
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
    pub background: [f32; 4],
    pub glyph: &'static str,
    pub dot: Option<[f32; 4]>,
    pub checked: bool,
    pub progress: f32,
    pub favorite: bool,
}
impl Tile {
    pub fn new(title: &str, action: Action) -> Self {
        Self {
            title: title.into(),
            action,
            background: [0.094, 0.094, 0.094, 1.],
            glyph: "",
            dot: None,
            checked: false,
            progress: 0.,
            favorite: false,
            note: String::new(),
            icon: String::new(),
        }
    }
    pub fn note(mut self, s: &str) -> Self {
        self.note = s.into();
        self
    }
    pub(crate) fn art(mut self, s: &str) -> Self {
        self.icon = s.into();
        self
    }
}
#[derive(Debug)]
pub struct Row {
    pub key: &'static str,
    pub title: String,
    pub items: Vec<Tile>,
    pub at: usize,
    pub scroll: f32,
    pub target: f32,
    pub zoom: Vec<f32>,
}
impl Row {
    pub fn new(title: &str, items: Vec<Tile>) -> Self {
        Self {
            title: title.into(),
            key: "",
            zoom: Vec::new(),
            target: 0.,
            items,
            at: 0,
            scroll: 0.,
        }
    }
    pub fn prepare_zoom(&mut self) {
        self.zoom.resize(self.items.len(), 0.);
    }
    pub fn restore(&mut self, old: &Self) {
        self.at = old.at.min(self.items.len().saturating_sub(1));
        self.target = old.target;
        if self.items.len() == old.zoom.len() {
            self.zoom.clone_from(&old.zoom)
        }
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
pub const TABS: [(&str, &str); 5] = [
    ("plex", "PC"),
    ("tv", "TV"),
    ("anime", "Anime"),
    ("apps", "Apps"),
    ("walls", "Wallpapers"),
];
pub fn header(cfg: &Value) -> Row {
    let mut tabs = vec![Tile::new("Home", Go(Home))];
    for (id, title) in TABS {
        let action = match id {
            "plex" if cfg["pcAppearance"] == "previous" => Go(Pc),
            "plex" if cfg.is_null() => Open(json!({"view":"plex"})),
            "plex" => Launch("com.aurora.pcplayer".into()),
            "tv" => Go(Tv),
            "anime" => Go(Anime),
            "apps" => Go(Apps),
            _ => Go(Walls),
        };
        if !has(&cfg["headerHidden"], id) {
            tabs.push(Tile::new(title, action))
        }
    }
    tabs.push(Tile::new("Quick Settings", Show(Quick)));
    Row::new("Header", tabs)
}
pub fn glass_layout(cfg: &Value) -> bool {
    let overall = if cfg["overallTheme"] == "mylook" {
        &cfg["mylookBase"]
    } else {
        &cfg["overallTheme"]
    };
    overall == "glass" || cfg["theme"] != "classic"
}
pub fn hex_color(s: &str) -> Option<[f32; 4]> {
    let h = s.strip_prefix("#")?;
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    let rgb = match h.len() {
        3 => ((n & 0xf00) << 8 | (n & 0xf0) << 4 | (n & 0xf)) * 17,
        6 => n,
        8 => n >> 8,
        _ => return None,
    };
    Some([
        (rgb >> 16) as f32 / 255.,
        ((rgb >> 8) & 255) as f32 / 255.,
        (rgb & 255) as f32 / 255.,
        if h.len() == 8 {
            (n & 255) as f32 / 255.
        } else {
            1.
        },
    ])
}
fn youtube(id: &str, title: &str) -> bool {
    fn word(s: &str, prefix: &str) -> bool {
        s.strip_prefix(prefix)
            .is_some_and(|tail| !tail.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    }
    if id == "youtube.leanback.v4" || word(&id.to_ascii_lowercase(), "com.liskovsoft.smarttubetv") {
        return true;
    }
    let lower = title.to_ascii_lowercase();
    word(&lower, "smarttube")
        || lower == "youtube"
        || lower
            .strip_prefix("youtube")
            .filter(|v| v.starts_with(char::is_whitespace))
            .map(str::trim_start)
            .and_then(|v| v.strip_prefix("add").or_else(|| v.strip_prefix("ad")))
            .is_some_and(|v| {
                v.trim_start_matches(|c: char| c == '-' || c.is_whitespace()) == "free"
            })
}
pub fn app(a: &Value) -> Tile {
    let id = strv(&a["id"]);
    let name = first(&[&a["title"], &a["id"]]);
    let yt = youtube(id, name);
    let mut app =
        Tile::new(name, Launch(id.into())).art(if yt { "@youtube" } else { strv(&a["icon"]) });
    if let Some(c) = hex_color(strv(&a["color"])) {
        app.background = c
    }
    app
}
fn input_state(v: &Value) -> &str {
    match strv(&v["deviceState"]) {
        "" if v["connected"] == false => "unplugged",
        "" if v["signalActive"] == false => "no-signal",
        "" if v["connected"] == true => "on",
        other => other,
    }
}
fn inputs(data: &Data, home: bool) -> Vec<Tile> {
    let state = get(data, "inputs");
    list(&state["inputs"])
        .iter()
        .filter(|v| {
            if home {
                matches!(
                    strv(&v["id"]),
                    "com.webos.app.hdmi1" | "com.webos.app.hdmi2" | "com.webos.app.hdmi3"
                )
            } else {
                matches!(
                    strv(&v["id"]),
                    "com.webos.app.hdmi1"
                        | "com.webos.app.hdmi2"
                        | "com.webos.app.hdmi3"
                        | "com.webos.app.hdmi4"
                )
            }
        })
        .map(|v| {
            let port = format!(
                "HDMI {}",
                v["port"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| v["port"].to_string())
            );
            let kind = strv(&v["shown"]);
            let (glyph, name) = match kind {
                "ps5" => ("ps5", "PS5"),
                "pc" => ("pc", "PC"),
                "streamer" => ("streamer", "Streamer"),
                _ => ("hdmi", strv(&v["label"])),
            };
            let src = if kind == "tv" && strv(&state["logos"][kind]).is_empty() {
                strv(&v["tvIcon"])
            } else {
                strv(&state["logos"][kind])
            };
            let mut t = Tile::new(
                if name.is_empty() { &port } else { name },
                Launch(strv(&v["id"]).into()),
            )
            .note(&port)
            .art(src);
            t.glyph = glyph;
            let state = input_state(v);
            t.dot = match state {
                "off" | "no-signal" => Some([0.953, 0.42, 0.455, 1.]),
                "on" | "idle" => Some([0.333, 0.839, 0.541, 1.]),
                _ => None,
            };
            t
        })
        .collect()
}
fn catalog_header(page: Page, section: &str) -> Row {
    let route = |section: &str| Open(json!({"catalog":page.kind(),"section":section}));
    let icon = |name: &str, glyph: &'static str, a| {
        let mut t = Tile::new(name, a);
        t.glyph = glyph;
        t
    };
    let mut items = vec![
        icon("Back to Aurora", "media-back", Go(Home)),
        Tile::new("Home", Go(page)),
    ];
    for name in if page == Tv {
        ["Movies", "Shows", "Library"]
    } else {
        ["Discover", "Schedule", "Library"]
    } {
        items.push(Tile::new(
            name,
            if name == "Library" {
                route(name)
            } else {
                Browse(name)
            },
        ));
    }
    if matches!(section, "Discover" | "Movies" | "Shows") {
        items.push(Tile::new(
            "Filters",
            Show(Options(crate::customize::Section::Filters)),
        ));
    }
    items.extend([
        icon("Search", "media-search", route("Search")),
        icon("Refresh catalog and episodes", "media-refresh", Retry),
        icon("Settings", "media-settings", route("Settings")),
    ]);
    let mut header = Row::new("Catalog", items);
    header.at = header
        .items
        .iter()
        .position(|t| t.title == section)
        .unwrap_or(1);
    header.items[header.at].checked = true;
    header
}
fn catalog(rows: &mut Vec<Row>, page: Page, title: &str, values: &Value) {
    catalog_slice(rows, page, title, list(values))
}
fn catalog_slice(rows: &mut Vec<Row>, page: Page, title: &str, values: &[Value]) {
    let items: Vec<_> = values.iter()
        .take(80)
        .filter_map(|v| {
            let id = first(&[&v["key"], &v["anime_id"]]);
            let t = &v["title"];
            let name = first(&[&t["english"], &t["romaji"], &t["original"], &t["native"], &v["english"],t]);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let art=first(&[&v["cover_image"]["extra_large"],&v["cover_image"]["large"],&v["cover"]]);
            let banner=first(&[&v["banner_image"],&v["banner"],&v["episode"]["thumbnail"]]);
            let mut meta=vec![];
            if let Some(slot)=v["slot"].as_str(){meta.push(slot.to_owned())}
            let format=strv(&v["format"]);
            if !format.is_empty(){meta.push(format.to_owned())}
            if let Some(year)=v["season_year"].as_i64(){meta.push(year.to_string())}
            if let Some(score)=v["average_score"].as_f64().filter(|s|*s>0.){meta.push(format!("★ {:.1}",score/10.))}
            let description=strv(&v["description"]).chars().take(500).scan(false,|tag,c|{
                if c=='<'{*tag=true}
                let out=if *tag{' '}else{c};
                if c=='>'{*tag=false}
                Some(out)
            }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
            Some(
                Tile::new(
                    name,
                    Detail(json!({"catalog":page.kind(),"initialId":id,"title":name,"cover":art,"banner":banner.replace("/t/p/original/","/t/p/w1280/"),"description":description})),
                )
                .note(&meta.join("  ·  ")).art(&art.replace("/t/p/original/", "/t/p/w342/")),
            )
        })
        .collect();
    if !items.is_empty() {
        rows.push(Row::new(title, items))
    }
}
pub const FILTERS: [(&str, &str); 6] = [
    ("all", "All"),
    ("nature", "Nature"),
    ("animals", "Animals"),
    ("city", "City"),
    ("others", "Others"),
    ("favorites", "★"),
];
pub fn rows(data: &Data, page: Page) -> Vec<Row> {
    let cfg = get(data, "settings");
    let apps = get(data, "apps");
    let available = || {
        list(&apps["apps"]).iter().filter(|a| {
            let id = strv(&a["id"]);
            !matches!(
                id,
                "" | "com.aurora.scarlet" | "com.aurora.pcplayer" | "org.webosbrew.inputhook"
            ) && (id != "com.webos.app.livetv" || cfg["blockLiveTv"] == false)
        })
    };
    let mut out = vec![if page.catalog() {
        catalog_header(page, strv(&get(data, "browse")["section"]))
    } else {
        header(cfg)
    }];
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
                tiles.push(Tile::new("+ Add apps", PickApps))
            }
            out.push(Row::new("Dock", tiles))
        }
        Apps | Walls => {
            let tiles: Vec<_> = if page == Apps {
                let mut hidden = false;
                let mut tiles: Vec<_> = available()
                    .filter(|a| {
                        let hide = has(&cfg["hiddenLauncherApps"], strv(&a["id"]));
                        hidden |= hide;
                        !hide
                    })
                    .collect();
                tiles
                    .sort_by_key(|a| !(a["store"] == true || a["id"] == "com.webos.app.discovery"));
                let mut grid: Vec<_> = tiles
                    .into_iter()
                    .map(|a| {
                        let mut tile = app(a);
                        tile.checked = has(&apps["dock"], strv(&a["id"]));
                        tile
                    })
                    .collect();
                if hidden && get(data, "picking") != true {
                    grid.push(Tile::new("Hidden apps", HiddenApps));
                }
                grid
            } else {
                let filter = strv(get(data, "filter"));
                let walls = get(data, "walls");
                list(&walls["list"])
                    .iter()
                    .filter(|w| match filter {
                        "" | "all" => true,
                        "favorites" => w["favorite"] == true,
                        "others" => matches!(strv(&w["category"]), "" | "others"),
                        _ => w["category"] == filter,
                    })
                    .map(|w| {
                        let mut tile = Tile::new(
                            first(&[&w["title"], &w["copyright"], &w["id"]]),
                            Wall(strv(&w["id"]).into()),
                        )
                        .art(strv(&w["thumb"]));
                        tile.checked = w["id"] == walls["current"];
                        tile.favorite = w["favorite"] == true;
                        tile
                    })
                    .collect()
            };
            let n = if page == Walls {
                4
            } else if glass_layout(cfg) {
                6
            } else {
                8
            };
            let mut iter = tiles.into_iter();
            while iter.len() > 0 {
                out.push(Row::new("", iter.by_ref().take(n).collect()))
            }
        }
        Pc => crate::shell::pc::rows(data, &mut out),
        Tv | Anime => {
            let browse = get(data, "browse");
            if let Some(section) = browse["section"].as_str() {
                let key = if section == "Schedule" {
                    "items"
                } else {
                    "results"
                };
                let cards = list(&browse["result"][key]);
                for group in cards.chunks(7) {
                    catalog_slice(&mut out, page, section, group);
                }
                let mut actions = Vec::new();
                let offset = browse["offset"].as_u64().unwrap_or(0);
                if section == "Discover" && offset > 0 {
                    actions.push(Tile::new("Previous", Browse("Previous")))
                }
                if section == "Discover"
                    && !cards.is_empty()
                    && offset + (cards.len() as u64)
                        < browse["result"]["total"].as_u64().unwrap_or(0)
                {
                    actions.push(Tile::new("Next page", Browse("Next")))
                }
                actions.push(Tile::new(
                    if section == "Schedule" {
                        "Full schedule"
                    } else {
                        "Full catalog and filters"
                    },
                    Open(json!({"catalog":page.kind(),"section":section})),
                ));
                if !browse["result"].is_null() || browse["failed"] == true {
                    out.push(Row::new(
                        if cards.is_empty() {
                            "No titles available"
                        } else {
                            "More"
                        },
                        actions,
                    ));
                }
                return out;
            }
            let d = &get(data, page.kind())["result"];
            catalog(&mut out, page, "Trending", &d["trending"]);
            for row in list(&d["rows"]).iter().take(32) {
                catalog(&mut out, page, strv(&row["title"]), &row["items"])
            }
            for (field, label) in [
                ("latest_aired", "Latest episodes"),
                ("new_on_site", "New arrivals"),
                ("upcoming", "Coming soon"),
            ] {
                catalog(&mut out, page, label, &d[field])
            }
        }
    }
    out
}
pub fn panels(data: &Data, p: Panel) -> Vec<Row> {
    match p {
        Options(section) => vec![crate::customize::options(data, section)],
        Episodes => episode_menu(data),
        Recent => {
            let apps = list(&get(data, "apps")["apps"]);
            let ports = inputs(data, false);
            let items = list(&get(data, "recent")["recent"])
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| {
                    !matches!(
                        *id,
                        "" | "com.aurora.scarlet" | "com.aurora.launcher" | "com.aurora.cc"
                    )
                })
                .take(7)
                .map(|id| {
                    ports
                        .iter()
                        .find(|p| matches!(&p.action,Launch(k) if k==id))
                        .cloned()
                        .or_else(|| apps.iter().find(|a| a["id"] == id).map(app))
                        .unwrap_or_else(|| Tile::new(id, Launch(id.into())))
                })
                .collect();
            vec![Row::new("Recently opened", items)]
        }
        Quick => vec![Row::new("Quick Settings", vec![])],
        Inputs | ManageInputs => {
            let manage = p == ManageInputs;
            let mut entries = vec![];
            for mut tile in inputs(data, false) {
                let Launch(id) = &tile.action else {
                    continue;
                };
                let Some(v) = list(&get(data, "inputs")["inputs"])
                    .iter()
                    .find(|v| v["id"] == *id)
                else {
                    continue;
                };
                let state = input_state(v);
                if !manage
                    && (v["hidden"] == true || matches!(state, "off" | "unplugged" | "no-signal"))
                {
                    continue;
                }
                if tile.title != tile.note {
                    tile.title = format!("{} · {}", tile.note, tile.title);
                }
                tile.note = if manage {
                    let hidden = v["hidden"] == true;
                    tile.action = Visibility(id.clone(), !hidden);
                    if hidden {
                        "Hidden in picker"
                    } else {
                        "Show when available"
                    }
                } else {
                    match state {
                        "on" => "On",
                        "idle" => "Connected · display idle",
                        _ => "Status unavailable",
                    }
                }
                .into();
                entries.push(tile);
            }
            if !manage {
                entries.push(Tile::new("Manage inputs", Show(ManageInputs)).note("›"));
            }
            vec![Row::new(
                if manage { "Manage inputs" } else { "Inputs" },
                entries,
            )]
        }
        Television | Launcher => crate::settings::pages(data, p),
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
