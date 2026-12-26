//! The native customization panels and Quick Settings share one visibility policy.
use crate::model::{get, list, strv, Action::*, Data, Panel::Options, Row, Tile};
use serde_json::{json, Value};
use std::sync::OnceLock;
pub fn spec() -> &'static Value {
    static FILE: OnceLock<Value> = OnceLock::new();
    FILE.get_or_init(|| serde_json::from_str(include_str!("../assets/drawer.json")).unwrap())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    PcEpisodes,
    /// Every season of the series whose page is open.
    Seasons,
    Providers,
    Rate(Option<u64>),
    Feed(&'static str),
    Filters,
    FilterValues(&'static str),
    Remote,
    /// A button of the remote; then what a press (0) or a held one does (1 to 3: remote.rs WAYS).
    Bind(usize),
    BindTo(usize, usize),
    Bluetooth,
    Wifi,
    /// A page of Launcher settings, beside the page it was opened on.
    Page(&'static str),
    AddApp,
    /// The tiles, buttons and apps Quick Settings does not show.
    AddQuick,
    Hidden,
    Profiles,
    Picture,
    Volume,
    TvPick,
    TvBar,
    Sleep,
    /// AirPlay, Chromecast, Miracast or device discovery.
    Cast(&'static str),
    Privacy(&'static str),
    Ask(&'static str),
    Pick(&'static str),
    PersonPicture(usize),
    PersonDelete(usize),
}
use Section::*;
/// The large tile of a connection that has a page.
fn cast_tile(id: &str) -> Option<&'static str> {
    ["airplayBig", "chromecastBig", "miracastBig", "discoveryBig"].into_iter().find(|t| t.strip_suffix("Big") == Some(id))
}
pub fn shown(cfg: &Value, grid: bool) -> Vec<Value> {
    let s = spec();
    let field = &cfg[if grid { "ccGridShown" } else { "ccShown" }];
    if !field.is_array() {
        return list(&s[if grid { "grid" } else { "defaults" }]).to_vec();
    }
    let mut ids = list(field).to_vec();
    let mut add = |v: &Value| {
        if !ids.contains(v) {
            ids.push(v.clone())
        }
    };
    if !grid && cfg["ccFeatureButtonsManaged"] != true {
        // Those with a large tile are not there twice.
        for id in list(&s["features"]).iter().filter(|v| cast_tile(strv(v)).is_none()) {
            add(id)
        }
    }
    if cfg["ccPixelButtonsManaged"] != true {
        add(&json!(if grid {
            "pixelCleaningBig"
        } else {
            "pixelCleaning"
        }))
    }
    if grid && cfg["ccCastTilesManaged"] != true {
        for id in list(&s["features"]).iter().filter_map(|v| cast_tile(strv(v))) {
            add(&json!(id))
        }
    }
    if !grid && cfg["ccDimButtonManaged"] != true {
        add(&json!("uiDim"))
    }
    ids
}
pub fn toggle(mut ids: Vec<Value>, id: &str) -> Value {
    if ids.iter().any(|v| v == id) {
        ids.retain(|v| v != id)
    } else {
        ids.push(json!(id))
    }
    Value::Array(ids)
}
pub fn visibility(cfg: &Value, grid: bool, id: &str) -> Value {
    let mut v = json!({"ccShown":shown(cfg,false),"ccGridShown":shown(cfg,true),
        "ccPixelButtonsManaged":true,"ccFeatureButtonsManaged":true,"ccDimButtonManaged":true,"ccCastTilesManaged":true});
    let key = if grid { "ccGridShown" } else { "ccShown" };
    v[key] = toggle(list(&v[key]).to_vec(), id);
    v
}
pub fn profiles(cfg: &Value) -> Value {
    let mut p = cfg["profiles"].clone();
    if let Some(a) = p["list"].as_array_mut() {
        a.retain(|v| v["id"].is_string() && v["name"].is_string());
        if !a.is_empty() {
            return p;
        }
    }
    json!({"list":[{"id":"p1","name":"Me","color":"#4a7dff","face":""}]})
}
pub fn options(data: &Data, section: Section) -> Row {
    let cfg = get(data, "settings");
    let apps = list(&get(data, "apps")["apps"]);
    let title = |id: &str| {
        apps.iter()
            .find(|v| v["id"] == id)
            .and_then(|a| a["title"].as_str())
            .unwrap_or(id)
            .to_owned()
    };
    let mut v = Vec::new();
    let heading = match section {
        Feed(kind) => return crate::shell::catalog_settings::feed(data, kind),
        Privacy(page) => return crate::shell::privacy::page(data, page),
        Ask(id) => return crate::shell::dialog::question(data, id),
        Pick(key) => {
            let now = crate::settings::current(data, key);
            for (id, label) in crate::settings::choices(key, cfg) {
                let mut t = Tile::new(label, SetZone(key, id)).note(if id == now { "✓" } else { "" });
                t.checked = id == now;
                // Each logo and symbol shows itself; "As the device" shows which one that is.
                let input = |own: &str| {
                    let port = key.split_once('.').map_or("", |k| k.1);
                    let mut v = list(&get(data, "inputs")["inputs"]).iter().find(|v| strv(&v["id"]).ends_with(port)).cloned().unwrap_or_else(|| json!({}));
                    v[own] = json!(id);
                    v
                };
                match key {
                    k if k.starts_with("logo.") => t.logo = crate::marks::logo(&input("logo"), cfg),
                    k if k.starts_with("symbol.") => t.glyph = crate::marks::symbol(&input("symbol"), cfg),
                    // "Automatic" shows what it takes the device for now.
                    k if k.starts_with("port.") && id == "auto" => t.logo = crate::marks::logo(&input("kind"), cfg),
                    k if k.starts_with("port.") => t.logo = crate::marks::logo(&json!({"shown":if id == "tv" { "hdmi" } else { id }}), cfg),
                    "pcLogo" => t.logo = crate::marks::logo(&json!({"shown":"pc"}), &json!({"pcLogo":id})),
                    "appleTile" => t.logo = crate::marks::logo(&json!({"shown":"appletv"}), &json!({"appleTile":id})),
                    _ => {}
                }
                v.push(t)
            }
            let rows = &crate::settings::spec()["rows"];
            let id = match key.split_once('.') { Some(("port", _)) => "port.kind", Some(("logo", _)) => "port.logo", Some(("symbol", _)) => "port.symbol", _ => key };
            // The name of a part alone does not say what of it is chosen here.
            let name = strv(&rows[id][0]);
            let title = match key.split_once('.') {
                Some(("layouts", "all")) => "Layout everywhere".into(),
                Some(("layouts", _)) => format!("{name} layout"),
                Some(("themes", _)) => format!("{name} theme"),
                _ => name.to_owned(),
            };
            let mut list = Row::new(&title, v);
            list.at = list.items.iter().position(|t| t.checked).unwrap_or(0);
            return list;
        }
        Page(id) => {
            // The same page as in Launcher settings, as a panel.
            let mut page = crate::settings::sub(data, id);
            for t in &mut page.items {
                if let Sub(next) = t.action {
                    t.action = Show(Options(Page(next)))
                }
                t.glyph = ""
            }
            return page;
        }
        Wifi => return crate::shell::system::wifi(data),
        Cast(id) => return crate::shell::system::cast(data, id),
        TvPick => return crate::shell::tv_settings::choices(data),
        TvBar => {
            let title = strv(&crate::shell::tv_settings::open_item(data)["title"]);
            return Row::new(title, vec![Tile::new(title, ClosePanel)]);
        }
        PersonPicture(i) => return crate::shell::profiles::picture(data, i),
        PersonDelete(i) => return crate::shell::profiles::delete(data, i),
        Rate(number) => {
            let key = crate::model::rating_key(data, number);
            let saved = get(
                data,
                if get(data, "selection")["catalog"] == "anime" {
                    "list-anime"
                } else {
                    "list-tv"
                },
            );
            let score = saved["ratings"][&key].as_u64().unwrap_or(0);
            if number.is_none() {
                let watched = saved["watchedTitles"][&key].is_number();
                let value = if watched {
                    0
                } else {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64
                };
                v.push(Tile::new(
                    if watched {
                        "Mark as not watched"
                    } else {
                        "Mark as watched"
                    },
                    MarkTitle("watchedTitles", key.clone(), value),
                ));
            }
            let mut selected = 0;
            for i in (1..=10).rev() {
                let mut tile =
                    Tile::new(&format!("{i} / 10"), MarkTitle("ratings", key.clone(), i));
                if i == score {
                    tile.checked = true;
                    selected = v.len()
                }
                v.push(tile)
            }
            if score > 0 {
                v.push(Tile::new("Remove rating", MarkTitle("ratings", key, 0)))
            }
            let mut row = Row::new(
                &number.map_or_else(|| "Your rating".into(), |n| format!("Rate episode {n}")),
                v,
            );
            row.at = selected;
            return row;
        }
        Providers => {
            let prefs = crate::model::catalog_prefs(data, crate::model::Page::Tv);
            let mut items: Vec<_> = list(&get(data, "tv")["result"]["providers"])
                .iter()
                .filter(|v| {
                    !strv(&v["key"]).is_empty()
                        && (v["key"] != "crunchyroll" || prefs["showAnime"] == true)
                })
                .map(|v| {
                    Tile::new(
                        strv(&v["name"]),
                        Provider(strv(&v["key"]).into(), strv(&v["name"]).into()),
                    )
                })
                .collect();
            if items.is_empty() {
                items.push(Tile::new("Back", ClosePanel))
            }
            return Row::new("Streaming services", items);
        }
        Filters => return crate::filters::panel(data, None),
        FilterValues(k) => return crate::filters::panel(data, Some(k)),
        PcEpisodes => return crate::shell::pc::episodes(data),
        Seasons => {
            let mark = |mut t: Tile, on: bool| {
                (t.checked, t.note) = (on, if on { "✓".into() } else { String::new() });
                t
            };
            let name = |n: u64| if n == 0 { "Specials".to_owned() } else { format!("Season {n}") };
            let detail = &get(data, "detail")["result"];
            let anime = crate::model::anime_seasons(data);
            if !anime.is_empty() {
                for (a, here) in anime {
                    let title = crate::model::anime_name(data, &a);
                    let year = a["season_year"].as_u64().map_or(String::new(), |y| y.to_string());
                    let action = if here { ClosePanel } else { Related(json!({"catalog":"anime","initialId":a["anime_id"],"title":title,"cover":a["cover_image"]})) };
                    let mut t = mark(Tile::new(&title, action), here);
                    if !here {
                        t.note = year
                    }
                    v.push(t)
                }
            } else if !list(&detail["seasons"]).is_empty() {
                let now = data.get("pending-season").unwrap_or(&detail["title"]["season"]);
                for s in list(&detail["seasons"]) {
                    v.push(mark(Tile::new(&name(s["n"].as_u64().unwrap_or(0)), Season(s["n"].clone())), s["n"] == *now))
                }
            } else {
                let (all, now) = crate::shell::pc::seasons(data);
                for n in all {
                    v.push(mark(Tile::new(&name(n), Season(json!(n))), n == now))
                }
            }
            "Seasons"
        }
        Remote => return crate::shell::remote::buttons(data),
        Bind(id) => return crate::shell::remote::ways(data, id),
        BindTo(id, way) => return crate::shell::remote::choices(data, id, way),
        Bluetooth => {
            let state = get(data, "bluetooth");
            let open = cfg["btOpen"] != false;
            // Across from the title. Off lets nothing new in; Bluetooth itself, and with it the remote, stays on.
            let mut top = Tile::new("Bluetooth", Save("btOpen", json!(!open)));
            (top.toggle, top.checked) = (true, open);
            v.push(top);
            for d in list(&state["devices"]).iter().filter(|d| open || d["connected"] == true) {
                let note = match (strv(&d["busy"]), d["connected"] == true) {
                    ("connecting", _) => "Connecting…",
                    ("disconnecting", _) => "Disconnecting…",
                    (_, true) => "Connected ✓",
                    _ if d["failed"] == true => "Did not connect",
                    _ if d["known"] == true => "Not connected",
                    _ => "Nearby",
                };
                v.push(Tile::new(strv(&d["name"]), Device(json!({"address":d["address"]}))).note(note))
            }
            let on = state["searching"] == true;
            v.push(if open {
                Tile::new("Search for devices", Device(json!({"search":!on}))).note(if on { "Searching…" } else { "" })
            } else {
                Tile::new("Let new devices in", Save("btOpen", json!(true)))
            });
            let mut list = Row::new("Bluetooth", v);
            list.at = 1;
            return list;
        }
        AddQuick => {
            let names = &spec()["names"];
            for (grid, key) in [(true, "grid"), (false, "buttons")] {
                let on = shown(cfg, grid);
                for b in list(&spec()[key]) {
                    let id = strv(if grid { b } else { &b[0] });
                    if !on.iter().any(|v| v == id) {
                        let t = Tile::new(names[id].as_str().unwrap_or(id), ToggleShortcut(grid, id.into()));
                        v.push(t.note(if grid { "Tile" } else { "Button" }))
                    }
                }
            }
            v.push(Tile::new("An app", Show(Options(AddApp))).note("›"));
            "Add to Quick Settings"
        }
        AddApp => {
            for a in apps {
                let id = strv(&a["id"]);
                if crate::model::helper(id) {
                    continue;
                }
                let has = list(&cfg["ccApps"]).iter().any(|v| v == id);
                v.push(Tile::new(&title(id), AddShortcut(id.into())).note(if has {
                    "Added ✓"
                } else {
                    ""
                }));
            }
            "Add an app to Quick Settings"
        }
        Hidden => {
            for id in list(&cfg["hiddenLauncherApps"])
                .iter()
                .filter_map(Value::as_str)
                .filter(|id| !crate::model::helper(id))
            {
                v.push(Tile::new(&title(id), Restore(id.into())).note("Show"));
            }
            "Hidden apps"
        }
        Profiles => {
            let p = profiles(cfg);
            let people = list(&p["list"]);
            let active = people
                .iter()
                .position(|a| a["id"] == cfg["activeProfile"])
                .unwrap_or(0);
            for (i, a) in people.iter().enumerate() {
                let name = strv(&a["name"]);
                let mut t = Tile::new(name, SwitchProfile(strv(&a["id"]).into()));
                t.background =
                    crate::model::hex_color(strv(&a["color"])).unwrap_or([0.29, 0.49, 1., 1.]);
                t.note = if strv(&a["face"]).is_empty() {
                    name.chars().next().unwrap_or('?').to_uppercase().collect()
                } else {
                    strv(&a["face"]).into()
                };
                t.checked = i == active;
                v.push(t);
            }
            if v.len() < 6 {
                v.push(
                    Tile::new("Add profile", Type(json!({"for":"profile"})))
                    .note("+"),
                )
            }
            "Profile"
        }
        Picture => return crate::picture::menu(data),
        Volume => {
            v.push(Tile::new("Volume", ClosePanel));
            "Volume"
        }
        Sleep => {
            let minutes = get(data, "sleep")["minutesLeft"].as_i64().unwrap_or(0);
            let status = if minutes == 0 {
                "Off".to_owned()
            } else {
                format!("{} left", span(minutes))
            };
            v.push(Tile::new("Time", ClosePanel));
            v.push(Tile::new("Cancel sleep timer", CancelSleep).note(&status));
            v.push(Tile::new("Turn off the TV now", Show(Options(Ask("off")))).note("›"));
            "Sleep timer"
        }
    };
    if v.is_empty() {
        v.push(Tile::new("Back", ClosePanel))
    }
    Row::new(heading, v)
}

pub fn span(n: i64) -> String {
    if n < 60 {
        format!("{n} min")
    } else {
        format!("{} h {} min", n / 60, n % 60)
    }
}

pub const MINUTES: [(&str, &str); 9] = [
    ("1", "1 minute"),
    ("5", "5 minutes"),
    ("15", "15 minutes"),
    ("30", "30 minutes"),
    ("60", "1 hour"),
    ("180", "3 hours"),
    ("360", "6 hours"),
    ("720", "12 hours"),
    ("1440", "1 day"),
];
