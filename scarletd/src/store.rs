//! Files kept in Aurora's folder on the TV and the lists shared with the Node backend.
use serde_json::{Map, Value};
use std::{fs, path::PathBuf, sync::OnceLock};

pub fn base() -> &'static PathBuf {
    static BASE: OnceLock<PathBuf> = OnceLock::new();
    BASE.get_or_init(|| {
        std::env::var_os("AURORA_BASE")
            .map_or_else(|| "/media/developer/aurora".into(), PathBuf::from)
    })
}
pub fn text(name: &str) -> String {
    fs::read_to_string(base().join(name)).unwrap_or_default()
}
pub fn json(name: &str) -> Value {
    serde_json::from_str(&text(name)).unwrap_or(Value::Null)
}
pub fn object(name: &str) -> Map<String, Value> {
    match json(name) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}
/// Written whole or not at all, and only for this service: LG opens this folder to every app (private_files.rs).
pub fn save(name: &str, v: &Value) -> bool {
    save_at(&base().join(name), &format!("{v:#}"))
}
pub fn save_at(file: &std::path::Path, text: &str) -> bool {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = crate::base::lock(&ONE);
    let next = PathBuf::from(format!("{}.tmp", file.display()));
    let write = || {
        let _ = fs::remove_file(&next);
        let mut f = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&next)?;
        f.write_all(text.as_bytes())?;
        fs::rename(&next, file)
    };
    let r: std::io::Result<()> = write();
    if let Err(e) = &r {
        crate::log!("could not write {}: {e}", file.display())
    }
    r.is_ok()
}
/// Host names, consent texts and service lists, written by scarletd/tables.cjs from tv/privacy.js and tv/services.js.
pub fn tables() -> &'static Value {
    static TABLES: OnceLock<Value> = OnceLock::new();
    TABLES.get_or_init(|| serde_json::from_str(include_str!("../tables.json")).expect("tables.json"))
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn strings(v: &Value) -> impl Iterator<Item = &str> {
    list(v).iter().filter_map(Value::as_str)
}

/// config.json over what holds without it.
pub fn config() -> &'static Value {
    static CONFIG: OnceLock<Value> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let mut c = serde_json::json!({"port":7777,"idleSeconds":15,"pausedIdleSeconds":15,"launchLauncherOnBoot":false,"blockLiveTv":true,
            "recentsHoldMs":450,"lgScreensaver":false,"brightnessStep":5,"toasts":true,"brightnessToasts":false,"bingMarket":"en-US",
            "weather":{"city":"London","lat":51.5074,"lon":-0.1278},"tmdbRegion": "US","idleIgnoreApps":[],
            "hiddenApps":["com.webos.app.sportsteamsettings"],"blockLgSports":true,"blockLgPromotions":true});
        for (k, v) in object("config.json") {
            if k == "weather" && v.is_object() {
                c[&k].as_object_mut().unwrap().extend(v.as_object().unwrap().clone())
            } else {
                c[&k] = v
            }
        }
        c
    })
}
static STATE: std::sync::Mutex<Option<Map<String, Value>>> = std::sync::Mutex::new(None);
/// What the service itself remembers (state.json). `f` says whether it changed something: then it is written.
pub fn state(f: impl FnOnce(&mut Map<String, Value>) -> bool) {
    let mut s = crate::base::lock(&STATE);
    let s = s.get_or_insert_with(|| object("state.json"));
    if f(s) {
        save("state.json", &Value::Object(s.clone()));
    }
}
pub fn remembered(key: &str) -> Value {
    let mut v = Value::Null;
    state(|s| {
        v = s.get(key).cloned().unwrap_or_default();
        false
    });
    v
}
pub fn remember(key: &str, v: Value) {
    state(|s| {
        if s.get(key) == Some(&v) || v.is_null() && !s.contains_key(key) {
            return false;
        }
        if v.is_null() { s.remove(key) } else { s.insert(key.into(), v) };
        true
    })
}
