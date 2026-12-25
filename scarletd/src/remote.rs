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
    ("player-bar", "Pointer and playback bar on / off"),
    ("player-subs", "Subtitles on / off"),
    ("player-list", "Subtitle list on / off"),
    ("player-size", "Subtitle size: the two smallest"),
    ("player-settings", "Playback settings on / off"),
    ("player-audio", "Soundtrack: English / original"),
    ("player-best", "Highest quality"),
    ("restart-launcher", "Restart Scarlet"),
    ("bug", "Record a bug"),
    ("back", "BACK (held: Recently opened)"),
];
const BUTTONS: &[(&str, &str, &str)] = &[
    ("773", "Home", "Opens Home (instead of LG's Home)."),
    ("139", "Settings (gear)", "Opens Quick Settings over whatever is on screen; pressed again it closes."),
    ("241", "Input", "Opens the HDMI picker over whatever is on screen; pressed again it closes."),
    ("412", "BACK", "A press is passed on as BACK; held for 1 second it opens Recently opened."),
    ("402", "Channel ▲", "Brightness +5."),
    ("403", "Channel ▼", "Brightness −5."),
    ("1086", "Alexa", "Brightness 0; pressed again, the brightness it had."),
    ("1042", "Disney+", "Screen off (the sound stays); any button turns the picture back on."),
    ("1043", "LG Channels", "Picture mode Eco; pressed again, Cinema."),
    ("1083", "Movies", "Starts or stops the screensaver."),
    ("1038", "Prime Video", "The TV's own."),
    ("994", "AD/SAP (•••)", "Opens TV settings over whatever is on screen. Held for 2 seconds: Scarlet starts again."),
    ("398", "Red", "Pointer and playback bar."),
    ("399", "Green", "Subtitles. Held for 1 second: the two smallest sizes."),
    ("400", "Yellow", "The list of subtitles. Held for 1.5 seconds: soundtrack."),
    ("401", "Blue", "Playback settings. Held for 1 second: the highest quality."),
    ("362", "Guide (LIST)", "The menus, YouTube's too, at 30 % brightness; pressed again, 100 %."),
    ("787", "Channel List", "Does nothing (switched off)."),
    ("428", "Microphone", "Does nothing (switched off)."),
];
type Table = Map<String, Value>;
/// A long press is one second, a very long one a second and a half, the longest two. A button has one of them, so that they cannot be mixed up.
pub const HOLDS: [(&str, u64); 3] = [("long", 1000), ("very", 1500), ("longest", 2000)];
/// The TV's own function of a button whose press waits for its release (it may become a long one): the service sends the button then.
pub const OWN: [(&str, &str, &str); 6] = [("398", "own-red", "RED"), ("399", "own-green", "GREEN"), ("400", "own-yellow", "YELLOW"), ("401", "own-blue", "BLUE"),
    ("402", "own-channel-up", "CHANNELUP"), ("403", "own-channel-down", "CHANNELDOWN")];
fn preset_holds() -> Value {
    json!({"399":{"long":"player-size"},"400":{"very":"player-audio"},"401":{"long":"player-best"},"994":{"longest":"restart-launcher"}})
}
/// What is done when a button is held: {code: {long: action}} or {code: {very: action}}.
fn holds() -> Table {
    let own = settings::get("buttonHolds");
    if own.is_object() { own } else { preset_holds() }.as_object().cloned().unwrap_or_default()
}
/// How long this button has to be held, and for what.
pub fn hold(code: &str) -> Option<(u64, String)> {
    let all = holds();
    HOLDS.iter().find_map(|(k, ms)| Some((*ms, all.get(code)?[*k].as_str()?.to_owned())))
}
/// What the coloured buttons do while a title is open: a press, and a held one. Their own shortcuts wait until it is closed.
const COLOURS: [(&str, &str); 4] = [("398", "player-bar"), ("399", "player-subs"), ("400", "player-list"), ("401", "player-settings")];
pub struct Player {
    pub press: &'static str,
    pub hold: Option<(u64, String)>,
}
/// The player's use of this button, when the viewer lets the players have it. A binding of somebody else acts by itself and is left alone.
pub fn player(code: u32) -> Option<Player> {
    let code = code.to_string();
    let (_, press) = COLOURS.iter().find(|c| c.0 == code)?;
    if !settings::unless_off("mediaColours") {
        return None;
    }
    let all = preset_holds();
    Some(Player { press, hold: HOLDS.iter().find_map(|(k, ms)| Some((*ms, all[&code][*k].as_str()?.to_owned()))) })
}
/// The players take the coloured buttons: each waits for its release then, so the service can decide.
fn taken(code: &str) -> bool {
    COLOURS.iter().any(|c| c.0 == code) && settings::unless_off("mediaColours")
}
/// The viewer gave the coloured buttons to the players, or took them back.
pub fn refit() {
    let (all, _one) = (holds(), lock(&ONE));
    let mut f = files();
    if f.preset.is_empty() {
        return;
    }
    let before = f.now.clone();
    for (code, _) in COLOURS {
        f.fit(code, &all, taken(code))
    }
    if f.now != before {
        let _ = f.write();
    }
}
pub fn can_hold(action: &str) -> bool {
    !matches!(action, "tv" | "none" | "back" | "other") && ACTIONS.iter().any(|a| a.0 == action)
}

/// The command of a button that asks this service, or "".
pub fn command(b: &Value) -> &str {
    let c = b["command"].as_str().unwrap_or("");
    if b["action"] != "exec" { return "" }
    re!(r"^/media/developer/aurora/tvctl\.sh\s+([a-z-]+)(?:\s+hold)?\s*$").captures(c).map_or("", |m| m.get(1).unwrap().as_str())
}
/// Whether the service waits for the release of this button before it does what a press does.
pub fn waits(b: &Value) -> bool {
    !command(b).is_empty() && b["command"].as_str().is_some_and(|c| c.trim_end().ends_with(" hold"))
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
    if c.starts_with("own-") {
        return "tv";
    }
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
    /// Writes a button's binding for what it does now when it is held: with that, a press waits for the release.
    /// `taken`: it waits also without that, because the players have it.
    fn fit(&mut self, code: &str, all: &Table, taken: bool) {
        if code == "412" {
            return;
        }
        let held = taken || all.get(code).is_some_and(|h| h.as_object().is_some_and(|h| !h.is_empty()));
        let now = self.now.get(code).cloned();
        let a = action(now.as_ref());
        let own = OWN.iter().find(|o| o.0 == code);
        let word = match a {
            "tv" => match own {
                Some(o) if held => o.1,
                _ => return if now.as_ref().is_some_and(ours) { self.give_back(code) },
            },
            "none" | "other" => return,
            a => a,
        };
        self.now.insert(code.into(), json!({"action":"exec","command":format!("{TVCTL} {word}{}", if held { " hold" } else { "" })}));
    }
    /// The preset's press of a button, with nothing about how it is held.
    fn as_preset(&self, code: &str) -> Option<bool> {
        let (now, preset) = (self.now.get(code), self.preset.get(code)?);
        Some(action(now) == action(Some(preset)) && (action(now) != "other" || same(now, Some(preset))))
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
        let mut total = 0;
        let all = holds();
        let first = preset_holds();
        let holding: Vec<&str> = ACTIONS.iter().map(|a| a.0).filter(|a| can_hold(a)).collect();
        let buttons: Vec<Value> = BUTTONS.iter().map(|(code, button, does)| {
            let (now, preset) = (self.now.get(*code), self.preset.get(*code));
            let a = action(now);
            // Told only where it works: a binding of somebody else acts at the press.
            let hold = all.get(*code).filter(|_| a == "none" || now.is_some_and(waits)).cloned().unwrap_or(json!({}));
            let usual = first[*code].is_object().then(|| first[*code].clone()).unwrap_or(json!({}));
            let as_preset = self.as_preset(code).map(|same| same && hold == usual);
            on += i32::from(as_preset == Some(true));
            total += i32::from(as_preset.is_some());
            let text = if a == "other" {
                let b = now.unwrap();
                format!("Another binding: {}", b["command"].as_str().filter(|c| !c.is_empty()).or(b["action"].as_str()).unwrap_or("?"))
            } else {
                ACTIONS.iter().find(|x| x.0 == a).unwrap().1.into()
            };
            json!({"code":code,"button":button,"preset":does,"presetAction":action(preset),"action":a,"does":text,"on":as_preset,
                "choices":if *code == "412" { json!(["back", "tv"]) } else { json!(common) },
                "hold":if *code == "412" { json!({"long":"recents"}) } else { hold },"presetHold":if *code == "412" { json!({"long":"recents"}) } else { usual },
                "holds":if *code == "412" { json!([]) } else { json!(holding) }})
        }).collect();
        let actions: Table = ACTIONS.iter().map(|(id, name)| ((*id).to_owned(), json!(name))).collect();
        json!({"available":!self.preset.is_empty(),"buttons":buttons,"actions":actions,"on":on,"total":total})
    }
}
pub fn status() -> Value {
    files().status()
}
/// At the start: bindings that were written anew (deploy.ps1 -RemoteButtons) wait again where the viewer chose a hold.
pub fn start() {
    // Any change of a button kept the whole preset of then: where Blue and Yellow are still that preset, they get today's.
    let mut own = settings::get("buttonHolds");
    if store::remembered("holds33").is_null() {
        if own["401"] == json!({"very":"player-audio"}) && own["400"].is_null() {
            let new = preset_holds();
            (own["400"], own["401"]) = (new["400"].clone(), new["401"].clone());
            settings::save(&json!({"buttonHolds":own}));
        }
        store::remember("holds33", json!(true))
    }
    // Quick Settings got three buttons (2026-12-25): a TV whose viewer chose them already would never show them.
    if store::remembered("quick36").is_null() {
        let mut shown = settings::get("ccShown");
        if let Some(all) = shown.as_array_mut() {
            for id in ["bug", "relaunch", "pointerLeaves"] {
                if !all.iter().any(|v| v == id) {
                    all.push(json!(id))
                }
            }
            settings::save(&json!({"ccShown":shown}))
        }
        store::remember("quick36", json!(true))
    }
    // The ••• button got the longest press later: also where other buttons are held already.
    if store::remembered("holds36").is_null() {
        if own.is_object() && own["994"].is_null() && action(bindings().get("994")) == "tv-settings" {
            own["994"] = preset_holds()["994"].clone();
            settings::save(&json!({"buttonHolds":own}));
        }
        store::remember("holds36", json!(true))
    }
    // The viewer's own holds, or the preset's: a button that got one with this version waits for it from now on.
    let (all, _one) = (holds(), lock(&ONE));
    let mut f = files();
    let before = f.now.clone();
    for code in all.keys().map(String::as_str).chain(COLOURS.iter().map(|c| c.0)) {
        if action(f.now.get(code)) != "tv" || taken(code) {
            f.fit(code, &all, taken(code))
        }
    }
    if f.now != before {
        let _ = f.write();
    }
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
    let (mut all, first) = (holds(), preset_holds());
    for code in codes {
        if !BUTTONS.iter().any(|b| b.0 == *code) {
            continue;
        }
        let now = f.now.get(*code);
        if let Some(p) = f.preset.get(*code).filter(|_| on).cloned() {
            f.now.insert((*code).into(), p);
        } else if now.is_some_and(|b| ours(b) || b["action"] == "ignore") || same(now, f.preset.get(*code)) {
            f.give_back(code)
        }
        if on && first[*code].is_object() {
            all.insert((*code).into(), first[*code].clone());
        } else {
            all.remove(*code);
        }
        f.fit(code, &all, taken(code))
    }
    settings::save(&json!({"buttonHolds":all}));
    f.write()?;
    log!("remote buttons: {} {}", codes.join(", "), if on { "on" } else { "off" });
    Ok(f.status())
}
fn map(code: &str, to: &str) -> Result<Value, String> {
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
    let mut all = holds();
    // Its press would reach the TV at once, and the long one come on top of it.
    if to == "tv" && !OWN.iter().any(|o| o.0 == code) && all.remove(code).is_some() {
        settings::save(&json!({"buttonHolds":all}))
    }
    f.fit(code, &all, taken(code));
    f.write()?;
    log!("remote button {} -> {to}", button.1);
    Ok(f.status())
}
/// What a button does when it is held; "none" for nothing. The other of the two lengths goes: a button has one.
fn map_hold(code: &str, how: &str, to: &str) -> Result<Value, String> {
    let button = BUTTONS.iter().find(|b| b.0 == code && code != "412").ok_or("Not a button that can be changed")?;
    if !HOLDS.iter().any(|h| h.0 == how) || to != "none" && !can_hold(to) {
        return Err("That button cannot do this".into());
    }
    let _one = lock(&ONE);
    let mut f = files();
    if f.preset.is_empty() {
        return Err(MISSING.into());
    }
    let mut all = holds();
    if to == "none" {
        if all.get(code).is_some_and(|h| h[how].is_string()) {
            all.remove(code);
        }
    } else {
        if matches!(action(f.now.get(code)), "other") || action(f.now.get(code)) == "tv" && !OWN.iter().any(|o| o.0 == code) {
            return Err("Choose first what a press does".into());
        }
        all.insert(code.into(), json!({how:to}));
    }
    settings::save(&json!({"buttonHolds":all}));
    f.fit(code, &all, taken(code));
    f.write()?;
    log!("remote button {} held ({how}) -> {to}", button.1);
    Ok(f.status())
}
/// POST /remote: {all}, {code, on}, {code, action} or {code, hold: "long" | "very" | "longest", action}.
pub fn post(b: &Value) -> Option<Result<Value, String>> {
    if let Some(on) = b["all"].as_bool() {
        let all: Vec<&str> = BUTTONS.iter().map(|b| b.0).collect();
        return Some(set(&all, on));
    }
    let code = b["code"].as_str()?;
    if let Some(on) = b["on"].as_bool() {
        return Some(set(&[code], on));
    }
    if let Some(how) = b["hold"].as_str() {
        return Some(map_hold(code, how, b["action"].as_str()?));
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
        assert_eq!((&s["buttons"][0]["action"], &s["buttons"][13]["action"]), (&json!("launcher"), &json!("other")));
        assert_eq!((&s["buttons"][3]["holds"], &s["buttons"][3]["hold"]), (&json!([]), &json!({"long":"recents"})));
        f.give_back("773");
        f.give_back("787");
        assert_eq!(Value::Object(f.now), json!({"399":{"action":"exec","command":"/bin/x"},"773":{"action":"launch","command":"y"}}));
        assert_eq!(command(&json!({"action":"exec","command":format!("{TVCTL} back; rm x")})), "");
    }
    #[test]
    fn a_button_that_is_held_waits_with_its_press() {
        let exec = |c: &str| json!({"action":"exec","command":format!("{TVCTL} {c}")});
        let t = |v: Value| v.as_object().unwrap().clone();
        let mut f = Files { preset: t(json!({"399":exec("player-subs hold"),"402":exec("bright-up")})), now: t(json!({"399":exec("player-subs"),"402":exec("bright-up"),"787":{"action":"ignore"}})), before: Table::new() };
        let held = t(json!({"399":{"long":"player-size"},"400":{"very":"game"},"402":{"long":"eco"},"787":{"long":"eco"}}));
        for code in ["399", "400", "402", "787", "1038"] {
            f.fit(code, &held, false)
        }
        assert_eq!(["399", "400", "402", "787"].map(|c| f.now[c]["command"].as_str().unwrap_or("").rsplit('/').next().unwrap().to_owned()),
            ["tvctl.sh player-subs hold", "tvctl.sh own-yellow hold", "tvctl.sh bright-up hold", ""]);
        assert!(waits(&f.now["400"]) && command(&f.now["400"]) == "own-yellow" && action(f.now.get("400")) == "tv" && !f.now.contains_key("1038"));
        assert_eq!((f.as_preset("399"), f.as_preset("402"), f.as_preset("787")), (Some(true), Some(true), None));
        // Without the long press the button is the TV's again, or acts at once.
        for code in ["399", "400", "402"] {
            f.fit(code, &Table::new(), false)
        }
        assert!(f.now["399"] == exec("player-subs") && !f.now.contains_key("400") && !waits(&f.now["402"]));
        // The players take the colours: they wait then, whatever they are mapped to, and nothing else changes.
        for code in ["399", "400", "787"] {
            f.fit(code, &Table::new(), true)
        }
        assert!(waits(&f.now["399"]) && command(&f.now["400"]) == "own-yellow" && waits(&f.now["400"]) && f.now["787"]["action"] == "ignore");
        assert!(can_hold("restart-launcher") && can_hold("bug") && hold("994") == Some((2000, "restart-launcher".into())));
        assert_eq!(player(399).map(|p| (p.press, p.hold)), Some(("player-subs", Some((1000, "player-size".into())))));
        assert!(player(398).is_some_and(|p| p.hold.is_none()) && player(402).is_none());
        assert!(can_hold("player-audio") && !["tv", "none", "back", "own-red", "x"].iter().any(|a| can_hold(a)));
    }
}
