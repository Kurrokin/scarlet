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
    Providers,
    Rate(Option<u64>),
    Feed(&'static str),
    Catalog(crate::model::Page),
    Filters,
    FilterValues(&'static str),
    Remote,
    Bind(usize),
    Bluetooth,
    Tabs,
    Crimson,
    Buttons,
    Grid,
    AddApp,
    Hidden,
    Profiles,
    Rotation,
    RotateBy(&'static str),
    Picture,
    Volume,
    TvPick,
    TvBar,
    Sleep,
    Power,
    Saver,
    Zones(&'static str),
    Privacy(&'static str),
    Ask(&'static str),
    Pick(&'static str),
    PersonPicture(usize),
    PersonDelete(usize),
}
use Section::*;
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
        for id in list(&s["features"]) {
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
    if !grid && cfg["ccDimButtonManaged"] != true {
        add(&json!("uiDim"))
    }
    ids
}
fn toggle(mut ids: Vec<Value>, id: &str) -> Value {
    if ids.iter().any(|v| v == id) {
        ids.retain(|v| v != id)
    } else {
        ids.push(json!(id))
    }
    Value::Array(ids)
}
pub fn visibility(cfg: &Value, grid: bool, id: &str) -> Value {
    let mut v = json!({"ccShown":shown(cfg,false),"ccGridShown":shown(cfg,true),
        "ccPixelButtonsManaged":true,"ccFeatureButtonsManaged":true,"ccDimButtonManaged":true});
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
            // The setting's name and value come from the row that opened the list.
            let row = get(data, "pick");
            let mut at = 0;
            for (i, (id, label)) in crate::settings::choices(key, cfg).into_iter().enumerate() {
                let on = label == strv(&row["value"]);
                if on {
                    at = i
                }
                v.push(Tile::new(label, SetZone(key, id)).note(if on { "✓" } else { "" }));
            }
            let mut list = Row::new(strv(&row["title"]), v);
            list.at = at;
            return list;
        }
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
        Catalog(page) => return crate::shell::catalog_settings::panel(data, page),
        Filters => return crate::filters::panel(data, None),
        FilterValues(k) => return crate::filters::panel(data, Some(k)),
        PcEpisodes => return crate::shell::pc::episodes(data),
        Remote => return crate::shell::remote::buttons(data),
        Bind(id) => return crate::shell::remote::choices(data, id),
        Bluetooth => {
            let state = get(data, "bluetooth");
            for d in list(&state["devices"]) {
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
            v.push(Tile::new("Search for devices", Device(json!({"search":!on}))).note(if on { "Searching…" } else { "" }));
            "Bluetooth"
        }
        Crimson => {
            let parts = crate::model::CRIMSON;
            let on = |id: &str| crate::model::crimson(cfg, id);
            let state = |on: bool| if on { "On" } else { "Off" };
            let all = parts.iter().all(|p| on(p.0));
            let every: serde_json::Map<_, _> = parts.iter().filter(|_| !all).map(|p| (p.0.to_owned(), json!(true))).collect();
            v.push(Tile::new("Everywhere", Save("crimson", Value::Object(every))).note(state(all)));
            for (id, name) in parts {
                let mut next = if cfg["crimson"].is_object() { cfg["crimson"].clone() } else { json!({}) };
                next[id] = json!(!on(id));
                v.push(Tile::new(name, Save("crimson", next)).note(state(on(id))))
            }
            "Blue Crimson"
        }
        Tabs => {
            let hidden = list(&cfg["headerHidden"]);
            for (id, name) in crate::model::TABS {
                let state = if hidden.iter().any(|v| v == id) {
                    "Hidden"
                } else {
                    "Shown"
                };
                v.push(
                    Tile::new(name, Save("headerHidden", toggle(hidden.to_vec(), id))).note(state),
                );
            }
            "Header tabs"
        }
        Grid | Buttons => {
            let grid = section == Grid;
            let ids = shown(cfg, grid);
            for b in list(&spec()[if grid { "grid" } else { "buttons" }]) {
                let id = if grid { strv(b) } else { strv(&b[0]) };
                let name = spec()["names"][id].as_str().unwrap_or(id);
                let on = ids.iter().any(|v| v == id);
                let note = match (grid, on) {
                    (true, true) => "Shown",
                    (true, false) => "Hidden",
                    (false, true) => "On",
                    _ => "Off",
                };
                v.push(Tile::new(name, ToggleShortcut(grid, id.into())).note(note));
            }
            if grid {
                "Large quick settings shortcuts"
            } else {
                let shortcuts = list(&cfg["ccApps"]);
                for id in shortcuts.iter().filter_map(Value::as_str) {
                    v.push(
                        Tile::new(
                            &format!("{} (app)", title(id)),
                            Save("ccApps", toggle(shortcuts.to_vec(), id)),
                        )
                        .note("Remove"),
                    );
                }
                v.push(Tile::new("+ Add an app shortcut", Show(Options(AddApp))).note("›"));
                "Quick settings buttons"
            }
        }
        AddApp => {
            for a in apps {
                let id = strv(&a["id"]);
                if id.is_empty() {
                    continue;
                }
                let has = list(&cfg["ccApps"]).iter().any(|v| v == id);
                v.push(Tile::new(&title(id), AddShortcut(id.into())).note(if has {
                    "Added ✓"
                } else {
                    ""
                }));
            }
            "Add an app to quick settings"
        }
        Hidden => {
            for id in list(&cfg["hiddenLauncherApps"])
                .iter()
                .filter_map(Value::as_str)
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
            "Switch profile"
        }
        Picture => return crate::picture::menu(data),
        Rotation => {
            let r = &get(data, "walls")["rotation"];
            if r.is_object() {
                for (k, label) in [
                    ("enabled", "Rotate wallpapers"),
                    ("minutes", "Change every"),
                    ("category", "Wallpaper category"),
                    ("random", "Random order"),
                ] {
                    if matches!(k, "enabled" | "random") {
                        let on = r[k] == true;
                        v.push(Tile::new(label, Rotate(k, json!(!on))).note(if on {
                            "On"
                        } else {
                            "Off"
                        }));
                    } else {
                        let current = rotation_values(k)
                            .into_iter()
                            .find(|(id, _)| id == &r[k])
                            .map_or("", |(_, label)| label);
                        v.push(Tile::new(label, Show(Options(RotateBy(k)))).note(current))
                    }
                }
            }
            "Wallpaper rotation"
        }
        RotateBy(k) => {
            let r = &get(data, "walls")["rotation"];
            for (id, name) in rotation_values(k) {
                let check = if id == r[k] { "✓" } else { "" };
                v.push(Tile::new(name, Rotate(k, id)).note(check));
            }
            if k == "minutes" {
                "Change every"
            } else {
                "Wallpaper category"
            }
        }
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
            v.push(Tile::new("Turn TV off now", Show(Options(Power))).note("›"));
            "Turn off at"
        }
        Power => {
            v.push(Tile::new("Cancel", ClosePanel));
            v.push(Tile::new("Turn off", ConfirmPower));
            "Turn off the TV now?"
        }
        Saver => {
            for (name, title) in [
                ("off", "0 fireworks · black screen"),
                ("calm", "Calm, one at a time"),
                ("slow", "One at a time"),
                ("normal", "Normal"),
                ("lively", "Lively"),
            ] {
                let active = cfg["fwSpeed"].as_str().unwrap_or("slow") == name;
                v.push(Tile::new(title, StartSaver(Some(name))).note(if active {
                    "✓"
                } else {
                    ""
                }));
            }
            for (key, label, default) in [
                ("idleSeconds", "Starts after", 15),
                ("pausedIdleSeconds", "After a title is paused", 15),
            ] {
                let n = cfg[key].as_u64().unwrap_or(default).to_string();
                let name = crate::settings::choices(key, cfg)
                    .into_iter()
                    .find(|(id, _)| *id == n)
                    .map(|(_, s)| s)
                    .unwrap_or("Custom");
                v.push(Tile::new(label, Choice(key)).note(name));
            }
            v.push(Tile::new("Start now", StartSaver(None)).note("›"));
            "Screensaver"
        }
        Zones(key) => {
            let current = cfg[key].as_str().unwrap_or("");
            for (id, label) in crate::settings::choices(key, cfg) {
                v.push(Tile::new(label, SetZone(key, id)).note(if id == current {
                    "✓"
                } else {
                    ""
                }));
            }
            if key == "clockZone" {
                "Second clock"
            } else {
                "Second clock in Quick Settings"
            }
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

fn rotation_values(k: &str) -> Vec<(Value, &'static str)> {
    if k == "minutes" {
        [
            (1, "1 minute"),
            (5, "5 minutes"),
            (15, "15 minutes"),
            (30, "30 minutes"),
            (60, "1 hour"),
            (180, "3 hours"),
            (360, "6 hours"),
            (720, "12 hours"),
            (1440, "1 day"),
        ]
        .into_iter()
        .map(|(n, s)| (json!(n), s))
        .collect()
    } else {
        crate::model::FILTERS
            .iter()
            .map(|(id, name)| {
                (
                    json!(id),
                    if *id == "favorites" {
                        "Favorites"
                    } else {
                        *name
                    },
                )
            })
            .collect()
    }
}
