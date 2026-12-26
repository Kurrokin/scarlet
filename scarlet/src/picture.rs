//! Shared preset selection for the drawer and the picture mode list.
use crate::{
    customize::spec,
    model::{get, list, strv, Action::*, Data, Row, Tile},
};
use serde_json::{json, Value};
fn contains(v: &Value, id: &str) -> bool {
    list(v).iter().any(|v| v == id)
}
pub fn presets(d: &Data) -> (Vec<Value>, Option<usize>) {
    let cfg = get(d, "settings");
    let p = get(d, "picture");
    let modes = &p["modes"];
    let mut options: Vec<Value> = if cfg["picturePresets"].is_array() {
        list(&cfg["picturePresets"])
            .iter()
            .filter(|v| v["mode"].is_string() && contains(modes, strv(&v["mode"])))
            .cloned()
            .collect()
    } else {
        list(modes)
            .iter()
            .filter_map(Value::as_str)
            .map(|id| json!({"mode":id,"id":id,"name":spec()["modes"][id]}))
            .collect()
    };
    options.retain(|v| !contains(&cfg["pictureHidden"], strv(&v["id"])));
    let current = options
        .iter()
        .enumerate()
        .filter(|(_, v)| v["mode"] == p["pictureMode"])
        .min_by_key(|(_, v)| {
            if p["presetId"].is_string() && p["presetId"] == v["id"] {
                0
            } else if v["backlight"] == p["backlight"] {
                1
            } else if v["backlight"].is_null() {
                2
            } else {
                3 + v["backlight"]
                    .as_i64()
                    .unwrap_or(0)
                    .abs_diff(p["backlight"].as_i64().unwrap_or(0))
                    .min(100)
            }
        })
        .map(|(i, _)| i);
    (options, current)
}

/// The name of a picture mode without the kind of picture it is for: "hdrCinema" and "dolbyHdrCinema" are "cinema" (as scarletd/src/picture.rs).
pub fn base(raw: &str) -> String {
    let rest = raw.strip_prefix("dolbyHdr").or_else(|| raw.strip_prefix("hdr")).unwrap_or(raw);
    let mut c = rest.chars();
    let b = if rest.len() < raw.len() { c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect()) } else { rest.to_owned() };
    if b == "normal" { "standard".into() } else { b }
}
pub fn all(data: &Data) -> Vec<Value> {
    let cfg = get(data, "settings");
    let pic = get(data, "picture");
    if cfg["picturePresets"].is_array() {
        return list(&cfg["picturePresets"])
            .iter()
            .filter(|v| v["mode"].is_string() && v["id"].is_string())
            .cloned()
            .collect();
    }
    let mut result = vec![];
    let mut seen = std::collections::HashSet::new();
    for source in [
        &pic["modes"],
        &pic["allModes"]["sdr"],
        &pic["allModes"]["hdr"],
        &pic["allModes"]["dolby"],
    ] {
        for mode in list(source).iter().filter_map(Value::as_str) {
            if seen.insert(mode) {
                result.push(json!({"id":mode,"mode":mode,"name":spec()["modes"][mode].as_str().unwrap_or(mode)}))
            }
        }
    }
    result
}
pub fn menu(data: &Data) -> Row {
    let cfg = get(data, "settings");
    let pic = get(data, "picture");
    let show = cfg["pictureShowAll"] == true;
    let (shown, selected) = presets(data);
    let active = selected.map(|i| &shown[i]["id"]);
    let mut items = vec![];
    let mut at = 0;
    for p in all(data) {
        let id = strv(&p["id"]);
        let mode = strv(&p["mode"]);
        let available = contains(&pic["modes"], mode);
        let hidden = contains(&cfg["pictureHidden"], id);
        if !show && (!available || hidden) {
            continue;
        }
        let note = if active == Some(&p["id"]) {
            at = items.len();
            "✓".into()
        } else if !available {
            let ranges = [("sdr", "SDR"), ("hdr", "HDR"), ("dolby", "Dolby Vision")]
                .iter()
                .filter_map(|(k, v)| contains(&pic["allModes"][k], mode).then_some(*v))
                .collect::<Vec<_>>();
            if ranges.is_empty() {
                "Not on this TV".into()
            } else {
                ranges.join(" · ")
            }
        } else if hidden {
            "Hidden".into()
        } else {
            String::new()
        };
        items.push(Tile::new(p["name"].as_str().unwrap_or(mode), Preset(id.to_owned())).note(&note))
    }
    items.push(
        Tile::new(
            "Add current picture as preset",
            Type(json!({"for":"preset"})),
        )
        .note("+"),
    );
    items.push(
        {
            let mut t = Tile::new("Show all presets", Save("pictureShowAll", json!(!show)));
            (t.toggle, t.checked) = (true, show);
            t
        },
    );
    items.push(Tile::new("Advanced picture settings", AdvancedPicture).note("›"));
    let mut row = Row::new("Picture mode", items);
    row.at = at;
    row
}
pub fn change(p: &Value) -> Value {
    let mut v = json!({"pictureMode":p["mode"],"presetId":p["id"]});
    if p["backlight"].is_number() {
        v["backlight"] = p["backlight"].clone()
    }
    v
}
