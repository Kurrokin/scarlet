//! The TV's own settings as pages of switches, choices and bars (tv/tv-settings.js; the pages themselves are in tables.json). A change is
//! written, read back and compared, and the value before the first change is kept for "Undo all changes made here".
//! Two styles of menu show them: the pages of TV settings (tvPages) and the menu of an input (hdmiPages). Both name the same settings and
//! come through the same functions here, so what is changed in one is changed in the other, and one undo takes back both.
use crate::{base::{lock, sleep}, core, log, luna, picture, store::{self, list, tables}};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, sync::Mutex};

const SERVICE: &str = "luna://com.webos.settingsservice/";
const BEFORE: &str = "tv-settings-before.json";
fn items(page: &Value) -> impl Iterator<Item = &'static Value> + '_ {
    let id = page["id"].as_str().unwrap_or("").to_owned();
    pages().iter().filter(move |p| p["id"] == id.as_str()).flat_map(|p| list(&p["items"]))
}
fn pages() -> &'static [Value] {
    list(&tables()["tvPages"])
}
fn id(item: &Value) -> &str {
    item["id"].as_str().unwrap_or("")
}
/// Every setting there is, with the page that decides how it is shown.
fn all() -> impl Iterator<Item = (&'static str, &'static Value)> {
    pages().iter().flat_map(|p| list(&p["items"]).iter().map(|i| (p["id"].as_str().unwrap_or(""), i))).chain(list(&tables()["tvMore"]).iter().map(|i| ("more", i)))
}
fn find(name: &str) -> Option<(&'static str, &'static Value)> {
    all().find(|(_, i)| i["id"] == name)
}
/// What stands for a setting now. Game Optimizer has a contrast, a black level, a colour and a sharpness of its own, and TruMotion is kept
/// for each app: both styles of the menus show and write that one. It says whose place it takes (`as`, see `shape_as`).
fn stand_in(item: &'static Value, game: bool) -> &'static Value {
    let other = match id(item) {
        "picture.truMotionMode" => "picture.motionOfApp",
        i if game => tables()["tvTwins"][i].as_str().unwrap_or(""),
        _ => "",
    };
    find(other).map_or(item, |f| f.1)
}
/// The keys of the TV a setting reads: its own, or those its value is worked out from.
fn keys_of(item: &'static Value) -> Vec<String> {
    let (category, key) = split(id(item));
    if item["needs"].is_array() {
        return store::strings(&item["needs"]).map(|k| format!("{category}.{k}")).collect();
    }
    vec![format!("{category}.{}", item["key"].as_str().unwrap_or(key))]
}
/// Where the value of a setting lies now: under which key, and at which place when that holds a list.
fn spot(item: &Value, now: &HashMap<String, Found>) -> Option<(String, Option<usize>)> {
    let (category, key) = split(id(item));
    let how = &item["in"];
    if !how.is_object() {
        return Some((format!("{category}.{}", item["key"].as_str().unwrap_or(key)), None));
    }
    let word = |k: &str| now.get(&format!("{category}.{k}")).map(|f| text(&f.value)).unwrap_or_default();
    if let Some(of) = how["colour"].as_str() {
        let colour = word("colorManagementColorSystem");
        let mut c = colour.chars();
        let colour: String = c.next()?.to_uppercase().chain(c).collect();
        return Some((format!("{category}.{of}{colour}"), None));
    }
    let method = word("whiteBalanceMethod");
    let ten = if method.starts_with("10") { "10pt" } else { "" };
    let code = method.ends_with("code");
    let point = format!("{}{ten}", if code { "whiteBalanceCodeValue" } else { "whiteBalanceIre" });
    let of = how["list"].as_str();
    if method == "2" {
        let Some(_) = of else { return Some((format!("{category}.whiteBalancePoint"), None)) };
        let end = if word("whiteBalancePoint") == "low" { "Offset" } else { "Gain" };
        return how["two"].as_str().filter(|t| !t.is_empty()).map(|two| (format!("{category}.{two}{end}"), None));
    }
    let Some(of) = of else { return Some((format!("{category}.{point}"), None)) };
    let at = if code { word(&point).parse().ok()? } else {
        let f = now.get(&format!("{category}.{point}"))?;
        known(&f.desc["values"])?.iter().position(|v| *v == text(&f.value))?
    };
    Some((format!("{category}.{of}{ten}"), Some(at)))
}
/// The values the TV names for a key, those it hides left out.
fn known(v: &Value) -> Option<Vec<String>> {
    if v["array"].is_array() {
        Some(list(&v["array"]).iter().map(text).collect())
    } else if v["arrayExt"].is_array() {
        Some(list(&v["arrayExt"]).iter().filter(|x| x["visible"] != false).map(|x| text(&x["value"])).collect())
    } else {
        None
    }
}
/// What was found for a setting: with its one number instead of the list it stands in.
fn resolve(item: &Value, all: &HashMap<String, Found>) -> Option<(Found, String, Option<usize>)> {
    let (key, at) = spot(item, all)?;
    let mut f = all.get(&key)?.clone();
    if let Some(i) = at {
        f.value = f.value.get(i)?.clone()
    } else if item["in"]["point"] == true && f.desc["key"].as_str().is_some_and(|k| k.contains("CodeValue")) && known(&f.desc["values"]).is_none() {
        return None;
    }
    Some((f, key, at))
}
fn split(id: &str) -> (&str, &str) {
    id.split_once('.').unwrap_or((id, ""))
}
/// A value as JavaScript writes it.
fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), plain),
        v => v.to_string(),
    }
}
fn plain(n: f64) -> String {
    if n.fract() == 0. && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }
}
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse().ok(),
        _ => None,
    }.filter(|n: &f64| n.is_finite())
}
fn num(n: f64) -> Value {
    if n.fract() == 0. { json!(n as i64) } else { json!(n) }
}
#[derive(Default, Clone)]
struct Found {
    value: Value,
    desc: Value,
    dimension: Value,
}
/// Some keys are kept for each app: the TV asks which.
fn ask(category: &str, keys: &[&str], app: &str) -> Value {
    let mut b = json!({"category":category,"keys":keys});
    if !app.is_empty() {
        b["app_id"] = json!(app)
    }
    b
}
fn values(category: &str, keys: &[&str], app: &str) -> (Map<String, Value>, Value) {
    let mut r = luna::call_for(&format!("{SERVICE}getSystemSettings"), ask(category, keys, app), 4000);
    // A key this TV does not have makes the answer a refusal; what it has is in it all the same.
    if r["returnValue"] == false && !r["errorKey"].is_array() {
        return (Map::new(), Value::Null);
    }
    (r["settings"].as_object().cloned().unwrap_or_default(), r["dimension"].take())
}
/// Keys this TV does not have spoil the answer for their whole category. Two misses, as one can be a slow answer.
static MISSES: Mutex<Option<HashMap<String, u8>>> = Mutex::new(None);
fn load(items: &[&'static Value]) -> HashMap<String, Found> {
    let front = core::front();
    let mut wanted: Vec<(String, &str)> = vec![];
    for i in items {
        let app = if i["app"] == true { front.as_str() } else { "" };
        for k in keys_of(i) {
            if !wanted.iter().any(|w| w.0 == k && w.1 == app) {
                wanted.push((k, app))
            }
        }
    }
    let mut groups: Vec<(&str, &str, Vec<&str>)> = vec![];
    {
        let misses = lock(&MISSES);
        for (id, app) in &wanted {
            if misses.as_ref().and_then(|m| m.get(id)).is_some_and(|n| *n > 1) {
                continue;
            }
            let (c, k) = split(id);
            match groups.iter_mut().find(|g| g.0 == c && g.1 == *app) {
                Some(g) => g.2.push(k),
                None => groups.push((c, app, vec![k])),
            }
        }
    }
    std::thread::scope(|s| {
        let asked: Vec<_> = groups.iter().map(|(category, app, keys)| s.spawn(move || {
            let desc = s.spawn(move || luna::call(&format!("{SERVICE}getSystemSettingDesc"), ask(category, keys, app)));
            let (mut now, dimension) = values(category, keys, app);
            if now.is_empty() && keys.len() > 1 {
                for k in keys {
                    now.extend(values(category, &[k], app).0)
                }
                if !now.is_empty() && app.is_empty() {
                    let mut misses = lock(&MISSES);
                    for k in keys.iter().filter(|k| !now.contains_key(**k)) {
                        *misses.get_or_insert_default().entry(format!("{category}.{k}")).or_default() += 1
                    }
                }
            }
            let desc = desc.join().unwrap_or_default();
            keys.iter().map(|k| (format!("{category}.{k}"), Found {
                value: now.get(*k).cloned().unwrap_or_default(),
                desc: list(&desc["results"]).iter().find(|d| d["key"] == *k).cloned().unwrap_or_default(),
                dimension: dimension.clone(),
            })).collect::<Vec<_>>()
        })).collect();
        asked.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    })
}
/// What the launcher draws for one key. None when this TV does not have it.
fn shape(item: &Value, page: &str, f: &Found) -> Option<Value> {
    if f.value.is_null() || f.value.is_object() || f.value.is_array() {
        return None;
    }
    let v = &f.desc["values"];
    let off = matches!(page, "picture" | "motion" | "sound" | "more" | "menu") && f.desc["ui"]["active"] == false;
    let mut out = json!({"id":item["id"],"title":item["title"],"about":item["about"],"kind":item["kind"],"off":off});
    let now = text(&f.value);
    match item["kind"].as_str()? {
        "range" => {
            let (min, max, value) = (number(&v["range"]["min"])?, number(&v["range"]["max"])?, number(&f.value)?);
            if max <= min {
                return None;
            }
            let step = number(&v["range"]["interval"]).filter(|s| *s != 0.).unwrap_or(1.);
            for (k, n) in [("min", min), ("max", max), ("step", step), ("value", value)] {
                out[k] = num(n)
            }
            out["label"] = json!(plain(value))
        }
        "switch" => {
            let on = match now.as_str() {
                "on" | "true" => true,
                "off" | "false" => false,
                _ => return None,
            };
            out["value"] = json!(on);
            out["label"] = json!(if on { "On" } else { "Off" })
        }
        _ => {
            let labels = item["labels"].as_object()?;
            // Only values both this list and the TV know; the one in use always shows.
            let mut ids: Vec<String> = known(v).map_or_else(|| labels.keys().cloned().collect(), |k| k.into_iter().filter(|id| labels.contains_key(id)).collect());
            if !ids.contains(&now) {
                ids.insert(0, now.clone())
            }
            let label = |id: &str| labels.get(id).cloned().unwrap_or_else(|| json!(id));
            out["label"] = label(&now);
            out["choices"] = ids.iter().map(|id| json!([id, label(id)])).collect();
            out["value"] = json!(now)
        }
    }
    Some(out)
}
/// The same for the one that stands in for `listed`, with the name the lists know.
fn shape_as(item: &Value, listed: &Value, page: &str, f: &Found) -> Option<Value> {
    let mut v = shape(item, page, f)?;
    if item["id"] != listed["id"] {
        v["as"] = listed["id"].clone()
    }
    Some(v)
}
fn before() -> Map<String, Value> {
    store::object(BEFORE)
}
/// LG's own mark on a picture mode that was changed. It goes along with a change and is none by itself.
const MARK: &str = "picture.pictureSettingModified";
/// How many settings "Undo" would put back.
pub fn changed() -> usize {
    before().values().filter(|v| v["id"] != MARK).count()
}
/// Keeps what a key held before its first change, where that belongs: only the parts of the place the key depends on.
fn keep_before(old: &mut Map<String, Value>, key: &str, f: &Found, app: &str) {
    let dimension = place(f);
    let mut name = if dimension.is_empty() { key.to_owned() } else { format!("{key}@{}", Value::Object(dimension.clone())) };
    if !app.is_empty() {
        name.push_str(&format!("#{app}"))
    }
    if old.contains_key(&name) {
        return;
    }
    let mut v = json!({"id":key,"dimension":dimension,"value":f.value});
    if !app.is_empty() {
        v["app"] = json!(app)
    }
    old.insert(name, v);
}
fn place(f: &Found) -> Map<String, Value> {
    store::strings(&f.desc["dimension"]).filter_map(|p| Some((p.to_owned(), f.dimension.get(p)?.clone()))).collect()
}
/// One page, or all of them, and the picture these values belong to: `write` wants to hear it with a change.
pub fn read(page: &str) -> Value {
    // Another app came in front while the TV was asked: then the values can be of both, and the TV is asked once more. When that happens
    // again, the page says which app it began with, so a change of it is refused.
    let (v, whole) = read_once(page);
    if whole { v } else { read_once(page).0 }
}
fn read_once(page: &str) -> (Value, bool) {
    let front = core::front();
    let wanted: Vec<&Value> = pages().iter().filter(|p| page.is_empty() || p["id"] == page).collect();
    let mut all: Vec<&'static Value> = wanted.iter().flat_map(|p| items(p)).collect();
    all.extend(all.clone().into_iter().map(|i| stand_in(i, true)).collect::<Vec<_>>());
    all.extend(find("picture.pictureMode").map(|f| f.1));
    let found = load(&all);
    let modes = found.get("picture.pictureMode").cloned().unwrap_or_default();
    let mode = text(&modes.value);
    let game = picture::base(&mode) == "game";
    let pages: Vec<Value> = wanted.iter().filter_map(|p| {
        let shown: Vec<Value> = items(p).filter_map(|listed| {
            let i = stand_in(listed, game);
            shape_as(i, listed, p["id"].as_str()?, &resolve(i, &found)?.0)
        }).collect();
        (!shown.is_empty()).then(|| json!({"id":p["id"],"title":p["title"],"items":shown}))
    }).collect();
    let mut v = json!({"pages":pages,"changed":changed()});
    let whole = core::front() == front;
    v["front"] = json!(front);
    if whole && !modes.value.is_null() {
        (v["place"], v["mode"]) = (json!(place(&modes)), json!(mode))
    }
    (v, whole)
}
/// Which HDMI input is on the screen, 0 for none.
fn port_in_front() -> u64 {
    core::front().strip_prefix("com.webos.app.hdmi").and_then(|n| n.parse().ok()).filter(|n| (1..=4).contains(n)).unwrap_or(0)
}
/// What the quick view of an input's menu shows, for a film and for a game.
const QUICK: [&str; 9] = ["picture.backlight", "picture.pictureMode", "sound.soundMode", "picture.hdrDynamicToneMapping", "other.blackStabilizer", "other.gameGenre", "other.inputOptimization",
    "other.fpsCounter", "sound.soundOutput"];
/// One page of an input's menu, or its quick view with the pinned settings (`ids`). `port` 0: whatever is on the screen. The picture's
/// settings belong to what is on the screen: for another input they say so (`here`), and nothing of them can be changed.
pub fn menu(page: &str, port: u64, ids: &str) -> Option<Value> {
    let app = core::front();
    let front = port_in_front();
    let here = port == 0 || port == front;
    let port = if port == 0 { front } else { port };
    let quick = page == "quick" || page == "pins";
    let spec = list(&tables()["hdmiPages"]).iter().find(|p| p["id"] == page);
    let rows: Vec<Value> = if quick {
        let mut v: Vec<Value> = if page == "quick" { QUICK.iter().map(|i| json!(i)).collect() } else { vec![] };
        for i in ids.split(',').filter(|i| pinnable(i)) {
            if !v.iter().any(|x| x == i) {
                v.push(json!(i))
            }
        }
        v
    } else {
        list(&spec?["rows"]).to_vec()
    };
    let mut items: Vec<&'static Value> = rows.iter().filter_map(|r| Some(find(r.as_str()?)?.1)).filter(|i| i["port"].as_u64().is_none_or(|p| p == port)).collect();
    items.extend(items.clone().into_iter().map(|i| stand_in(i, true)).collect::<Vec<_>>());
    let mode = find("picture.pictureMode")?.1;
    if !items.iter().any(|i| id(i) == "picture.pictureMode") {
        items.push(mode)
    }
    let found = load(&items);
    let modes = found.get("picture.pictureMode").cloned().unwrap_or_default();
    let now = text(&modes.value);
    let game = picture::base(&now) == "game";
    let shown: Vec<Value> = rows.iter().filter_map(|r| {
        let Some(name) = r.as_str() else { return Some(r.clone()) };
        let listed = find(name)?.1;
        let item = stand_in(listed, game);
        if item["port"].as_u64().is_some_and(|p| p != port) {
            return None;
        }
        let (f, ..) = resolve(item, &found)?;
        // What this TV does not offer it hides itself. The points of the white balance are always hidden and still work.
        if f.desc["ui"]["visible"] == false && item["in"].is_null() {
            return None;
        }
        let mut v = shape_as(item, listed, "menu", &f)?;
        // Kept for each input: these are the values of the one on the screen.
        if !here && (item["app"] == true || store::strings(&f.desc["dimension"]).any(|d| matches!(d, "input" | "gameInput" | "audioInput"))) {
            v["away"] = json!(true)
        }
        Some(v)
    }).collect();
    Some(json!({"page":page,"port":port,"here":here,"front":front,"game":game,"mode":now,"range":range_word(&now, &modes),"place":place(&modes),"app":app,"items":shown,"changed":changed()}))
}
fn range_word(mode: &str, f: &Found) -> &'static str {
    let d = f.dimension["dynamicRange"].as_str().unwrap_or("").to_ascii_lowercase();
    if mode.starts_with("dolbyHdr") || d.starts_with("dolby") { "Dolby Vision" } else if mode.starts_with("hdr") || d.starts_with("hdr") || d.starts_with("hlg") { "HDR" } else { "SDR" }
}
/// Settings that make sense alone in the quick view.
pub fn pinnable(name: &str) -> bool {
    find(name).is_some_and(|(_, i)| i["needs"].is_null()) && !QUICK.contains(&name) && !name.starts_with("network.") && name != "picture.colorManagementColorSystem"
}
/// Writes one value. Some factory values are not among those the TV takes: then exactly that key is reset, which gives the same value.
fn put(item: &Value, name: &str, value: &Value, dimension: Option<&Value>, app: &str) -> Value {
    if let Some(write) = item["write"].as_array() {
        return luna::call(write[0].as_str().unwrap_or(""), json!({write[1].as_str().unwrap_or(""):value}));
    }
    let (category, key) = split(name);
    let ask = |method: &str, mut body: Value| {
        body["category"] = json!(category);
        // Kept for each app: LG's own pages say it this way.
        if !app.is_empty() {
            body["current_app"] = json!(true);
        }
        if let Some(d) = dimension.filter(|d| d.as_object().is_some_and(|d| !d.is_empty())) {
            body["dimension"] = d.clone()
        }
        luna::call(&format!("{SERVICE}{method}"), body)
    };
    let r = ask("setSystemSettings", json!({"settings":{key:value}}));
    // Only the undo resets: a change the TV refuses stays refused.
    if r["returnValue"] != false || dimension.is_none() || ask("getSystemSettingFactoryValue", json!({"keys":[key]}))["settings"][key] != *value {
        return r;
    }
    ask("resetSystemSettings", json!({"keys":[key]}))
}
static ONE: Mutex<()> = Mutex::new(());
/// Said to the menu whose picture has gone: it reads its page again.
pub const MOVED: &str = "The picture changed meanwhile";
/// `at`: the place the viewer saw the value in, as `menu` gave it. When the TV has gone to another input, range or picture mode since, the
/// change would land there: then nothing is written.
/// The write itself names no place, as LG's own pages do not: the TV then shows the new value at once. So the last look at what is in
/// front is right before it.
pub fn write(name: &str, value: &Value, at: &Value) -> Result<Value, String> {
    let _one = lock(&ONE);
    let front = core::front();
    if at["front"].as_str().is_some_and(|f| f != front) {
        return Err(MOVED.into());
    }
    let (page, item) = find(name).ok_or("Not a setting this page has")?;
    let page = if page == "more" || at["port"].is_u64() { "menu" } else { page };
    if item["port"].is_u64() && !at["port"].is_null() && item["port"] != at["port"] {
        return Err("Not a setting of this input".into());
    }
    let mut wanted = vec![item];
    let mode = find("picture.pictureMode").ok_or("No picture mode")?.1;
    if at.is_object() && name != "picture.pictureMode" {
        wanted.push(mode)
    }
    let all = load(&wanted);
    let (found, key, slot) = resolve(item, &all).ok_or("This TV does not have that setting")?;
    let whole = all[&key].clone();
    // What is the same everywhere, such as the standby light, belongs to no picture.
    // When the TV does not say what a value depends on, it can be all of it.
    let unknown = whole.desc.is_null();
    let depends: Vec<&str> = store::strings(&whole.desc["dimension"]).collect();
    if let Some(seen) = at["place"].as_object().filter(|_| unknown || !depends.is_empty() || item["app"] == true) {
        let modes = all.get("picture.pictureMode").ok_or("The TV did not answer")?;
        let now = place(modes);
        let by_mode = unknown || depends.contains(&"pictureMode") || name == "picture.pictureMode";
        if by_mode && at["mode"].as_str().is_some_and(|m| text(&modes.value) != m) || seen.iter().any(|(k, v)| now.get(k).is_some_and(|n| n != v)) {
            return Err(MOVED.into());
        }
    }
    let app = if item["app"] == true { front.clone() } else { String::new() };
    let now = shape(item, page, &found).ok_or("This TV does not have that setting")?;
    let next = match item["kind"].as_str().unwrap_or("") {
        "range" => {
            let n = number(value).map(f64::round).filter(|n| (now["min"].as_f64().unwrap()..=now["max"].as_f64().unwrap()).contains(n)).ok_or("Out of range")?;
            num(n)
        }
        "switch" => {
            let on = value.as_bool().ok_or("On or off")?;
            if matches!(text(&found.value).as_str(), "true" | "false") { json!(on) } else { json!(if on { "on" } else { "off" }) }
        }
        _ => {
            let t = text(value);
            if !list(&now["choices"]).iter().any(|c| c[0] == t.as_str()) {
                return Err("This TV does not offer that".into());
            }
            json!(t)
        }
    };
    // The type the TV itself uses for this key.
    let next = match &found.value {
        Value::String(_) => json!(text(&next)),
        Value::Number(_) => number(&next).map_or(next, num),
        _ => next,
    };
    if next == found.value {
        return Ok(json!({ "item": now }));
    }
    // A list goes as a whole, with its one number changed.
    let sent = match slot {
        Some(i) => {
            let mut v = whole.value.clone();
            v[i] = next.clone();
            v
        }
        None => next.clone(),
    };
    let mut old = before();
    let kept = old.clone();
    keep_before(&mut old, &key, &whole, &app);
    // LG marks a picture mode that differs from its own: "Reset" and "Copy" of its menus look at that.
    let marks = key.starts_with("picture.") && key != "picture.pictureMode" && place(&whole).contains_key("pictureMode");
    let mark = if marks { marked(&whole, &mut old)? } else { None };
    store::save(BEFORE, &Value::Object(old));
    if core::front() != front {
        store::save(BEFORE, &Value::Object(kept));
        return Err(MOVED.into());
    }
    let r = put(item, &key, &sent, None, &app);
    if r["returnValue"] == false {
        // Nothing of it is to be undone.
        store::save(BEFORE, &Value::Object(kept));
        log!("TV setting {name} refused: {}", luna::why(&r));
        return Err("The TV refused the change".into());
    }
    // Some keys settle a moment later.
    let mut after = Found::default();
    for wait in [0, 150, 400] {
        sleep(wait);
        after = resolve(item, &load(&[item])).map(|r| r.0).unwrap_or_default();
        if after.value == next {
            break;
        }
    }
    log!("TV setting {name} {} -> {}", found.value, after.value);
    if let Some(all) = mark {
        put_marks(&whole.dimension["input"], all)
    }
    let mut answer = json!({"item":shape(item, page, &after),"taken":after.value == next});
    if name == "picture.pictureMode" {
        picture::eco_light(picture::base(&text(&after.value)) == "eco", true);
        // Home's own mode is also the one between a game input and Home.
        if core::is_home(&core::front()) {
            crate::small::steady::follow()
        }
    }
    if matches!(name, "picture.pictureMode" | "picture.backlight") {
        // Quick Settings shows them too.
        picture::forget_light();
        answer["picture"] = json!(true)
    }
    Ok(answer)
}
/// LG keeps one list for each input: this one goes back to the input it was read from, whatever is on the screen by now.
fn put_marks(input: &Value, all: Value) {
    let mut p = json!({"category":"picture","settings":{"pictureSettingModified":all}});
    if input.is_string() {
        p["dimension"] = json!({"input":input})
    }
    luna::call(&format!("{SERVICE}setSystemSettings"), p);
}
/// The TV's list of changed picture modes with this one in it; None when it is there, or the TV has no such list. Its answer says which
/// picture is on the screen by now, too: with another one than `whole` nothing may be written.
fn marked(whole: &Found, old: &mut Map<String, Value>) -> Result<Option<Value>, String> {
    let whole = &whole.dimension;
    // The list alone depends on the input only, and the TV then says no more than that: the mode is asked for with it.
    let (now, dimension) = values("picture", &["pictureSettingModified", "pictureMode"], "");
    let other = |now: &Value, k: &str| now.is_string() && whole[k].is_string() && *now != whole[k];
    if ["input", "dynamicRange"].iter().any(|k| other(&dimension[*k], k)) || now.get("pictureMode").is_some_and(|m| other(m, "pictureMode")) {
        return Err(MOVED.into());
    }
    let mode = &text(&whole["pictureMode"]);
    let Some(mut all) = now.get("pictureSettingModified").cloned().filter(|a| !mode.is_empty() && a[mode] == false) else { return Ok(None) };
    keep_before(old, MARK, &Found { value: all.clone(), desc: json!({"dimension":["input"]}), dimension: json!({"input":dimension["input"]}) }, "");
    all[mode] = json!(true);
    Ok(Some(all))
}
/// Every setting of a picture mode, as it is now: what a reset takes away and a copy carries on. With the place it is in, which must be
/// the one the viewer was asked about (`at`).
fn of_mode(at: &Value) -> Result<(HashMap<String, Found>, String, String), String> {
    // Without a place nobody was asked about this picture.
    if !at.is_object() {
        return Err(MOVED.into());
    }
    let (found, input, mode) = this_mode().ok_or("The TV did not say which picture mode this is")?;
    let same = |seen: &Value, now: &str| seen.as_str().is_none_or(|s| s == now);
    if same(&at["place"]["input"], &input) && same(&at["mode"], &mode) && same(&at["front"], &core::front()) { Ok((found, input, mode)) } else { Err(MOVED.into()) }
}
fn this_mode() -> Option<(HashMap<String, Found>, String, String)> {
    let items: Vec<&'static Value> = all().map(|a| a.1).filter(|i| id(i).starts_with("picture.") && i["app"] != true).collect();
    let mut found = load(&items);
    let (input, mode) = { let f = found.get("picture.contrast")?; (text(&f.dimension["input"]), text(&f.dimension["pictureMode"])) };
    found.retain(|_, f| !f.value.is_null() && place(f).contains_key("pictureMode"));
    (!input.is_empty() && !mode.is_empty() && input != "null" && mode != "null").then_some((found, input, mode))
}
/// The settings of the picture mode on the screen as LG made them, for this input alone. "Undo" brings back what was there.
pub fn reset(at: &Value) -> Result<Value, String> {
    let _one = lock(&ONE);
    let (found, input, mode) = of_mode(at)?;
    let isf = values("picture", &["isfMode"], "").0;
    if isf.get("isfMode").and_then(|m| m[&mode].as_str()).is_some_and(|m| m != "none") {
        return Err("A calibrator has locked this picture mode".into());
    }
    let mut old = before();
    let kept = old.clone();
    for (key, f) in &found {
        keep_before(&mut old, key, f, "")
    }
    let marks = values("picture", &["pictureSettingModified"], "");
    let marks = marks.0.get("pictureSettingModified").cloned().filter(|a| a[&mode] == true && marks.1["input"] == input.as_str());
    if let Some(all) = &marks {
        keep_before(&mut old, MARK, &Found { value: all.clone(), desc: json!({"dimension":["input"]}), dimension: json!({"input":input}) }, "")
    }
    store::save(BEFORE, &Value::Object(old));
    let r = luna::call(&format!("{SERVICE}resetSystemSettings"), json!({"category":"picture","dimension":{"input":input,"pictureMode":mode}}));
    picture::forget_light();
    if r["returnValue"] == false {
        store::save(BEFORE, &Value::Object(kept));
        return Err("The TV refused it".into());
    }
    if let Some(mut all) = marks {
        all[&mode] = json!(false);
        put_marks(&json!(input), all)
    }
    log!("picture mode {mode} of {input} is as LG made it");
    Ok(json!({"ok":true,"did":"reset"}))
}
/// The TV's own name of an input, as its settings know it ("hdmi3", or "hdmi3_pc" with a computer): learnt when the input is on the screen.
pub fn learn() {
    let port = port_in_front();
    if port == 0 {
        return;
    }
    let input = text(&values("picture", &["backlight"], "").1["input"]);
    if port == port_in_front() && input.starts_with(&format!("hdmi{port}")) {
        let mut all = store::remembered("portNames");
        if !all.is_object() {
            all = json!({})
        }
        all[port.to_string()] = json!(input);
        store::remember("portNames", all)
    }
}
/// The settings of this picture mode for the other HDMI inputs too. LG's own "Apply to all inputs" also writes to Home and the apps, and
/// cannot be taken back; here Home stays as it is, and "Undo" puts back every value.
pub fn copy(at: &Value) -> Result<Value, String> {
    let _one = lock(&ONE);
    let (found, input, mode) = of_mode(at)?;
    if port_in_front() == 0 {
        return Err("Open an HDMI input first".into());
    }
    let names = store::remembered("portNames");
    let others: Vec<String> = names.as_object().into_iter().flatten().filter_map(|(_, v)| v.as_str()).filter(|n| *n != input).map(str::to_owned).collect();
    if others.is_empty() {
        return Err("Open the other inputs once first".into());
    }
    let mut old = before();
    let mut done = 0;
    for to in &others {
        let at = json!({"input":to,"pictureMode":mode});
        let kept = old.clone();
        let mut there = Map::new();
        let keys: Vec<&str> = found.keys().map(|k| split(k).1).collect();
        let was = luna::call(&format!("{SERVICE}getSystemSettings"), json!({"category":"picture","keys":keys,"dimension":at}));
        for (key, f) in &found {
            let k = split(key).1;
            let before = &was["settings"][k];
            // Without the value it replaces it could not be put back.
            if before.is_null() || *before == f.value {
                continue;
            }
            keep_before(&mut old, key, &Found { value: before.clone(), desc: f.desc.clone(), dimension: at.clone() }, "");
            there.insert(k.to_owned(), f.value.clone());
        }
        store::save(BEFORE, &Value::Object(old.clone()));
        let set = |settings: Map<String, Value>| luna::call(&format!("{SERVICE}setSystemSettings"), json!({"category":"picture","dimension":at,"settings":settings}))["returnValue"] != false;
        // One value the TV does not take must not hold back the others.
        let ok = there.is_empty() || set(there.clone()) || there.into_iter().filter(|(k, v)| set(Map::from_iter([(k.clone(), v.clone())]))).count() > 0;
        done += usize::from(ok);
        if !ok {
            // Nothing of it is to be undone.
            old = kept;
            store::save(BEFORE, &Value::Object(old.clone()));
        }
        log!("picture mode {mode} of {input} copied to {to}{}", if ok { "" } else { ": refused" })
    }
    if done == 0 { Err("The TV refused it".into()) } else { Ok(json!({"ok":true,"did":"copy","inputs":done})) }
}
/// Puts back every value a change here replaced, where a value belongs to a picture mode or an input in that place.
pub fn undo() -> Value {
    let _one = lock(&ONE);
    let (mut left, mut done) = (Map::new(), 0);
    for (place, old) in before() {
        let name = old["id"].as_str().unwrap_or("");
        let none = json!({});
        let app = old["app"].as_str().unwrap_or("");
        // One this version does not know, or of an app that is not on the screen, waits for its time.
        let item = all().map(|a| a.1).find(|i| keys_of(i).iter().any(|k| k == name)).or((name == MARK).then_some(&none));
        let Some(item) = item.filter(|_| app.is_empty() || app == core::front()) else {
            left.insert(place, old);
            continue;
        };
        let at = if !old["dimension"].is_object() || !app.is_empty() { &none } else { &old["dimension"] };
        let r = put(item, name, &old["value"], Some(at), app);
        if r["returnValue"] == false {
            log!("TV setting {place} not put back: {}", luna::why(&r));
            left.insert(place, old);
        } else {
            done += 1
        }
    }
    let n = left.values().filter(|v| v["id"] != MARK).count();
    store::save(BEFORE, &Value::Object(left));
    picture::forget_light();
    picture::follow_eco();
    json!({"ok":n == 0,"done":done,"left":n})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn found(value: Value, values: Value) -> Found {
        Found { value, desc: json!({ "values": values }), dimension: Value::Null }
    }
    #[test]
    fn what_the_launcher_draws() {
        let range = json!({"id":"picture.backlight","kind":"range"});
        let r = shape(&range, "picture", &found(json!("45"), json!({"range":{"min":0,"max":100,"interval":1}}))).unwrap();
        assert_eq!((&r["value"], &r["label"], &r["step"]), (&json!(45), &json!("45"), &json!(1)));
        assert!(shape(&range, "picture", &found(json!("x"), json!({"range":{"min":0,"max":100}}))).is_none());
        let choice = json!({"id":"a.b","kind":"choice","labels":{"low":"Low","0":"Never"}});
        let c = shape(&choice, "general", &found(json!("odd"), json!({"array":["low","high",0]}))).unwrap();
        assert_eq!(c["choices"], json!([["odd", "odd"], ["low", "Low"], ["0", "Never"]]));
        assert_eq!(shape(&json!({"id":"a.b","kind":"switch"}), "general", &found(json!(true), Value::Null)).unwrap()["value"], true);
        assert!(shape(&choice, "general", &found(Value::Null, Value::Null)).is_none());
        assert!(pages().len() == 7 && pages().iter().all(|p| items(p).count() > 5));
    }
    #[test]
    fn every_row_of_the_menu_is_a_setting() {
        let mut ids = std::collections::HashSet::new();
        for (_, i) in all() {
            assert!(ids.insert(id(i)), "{} twice", id(i));
            assert!(i["title"].is_string() && i["about"].is_string(), "{i}")
        }
        for p in list(&tables()["hdmiPages"]) {
            for r in list(&p["rows"]) {
                assert!(r["act"].is_string() || find(r.as_str().unwrap()).is_some(), "{r}")
            }
        }
        for i in QUICK {
            assert!(find(i).is_some(), "{i}")
        }
        for (a, b) in tables()["tvTwins"].as_object().unwrap() {
            assert!(find(a).is_some() && find(b.as_str().unwrap()).is_some())
        }
    }
    type Store = std::sync::Arc<Mutex<Tv>>;
    /// A TV's settings service: values kept for each input and picture mode, and what was asked of it.
    struct Tv {
        input: String,
        mode: String,
        kept: HashMap<String, Value>,
        writes: Vec<Value>,
        /// Home comes in front as soon as this key is read: between the look at a value and its change.
        leave: &'static str,
        /// The same input goes over to a game as this key is read.
        turn: &'static str,
        refuse: bool,
        /// It does not say what its keys are.
        mute: bool,
    }
    const LISTS: [&str; 2] = ["whiteBalanceRed", "whiteBalanceRed10pt"];
    fn tv() -> (Store, luna::tests::Plugged) {
        let tv: Store = std::sync::Arc::new(Mutex::new(Tv { input: "hdmi3_pc".into(), mode: "cinema".into(), kept: HashMap::new(), writes: vec![], leave: "", turn: "", refuse: false, mute: false }));
        let mine = std::sync::Arc::clone(&tv);
        let plug = luna::tests::plug(move |uri, p| {
            let mut t = lock(&mine);
            let keys: Vec<String> = store::strings(&p["keys"]).map(str::to_owned).collect();
            let at = |t: &Tv| p["dimension"].as_object().map_or((t.input.clone(), t.mode.clone()), |d| {
                let word = |k: &str, other: &str| d.get(k).and_then(Value::as_str).unwrap_or(other).to_owned();
                (word("input", &t.input), word("pictureMode", &t.mode))
            });
            let first = |k: &str| match k {
                "whiteBalanceMethod" => json!("2"),
                "whiteBalancePoint" => json!("high"),
                "whiteBalanceIre" | "whiteBalanceIre10pt" => json!("100"),
                "whiteBalanceCodeValue" | "whiteBalanceCodeValue10pt" => json!("0"),
                "colorManagementColorSystem" => json!("red"),
                "pictureSettingModified" => json!({"cinema":false,"game":false}),
                "isfMode" => json!({}),
                "soundOutput" => json!("tv_speaker"),
                k if LISTS.contains(&k) => json!([0, 0, 0]),
                _ => json!("50"),
            };
            if uri.ends_with("getSystemSettingDesc") && t.mute {
                return json!({"returnValue":false});
            }
            if uri.ends_with("getSystemSettingDesc") {
                return json!({"returnValue":true,"results":keys.iter().map(|k| {
                    let values = match k.as_str() {
                        "whiteBalanceIre" | "whiteBalanceIre10pt" => json!({"array":["10","50","100"]}),
                        "whiteBalancePoint" => json!({"array":["low","high"]}),
                        "whiteBalanceMethod" => json!({"array":["2","10","22","10code"]}),
                        "pictureMode" => json!({"array":["cinema","game"]}),
                        "colorManagementColorSystem" => json!({"array":["red","blue"]}),
                        _ => json!({"range":{"min":-50,"max":100}}),
                    };
                    json!({"key":k,"dimension":if k == "pictureMode" { json!(["input"]) } else { json!(["input","pictureMode"]) },"values":values})
                }).collect::<Vec<_>>()});
            }
            if !t.turn.is_empty() && keys.iter().any(|k| k == t.turn) {
                (t.turn, t.mode) = ("", "game".into())
            }
            let (input, mode) = at(&t);
            if !t.leave.is_empty() && uri.ends_with("getSystemSettings") && keys.iter().any(|k| k == t.leave) {
                (t.leave, t.input) = ("", "default".into());
                core::core().front = crate::places::SCARLET.into()
            }
            // LG's list of changed modes is one for each input.
            let name = |k: &str| if k == "pictureSettingModified" { format!("{input}/{k}") } else { format!("{input}/{mode}/{k}") };
            if uri.ends_with("getSystemSettings") {
                let mut s = json!({});
                for k in &keys {
                    s[k] = if k == "pictureMode" { json!(t.mode) } else { t.kept.get(&name(k)).cloned().unwrap_or_else(|| first(k)) }
                }
                // As the C4 does it: only what these keys depend on.
                let mut d = json!({"input":input});
                if keys.iter().any(|k| k != "pictureSettingModified") {
                    d["pictureMode"] = json!(mode)
                }
                return json!({"returnValue":true,"settings":s,"dimension":d});
            }
            if t.refuse {
                return json!({"returnValue":false,"errorText":"no"});
            }
            t.writes.push(json!({"uri":uri.rsplit('/').next(),"p":p}));
            if uri.ends_with("resetSystemSettings") {
                t.kept.retain(|k, _| !k.starts_with(&format!("{input}/{mode}/")));
            }
            for (k, v) in p["settings"].as_object().into_iter().flatten() {
                if k == "pictureMode" { t.mode = v.as_str().unwrap().into() } else { t.kept.insert(name(k), v.clone()); }
            }
            json!({"returnValue":true})
        });
        let _ = std::fs::create_dir_all(store::base());
        store::save(BEFORE, &json!({}));
        core::core().front = "com.webos.app.hdmi3".into();
        (tv, plug)
    }
    #[test]
    fn a_change_lands_where_it_was_made() {
        let (tv, _plug) = tv();
        let value = |k: &str| lock(&tv).kept.get(k).cloned().unwrap_or_default();
        let at = |v: &Value| json!({"place":v["place"],"mode":v["mode"],"front":v["front"]});
        // The full pages say what they show, too.
        let seen = at(&read(""));
        assert!(seen["front"] == "com.webos.app.hdmi3" && seen["mode"] == "cinema" && seen["place"]["input"] == "hdmi3_pc", "{seen}");
        // Home comes in front while the change is on its way: nothing is written, and nothing is left to undo.
        lock(&tv).leave = "pictureSettingModified";
        assert_eq!(write("picture.contrast", &json!(70), &seen), Err(MOVED.into()));
        assert!(lock(&tv).writes.is_empty() && changed() == 0);
        // Once it is there, the same.
        assert_eq!(write("picture.contrast", &json!(70), &seen), Err(MOVED.into()));
        assert_eq!([reset(&seen), copy(&seen)], [Err(MOVED.into()), Err(MOVED.into())]);
        assert!(picture::post(&json!({"backlight":70,"front":seen["front"]})) == Err(MOVED.into()) && lock(&tv).writes.is_empty());
        let back = || {
            core::core().front = "com.webos.app.hdmi3".into();
            lock(&tv).input = "hdmi3_pc".into();
        };
        back();
        // A picture mode from Quick Settings or a button of the remote, with Home coming in front while the TV is asked for the one now.
        for change in [|| picture::post(&json!({"pictureMode":"game"})).is_ok(), || picture::eco()["returnValue"] == true, || picture::game()["returnValue"] == true] {
            lock(&tv).leave = "pictureMode";
            assert!(!change() && lock(&tv).writes.is_empty());
            back()
        }
        // The mode changes between the look at it and the change, with the same input in front.
        lock(&tv).turn = "pictureSettingModified";
        assert_eq!(write("picture.contrast", &json!(70), &seen), Err(MOVED.into()));
        assert!(lock(&tv).writes.is_empty() && changed() == 0 && lock(&tv).mode == "game");
        // A list of which the TV does not say what it depends on: the picture mode counts.
        lock(&tv).mute = true;
        assert_eq!(write("picture.gamma", &json!("medium"), &seen), Err(MOVED.into()));
        lock(&tv).mute = false;
        assert!(reset(&Value::Null).is_err() && copy(&Value::Null).is_err(), "nobody was asked about a picture");
        // A game began: a reset that was asked for Cinema leaves the game alone.
        lock(&tv).mode = "game".into();
        assert_eq!([reset(&seen), copy(&seen)], [Err(MOVED.into()), Err(MOVED.into())]);
        // The full pages have the game's own rows then, under the names their lists know.
        let game = read("picture");
        let row = game["pages"][0]["items"].as_array().unwrap().iter().find(|i| i["as"] == "picture.contrast").cloned().unwrap();
        assert_eq!(row["id"], "other.gameAdjustContrast");
        lock(&tv).mode = "cinema".into();
        // Refused: nothing is left to undo, neither of a change nor of a reset.
        lock(&tv).refuse = true;
        assert!(write("picture.contrast", &json!(70), &seen).is_err() && reset(&seen).is_err() && before().is_empty());
        lock(&tv).kept.insert("hdmi3_pc/cinema/contrast".into(), json!("80"));
        store::remember("portNames", json!({"1":"hdmi1","3":"hdmi3_pc"}));
        assert!(copy(&seen).is_err() && before().is_empty());
        store::remember("portNames", Value::Null);
        lock(&tv).refuse = false;
        // LG's list of changed modes goes back to the input it came from.
        write("picture.contrast", &json!(70), &seen).unwrap();
        assert_eq!(lock(&tv).writes.last().unwrap()["p"]["dimension"], json!({"input":"hdmi3_pc"}));
        store::save(BEFORE, &json!({}));
        reset(&seen).unwrap();
        assert_eq!(value("hdmi3_pc/pictureSettingModified")["cinema"], false);
        undo();
        assert!(value("hdmi3_pc/cinema/contrast") == "70" && value("hdmi3_pc/pictureSettingModified")["cinema"] == true);
        assert!(lock(&tv).writes.iter().all(|w| w["p"]["dimension"]["input"] != "default") && !lock(&tv).kept.keys().any(|k| k.starts_with("default/")));
        core::core().front = String::new()
    }
    #[test]
    fn one_place_for_every_menu() {
        let (tv, _plug) = tv();
        let value = |k: &str| lock(&tv).kept.get(k).cloned().unwrap_or_default();
        let item = |page: &str, name: &str| menu(page, 3, "").unwrap()["items"].as_array().unwrap().iter().find(|i| i["id"] == name).cloned().unwrap_or_default();
        // The other style, and Quick Settings, read what one of them wrote.
        let seen = menu("picture", 3, "").unwrap();
        assert!(seen["here"] == true && seen["mode"] == "cinema" && seen["game"] == false, "{seen}");
        let at = json!({"port":3,"place":seen["place"],"mode":seen["mode"]});
        let r = write("picture.contrast", &json!(61), &at).unwrap();
        assert!(r["taken"] == true && value("hdmi3_pc/cinema/contrast") == "61");
        assert_eq!(read("picture")["pages"][0]["items"].as_array().unwrap().iter().find(|i| i["id"] == "picture.contrast").unwrap()["value"], 61);
        // LG's mark on the mode goes along and is not counted.
        assert!(value("hdmi3_pc/pictureSettingModified")["cinema"] == true && changed() == 1);
        // The TV went to another picture mode since the row was read: nothing is written there.
        lock(&tv).mode = "game".into();
        let n = lock(&tv).writes.len();
        assert_eq!(write("picture.contrast", &json!(20), &at), Err(MOVED.into()));
        assert_eq!(lock(&tv).writes.len(), n);
        // In Game Optimizer the row is the game's own.
        let game = menu("picture", 3, "").unwrap();
        assert!(game["game"] == true && game["items"].as_array().unwrap().iter().any(|i| i["id"] == "other.gameAdjustContrast") && !game["items"].as_array().unwrap().iter().any(|i| i["id"] == "picture.contrast"));
        lock(&tv).mode = "cinema".into();
        // Another input than the one on the screen: its picture is said to be away, and what belongs to its plug is its own.
        let other = menu("sound", 1, "").unwrap();
        assert!(other["here"] == false && other["items"].as_array().unwrap().iter().any(|i| i["id"] == "sound.inputAudioFormatHDMI1") && !other["items"].as_array().unwrap().iter().any(|i| i["id"] == "sound.inputAudioFormatHDMI3"));
        assert!(menu("picture", 1, "").unwrap()["items"].as_array().unwrap().iter().any(|i| i["id"] == "picture.contrast" && i["away"] == true));
        // The white balance: two ends, or one place of a list.
        let null = Value::Null;
        write("picture.wbRed", &json!(5), &null).unwrap();
        assert_eq!(value("hdmi3_pc/cinema/whiteBalanceRedGain"), "5");
        write("picture.wbPoint", &json!("50"), &null).unwrap_err();
        write("picture.wbPoint", &json!("low"), &null).unwrap();
        write("picture.wbRed", &json!(6), &null).unwrap();
        assert_eq!(value("hdmi3_pc/cinema/whiteBalanceRedOffset"), "6");
        write("picture.whiteBalanceMethod", &json!("22"), &null).unwrap();
        write("picture.wbPoint", &json!("50"), &null).unwrap();
        write("picture.wbRed", &json!(7), &null).unwrap();
        assert_eq!(value("hdmi3_pc/cinema/whiteBalanceRed"), json!([0, 7, 0]));
        assert_eq!((&item("calibration", "picture.wbRed")["value"], &item("calibration", "picture.wbPoint")["value"]), (&json!(7), &json!("50")));
        write("picture.colorManagementColorSystem", &json!("blue"), &null).unwrap();
        write("picture.cmsHue", &json!(-3), &null).unwrap();
        assert_eq!(value("hdmi3_pc/cinema/colorManagementHueBlue"), "-3");
        // A setting this version does not know stays for the one that does.
        let mut old = before();
        old.insert("picture.nobody".into(), json!({"id":"picture.nobody","dimension":{},"value":"1"}));
        store::save(BEFORE, &Value::Object(old));
        let u = undo();
        assert!(u["ok"] == false && u["left"] == 1 && before().contains_key("picture.nobody"), "{u}");
        assert_eq!((value("hdmi3_pc/cinema/contrast"), value("hdmi3_pc/cinema/whiteBalanceRed"), value("hdmi3_pc/pictureSettingModified")), (json!("50"), json!([0, 0, 0]), json!({"cinema":false,"game":false})));
        // A reset, and a copy to the inputs that were seen: both can be taken back, and Home is never written.
        store::save(BEFORE, &json!({}));
        write("picture.contrast", &json!(70), &null).unwrap();
        store::save(BEFORE, &json!({}));
        reset(&json!({})).unwrap();
        assert_eq!(value("hdmi3_pc/cinema/contrast"), Value::Null);
        undo();
        assert_eq!(value("hdmi3_pc/cinema/contrast"), "70");
        assert!(copy(&json!({})).is_err(), "no other input is known yet");
        store::remember("portNames", json!({"1":"hdmi1","3":"hdmi3_pc"}));
        copy(&json!({})).unwrap();
        assert_eq!(value("hdmi1/cinema/contrast"), "70");
        undo();
        assert_eq!(value("hdmi1/cinema/contrast"), "50");
        assert!(lock(&tv).writes.iter().all(|w| w["p"]["dimension"]["input"] != "default") && !lock(&tv).kept.keys().any(|k| k.starts_with("default/")));
        store::remember("portNames", Value::Null);
        core::core().front = String::new()
    }
}
