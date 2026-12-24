//! The TV's own settings as pages of switches, choices and bars (tv/tv-settings.js; the pages themselves are in tables.json). A change is
//! written, read back and compared, and the value before the first change is kept for "Undo all changes made here".
use crate::{base::{lock, sleep}, log, luna, store::{self, list, tables}};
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
fn values(category: &str, keys: &[&str]) -> (Map<String, Value>, Value) {
    let mut r = luna::call_for(&format!("{SERVICE}getSystemSettings"), json!({"category":category,"keys":keys}), 4000);
    if r["returnValue"] == false {
        return (Map::new(), Value::Null);
    }
    (r["settings"].as_object().cloned().unwrap_or_default(), r["dimension"].take())
}
/// Keys this TV does not have spoil the answer for their whole category. Two misses, as one can be a slow answer.
static MISSES: Mutex<Option<HashMap<String, u8>>> = Mutex::new(None);
fn load(items: &[&'static Value]) -> HashMap<String, Found> {
    let mut groups: Vec<(&str, Vec<&str>)> = vec![];
    {
        let misses = lock(&MISSES);
        for i in items {
            if misses.as_ref().and_then(|m| m.get(id(i))).is_some_and(|n| *n > 1) {
                continue;
            }
            let (c, k) = split(id(i));
            match groups.iter_mut().find(|g| g.0 == c) {
                Some(g) => g.1.push(k),
                None => groups.push((c, vec![k])),
            }
        }
    }
    std::thread::scope(|s| {
        let asked: Vec<_> = groups.iter().map(|(category, keys)| s.spawn(move || {
            let desc = s.spawn(move || luna::call(&format!("{SERVICE}getSystemSettingDesc"), json!({"category":category,"keys":keys})));
            let (mut now, dimension) = values(category, keys);
            if now.is_empty() && keys.len() > 1 {
                for k in keys {
                    now.extend(values(category, &[k]).0)
                }
                if !now.is_empty() {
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
    let off = matches!(page, "picture" | "motion" | "sound") && f.desc["ui"]["active"] == false;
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
            let known: Option<Vec<String>> = if v["array"].is_array() {
                Some(list(&v["array"]).iter().map(text).collect())
            } else if v["arrayExt"].is_array() {
                Some(list(&v["arrayExt"]).iter().filter(|x| x["visible"] != false).map(|x| text(&x["value"])).collect())
            } else {
                None
            };
            // Only values both this list and the TV know; the one in use always shows.
            let mut ids: Vec<String> = known.map_or_else(|| labels.keys().cloned().collect(), |k| k.into_iter().filter(|id| labels.contains_key(id)).collect());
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
fn before() -> Map<String, Value> {
    store::object(BEFORE)
}
/// One page, or all of them.
pub fn read(page: &str) -> Value {
    let wanted: Vec<&Value> = pages().iter().filter(|p| page.is_empty() || p["id"] == page).collect();
    let all: Vec<&'static Value> = wanted.iter().flat_map(|p| items(p)).collect();
    let found = load(&all);
    let pages: Vec<Value> = wanted.iter().filter_map(|p| {
        let shown: Vec<Value> = items(p).filter_map(|i| shape(i, p["id"].as_str()?, found.get(id(i))?)).collect();
        (!shown.is_empty()).then(|| json!({"id":p["id"],"title":p["title"],"items":shown}))
    }).collect();
    json!({"pages":pages,"changed":before().len()})
}
/// Writes one value. Some factory values are not among those the TV takes: then exactly that key is reset, which gives the same value.
fn put(item: &Value, value: &Value, dimension: Option<&Value>) -> Value {
    if let Some(write) = item["write"].as_array() {
        return luna::call(write[0].as_str().unwrap_or(""), json!({write[1].as_str().unwrap_or(""):value}));
    }
    let (category, key) = split(id(item));
    let ask = |method: &str, mut body: Value| {
        body["category"] = json!(category);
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
pub fn write(name: &str, value: &Value) -> Result<Value, String> {
    let _one = lock(&ONE);
    let (page, item) = pages().iter().find_map(|p| Some((p["id"].as_str()?, list(&p["items"]).iter().find(|i| i["id"] == name)?))).ok_or("Not a setting this page has")?;
    let found = load(&[item]).remove(name).unwrap_or_default();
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
    // Kept for each picture mode and input where the TV does so: only the parts this key depends on.
    let dimension: Map<String, Value> = store::strings(&found.desc["dimension"]).filter_map(|p| Some((p.to_owned(), found.dimension.get(p)?.clone()))).collect();
    let dimension = Value::Object(dimension);
    let place = if dimension.as_object().unwrap().is_empty() { name.to_owned() } else { format!("{name}@{dimension}") };
    let mut old = before();
    if !old.contains_key(&place) {
        old.insert(place, json!({"id":name,"dimension":dimension,"value":found.value}));
        store::save(BEFORE, &Value::Object(old));
    }
    let r = put(item, &next, None);
    if r["returnValue"] == false {
        log!("TV setting {name} refused: {}", luna::why(&r));
        return Err("The TV refused the change".into());
    }
    // Some keys settle a moment later.
    let mut after = Found::default();
    for wait in [0, 150, 400] {
        sleep(wait);
        after = load(&[item]).remove(name).unwrap_or_default();
        if after.value == next {
            break;
        }
    }
    log!("TV setting {name} {} -> {}", found.value, after.value);
    if name == "picture.pictureMode" {
        crate::picture::eco_light(crate::picture::base(&text(&after.value)) == "eco", true)
    }
    Ok(json!({"item":shape(item, page, &after),"taken":after.value == next}))
}
/// Puts back every value a change here replaced, where a value belongs to a picture mode or an input in that place.
pub fn undo() -> Value {
    let _one = lock(&ONE);
    let (mut left, mut done) = (Map::new(), 0);
    for (place, old) in before() {
        let Some(item) = pages().iter().flat_map(|p| list(&p["items"])).find(|i| i["id"] == old["id"]) else { continue };
        let none = json!({});
        let r = put(item, &old["value"], Some(if old["dimension"].is_object() { &old["dimension"] } else { &none }));
        if r["returnValue"] == false {
            log!("TV setting {place} not put back: {}", luna::why(&r));
            left.insert(place, old);
        } else {
            done += 1
        }
    }
    let n = left.len();
    store::save(BEFORE, &Value::Object(left));
    crate::picture::follow_eco();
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
}
