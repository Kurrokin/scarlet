//! The viewer's settings: what is kept, which values are known, and the look a new TV starts with (settings part of tv/aurorad.js,
//! tv/scarlet.js, tv/picture-presets.js and tv/first-look.js).
use crate::{base::{lock, now}, log, store};
use serde_json::{json, Map, Value};
use std::{path::Path, sync::{Mutex, OnceLock}};

type Table = Map<String, Value>;
const TEXT: &[&str] = &["theme", "activeProfile", "fwSpeed", "plexPlayer", "pcTheme", "pcAppearance", "tvTab", "animeTab", "settingsDesign", "overallTheme",
    "inputPickerTheme", "inputPickerSize", "barSide", "clockZone", "ccClockZone", "glassTint", "glassTintStrength", "hdmiStyle", "glassClear",
    "screenGlass", "youtubeThumbs", "clockWeather", "hdmiMark", "hdmiOff", "pcEpisodes", "submenuSettings", "hdmiButtons", "settingsGlass", "pointerNav", "hdmiPlace", "hdmiSide", "coloursShow",
    "hdmiTabPress", "hdmiTabSize", "hdmiTabLookSlim", "hdmiTabLookMedium", "hdmiTabLookLarge", "hdmiTabLookFull", "hdmiTabLookDynamic", "hdmiMenuLayout", "hdmiMenuLook", "hdmiMenuLight", "brightStep", "quickSide", "quickArrow", "tvButton", "appleTile", "pcLogo", "hdmiSymbols", "quickSize", "quickSliderStyle"];
const FLAG: &[&str] = &["intro", "notifications", "dnd", "blueHold", "profilesOff", "nativeTvSettings", "scarletHome", "ccFeatureButtonsManaged",
    "ccPixelButtonsManaged", "ccCastTilesManaged", "askLgSettings", "btOpen", "dynamicHeader", "clockMerged", "clockTemp", "ccTemp", "ccDimButtonManaged",
    "startOnLauncher", "pictureShowAll", "ccTime", "ccDate", "clockDate", "keepPlaces", "homeReturns", "headerArrow", "youtubeThumbsAll", "mediaColours", "pointerLeaves",
    "hdmiTabs", "hdmiTabDynamic", "hdmiTabColour", "hdmiTabDot", "quickInfo", "quickInfoBoxes", "quickInfoColour", "hdmiShrink", "hdmiMenuEdge", "hdmiTvInfo", "pickerLogos", "pickerDot", "pickerOff", "quickSlider"];
const NUMBER: &[&str] = &["idleSeconds", "pausedIdleSeconds", "uiLight"];
const OBJECT: &[&str] = &["profiles", "ccOrder", "weather", "ccShown", "ccApps", "plexLibs", "headerHidden", "ccGridShown", "ccGridWidths",
    "hiddenLauncherApps", "settingsOrder", "tvSettingsOrder", "scarletTvPrefs", "scarletAnimePrefs", "picturePresets", "pictureHidden", "headerModes",
    "themes", "layouts", "recentMenus", "homeInputs", "settingsRows", "wheel", "animeShelves", "animeHidden", "buttonHolds", "quickPins", "hdmiLooks", "hdmiMenuHidden", "squares"];
const RETIRED: &[&str] = &["tvLaunchMode", "tvAppId", "streamingTheme", "glassTvSettings", "ccGlassButtonManaged", "tvSettingsLayout", "greenHold",
    "scarletTvGrid", "scarletAnimeGrid", "nativePanels", "crimson"];
const THEMES: &[&str] = &["aurora", "glass", "midnight", "black", "crimson", "mylook", "dynamic"];
const PARTS: &[&str] = &["home", "quick", "picker", "recents", "tv", "anime", "pc", "settings"];
const SHORTCUTS: &[&str] = &["pictureCycle", "wifi", "bluetooth", "sleep", "dashboard", "wallpaperCycle", "pixelCleaningBig", "airplayBig", "chromecastBig",
    "miracastBig", "discoveryBig", "voiceBig", "webosBig", "quickSize"];
fn layouts(part: &str) -> &'static [&'static str] {
    match part {
        "home" => &["crimson", "tempest", "stillwater", "icons"],
        "quick" | "picker" | "recents" => &["crimson", "tempest"],
        _ => &["crimson"],
    }
}
const GLASS: &[&str] = &["0", "10", "30", "50", "100"];
const MENU_LAYOUTS: &[&str] = &["original", "hybrid"];
/// How an HDMI tab looks; each size of the tabs has its own.
const TAB_LOOKS: &[&str] = &["name", "plain", "logo", "glass", "fill"];
/// Choices of one word: any other value goes.
const WORDS: &[(&str, &[&str])] = &[
    ("plexPlayer", &["auto", "aurora-play", "aurora", "plxnative"]),
    ("pcTheme", &["aurora", "classic", "native", "cinema", "fusion", "showcase"]),
    ("pcAppearance", &["native", "previous"]),
    ("tvTab", &["integrated", "app", "browser", "livetv"]),
    ("animeTab", &["integrated", "app"]),
    ("overallTheme", THEMES),
    ("inputPickerTheme", &["overall", "aurora", "glass"]),
    ("inputPickerSize", &["small", "medium", "large"]),
    ("glassTint", &["none", "classic", "blue", "purple", "pink", "red", "orange", "gold", "green", "teal"]),
    ("glassTintStrength", &["light", "medium", "strong"]),
    ("settingsDesign", &["split", "tiles", "sidebar", "classic"]),
    ("hdmiStyle", &["dark", "glass"]),
    ("submenuSettings", &["launcher", "split", "tiles", "sidebar", "classic", "list"]),
    ("pcEpisodes", &["side", "page", "thumbs", "classic", "list", "grid"]),
    ("hdmiMark", &["dot", "button"]),
    ("hdmiButtons", &["small", "open"]),
    ("pointerNav", &["free"]),
    ("settingsGlass", &["everywhere", "apps", "hdmi", "menus"]),
    ("hdmiPlace", &["dock-left", "dock-right", "clock-under", "clock-beside", "button-under", "button-beside"]),
    ("hdmiSide", &["right"]),
    ("coloursShow", &["own"]),
    ("hdmiTabPress", &["switch"]),
    ("hdmiTabSize", &["medium", "large", "full"]),
    ("hdmiTabLookSlim", TAB_LOOKS),
    ("hdmiTabLookMedium", TAB_LOOKS),
    ("hdmiTabLookLarge", TAB_LOOKS),
    ("hdmiTabLookFull", TAB_LOOKS),
    ("hdmiTabLookDynamic", &["plain", "logo", "glass", "fill"]),
    ("hdmiMenuLayout", MENU_LAYOUTS),
    ("hdmiMenuLook", &["match", "each"]),
    ("hdmiMenuLight", &["30", "50", "70", "85"]),
    ("brightStep", &["1", "2", "10"]),
    ("quickSide", &["left"]),
    ("quickArrow", &["hdmi", "off"]),
    ("tvButton", &["page"]),
    ("appleTile", &["white", "glass"]),
    ("pcLogo", &["windows4", "pc", "desk"]),
    ("hdmiSymbols", &["earlier"]),
    // Five sizes; without one it is the fourth, as large as it always was.
    ("quickSize", &["1", "2", "3", "5"]),
    ("quickSliderStyle", &["steps", "beads"]),
    ("hdmiOff", &["red", "grey"]),
    ("glassClear", GLASS),
    ("screenGlass", GLASS),
    ("youtubeThumbs", &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"]),
    ("barSide", &["left", "right"]),
    ("clockWeather", &["off", "temp", "both"]),
];
/// Lists of names, each at most once and in the viewer's order, or in ours (`true`).
const LISTS: &[(&str, &[&str], bool)] = &[
    ("settingsOrder", &["appearance", "home", "quick", "inputs", "remote", "streaming", "pc", "apps", "screensaver", "profiles", "privacy", "system"], false),
    ("tvSettingsOrder", &["picture", "motion", "sound", "network", "sources", "gaming", "general", "pointer", "access", "privacy"], false),
    ("headerHidden", &["plex", "tv", "anime", "apps", "walls"], true),
    ("ccGridShown", SHORTCUTS, true),
];
macro_rules! re {
    ($t:expr) => {{
        static R: std::sync::OnceLock<regex_lite::Regex> = std::sync::OnceLock::new();
        R.get_or_init(|| regex_lite::Regex::new($t).unwrap())
    }};
}
pub(crate) use re;

/// The first `most` different texts that are right.
fn distinct(v: &Value, most: usize, ok: impl Fn(&str) -> bool) -> Value {
    let mut out: Vec<Value> = vec![];
    for x in store::list(v) {
        if x.as_str().is_some_and(&ok) && !out.contains(x) && out.len() < most {
            out.push(x.clone())
        }
    }
    Value::Array(out)
}
fn pick(v: &Value, keys: &[&str], ok: impl Fn(&Value, &str) -> bool) -> Value {
    Value::Object(keys.iter().filter(|k| ok(&v[**k], k)).map(|k| ((*k).to_owned(), v[*k].clone())).collect())
}
/// Lists of the viewer's own picture presets.
fn presets(v: &Value) -> Value {
    let mut ids: Vec<&str> = vec![];
    store::list(v).iter().take(40).filter_map(|p| {
        let (id, name, mode) = (p["id"].as_str()?, p["name"].as_str()?.trim(), p["mode"].as_str()?);
        if !re!("^[a-zA-Z0-9_-]{1,64}$").is_match(id) || ids.contains(&id) || name.is_empty() || !re!("^[a-zA-Z0-9]{1,48}$").is_match(mode) {
            return None;
        }
        ids.push(id);
        let mut out = json!({"id":id,"name":name.chars().take(48).collect::<String>(),"mode":mode});
        if let Some(b) = p["backlight"].as_f64() {
            out["backlight"] = json!(b.round().clamp(0., 100.) as i64)
        }
        Some(out)
    }).collect()
}
/// A place for the weather: {city, lat, lon}.
pub fn place(w: &Value) -> Option<Value> {
    let (city, lat, lon) = (w["city"].as_str()?, w["lat"].as_f64()?, w["lon"].as_f64()?);
    (city.chars().count() <= 80 && lat.abs() <= 90. && lon.abs() <= 180.).then(|| json!({"city":city,"lat":w["lat"],"lon":w["lon"]}))
}
/// Takes away every value nobody knows.
fn clean(s: &mut Table, mylook: bool) {
    if s.get("uiLight").and_then(Value::as_f64) == Some(50.) {
        s.insert("uiLight".into(), json!(30));
    }
    if !s.get("uiLight").and_then(Value::as_f64).is_some_and(|v| v == 15. || v == 30. || v == 100.) {
        s.remove("uiLight");
    }
    // Four sizes until 2026-12-24, ten since.
    if let Some(new) = s.get("youtubeThumbs").and_then(Value::as_str).and_then(|v| [("tiny", "2"), ("small", "6"), ("normal", "9"), ("large", "10")].iter().find(|o| o.0 == v)) {
        s.insert("youtubeThumbs".into(), json!(new.1));
    }
    // Square corners were a layout of two parts until 2026-12-26; since then every part can have them, with any layout.
    for (part, was) in [("quick", s.get("layouts").is_some_and(|l| l["quick"] == "square")), ("picker", s.get("inputPickerTheme").is_some_and(|t| t == "regular"))] {
        if was {
            let all = s.entry("squares").or_insert_with(|| json!({}));
            if !all.is_object() {
                *all = json!({})
            }
            all[part] = json!(true)
        }
    }
    for (key, words) in WORDS {
        let ok = s.get(*key).and_then(Value::as_str).is_some_and(|v| words.contains(&v) && (*key != "overallTheme" || v != "mylook" || mylook));
        if !ok {
            s.remove(*key);
        }
    }
    for key in ["clockZone", "ccClockZone"] {
        if s.get(key).and_then(Value::as_str).is_some_and(|z| z.len() > 40 || !re!("^(?:|UTC|[A-Z][A-Za-z_]+(?:/[A-Z][A-Za-z_+-]+){1,2})$").is_match(z)) {
            s.remove(key);
        }
    }
    for (key, names, ours) in LISTS {
        match s.get(*key).filter(|v| v.is_array()) {
            Some(v) => {
                let v = if *ours {
                    names.iter().filter(|n| store::strings(v).any(|x| x == **n)).map(|n| json!(n)).collect()
                } else {
                    distinct(v, 99, |x| names.contains(&x))
                };
                s.insert((*key).into(), v);
            }
            None => {
                s.remove(*key);
            }
        }
    }
    let mut part = |name: &str, make: &dyn Fn(&Value) -> Option<Value>| {
        if let Some(v) = s.get(name) {
            match make(v) {
                Some(v) => s.insert(name.into(), v),
                None => s.remove(name),
            };
        }
    };
    let table = |v: &Value| v.is_object();
    part("hiddenLauncherApps", &|v| v.is_array().then(|| distinct(v, 999, |x| re!(r"^[\w.-]{1,180}$").is_match(x))));
    part("pictureHidden", &|v| v.is_array().then(|| distinct(v, 80, |x| re!("^[a-zA-Z0-9_-]{1,64}$").is_match(x))));
    part("ccGridWidths", &|v| Some(pick(v, SHORTCUTS, |x, _| x == "full" || x == "half")));
    part("weather", &place);
    part("picturePresets", &|v| v.is_array().then(|| presets(v)));
    let word = |x: &Value, words: &[&str]| x.as_str().is_some_and(|x| words.contains(&x));
    part("themes", &|v| table(v).then(|| pick(v, PARTS, |x, _| word(x, THEMES))));
    part("layouts", &|v| table(v).then(|| pick(v, PARTS, |x, k| word(x, layouts(k)))));
    part("squares", &|v| table(v).then(|| pick(v, PARTS, |x, _| *x == true)));
    // An input can have a menu of its own layout.
    part("hdmiLooks", &|v| table(v).then(|| pick(v, &["1", "2", "3", "4"], |x, _| x == "scarlet" || word(x, MENU_LAYOUTS))));
    part("quickPins", &|v| v.is_array().then(|| distinct(v, 6, crate::tvset::pinnable)));
    // What the viewer took out of the menu of an input.
    part("hdmiMenuHidden", &|v| table(v).then(|| Value::Object(["tiles", "game", "pages"].iter().filter(|k| v[**k].is_array())
        .map(|k| ((*k).to_owned(), distinct(&v[*k], 40, |s| re!(r"^[a-zA-Z.]{2,60}$").is_match(s)))).collect())));
    part("headerModes", &|v| table(v).then(|| pick(v, &["home", "pc", "tv", "anime"], |x, _| word(x, &["glass", "blend"]))));
    part("recentMenus", &|v| table(v).then(|| pick(v, &["plex", "tv", "anime"], |x, _| x.is_boolean())));
    part("homeInputs", &|v| table(v).then(|| pick(v, &["com.webos.app.hdmi1", "com.webos.app.hdmi2", "com.webos.app.hdmi3", "com.webos.app.hdmi4"], |x, _| x.is_boolean())));
    // The rows of the anime page that show something else: nothing, up to five genres or studios.
    part("animeShelves", &|v| table(v).then(|| Value::Object(["releases", "latest_aired", "trending", "new_on_site", "upcoming"].iter().filter_map(|k| {
        let by = v[*k]["by"].as_str().filter(|b| matches!(*b, "off" | "genre" | "studio"))?;
        let of = distinct(&v[*k]["of"], 5, |s| !s.is_empty() && s.len() <= 60);
        Some(((*k).to_owned(), if by == "off" { json!({"by":by}) } else { json!({"by":by,"of":of}) }))
    }).collect())));
    part("buttonHolds", &|v| table(v).then(|| Value::Object(v.as_object().unwrap().iter().filter(|(k, _)| re!("^[0-9]{3,4}$").is_match(k)).filter_map(|(k, h)| {
        let (how, _) = crate::remote::HOLDS.iter().find(|(how, _)| h[*how].as_str().is_some_and(crate::remote::can_hold))?;
        Some((k.clone(), json!({*how:h[*how]})))
    }).collect())));
    part("animeHidden", &|v| {
        let mut ids = std::collections::HashSet::new();
        Some(v.as_array()?.iter().filter_map(|h| {
            let (id, title) = (h["id"].as_str()?, h["title"].as_str()?);
            (re!("^[a-z0-9-]{2,260}$").is_match(id) && ids.insert(id.to_owned())).then(|| json!({"id":id,"title":title.chars().take(120).collect::<String>()}))
        }).take(500).collect())
    });
    part("settingsRows", &|v| Some(Value::Object(v.as_object()?.iter().take(60).filter(|(k, rows)| re!(r"^[a-z][\w-]{0,40}$").is_match(k) && rows.is_array())
        .map(|(k, rows)| (k.clone(), distinct(rows, 40, |r| !r.is_empty() && r.encode_utf16().count() <= 80))).collect())));
    part("wheel", &|v| table(v).then(|| Value::Object(["anime", "tv"].iter().filter(|k| v[**k].is_object()).map(|k| {
        let keys = |x: &Value| distinct(x, 80, |s| s.encode_utf16().count() < 150);
        ((*k).to_owned(), json!({"order":keys(&v[*k]["order"]),"hidden":keys(&v[*k]["hidden"])}))
    }).collect())));
}
/// The switches older versions wrote become today's.
fn migrate(s: &mut Table) {
    if s.get("tvTab").is_some_and(|v| v == "watched") {
        s.insert("tvTab".into(), json!("integrated"));
    }
    if let Some(old) = s.get("crimson").filter(|v| v.is_object()).cloned() {
        let mut l = s.get("layouts").and_then(Value::as_object).cloned().unwrap_or_default();
        for k in PARTS {
            if old[*k] == true && !l.contains_key(*k) {
                l.insert((*k).into(), json!("crimson"));
            }
        }
        if !l.is_empty() {
            s.insert("layouts".into(), Value::Object(l));
        }
        if old["theme"] == true {
            s.insert("overallTheme".into(), json!("crimson"));
        }
    }
    if !s.contains_key("themes") {
        let mut themes = Table::new();
        for (part, key) in [("tv", "scarletTvPrefs"), ("anime", "scarletAnimePrefs")] {
            let prefs = s.get(key).cloned().unwrap_or_default();
            let theme = if prefs["native"].is_object() { &prefs["native"]["theme"] } else { &prefs["theme"] };
            match theme.as_str() {
                Some("Midnight") => themes.insert(part.into(), json!("midnight")),
                Some("Liquid Glass") => themes.insert(part.into(), json!("glass")),
                _ => None,
            };
        }
        if let Some(t) = s.get("inputPickerTheme").filter(|t| *t == "aurora" || *t == "glass").cloned() {
            themes.insert("picker".into(), t);
        }
        s.insert("themes".into(), Value::Object(themes));
    }
    if s.get("clockTemp").is_some_and(|v| v == true) && !s.contains_key("clockWeather") {
        s.insert("clockWeather".into(), json!("both"));
    }
    for k in RETIRED {
        s.remove(*k);
    }
}

/* Dynamic Default: `look` is what choosing the theme brings back, `settings` the rest of what a new TV starts with, `tv` the TV's own
   settings, given once. */
pub fn dynamic() -> &'static Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../tv/dynamic-default.json")).expect("dynamic-default.json"))
}
/// The look over what is there: a catalog's choices are one table each, of which only those of the look change.
fn look(now: &Table) -> Table {
    let mut out = dynamic()["look"].as_object().cloned().unwrap_or_default();
    for k in ["scarletTvPrefs", "scarletAnimePrefs"] {
        if let Some(l) = out.get(k).and_then(Value::as_object) {
            let mut all = now.get(k).and_then(Value::as_object).cloned().unwrap_or_default();
            all.extend(l.clone());
            out.insert(k.into(), Value::Object(all));
        }
    }
    out
}

struct Kept {
    now: Table,
    /// The saved Default theme (mylook-theme.json), null without one.
    mylook: Value,
}
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
const FILE: &str = "settings.json";
const DUE: &str = "tv-defaults-due";
/// Read once at the start. A file that a power cut damaged is replaced by the copy of the last good start.
pub fn load() {
    let file = store::base().join(FILE);
    let new = !file.exists() && !store::base().join("state.json").exists();
    let mylook = store::json("mylook-theme.json");
    let mylook = if word_of(&mylook["appearance"]["overallTheme"], &["aurora", "glass", "midnight"]) && mylook["wallpaper"]["id"].as_str().is_some_and(|i| re!(r"^\d{8}-mylook$").is_match(i)) { mylook } else { Value::Null };
    let mut s = if new {
        store::save_at(&store::base().join(DUE), "");
        let mut s = dynamic()["settings"].as_object().cloned().unwrap_or_default();
        s.extend(look(&s));
        s.insert("scarletHome".into(), json!(true));
        // The dock too; what this TV does not have is not shown. A TV that has Scarlet already keeps its own.
        if !store::base().join("dock.json").exists() {
            store::save("dock.json", &dynamic()["dock"]);
        }
        s
    } else {
        stored(&file)
    };
    migrate(&mut s);
    clean(&mut s, mylook.is_object());
    if new {
        store::save(FILE, &Value::Object(s.clone()));
    }
    *lock(&KEPT) = Some(Kept { now: s, mylook });
}
fn word_of(v: &Value, words: &[&str]) -> bool {
    v.as_str().is_some_and(|v| words.contains(&v))
}
fn stored(file: &Path) -> Table {
    let text = store::text(FILE);
    let now: Table = serde_json::from_str(&text).unwrap_or_default();
    if !now.is_empty() {
        store::save_at(&store::base().join("settings.json.bak"), &text);
    } else if file.exists() {
        let kept = store::object("settings.json.bak");
        let _ = std::fs::rename(file, store::base().join("settings-damaged.json"));
        log!("settings.json was damaged: {}", if kept.is_empty() { "there is no copy yet" } else { "the copy of the last start is used" });
        if !kept.is_empty() {
            store::save(FILE, &Value::Object(kept.clone()));
            return kept;
        }
    }
    now
}
fn with<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    let mut k = lock(&KEPT);
    f(k.get_or_insert_with(|| Kept { now: Table::new(), mylook: Value::Null }))
}
pub fn get(key: &str) -> Value {
    with(|k| k.now.get(key).cloned().unwrap_or_default())
}
pub fn text(key: &str) -> String {
    get(key).as_str().unwrap_or("").to_owned()
}
pub fn on(key: &str) -> bool {
    get(key) == true
}
/// A switch that is on unless somebody switched it off.
pub fn unless_off(key: &str) -> bool {
    get(key) != false
}
pub fn ui_light() -> i64 {
    get("uiLight").as_i64().filter(|v| matches!(v, 15 | 30)).unwrap_or(100)
}
pub fn weather() -> Value {
    place(&get("weather")).unwrap_or_else(|| store::config()["weather"].clone())
}
/// Seconds without a button until the screensaver, 0 for never.
pub fn idle_seconds() -> f64 {
    get("idleSeconds").as_f64().filter(|s| (0. ..=7200.).contains(s)).unwrap_or_else(|| store::config()["idleSeconds"].as_f64().unwrap_or(15.))
}
/// The same for a title that is paused.
pub fn paused_seconds() -> f64 {
    let s = get("pausedIdleSeconds").as_f64().or(store::config()["pausedIdleSeconds"].as_f64()).filter(|s| (0. ..=7200.).contains(s)).unwrap_or(15.);
    if s > 0. { s } else { idle_seconds() }
}
/// Whether the picture under a panel is shown through its glass.
pub fn screen_glass() -> bool {
    with(|k| {
        let theme = k.now.get("overallTheme").and_then(Value::as_str).unwrap_or("");
        let theme = if theme == "mylook" { k.mylook["appearance"]["overallTheme"].as_str().unwrap_or("") } else { theme };
        !matches!(theme, "midnight" | "black") && k.now.get("screenGlass").is_none_or(|v| v != "0")
    })
}
/// The settings as the launcher gets them.
pub fn answer() -> Value {
    with(|k| {
        let mut s = k.now.clone();
        s.insert("scarlet".into(), json!(true));
        s.insert("scarletKit".into(), json!(true));
        for key in ["tvTab", "animeTab"] {
            s.entry(key).or_insert(json!("integrated"));
        }
        s.insert("blockLiveTv".into(), json!(store::config()["blockLiveTv"] != false));
        if k.mylook.is_object() {
            s.insert("mylookBase".into(), k.mylook["appearance"]["overallTheme"].clone());
        }
        Value::Object(s)
    })
}
/// Takes the known keys of `change` with the right type, and keeps everything on disk.
pub fn save(change: &Value) {
    with(|k| {
        for (key, v) in change.as_object().into_iter().flatten() {
            let name = key.as_str();
            let right = match v {
                Value::String(_) => TEXT.contains(&name),
                Value::Bool(_) => FLAG.contains(&name),
                Value::Number(_) => NUMBER.contains(&name),
                Value::Object(_) | Value::Array(_) => OBJECT.contains(&name),
                Value::Null => false,
            };
            if right {
                k.now.insert(key.clone(), v.clone());
            }
        }
        clean(&mut k.now, k.mylook.is_object());
        store::save(FILE, &Value::Object(k.now.clone()))
    });
    crate::core::settings_changed(change)
}
/// POST /settings. The error is what the launcher shows.
pub fn post(b: &Value) -> Result<(), (u16, &'static str)> {
    if !b.is_object() {
        return Err((400, "expected an object"));
    }
    if b["overallTheme"] == "mylook" || b.get("mylookSource").is_some() {
        let mylook = with(|k| k.mylook.clone());
        if !mylook.is_object() {
            return Err((404, "The Default theme is not saved on this TV"));
        }
        let source = b.get("mylookSource");
        if source.is_some_and(|s| !word_of(s, &["aurora", "glass", "midnight"])) {
            return Err((400, "Choose Aurora or Liquid Glass as the source"));
        }
        let saved = b["snapshot"] != false;
        let id = mylook["wallpaper"]["id"].as_str().unwrap_or("");
        if saved && crate::wallpapers::current()["id"] != id && crate::wallpapers::pick(&json!({"id":id}))["ok"] != true {
            return Err((404, "The Default theme's wallpaper is missing"));
        }
        let mut mylook = mylook.clone();
        if let Some(s) = source.filter(|s| **s != mylook["appearance"]["overallTheme"]) {
            mylook["appearance"]["overallTheme"] = s.clone();
            store::save("mylook-theme.json", &mylook);
            with(|k| k.mylook = mylook.clone())
        }
        // What was sent along with the theme counts too: Scarlet puts changes that follow each other quickly into one request.
        let mut all = if saved { mylook["appearance"].as_object().cloned().unwrap_or_default() } else { Table::new() };
        all.extend(b.as_object().unwrap().clone());
        all.insert("overallTheme".into(), json!("mylook"));
        save(&Value::Object(all))
    } else if b["overallTheme"] == "dynamic" {
        // Choosing it brings its layouts and themes back, also after they were changed.
        let mut all = with(|k| look(&k.now));
        // Its corners are round.
        all.insert("squares".into(), json!({}));
        all.extend(b.as_object().unwrap().clone());
        save(&Value::Object(all))
    } else {
        save(b)
    }
    Ok(())
}
/// Whether a new TV still waits for its own settings.
pub fn tv_waits() -> bool {
    store::base().join(DUE).exists()
}
/// Gives the TV the settings of the Dynamic Default, one after the other, once.
pub fn give_tv(write: impl Fn(&str, &Value) -> Result<Value, String>) {
    let start = now();
    let all = dynamic()["tv"].as_object().cloned().unwrap_or_default();
    let mut done = 0;
    for (id, v) in &all {
        match write(id, v) {
            Ok(_) => done += 1,
            Err(e) => log!("TV setting {id} not set: {e}"),
        }
    }
    // A TV that answered nothing gets them at the next start.
    if done > 0 {
        let _ = std::fs::remove_file(store::base().join(DUE));
    }
    log!("TV settings of the Dynamic Default: {done} of {} in {:.0} s", all.len(), (now() - start) / 1000.)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cleaned(v: Value) -> Value {
        let mut t = v.as_object().unwrap().clone();
        clean(&mut t, false);
        Value::Object(t)
    }
    #[test]
    fn the_last_list() {
        assert_eq!(["tiny", "small", "normal", "large", "7", "11"].map(|v| cleaned(json!({"youtubeThumbs":v}))["youtubeThumbs"].clone()), [json!("2"), json!("6"), json!("9"), json!("10"), json!("7"), Value::Null]);
        assert_eq!(cleaned(json!({"animeShelves":{"trending":{"by":"off","of":["x"]},"upcoming":{"by":"genre","of":["Action","Action","A","B","C","D","E"]},"other":{"by":"off"},"releases":{"by":"year"}},
            "animeHidden":[{"id":"a-1","title":"A"},{"id":"a-1","title":"B"},{"id":"A b","title":"C"},{"id":"x-2"}],
            "buttonHolds":{"399":{"long":"player-size","very":"eco"},"400":{"long":"tv"},"x":{"long":"eco"},"401":{"very":"player-audio"}}})),
            json!({"animeShelves":{"trending":{"by":"off"},"upcoming":{"by":"genre","of":["Action","A","B","C","D"]}},"animeHidden":[{"id":"a-1","title":"A"}],
                "buttonHolds":{"399":{"long":"player-size"},"401":{"very":"player-audio"}}}));
    }
    #[test]
    fn unknown_values_go() {
        assert_eq!(cleaned(json!({"overallTheme":"mylook","glassTint":"blue","barSide":"up","uiLight":50,"clockZone":"America/New_York","ccClockZone":"x y"})),
            json!({"uiLight":30,"glassTint":"blue","clockZone":"America/New_York"}));
        assert_eq!([15, 30, 100, 20].map(|v| cleaned(json!({"uiLight":v}))), [json!({"uiLight":15}), json!({"uiLight":30}), json!({"uiLight":100}), json!({})]);
        assert_eq!(cleaned(json!({"headerHidden":["walls","plex","x"],"settingsOrder":["system","home","system"]})),
            json!({"headerHidden":["plex","walls"],"settingsOrder":["system","home"]}));
        assert_eq!(cleaned(json!({"layouts":{"home":"tempest","tv":"tempest","quick":"square"},"themes":[],"wheel":{"tv":{"order":["a","a",1]}}})),
            json!({"layouts":{"home":"tempest"},"squares":{"quick":true},"wheel":{"tv":{"order":["a"],"hidden":[]}}}));
        assert_eq!(cleaned(json!({"picturePresets":[{"id":"a","name":" Film ","mode":"cinema","backlight":140.4},{"id":"a","name":"x","mode":"eco"},{"id":"b","name":"","mode":"eco"}]})),
            json!({"picturePresets":[{"id":"a","name":"Film","mode":"cinema","backlight":100}]}));
        assert_eq!(cleaned(json!({"weather":{"city":"X","lat":99,"lon":0}})), json!({}));
    }
    #[test]
    fn what_was_taken_out_of_the_menu() {
        assert_eq!(cleaned(json!({"hdmiMenuHidden":{"tiles":["act.sleep","act.sleep","../x",7],"pages":["info"],"other":["a"],"game":"x"}})), json!({"hdmiMenuHidden":{"tiles":["act.sleep"],"pages":["info"]}}));
        assert_eq!(cleaned(json!({"hdmiMenuHidden":[1]})), json!({}))
    }
    #[test]
    fn the_menu_of_an_input() {
        // The look of the HDMI tabs: one for every size, and names come and go by themselves where the tabs grow.
        assert_eq!(cleaned(json!({"hdmiTabLookSlim":"name","hdmiTabLookMedium":"glass","hdmiTabLookLarge":"neon","hdmiTabLookFull":"fill","hdmiTabLookDynamic":"name"})),
            json!({"hdmiTabLookSlim":"name","hdmiTabLookMedium":"glass","hdmiTabLookFull":"fill"}));
        assert_eq!(cleaned(json!({"inputPickerTheme":"regular","squares":{"home":true,"tv":false,"x":true},"hdmiLooks":{"1":"original","2":"scarlet","3":"x","5":"hybrid"},
            "quickPins":["picture.sharpness","picture.backlight","picture.sharpness","picture.wbRed","other.freesync","sound.avSync","sound.autoVolume"],"hdmiMenuLayout":"scarlet","hdmiTabSize":"full","brightStep":"3","overallTheme":"black"})),
            json!({"squares":{"home":true,"picker":true},"hdmiLooks":{"1":"original","2":"scarlet"},"quickPins":["picture.sharpness","other.freesync","sound.avSync","sound.autoVolume"],"hdmiTabSize":"full","overallTheme":"black"}));
    }
    #[test]
    fn older_settings_become_todays() {
        let mut t = json!({"crimson":{"tv":true,"theme":true},"tvTab":"watched","clockTemp":true,"scarletTvPrefs":{"theme":"Midnight"},"greenHold":true}).as_object().unwrap().clone();
        migrate(&mut t);
        assert_eq!(Value::Object(t), json!({"tvTab":"integrated","clockTemp":true,"scarletTvPrefs":{"theme":"Midnight"},"layouts":{"tv":"crimson"},
            "overallTheme":"crimson","themes":{"tv":"midnight"},"clockWeather":"both"}));
    }
    #[test]
    fn the_dynamic_default_has_only_known_values() {
        for part in ["look", "settings"] {
            for k in dynamic()[part].as_object().unwrap().keys() {
                // Aurora's page kept that one in its settings although nothing reads it any more.
                assert!(k == "hideInactiveInputs" || [TEXT, FLAG, NUMBER, OBJECT].iter().any(|t| t.contains(&k.as_str())), "{k}");
            }
        }
        // Nobody's place, name or profile: this file is public.
        for own in ["weather", "profiles", "animeApp", "tvApp"] {
            assert!(dynamic()["settings"][own].is_null() && dynamic()["look"][own].is_null(), "{own}")
        }
        assert!(dynamic()["dock"].as_array().is_some_and(|d| !d.is_empty()));
        let l = look(json!({"scarletTvPrefs":{"mine":1}}).as_object().unwrap());
        assert_eq!(l["scarletTvPrefs"]["mine"], 1);
    }
}
