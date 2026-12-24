//! What each button of the remote does (tv/remote.js): the hook reads keybinds.json again when it changes.
use crate::{base::lock, log, settings, settings::re, store};
use serde_json::{json, Map, Value};
use std::{path::Path, sync::Mutex};

pub const HOOK_FILE: &str = "/home/root/.config/lginputhook/keybinds.json";
const TVCTL: &str = "/media/developer/aurora/tvctl.sh";
const ACTIONS: &[(&str, &str)] = &[
    ("tv", "The TV's own (LG)"),
    ("none", "Nothing"),
    ("launcher", "Home"),
    ("control-center", "Quick Settings"),
    ("inputs", "HDMI picker"),
    ("recents", "Recently opened"),
    ("tv-settings", "TV settings"),
    ("bright-up", "Brightness +5"),
    ("bright-down", "Brightness −5"),
    ("bright-zero", "Brightness 0 (again: back)"),
    ("screen-off", "Screen off (sound stays)"),
    ("eco", "Eco, again Cinema"),
    ("game", "Game Optimizer on / off"),
    ("dashboard", "Game Dashboard"),
    ("screensaver", "Screensaver on / off"),
    ("soundbar", "Soundbar power"),
    ("ui-light", "Menu brightness 30 % / 100 %"),
    ("wallpaper-next", "Next wallpaper"),
    ("back", "BACK (held: Recently opened)"),
];
const BUTTONS: &[(&str, &str, &str)] = &[
    ("773", "Home", "Opens Home (instead of LG's Home)."),
    ("139", "Settings (gear)", "Opens Quick Settings over whatever is on screen; pressed again it closes."),
    ("241", "Input", "Opens the HDMI picker over whatever is on screen; pressed again it closes."),
    ("412", "BACK", "A short press is passed on as BACK; held for half a second it opens Recently opened."),
    ("402", "Channel ▲", "Brightness +5."),
    ("403", "Channel ▼", "Brightness −5."),
    ("1086", "Alexa", "Brightness 0; pressed again, the brightness it had."),
    ("1042", "Disney+", "Screen off (the sound stays); any button turns the picture back on."),
    ("1043", "LG Channels", "Picture mode Eco; pressed again, Cinema."),
    ("1083", "VIVO go", "Starts or stops the screensaver."),
    ("1038", "Apps", "The TV's own."),
    ("994", "AD/SAP (•••)", "Opens TV settings over whatever is on screen; pressed again it closes."),
    ("398", "Red", "Sends Power to the soundbar set up in LG Universal Control."),
    ("399", "Green", "The TV's own (players use it to hide their controls)."),
    ("400", "Yellow", "The TV's own."),
    ("362", "Guide (LIST)", "The menus, YouTube's too, at 30 % brightness; pressed again, 100 %."),
    ("787", "Channel List", "Does nothing (switched off)."),
    ("428", "Microphone", "Does nothing (switched off)."),
];
const BLUE: (&str, &str, &str) = ("blue-hold", "Blue (held 0.6 s)", "Game Optimizer on or off. A short press stays the Blue button.");
type Table = Map<String, Value>;

/// The command of a button that asks this service, or "".
pub fn command(b: &Value) -> &str {
    let c = b["command"].as_str().unwrap_or("");
    if b["action"] != "exec" { return "" }
    re!(r"^/media/developer/aurora/tvctl\.sh\s+([a-z-]+)\s*$").captures(c).map_or("", |m| m.get(1).unwrap().as_str())
}
fn ours(b: &Value) -> bool {
    b["command"].as_str().is_some_and(|c| c.contains(TVCTL))
}
fn action(b: Option<&Value>) -> &str {
    let Some(b) = b.filter(|b| b.is_object()) else { return "tv" };
    if b["action"] == "ignore" {
        return "none";
    }
    let c = command(b);
    if !matches!(c, "" | "tv" | "none") && ACTIONS.iter().any(|a| a.0 == c) { c } else { "other" }
}
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if a["action"] == b["action"] && a["command"].as_str().unwrap_or("") == b["command"].as_str().unwrap_or(""))
}
pub fn bindings() -> Table {
    read(Path::new(HOOK_FILE))
}
fn read(file: &Path) -> Table {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
struct Files {
    preset: Table,
    now: Table,
    before: Table,
}
fn files() -> Files {
    Files { preset: store::object("keybinds-aurora.json"), now: bindings(), before: store::object("keybinds-before-aurora.json") }
}
impl Files {
    /// What the TV does without us: its own binding from before, else nothing written.
    fn give_back(&mut self, code: &str) {
        let own = self.before.get(code).filter(|b| !ours(b) && !same(Some(b), self.preset.get(code))).cloned();
        match own {
            Some(b) => self.now.insert(code.into(), b),
            None => self.now.remove(code),
        };
    }
    fn blue(&self) -> bool {
        settings::unless_off("blueHold") && self.now.values().any(ours)
    }
    fn write(&self) -> Result<(), String> {
        let file = Path::new(HOOK_FILE);
        let before = store::base().join("keybinds-before-aurora.json");
        let _ = std::fs::create_dir_all(file.parent().unwrap());
        if file.exists() && !before.exists() {
            std::fs::copy(file, before).map_err(|e| e.to_string())?;
        }
        if store::save_at(file, &format!("{:#}\n", Value::Object(self.now.clone()))) { Ok(()) } else { Err("The buttons could not be saved".into()) }
    }
    fn status(&self) -> Value {
        let common: Vec<&str> = ACTIONS.iter().map(|a| a.0).filter(|a| *a != "back").collect();
        let mut on = 0;
        let mut total = 1;
        let mut buttons: Vec<Value> = BUTTONS.iter().map(|(code, button, does)| {
            let (now, preset) = (self.now.get(*code), self.preset.get(*code));
            let a = action(now);
            let as_preset = preset.is_some().then(|| same(now, preset));
            on += i32::from(as_preset == Some(true));
            total += i32::from(as_preset.is_some());
            let text = if a == "other" {
                let b = now.unwrap();
                format!("Another binding: {}", b["command"].as_str().filter(|c| !c.is_empty()).or(b["action"].as_str()).unwrap_or("?"))
            } else {
                ACTIONS.iter().find(|x| x.0 == a).unwrap().1.into()
            };
            json!({"code":code,"button":button,"preset":does,"presetAction":action(preset),"action":a,"does":text,"on":as_preset,
                "choices":if *code == "412" { json!(["back", "tv"]) } else { json!(common) }})
        }).collect();
        let blue = self.blue();
        on += i32::from(blue);
        buttons.push(json!({"code":BLUE.0,"button":BLUE.1,"does":if blue { "Held: Game Optimizer on / off" } else { "The TV's own" },"on":blue,
            "action":if blue { "game" } else { "tv" },"presetAction":"game","preset":BLUE.2,"choices":["game", "tv"]}));
        let actions: Table = ACTIONS.iter().map(|(id, name)| ((*id).to_owned(), json!(name))).collect();
        json!({"available":!self.preset.is_empty(),"buttons":buttons,"actions":actions,"on":on,"total":total})
    }
}
pub fn status() -> Value {
    files().status()
}
static ONE: Mutex<()> = Mutex::new(());
const MISSING: &str = "The button preset is not installed";
/// The preset on these buttons, or each given back to the TV.
fn set(codes: &[&str], on: bool) -> Result<Value, String> {
    let _one = lock(&ONE);
    let mut f = files();
    if f.preset.is_empty() {
        return Err(MISSING.into());
    }
    for code in codes {
        if *code == BLUE.0 {
            settings::save(&json!({"blueHold":on}));
            continue;
        }
        if !BUTTONS.iter().any(|b| b.0 == *code) {
            continue;
        }
        let now = f.now.get(*code);
        if let Some(p) = f.preset.get(*code).filter(|_| on).cloned() {
            f.now.insert((*code).into(), p);
        } else if now.is_some_and(|b| ours(b) || b["action"] == "ignore") || same(now, f.preset.get(*code)) {
            f.give_back(code)
        }
    }
    f.write()?;
    log!("remote buttons: {} {}", codes.join(", "), if on { "on" } else { "off" });
    Ok(f.status())
}
fn map(code: &str, to: &str) -> Result<Value, String> {
    if code == BLUE.0 {
        if !matches!(to, "game" | "tv") {
            return Err("The Blue hold is Game Optimizer or nothing".into());
        }
        settings::save(&json!({"blueHold":to == "game"}));
        return Ok(status());
    }
    let button = BUTTONS.iter().find(|b| b.0 == code).ok_or("Not a button that can be changed")?;
    let fits = if code == "412" { matches!(to, "back" | "tv") } else { to != "back" && ACTIONS.iter().any(|a| a.0 == to) };
    if !fits {
        return Err("That button cannot do this".into());
    }
    let _one = lock(&ONE);
    let mut f = files();
    if f.preset.is_empty() {
        return Err(MISSING.into());
    }
    match to {
        "tv" => f.give_back(code),
        "none" => drop(f.now.insert(code.into(), json!({"action":"ignore"}))),
        to => drop(f.now.insert(code.into(), json!({"action":"exec","command":format!("{TVCTL} {to}")}))),
    }
    f.write()?;
    log!("remote button {} -> {to}", button.1);
    Ok(f.status())
}
/// POST /remote: {all}, {code, on} or {code, action}.
pub fn post(b: &Value) -> Option<Result<Value, String>> {
    if let Some(on) = b["all"].as_bool() {
        let mut all: Vec<&str> = BUTTONS.iter().map(|b| b.0).collect();
        all.push(BLUE.0);
        return Some(set(&all, on));
    }
    let code = b["code"].as_str()?;
    if let Some(on) = b["on"].as_bool() {
        return Some(set(&[code], on));
    }
    Some(map(code, b["action"].as_str()?))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_button_goes_back_to_what_it_was() {
        let exec = |c: &str| json!({"action":"exec","command":format!("{TVCTL} {c}")});
        let t = |v: Value| v.as_object().unwrap().clone();
        let mut f = Files {
            preset: t(json!({"773":exec("launcher"),"787":{"action":"ignore"}})),
            now: t(json!({"773":exec("launcher"),"787":{"action":"ignore"},"399":{"action":"exec","command":"/bin/x"}})),
            before: t(json!({"773":{"action":"launch","command":"y"},"787":{"action":"ignore"}})),
        };
        let s = f.status();
        assert_eq!((&s["on"], &s["buttons"][0]["action"], &s["buttons"][13]["action"]), (&json!(3), &json!("launcher"), &json!("other")));
        f.give_back("773");
        f.give_back("787");
        assert_eq!(Value::Object(f.now), json!({"399":{"action":"exec","command":"/bin/x"},"773":{"action":"launch","command":"y"}}));
        assert_eq!(command(&json!({"action":"exec","command":format!("{TVCTL} back; rm x")})), "");
    }
}
