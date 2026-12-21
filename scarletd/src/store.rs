//! Files kept in Aurora's folder on the TV, read as they are, and the lists shared with the Node backend.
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
