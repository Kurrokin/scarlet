//! Privacy: the ad and telemetry blocker, consents, screen recognition, LG's promotions and uploads, and its built-in apps
//! (tv/privacy.js, ported from Glasshouse, MIT: see THIRD_PARTY_NOTICES.md).
use crate::{
    luna, services,
    store::{json, list, object, strings, tables, text},
};
use serde_json::{json, Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs, thread,
};

fn on(v: &Value) -> Value {
    match v {
        Value::Null => Value::Null,
        v => json!(js(v).to_lowercase() == "on"),
    }
}
/// A value as JavaScript's String() writes it.
fn js(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}
fn country() -> String {
    let c = text("country").trim().to_lowercase();
    if c.len() == 2 && c.bytes().all(|b| b.is_ascii_lowercase()) {
        c
    } else {
        String::new()
    }
}
/// The TV sets its clock from these; they are never blocked.
fn clock_name(n: &str) -> bool {
    ["nextlgsdp.com", "tv.wiselg.com"]
        .iter()
        .any(|d| n.strip_suffix(d).is_some_and(|p| p.is_empty() || p.ends_with('.')))
}
fn with_prefixes(out: &mut BTreeSet<String>, names: &Value, prefixes: &[&str]) {
    for n in strings(names) {
        out.insert(n.into());
        for p in prefixes {
            out.insert(format!("{p}.{n}"));
        }
    }
}
/// Names from the viewer's own list, and how many lines were redirects or prose (parseCustom).
fn custom(text: &str) -> (Vec<String>, usize) {
    let (mut names, mut skipped) = (vec![], 0);
    let mut seen = HashSet::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() || names.len() >= 10_000 {
            continue;
        }
        let parts: Vec<_> = line.split_whitespace().collect();
        let first = parts[0];
        let six = first.contains(':')
            && first
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.'));
        let four = first.split('.').count() == 4
            && first
                .split('.')
                .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
        let candidates = if six || four {
            if !matches!(first, "0.0.0.0" | "127.0.0.1" | "::" | "::1") {
                skipped += 1;
                continue;
            }
            &parts[1..]
        } else if parts.len() == 1 {
            &parts[..]
        } else {
            skipped += 1;
            continue;
        };
        for n in candidates {
            let n = n.to_lowercase();
            let edge = |b: Option<&u8>| b.is_some_and(u8::is_ascii_alphanumeric);
            let local = matches!(
                n.as_str(),
                "localhost" | "localhost.localdomain" | "local" | "broadcasthost" | "0.0.0.0"
            );
            let name = n.contains('.')
                && n.len() <= 253
                && n.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
                && edge(n.as_bytes().first())
                && edge(n.as_bytes().last());
            if !local && name && seen.insert(n.clone()) {
                names.push(n)
            }
        }
    }
    (names, skipped)
}
fn switched_off() -> bool {
    text("adblock.mode").trim() == "off"
}
/// Every name that is blocked, in a fixed order: the same table is not written twice.
fn blocked_names(off: bool) -> BTreeSet<String> {
    let t = tables();
    let cc = country();
    let countries: Vec<&str> = if cc.is_empty() {
        strings(&t["fallbackCountries"]).collect()
    } else {
        vec![&cc]
    };
    let mut names = BTreeSet::new();
    if !off {
        for n in strings(&t["ads"]).chain(strings(&t["extraAcr"])) {
            names.insert(n.to_owned());
        }
        let mut prefixes: Vec<_> = strings(&t["regionPrefixes"]).collect();
        prefixes.extend(&countries);
        with_prefixes(&mut names, &t["regional"], &prefixes);
        if json("adblock-extras.json")["lgChannels"] == true {
            names.extend(strings(&t["lgChannels"]).map(str::to_owned));
            let mut prefixes = vec!["aic", "eic", "kic"];
            prefixes.extend(&countries);
            with_prefixes(&mut names, &t["lgChannelsRegional"], &prefixes);
        }
        names.extend(custom(&text("hosts-custom.txt")).0);
        names.retain(|n| !clock_name(n));
    }
    names
}
fn legacy(line: &str) -> bool {
    line.strip_prefix('#').is_some_and(|l| {
        let rest = l.trim_start().strip_prefix("aurora-block");
        rest.is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    })
}
fn managed(hosts: &str) -> bool {
    hosts.contains(tables()["begin"].as_str().unwrap_or("\0")) || hosts.lines().any(legacy)
}
fn adblock() -> Value {
    let off = switched_off();
    let cc = country();
    let (own, skipped) = custom(&text("hosts-custom.txt"));
    let names = blocked_names(off);
    let managed = managed(&fs::read_to_string("/etc/hosts").unwrap_or_default());
    let place = if cc.is_empty() {
        Value::Null
    } else {
        json!(cc)
    };
    json!({"mode":if off { "off" } else { "ads" },"active":managed && !off,"names":names.len(),"custom":own.len(),
        "customSkipped":skipped,"country":place})
}
type Groups = BTreeMap<String, Vec<String>>;
/// Which agreements each consent rests on.
fn agreements() -> Groups {
    let eula: Value = fs::read_to_string("/var/palm/license/eulaInfoNetwork.json")
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let mut groups = Groups::new();
    for e in list(&eula["eulaMappingList"]["eulaInfo"]) {
        if let Some(key) = e["settingKey"].as_str() {
            let docs = if e["mandatory"].is_array() {
                &e["mandatory"]
            } else {
                &e["generalSelectAll"]
            };
            let mut docs: Vec<_> = strings(docs).map(str::to_owned).collect();
            docs.sort_unstable();
            groups.insert(key.into(), docs);
        }
    }
    groups
}
fn consent(flags: &Value) -> Value {
    let t = tables();
    let groups = agreements();
    let has = |name: &str, key: &str| strings(&t[name]).any(|k| k == key);
    let empty = Map::new();
    let named = t["consent"].as_object().unwrap_or(&empty);
    let mut rows = vec![];
    for (key, value) in flags.as_object().unwrap_or(&empty) {
        let Some(enabled) = value.as_bool() else {
            continue;
        };
        if !key.ends_with("Allowed") || has("consentHidden", key) {
            continue;
        }
        let docs = groups.get(key.as_str());
        let info = named
            .get(key)
            .or_else(|| docs?.iter().find_map(|d| t["consentByDocument"].get(d)));
        if info.is_none() && !enabled {
            continue;
        }
        let locked = has("consentLocked", key);
        let part = |i: usize, other: &str| info.map_or(json!(other), |v| v[i].clone());
        let row = json!({"key":key,"label":part(0, key),"detail":part(1, "No published description"),
            "group":part(2, "unknown"),"enabled":enabled,
            "settable":!locked && (named.contains_key(key) || docs.is_some()),"locked":locked});
        let order = named.keys().position(|k| k == key).unwrap_or(99);
        rows.push((order, key.clone(), row));
    }
    rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let rows: Vec<_> = rows.into_iter().map(|r| r.2).collect();
    json!({"available":flags.is_object(),"rows":rows,"groups":t["groupNames"]})
}
fn lg_settings() -> Value {
    let rows = list(&tables()["lgRows"]);
    let mut categories: Vec<&str> = vec![];
    for r in rows {
        let c = r["category"].as_str().unwrap_or_default();
        if !categories.contains(&c) {
            categories.push(c)
        }
    }
    let answers: BTreeMap<&str, Value> = thread::scope(|s| {
        let asked: Vec<_> = categories
            .iter()
            .map(|c| (*c, s.spawn(move || luna::settings(json!({ "category": c })))))
            .collect();
        asked
            .into_iter()
            .map(|(c, h)| (c, h.join().unwrap_or_default()))
            .collect()
    });
    rows.iter()
        .filter_map(|r| {
            let value = answers
                .get(r["category"].as_str()?)?
                .get(r["key"].as_str()?)?;
            Some(json!({"id":r["id"],"section":r["section"],"title":r["title"],"desc":r["desc"],"on":js(value) == js(&r["on"])}))
        })
        .collect()
}
fn blocked_apps() -> HashSet<String> {
    let mut blocked = HashSet::new();
    let folder = "/var/preferences/com.webos.applicationManager/blockedSystemAppList";
    for f in fs::read_dir(folder).into_iter().flatten().flatten() {
        let v: Value = fs::read_to_string(f.path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        blocked.extend(strings(&v["blocked_system_applist"]).map(str::to_owned))
    }
    blocked
}
fn removable() -> Value {
    let blocked = blocked_apps();
    let apps = luna::call_for(
        "luna://com.webos.applicationManager/listApps",
        json!({}),
        8000,
    );
    let installed: HashSet<_> = list(&apps["apps"])
        .iter()
        .filter_map(|a| a["id"].as_str())
        .collect();
    let mine = object("removed-apps.json");
    list(&tables()["removable"])
        .iter()
        .map(|x| {
            let id = x["id"].as_str().unwrap_or_default();
            let gone = blocked.contains(id);
            json!({"id":id,"group":x["group"],"title":x["title"],"present":gone || installed.contains(id),"removed":gone,
                "byAurora":mine.get(id).is_some_and(|v| *v != json!(false))})
        })
        .collect()
}
/// Programs with a process now, by path or name.
fn commands() -> HashSet<String> {
    let mut found = HashSet::new();
    for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
        if let Ok(line) = fs::read(p.path().join("cmdline")) {
            if let Some(first) = line.split(|b| *b == 0).next().filter(|s| !s.is_empty()) {
                found.insert(String::from_utf8_lossy(first).into_owned());
            }
        }
    }
    found
}
/// Whether this service file starts `service` on demand and its program has no process now. None: another service's file.
fn starts(text: &str, service: &str, running: &HashSet<String>) -> Option<bool> {
    let field = |name: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == name).then(|| v.trim())
        })
    };
    let ours = field("Name").is_some_and(|n| n.split(';').any(|n| n.trim() == service));
    if field("Type") != Some("dynamic") || !ours {
        return None;
    }
    let program = field("Exec").and_then(|e| e.split_whitespace().next())?;
    let name = program.rsplit('/').next().unwrap_or(program);
    Some(!running.contains(program) && !running.contains(name))
}
/// True when asking this service would start it.
fn would_start(service: &str, running: &HashSet<String>) -> bool {
    fs::read_dir("/usr/share/luna-service2/services.d")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "service"))
        .find_map(|f| starts(&fs::read_to_string(f.path()).unwrap_or_default(), service, running))
        .unwrap_or(false)
}
/// The consents the recognition client of this firmware asks for, found by name in its program.
fn acr_keys() -> Vec<&'static str> {
    static KEYS: std::sync::OnceLock<Vec<&str>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        let binary = fs::read("/usr/sbin/acr2").unwrap_or_default();
        let mut keys: Vec<_> = ["acrAllowed", "acrOnAllowed"].into_iter().filter(|k| binary.windows(k.len()).any(|w| w == k.as_bytes())).collect();
        if keys.is_empty() {
            keys.push("acrAllowed")
        }
        keys
    }).clone()
}
#[path = "privacy_acts.rs"]
mod acts;
pub use acts::{act, apply_hosts, block_params, start, tuner};
pub fn status() -> Value {
    fn key(category: Option<&str>, key: &str) -> Value {
        let mut query = json!({ "keys": [key] });
        if let Some(c) = category {
            query["category"] = json!(c)
        }
        luna::settings(query)[key].take()
    }
    thread::scope(|s| {
        let flags = s.spawn(|| key(None, "eulaStatus"));
        let live = s.spawn(|| on(&key(Some("option"), "livePlus")));
        let limit = s.spawn(|| on(&key(Some("general"), "lmt")));
        let lg = s.spawn(lg_settings);
        let removable = s.spawn(removable);
        let running = commands();
        let service = "com.webos.service.acr";
        let active = !would_start(service, &running)
            && luna::call(
                &format!("luna://{service}/getACRSolutionStatus"),
                json!({}),
            )["ACRSolutionStatus"]
                == true;
        let keys = acr_keys();
        let flags = flags.join().unwrap_or_default();
        let live = live.join().unwrap_or_default();
        let agreed = keys.iter().any(|k| flags[*k] == true);
        let up = running.contains("/usr/sbin/acr2") || running.contains("acr2");
        json!({"adblock":adblock(),"consent":consent(&flags),
            "acr":{"livePlus":live,"running":up,"keys":keys,"consentOn":agreed,"active":active,"on":live == true || agreed || active},
            "limitTracking":limit.join().unwrap_or_default(),"lgSettings":lg.join().unwrap_or_default(),"services":services::status(),
            "removable":removable.join().unwrap_or_default(),"lgChannelsBlocked":json("adblock-extras.json")["lgChannels"] == true})
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn own_list_takes_names_and_skips_redirects() {
        let list = "# mine\n0.0.0.0 Ads.Example.com ads.example.com\n127.0.0.1 localhost\n10.0.0.1 bank.example\nplain.example # why\nnot a host line\n-bad.example\n::1 six.example";
        assert_eq!(
            custom(list),
            (vec!["ads.example.com".into(), "plain.example".into(), "six.example".into()], 2)
        );
    }
    #[test]
    fn the_clock_is_never_blocked() {
        assert!(clock_name("tv.wiselg.com") && clock_name("no.nextlgsdp.com"));
        assert!(!clock_name("notnextlgsdp.com") && !clock_name("ad.lgsmartad.com"));
    }
    #[test]
    fn an_on_demand_service_is_not_started_by_asking() {
        let file = "[D-BUS Service]\nName=com.webos.acr2;com.webos.other\nExec=/usr/sbin/acr2 --quiet\nType=dynamic\n";
        let none = HashSet::new();
        assert_eq!(starts(file, "com.webos.acr2", &none), Some(true));
        assert_eq!(starts(file, "com.webos.acr2", &HashSet::from(["/usr/sbin/acr2".into()])), Some(false));
        assert_eq!(starts(file, "com.webos.acr", &none), None);
        assert_eq!(starts(&file.replace("dynamic", "static"), "com.webos.acr2", &none), None);
    }
    #[test]
    fn switches_read_as_javascript_does() {
        assert_eq!(on(&json!("On")), json!(true));
        assert_eq!(on(&json!("off")), json!(false));
        assert_eq!(on(&Value::Null), Value::Null);
    }
}
