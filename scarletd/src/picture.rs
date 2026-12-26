//! Brightness, picture modes, Game Optimizer, the soundbar, the volume and the screen itself (parts of tv/aurorad.js).
use crate::{base::{lock, now}, core, log, luna, settings, store::{self, list}};
use serde_json::{json, Value};
use std::sync::Mutex;

const GET: &str = "luna://com.webos.settingsservice/getSystemSettings";
const SET: &str = "luna://com.webos.settingsservice/setSystemSettings";
/* Picture modes have one name for each kind of picture: SDR "eco", "cinema", "normal" (Standard), HDR "hdrEco", Dolby Vision
   "dolbyHdrCinema". The launcher and the buttons speak in base names; these turn them into the name for the picture on screen. */
fn range_of(raw: &str) -> &'static str {
    if raw.starts_with("dolbyHdr") { "dolbyHdr" } else if raw.starts_with("hdr") { "hdr" } else { "" }
}
pub fn base(raw: &str) -> String {
    let rest = raw.strip_prefix(range_of(raw)).unwrap_or(raw);
    let mut c = rest.chars();
    let b = if rest.len() < raw.len() { c.next().map_or(String::new(), |f| f.to_lowercase().chain(c).collect()) } else { rest.to_owned() };
    if b == "normal" { "standard".into() } else { b }
}
fn raw(base: &str, range: &str) -> String {
    if range.is_empty() {
        return if base == "standard" { "normal".into() } else { base.into() };
    }
    let mut c = base.chars();
    format!("{range}{}", c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()))
}
const MENU: [&str; 10] = ["vivid", "standard", "eco", "cinemaBright", "cinema", "sports", "game", "filmMaker", "expert1", "expert2"];
fn known(range: &str) -> Vec<String> {
    static KEPT: Mutex<Vec<(String, f64, Vec<String>)>> = Mutex::new(vec![]);
    if let Some(k) = lock(&KEPT).iter().find(|k| k.0 == range && now() - k.1 < 15_000.) {
        return k.2.clone();
    }
    let r = luna::call("luna://com.webos.settingsservice/getSystemSettingDesc", json!({"category":"picture","keys":["pictureMode"]}));
    let v = &r["results"][0]["values"];
    let names: Vec<String> = list(if v["arrayExt"].is_array() { &v["arrayExt"] } else { &v["array"] }).iter()
        .filter_map(|x| x.as_str().or_else(|| (x["active"] != false).then(|| x["value"].as_str())?)).filter(|x| !x.is_empty()).map(str::to_owned).collect();
    if !names.is_empty() {
        let mut k = lock(&KEPT);
        k.retain(|k| k.0 != range);
        k.push((range.into(), now(), names.clone()))
    }
    names
}
fn preset() -> Value {
    let front = core::front();
    let r = luna::call(GET, json!({"category":"picture","keys":["backlight","pictureMode"]}));
    let name = r["settings"]["pictureMode"].as_str().unwrap_or("");
    let range = if name.is_empty() {
        let d = r["dimension"]["dynamicRange"].as_str().unwrap_or("").to_lowercase();
        if d.starts_with("dolby") { "dolbyHdr" } else if d.starts_with("hdr") || d.starts_with("hlg") { "hdr" } else { "" }
    } else {
        range_of(name)
    };
    let known = known(range);
    let accepted: Vec<String> = known.iter().filter(|m| range_of(m) == range).map(|m| base(m)).collect();
    let first = ["standard", "eco", "cinema", "filmMaker", "game", "sports", "vivid"];
    let mut modes: Vec<String> = if accepted.is_empty() {
        first.iter().filter(|m| range != "dolbyHdr" || !matches!(**m, "eco" | "sports")).map(|m| (*m).to_owned()).collect()
    } else {
        let mut m: Vec<String> = first.iter().filter(|m| accepted.iter().any(|a| a == *m)).map(|m| (*m).to_owned()).collect();
        m.extend(accepted.iter().filter(|a| !first.contains(&a.as_str())).cloned());
        m
    };
    let current = base(name);
    if !current.is_empty() && !modes.contains(&current) {
        modes.push(current.clone())
    }
    // Every kind's modes, so the presets of the other kinds can be shown too.
    let mut all = json!({"sdr":[],"hdr":[],"dolby":[]});
    for (key, r) in [("sdr", ""), ("hdr", "hdr"), ("dolby", "dolbyHdr")] {
        all[key] = MENU.iter().filter(|m| known.iter().any(|k| range_of(k) == r && base(k) == **m)).map(|m| json!(m)).collect()
    }
    let light = r["settings"]["backlight"].as_str().and_then(|b| b.parse::<i64>().ok()).or(r["settings"]["backlight"].as_i64());
    // Another app came in front while the TV was asked: then nobody can say whose values these are.
    let front = if core::front() == front { json!(front) } else { Value::Null };
    json!({"front":front,"backlight":light,"pictureMode":current,"raw":name,"range":match range { "dolbyHdr" => "dolby", "hdr" => "hdr", _ => "sdr" },"modes":modes,"allModes":all})
}
/// LG's Game Optimizer for the input it is set for: (mode, input, value).
fn optimizer() -> (Value, String, String) {
    let r = luna::call(GET, json!({"category":"other","keys":["gameMode","enableQuickGame"]}));
    let mode = r["settings"]["gameMode"].clone();
    let input = r["dimension"]["gameInput"].as_str().unwrap_or("").to_owned();
    let value = if mode.is_object() { &mode[&input] } else { &mode }.as_str().unwrap_or("").to_owned();
    (mode, input, value)
}
pub fn game_on() -> bool {
    optimizer().2 == "on"
}
/// The preset the viewer chose last: two can share a mode. (id, mode, range)
static CHOSEN: Mutex<Option<(String, Value, Value)>> = Mutex::new(None);
pub fn read() -> Value {
    let (mut p, game) = std::thread::scope(|s| {
        let game = s.spawn(game_on);
        (preset(), game.join().unwrap_or(false))
    });
    p["gameOptimizerActive"] = json!(game);
    let chosen = lock(&CHOSEN).as_ref().filter(|c| c.1 == p["pictureMode"] && c.2 == p["range"]).map_or(String::new(), |c| c.0.clone());
    p["presetId"] = json!(chosen);
    p
}
pub fn toast(text: &str, important: bool) {
    if store::config()["toasts"] == false || !important && settings::on("dnd") {
        return;
    }
    luna::call_for("luna://com.webos.notification/createToast", json!({"sourceId":"com.webos.service.secondscreen.gateway","message":text,"noaction":true}), 2000);
}
/// `mode` is a base name. `front` and `seen`: the app and the mode this was chosen for. With another one there by now, or where this picture
/// does not have it, nothing is written.
fn set_mode(mode: &str, front: &str, seen: &Value) -> Result<(), String> {
    let p = preset();
    if p["front"] != front || seen.is_string() && p["raw"] != *seen {
        return Err(crate::tvset::MOVED.into());
    }
    let range = match p["range"].as_str() { Some("dolby") => "dolbyHdr", Some("hdr") => "hdr", _ => "" };
    let known = known(range);
    let name = known.iter().find(|k| range_of(k) == range && base(k) == base(mode)).cloned().unwrap_or_else(|| raw(&base(mode), range));
    if !known.is_empty() && !known.contains(&name) {
        log!("picture mode {mode} is not available for {} pictures", p["range"]);
        return Err("Picture mode is unavailable for this picture".into());
    }
    if core::front() != front {
        return Err(crate::tvset::MOVED.into());
    }
    let r = luna::call(SET, json!({"category":"picture","settings":{"pictureMode":name}}));
    forget_light();       // the brightness changes with the mode
    let refused = r["returnValue"] == false;
    log!("picture mode {} -> {name}{}", p["raw"].as_str().unwrap_or(""), if refused { format!(" refused: {}", luna::why(&r)) } else { String::new() });
    if !refused {
        eco_light(base(mode) == "eco", true);
        if core::is_home(&core::front()) {
            crate::small::steady::follow()
        }
    }
    if refused { Err("Picture mode is unavailable for this picture".into()) } else { Ok(()) }
}
/// Counts the modes that were chosen here: what was read before one of them is old.
static CHOICES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Each input and app has a picture mode of its own: the menus follow the one on screen.
pub fn follow_eco() {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    crate::base::cancel(NEXT.load(std::sync::atomic::Ordering::SeqCst));
    NEXT.store(crate::base::after(1200, || if !core::dark() {
        let choices = CHOICES.load(std::sync::atomic::Ordering::SeqCst);
        crate::tvset::learn();
        let mode = preset()["pictureMode"].as_str().unwrap_or("").to_owned();
        if !mode.is_empty() && choices == CHOICES.load(std::sync::atomic::Ordering::SeqCst) {
            eco_light(mode == "eco", false)
        }
    }), std::sync::atomic::Ordering::SeqCst)
}
fn eco_next(now: i64, before: Option<i64>, eco: bool) -> Option<i64> {
    const DIM: i64 = 15;
    ((now == DIM) != eco).then(|| if eco { DIM } else { before.unwrap_or(100) })
}
/// Eco also turns the menus down to 15 %. Leaving it gives them back what they had, unless the viewer changed them meanwhile.
pub fn eco_light(eco: bool, chosen: bool) {
    if chosen {
        CHOICES.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    // Only when that changes: what the viewer sets while it stays the same is kept.
    static LAST: Mutex<Option<bool>> = Mutex::new(None);
    let last = lock(&LAST).replace(eco);
    if last == Some(eco) || !chosen && last.is_none() && eco {
        return;
    }
    let now = settings::ui_light();
    let Some(next) = eco_next(now, store::remembered("lightBeforeEco").as_i64(), eco) else { return };
    if eco {
        store::remember("lightBeforeEco", json!(now))
    }
    crate::base::spawn(move || {
        crate::keys::light(next);
        // Scarlet in front reads its settings when it is told to.
        core::scarlet_press("settings");
    })
}
/// POST /picture. `front` and `raw`: what was on the screen when the viewer chose, as `read` gave it. The change belongs to that one: with
/// another app, input or picture mode there by now nothing is written.
pub fn post(b: &Value) -> Result<Value, String> {
    let front = core::front();
    // While nobody listens to the signal the TV is asked for its mode.
    let mode = || crate::signal::mode().or_else(|| luna::settings(json!({"category":"picture","keys":["pictureMode"]}))["pictureMode"].as_str().map(str::to_owned));
    let gone = || b["front"].as_str().is_some_and(|f| f != core::front()) || b["raw"].as_str().is_some_and(|m| mode().is_some_and(|now| now != m));
    if b["front"].as_str().is_some_and(|f| f != front) {
        return Err(crate::tvset::MOVED.into());
    }
    let word = |k: &str| b[k].as_str().filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric()));
    if let Some(mode) = word("pictureMode") {
        set_mode(mode, &front, &b["raw"])?
    }
    if let Some(v) = b["backlight"].as_f64() {
        let _one = lock(&BRIGHT);
        // Waited for another change, or for the mode above.
        if core::front() != front || b["pictureMode"].is_null() && gone() {
            return Err(crate::tvset::MOVED.into());
        }
        set_light(v as i64, &front);
    }
    let mut p = read();
    if let Some(id) = b["presetId"].as_str().filter(|i| settings::re!("^[a-zA-Z0-9_-]{1,64}$").is_match(i)) {
        if p["pictureMode"] == base(b["pictureMode"].as_str().unwrap_or("")) {
            *lock(&CHOSEN) = Some((id.into(), p["pictureMode"].clone(), p["range"].clone()));
            p["presetId"] = json!(id)
        }
    }
    Ok(p)
}

/// The brightness, when it was read, and what was in front then: every input and app has one of its own.
static LIGHT: Mutex<Option<(i64, f64, String)>> = Mutex::new(None);
/// Something else changed the brightness, or what it belongs to.
pub fn forget_light() {
    *lock(&LIGHT) = None
}
/// One change of the brightness after the other, so fast presses each count.
static BRIGHT: Mutex<()> = Mutex::new(());
/// None: the TV did not say, and nothing may be made of that.
fn light(front: &str) -> Option<i64> {
    // Not for long: the TV can change the picture mode by itself, and that has a brightness of its own.
    if let Some(l) = lock(&LIGHT).as_ref().filter(|l| now() - l.1 < 2000. && l.2 == front) {
        return Some(l.0);
    }
    let s = luna::settings(json!({"category":"picture","keys":["backlight"]}));
    let v = s["backlight"].as_str().and_then(|b| b.parse().ok()).or(s["backlight"].as_i64())?;
    if core::front() != front {
        return None;
    }
    *lock(&LIGHT) = Some((v, now(), front.to_owned()));
    Some(v)
}
fn unknown() -> Value {
    json!({"returnValue":false,"errorText":"The TV did not say its brightness"})
}
/// `front`: what this brightness was chosen for.
fn set_light(v: i64, front: &str) -> Value {
    if core::front() != front {
        return json!({"returnValue":false,"errorText":crate::tvset::MOVED});
    }
    let v = v.clamp(0, 100);
    let r = luna::call(SET, json!({"category":"picture","settings":{"backlight":v}}));
    *lock(&LIGHT) = (luna::done(&r) && core::front() == front).then(|| (v, now(), front.to_owned()));
    if store::config()["brightnessToasts"] == true {
        toast(&format!("Brightness {v}"), false)
    }
    json!({"backlight":v,"returnValue":r["returnValue"]})
}
pub fn brighter(up: bool) -> Value {
    let _one = lock(&BRIGHT);
    let step = settings::text("brightStep").parse().ok().or(store::config()["brightnessStep"].as_i64()).unwrap_or(5);
    let front = core::front();
    light(&front).map_or_else(unknown, |v| set_light(v + if up { step } else { -step }, &front))
}
pub fn bright_zero() -> Value {
    static WAS: Mutex<Option<i64>> = Mutex::new(None);
    let _one = lock(&BRIGHT);
    let front = core::front();
    let Some(cur) = light(&front) else { return unknown() };
    let mut was = lock(&WAS);
    match was.take() {
        Some(v) if cur == 0 => set_light(v, &front),
        _ => {
            *was = Some(cur);
            set_light(0, &front)
        }
    }
}
/// Eco, and pressed again Cinema. One after another: right after a start a change takes seconds.
pub fn eco() -> Value {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let front = core::front();
    let to = if preset()["pictureMode"] == "eco" { "cinema" } else { "eco" };
    json!({"returnValue":set_mode(to, &front, &Value::Null).is_ok()})
}
pub fn game() -> Value {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let front = core::front();
    let p = preset();
    let mode = p["pictureMode"].as_str().unwrap_or("").to_owned();
    let (mut table, input, value) = optimizer();
    let supported = matches!(value.as_str(), "on" | "off");
    let on = if supported { value == "off" } else { mode != "game" };
    let input = if supported { input } else { String::new() };
    if supported {
        let v = json!(if on { "on" } else { "off" });
        if table.is_object() { table[&input] = v } else { table = v }
        if core::front() != front {
            return json!({"returnValue":false,"errorText":crate::tvset::MOVED});
        }
        let r = luna::call(SET, json!({"category":"other","settings":{"gameMode":table}}));
        if !luna::done(&r) {
            return r;
        }
    }
    if on && !mode.is_empty() && mode != "game" {
        if input.is_empty() {
            store::remember("lastNonGameMode", json!(mode))
        } else {
            let mut by = store::remembered("lastNonGameModeByInput");
            if !by.is_object() {
                by = json!({})
            }
            by[&input] = json!(mode);
            store::remember("lastNonGameModeByInput", by)
        }
    }
    if on {
        return json!({"returnValue":set_mode("game", &front, &Value::Null).is_ok()});
    }
    if mode != "game" {
        return json!({"returnValue":true});
    }
    let by = store::remembered("lastNonGameModeByInput");
    let last = store::remembered("lastNonGameMode");
    json!({"returnValue":set_mode(by[&input].as_str().or(last.as_str()).unwrap_or("cinema"), &front, &Value::Null).is_ok()})
}
pub fn soundbar() -> Value {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let ir = "luna://com.webos.service.irdbmanager/";
    let d = luna::call_for(&format!("{ir}getDevices"), json!({}), 3000);
    if !list(&d["deviceList"]).iter().any(|d| d["deviceType"] == "audio" && d["connectedInput"] == "OPTICAL" && d["hasPowerKey"] == true) {
        return json!({"returnValue":false,"errorText":"Set up the optical soundbar in LG Universal Control"});
    }
    let r = luna::call_for(&format!("{ir}sendIrCommand"), json!({"deviceType":"audio","buttonState":"single","keyCode":"IR_KEY_POWER"}), 3000);
    log!("soundbar power {}", if luna::done(&r) { "accepted".into() } else { luna::why(&r) });
    r
}
pub fn volume() -> Value {
    let mut r = luna::call_for("luna://com.webos.audio/getVolume", json!({}), 3000);
    if !luna::done(&r) {
        r = luna::call_for("luna://com.webos.service.audio/master/getVolume", json!({}), 3000)
    }
    let v = if r["volumeStatus"].is_object() { &r["volumeStatus"] } else { &r };
    json!({"volume":v["volume"].as_f64().map(|v| v as i64)})
}
pub fn set_volume(v: f64) -> Value {
    let v = json!({"volume":v.round().clamp(0., 100.) as i64});
    if !luna::done(&luna::call_for("luna://com.webos.audio/setVolume", v.clone(), 3000)) {
        luna::call_for("luna://com.webos.service.audio/master/setVolume", v, 3000);
    }
    volume()
}
fn power(method: &str) -> Value {
    let ask = |p: &str| luna::call_for(&format!("luna://com.webos.service.tvpower/{p}/{method}"), json!({}), 2000);
    let r = ask("power2");
    if luna::done(&r) { r } else { ask("power") }
}
/// The screen goes dark and the sound stays. A second press while that runs waits for the first.
static SCREEN: Mutex<()> = Mutex::new(());
pub fn screen_off() -> Value {
    let Ok(_one) = SCREEN.try_lock() else {
        drop(lock(&SCREEN));
        return json!({"returnValue":true});
    };
    core::activity(false, false);
    let r = power("turnOffScreen");
    log!("screen-off {}", if luna::done(&r) { "accepted".into() } else { luna::why(&r) });
    r
}
pub fn switching() -> bool {
    SCREEN.try_lock().is_err()
}
/// Home was pressed: the picture comes back first.
pub fn screen_on() {
    drop(lock(&SCREEN));
    if core::dark() {
        power("turnOnScreen");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eco_and_the_menus() {
        assert_eq!([eco_next(100, None, true), eco_next(30, None, true), eco_next(15, Some(30), true)], [Some(15), Some(15), None]);
        // Back to what it was; a brightness the viewer chose meanwhile stays.
        assert_eq!([eco_next(15, Some(30), false), eco_next(15, None, false), eco_next(100, Some(30), false)], [Some(30), Some(100), None]);
    }
    #[test]
    fn names_of_modes() {
        for (r, b) in [("normal", "standard"), ("hdrStandard", "standard"), ("dolbyHdrCinemaBright", "cinemaBright"), ("eco", "eco"), ("hdrFilmMaker", "filmMaker")] {
            assert_eq!(base(r), b);
            assert_eq!(raw(b, range_of(r)), r);
        }
    }
}
