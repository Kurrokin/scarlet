//! Tries to break Scarlet: thousands of random keys, clicks, held presses and answers of the service, odd ones too, while inputs, settings
//! and the picture keep changing. `SCARLET_CHAOS=<seconds> ./scarlet-check`, hidden like every check; the same seed gives the same run.
//! Every few steps BACK alone has to lead out of whatever is open. Diagnostics only.
use super::*;
use std::collections::BTreeSet;
use crate::shell::shots::hdmi::{inputs, known, page};

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n.max(1)
    }
    fn one<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}
static TRAIL: std::sync::Mutex<VecDeque<String>> = std::sync::Mutex::new(VecDeque::new());
fn note(what: String) {
    let mut t = TRAIL.lock().unwrap();
    if t.len() == 40 {
        t.pop_front();
    }
    t.push_back(what)
}
/// Values nobody expects.
fn odd(d: &mut Dice) -> Value {
    d.one(&[Value::Null, json!({}), json!([]), json!(""), json!(-1), json!("x".repeat(300)), json!({"items":null}), json!({"items":[{}]}), json!({"inputs":[{"id":"com.webos.app.hdmi9"}]}), json!({"networks":[{"ssid":7}]}), json!({"pages":[{"items":[{"id":"picture.contrast"}]}]}), json!(true)]).clone()
}
fn settings(d: &mut Dice) -> Value {
    let mut s = json!({"ccFeatureButtonsManaged":true,"ccPixelButtonsManaged":true,"ccCastTilesManaged":true});
    for (key, all) in [
        ("overallTheme", &["", "aurora", "glass", "midnight", "black", "crimson"][..]), ("hdmiTabSize", &["", "medium", "large", "full"]), ("hdmiTabPress", &["", "switch"]),
        ("hdmiTabLookSlim", &["", "name", "plain", "logo", "glass", "fill", "neon"]), ("hdmiTabLookFull", &["", "name", "glass", "fill"]), ("hdmiTabLookDynamic", &["", "logo", "glass", "fill"]),
        ("hdmiMenuLayout", &["", "hybrid", "original"]), ("hdmiMenuLook", &["", "match", "each"]), ("quickSize", &["", "1", "2", "3", "5", "9"]), ("quickSliderStyle", &["", "steps", "beads"]),
        ("quickSide", &["", "left"]), ("quickArrow", &["", "hdmi", "off"]), ("tvButton", &["", "page"]), ("inputPickerSize", &["small", "medium", "large"]), ("appleTile", &["", "white", "glass"]),
        ("pcLogo", &["", "windows4", "pc", "desk"]), ("settingsDesign", &["split", "tiles", "sidebar", "classic"]), ("brightStep", &["", "1", "10"]),
    ] {
        s[key] = json!(d.one(all))
    }
    for key in ["hdmiTabs", "hdmiTabDynamic", "hdmiTabColour", "hdmiTabDot", "quickInfo", "quickInfoBoxes", "quickInfoColour", "hdmiShrink", "hdmiMenuEdge", "hdmiTvInfo", "pickerLogos", "pickerOff", "quickSlider", "pointerLeaves", "profilesOff"] {
        if d.below(3) > 0 {
            s[key] = json!(d.below(2) == 0)
        }
    }
    for part in ["home", "quick", "picker", "recents", "tv", "anime", "pc", "settings"] {
        if d.below(4) == 0 {
            s["squares"][part] = json!(true)
        }
        s["layouts"][part] = json!(d.one(&["", "", "crimson", "tempest"]))
    }
    s["ccGridShown"] = json!((0..d.below(10)).map(|_| *d.one(&["pictureCycle", "wifi", "bluetooth", "sleep", "dashboard", "quickSize", "airplayBig", "wallpaperCycle", "pixelCleaningBig", "voiceBig"])).collect::<BTreeSet<_>>());
    s["ccShown"] = json!((0..d.below(14)).map(|_| *d.one(&["settings", "eco", "game", "volume", "input", "wallpaper", "bug", "hdmiLayout", "recent", "uiDim", "thumbs", "dnd"])).collect::<BTreeSet<_>>());
    s["hdmiMenuHidden"] = json!({"tiles":(0..d.below(5)).map(|_| *d.one(&["picture.pictureMode", "picture.backlight", "sound.soundMode", "act.sleep", "act.screenOff"])).collect::<Vec<_>>(),
        "game":(0..d.below(4)).map(|_| *d.one(&["other.gameGenre", "picture.backlight", "act.screenOff"])).collect::<Vec<_>>(),"pages":(0..d.below(11)).map(|_| d.one(&crate::shell::hdmi::PAGES).0).collect::<Vec<_>>()});
    s["quickPins"] = json!((0..d.below(7)).map(|_| *d.one(&["picture.sharpness", "other.freesync", "picture.gamma", "nobody.knows"])).collect::<Vec<_>>());
    s["settingsRows"]["picker-order"] = json!([d.one(&["hdmi3", "hdmi9"]), "hdmi1"]);
    s
}
fn ports(d: &mut Dice) -> Value {
    let mut v = inputs(d.below(5));
    for i in 0..4 {
        let p = &mut v["inputs"][i];
        if d.below(3) == 0 {
            p["deviceState"] = json!(d.one(&["on", "idle", "off", "unplugged", "no-signal", "?"]))
        }
        if d.below(3) == 0 {
            p["shown"] = json!(d.one(&["ps5", "switch2", "xbox", "appletv", "pc", "console", "fridge", ""]))
        }
        for k in ["hidden", "tab"] {
            if d.below(4) == 0 {
                p[k] = json!(d.below(2) == 0)
            }
        }
        if d.below(5) == 0 {
            p["logo"] = json!(d.one(&["auto", "earlier", "windows4", "nobody"]))
        }
    }
    v["current"] = json!(d.one(&["", "com.webos.app.hdmi1", "com.webos.app.hdmi3", "netflix"]));
    v
}
/// What the service might say to a question.
fn reply(d: &mut Dice, key: &str, url: &str) -> Result<Value, String> {
    if d.below(6) == 0 {
        return Err((*d.one(&["Service unavailable (409/0)", "Service unavailable (404/0)", "Service unavailable (0/28)", "The picture changed meanwhile", "Could not connect. Check the password"])).into());
    }
    if d.below(6) == 0 {
        return Ok(odd(d));
    }
    if let Some(rest) = key.strip_prefix("hdmi:") {
        let (name, port) = rest.split_once(':').unwrap_or(("quick", "0"));
        let port = port.parse().unwrap_or(0);
        return Ok(if matches!(name, "menu" | "info") { json!({"items":[]}) } else { page(name, port, d.below(2) == 0) });
    }
    Ok(match (key, url) {
        ("settings", _) => settings(d),
        ("inputs", _) => ports(d),
        ("picture", _) => json!({"front":d.one(&["com.webos.app.hdmi3", ""]),"raw":"cinema","backlight":d.below(101),"pictureMode":"cinema","modes":["cinema","eco","game"],"range":"sdr","allModes":{"sdr":["cinema"],"hdr":[],"dolby":[]}}),
        ("wifi", _) => json!({"enabled":d.below(4) > 0,"answered":true,"ssid":"One"}),
        ("networks", _) => json!({"networks":(0..d.below(7)).map(|i| json!({"ssid":format!("Net {i}"),"bars":i,"secure":i % 2 == 0,"security":"psk","band":"","profile":if i == 1 { json!(4) } else { Value::Null },"on":i == 1})).collect::<Vec<_>>()}),
        ("tvset-write", _) => d.one(&[json!({"ok":true,"did":"reset"}), json!({"ok":true,"done":2}), json!({"item":{"id":"picture.backlight","kind":"range","min":0,"max":100,"step":1,"value":7,"label":"7"},"taken":true})]).clone(),
        ("volume", _) => json!({"volume":d.below(101)}),
        ("sleep", _) => json!({"minutesLeft":d.below(200)}),
        _ => json!({}),
    })
}
fn odd_moment(s: &mut Shell, d: &mut Dice) {
    match d.below(9) {
        0 => {
            let v = settings(d);
            s.data.insert("settings".into(), v);
            crate::model::dress(&mut s.data);
            s.rebuild();
            s.refresh_drawer();
            s.redraw_menus();
            s.hdmi_again()
        }
        1 => {
            let v = ports(d);
            s.data.insert("inputs".into(), v);
            s.rebuild();
            s.refresh_drawer();
            s.redraw_menus();
            s.hdmi_again()
        }
        2 => known(s, *d.one(&[0, 1, 3, 4]), d.below(2) == 0),
        3 => {
            let _ = s.signal_reply(Ok(json!({"n":d.below(99),"calm":d.below(3) > 0,"app":d.one(&["com.webos.app.hdmi1", "com.webos.app.hdmi3", "netflix"]),"w":3840,"h":2160,"hz":120,"source":"HDMI","hdr":d.one(&["SDR", "HDR10", "Dolby Vision"]),"fps":d.below(144),"vrr":d.one(&["", "VRR", "G-Sync"]),"game":d.below(2) == 0,"mode":"hdrGame","audio":"PCM"})));
        }
        4 => {
            s.show_hdmi(*d.one(&[None, Some(1), Some(2), Some(3), Some(4)]));
        }
        5 => s.show(*d.one(&[Quick, Inputs, Recent, Launcher, Television, ManageInputs, Options(Section::Wifi), Options(Section::Sleep), Options(Section::Picture), Options(Section::Ask("mode")), Options(Section::Page("picker-order")), Options(Section::Page("hdmi-tab-looks"))])),
        6 => s.type_name(json!({"for":d.one(&["wifi", "wifi-name", "address", "preset"]),"id":"x","ssid":"Net"})),
        7 => s.suspend(),
        _ => s.hold_action(),
    }
}
fn sound(s: &Shell, step: u64) {
    let wrong = |what: &str| {
        println!("NOT SOUND after {step} steps: {what}");
        trail();
        std::process::exit(1)
    };
    if s.rows.is_empty() || s.at >= s.rows.len() {
        wrong("no row has the focus")
    }
    if s.menus.iter().any(|m| m.kind == Quick) && s.drawer.at >= s.drawer.buttons.len() {
        wrong("no button of Quick Settings has the focus")
    }
    if s.hdmi_open() && !s.hdmi.cells.is_empty() && s.hdmi.cell().is_none() {
        wrong("nothing in the menu of an input has the focus")
    }
    if let Some(r) = s.menus.last().filter(|m| m.kind != Quick && m.kind != Hdmi).map(|m| m.current()) {
        if !r.items.is_empty() && r.at >= r.items.len() {
            wrong("a menu has its focus outside")
        }
    }
}
fn trail() {
    for t in TRAIL.lock().unwrap().iter() {
        println!("  {t}")
    }
}
pub fn run(g: &mut Gpu, seconds: u64, seed: u64) {
    std::panic::set_hook(Box::new(|p| {
        println!("BROKEN: {p}");
        trail()
    }));
    let mut d = Dice(seed | 1);
    let begun = Instant::now();
    let (mut steps, mut shells) = (0u64, 0u64);
    while begun.elapsed() < Duration::from_secs(seconds) {
        shells += 1;
        let first = settings(&mut d);
        let panel = shells % 2 == 0;
        note(format!("--- a new Scarlet, panel {panel}"));
        let mut b = bench(first);
        b.0.data.insert("inputs".into(), ports(&mut d));
        known(&mut b.0, 3, false);
        if panel {
            b.0.open_panel();
            let front = *d.one(&["com.webos.app.hdmi3", "com.webos.app.hdmi1", "netflix"]);
            b.0.panel_event(&json!({"key":d.one(&["quick", "inputs", "recents", "tvsettings"]),"session":"12-1","version":1,"glass":false,"front":front}))
        } else {
            b.0.go(*d.one(&[Home, Apps, Tv, Anime, Walls]))
        }
        for round in 0..260 {
            steps += 1;
            let s = &mut b.0;
            match d.below(20) {
                0..=10 => {
                    let k = *d.one(&[Key::Left, Key::Right, Key::Up, Key::Down, Key::Left, Key::Right, Key::Up, Key::Down, Key::Ok, Key::Ok, Key::Ok, Key::Back, Key::Quick, Key::Inputs, Key::Settings, Key::Green, Key::PageUp, Key::PageDown, Key::Digit(3)]);
                    note(format!("{k:?} with {:?}", s.menus.last().map(|m| m.kind)));
                    s.press(k)
                }
                11..=14 => {
                    let hit = (!s.hits.is_empty() && d.below(5) > 0).then(|| d.one(&s.hits).0);
                    let (a, b) = (d.below(1000) as f32 / 1000., d.below(1000) as f32 / 1000.);
                    let [l, t, w, h] = hit.unwrap_or([0., 0., 1920., 1080.]);
                    let (x, y) = (l + w * a, t + h * b);
                    let click = d.below(2) == 0;
                    note(format!("pointer {x:.0} {y:.0}, click {click}, with {:?}", s.menus.last().map(|m| m.kind)));
                    if click { s.click(x, y); } else { s.pointer(x, y, false); }
                    if d.below(3) > 0 {
                        s.end_drag();
                        s.finish_ok(Some(true));
                    }
                }
                15 => {
                    s.wheel(0, *d.one(&[-1, 1, 3]));
                }
                _ => {
                    note("something changes".into());
                    odd_moment(s, &mut d)
                }
            }
            let asked: Vec<_> = b.1.try_iter().collect();
            for j in asked {
                if d.below(4) > 0 {
                    let v = reply(&mut d, &j.key, &j.url);
                    note(format!("answer to {}: {}", j.key, format!("{v:?}").chars().take(90).collect::<String>()));
                    let _ = b.2.send(Reply::Data(j.key, v));
                }
            }
            if b.0.update(g).is_err() || b.0.panel.as_ref().is_some_and(|p| p.exit) {
                break;
            }
            b.0.frame(g, *d.one(&[0.004, 1. / 60., 0.25]));
            g.flush();
            sound(&b.0, steps);
            if round % 65 == 64 && !panel {
                // BACK alone leads out of everything.
                b.0.context_menu = None;
                for _ in 0..40 {
                    note(format!("BACK with {:?}, closing {}", b.0.menus.last().map(|m| m.kind), b.0.closing));
                    b.0.press(Key::Back);
                    b.0.frame(g, 0.25);
                    b.0.frame(g, 0.25);
                    g.flush();
                    if b.0.menus.is_empty() {
                        break;
                    }
                    if b.0.menus.last().is_some_and(|m| m.kind == Recent) && b.0.closing {
                        continue;
                    }
                }
                if !b.0.menus.is_empty() {
                    println!("NOT SOUND after {steps} steps: BACK does not lead out of {:?}", b.0.menus.iter().map(|m| m.kind).collect::<Vec<_>>());
                    trail();
                    std::process::exit(1)
                }
                while b.1.try_recv().is_ok() {}
                b.0.wait.clear()
            }
        }
    }
    println!("Chaos: {steps} random steps in {shells} Scarlets, seed {seed}: nothing broke OK")
}
