//! Views are rebuilt on service replies and navigation, never per animation frame.
use crate::shell::shelves::{self, Slot};
use serde_json::{json, Value};
pub fn strv(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn year(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| {
        let text = strv(v);
        if text.len() == 4 && text.bytes().all(|c| c.is_ascii_digit()) {
            text.parse().ok()
        } else {
            None
        }
    })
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
    Keyboard,
    Article,
    Quick,
    /// The menu of an HDMI input, or the TV's settings in its style (hdmi.rs).
    Hdmi,
    Inputs,
    ManageInputs,
    Launcher,
    Television,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Library(String),
    MorePc,
    TypeKey,
    Surprise,
    Featured(usize),
    ClearBrowse,
    ReadPost(String, String),
    Provider(String, String),
    Channel(usize),
    /// A season out of the list of them, and a title that is another season (Anime).
    Season(Value),
    Related(Value),
    /// Looks for a newer Scarlet on GitHub, or installs the one that was found.
    Update,
    /// The settings of PC, TV or Anime.
    Submenu(&'static str),
    /// A row of the Anime page and what is in it.
    Shelf(&'static str, Value),
    /// A title of the Anime page: hidden, or shown again.
    HideAnime(String, String, bool),
    ToggleList,
    /// My list and Continue watching, for a title that is not open.
    ListTitle(Value),
    ForgetTitle(String),
    /// A setting and its value; the list it was chosen in stays.
    Store(&'static str, &'static str),
    /// The look the Default theme keeps: back to it, or a copy of another theme.
    CopyStyle(Option<&'static str>),
    MoveRow,
    RemoveRecent,
    MarkTitle(&'static str, String, u64),
    PlayTitle(Value),
    CatalogChange(Page, &'static str),
    /// A page opened from a settings page.
    Sub(&'static str),
    Refresh(&'static str),
    WifiPower(bool),
    ReadWifi,
    /// A network in the Wi-Fi panel: joins it, asks for its password, or shows what can be done with a known one.
    Network(Value),
    /// Joins at once: what `/wifi/connect` takes, without a password.
    Join(Value),
    /// Asks whether the TV should forget this network.
    Forget(Value),
    ReadCast,
    DeleteApp(String, String),
    /// An input on Home: which, and whether it shows.
    PortHome(usize, bool),
    /// AirPlay, Chromecast and the like.
    Connection(String, bool),
    PcSettings,
    /// The PC looks for new files.
    PcSync,
    /// Asks for a Plex sign-in code, or stops waiting for one.
    PcLink(bool),
    PcTitle(String),
    PcSeries(String, String),
    Detail(Value),
    Browse(&'static str),
    SetFilter(&'static str, String),
    ApplyFilters(bool),
    Remap(Value),
    PrivacyChange(Value),
    Type(Value),
    Say(String),
    Confirm(&'static str),
    ProfileEdit(String, &'static str, Value),
    DeleteProfile(String),
    Go(Page),
    Show(Panel),
    Open(Value),
    Launch(String),
    /// A page of a streaming site in the TV's browser.
    Site(String),
    Pin(String),
    PickApps,
    MoveDock,
    MoveControl,
    CancelSleep,
    StartSaver(Option<&'static str>),
    SetInput(String, &'static str),
    /// The large logo (true) or the small symbol of an input.
    SetLogo(usize, bool, &'static str),
    /// Whether an input has a tab in Quick Settings.
    PortTab(usize, bool),
    /// The menu of an input.
    PortMenu(u64),
    Visibility(String, bool),
    EditWall(Value),
    Rotate(&'static str, Value),
    Preset(String),
    AdvancedPicture,
    /// One of LG's own settings screens, with what it is opened with and why. Asks first unless the viewer switched that off.
    LgScreen(String, Value, &'static str),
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
    TvSet(String, Value),
    TvOpen(String),
    TvRead,
    Command(&'static str),
    /// Asks the TV about Bluetooth: a device to connect or disconnect, or a search.
    Device(Value),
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
    /// The large coloured logo of an input (marks.rs); empty for everything else.
    pub logo: &'static str,
    /// An input whose whole button has the colour of its state, instead of a dot.
    pub face: Option<[f32; 4]>,
    /// The TV has not said the state yet.
    pub waits: bool,
    pub checked: bool,
    pub progress: f32,
    pub favorite: bool,
    /// A line under the title. On a card of TV or Anime the episode it leads to, on Play the whole of its text.
    pub about: String,
    /// The row's own name in the order of its settings page.
    pub id: &'static str,
    /// On or off, drawn as a switch.
    pub toggle: bool,
    /// It does nothing now; its line says why.
    pub dim: bool,
    /// What a setting that does nothing now would do.
    pub does: String,
    /// What a setting works with: the page, layout or feature.
    pub with: &'static str,
    /// The text of a card of Anime that has opened, measured once.
    pub leaf: Option<Box<Leaf>>,
}
#[derive(Clone, Debug)]
pub struct Leaf {
    /// The font it was measured in.
    pub face: usize,
    pub title: Vec<String>,
    pub about: Vec<String>,
    /// The episode OK leads to, and in which languages it is there.
    pub episode: String,
}
impl Tile {
    pub fn new(title: &str, action: Action) -> Self {
        Self {
            title: title.into(),
            action,
            background: [0.094, 0.094, 0.094, 1.],
            glyph: "",
            dot: None,
            logo: "",
            face: None,
            waits: false,
            checked: false,
            progress: 0.,
            favorite: false,
            about: String::new(),
            id: "",
            toggle: false,
            dim: false,
            does: String::new(),
            with: "",
            leaf: None,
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
    pub speed: f32,
}
impl Row {
    pub fn new(title: &str, items: Vec<Tile>) -> Self {
        Self {
            title: title.into(),
            key: "",
            zoom: Vec::new(),
            speed: 0.,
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
        } else if self.items.first().is_some_and(|t| t.toggle) {
            // Wi-Fi's networks come and go: its switch slides on from where it was.
            self.zoom = old.zoom.first().copied().into_iter().collect()
        }
        self.scroll = old.scroll;
        self.speed = old.speed
    }
    /// Moves an item to another place; the focus goes with it.
    pub fn shift(&mut self, from: usize, to: usize) {
        if from != to && from.max(to) < self.items.len() {
            let t = self.items.remove(from);
            self.items.insert(to, t);
            if self.zoom.len() == self.items.len() {
                let z = self.zoom.remove(from);
                self.zoom.insert(to, z)
            }
            self.at = to
        }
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
/// Where a setting stands in the order the viewer gave its page; one that is not in it keeps its place after those.
fn place(cfg: &Value, page: &str, id: &str) -> usize {
    list(&cfg["settingsRows"][page]).iter().position(|v| v == id).unwrap_or(usize::MAX)
}
pub fn header(cfg: &Value) -> Row {
    let mut tabs = vec![Tile::new("Home", Go(Home))];
    // In the order of the viewer (Launcher settings > Home > Header tabs).
    let mut order = TABS;
    order.sort_by_key(|t| place(cfg, "tabs", &format!("tab.{}", t.0)));
    for (id, title) in order {
        let action = match id {
            "plex" => Go(Pc),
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
pub fn catalog_prefs(d: &Data, p: Page) -> &Value {
    &get(d, "settings")[if p == Anime {
        "scarletAnimePrefs"
    } else {
        "scarletTvPrefs"
    }]
}
/// The dynamic header (Launcher settings > Home): one header for the launcher and its PC, TV and Anime pages.
pub fn dynamic(cfg: &Value) -> bool {
    // The checks of each layout's own header came before it: there it is on where a check says so.
    cfg["dynamicHeader"].as_bool().unwrap_or(!cfg!(feature = "diagnostics"))
}
/// Header mode (the owner, 2026-12-23), for the launcher and each page by itself: the header stands on glass, or its words and symbols
/// blend into the page. Until one is chosen it is as each layout had it: a text header in Anime, and in every catalog of Midnight and
/// Liquid Glass but Watched and Blue Crimson.
pub fn header_mode(data: &Data, page: Page) -> &'static str {
    let part = match page {
        Pc => "pc",
        Tv => "tv",
        Anime => "anime",
        _ => "home",
    };
    match strv(&get(data, "settings")["headerModes"][part]) {
        "glass" => "glass",
        "blend" => "blend",
        _ if text_header(data, page) => "blend",
        _ => "glass",
    }
}
/// The header a catalog has of its own is text without glass.
pub fn text_header(data: &Data, page: Page) -> bool {
    if !page.catalog() {
        return false;
    }
    let (cfg, layout) = (look(data, page.kind()), catalog_layout(data, page));
    matches!(theme(cfg), "midnight" | "black" | "glass") && layout != "Blue Crimson" && !(page == Tv && matches!(layout, "Watched" | ""))
}
/// A page behind the launcher that has the dynamic header.
pub fn subpage(cfg: &Value, page: Page) -> bool {
    dynamic(cfg) && matches!(page, Pc | Tv | Anime)
}
/// The Quick Settings button stands at the left, and a clock of its own at the right.
pub fn bar_left(cfg: &Value) -> bool {
    cfg["barSide"] == "left"
}
/// Whether this page draws the header of bar.rs; otherwise each layout draws its own, as before.
pub fn bar_used(cfg: &Value, page: Page) -> bool {
    dynamic(cfg) || page == Apps || (cfg["clockMerged"] == true || bar_left(cfg)) && !page.catalog()
}
/// Apps that work for another one, or are Scarlet's own page already: never in a list of apps, not even of hidden ones.
pub fn helper(id: &str) -> bool {
    id.starts_with("com.aurora.")
        || matches!(id, "" | "org.webosbrew.inputhook" | "io.github.kurrokin.reanime" | "io.github.kurrokin.rewatched")
}
/// How bright the menus are drawn, in percent (Dim menus, and the remote's Guide button).
pub fn ui_light(cfg: &Value) -> u64 {
    match cfg["uiLight"].as_u64() {
        // With Eco mode.
        Some(15) => 15,
        Some(v) if v < 100 => 30,
        _ => 100,
    }
}
/// The parts of Scarlet that have a theme and a layout of their own.
pub const PARTS: [(&str, &str); 8] = [
    ("home", "Home"),
    ("quick", "Quick Settings"),
    ("picker", "Input picker"),
    ("recents", "Recently opened"),
    ("tv", "TV"),
    ("anime", "Anime"),
    ("pc", "PC"),
    ("settings", "Settings pages"),
];
/// The layout chosen for a part: "crimson", "tempest" or "" for its ordinary one. Quick Settings have "square" too, and Home
/// "stillwater" and "icons" (still.rs).
pub fn layout_of<'a>(cfg: &'a Value, part: &str) -> &'a str {
    strv(&cfg["layouts"][if part == "plex" { "pc" } else { part }])
}
pub fn crimson(cfg: &Value, part: &str) -> bool {
    layout_of(cfg, part) == "crimson"
}
/// The first Blue Crimson layouts of Home, Quick Settings, the input picker and Recently opened.
pub fn tempest(cfg: &Value, part: &str) -> bool {
    layout_of(cfg, part) == "tempest"
}
/// The theme in these settings; Default stands for the one it was saved from.
pub fn theme(cfg: &Value) -> &str {
    match strv(&cfg["overallTheme"]) {
        "mylook" => strv(&cfg["mylookBase"]),
        // The Dynamic Default is a set of layouts and themes over Scarlet's own glass.
        "dynamic" => "aurora",
        theme => theme,
    }
}
/// Blue Crimson brings its own colours and light.
pub fn skinned(cfg: &Value) -> bool {
    theme(cfg) == "crimson"
}
/// The settings as one part of Scarlet sees them: with the theme chosen for it (dress keeps them ready).
pub fn look<'a>(d: &'a Data, part: &str) -> &'a Value {
    let key = match part {
        "home" => "look-home",
        "quick" => "look-quick",
        "picker" => "look-picker",
        "recents" => "look-recents",
        "tv" => "look-tv",
        "anime" => "look-anime",
        "pc" | "plex" => "look-pc",
        _ => "look-settings",
    };
    d.get(key).unwrap_or_else(|| get(d, "settings"))
}
/// Prepares `look` after every change of the settings, so nothing is worked out while a frame is drawn.
pub fn dress(d: &mut Data) {
    for (part, _) in PARTS {
        let cfg = get(d, "settings");
        let own = strv(&cfg["themes"][part]);
        let dressed = (!own.is_empty() && own != strv(&cfg["overallTheme"])).then(|| {
            let mut own_cfg = cfg.clone();
            own_cfg["overallTheme"] = json!(own);
            own_cfg
        });
        let key = format!("look-{part}");
        match dressed {
            Some(v) => d.insert(key, v),
            None => d.remove(&key),
        };
    }
}
/// The layout of a catalog's first page.
pub fn catalog_layout(d: &Data, p: Page) -> &str {
    if crimson(get(d, "settings"), p.kind()) {
        "Blue Crimson"
    } else {
        strv(&catalog_prefs(d, p)["layout"])
    }
}
/// Midnight and Black: opaque plates instead of glass. Black has Midnight's shapes in colours of its own.
pub fn midnight(cfg: &Value) -> bool {
    matches!(theme(cfg), "midnight" | "black")
}
pub fn black(cfg: &Value) -> bool {
    theme(cfg) == "black"
}
/// "Square corners": a switch of its own for each part, whatever its layout is.
pub fn square(cfg: &Value, part: &str) -> bool {
    cfg["squares"][if part == "plex" { "pc" } else { part }] == true
}
pub fn glass_layout(cfg: &Value) -> bool {
    matches!(theme(cfg), "glass" | "crimson") || cfg["theme"] != "classic"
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
pub const GREEN: [f32; 4] = [0.333, 0.839, 0.541, 1.];
pub const RED: [f32; 4] = [0.953, 0.42, 0.455, 1.];
pub const GREY: [f32; 4] = [0.62, 0.62, 0.64, 1.];
fn input_state(v: &Value) -> &str {
    match strv(&v["deviceState"]) {
        "" if v["connected"] == false => "unplugged",
        "" if v["signalActive"] == false => "no-signal",
        "" if v["connected"] == true => "on",
        other => other,
    }
}
/// The HDMI inputs, and whether Home shows them: all but HDMI 4, until the viewer chooses.
pub const PORTS: [&str; 4] = ["com.webos.app.hdmi1", "com.webos.app.hdmi2", "com.webos.app.hdmi3", "com.webos.app.hdmi4"];
pub fn port_on_home(cfg: &Value, id: &str) -> bool {
    cfg["homeInputs"][id].as_bool().unwrap_or(id != PORTS[3])
}
/// Whether the picker has an input that Home does not show, as HDMI 4 from the beginning.
pub fn only_in_picker(data: &Data) -> bool {
    let cfg = get(data, "settings");
    list(&get(data, "inputs")["inputs"]).iter().any(|v| {
        let id = strv(&v["id"]);
        PORTS.contains(&id) && v["hidden"] != true && !port_on_home(cfg, id) && !matches!(input_state(v), "off" | "unplugged" | "no-signal")
    })
}
/// The input on the screen: what the TV said last, or what the service knows.
pub fn port_here(data: &Data) -> u64 {
    let app = strv(&get(data, "signal")["app"]);
    let app = if app.is_empty() { strv(&get(data, "inputs")["current"]) } else { app };
    PORTS.iter().position(|p| *p == app).map_or(0, |i| i as u64 + 1)
}
/// The tabs above the tiles of Quick Settings: every input something is plugged into, on or off, in the viewer's order.
pub fn tabs(data: &Data) -> Vec<Tile> {
    if get(data, "settings")["hdmiTabs"] == false {
        return vec![];
    }
    let all = list(&get(data, "inputs")["inputs"]);
    every_port(data)
        .into_iter()
        .filter(|t| {
            let Launch(id) = &t.action else { return false };
            all.iter().find(|v| v["id"] == id.as_str()).is_some_and(|v| v["tab"] != false && v["connected"] == true && input_state(v) != "unplugged")
        })
        .collect()
}
/// All four, with "HDMI 1 · On".
pub fn every_port(data: &Data) -> Vec<Tile> {
    let all = list(&get(data, "inputs")["inputs"]);
    inputs(data, false)
        .into_iter()
        .map(|mut t| {
            let Launch(id) = &t.action else { return t };
            let v = all.iter().find(|v| v["id"] == id.as_str()).unwrap_or(&Value::Null);
            let state = match input_state(v) { "on" => "On", "idle" => "Idle", "off" | "no-signal" => "Off", "unplugged" => "Not connected", _ => "No answer" };
            t.about = format!("{} · {state}", t.note);
            t
        })
        .collect()
}
fn inputs(data: &Data, home: bool) -> Vec<Tile> {
    let state = get(data, "inputs");
    let cfg = get(data, "settings");
    let mut ports: Vec<&Value> = list(&state["inputs"]).iter().collect();
    ports.sort_by_key(|v| place(cfg, "inputs", strv(&v["id"]).trim_start_matches("com.webos.app.")));
    ports
        .into_iter()
        .filter(|v| {
            let id = strv(&v["id"]);
            PORTS.contains(&id) && (!home || port_on_home(cfg, id))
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
            let name = crate::marks::name(v);
            // A picture of the owner's own stands for its device, unless a logo was chosen for this very input.
            let chosen = [&v["logo"], &v["symbol"]].iter().any(|l| !matches!(strv(l), "" | "auto"));
            let src = if chosen {
                ""
            } else if kind == "tv" && strv(&state["logos"][kind]).is_empty() {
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
            t.glyph = crate::marks::symbol(v, cfg);
            t.logo = crate::marks::logo(v, cfg);
            // Off is red or grey, as the viewer chose; until the TV has said something it is the other one.
            let (off, wait) = if cfg["hdmiOff"] == "grey" { (GREY, RED) } else { (RED, GREY) };
            let color = match input_state(v) {
                "off" | "no-signal" | "unplugged" => off,
                "on" | "idle" => GREEN,
                _ => {
                    t.waits = true;
                    wait
                }
            };
            if home && cfg["hdmiMark"] == "button" { t.face = Some(color) } else { t.dot = Some(color) }
            t
        })
        .collect()
}
/// The arrow back to Home in the header of the pages (Launcher settings > Header). Without it Home, pressed on the page's own Home, leads there.
pub fn arrow_on(cfg: &Value) -> bool {
    #[cfg(feature = "diagnostics")]
    if cfg["headerArrow"].is_null() && WITH_ARROW.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    cfg["headerArrow"] == true
}
/// The checks from before 2026-12-25 count the places of the header with the arrow in it.
#[cfg(feature = "diagnostics")]
pub static WITH_ARROW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Whether this header starts with it.
pub fn arrow(row: &Row) -> bool {
    row.items.first().is_some_and(|t| t.glyph == "media-back")
}
fn catalog_header(data: &Data, page: Page, tab: Option<usize>) -> Row {
    let (prefs, layout) = (catalog_prefs(data, page), catalog_layout(data, page));
    let section = strv(&get(data, "browse")["section"]);
    let providers = page == Tv && !list(&get(data, "tv")["result"]["providers"]).is_empty();
    let icon = |name: &str, glyph: &'static str, a| {
        let mut t = Tile::new(name, a);
        t.glyph = glyph;
        t
    };
    let mut items = vec![
        icon("Back to Home", "media-back", Go(Home)),
        Tile::new("Home", Go(page)),
    ];
    if !arrow_on(get(data, "settings")) {
        items.remove(0);
    }
    for name in if page == Tv {
        ["Movies", "Shows", "Library"]
    } else {
        ["Discover", "Schedule", "Library"]
    } {
        if name == "Library" && page == Tv {
            if prefs["showAnime"] == true {
                items.push(Tile::new("Anime", Browse("Anime")))
            }
            if prefs["showLive"] != false {
                items.push(Tile::new("Live TV", Site("https://watched.cx/live".into())))
            }
        }
        items.push(Tile::new(name, Browse(name)));
    }
    if providers {
        items.push(Tile::new(
            "Services",
            Show(Options(crate::customize::Section::Providers)),
        ))
    }
    if matches!(
        section,
        "Search" | "Discover" | "Movies" | "Shows" | "Provider"
    ) {
        items.push(Tile::new(
            "Filters",
            Show(Options(crate::customize::Section::Filters)),
        ));
    }
    items.extend([
        icon("Search", "media-search", Show(Keyboard)),
        icon("Refresh catalog and episodes", "media-refresh", Retry),
        icon(
            "Settings",
            "media-settings",
            Submenu(page.kind()),
        ),
    ]);
    if section.is_empty() {
        let labels: &[&str] = match (layout, page) {
            ("Gallery", Tv) => &["Featured", "TV shows", "Movies", "Top rated"],
            ("Gallery", _) => &["Trending", "Latest episodes", "New arrivals", "Coming soon"],
            ("Prime Video", Tv) => &[
                "For you",
                "TV series",
                "Movies",
                "Top rated",
                "New releases",
            ],
            ("Prime Video", _) => &[
                "For you",
                "TV series",
                "Movies",
                "English dub",
                "New releases",
            ],
            _ => &[],
        };
        for (i, label) in labels.iter().enumerate() {
            let gallery = layout == "Gallery";
            let own = if gallery && page == Anime { shelves::label(data, GALLERY[i], label) } else { Some((*label).into()) };
            let Some(label) = own else { continue };
            let mut t = Tile::new(&label, Channel(i));
            t.checked = if gallery { tab == Some(i) } else { i == 0 };
            items.push(t)
        }
    }
    let mut header = Row::new("Catalog", items);
    header.at = header
        .items
        .iter()
        .position(|t| t.title == section)
        .unwrap_or(usize::from(arrow(&header)));
    header.items[header.at].checked = true;
    header
}
/// "2026-03-14" as "Mar 14, 2026", as on Aurora's title page.
pub fn short_date(text: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut parts = text.get(..10).unwrap_or("").split('-').map(|p| p.parse::<usize>().ok());
    match (parts.next().flatten(), parts.next().flatten(), parts.next().flatten()) {
        (Some(y), Some(m @ 1..=12), Some(d @ 1..=31)) => format!("{} {d}, {y}", MONTHS[m - 1]),
        _ => text.into(),
    }
}
pub fn synopsis(text: &str) -> String {
    let mut tag = false;
    let mut space = false;
    let mut out = String::with_capacity(text.len().min(512));
    for c in text.chars().take(500) {
        if c == '<' {
            tag = true;
            space = true;
        }
        if tag {
            if c == '>' {
                tag = false;
            }
        } else if c.is_whitespace() {
            space = true;
        } else {
            if space && !out.is_empty() {
                out.push(' ');
            }
            space = false;
            out.push(c)
        }
    }
    if !out.contains('&') {
        return out;
    }
    out.replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
/// What the four words of Gallery show.
const GALLERY: [&str; 4] = ["trending", "latest_aired", "new_on_site", "upcoming"];
/// The word that is on. One whose row is off leaves it to the first that is there.
fn gallery_tab(data: &Data, page: Page) -> Option<usize> {
    let there = |i: &usize| page != Anime || shelves::label(data, GALLERY[*i], "").is_some();
    Some(get(data, "gallery-tab").as_u64().unwrap_or(0) as usize).filter(|i| *i < 4 && there(i)).or_else(|| (0..4).find(there))
}
fn catalog_slice(prefs: &Value, rows: &mut Vec<Row>, page: Page, title: &str, values: &[Value]) {
    let wide = matches!(
        title,
        "Continue watching"
            | "Up next"
            | "New since your last visit"
            | "New releases"
            | "Latest episodes"
            | "Top shows this week"
            | "Top picks"
            | "Popular series"
            | "Up next · Shows"
            | "Up next · Latest episodes"
    ) && !matches!(strv(&prefs["layout"]), "Gallery" | "Spotlight")
        && !(page == Anime && prefs["layout"] == "Blue Crimson");
    let items: Vec<_> = values.iter()
        .take(80)
        .filter_map(|v| {
            if page==Tv && prefs["showAnime"]!=true && v["anime"]==true{return None}
            let id = first(&[&v["key"], &v["anime_id"]]);
            let t = &v["title"];
            let preferred=match strv(&prefs["titles"]){"Original"=>&t["original"],"Romaji"=>&t["romaji"],"Native"=>&t["native"],_=>&t["english"]};let name = first(&[preferred,&t["english"], &t["romaji"], &t["original"], &t["native"], &v["english"],t]);
            if id.is_empty() || name.is_empty() {
                return None;
            }
            let art=first(&[&v["cover_image"]["extra_large"],&v["cover_image"]["large"],&v["cover"]]);
            let banner=first(&[&v["banner_image"],&v["banner"],&v["episode"]["thumbnail"]]);
            let thumbnail=first(&[&v["episode"]["thumbnail"],&v["banner_image"],&v["banner"]]);
            let picture=if wide && !thumbnail.is_empty(){thumbnail}else{art};
            let episode=v["n"].as_u64().or_else(||v["episode"]["episode_number"].as_u64());
            let mut meta=vec![];
            let slot=strv(&v["slot"]);
            let format=strv(&v["format"]);
            if !format.is_empty(){meta.push(format.to_owned())}
            if let Some(year)=year(&v["season_year"]){meta.push(year.to_string())}
            if page==Anime {if v["dubbed"]==true || v["dubbed"].as_u64().is_some_and(|n|n>0){meta.push("Sub + Dub".into())}else if v["subbed"]==true||v["subbed"].as_u64().is_some_and(|n|n>0){meta.push("Sub".into())}}else if let Some(score)=v["average_score"].as_f64().filter(|s|*s>0.){meta.push(format!("★ {:.1}",score/10.))}
            if !slot.is_empty(){meta=vec![slot.to_owned()]}
            if title=="Library" {
                if let Some(n)=v["episodeCount"].as_u64().filter(|n|*n>0){meta=vec![format!("{n} episodes")]}
                if page==Anime {if let Some(n)=v["subbed"].as_u64().filter(|n|*n>0){meta=vec![format!("E{n} available")]}}
            }
            let description=synopsis(strv(&v["description"]));
            let genres=list(&v["genres"]).iter().take(3).map(strv).filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" / ");
            let tag=if page==Tv{strv(&v["language"]).to_uppercase()}else if v["dubbed"]==true||v["dubbed"].as_u64().is_some_and(|n|n>0){"DUB".into()}else{String::new()};
            let mut tile=Tile::new(
                    name,
                    Detail(json!({"catalog":page.kind(),"initialId":id,"title":name,"cover":art,"number":episode,"targetEpisode":if page==Tv && title=="Schedule"{v["n"].clone()}else if page==Anime{v["episode"]["episode_number"].clone()}else{v["firstEp"].clone()},"season":v["season"],"format":format,"year":v["season_year"],"anime":v["anime"],"banner":banner.replace("/t/p/original/","/t/p/w1280/"),"description":description,"score":v["average_score"],"genres":genres,"tag":tag})),
                )
                .note(&meta.join("  ·  ")).art(&picture.replace("/t/p/original/", if wide{"/t/p/w780/"}else{"/t/p/w342/"}));
            if let (Some(time),Some(duration))=(v["time"].as_f64(),v["durationSec"].as_f64()){if duration>0.{tile.progress=(time/duration).clamp(0.,1.) as f32;}}
            if let Some(n)=episode.filter(|_|page!=Tv||format!="Movie"){
                tile.about=if page==Tv{format!("S{} E{n}",v["season"].as_u64().unwrap_or(1))}else{format!("EP {n}")}
            }
            Some(tile)
        })
        .collect();
    if !items.is_empty() {
        let mut row = Row::new(title, items);
        row.key = if wide {
            "wide"
        } else if title.starts_with("Top 10 ") {
            "ranked"
        } else {
            ""
        };
        rows.push(row)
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
/// A shelf's card width and height, distance between cards, space before a card (rank numerals) and height of the row.
pub fn rail(key: &str, layout: &str) -> [f32; 5] {
    match (key, layout) {
        ("ranked", "Blue Crimson") => [176., 264., 300., 104., 352.],
        ("wide", "Blue Crimson") => [384., 216., 408., 0., 378.],
        ("services", "Blue Crimson") => [204., 98., 219., 0., 132.],
        // Eight across the page, without a name above.
        ("list", "Blue Crimson") => [197., 295., 218.714, 0., 386.],
        (_, "Blue Crimson") => [176., 264., 196., 0., 426.],
        ("ranked", _) => [207.36, 289.92, 351., 120., 385.],
        ("wide", "Prime Video") => [422.4, 238.08, 445.056, 0., 403.],
        ("wide", "Apple TV") => [460.8, 259.2, 483.456, 0., 424.],
        ("wide", _) => [388.8, 218.496, 411.456, 0., 384.],
        ("services", _) => [204., 98., 219., 0., 134.],
        _ => [230.4, 337.92, 253.056, 0., 503.],
    }
}
pub const LAST_WATCHED: &str = "Last watched";
/// The title watched last. What the list does not keep of it (the text, the logo) comes from the titles of the page, or from the answer
/// the shell asked for ("hero-tv", "hero-anime").
fn last_watched(data: &Data, page: Page) -> Option<Tile> {
    let prefs = catalog_prefs(data, page);
    let home = &get(data, page.kind())["result"];
    let own = get(data, if page == Anime { "hero-anime" } else { "hero-tv" });
    let id = |v: &Value| first(&[&v["key"], &v["anime_id"]]).to_owned();
    let recent = list(&get(data, &format!("list-{}", page.kind()))["recent"]);
    shelves::seen(data, page, recent).iter().find_map(|v| {
        let key = id(v);
        let mut all = v.clone();
        let known = [own].into_iter().chain(list(&home["trending"])).chain(list(&home["rows"]).iter().flat_map(|r| list(&r["items"])));
        for other in known.filter(|o| !key.is_empty() && id(o) == key) {
            for k in ["description", "genres", "logo", "banner", "banner_image", "average_score", "language", "dubbed", "subbed"] {
                if all[k].is_null() || all[k] == "" {
                    all[k] = other[k].clone()
                }
            }
        }
        let mut found = Vec::new();
        catalog_slice(prefs, &mut found, page, "Featured", &[all.clone()]);
        let mut tile = found.pop()?.items.pop()?;
        if let Detail(item) = &mut tile.action {
            item["logo"] = all["logo"].clone();
            item["watchedAt"] = json!(tile.about)
        }
        if !tile.about.is_empty() {
            tile.note = if tile.note.is_empty() { tile.about.clone() } else { format!("{}  ·  {}", tile.about, tile.note) }
        }
        Some(tile)
    })
}
/// The hero of a catalog's first page: Watched's own ("featured"), or the one above the shelves of Cinema, Netflix, Prime
/// Video and Apple TV ("hero"). Play, My list, Details, then one mark per title; the last watched title stands alone.
pub fn featured(data: &Data, page: Page) -> Option<Row> {
    let prefs = catalog_prefs(data, page);
    let watched = page == Tv && matches!(catalog_layout(data, page), "Watched" | "");
    let trending = shelves::seen(data, page, list(&get(data, page.kind())["result"]["trending"]));
    if prefs["hero"] == "Last watched" {
        if let Some(play) = last_watched(data, page) {
            let mut row = Row::new(LAST_WATCHED, vec![play, Tile::new("My list", Featured(1)), Tile::new("Details", Featured(2))]);
            row.key = if watched { "featured" } else { "hero" };
            return Some(row);
        }
    }
    let mut found = Vec::new();
    catalog_slice(prefs, &mut found, page, "Featured", &trending);
    let mut picks = found.pop()?;
    // As many pictures as stay loaded: with more, every turn would fetch one again.
    picks.items.truncate(if watched { 6 } else { 5 });
    let index = get(data, "featured-index").as_u64().unwrap_or_default() as usize % picks.items.len();
    // Each mark knows the picture and the logo of its title: the next ones are fetched while this one stands.
    let pictures: Vec<[String; 2]> = picks.items.iter().map(|t| {
        let Detail(item) = &t.action else { return Default::default() };
        // Watched draws the title's logo instead of its name.
        let logo = trending.iter().find(|v| watched && v["key"] == item["initialId"]).map_or("", |v| strv(&v["logo"]));
        [strv(&item["banner"]).into(), logo.into()]
    }).collect();
    let mut play = picks.items.swap_remove(index);
    if let (true, Detail(item)) = (watched, &mut play.action) {
        item["logo"] = trending
            .iter()
            .find(|v| v["key"] == item["initialId"])
            .map(|v| v["logo"].clone())
            .unwrap_or_default();
    }
    let mut buttons = vec![
        play,
        Tile::new("My list", Featured(1)),
        Tile::new("Details", Featured(2)),
        Tile::new("Rotation", Featured(3)),
    ];
    if !watched {
        buttons.pop();
    }
    for n in 0..=picks.items.len() {
        let mut pip = Tile::new("Featured title", Featured(4 + n));
        pip.checked = n == index;
        [pip.about, pip.note] = pictures[n].clone();
        buttons.push(pip);
    }
    let mut row = Row::new("Featured", buttons);
    row.key = if watched { "featured" } else { "hero" };
    Some(row)
}
pub fn rows(data: &Data, page: Page) -> Vec<Row> {
    let cfg = get(data, "settings");
    let apps = get(data, "apps");
    let available = || {
        list(&apps["apps"]).iter().filter(|a| {
            let id = strv(&a["id"]);
            !helper(id) && (id != "com.webos.app.livetv" || cfg["blockLiveTv"] == false)
        })
    };
    let mut out = vec![if page.catalog() {
        catalog_header(data, page, gallery_tab(data, page))
    } else if page == Pc && dynamic(cfg) {
        crate::shell::pc::header(data)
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
                let grid: Vec<_> = tiles
                    .into_iter()
                    .map(|a| {
                        let mut tile = app(a);
                        tile.checked = has(&apps["dock"], strv(&a["id"]));
                        tile
                    })
                    .collect();
                // Beside the Quick Settings button.
                if hidden && get(data, "picking") != true {
                    let mut t = Tile::new("Hidden apps", HiddenApps);
                    t.glyph = "hidden";
                    let at = out[0].items.len() - 1;
                    out[0].items.insert(at, t)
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
            } else if glass_layout(look(data, "home")) {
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
            let own;
            let mut prefs = catalog_prefs(data, page);
            if crimson(cfg, page.kind()) {
                let mut changed = if prefs.is_object() { prefs.clone() } else { json!({}) };
                changed["layout"] = json!("Blue Crimson");
                own = changed;
                prefs = &own
            }
            let browse = get(data, "browse");
            if let Some(section) = browse["section"].as_str() {
                let key = if section == "Schedule" {
                    "items"
                } else {
                    "results"
                };
                let library = section == "Library";
                let saved = get(data, &format!("list-{}", page.kind()));
                let cards = if library {
                    list(&saved[strv(&browse["shelf"])])
                } else {
                    list(&browse["result"][key])
                };
                // Search still finds what is hidden.
                let kept;
                let cards = if section == "Search" { cards } else { kept = shelves::seen(data, page, cards); &kept[..] };
                let crimson = prefs["layout"] == "Blue Crimson";
                let across = if crimson && page == Tv { 8 } else { 7 };
                for group in cards.chunks(across) {
                    catalog_slice(prefs, &mut out, page, section, group);
                }
                if crimson {
                    for r in &mut out[1..] {
                        r.key = "list"
                    }
                }
                let mut actions = Vec::new();
                let offset = browse["offset"].as_u64().unwrap_or(0);
                if matches!(section, "Discover" | "Search") && offset > 0 {
                    actions.push(Tile::new("Previous", Browse("Previous")))
                }
                if matches!(section, "Discover" | "Search")
                    && !cards.is_empty()
                    && offset + (cards.len() as u64)
                        < browse["result"]["total"].as_u64().unwrap_or(0)
                {
                    actions.push(Tile::new("Next page", Browse("Next")))
                }
                if library {
                    if page == Tv {
                        actions.push(Tile::new("My schedule", Browse("Schedule")))
                    }
                    for (key, label) in [
                        ("items", "My list"),
                        ("recent", "Recently watched"),
                        ("releases", "New releases"),
                    ] {
                        if browse["shelf"] != key {
                            actions.push(Tile::new(label, Browse(label)))
                        }
                    }
                }
                if matches!(
                    section,
                    "Search" | "Discover" | "Movies" | "Shows" | "Provider" | "Anime"
                ) {
                    if out.len() > 1 {
                        actions.push(Tile::new("Surprise me", Surprise));
                    }
                    if browse["filters"].as_object().is_some_and(|v| !v.is_empty()) {
                        actions.push(Tile::new("Reset", ClearBrowse));
                    }
                }
                if section == "Search" {
                    actions.push(Tile::new("Edit search", Show(Keyboard)))
                }
                if section == "Provider" {
                    actions.push(Tile::new(
                        "Streaming services",
                        Show(Options(crate::customize::Section::Providers)),
                    ))
                } else if browse["failed"] == true || cards.is_empty() {
                    actions.push(Tile::new("Try again", Browse("Refresh")));
                } else if actions.is_empty() {
                    actions.push(Tile::new("Back to the top", Browse("Top")));
                }
                if library && saved.is_object() || !browse["result"].is_null() || browse["failed"] == true {
                    out.push(Row::new(
                        if cards.is_empty() {
                            "No titles available"
                        } else {
                            "More"
                        },
                        actions,
                    ));
                    if crimson {
                        out.last_mut().unwrap().key = "tools"
                    }
                }
                return out;
            }
            let d = &get(data, page.kind())["result"];
            let layout = strv(&prefs["layout"]);
            let tv = page == Tv;
            let saved = get(data, &format!("list-{}", page.kind()));
            if tv && matches!(layout, "Watched" | "") {
                out.extend(featured(data, page));
                let providers = list(&d["providers"])
                    .iter()
                    .filter(|v| {
                        !strv(&v["key"]).is_empty()
                            && (v["key"] != "crunchyroll" || prefs["showAnime"] == true)
                    })
                    .map(|v| {
                        let name = strv(&v["name"]);
                        Tile::new(name, Provider(strv(&v["key"]).into(), name.into()))
                            .art(strv(&v["logo"]))
                    })
                    .collect::<Vec<_>>();
                if !providers.is_empty() {
                    let mut row = Row::new("Streaming services", providers);
                    row.key = "services";
                    out.push(row);
                }
            }
            let (mut up_next, mut released) = (false, false);
            if !matches!(layout, "Gallery" | "Spotlight") {
                if !(tv && matches!(layout, "Watched" | "")) && (tv || layout != "Blue Crimson") {
                    out.extend(featured(data, page))
                }
                let continuing = shelves::seen(data, page, list(&saved["recent"]))
                    .iter()
                    .filter(|x| x["hideContinue"] != true)
                    .cloned()
                    .collect::<Vec<_>>();
                let before = out.len();
                catalog_slice(
                    prefs,
                    &mut out,
                    page,
                    if layout == "Apple TV" {
                        "Up next"
                    } else {
                        "Continue watching"
                    },
                    &continuing,
                );
                up_next = layout == "Apple TV" && out.len() > before;
                let before = out.len();
                match if page == Anime { shelves::slot(data, "releases") } else { Slot::Own } {
                    Slot::Own => catalog_slice(
                        prefs,
                        &mut out,
                        page,
                        if matches!(layout, "Netflix" | "Apple TV" | "Prime Video") {
                            "New releases"
                        } else {
                            "New since your last visit"
                        },
                        &shelves::seen(data, page, list(&saved["releases"])),
                    ),
                    Slot::Other(name, items) => catalog_slice(prefs, &mut out, page, &name, &shelves::seen(data, page, &items)),
                    Slot::Off => {}
                }
                released = out.len() > before;
            }
            if tv && matches!(layout, "Watched" | "" | "Blue Crimson") {
                for row in list(&d["rows"]).iter().take(32) {
                    catalog_slice(
                        prefs,
                        &mut out,
                        page,
                        strv(&row["title"]),
                        list(&row["items"]),
                    )
                }
                if out.len() > 1 {
                    return out;
                }
            }
            let latest = if tv {
                "Top shows this week"
            } else {
                "Latest episodes"
            };
            let upcoming = if tv { "Top rated" } else { "Coming soon" };
            let new = if tv {
                "Movies of the week"
            } else {
                "New arrivals"
            };
            let sections = match layout {
                "Netflix" => [
                    if tv {
                        ("new_on_site", "Top 10 movies this week")
                    } else {
                        ("trending", "Top 10 today")
                    },
                    ("new_on_site", "Just added"),
                    ("latest_aired", latest),
                    ("upcoming", if tv { upcoming } else { "Worth the wait" }),
                ],
                "Prime Video" => [
                    ("latest_aired", latest),
                    ("trending", "Popular series"),
                    ("new_on_site", "Recently added"),
                    ("upcoming", upcoming),
                ],
                "Apple TV" => [
                    (
                        "latest_aired",
                        if tv {
                            "Up next · Shows"
                        } else {
                            "Up next · Latest episodes"
                        },
                    ),
                    ("trending", "Top picks"),
                    ("new_on_site", if tv { new } else { "New series" }),
                    ("upcoming", upcoming),
                ],
                "Gallery" | "Spotlight" => [
                    ("trending", if tv { "Featured" } else { "Trending" }),
                    ("latest_aired", if tv { "TV shows" } else { latest }),
                    ("new_on_site", if tv { "Movies" } else { new }),
                    ("upcoming", upcoming),
                ],
                _ => [
                    ("latest_aired", latest),
                    ("trending", "Trending now"),
                    ("new_on_site", new),
                    ("upcoming", upcoming),
                ],
            };
            let releases = if (layout == "Netflix" || (layout == "Apple TV" && !up_next))
                && released
            {
                out.pop()
            } else {
                None
            };
            let mut releases = releases;
            for (index, (field, label)) in sections.into_iter().enumerate() {
                if index == 1 {
                    if let Some(r) = releases.take() {
                        out.push(r)
                    }
                }
                if layout == "Gallery" && Some(index) != gallery_tab(data, page) {
                    continue;
                }
                let slot = if page == Anime { shelves::slot(data, field) } else { Slot::Own };
                // Up next stands for the first row, unless the viewer put something else there.
                if up_next && index == 0 && !matches!(slot, Slot::Other(..)) {
                    continue;
                }
                let (name, items);
                let (own, label) = match slot {
                    Slot::Off => continue,
                    Slot::Own => (list(&d[field]), label),
                    Slot::Other(n, v) => {
                        (name, items) = (n, v);
                        (&items[..], &name[..])
                    }
                };
                let kept = shelves::seen(data, page, own);
                let mut values = &kept[..];
                let fallback;
                if tv && field != "trending" && values.is_empty() {
                    let (label, format) = match field {
                        "latest_aired" => ("shows of the week", "Series"),
                        "new_on_site" => ("movies of the week", "Movie"),
                        _ => ("top rated", ""),
                    };
                    let rows = list(&d["rows"]);
                    if let Some(row) = rows.iter().find(|row| {
                        let title = strv(&row["title"]).to_lowercase();
                        if format.is_empty() {
                            title == label
                        } else {
                            title.contains(label)
                        }
                    }) {
                        values = list(&row["items"])
                    }
                    if values.is_empty() && !format.is_empty() {
                        fallback = rows
                            .iter()
                            .flat_map(|row| list(&row["items"]))
                            .filter(|v| v["format"] == format)
                            .take(80)
                            .cloned()
                            .collect::<Vec<_>>();
                        values = &fallback;
                    }
                }
                let cols = match layout {
                    "Gallery" => 7,
                    "Spotlight" => 1,
                    _ => 80,
                };
                let values = if label.starts_with("Top 10 ") {
                    &values[..values.len().min(10)]
                } else {
                    values
                };
                for chunk in values.chunks(cols).take(if cols == 80 { 1 } else { 80 }) {
                    catalog_slice(prefs, &mut out, page, label, chunk)
                }
            }
        }
    }
    out
}
pub fn panels(data: &Data, p: Panel) -> Vec<Row> {
    match p {
        Options(section) => vec![crate::customize::options(data, section)],
        Episodes => episode_menu(data),
        Keyboard => vec![crate::shell::search::keyboard(data)],
        Article => vec![crate::shell::catalog_settings::article(data)],
        Recent => {
            let apps = list(&get(data, "apps")["apps"]);
            let ports = inputs(data, false);
            let items = list(&get(data, "recent")["recent"])
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| {
                    !matches!(
                        *id,
                        "" | "com.aurora.scarlet" | "com.aurora.scarlet.player" | "com.aurora.launcher" | "com.aurora.cc"
                    )
                })
                .take(7)
                .map(|id| {
                    // A submenu goes by its own name, whatever app shows it.
                    if let Some((_, name)) = id.strip_prefix("menu:").and_then(|m| TABS.iter().find(|t| t.0 == m)) {
                        let mut t = Tile::new(name, Launch(id.into()));
                        t.glyph = match *name {
                            "PC" => "plex",
                            "TV" => "picture",
                            _ => "play",
                        };
                        return t;
                    }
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
        Hdmi => vec![Row::new("", vec![])],
        Inputs | ManageInputs => {
            let manage = p == ManageInputs;
            let cfg = get(data, "settings");
            let mut entries = vec![];
            // The picker can have an order of its own (Launcher settings > HDMI inputs > Input picker); until then it is that of Home.
            let mut all = inputs(data, false);
            all.sort_by_key(|t| if let Launch(id) = &t.action { place(cfg, "picker-order", id.trim_start_matches("com.webos.app.")) } else { usize::MAX });
            for mut tile in all {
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
                let off = matches!(state, "off" | "no-signal");
                if !manage && (v["hidden"] == true || state == "unplugged" || off && cfg["pickerOff"] != true) {
                    continue;
                }
                tile.dim = off && !manage;
                if tile.title != tile.note {
                    tile.title = format!("{} · {}", tile.note, tile.title);
                }
                tile.note = if manage {
                    let hidden = v["hidden"] == true;
                    tile.action = Visibility(id.clone(), !hidden);
                    if hidden {
                        "Hidden"
                    } else {
                        "Shown"
                    }
                } else {
                    match state {
                        "on" => "On",
                        "idle" => "Idle",
                        "off" | "no-signal" => "Off",
                        _ => "No answer",
                    }
                }
                .into();
                entries.push(tile);
            }
            if !manage {
                // Those that are off come last.
                entries.sort_by_key(|t| t.dim);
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

pub fn episode_layout(d: &Data, p: Page) -> &str {
    if p == Pc {
        return crate::shell::pc::episode_view(d);
    }
    match strv(&catalog_prefs(d, p)["episodeLayout"]) {
        "" if p == Anime => "Title page",
        "" => "Watched",
        v => v,
    }
}
pub fn episode_columns(layout: &str) -> usize {
    match layout {
        "Grid" | "Watched" | "Title page" => 6,
        "Thumbnails" => 4,
        "Classic" => 2,
        _ => 1,
    }
}
/// Play on a title page.
pub fn plays(t: &Tile) -> bool {
    matches!(t.action, PlayTitle(_)) || t.id == "play"
}
/// The buttons under the title come first, then the episodes.
pub fn episode_start(r: &Row) -> usize {
    r.items
        .iter()
        .position(|t| {
            matches!(&t.action, Open(v) if v["episode"].is_u64() && v["detailsOnly"] != true) || matches!(t.action, PcTitle(_)) && !plays(t)
        })
        .unwrap_or(r.items.len())
}
pub fn rating_key(d: &Data, n: Option<u64>) -> String {
    let id = strv(&get(d, "selection")["initialId"]);
    if get(d, "selection")["catalog"] == "anime" {
        return n.map_or_else(|| id.to_owned(), |n| format!("{id}:e{n}"));
    }
    let season = get(d, "detail")["result"]["title"]["season"]
        .as_u64()
        .unwrap_or(1);
    n.map_or_else(|| id.to_owned(), |n| format!("{id}:s{season}e{n}"))
}
fn episode_menu(d: &Data) -> Vec<Row> {
    let item = get(d, "selection");
    if item["catalog"] == "pc" {
        return vec![crate::shell::pc::title_page(d)];
    }
    let details = &get(d, "detail")["result"];
    let mut route = json!({"catalog":item["catalog"],"initialId":item["initialId"]});
    let season = &details["title"]["season"];
    let target = item["targetEpisode"]
        .as_u64()
        .filter(|_| season.is_null() || item["season"].is_null() || item["season"] == *season);
    let mut options = vec![];
    if details.is_null() {
        // Holds Play's place until the details arrive; pressed early, it plays as soon as they do.
        options.push(Tile::new("Play", PlayTitle(Value::Null)))
    }
    let saved = get(d, &format!("list-{}", strv(&item["catalog"])));
    if saved["ready"] == true {
        let on = list(&saved["items"])
            .iter()
            .any(|t| t["key"] == item["initialId"] || t["anime_id"] == item["initialId"]);
        options.push(Tile::new(
            if on {
                "Remove from My list"
            } else {
                "Add to My list"
            },
            ToggleList,
        ))
    }
    if list(&saved["recent"])
        .iter()
        .any(|x| x["key"] == item["initialId"] || x["anime_id"] == item["initialId"])
    {
        options.push(Tile::new(
            "Remove from continue watching/recently watched",
            RemoveRecent,
        ))
    }
    if saved["ratings"].is_object() {
        let id = strv(&item["initialId"]);
        let score = saved["ratings"][id].as_u64().unwrap_or(0);
        let status = if saved["watchedTitles"][id].is_number() {
            "Watched"
        } else {
            "Mark as watched"
        };
        let note = if score == 0 {
            status.into()
        } else {
            format!("{score}/10 · {status}")
        };
        options.push(
            Tile::new(
                "Your rating",
                Show(Options(crate::customize::Section::Rate(None))),
            )
            .note(&note),
        );
    }
    if list(&details["seasons"]).len() > 1 {
        options.push(Tile::new("Season", Adjust("season")).note(&season.to_string()))
    } else if anime_seasons(d).len() > 1 {
        options.push(Tile::new("Seasons", Show(Options(crate::customize::Section::Seasons))))
    }
    let progress = list(&saved["recent"]).iter().find(|x| {
        (x["key"] == item["initialId"] || x["anime_id"] == item["initialId"])
            && (season.is_null() || x["season"].is_null() || x["season"] == *season)
    });
    route["season"] = season.clone();
    let controls = options.len();
    let layout = episode_layout(d, if item["catalog"] == "anime" { Anime } else { Tv });
    let stills = !matches!(layout, "Classic" | "List" | "Grid");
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
        let when = short_date(strv(&e["date"]));
        let when = when.as_str();
        let minutes = e["runtime"].as_u64().unwrap_or(0);
        let length = format!("{minutes} min");
        let short = if stills { when } else { "" };
        let note = if item["catalog"] == "anime" {
            let dub =
                e["d"] == true && (catalog_prefs(d, Anime)["lang"] != "sub" || e["s"] != true);
            match (e["filler"] == true, dub, e["s"] == true) {
                (true, true, _) => "Filler · Dub",
                (true, false, true) => "Filler · Sub",
                (true, _, _) => "Filler",
                (_, true, _) => "Dub",
                (_, false, true) => "Sub",
                _ if stills => "",
                _ => when,
            }
        } else if stills {
            ""
        } else if minutes > 0 {
            // Aurora's plain rows show the length, and the date only when it is unknown.
            length.as_str()
        } else {
            when
        };
        let note = [short, note]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("  ·  ");
        let mut tile = Tile::new(&title, Open(route.clone()))
            .art(&strv(&e["still"]).replace("/t/p/original/", "/t/p/w342/"))
            .note(&note);
        if saved["ratings"].is_object() {
            let key = rating_key(d, Some(n));
            if let Some(score) = saved["ratings"][&key].as_u64() {
                tile = tile.note(&format!("★ {score}/10  {note}"));
            }
        }
        tile.about = format!("EP {n}");
        tile.checked = saved["watchedTitles"][strv(&item["initialId"])].is_number();
        if let Some(p) = progress.filter(|v| v["n"] == n) {
            let duration = p["durationSec"].as_f64().unwrap_or(0.);
            if duration > 0. {
                tile.progress = (p["time"].as_f64().unwrap_or(0.) / duration).clamp(0., 1.) as f32;
            }
        }
        options.push(tile)
    }
    if options.len() > controls {
        let last = progress.and_then(|p| p["n"].as_u64());
        // An episode watched to the end hands over to the one after it.
        let done = progress.is_some_and(|p| {
            let all = p["durationSec"].as_f64().unwrap_or(0.);
            all > 0. && p["time"].as_f64().unwrap_or(0.) >= all - 20.
        });
        let after = last.filter(|_| done).and_then(|n| {
            options[controls..]
                .iter()
                .filter_map(|t| match &t.action {
                    Open(r) => r["episode"].as_u64().filter(|e| *e > n),
                    _ => None,
                })
                .min()
        });
        let resume = after.or(last);
        let saved = options[controls..]
            .iter()
            .find(|t| matches!(&t.action,Open(r) if r["episode"].as_u64()==target.or(resume)));
        let selected = saved.unwrap_or(&options[controls]);
        if let Open(route) = &selected.action {
            let label = if saved.is_some() && !done && last == route["episode"].as_u64() {
                "Resume"
            } else {
                "Play"
            };
            let movie = details["title"]["format"] == "Movie";
            let note = if movie {
                String::new()
            } else if let Some(season) = season.as_u64().filter(|_| item["catalog"] == "tv") {
                format!("S{season} E{}", route["episode"])
            } else {
                format!("Episode {}", route["episode"])
            };
            let mut play = Tile::new(label, PlayTitle(route.clone())).note(&note);
            play.about = format!("{label} {note}").trim().into();
            options.insert(0, play);
            if movie {
                // Play is the film; a list with one card would only repeat it.
                options.truncate(controls + 1)
            }
        }
    }
    let mut rows = vec![Row::new(strv(&item["title"]), options)];
    let anime = item["catalog"] == "anime";
    let meta = if anime {
        &details["anime"]
    } else {
        &details["title"]
    };
    if matches!(layout, "Watched" | "Title page") || meta["format"] == "Movie" {
        let cast = list(&meta["people"])
            .iter()
            .take(24)
            .filter_map(|person| {
                let name = person["name"].as_str().filter(|s| !s.is_empty())?;
                let role = strv(&person["role"]);
                let details = if role.is_empty() {
                    strv(&item["title"]).to_owned()
                } else {
                    format!("{} · {role}", strv(&item["title"]))
                };
                Some(
                    Tile::new(name, ReadPost(name.into(), details))
                        .art(strv(&person["photo"]))
                        .note(role),
                )
            })
            .collect::<Vec<_>>();
        if !cast.is_empty() {
            let mut row = Row::new("Cast", cast);
            row.key = "cast";
            rows.push(row);
        }
    }
    let page = if anime { Anime } else { Tv };
    catalog_slice(
        catalog_prefs(d, page),
        &mut rows,
        page,
        if anime {
            "Related titles"
        } else {
            "More like this"
        },
        list(&meta["relations"]),
    );
    rows
}
/// The seasons of an anime are titles of their own: the one before, this one and the one after, as its site names them.
pub fn anime_seasons(d: &Data) -> Vec<(Value, bool)> {
    let title = &get(d, "detail")["result"]["anime"];
    if title.is_null() || get(d, "selection")["catalog"] != "anime" {
        return vec![];
    }
    let of = |kind: &str| list(&title["relations"]).iter().filter(|r| r["relation_type"] == kind && r["anime_id"].is_string() && r["format"] != "MOVIE" && r["format"] != "MUSIC").map(|r| (r.clone(), false)).collect::<Vec<_>>();
    let mut all = of("PREQUEL");
    all.push((title.clone(), true));
    all.extend(of("SEQUEL"));
    all
}
/// A title's name in the language chosen for the Anime tab.
pub fn anime_name(d: &Data, v: &Value) -> String {
    let t = &v["title"];
    let wanted = if catalog_prefs(d, Anime)["titles"] == "Romaji" { &t["romaji"] } else { &t["english"] };
    [wanted, &t["english"], &t["romaji"], &t["native"], t].into_iter().map(strv).find(|s| !s.is_empty()).unwrap_or("Title").to_owned()
}
