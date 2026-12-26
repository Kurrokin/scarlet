//! Installed apps, the dock, the HDMI inputs, and closing what is in Recently opened (parts of tv/aurorad.js).
use crate::{base::{lock, now, sleep, unix_ms}, core::{self, core, LAUNCHER, LG_HOME, OVERLAY}, home, http::encode, idle::is_input, log, luna, panel, places::{self, PLAYER, SCARLET}, settings, store::{self, list}, tvguard};
use serde_json::{json, Value};
use std::{path::Path, sync::{atomic::{AtomicBool, Ordering}, Mutex}};

const STORES: [&str; 2] = ["com.webos.app.discovery", "org.webosbrew.hbchannel"];
fn id(a: &Value) -> &str {
    a["id"].as_str().unwrap_or("")
}
/// How an app can be taken away: a developer app or one from the store, never a part of the TV or of this.
fn removal(a: &Value) -> Option<&'static str> {
    let id = id(a);
    if a["removable"] != true || a["systemApp"] == true || [SCARLET, LAUNCHER, LG_HOME, OVERLAY, tvguard::APP].contains(&id) || STORES.contains(&id) {
        return None;
    }
    let at = a["folderPath"].as_str()?;
    if at == format!("/media/developer/apps/usr/palm/applications/{id}") { Some("dev/remove") } else if at == format!("/media/cryptofs/apps/usr/palm/applications/{id}") { Some("remove") } else { None }
}
/// Names as people look for them: capitals, accents and signs do not count.
pub fn sort_key(t: &str) -> String {
    let plain: String = t.chars().flat_map(|c| crate::text::bare(c).to_lowercase().collect::<Vec<_>>()).filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    plain.trim().to_owned()
}
static CACHE: Mutex<Option<(f64, Value)>> = Mutex::new(None);
pub fn list_apps() -> Result<Value, String> {
    let mut kept = lock(&CACHE);
    if let Some(k) = kept.as_ref().filter(|k| now() - k.0 < 2500.) {
        return Ok(k.1.clone());
    }
    let r = luna::call_for("luna://com.webos.applicationManager/listApps", json!({}), 8000);
    if !r["apps"].is_array() {
        return Err("Could not read installed apps".into());
    }
    let hidden = &store::config()["hiddenApps"];
    let live = store::config()["blockLiveTv"] == false;
    let mut apps: Vec<Value> = list(&r["apps"]).iter().filter(|a| {
        let id = id(a);
        a["visible"] != false && ![tvguard::APP, SCARLET, PLAYER, LAUNCHER, LG_HOME].contains(&id) && (live || id != "com.webos.app.livetv") && !store::strings(hidden).any(|h| h == id)
    }).map(|a| {
        let word = |k: &str| a[k].as_str().filter(|s| !s.is_empty());
        let mut icon = word("extraLargeIcon").or(word("largeIcon")).or(word("icon")).unwrap_or("").to_owned();
        if let Some(folder) = word("folderPath").filter(|_| !icon.is_empty() && !icon.starts_with('/')) {
            icon = Path::new(folder).join(icon.trim_start_matches("./")).to_string_lossy().into_owned()
        }
        let title = if id(a) == STORES[0] { "App Store" } else { word("title").unwrap_or(id(a)) };
        json!({"id":a["id"],"title":title,"store":STORES.contains(&id(a)),"removable":removal(a).is_some(),
            "icon":if icon.is_empty() { icon } else { format!("/icon?p={}", encode(&icon)) },"color":word("iconColor").or(word("bgColor")).unwrap_or(""),"system":a["systemApp"] == true})
    }).collect();
    apps.sort_by_cached_key(|a| sort_key(a["title"].as_str().unwrap_or("")));
    let apps = Value::Array(apps);
    *kept = Some((now(), apps.clone()));
    Ok(apps)
}
pub fn forget() {
    *lock(&CACHE) = None
}
const DOCK: &str = "dock.json";
pub fn dock() -> Result<Value, String> {
    let saved = store::json(DOCK);
    if saved.is_array() {
        return Ok(saved);
    }
    let apps = list_apps()?;
    let mut dock: Vec<&Value> = vec![];
    for t in ["youtube", "nuvio", "stremio", "csweb", "jellyfin", "netflix", "prime video", "zee5", "jiohotstar", "glasshouse", "sysdvr", "app store", "homebrew"] {
        if let Some(a) = list(&apps).iter().find(|a| a["title"].as_str().is_some_and(|n| n.to_lowercase().starts_with(t))) {
            if !dock.contains(&&a["id"]) {
                dock.push(&a["id"])
            }
        }
    }
    if dock.is_empty() {
        dock = list(&apps).iter().filter(|a| a["system"] != true).take(12).map(|a| &a["id"]).collect()
    }
    Ok(json!(dock))
}
pub fn set_dock(v: &Value) {
    store::save(DOCK, &list(v).iter().filter(|x| x.is_string()).cloned().collect());
}
pub fn uninstall(name: &str) -> (u16, Value) {
    static BUSY: Mutex<Vec<String>> = Mutex::new(vec![]);
    let no = |status, why: &str| (status, json!({"error":why}));
    {
        let mut b = lock(&BUSY);
        if b.iter().any(|x| x == name) {
            return no(409, "Uninstall already in progress");
        }
        b.push(name.into())
    }
    let r = (|| {
        let all = |ms| luna::call_for("luna://com.webos.applicationManager/listApps", json!({}), ms);
        let installed = all(4000);
        if !installed["apps"].is_array() {
            return no(502, "Could not read installed apps");
        }
        let Some(how) = list(&installed["apps"]).iter().find(|a| id(a) == name).and_then(removal) else { return no(403, "This app cannot be uninstalled") };
        if !luna::done(&luna::call_for(&format!("luna://com.webos.appInstallService/{how}"), json!({"id":name}), 10_000)) {
            return no(502, "The TV rejected the uninstall");
        }
        let end = unix_ms() + 22_000;
        while unix_ms() < end {
            sleep(600);
            let now = all(3000);
            if !now["apps"].is_array() || list(&now["apps"]).iter().any(|a| id(a) == name) {
                continue;
            }
            forget();
            panel::refresh();
            let without = |v: &Value| -> Value { list(v).iter().filter(|x| **x != name).cloned().collect() };
            let dock = store::json(DOCK);
            if dock.is_array() {
                store::save(DOCK, &without(&dock));
            }
            let shown = settings::get("ccApps");
            if shown.is_array() {
                settings::save(&json!({"ccApps":without(&shown)}))
            }
            if name == "com.beb.plxnative" && settings::get("plexPlayer") == "plxnative" {
                settings::save(&json!({"plexPlayer":"auto"}))
            }
            core().forget_recent(&[name.to_owned()]);
            log!("uninstalled app {name}");
            return (200, json!({"ok":true}));
        }
        no(504, "The TV has not confirmed the uninstall")
    })();
    lock(&BUSY).retain(|x| x != name);
    r
}

/* ------------------------------------------------------------ Scarlet's own package */
/// The package that came with this service, and its digest.
pub fn kit() -> Option<(std::path::PathBuf, String)> {
    use settings::re;
    let mut all: Vec<_> = std::fs::read_dir(store::base().join("kits")).ok()?.flatten().map(|f| f.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| re!(r"^com\.aurora\.scarlet_[\d.]+_arm\.ipk$").is_match(n))).collect();
    all.sort();
    let file = all.pop()?;
    let digest = crate::base::sha256(&std::fs::read(&file).ok()?);
    Some((file, digest))
}
/// Aurora is another program with another ID: it never counts as Scarlet.
pub fn scarlet_there() -> bool {
    there(SCARLET)
}
/// The version of the installed Scarlet.
pub fn scarlet_version() -> String {
    std::fs::read_to_string(format!("/media/developer/apps/usr/palm/applications/{SCARLET}/appinfo.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["version"].as_str().map(str::to_owned)).unwrap_or_default()
}
/// From the disk first: a TV that is slow to answer is not one without the app.
pub fn there(id: &str) -> bool {
    Path::new("/media/developer/apps/usr/palm/applications").join(id).join("appinfo.json").exists() || luna::call_for("luna://com.webos.applicationManager/getAppInfo", json!({"id":id}), 4000)["appInfo"]["id"] == id
}
/// Installs a package as webOS's own installer does, and waits for its answer.
pub fn install(id: &str, file: &Path) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    const COPY: &str = "/tmp/aurora-scarlet.ipk";
    std::fs::copy(file, COPY).map_err(|_| "Could not prepare the package")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let end = tx.clone();
    let ear = luna::listen("luna://com.webos.appInstallService/dev/install".into(), json!({"id":id,"ipkUrl":COPY,"subscribe":true}), move |m| {
        let text = m.to_string();
        if text.contains("\"installed\"") {
            let _ = tx.send(Ok(()));
        } else if let Some(e) = [&m["errorText"], &m["details"]["errorText"]].into_iter().find_map(Value::as_str) {
            let _ = tx.send(Err(e.chars().take(160).collect::<String>()));
        } else if text.contains("failed") {
            let _ = tx.send(Err("The TV refused the package".into()));
        }
    }, move || drop(end.send(Err("The installer stopped before it was done".into()))));
    let r = rx.recv_timeout(std::time::Duration::from_secs(150)).unwrap_or_else(|_| Err("It did not finish installing".into()));
    drop(ear);
    let _ = std::fs::remove_file(COPY);
    if r.is_ok() {
        forget()
    }
    r
}
/// A Scarlet that came while the old one was on the screen: the app on Home and the panels over HDMI would be two versions, each with settings
/// the other does not know (2026-12-25). It goes in by itself once something else has been in front for a while.
pub fn catch_up() {
    static TRIED: Mutex<String> = Mutex::new(String::new());
    static WAIT: Mutex<u64> = Mutex::new(0);
    let mut wait = lock(&WAIT);
    crate::base::cancel(*wait);
    *wait = crate::base::after(20_000, || {
        let Some((_, digest)) = kit() else { return };
        // Tried once for each package: one the TV refuses is not tried at every change of the app in front.
        if store::json("kits/installed.json")["sha256"] == digest.as_str() || *lock(&TRIED) == digest {
            return;
        }
        let front = core::front();
        if front.is_empty() || front == SCARLET || [PLAYER, tvguard::APP, places::PC_PLAYER].contains(&front.as_str()) || crate::saver::running() || crate::panel::active() || !core::awake() || !scarlet_there() {
            // The screensaver or an open panel in between: it is looked at again, also when nothing else comes in front.
            if core::awake() && !front.is_empty() && front != SCARLET && scarlet_there() {
                catch_up()
            }
            return;
        }
        *lock(&TRIED) = digest;
        match install_scarlet(false) {
            Ok((true, _)) => log!("the waiting Scarlet is in"),
            // It came forward at this moment: the next time then.
            Ok((false, why)) if !why.is_empty() => lock(&TRIED).clear(),
            Ok(_) => {}
            Err(e) => log!("the waiting Scarlet did not go in: {e}"),
        }
    });
}
/// Scarlet is being replaced: the empty screen meanwhile is no reason to open something else.
pub static INSTALLING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Installs the package when it is another one than the one that is there. Never while Scarlet is on the screen, unless the viewer
/// asked for the update there (`now`): then the note says so.
pub fn install_scarlet(now: bool) -> Result<(bool, &'static str), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    const MARK: &str = "kits/installed.json";
    let there = scarlet_there();
    // Neither there now nor ever installed by us.
    let new = !there && store::json(MARK)["sha256"].is_null();
    let Some((file, digest)) = kit() else {
        return if there { Ok((false, "")) } else { Err("The Scarlet package is not on this TV. Deploy it first.".into()) };
    };
    let newer = store::json(MARK)["sha256"] != digest.as_str();
    if there && (!newer || !now && core::front() == SCARLET) {
        return Ok((false, if newer { "A newer Scarlet is on the TV and was not installed, because Scarlet is on the screen. Open an input or another app and do this again." } else { "" }));
    }
    use std::sync::atomic::Ordering::SeqCst;
    INSTALLING.store(true, SeqCst);
    if there {
        // An older one that still runs in the background would come forward instead of the new one.
        core::close(SCARLET, "a newer Scarlet is being installed");
    }
    log!("installing Scarlet from {}", file.file_name().unwrap_or_default().to_string_lossy());
    let r = install(SCARLET, &file);
    INSTALLING.store(false, SeqCst);
    log!("Scarlet install: {}", r.as_ref().map_or_else(String::as_str, |()| "installed"));
    r?;
    if new {
        // Aurora alone does not count: this TV was without Scarlet.
        crate::first::note();
        crate::first::start()
    }
    store::save(MARK, &json!({"sha256":digest}));
    Ok((true, ""))
}

/* ------------------------------------------------------------ Recently opened */
pub fn recent() -> Value {
    json!({"recent":places::shown(&core().recent)})
}
fn stop(id: &str) -> bool {
    luna::done(&luna::call("luna://com.webos.applicationManager/closeByAppId", json!({"id":id})))
        || luna::done(&luna::call("luna://com.palm.webappmanager/killApp", json!({"appId":id})))
}
/// Takes one off the list, and ends it. An input is only taken off the list.
pub fn close_recent(name: &str) -> Value {
    let name = if name == SCARLET { name.to_owned() } else { core().places.recent_id(name) };
    core().forget_recent(&places::names(&name));
    let answer = |stopped: bool| {
        let mut a = recent();
        a["ok"] = json!(true);
        a["stopped"] = json!(stopped);
        a
    };
    if name.starts_with("menu:") {
        let running = core::running().unwrap_or_default();
        let (front, apps) = { let c = core(); (c.front.clone(), c.places.apps(&name)) };
        for id in apps.into_iter().filter(|a| *a != front && running.iter().any(|r| r == a)) {
            stop(id);
        }
        return answer(true);
    }
    if core::is_home(&name) || name == LG_HOME || is_input(&name) {
        log!("recent: closed {name} (list only)");
        return answer(false);
    }
    let ok = stop(&name);
    log!("recent: closed {name}{}", if ok { "" } else { " could not stop it" });
    answer(ok)
}
pub fn close_all() -> Result<Value, String> {
    let before = core().recent.clone();
    let apps = list_apps()?;
    let running = core::running().ok_or("Could not read the running apps")?;
    let entries = places::shown(&before);
    let end: Vec<String> = {
        let c = core();
        running.into_iter().filter(|id| !core::is_home(id) && id != LG_HOME && id != OVERLAY && !is_input(id)
            && (list(&apps).iter().any(|a| a["id"] == id.as_str()) || entries.iter().any(|e| e.starts_with("menu:") && c.places.apps(e).iter().any(|a| a == id)))).collect()
    };
    if !core::is_home(&core().under.clone()) && !luna::done(&home::open(false)) {
        return Err("Could not switch away from the current input or app".into());
    }
    let failed: Vec<String> = std::thread::scope(|s| {
        let all: Vec<_> = end.iter().map(|id| (id, s.spawn(|| stop(id)))).collect();
        all.into_iter().filter_map(|(id, h)| (!h.join().unwrap_or(false)).then(|| id.clone())).collect()
    });
    let gone: Vec<String> = before.into_iter().filter(|id| !failed.contains(id)).collect();
    core().forget_recent(&gone);
    let mut a = recent();
    a["ok"] = json!(failed.is_empty());
    a["failed"] = json!(failed.len());
    Ok(a)
}

/* ------------------------------------------------------------ the HDMI inputs */
#[path = "../../scarlet/src/ports_state.rs"]
mod state;
const INPUTS: &str = "inputs.json";
const KINDS: [&str; 10] = ["auto", "ps5", "switch", "switch2", "xbox", "appletv", "pc", "streamer", "tv", "hdmi"];
/// The large coloured logos and the small symbols an input can have instead of its device's (scarlet/src/marks.rs draws them).
const LOGOS: [&str; 13] = ["auto", "playstation", "switch", "switch2", "xbox", "windows", "windows4", "appletv", "pc", "desk", "streamer", "earlier", "hdmi"];
const SYMBOLS: [&str; 14] = ["auto", "playstation", "ps5", "switch", "switch2", "xbox", "windows", "appletv", "pc", "tower", "desk", "stream", "streamer", "hdmi"];
pub fn is_port(id: &str) -> bool {
    matches!(id.strip_prefix("com.webos.app.hdmi"), Some("1" | "2" | "3" | "4"))
}
/// What is plugged in, out of everything the TV and the device say (ports_state.rs). Empty: nothing that tells. The same list is in
/// tv/aurorad.js; test/input-devices.json holds both to it.
fn guess(names: &str) -> &'static str {
    use settings::re;
    if re!(r"(?i)switch ?2\b").is_match(names) {
        "switch2"
    } else if re!(r"(?i)nintendo|(^|\| )switch( oled| lite)?( \||$)").is_match(names) {
        "switch"
    } else if re!(r"(?i)\bps ?[345]\b|playstation|\bscei\b").is_match(names) {
        "ps5"
    } else if re!(r"(?i)xbox").is_match(names) {
        "xbox"
    } else if re!(r"(?i)apple ?tv").is_match(names) {
        "appletv"
    // SHIELD is made by the maker of many PCs' graphics.
    } else if re!(r"(?i)stream|chromecast|google ?tv|fire ?tv|firestick|shield|\broku\b|mi ?box").is_match(names) {
        "streamer"
    } else if re!(r"(?i)\b(pc|computer|desktop|laptop|windows|nvidia|geforce|radeon|amd|intel)\b").is_match(names) {
        "pc"
    } else if re!(r"(?i)\bconsole\b").is_match(names) {
        "console"
    } else {
        ""
    }
}
/// The device at a port. Switched off, or after a restart, the TV often only says "HDMI 3": then it is what it was the last time.
fn device_at(port: i32, d: &Value) -> String {
    let now = guess(&state::names(d));
    if d["hdmiPlugIn"] == false || d["connected"] == false && d["hdmiPlugIn"].is_null() {
        // Pulled out: whatever comes next is not this one.
        store::state(|s| s.get_mut("portKinds").and_then(Value::as_object_mut).is_some_and(|all| all.remove(&port.to_string()).is_some()));
        return if now.is_empty() { "hdmi".into() } else { now.into() };
    }
    let mut out = now.to_owned();
    store::state(|s| {
        let all = s.entry("portKinds").or_insert_with(|| json!({}));
        let key = port.to_string();
        if matches!(now, "" | "console") {
            if let Some(k) = all[&key].as_str() {
                out = k.to_owned()
            }
            return false;
        }
        if !all.is_object() || all[&key] == now {
            return false;
        }
        all[&key] = json!(now);
        true
    });
    if out.is_empty() { "hdmi".into() } else { out }
}
/// The devices as the TV told them just now. Several who ask at once share one question.
static PORTS: Mutex<(f64, Value)> = Mutex::new((f64::MIN, Value::Null));
/// The TV tells every change of them by itself.
static TOLD: AtomicBool = AtomicBool::new(false);
const INPUT_URI: &str = "luna://com.webos.service.eim/getAllInputStatus";
fn ports() -> Value {
    static ASK: Mutex<()> = Mutex::new(());
    let _one = lock(&ASK);
    {
        let kept = lock(&PORTS);
        if now() - kept.0 <= 800. {
            return kept.1.clone()
        }
    }
    // Not under the lock of what is known: a panel that opens meanwhile has its tabs at once.
    let asked = now();
    let mut r = luna::call_for(INPUT_URI, json!({}), 3000);
    if !r["devices"].is_array() || r["returnValue"] == false {
        return Value::Null;
    }
    let devices = r["devices"].take();
    let mut kept = lock(&PORTS);
    if kept.0 > asked {
        // The TV has told a change since then.
        return kept.1.clone();
    }
    *kept = (now(), devices.clone());
    devices
}
pub fn watch_inputs() {
    luna::subscribe(INPUT_URI, json!({}), || TOLD.store(false, Ordering::Relaxed), |mut r| {
        let whole = r["devices"].is_array() && r["returnValue"] != false;
        TOLD.store(whole, Ordering::Relaxed);
        if whole {
            *lock(&PORTS) = (now(), r["devices"].take())
        }
    })
}
pub fn inputs() -> Value {
    inputs_of(ports())
}
/// The same out of what the TV said last, for the first picture of a panel: nobody waits for it, and the panel asks anew by itself.
pub fn known_inputs() -> Option<Value> {
    let kept = lock(&PORTS);
    // Without the TV's own word an old one could show a tab of what is gone.
    if !TOLD.load(Ordering::Relaxed) && now() - kept.0 >= 60_000. {
        return None;
    }
    let devices = kept.1.clone();
    drop(kept);
    devices.is_array().then(|| inputs_of(devices))
}
fn inputs_of(devices: Value) -> Value {
    let saved = store::json(INPUTS);
    let mut logos = json!({});
    for k in ["ps5", "pc", "streamer"] {
        let file = store::base().join("logos").join(format!("{k}.png"));
        if file.exists() {
            logos[k] = json!(format!("/icon?p={}", encode(&file.to_string_lossy())))
        }
    }
    let under = core().under.clone();
    let ports: Vec<Value> = (1..=4).map(|port| {
        let id = format!("com.webos.app.hdmi{port}");
        let none = json!({});
        let d = list(&devices).iter().find(|d| d["appId"] == id.as_str()).unwrap_or(&none);
        let mine = &saved[&id];
        let label = d["label"].as_str().unwrap_or("");
        let icon = match d["icon"].as_str().unwrap_or("") {
            i if i.starts_with('/') => format!("/icon?p={}", encode(i)),
            i if i.starts_with("http://") || i.starts_with("https://") => i.into(),
            _ => String::new(),
        };
        let kind = mine["kind"].as_str().filter(|k| KINDS.contains(k)).unwrap_or("auto");
        let own = |key: &str, all: &[&'static str]| mine[key].as_str().and_then(|v| all.iter().find(|a| **a == v)).copied().unwrap_or("auto");
        json!({"id":id,"port":port,"label":label,"tvIcon":icon,"connected":d["connected"].as_bool(),"signalActive":d["hdmiSignalExist"].as_bool(),
            "deviceState":state::state(d),"kind":kind,"shown":if kind == "auto" { device_at(port, d) } else { kind.into() },"hidden":mine["hidden"] == true,
            "logo":own("logo", &LOGOS),"symbol":own("symbol", &SYMBOLS),"tab":mine["tab"] != false})
    }).collect();
    json!({"logos":logos,"current":if is_port(&under) { under } else { String::new() },"inputs":ports})
}
pub fn set_input(b: &Value) {
    let mut all = Value::Object(store::object(INPUTS));
    let mine = &mut all[b["id"].as_str().unwrap_or("")];
    if !mine.is_object() {
        *mine = json!({})
    }
    if b["kind"].as_str().is_some_and(|k| KINDS.contains(&k)) {
        mine["kind"] = b["kind"].clone()
    }
    for (key, all) in [("logo", &LOGOS[..]), ("symbol", &SYMBOLS[..])] {
        if b[key].as_str().is_some_and(|k| all.contains(&k)) {
            mine[key] = b[key].clone()
        }
    }
    for key in ["hidden", "tab"] {
        if b[key].is_boolean() {
            mine[key] = b[key].clone()
        }
    }
    store::save(INPUTS, &all);
}
#[cfg(test)]
#[test]
fn removable_and_guessed() {
    let app = |id: &str, folder: &str| json!({"id":id,"removable":true,"folderPath":format!("{folder}/usr/palm/applications/{id}")});
    assert_eq!(removal(&app("a.b", "/media/developer/apps")), Some("dev/remove"));
    assert_eq!(removal(&app("a.b", "/media/cryptofs/apps")), Some("remove"));
    assert_eq!(removal(&app("a.b", "/usr/palm")), None);
    assert_eq!(removal(&app(SCARLET, "/media/developer/apps")), None);
    let all: Value = serde_json::from_str(include_str!("../../test/input-devices.json")).unwrap();
    for t in list(&all) {
        assert_eq!(guess(&state::names(&t["device"])), t["kind"], "{}", t["device"])
    }
    assert!(is_port("com.webos.app.hdmi3") && !is_port("com.webos.app.hdmi5") && !is_port("com.webos.app.hdmi33"));
}
