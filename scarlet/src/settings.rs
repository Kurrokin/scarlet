//! Launcher settings and TV settings: which pages there are, their rows, and what each row holds. Titles, lines and icons are
//! in assets/settings.json, found by the row's id. The order of pages and rows is the viewer's (hold OK).
use crate::customize::{shown, Section};
use crate::model::{
    get, layout_of, list, port_on_home, strv, theme,
    Action::{self, *},
    Data, Page,
    Panel::{self, *},
    Row, Tile, PARTS, PORTS, TABS,
};
use crate::shell::{privacy, tv_settings};
use serde_json::{json, Value};
use std::sync::OnceLock;

pub fn spec() -> &'static Value {
    static SETTINGS: OnceLock<Value> = OnceLock::new();
    SETTINGS.get_or_init(|| serde_json::from_str(include_str!("../assets/settings.json")).unwrap())
}
pub const LAUNCHER: [&str; 13] =
    ["themes", "layouts", "glass", "home", "quick", "inputs", "clock", "media", "recents", "saver", "privacy", "system", "power"];
pub const TELEVISION: [&str; 12] =
    ["picture", "motion", "sound", "network", "hdmi", "gaming", "care", "pointer", "access", "privacy", "lg", "power"];
/// Where the order of the categories is kept, beside the order of the rows of each page.
pub fn order_key(data: &Data, p: Panel) -> &'static str {
    match submenu(data) {
        _ if p == Television => "television",
        // Not the page's own name: that keeps the order of the rows in the list at the side.
        Some(("pc-tab", ..)) => "pc-pages",
        Some(("tv-tab", ..)) => "tv-pages",
        Some(_) => "anime-pages",
        None => "launcher",
    }
}
/// The settings of a submenu, in the same kind of pages as Launcher settings: where they belong, their name, their categories.
type Submenu = (&'static str, &'static str, &'static [&'static str]);
const SUBMENUS: [(&str, Submenu); 3] = [
    ("plex", ("pc-tab", "PC settings", &["pc-look", "pc-files"])),
    ("tv", ("tv-tab", "TV tab settings", &["tv-look", "tv-play", "tv-list", "tv-net"])),
    ("anime", ("anime-tab", "Anime settings", &["anime-look", "anime-rows", "anime-play", "anime-hidden", "anime-list", "anime-net"])),
];
/// The row for updates: what is known, and what a press does.
fn update(data: &Data) -> Tile {
    let u = get(data, "update");
    let new = strv(&u["latest"]);
    let own = env!("CARGO_PKG_VERSION");
    let here = format!("This is Scarlet {own}{}.", u["current"].as_str().map_or(String::new(), |v| format!(" with TV service {v}")));
    let look = format!("{}OK looks for a newer version on GitHub.", u["current"].as_str().map_or(String::new(), |v| format!("TV service {v}. ")));
    let (note, about) = match strv(&u["phase"]) {
        "downloading" => ("Loading…".to_owned(), "The new version comes from GitHub.".to_owned()),
        "installing" => ("Installing…".to_owned(), "It takes a few minutes. Home opens again by itself.".to_owned()),
        "checking" => ("Looking…".to_owned(), here),
        "error" => ("Not done".to_owned(), format!("{}. {here}", strv(&u["error"]))),
        _ if u["available"] == true => ("New version".to_owned(), format!("Service {new} is there. {here} A press installs the new one.")),
        "ready" | "complete" => (format!("{own} · up to date"), look),
        _ => (own.to_owned(), look),
    };
    let mut t = row("update", Update).note(&note);
    t.about = about;
    t
}
/// Which submenu's settings are open instead of the launcher's.
fn submenu(data: &Data) -> Option<Submenu> {
    let kind = get(data, "settings-of").as_str()?;
    SUBMENUS.iter().find(|s| s.0 == kind).map(|s| s.1)
}
/// The name over the categories.
pub fn name(data: &Data, p: Panel) -> &'static str {
    if p == Television { "TV settings" } else { submenu(data).map_or("Launcher settings", |s| s.1) }
}
/// The page of a submenu as a list at the side, when the viewer chose that.
pub fn at_the_side(data: &Data, kind: &str) -> Option<&'static str> {
    SUBMENUS.iter().find(|s| s.0 == kind && get(data, "settings")["submenuSettings"] == "list").map(|s| s.1.0)
}
/// Where a category's rows come from, and under which name their order is kept: the TV's own Power page has its standby settings
/// too, and an order of its own.
pub fn rows_of(p: Panel, id: &'static str) -> &'static str {
    if p == Television && id == "power" { "standby" } else { id }
}
pub fn group(p: Panel) -> &'static str {
    if p == Television { "tv" } else { "launcher" }
}
pub fn design(data: &Data, p: Panel) -> &str {
    let cfg = get(data, "settings");
    if p != Television && submenu(data).is_some() {
        let v = strv(&cfg["submenuSettings"]);
        if spec()["designs"][v].is_string() {
            return v;
        }
        // As in Dynamic Default, whatever Launcher settings look like.
        if v != "launcher" {
            let look = &dynamic_default()["look"];
            return if look["layouts"]["settings"] == "crimson" { "columns" } else { strv(&look["settingsDesign"]) };
        }
    }
    if crate::model::crimson(cfg, "settings") {
        return "columns";
    }
    let v = strv(&cfg["settingsDesign"]);
    if spec()["designs"][v].is_string() { v } else { "split" }
}
/// The Dynamic Default as the service has it: what a new installation starts with.
pub fn dynamic_default() -> &'static Value {
    static FILE: OnceLock<Value> = OnceLock::new();
    FILE.get_or_init(|| serde_json::from_str(include_str!("../../tv/dynamic-default.json")).unwrap())
}
type Choices = Vec<(&'static str, &'static str)>;
const THEMES: [(&str, &str); 7] = [("dynamic", "Dynamic Default"), ("aurora", "Scarlet"), ("glass", "Liquid Glass"), ("midnight", "Midnight"), ("black", "Black"), ("crimson", "Blue Crimson"), ("mylook", "Default")];
const CATALOGS: [(&str, &str); 6] =
    [("Cinema", "Cinema"), ("Gallery", "Gallery"), ("Spotlight", "Spotlight"), ("Netflix", "Netflix"), ("Prime Video", "Prime Video"), ("Apple TV", "Apple TV")];
/// The values a setting takes, as stored and as shown.
pub fn choices(key: &str, cfg: &Value) -> Choices {
    let themes = || THEMES.into_iter().filter(|t| t.0 != "mylook" || cfg["mylookBase"].is_string());
    let own = |first: &[(&'static str, &'static str)], tempest: bool| {
        let mut v = first.to_vec();
        v.push(("crimson", "Blue Crimson"));
        if tempest {
            v.push(("tempest", "Tempest"))
        }
        v
    };
    match key {
        "overallTheme" => themes().collect(),
        // Scarlet and Liquid Glass differ in the catalogues only: elsewhere the twin of the overall theme would change nothing.
        k if k.starts_with("themes.") => {
            let part = &k[7..];
            let base = theme(cfg);
            let twin = if base == "glass" { "aurora" } else { "glass" };
            let both = matches!(part, "tv" | "anime") || cfg["themes"][part] == twin;
            std::iter::once(("", "Same as overall")).chain(themes().filter(|t| t.0 != "dynamic" && (both || t.0 != twin))).collect()
        }
        // Square corners go with every layout: chosen here they stay with the one in use.
        k if k.starts_with("layouts.") && k != "layouts.all" && !k.ends_with('!') => {
            let mut v = choices(plain_key(k), cfg);
            v.push(("square", "Square corners"));
            v
        }
        "layouts.all" => own(&[("dynamic", "Dynamic Default"), ("", "Standard"), ("square", "Square corners")], true),
        "layouts.home!" => {
            let mut v = own(&[("classic", "Classic"), ("glass", "Glass")], true);
            v.extend([("stillwater", "Stillwater"), ("icons", "Icon inputs")]);
            v
        }
        "layouts.recents!" | "layouts.quick!" | "layouts.picker!" => own(&[("", "Standard")], true),
        "layouts.tv!" => own(&[&[("Watched", "Watched")], &CATALOGS[..]].concat(), false),
        "layouts.anime!" => own(&CATALOGS, false),
        "layouts.pc!" => own(
            &[("classic", "Classic"), ("aurora", "Scarlet Night"), ("native", "Native Stage"), ("cinema", "Home Theatre"), ("fusion", "Cinema Mix"), ("showcase", "Showcase")],
            false,
        ),
        "layouts.settings!" => own(&[("split", "Split view"), ("tiles", "Tiles"), ("sidebar", "Sidebar"), ("classic", "Classic")], false),
        "clockZone" | "ccClockZone" => {
            std::iter::once(("", "Off")).chain(list(&spec()["zones"]).iter().map(|z| (strv(&z[0]), strv(&z[1])))).collect()
        }
        "barSide" => vec![("right", "Right"), ("left", "Left")],
        k if k.starts_with("header.") => vec![("glass", "Glass header"), ("blend", "Blend")],
        "clockWeather" => vec![("off", "Off"), ("temp", "Temperature"), ("both", "Icon and temperature")],
        "glassTint" => vec![
            ("none", "None"),
            ("classic", "Classic"),
            ("blue", "Blue"),
            ("purple", "Purple"),
            ("pink", "Pink"),
            ("red", "Red"),
            ("orange", "Orange"),
            ("gold", "Gold"),
            ("green", "Green"),
            ("teal", "Teal"),
        ],
        "glassTintStrength" => vec![("light", "Light"), ("medium", "Medium"), ("strong", "Strong")],
        "screenGlass" | "glassClear" => vec![("0", "Off"), ("10", "10%"), ("30", "30%"), ("50", "50%"), ("100", "100%")],
        "pointerNav" => vec![("", "OK"), ("free", "The pointer alone")],
        "coloursShow" => vec![("", "Nothing"), ("own", "Their own function")],
        "hdmiButtons" => vec![("small", "Always small"), ("", "Dynamic"), ("open", "Always expanded")],
        "settingsGlass" => vec![("everywhere", "Everywhere"), ("apps", "Everywhere except HDMI"), ("hdmi", "HDMI and Home"), ("menus", "Home and submenus"), ("", "Home only")],
        "hdmiPlace" => vec![
            ("", "Above the dock"),
            ("dock-left", "Left of the dock"),
            ("dock-right", "Right of the dock"),
            ("clock-under", "Under the clock"),
            ("clock-beside", "Beside the clock"),
            ("button-under", "Under the Quick Settings button"),
            ("button-beside", "Beside the Quick Settings button"),
        ],
        "hdmiSide" => vec![("", "Left"), ("right", "Right")],
        "hdmiMark" => vec![("dot", "A dot"), ("button", "The whole button")],
        "submenuSettings" => vec![
            ("", "Dynamic Default"),
            ("split", "Split view"),
            ("tiles", "Tiles"),
            ("sidebar", "Sidebar"),
            ("classic", "Classic"),
            ("list", "List at the side"),
            ("launcher", "As Launcher settings"),
        ],
        "pcEpisodes" => vec![("side", "List at the side"), ("page", "Title page"), ("thumbs", "Thumbnails"), ("classic", "Classic"), ("list", "List"), ("grid", "Grid")],
        "hdmiOff" => vec![("red", "Red"), ("grey", "Grey")],
        "inputPickerSize" => vec![("small", "Small"), ("medium", "Medium"), ("large", "Large")],
        "tvTab" => vec![
            ("integrated", "Built in"),
            ("app", "ReWatched app"),
            ("browser", "Browser"),
            ("livetv", if cfg["blockLiveTv"] == false { "Live TV" } else { "Live TV · blocked on this TV" }),
        ],
        "animeTab" => vec![("integrated", "Built in"), ("app", "ReAnime app")],
        "port.hdmi1" | "port.hdmi2" | "port.hdmi3" | "port.hdmi4" => {
            vec![("auto", "Automatic"), ("ps5", "PS5"), ("switch", "Switch"), ("switch2", "Switch 2"), ("xbox", "Xbox"), ("appletv", "Apple TV"), ("pc", "PC"), ("streamer", "Streamer"), ("tv", "TV’s own icon"), ("hdmi", "HDMI")]
        }
        k if k.starts_with("logo.") => crate::marks::LOGOS.to_vec(),
        k if k.starts_with("symbol.") => crate::marks::SYMBOLS.to_vec(),
        "hdmiTabPress" => vec![("", "Opens its menu"), ("switch", "Switches to it")],
        "hdmiTabSize" => vec![("", "Slim"), ("medium", "Medium"), ("large", "Large"), ("full", "Full icon")],
        "hdmiTabLookSlim" | "hdmiTabLookMedium" | "hdmiTabLookLarge" | "hdmiTabLookFull" => vec![("", "Logo, and the name if it fits"), ("name", "With the input name"), ("plain", "Without the input name"), ("logo", "Logo only"), ("glass", "Logo fills the tab, glass"), ("fill", "Logo fills the tab, solid")],
        // There the names come and go with the size.
        "hdmiTabLookDynamic" => vec![("", "The chosen one shows its name"), ("plain", "Without the input name"), ("logo", "Logo only"), ("glass", "Logo fills the tab, glass"), ("fill", "Logo fills the tab, solid")],
        "hdmiMenuLayout" => vec![("original", "Original"), ("hybrid", "Hybrid"), ("", "Scarlet")],
        "hdmiMenuLook" => vec![("", "Same for all"), ("match", "Match the input"), ("each", "Each its own")],
        "hdmiMenuLight" => vec![("30", "30%"), ("50", "50%"), ("70", "70%"), ("85", "85%"), ("", "100%")],
        "brightStep" => vec![("1", "1"), ("2", "2"), ("", "5"), ("10", "10")],
        "quickSide" => vec![("", "Right"), ("left", "Left")],
        "quickArrow" => vec![("", "On"), ("hdmi", "Only in HDMI tabs"), ("off", "Off")],
        "quickSize" => vec![("1", SIZES[0].0), ("2", SIZES[1].0), ("3", SIZES[2].0), ("", SIZES[3].0), ("5", SIZES[4].0)],
        "quickSliderStyle" => vec![("", "Bar with a knob"), ("steps", "Rising steps"), ("beads", "Beads on a string")],
        "tvButton" => vec![("", "In Quick Settings"), ("page", "The full settings page")],
        "appleTile" => vec![("", "Black"), ("white", "White"), ("glass", "Glass")],
        "pcLogo" => vec![("", "Windows, blue"), ("windows4", "Windows, four colours"), ("pc", "PC"), ("desk", "Screen, keyboard and mouse")],
        "hdmiSymbols" => vec![("", "Logos of the devices"), ("earlier", "Earlier ones")],
        "fwSpeed" => vec![("off", "None, a black screen"), ("calm", "Calm, one at a time"), ("slow", "One at a time"), ("normal", "Normal"), ("lively", "Lively")],
        "idleSeconds" => vec![
            ("15", "15 seconds"),
            ("30", "30 seconds"),
            ("60", "1 minute"),
            ("120", "2 minutes"),
            ("300", "5 minutes"),
            ("600", "10 minutes"),
            ("1800", "30 minutes"),
            ("0", "Never"),
        ],
        "pausedIdleSeconds" => vec![
            ("15", "15 seconds"),
            ("30", "30 seconds"),
            ("60", "1 minute"),
            ("120", "2 minutes"),
            ("300", "5 minutes"),
            ("600", "10 minutes"),
            ("0", "Same as usual"),
        ],
        "rotate.minutes" => crate::customize::MINUTES.to_vec(),
        "rotate.category" => crate::model::FILTERS.map(|(id, name)| (id, if id == "favorites" { "Favourites" } else { name })).to_vec(),
        _ => vec![],
    }
}
/// The five sizes of Quick Settings, for lists and beside its bar.
pub const SIZES: [(&str, &str); 5] = [("Smallest", "Smallest"), ("Smaller", "Smaller"), ("Small", "Small"), ("Usual", "Usual"), ("Largest", "Largest")];
/// The key of a part's own layouts, without the square corners that go with all of them.
fn plain_key(k: &str) -> &'static str {
    match k {
        "layouts.home" => "layouts.home!",
        "layouts.quick" => "layouts.quick!",
        "layouts.picker" => "layouts.picker!",
        "layouts.recents" => "layouts.recents!",
        "layouts.tv" => "layouts.tv!",
        "layouts.anime" => "layouts.anime!",
        "layouts.pc" => "layouts.pc!",
        _ => "layouts.settings!",
    }
}
/// The ten sizes of YouTube's thumbnails (tv/youtube-page.js): a word and per cent of YouTube's own.
pub const THUMBS: [(&str, u8); 10] = [("Tiny", 50), ("Very small", 60), ("Very small", 65), ("Small", 70), ("Small", 75), ("Small", 80), ("Medium", 85), ("Medium", 90), ("Normal", 100), ("Large", 125)];
/// The one in use, 1 to 10, and its name.
pub fn thumbs(cfg: &Value) -> (usize, String) {
    let n = strv(&cfg["youtubeThumbs"]).parse().ok().filter(|n| (1..=10).contains(n)).unwrap_or(9);
    (n, thumb_name(n))
}
pub fn thumb_name(n: usize) -> String {
    let (word, share) = THUMBS[n - 1];
    format!("{word} · {share}%")
}
/// The value in use, as `choices` has it.
pub fn current(data: &Data, key: &str) -> String {
    let cfg = get(data, "settings");
    let own = |part: &str| layout_of(cfg, part);
    let or = |v: &Value, other: &str| v.as_u64().map(|n| n.to_string()).unwrap_or_else(|| v.as_str().filter(|s| !s.is_empty()).unwrap_or(other).to_owned());
    let prefs = |k: &str, other: &str| or(&cfg[k]["layout"], other);
    match key {
        "overallTheme" => or(&cfg[key], "aurora"),
        // Tempest has four parts, Blue Crimson all of them.
        "layouts.all" if PARTS.iter().all(|p| crate::model::square(cfg, p.0)) => "square".into(),
        k if k.starts_with("layouts.") && k != "layouts.all" && crate::model::square(cfg, &k[8..]) => "square".into(),
        "layouts.all" => match () {
            _ if PARTS.iter().any(|p| crate::model::square(cfg, p.0)) => "mixed",
            _ if PARTS.iter().all(|p| own(p.0) == "crimson") => "crimson",
            _ if PARTS.iter().all(|p| own(p.0) == strv(&dynamic_default()["look"]["layouts"][p.0])) => "dynamic",
            _ if PARTS[..4].iter().all(|p| own(p.0) == "tempest") => "tempest",
            _ if PARTS.iter().all(|p| own(p.0).is_empty()) => "",
            _ => "mixed",
        }
        .into(),
        "layouts.home" if own("home").is_empty() => if cfg["theme"] == "classic" { "classic" } else { "glass" }.into(),
        "layouts.tv" if own("tv").is_empty() => prefs("scarletTvPrefs", "Watched"),
        "layouts.anime" if own("anime").is_empty() => prefs("scarletAnimePrefs", "Cinema"),
        "layouts.pc" if own("pc").is_empty() => or(&cfg["pcTheme"], "classic"),
        "layouts.settings" if own("settings").is_empty() => or(&cfg["settingsDesign"], "split"),
        k if k.starts_with("layouts.") => own(&k[8..]).into(),
        k if k.starts_with("header.") => {
            let page = [("pc", Page::Pc), ("tv", Page::Tv), ("anime", Page::Anime)].into_iter().find(|p| p.0 == &k[7..]).map_or(Page::Home, |p| p.1);
            crate::model::header_mode(data, page).into()
        }
        k if k.starts_with("themes.") => strv(&cfg["themes"][&k[7..]]).into(),
        k if k.starts_with("port.") => {
            let id = format!("com.webos.app.{}", &k[5..]);
            or(list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == id.as_str()).map_or(&Value::Null, |v| &v["kind"]), "auto")
        }
        k if k.starts_with("logo.") || k.starts_with("symbol.") => {
            let (what, port) = k.split_once('.').unwrap_or(("", ""));
            let id = format!("com.webos.app.{port}");
            or(list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == id.as_str()).map_or(&Value::Null, |v| &v[what]), "auto")
        }
        k if k.starts_with("rotate.") => or(&get(data, "walls")["rotation"][&k[7..]], ""),
        "clockWeather" => or(&cfg[key], "off"),
        "barSide" => or(&cfg[key], "right"),
        "glassTint" => or(&cfg[key], "none"),
        "glassTintStrength" | "inputPickerSize" => or(&cfg[key], "medium"),
        "glassClear" => or(&cfg[key], "10"),
        "screenGlass" => or(&cfg[key], "30"),
        "hdmiMark" => or(&cfg[key], "dot"),
        "pcEpisodes" => or(&cfg[key], "side"),
        "hdmiOff" => or(&cfg[key], "red"),
        "tvTab" | "animeTab" => or(&cfg[key], "integrated"),
        "fwSpeed" => or(&cfg[key], "slow"),
        "idleSeconds" | "pausedIdleSeconds" => or(&cfg[key], "15"),
        _ => or(&cfg[key], ""),
    }
}
/// The value a setting starts with, for "Back to the default".
pub fn usual(key: &str) -> Option<&'static str> {
    Some(match key {
        "overallTheme" => "dynamic",
        "glassTint" => "none",
        "glassTintStrength" | "inputPickerSize" => "medium",
        "glassClear" => "10",
        "screenGlass" => "30",
        "hdmiMark" => "dot",
        "pcEpisodes" => "side",
        "hdmiTabPress" | "hdmiTabSize" | "hdmiTabLookSlim" | "hdmiTabLookMedium" | "hdmiTabLookLarge" | "hdmiTabLookFull" | "hdmiTabLookDynamic" | "hdmiMenuLayout" | "hdmiMenuLook" | "hdmiMenuLight" | "brightStep" | "quickSide" | "quickArrow" | "quickSize" | "quickSliderStyle" | "tvButton" | "appleTile" | "pcLogo" | "hdmiSymbols" => "",
        "submenuSettings" | "pointerNav" | "coloursShow" | "hdmiButtons" | "hdmiPlace" | "hdmiSide" | "settingsGlass" => "",
        "hdmiOff" => "red",
        "tvTab" | "animeTab" => "integrated",
        "fwSpeed" => "slow",
        "idleSeconds" | "pausedIdleSeconds" => "15",
        "clockWeather" => "off",
        "barSide" => "right",
        "header.anime" => "blend",
        k if k.starts_with("header.") => "glass",
        "layouts.home" => "glass",
        "layouts.tv" => "Watched",
        "layouts.anime" => "Cinema",
        "layouts.pc" => "classic",
        "layouts.settings" => "split",
        "clockZone" | "ccClockZone" => "",
        k if k.starts_with("themes.") || k.starts_with("layouts.") => "",
        _ => return None,
    })
}
pub fn label(data: &Data, key: &str) -> &'static str {
    let now = current(data, key);
    if now == "mixed" {
        return "Mixed";
    }
    choices(key, get(data, "settings")).into_iter().find(|(id, _)| *id == now).map_or("", |c| c.1)
}
/// A row by its id: title, line and icon come from the table.
pub fn row(id: &'static str, action: Action) -> Tile {
    let text = &spec()["rows"][id];
    let mut t = Tile::new(text[0].as_str().unwrap_or(id), action);
    t.id = id;
    t.about = strv(&text[1]).into();
    t.with = strv(&text[3]);
    t.glyph = match strv(&text[2]) {
        "" => "sliders",
        "dnd" => "moon",
        icon => icon,
    };
    t
}
fn switch(id: &'static str, on: bool, action: Action) -> Tile {
    let mut t = row(id, action);
    t.toggle = true;
    t.checked = on;
    t
}
fn pick(data: &Data, id: &'static str) -> Tile {
    row(id, Choice(id)).note(label(data, id))
}
/// On a tab's own page a row says what it sets; the lists of all layouts and themes name the tab instead.
pub fn named(mut t: Tile, title: &str) -> Tile {
    t.title = title.into();
    t
}
fn page(id: &'static str, sub: &'static str) -> Tile {
    row(id, Sub(sub)).note("›")
}
fn open(id: &'static str, section: Section) -> Tile {
    row(id, Show(Options(section))).note("›")
}
/// Stays in its place, faint, and says why it does nothing now.
pub(crate) fn faint(mut t: Tile, off: bool, why: &str) -> Tile {
    if off {
        t.action = Say(why.into());
        t.does = std::mem::replace(&mut t.about, why.into());
        t.dim = true
    }
    t
}
/// The rows of the TV's own settings, in Scarlet's order; what this TV lacks is left out.
fn television(data: &Data, ids: &[&'static str]) -> Vec<Tile> {
    match tv_settings::waiting(data) {
        Some(t) => vec![t],
        None => ids.iter().filter_map(|id| tv_settings::tile(data, id)).collect(),
    }
}
fn feature(data: &Data, id: &'static str) -> Tile {
    let state = &get(data, "features")[&id[8..]];
    let t = switch(id, state["enabled"] == true, Connection(id[8..].into(), state["enabled"] != true));
    faint(t, state["available"] == false, "This TV does not have it.")
}
const MENU: &str = "The menu of an input";
fn added(cfg: &Value) -> String {
    match list(&cfg["quickPins"]).len() {
        0 => "None".into(),
        n => format!("{n} added"),
    }
}
/// Settings that can be added to the menu of an input here. Any other of its pages can too: with OK held on it there.
/// Names and lines are those of the menu (tv/tv-settings.js).
const MORE: [(&str, &str, &str); 9] = [
    ("picture.sharpness", "Sharpness", "How hard edges are drawn."),
    ("picture.color", "Colour depth", "How strong the colours are."),
    ("picture.colorTemperature", "White balance", "Warm to the left, cool to the right."),
    ("picture.eyeComfortMode", "Eye comfort", "Less blue light for the evening."),
    ("picture.superResolution", "Super resolution", "Adds detail to low resolutions."),
    ("picture.gamma", "Gamma", "How the middle tones are spread."),
    ("other.freesync", "FreeSync Premium", "For AMD graphics."),
    ("sound.autoVolume", "Even volume", "Keeps channels and apps equally loud."),
    ("sound.avSync", "Sound sync", "Allows a delay of the sound."),
];
/// The buttons of the menu's first view: a switch for each, and those the viewer added.
fn menu_rows(cfg: &Value, of: (&'static str, &'static str)) -> Vec<Tile> {
    use crate::shell::hdmi;
    let mut v: Vec<Tile> = hdmi::usual(of).iter().map(|id| {
        let (title, about) = match *id {
            "picture.pictureMode" => ("Picture mode", "Cinema, Standard, Filmmaker and the others."),
            "picture.backlight" => ("Brightness", "How much light the pixels give."),
            "sound.soundMode" => ("Sound mode", "For the TV’s own speakers."),
            "act.screenOff" => ("Screen off", "The sound goes on."),
            "act.sleep" => ("Sleep timer", "Turns the TV off after a while."),
            "picture.hdrDynamicToneMapping" => ("Tone mapping", "Only with HDR."),
            "other.gameGenre" => ("Game type", "Standard, shooter, role play and the others."),
            "other.inputOptimization" => ("Input delay", "How fast the TV follows the controller."),
            "other.fpsCounter" => ("FPS counter", "LG’s own number on the picture."),
            _ => ("Dark areas", "Lifts what is hard to see in the dark."),
        };
        let mut t = Tile::new(title, Save("hdmiMenuHidden", hdmi::hide(cfg, of, id)));
        (t.id, t.glyph, t.toggle, t.with) = (id, hdmi::symbol(id), true, MENU);
        t.checked = !hdmi::hidden(cfg, of, id);
        t.about = about.into();
        t
    }).collect();
    let pins = list(&cfg["quickPins"]);
    v.extend(MORE.iter().filter(|m| pins.iter().any(|p| p == m.0)).map(|(id, title, _)| {
        let mut t = Tile::new(title, Save("quickPins", crate::customize::toggle(pins.to_vec(), id)));
        (t.id, t.glyph, t.toggle, t.checked, t.with) = (id, hdmi::symbol(id), true, true, MENU);
        t.about = "Added by you. Off takes it out of the menu.".into();
        t
    }));
    v
}
const BUTTONS: [(&str, &[&str]); 5] = [
    ("quick-picture", &["picture", "eco", "game", "uiDim", "screenOff", "pixelCleaning", "volume", "soundbar", "screensaver"]),
    ("quick-pages", &["input", "recent", "apps", "search", "wallpaper", "walls", "settings", "aurora", "dnd"]),
    ("quick-connect", &["airplay", "chromecast", "miracast", "discovery", "voice", "webos"]),
    ("quick-apps", &["plex", "plexSync", "thumbs"]),
    ("quick-care", &["hdmiLayout", "pointerLeaves", "bug", "relaunch"]),
];
fn buttons(data: &Data, ids: &[&'static str], grid: bool) -> Vec<Tile> {
    let table = crate::customize::spec();
    let on = shown(get(data, "settings"), grid);
    ids.iter()
        .map(|id| {
            let mut t = Tile::new(table["names"][*id].as_str().unwrap_or(id), ToggleShortcut(grid, (*id).into()));
            t.toggle = true;
            t.checked = on.iter().any(|v| v == *id);
            // What the button does, without what holding it there would.
            t.about = strv(&table["hints"][*id]).split(" · ").next().unwrap_or("").into();
            if let Some(line) = spec()["rows"][*id][1].as_str().filter(|_| id.len() > 2 && matches!(*id, "bug" | "relaunch" | "pointerLeaves")) {
                t.about = line.into()
            }
            t.with = "Quick Settings, on Home and over HDMI and apps";
            t.glyph = list(&table["buttons"]).iter().find(|b| b[0] == id.strip_suffix("Big").unwrap_or(id)).map_or("sliders", |b| strv(&b[1]));
            let lacks = get(data, "features")[id.strip_suffix("Big").unwrap_or(id)]["available"] == false;
            faint(t, lacks, "This TV does not have it.")
        })
        .collect()
}
/// A tab that opens another app: Scarlet's own page of it, and what belongs to that, is not seen.
fn elsewhere(data: &Data, tab: &str) -> Option<&'static str> {
    let v = strv(&get(data, "settings")[tab]);
    match (tab, v) {
        (_, "" | "integrated") => None,
        ("tvTab", _) => Some("The TV tab opens something else now."),
        _ => Some("The Anime tab opens the ReAnime app now."),
    }
}
/// A row of the TV or Anime tab: faint while that tab opens another app.
fn of_tab(data: &Data, t: Tile, id: &str) -> Tile {
    let tab = if id.contains("anime") { "animeTab" } else if id == "tv-tab" || id.ends_with(".tv") { "tvTab" } else { return t };
    match elsewhere(data, tab) {
        Some(why) => faint(t, true, why),
        None => t,
    }
}
pub fn port_state(data: &Data, id: &str) -> (bool, bool) {
    let hidden = list(&get(data, "inputs")["inputs"]).iter().any(|v| v["id"] == id && v["hidden"] == true);
    (port_on_home(get(data, "settings"), id), !hidden)
}
/// How the header of one page looks. It belongs to the dynamic header.
pub fn header_mode(data: &Data, id: &'static str) -> Tile {
    faint(pick(data, id), !crate::model::dynamic(get(data, "settings")), "It is part of the dynamic header, which is off.")
}
/// The rows of one page, a category or a page opened from one.
fn rows(data: &Data, id: &str) -> Vec<Tile> {
    let cfg = get(data, "settings");
    let on = |key: &str, other: bool| cfg[key].as_bool().unwrap_or(other);
    let save = |id: &'static str, now: bool| switch(id, now, Save(id, json!(!now)));
    let pick = |id| pick(data, id);
    let lg = |id, app: &str| row(id, LgScreen(app.into(), json!({}), "")).note("›");
    let ask = |id, question| open(id, Section::Ask(question));
    let standard = |part| layout_of(cfg, part).is_empty();
    match id {
        "themes" => {
            let mut v = vec![pick("overallTheme")];
            v.extend(["themes.home", "themes.quick", "themes.picker", "themes.recents", "themes.tv", "themes.anime"].map(|id| of_tab(data, pick(id), id)));
            v.push(pick("themes.pc"));
            v.push(pick("themes.settings"));
            v
        }
        "layouts" => {
            let mut v: Vec<_> = ["layouts.all", "layouts.home", "layouts.quick", "layouts.picker", "layouts.recents", "layouts.tv", "layouts.anime"].map(|id| of_tab(data, pick(id), id)).into();
            v.push(pick("layouts.pc"));
            v.push(pick("layouts.settings"));
            v
        }
        "glass" => {
            // A part can have another theme than the rest.
            let every = |of: &[&str]| of.contains(&theme(cfg)) && PARTS.iter().all(|p| { let t = strv(&cfg["themes"][p.0]); t.is_empty() || of.contains(&t) });
            let own = every(&["crimson", "midnight", "black"]);
            let plates = crate::model::midnight(cfg);
            // Midnight and Black have plates instead of glass.
            let none = if crate::model::black(cfg) { "Black has no glass." } else { "Midnight has no glass over a picture." };
            let tint = strv(&cfg["glassTint"]);
            vec![
                faint(pick("glassTint"), own, "This theme has its own colours."),
                faint(pick("glassTintStrength"), own || matches!(tint, "" | "none" | "classic"), if own { "This theme has its own colours." } else { "Choose a colour under Glass tint first." }),
                faint(pick("glassClear"), every(&["midnight", "black"]), if crate::model::black(cfg) { "Black has no glass." } else { "Midnight has no glass." }),
                faint(
                    switch("screenGlass", cfg["screenGlass"] != "0", Save("screenGlass", json!(if cfg["screenGlass"] == "0" { "30" } else { "0" }))),
                    plates,
                    none,
                ),
                faint(
                    pick("settingsGlass"),
                    // It also chooses the glass over PC, TV and Anime, which needs no glass over HDMI.
                    plates,
                    none,
                ),
            ]
        }
        "home" => {
            let people = list(&cfg["profiles"]["list"]);
            let name = people.iter().find(|p| p["id"] == cfg["activeProfile"]).or_else(|| people.first()).and_then(|p| p["name"].as_str()).unwrap_or("Me");
            let hidden = list(&cfg["hiddenLauncherApps"]).iter().filter(|id| !crate::model::helper(strv(id))).count();
            let dock = list(&get(data, "apps")["dock"]).len();
            vec![
                page("header", "header").note(if on("dynamicHeader", true) { "On" } else { "Off" }),
                page("tabs", "tabs"),
                row("dock", PickApps).note(&match dock {
                    1 => "1 app".into(),
                    n => format!("{n} apps"),
                }),
                open("hidden", Section::Hidden).note(&if hidden == 0 { "None".to_owned() } else { hidden.to_string() }),
                row("walls", Go(crate::model::Page::Walls)).note("›"),
                page("rotation", "rotation"),
                save("intro", on("intro", false)),
                switch("profilesOff", cfg["profilesOff"] != true, Save("profilesOff", json!(cfg["profilesOff"] != true))),
                faint(open("profile", Section::Profiles).note(name), cfg["profilesOff"] == true, "Profiles are off."),
            ]
        }
        "header" => {
            let now = on("dynamicHeader", true);
            let mut v = vec![save("dynamicHeader", now)];
            v.extend(["header.home", "header.pc", "header.tv", "header.anime"].map(|id| of_tab(data, header_mode(data, id), id)));
            v.push(save("headerArrow", on("headerArrow", false)));
            v
        }
        "tabs" => {
            let hidden = list(&cfg["headerHidden"]);
            let ids = ["tab.plex", "tab.tv", "tab.anime", "tab.apps", "tab.walls"];
            TABS.iter()
                .zip(ids)
                .map(|((tab, _), id)| switch(id, !hidden.iter().any(|v| v == tab), Save("headerHidden", crate::customize::toggle(hidden.to_vec(), tab))))
                .collect()
        }
        "rotation" => {
            let r = &get(data, "walls")["rotation"];
            let turn = |id, k: &'static str| switch(id, r[k] == true, Rotate(k, json!(r[k] != true)));
            let off = r["enabled"] != true;
            vec![
                turn("rotate.enabled", "enabled"),
                faint(pick("rotate.minutes"), off, "The wallpapers do not rotate now."),
                faint(pick("rotate.category"), off, "The wallpapers do not rotate now."),
                faint(turn("rotate.random", "random"), off, "The wallpapers do not rotate now."),
            ]
        }
        "clock" => {
            let merged = on("clockMerged", false);
            let why = if merged { "The clock inside the button has no date." } else { "Only Blue Crimson and Tempest show the date on Home." };
            let large = crate::model::tempest(cfg, "home") || crate::model::crimson(cfg, "home");
            let place = cfg["weather"]["city"].as_str().or(get(data, "config")["weather"]["city"].as_str()).unwrap_or("");
            vec![
                save("clockMerged", merged),
                pick("barSide"),
                row("place", Type(json!({"for":"weather"}))).note(place),
                pick("clockWeather"),
                pick("clockZone"),
                faint(save("clockDate", on("clockDate", true)), merged || !large, why),
                page("clock-quick", "clock-quick"),
            ]
        }
        // What Quick Settings repeats of a clock that Home may show anyway.
        "clock-quick" => vec![
            save("ccTime", on("ccTime", true)),
            save("ccDate", on("ccDate", true)),
            save("ccTemp", on("ccTemp", true)),
            pick("ccClockZone"),
        ],
        "quick" => {
            let mut arrow = pick("quickArrow");
            // Still true then, for the menu that the TV settings button opens.
            if cfg["quickArrow"] == "hdmi" && (cfg["hdmiTabs"] == false || cfg["hdmiTabPress"] == "switch") {
                arrow.about = "Shows in the TV settings menu only: no HDMI tab opens one now.".into()
            }
            vec![
                page("quick-hdmi", "quick-hdmi").note(if on("hdmiTabs", true) { "On" } else { "Off" }),
                page("hdmi-menu", "hdmi-menu").note(label(data, "hdmiMenuLayout")),
                page("quick-size", "quick-size").note(label(data, "quickSize")),
                arrow,
                page("quick-info", "quick-info").note(if on("quickInfo", true) { "On" } else { "Off" }),
                page("quick-tiles", "quick-tiles"),
                page("quick-cast", "quick-cast"),
                page("quick-round", "quick-round"),
                page("clock-quick", "clock-quick"),
            ]
        }
        "quick-info" => {
            let off = !on("quickInfo", true);
            vec![
                save("quickInfo", !off),
                faint(save("quickInfoBoxes", on("quickInfoBoxes", false)), off, "Picture info is off."),
                faint(save("quickInfoColour", on("quickInfoColour", false)), off, "Picture info is off."),
            ]
        }
        "quick-round" => vec![
            page("quick-picture", "quick-picture"),
            page("quick-pages", "quick-pages"),
            page("quick-connect", "quick-connect"),
            page("quick-apps", "quick-apps"),
            page("quick-care", "quick-care"),
        ],
        "quick-size" => {
            let slider = on("quickSlider", true);
            let tile = shown(cfg, true).iter().any(|v| v == "quickSize");
            vec![
                row("quickSize", TvOpen("quickSize".into())).note(label(data, "quickSize")),
                save("quickSlider", slider),
                faint(pick("quickSliderStyle"), !slider, "The slider is off."),
                switch("quickSizeTile", tile, ToggleShortcut(true, "quickSize".into())),
                faint(pick("quickSide"), crate::model::tempest(cfg, "quick"), "Tempest runs along the bottom of the screen."),
            ]
        }
        "quick-hdmi" => {
            let tabs = on("hdmiTabs", true);
            let off = |t: Tile| faint(t, !tabs, "HDMI tabs are off.");
            let dynamic = on("hdmiTabDynamic", false);
            let size = pick("hdmiTabSize");
            vec![
                save("hdmiTabs", tabs),
                off(pick("hdmiTabPress")),
                if tabs { faint(size, dynamic, "Dynamic HDMI tabs choose it themselves.") } else { off(size) },
                off(page("hdmi-tab-looks", "hdmi-tab-looks").note(label(data, crate::marks::TabStyle::key(cfg)))),
                off(save("hdmiTabDynamic", dynamic)),
                off(save("hdmiTabColour", on("hdmiTabColour", true))),
                off(save("hdmiTabDot", on("hdmiTabDot", true))),
            ]
        }
        // One for every size, so a change of the size brings its own look with it.
        "hdmi-tab-looks" => {
            let now = crate::marks::TabStyle::key(cfg);
            ["hdmiTabLookSlim", "hdmiTabLookMedium", "hdmiTabLookLarge", "hdmiTabLookFull", "hdmiTabLookDynamic"].map(|id| {
                let mut t = pick(id);
                if id == now {
                    t.about = "In use now.".into()
                }
                if !on("hdmiTabColour", true) && matches!(strv(&cfg[id]), "glass" | "fill") {
                    t.about = "Coloured logos are off, so the white symbol shows.".into()
                }
                t
            }).into()
        }
        "hdmi-menu" => {
            vec![
                pick("hdmiMenuLayout"),
                pick("hdmiMenuLook"),
                page("hdmi-edit-tiles", "hdmi-edit-tiles"),
                page("hdmi-edit-game", "hdmi-edit-game"),
                page("hdmi-edit-pages", "hdmi-edit-pages"),
                page("hdmi-edit-add", "hdmi-edit-add").note(&added(cfg)),
                pick("hdmiMenuLight"),
                pick("brightStep"),
                page("hdmi-menu-more", "hdmi-menu-more"),
            ]
        }
        "hdmi-menu-more" => {
            let old = cfg["hdmiMenuLayout"] == "original";
            vec![
                save("hdmiShrink", on("hdmiShrink", false)),
                faint(save("hdmiMenuEdge", on("hdmiMenuEdge", false)), !old && cfg["hdmiMenuLook"] != "each", "For the layout Original."),
                save("hdmiTvInfo", on("hdmiTvInfo", false)),
            ]
        }
        // The same four, as the menu itself opens them.
        "hdmi-edit" => {
            vec![
                page("hdmi-edit-tiles", "hdmi-edit-tiles"),
                page("hdmi-edit-game", "hdmi-edit-game"),
                page("hdmi-edit-pages", "hdmi-edit-pages"),
                page("hdmi-edit-add", "hdmi-edit-add").note(&added(cfg)),
            ]
        }
        "hdmi-edit-tiles" => menu_rows(cfg, crate::shell::hdmi::TILES),
        "hdmi-edit-game" => menu_rows(cfg, crate::shell::hdmi::GAME),
        "hdmi-edit-pages" => {
            use crate::shell::hdmi::{hidden, hide, PAGES, SIDES};
            // "This menu" always stays: it leads back to all of this.
            PAGES.iter().filter(|p| p.0 != "menu").map(|p| {
                let mut t = Tile::new(p.1, Save("hdmiMenuHidden", hide(cfg, SIDES, p.0)));
                (t.id, t.glyph, t.toggle, t.with) = (p.0, p.2, true, MENU);
                t.checked = !hidden(cfg, SIDES, p.0);
                t.about = match p.0 {
                    "picture" => "Mode, light, contrast and colour.",
                    "sound" => "Mode, output and delay.",
                    "network" => "Wi-Fi, address and DNS.",
                    "gaming" => "Input delay, VRR and dark areas.",
                    "tone" => "Gamma, gamut and skin tones.",
                    "motion" => "TruMotion and noise reduction.",
                    "calibration" => "White balance and colour management.",
                    "tv" => "Sleep timer, standby and pointer.",
                    _ => "Signal, format and software.",
                }.into();
                t
            }).collect()
        }
        "hdmi-edit-add" => {
            let pins = list(&cfg["quickPins"]);
            MORE.iter().map(|(id, title, about)| {
                let on = pins.iter().any(|p| p == id);
                let mut t = Tile::new(title, Save("quickPins", crate::customize::toggle(pins.to_vec(), id)));
                (t.id, t.glyph, t.toggle, t.checked, t.with) = (id, crate::shell::hdmi::symbol(id), true, on, MENU);
                t.about = (*about).into();
                faint(t, !on && pins.len() >= crate::shell::hdmi::MOST_PINS, "Six are there already. Take one out first.")
            }).collect()
        }
        "quick-tiles" => buttons(data, &["pictureCycle", "wifi", "bluetooth", "sleep", "dashboard", "wallpaperCycle", "pixelCleaningBig"], true),
        "quick-cast" => buttons(data, &["airplayBig", "chromecastBig", "miracastBig", "discoveryBig", "voiceBig", "webosBig"], true),
        "quick-apps" => {
            let mut v = buttons(data, BUTTONS[3].1, false);
            let apps = list(&get(data, "apps")["apps"]);
            let own = list(&cfg["ccApps"]);
            for id in own.iter().filter_map(Value::as_str) {
                let title = apps.iter().find(|a| a["id"] == id).and_then(|a| a["title"].as_str()).unwrap_or(id);
                let mut t = Tile::new(title, Save("ccApps", crate::customize::toggle(own.to_vec(), id)));
                (t.toggle, t.checked, t.glyph) = (true, true, "apps");
                v.push(t)
            }
            let mut add = Tile::new("Add an app", Show(Options(Section::AddApp))).note("›");
            add.glyph = "add";
            v.push(add);
            v
        }
        "quick-picture" | "quick-pages" | "quick-connect" | "quick-care" => buttons(data, BUTTONS.iter().find(|b| b.0 == id).unwrap().1, false),
        "inputs" => {
            let mut v: Vec<_> = PORTS
                .iter()
                .zip(["hdmi1", "hdmi2", "hdmi3", "hdmi4"])
                .map(|(port, id)| {
                    let mut t = page(id, id);
                    if let Some(name) = port_name(data, port) {
                        t.title = format!("{} · {name}", t.title)
                    }
                    // The device it is taken for, whatever the TV calls it.
                    if let Some(v) = list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == *port) {
                        t.glyph = crate::marks::symbol(v, cfg)
                    }
                    let tab = on("hdmiTabs", true) && list(&get(data, "inputs")["inputs"]).iter().any(|v| v["id"] == *port && v["tab"] != false);
                    let (home, picker) = port_state(data, port);
                    t.note(match (home, picker, tab) {
                        (true, true, true) => "Everywhere",
                        (true, true, false) => "Home and picker",
                        (true, false, true) => "Home and Quick Settings",
                        (false, true, true) => "Picker and Quick Settings",
                        (true, false, false) => "Home only",
                        (false, true, false) => "Picker only",
                        (false, false, true) => "Quick Settings only",
                        _ => "Hidden",
                    })
                })
                .collect();
            v.extend([page("hdmiHome", "hdmi-home"), page("quick-hdmi", "quick-hdmi"), page("hdmi-menu", "hdmi-menu").note(label(data, "hdmiMenuLayout")), page("input-picker", "input-picker"), page("logos", "logos")]);
            v
        }
        "input-picker" => vec![
            named(pick("layouts.picker"), "Layout"),
            faint(pick("inputPickerSize"), !standard("picker"), "This picker has one size."),
            page("picker-order", "picker-order"),
            save("pickerLogos", on("pickerLogos", true)),
            save("pickerDot", on("pickerDot", true)),
            save("pickerOff", on("pickerOff", false)),
            row("preview", Show(Inputs)).note("›"),
        ],
        // OK picks an input up, the arrows move it, OK puts it down.
        "picker-order" => {
            // As long as nobody moved one here, in the order of Home.
            let own = |id: &str| list(&cfg["settingsRows"]["inputs"]).iter().position(|v| v == id).unwrap_or(usize::MAX);
            let mut all = vec!["hdmi1", "hdmi2", "hdmi3", "hdmi4"];
            all.sort_by_key(|id| own(id));
            all.into_iter().zip(["First in the picker.", "Second in the picker.", "Third in the picker.", "Last in the picker."]).map(|(id, place)| {
                let port = format!("com.webos.app.{id}");
                let mut t = row(id, MoveRow);
                t.about = place.into();
                t.with = "The input picker";
                if let Some(v) = list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == port.as_str()) {
                    t.glyph = crate::marks::symbol(v, cfg)
                }
                if let Some(name) = port_name(data, &port) {
                    t.title = format!("{} · {name}", t.title)
                }
                t.note("▲ ▼")
            }).collect()
        }
        "logos" => {
            let has = |logo: &str| list(&get(data, "inputs")["inputs"]).iter().any(|v| crate::marks::logo(v, cfg).starts_with(logo));
            let pc = list(&get(data, "inputs")["inputs"]).iter().any(|v| v["shown"] == "pc");
            vec![
                faint(pick("appleTile"), !has("appletv"), "No input shows the Apple TV logo."),
                faint(pick("pcLogo"), !pc, "No input is a PC."),
                pick("hdmiSymbols"),
                pick("hdmiOff"),
            ]
        }
        "hdmi-home" => {
            let home = layout_of(cfg, "home");
            vec![
                faint(pick("hdmiButtons"), !matches!(home, "stillwater" | "icons"), "For the Home layouts Stillwater and Icon inputs."),
                faint(pick("hdmiPlace"), home != "icons", "For the Home layout Icon inputs."),
                faint(pick("hdmiSide"), home != "stillwater", "For the Home layout Stillwater."),
                pick("hdmiMark"),
                faint(
                    switch("hdmiStyle", cfg["hdmiStyle"] == "glass", Save("hdmiStyle", json!(if cfg["hdmiStyle"] == "glass" { "dark" } else { "glass" }))),
                    crate::model::midnight(cfg) || !(standard("home") || home == "icons"),
                    if crate::model::black(cfg) { "Black has no glass." } else if crate::model::midnight(cfg) { "Midnight has no glass." } else { "This Home has shortcuts of its own." },
                ),
            ]
        }
        "hdmi1" | "hdmi2" | "hdmi3" | "hdmi4" => {
            let (at, key, logo, symbol) = match id {
                "hdmi1" => (0, "port.hdmi1", "logo.hdmi1", "symbol.hdmi1"),
                "hdmi2" => (1, "port.hdmi2", "logo.hdmi2", "symbol.hdmi2"),
                "hdmi3" => (2, "port.hdmi3", "logo.hdmi3", "symbol.hdmi3"),
                _ => (3, "port.hdmi4", "logo.hdmi4", "symbol.hdmi4"),
            };
            let port = PORTS[at];
            let (home, picker) = port_state(data, port);
            let mut kind = row("port.kind", Choice(key)).note(label(data, key));
            kind.id = "port.kind";
            let input = list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == port).cloned().unwrap_or(Value::Null);
            let tab = input["tab"] != false;
            let mut large = row("port.logo", Choice(logo)).note(label(data, logo));
            large.id = "port.logo";
            let mut small = row("port.symbol", Choice(symbol)).note(label(data, symbol));
            // The symbol itself stands before the row.
            (small.id, small.glyph) = ("port.symbol", crate::marks::symbol(&input, cfg));
            vec![
                switch("port.home", home, PortHome(at, !home)),
                faint(switch("port.quick", tab, PortTab(at, !tab)), !on("hdmiTabs", true), "HDMI tabs are off."),
                switch("port.picker", picker, Visibility(port.into(), picker)),
                kind,
                large,
                small,
            ]
        }
        "media" => vec![
            pick("tvTab"),
            pick("animeTab"),
            of_tab(data, page("tv-tab", "tv-tab"), "tv-tab"),
            of_tab(data, page("anime-tab", "anime-tab"), "anime-tab"),
            page("pc-tab", "pc-tab"),
            row("youtubeThumbs", TvOpen("youtubeThumbs".into())).note(&thumbs(cfg).1),
            faint(save("youtubeThumbsAll", on("youtubeThumbsAll", false)), thumbs(cfg).0 == 9, "At 100% there is nothing to change."),
        ],
        "pc-look" => vec![
            named(pick("layouts.pc"), "Layout"),
            named(pick("themes.pc"), "Theme"),
            named(header_mode(data, "header.pc"), "Header mode"),
            pick("pcEpisodes"),
            pick("submenuSettings"),
        ],
        "pc-files" => vec![row("pcSync", PcSync), row("pcSettings", PcSettings).note("›")],
        "pc-tab" => vec![
            named(pick("layouts.pc"), "Layout"),
            named(pick("themes.pc"), "Theme"),
            named(header_mode(data, "header.pc"), "Header mode"),
            pick("pcEpisodes"),
            pick("submenuSettings"),
            row("pcSync", PcSync),
            row("pcSettings", PcSettings).note("›"),
        ],
        "recents" => {
            let lists = |id: &'static str| {
                let k = &id[7..];
                let mut all = if cfg["recentMenus"].is_object() { cfg["recentMenus"].clone() } else { json!({}) };
                let now = all[k] == true;
                all[k] = json!(!now);
                switch(id, now, Save("recentMenus", all))
            };
            vec![
                lists("recent.plex"),
                lists("recent.tv"),
                lists("recent.anime"),
                save("keepPlaces", on("keepPlaces", true)),
                save("homeReturns", on("homeReturns", false)),
            ]
        }
        "saver" | "care-saver" => {
            let mut v = vec![pick("idleSeconds"), faint(pick("pausedIdleSeconds"), current(data, "idleSeconds") == "0", "The screensaver never starts by itself."), pick("fwSpeed"), row("saverNow", StartSaver(None))];
            if id == "saver" {
                let dim = crate::model::ui_light(cfg) < 100;
                v.push(switch("uiLight", dim, Save("uiLight", json!(if dim { 100 } else { 30 }))))
            }
            v
        }
        "privacy" => privacy::page(data, "main").items,
        "messages" => vec![faint(save("notifications", on("notifications", true)), on("dnd", false), "Do Not Disturb holds them back."), save("dnd", on("dnd", false))],
        "system" => {
            vec![
                page("remotePage", "remote-page"),
                save("startOnLauncher", on("startOnLauncher", true)),
                page("messages", "messages").note(if on("dnd", false) { "Do Not Disturb" } else if on("notifications", true) { "On" } else { "Off" }),
                row("television", Show(Television)).note("›"),
                page("tvPage", "tv-page"),
                row("bug", Command("bug-later")),
                ask("report", "report"),
                ask("reset", "appearance"),
                update(data),
            ]
        }
        "remote-page" => {
            let players = on("mediaColours", true);
            // The settings of PC, TV and Anime have a look of their own.
            let side = matches!(design(data, Launcher), "sidebar" | "columns") || matches!(strv(&cfg["submenuSettings"]), "" | "sidebar");
            vec![
                open("remote", Section::Remote),
                save("mediaColours", players),
                faint(pick("coloursShow"), !players, "The coloured buttons have only your own shortcuts now."),
                faint(pick("pointerNav"), !side, "For settings in Sidebar or Blue Crimson."),
                save("pointerLeaves", on("pointerLeaves", false)),
            ]
        }
        "tv-page" => {
            let mut v = vec![save("nativeTvSettings", on("nativeTvSettings", true)), save("askLgSettings", on("askLgSettings", true))];
            // Without Scarlet's own pages LG's always open.
            let off = get(data, "settings")["nativeTvSettings"] == false;
            let ask = v.pop().unwrap();
            v.push(faint(ask, off, "Scarlet’s own TV settings are off."));
            v.push(faint(pick("tvButton"), off, "Scarlet’s own TV settings are off."));
            v
        }
        "power" => vec![row("screenOff", Command("screen-off")), open("sleep", Section::Sleep), row("relaunch", Command("restart-launcher")), ask("restart", "restart"), ask("off", "off")],
        // ---- TV settings
        "picture" => {
            let mut v = television(data, &["picture.pictureMode"]);
            v.push(open("presets", Section::Picture));
            v.extend(television(data, &["picture.backlight", "picture.contrast", "picture.brightness", "picture.sharpness"]));
            v.extend([page("colour", "colour"), page("light", "light")]);
            v
        }
        "colour" => television(data, &["picture.color", "picture.tint", "picture.colorTemperature", "picture.colorGamut", "picture.dynamicColor"]),
        "light" => television(
            data,
            &["picture.gamma", "picture.peakBrightness", "picture.dynamicContrast", "picture.hdrDynamicToneMapping", "picture.energySaving", "picture.eyeComfortMode", "aiPicture.ai_Brightness"],
        ),
        "motion" => {
            let mut v = television(data, &["picture.superResolution", "picture.noiseReduction", "picture.mpegNoiseReduction", "picture.smoothGradation"]);
            v.push(page("trumotion", "trumotion"));
            v.extend(television(data, &["picture.motionPro", "picture.realCinema", "aiPicture.ai_Picture"]));
            v
        }
        "trumotion" => television(data, &["picture.truMotionMode", "picture.truMotionJudder", "picture.truMotionBlur"]),
        "sound" => {
            let mut v = television(
                data,
                &["sound.soundOutput", "sound.soundMode", "sound.clearVoice", "sound.autoVolume", "sound.volumeControl", "sound.audioBalance", "sound.tvSetupConfiguration"],
            );
            v.push(page("soundbar", "soundbar"));
            v
        }
        "soundbar" => {
            let mut v = television(data, &["sound.soundOutputDigital", "sound.eArcSupport", "sound.supportATMOS", "sound.avSyncBypass"]);
            v.push(row("soundbarPower", Command("soundbar")));
            v
        }
        "network" => {
            let mut v = vec![open("wifi", Section::Wifi), open("bluetooth", Section::Bluetooth)];
            v.extend(["feature.airplay", "feature.chromecast", "feature.miracast", "feature.discovery", "feature.voice", "feature.webos"].map(|id| feature(data, id)));
            v
        }
        "hdmi" => {
            let mut v = vec![row("chooseInput", Show(Inputs)).note("›"), page("hdmiPage", "inputs")];
            v.extend(television(
                data,
                &[
                    "other.uhdDeepColorHDMI1",
                    "other.uhdDeepColorHDMI2",
                    "other.uhdDeepColorHDMI3",
                    "other.uhdDeepColorHDMI4",
                    "other.simplinkEnable",
                    "other.simplinkAutoPowerOn",
                ],
            ));
            v
        }
        "gaming" => television(
            data,
            &[
                "other.enableALLM",
                "other.inputOptimization",
                "other.gameGenre",
                "other.blackStabilizer",
                "other.whiteStabilizer",
                "other.fpsCounter",
                "other.crosshair",
                "sound.aigamesound",
            ],
        ),
        "care" => {
            let mut v = vec![page("saver", "care-saver"), ask("pixel", "pixel").note(&crate::shell::last_cleaned(data))];
            v.extend(television(data, &["picture.screenShift", "picture.logoLuminanceAdjust"]));
            v
        }
        "pointer" => {
            let mut v = vec![open("remote", Section::Remote)];
            v.extend(television(
                data,
                &[
                    "option.pointerSpeed",
                    "option.pointerSize",
                    "option.pointerShape",
                    "option.pointerAlignment",
                    "other.cursorAutoRemover",
                    "option.longPressInterval",
                    "option.repeatInterval",
                ],
            ));
            v
        }
        "access" => tv_settings::rows(data, "access"),
        "lg" => {
            let mut v = vec![
                lg("allLg", "com.palm.app.settings"),
                lg("lgPicture", "com.webos.app.picturesettings"),
                lg("lgSound", "com.webos.app.soundsettings"),
            ];
            v.extend(television(data, &["option.menuTransparency", "option.enableToastPopup"]));
            let none = get(data, "tvset")["changed"].as_u64().unwrap_or(0) == 0;
            v.push(faint(ask("undo", "tvundo").note(if none { "Nothing changed" } else { "›" }), none, "Nothing was changed here."));
            v
        }
        "standby" => {
            let mut v = television(data, &["option.quickStartMode", "time.automaticStandBy", "time.autoOff15Min", "general.tvOnSound", "option.standByLight"]);
            v.extend([row("screenOff", Command("screen-off")), open("sleep", Section::Sleep), ask("restart", "restart"), ask("off", "off")]);
            v
        }
        _ => crate::shell::catalog_settings::rows(data, id),
    }
}
/// The name the viewer gave an input, or the TV's.
fn port_name(data: &Data, id: &str) -> Option<String> {
    let v = list(&get(data, "inputs")["inputs"]).iter().find(|v| v["id"] == id)?;
    let name = crate::marks::name(v);
    (!name.is_empty() && !name.starts_with("HDMI")).then(|| name.to_owned())
}
/// One page, its rows in the viewer's order.
pub fn sub(data: &Data, id: &'static str) -> Row {
    let title = spec()["subs"][id].as_str().or(spec()["launcher"][id][0].as_str()).unwrap_or(id);
    make(data, id, title)
}
fn make(data: &Data, id: &'static str, title: &str) -> Row {
    let mut items = rows(data, id);
    // While the TV is asked for its settings one row says so, not several.
    let mut reading = false;
    items.retain(|t| !(t.id.is_empty() && t.glyph == "sync" && std::mem::replace(&mut reading, true)));
    if items.is_empty() {
        let mut none = Tile::new("This TV has none of these settings", Say("This TV has none of these settings".into()));
        none.glyph = "media-info";
        items.push(none)
    }
    let order = list(&get(data, "settings")["settingsRows"][id]);
    if !order.is_empty() {
        // The page that took in "Remote buttons" stands where that row was put.
        let place = |id: &str| order.iter().position(|v| !id.is_empty() && v == id);
        items.sort_by_key(|t| place(t.id).or_else(|| if t.id == "remotePage" { place("remote") } else { None }).unwrap_or(usize::MAX))
    }
    let mut row = Row::new(title, items);
    row.key = id;
    row
}
pub fn pages(data: &Data, p: Panel) -> Vec<Row> {
    let mut ids = match submenu(data) {
        _ if p == Television => TELEVISION.to_vec(),
        Some(s) => s.2.to_vec(),
        None => LAUNCHER.to_vec(),
    };
    let order = list(&get(data, "settings")["settingsRows"][order_key(data, p)]);
    ids.sort_by_key(|id| if *id == "power" { usize::MAX } else { order.iter().position(|v| v == id).unwrap_or(usize::MAX - 1) });
    ids.into_iter()
        .map(|id| {
            let title = strv(&spec()[group(p)][id][0]);
            let mut row = make(data, rows_of(p, id), title);
            row.key = id;
            row
        })
        .collect()
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    // Every row has its text, no page holds more than nine settings, and no id is there twice.
    let mut data = Data::new();
    data.insert("settings".into(), json!({"mylookBase":"glass"}));
    data.insert("walls".into(), json!({"rotation":{"enabled":true}}));
    let mut open: Vec<&'static str> = LAUNCHER.into_iter().chain(TELEVISION).chain(["standby"]).chain(SUBMENUS.iter().flat_map(|s| s.1.2.iter().copied())).collect();
    for id in SUBMENUS.iter().flat_map(|s| s.1.2) {
        assert!((0..3).all(|i| spec()["launcher"][*id][i].is_string()), "{id}: name, icon and line")
    }
    let mut seen = std::collections::HashSet::new();
    while let Some(id) = open.pop() {
        if !seen.insert(id) {
            continue;
        }
        let page = sub(&data, id);
        // Genres, studios and hidden titles are lists to choose from.
        let list = id == "privacy" || id == "anime-hidden" || id.starts_with("genres-") || id.starts_with("studios-");
        assert!(list || page.items.len() <= 9, "{id} has {} rows", page.items.len());
        let mut ids = std::collections::HashSet::new();
        for t in &page.items {
            if !t.id.is_empty() {
                assert!(ids.insert(t.id), "{} twice on {id}", t.id);
                assert!(t.about.chars().count() <= 70, "{} is long", t.id);
                let ours = spec()["rows"][t.id].is_array() && !t.id.contains('.') || t.id.starts_with("tab.") || t.id.starts_with("themes.") || t.id.starts_with("layouts.") || t.id.starts_with("port.");
                let tv = TELEVISION.contains(&id) || matches!(id, "colour" | "light" | "trumotion" | "soundbar" | "care-saver" | "standby") || t.id.starts_with("shelf");
                assert!(!ours || !t.about.is_empty() && (tv || !t.with.is_empty()), "{} on {id} does not say what it does and works with", t.id);
                assert!(crate::icons::ICONS.contains(&t.glyph), "{} has no icon {}", t.id, t.glyph);
            }
            if let Sub(next) = t.action {
                assert!(spec()["subs"][next].is_string() || spec()["launcher"][next].is_array(), "{next} has no name");
                open.push(next)
            }
            if let Choice(key) = t.action {
                let now = current(&data, key);
                assert!(choices(key, get(&data, "settings")).iter().any(|c| c.0 == now) || key.starts_with("rotate."), "{key}: {now}")
            }
        }
    }
    for (part, _) in PARTS {
        assert!(seen.contains("themes") && spec()["rows"][format!("themes.{part}")].is_array(), "{part}");
        assert!(spec()["rows"][format!("layouts.{part}")].is_array(), "{part}")
    }
    println!("Settings: {} pages, every row with its text and icon OK", seen.len())
}
