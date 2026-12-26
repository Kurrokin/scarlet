//! Pictures of the tabs, the menu of an input, the picker, the logos, Black and the square corners (SCARLET_HDMI=tabs, menu, looks, picker, black
//! or square). Diagnostics only.
use super::*;

/// The settings of a page as the service sends them, made from its own table with values of a kind.
pub(in crate::shell) fn page(name: &str, port: u64, game: bool) -> Value {
    static ALL: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let t = ALL.get_or_init(|| serde_json::from_str(include_str!("../../scarletd/tables.json")).unwrap());
    let find = |id: &str| list(&t["tvPages"]).iter().flat_map(|p| list(&p["items"])).chain(list(&t["tvMore"])).find(|i| i["id"] == id);
    let make = |id: &str| {
        let i = find(id)?;
        if i["port"].as_u64().is_some_and(|p| p != port) || id == "picture.motionProOLED" || id == "other.enableQFT" {
            return None;
        }
        let mut v = json!({"id":id,"title":i["title"],"about":i["about"],"kind":i["kind"],"off":matches!(id, "picture.skinColor" | "picture.grassColor") || !game && id == "picture.hdrDynamicToneMapping"});
        match strv(&i["kind"]) {
            "range" => {
                let two = i["in"].is_object() || matches!(id, "picture.tint" | "picture.colorTemperature" | "sound.audioBalance" | "picture.gammaLevel" | "picture.skinColor");
                let n = match id { "picture.backlight" => 80, "picture.contrast" => 95, "picture.sharpness" => 10, "other.blackStabilizer" => 12, _ if two => 8, _ => 50 };
                (v["min"], v["max"], v["step"], v["value"], v["label"]) = (json!(if two { -50 } else { 0 }), json!(if two { 50 } else { 100 }), json!(1), json!(n), json!(n.to_string()))
            }
            "switch" => {
                let on = id.len() % 2 == 0;
                (v["value"], v["label"]) = (json!(on), json!(if on { "On" } else { "Off" }))
            }
            _ => {
                let all: Vec<Value> = i["labels"].as_object().unwrap().iter().map(|(k, l)| json!([k, l])).collect();
                let at = match id { "picture.pictureMode" => all.iter().position(|c| c[0] == if game { "game" } else { "cinema" }).unwrap(), "picture.hdrDynamicToneMapping" => 2, _ => 0 }.min(all.len() - 1);
                (v["value"], v["label"], v["choices"]) = (all[at][0].clone(), all[at][1].clone(), json!(all))
            }
        }
        Some(v)
    };
    let rows: Vec<Value> = if name == "quick" {
        ["picture.backlight", "picture.pictureMode", "sound.soundMode", "picture.hdrDynamicToneMapping", "other.blackStabilizer", "other.gameGenre", "other.inputOptimization", "other.fpsCounter", "sound.soundOutput", "picture.sharpness", "other.freesync", "picture.gamma", "picture.color", "sound.avSync", "sound.autoVolume"].iter().filter_map(|i| make(i)).collect()
    } else {
        list(&list(&t["hdmiPages"]).iter().find(|p| p["id"] == name).unwrap()["rows"]).iter().filter_map(|r| r.as_str().map_or_else(|| Some(r.clone()), &make)).collect()
    };
    json!({"page":name,"port":port,"here":true,"front":port,"game":game,"mode":if game { "hdrGame" } else { "cinema" },"range":"SDR","place":{"input":format!("hdmi{port}")},"app":format!("com.webos.app.hdmi{port}"),"items":rows,"changed":0})
}
/// The inputs of a TV: a PlayStation that is off, a streamer, a computer on the screen, and a Switch.
pub(in crate::shell) fn inputs(n: usize) -> Value {
    let all = [("ps5", "off"), ("streamer", "on"), ("pc", "on"), ("switch", "idle")];
    json!({"current":"com.webos.app.hdmi3","inputs":(0..4).map(|i| json!({"id":format!("com.webos.app.hdmi{}", i + 1),"port":i + 1,"shown":if i < n { all[i].0 } else { "hdmi" },"label":format!("HDMI {}", i + 1),
        "connected":i < n,"deviceState":if i < n { all[i].1 } else { "unplugged" },"tab":true})).collect::<Vec<_>>()})
}
pub(in crate::shell) fn known(s: &mut Shell, port: u64, game: bool) {
    for p in ["quick", "picture", "sound", "network", "gaming", "tone", "motion", "calibration", "tv"] {
        s.data.insert(format!("hdmi:{p}:{port}"), page(p, port, game));
        s.data.insert(format!("hdmi:{p}:0"), page(p, 0, game));
    }
    s.data.insert("address".into(), json!({"kind":"wifi","ip":"192.168.1.20","gateway":"192.168.1.1","fixed":false,"dns":"auto","server":"192.168.1.1","mac":"00:11:22:33:44:55"}));
    s.data.insert("tvinfo".into(), json!({"model":"OLED65C4","software":"43.21.73","webos":"11.2.0","hours":3652,"address":"192.168.1.20"}));
    s.data.insert("signal".into(), if game {
        json!({"n":3,"calm":true,"app":format!("com.webos.app.hdmi{port}"),"w":3840,"h":2160,"hz":120,"interlaced":false,"source":"HDMI","hdr":"HDR10","pixel":"YCbCr422","allm":true,"vrr":"VRR","fps":119,"audio":"PCM","game":true,"mode":"hdrGame","out":"external_arc"})
    } else {
        json!({"n":3,"calm":true,"app":format!("com.webos.app.hdmi{port}"),"w":3840,"h":2160,"hz":60,"interlaced":false,"source":"HDMI","hdr":"SDR","pixel":"RGB444","allm":false,"vrr":"","fps":0,"audio":"PCM","game":false,"mode":"cinema","out":"external_arc"})
    });
}
pub(super) fn shots(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value, what: &str) {
    let put = |s: &mut Shell, overall: &str, more: Value| {
        s.data.insert("settings".into(), settings("glass", overall, more));
        crate::model::dress(&mut s.data);
        s.menus.clear();
        s.closing = false;
        s.go(Home)
    };
    let quick = |s: &mut Shell, g: &mut Gpu, name: &str| {
        s.show(Quick);
        cam.shot(s, g, name)
    };
    s.data.insert("inputs".into(), inputs(4));
    known(s, 3, false);
    match what {
        "tabs" => {
            for n in 0..=4 {
                s.data.insert("inputs".into(), inputs(n));
                put(s, "aurora", json!({"profilesOff":true}));
                quick(s, g, &format!("tabs-{n}"))
            }
            for size in ["medium", "large", "full"] {
                put(s, "aurora", json!({"hdmiTabSize":size,"profilesOff":true}));
                quick(s, g, &format!("tabs-4-{size}"));
                s.data.insert("inputs".into(), inputs(2));
                put(s, "aurora", json!({"hdmiTabSize":size}));
                quick(s, g, &format!("tabs-2-{size}"));
                s.data.insert("inputs".into(), inputs(4));
            }
            known(s, 3, true);
            put(s, "aurora", json!({"hdmiTabDynamic":true}));
            quick(s, g, "tabs-dynamic");
            s.drawer.at = s.drawer.buttons.iter().position(|b| b.tab.is_some()).unwrap();
            s.drawer.dirty = true;
            cam.shot(s, g, "tabs-dynamic-focus");
            for (name, more) in [("glass", json!({"overallTheme":"glass"})), ("midnight", json!({"overallTheme":"midnight"})), ("card", json!({"layouts":{"quick":"crimson"}})), ("card-skin", json!({"overallTheme":"crimson","layouts":{"quick":"crimson"},"hdmiTabSize":"full"})), ("deck", json!({"layouts":{"quick":"tempest"}})),
                ("white", json!({"hdmiTabColour":false,"hdmiTabDot":false})), ("steps", json!({"quickSliderStyle":"steps"})), ("beads", json!({"quickSliderStyle":"beads"})), ("tile", json!({"ccGridShown":["pictureCycle","wifi","bluetooth","quickSize"],"ccGridWidths":{}})),
                ("size1", json!({"quickSize":"1"})), ("size2", json!({"quickSize":"2"})), ("size5", json!({"quickSize":"5"})), ("left", json!({"quickSide":"left"})), ("fewer", json!({"ccGridShown":["pictureCycle","wifi","bluetooth","sleep","dashboard"],"ccShown":["settings","wallpaper","eco","aurora","game","plexSync","uiDim","thumbs"],"ccPixelButtonsManaged":true,"ccCastTilesManaged":true,"ccFeatureButtonsManaged":true}))] {
                put(s, more["overallTheme"].as_str().unwrap_or("aurora"), more.clone());
                quick(s, g, &format!("quick-{name}"));
                if matches!(name, "steps" | "beads" | "fewer" | "tile") {
                    s.drawer.at = s.drawer.buttons.iter().position(|b| b.id == if name == "tile" { "quickSize" } else { "sizeBar" }).unwrap();
                    s.drawer.reveal();
                    cam.shot(s, g, &format!("quick-{name}-lit"));
                    s.drawer.sizing = true;
                    s.drawer.dirty = true;
                    cam.shot(s, g, &format!("quick-{name}-held"))
                }
            }
        }
        "tablooks" => {
            s.data.insert("inputs".into(), inputs(4));
            known(s, 3, true);
            // Every look at every size, with the focus on the first tab.
            for (size, key) in [("", "Slim"), ("medium", "Medium"), ("large", "Large"), ("full", "Full"), ("dynamic", "Dynamic")] {
                for look in [if size == "dynamic" { "" } else { "name" }, "plain", "logo", "glass", "fill"] {
                    let mut cfg = if size == "dynamic" { json!({"hdmiTabDynamic":true}) } else { json!({"hdmiTabSize":size}) };
                    cfg[format!("hdmiTabLook{key}")] = json!(look);
                    put(s, "aurora", cfg);
                    s.show(Quick);
                    cam.settle(s, g);
                    s.drawer.at = s.drawer.buttons.iter().position(|b| b.tab.is_some()).unwrap();
                    s.drawer.dirty = true;
                    cam.shot(s, g, &format!("look-{key}-{}", if look.is_empty() { "name" } else { look }))
                }
            }
        }
        // How long a frame takes while something moves. Only the optimized build says something here.
        "motion" => {
            known(s, 3, true);
            for (name, more, lit, keys) in [
                ("dynamic-tabs", json!({"hdmiTabDynamic":true}), "port:", &[Key::Right, Key::Right, Key::Right, Key::Left, Key::Left, Key::Left][..]),
                ("largest-scrolls", json!({"quickSize":"5"}), "brightness", &[Key::Down, Key::Down, Key::Up, Key::Up, Key::Up, Key::Up, Key::Up, Key::Down, Key::Down, Key::Down, Key::Down]),
                ("usual", json!({}), "brightness", &[Key::Down, Key::Up, Key::Up, Key::Down]),
                ("card-largest", json!({"quickSize":"5","layouts":{"quick":"crimson"}}), "brightness", &[Key::Down, Key::Down, Key::Up, Key::Up, Key::Up, Key::Up]),
            ] {
                put(s, "aurora", more);
                s.show(Quick);
                cam.settle(s, g);
                s.drawer.at = s.drawer.buttons.iter().position(|b| b.id.starts_with(lit)).unwrap();
                s.drawer.reveal();
                cam.settle(s, g);
                cam.time(s, g, name, keys)
            }
            for layout in ["scarlet", "hybrid", "original"] {
                put(s, "aurora", json!({"hdmiMenuLayout":layout}));
                s.show(Quick);
                cam.settle(s, g);
                s.show_hdmi(Some(3));
                cam.settle(s, g);
                cam.time(s, g, &format!("menu-{layout}"), &[Key::Down, Key::Down, Key::Down, Key::Up]);
                s.hdmi.page = Some(0);
                s.hdmi.lay(&s.data);
                cam.time(s, g, &format!("menu-{layout}-page"), &[Key::Down, Key::Down, Key::Down, Key::Down, Key::Up])
            }
        }
        // The picture info as plain words, and editing the menu (2026-12-26, third list).
        "edit-info" => {
            for (name, overall, more) in [("plain", "glass", json!({})), ("boxes", "glass", json!({"quickInfoBoxes":true})), ("colours", "glass", json!({"quickInfoColour":true})), ("both", "glass", json!({"quickInfoBoxes":true,"quickInfoColour":true})),
                ("black", "black", json!({})), ("midnight", "midnight", json!({})), ("card", "glass", json!({"layouts":{"quick":"crimson"}})), ("deck", "glass", json!({"layouts":{"quick":"tempest"}})), ("small", "glass", json!({"quickSize":"1"}))] {
                known(s, 3, true);
                put(s, overall, more);
                quick(s, g, &format!("info-{name}"))
            }
        }
        "edit" => {
            for layout in ["scarlet", "hybrid", "original"] {
                for game in [false, true] {
                    known(s, 3, game);
                    let end = if game { "-game" } else { "" };
                    let open = |s: &mut Shell, g: &mut Gpu, more: Value| {
                        let mut cfg = more;
                        if layout != "scarlet" {
                            cfg["hdmiMenuLayout"] = json!(layout)
                        }
                        put(s, "glass", cfg);
                        s.show(Quick);
                        cam.settle(s, g);
                        s.show_hdmi(Some(3))
                    };
                    open(s, g, json!({}));
                    s.hdmi_go("sound.soundMode".into());
                    cam.shot(s, g, &format!("edit-{layout}{end}"));
                    s.hdmi_hold();
                    cam.shot(s, g, &format!("edit-{layout}{end}-held"));
                    s.context_menu = None;
                    s.act(MoveControl);
                    s.press(Key::Up);
                    cam.shot(s, g, &format!("edit-{layout}{end}-moving"));
                    s.press(Key::Back);
                    if !game && layout != "scarlet" {
                        s.hdmi_page(Some(1), false);
                        s.act(MoveControl);
                        cam.shot(s, g, &format!("edit-{layout}-rail-moving"));
                        s.press(Key::Back)
                    }
                    open(s, g, json!({"quickPins":["picture.sharpness","other.freesync","picture.gamma","picture.color","sound.avSync","sound.autoVolume"]}));
                    cam.shot(s, g, &format!("edit-{layout}{end}-six"));
                    open(s, g, json!({"hdmiMenuHidden":{"tiles":["act.sleep","sound.soundMode"],"game":["other.fpsCounter"],"pages":["calibration","network","info"]}}));
                    cam.shot(s, g, &format!("edit-{layout}{end}-less"));
                    if !game {
                        s.hdmi.page = Some(8);
                        s.hdmi.lay(&s.data);
                        cam.shot(s, g, &format!("edit-{layout}-this-menu"))
                    }
                }
            }
        }
        "edit-pages" => {
            for design in ["split", "sidebar", "tiles"] {
                put(s, "glass", json!({"settingsDesign":design,"quickPins":["picture.sharpness"]}));
                for (page, down) in [("quick-info", 1), ("hdmi-menu", 2), ("hdmi-edit-tiles", 1), ("hdmi-edit-game", 1), ("hdmi-edit-pages", 1), ("hdmi-edit-add", 1), ("hdmi-menu-more", 0)] {
                    s.menus.clear();
                    s.show(Launcher);
                    let group = s.menus[0].groups.iter().position(|r| r.key == "quick").unwrap();
                    (s.menus[0].group, s.menus[0].side) = (group, false);
                    s.open_page(page);
                    for _ in 0..down {
                        s.press(Key::Down)
                    }
                    cam.shot(s, g, &format!("in-{design}-{page}"))
                }
            }
        }
        // What the last look of 2026-12-26 asked for.
        "last" => {
            known(s, 3, true);
            for (name, more, lit) in [("quick-size5", json!({"quickSize":"5"}), &["volume", "bug", "wifi", "brightness", "last"][..]), ("quick-card", json!({"layouts":{"quick":"crimson"}}), &["volume"]), ("quick-card-tile", json!({"layouts":{"quick":"crimson"},"ccGridShown":["pictureCycle","wifi","bluetooth","quickSize"]}), &["quickSize", "sizeBar"]),
                ("look-Medium-logo", json!({"hdmiTabSize":"medium","hdmiTabLookMedium":"logo"}), &["volume"]), ("quick-card-size5", json!({"quickSize":"5","layouts":{"quick":"crimson"}}), &["volume", "last"])] {
                put(s, "aurora", more);
                quick(s, g, name);
                for id in lit {
                    s.drawer.at = s.drawer.buttons.iter().position(|b| b.id == *id).unwrap_or_else(|| s.drawer.buttons.iter().rposition(|b| b.tab.is_none()).unwrap());
                    s.drawer.reveal();
                    s.drawer.offset = s.drawer.goal;
                    cam.shot(s, g, &format!("{name}-{id}"))
                }
            }
            for (name, more, game) in [("menu--original-game", json!({}), true), ("menu-large-original", json!({"quickSize":"5"}), false), ("menu-large-original-game", json!({"quickSize":"5"}), true)] {
                known(s, 3, game);
                let mut cfg = more;
                cfg["hdmiMenuLayout"] = json!("original");
                put(s, "aurora", cfg);
                s.show(Quick);
                cam.settle(s, g);
                s.show_hdmi(Some(3));
                cam.shot(s, g, name)
            }
            for design in ["split", "sidebar"] {
                put(s, "aurora", json!({"settingsDesign":design}));
                s.show(Launcher);
                (s.menus[0].group, s.menus[0].side) = (s.menus[0].groups.iter().position(|r| r.key == "inputs").unwrap(), false);
                s.open_page("picker-order");
                s.press(Key::Down);
                cam.shot(s, g, &format!("in-{design}-picker-order"));
                s.press(Key::Ok);
                cam.shot(s, g, &format!("in-{design}-picker-order-held"))
            }
            put(s, "black", json!({"settingsDesign":"sidebar","hdmiTabDot":false}));
            s.show(Launcher);
            (s.menus[0].group, s.menus[0].side) = (s.menus[0].groups.iter().position(|r| r.key == "quick").unwrap(), false);
            s.open_page("quick-hdmi");
            cam.shot(s, g, "black-switches");
            for key in ["port.hdmi3", "symbol.hdmi3"] {
                put(s, "aurora", json!({}));
                s.show(Launcher);
                s.show(Options(Section::Pick(key)));
                cam.shot(s, g, &format!("choose-{}", key.replace('.', "-")))
            }
        }
        // The settings as they are really seen: the pages inside Launcher settings, with the words of what is under the focus.
        "pages" => {
            for design in ["split", "sidebar"] {
                put(s, "aurora", json!({"settingsDesign":design,"hdmiTabSize":"large","hdmiTabLookLarge":"glass"}));
                for (page, down) in [("quick-hdmi", 1), ("quick-hdmi", 2), ("hdmi-tab-looks", 2), ("hdmi-menu", 0), ("hdmi-menu", 5), ("quick-size", 1), ("quick-round", 4), ("picker-order", 1), ("input-picker", 2), ("logos", 1), ("hdmi3", 4), ("themes", 0), ("layouts", 1)] {
                    s.menus.clear();
                    s.show(Launcher);
                    let group = s.menus[0].groups.iter().position(|r| r.key == match page { "themes" => "themes", "layouts" => "layouts", "quick-hdmi" | "hdmi-tab-looks" | "hdmi-menu" | "quick-size" | "quick-round" => "quick", _ => "inputs" }).unwrap_or(0);
                    (s.menus[0].group, s.menus[0].side) = (group, false);
                    if !matches!(page, "themes" | "layouts") {
                        s.open_page(page)
                    }
                    for _ in 0..down {
                        s.press(Key::Down)
                    }
                    cam.shot(s, g, &format!("in-{design}-{page}-{down}"))
                }
            }
        }
        "menu" | "looks" | "looks2" => {
            let themes: &[(&str, &str, Value)] = &[("", "aurora", json!({})), ("glass", "glass", json!({})), ("midnight", "midnight", json!({})), ("black", "black", json!({})), ("skin", "crimson", json!({"layouts":{"quick":"crimson"}})), ("square", "aurora", json!({"squares":{"quick":true}})), ("small", "aurora", json!({"quickSize":"1"})), ("large", "aurora", json!({"quickSize":"5"})), ("noarrow", "aurora", json!({"quickArrow":"off","hdmiTvInfo":true}))];
            let themes = match what { "menu" => &themes[..1], "looks" => &themes[1..5], _ => &themes[5..] };
            for (theme, overall, more) in themes {
                for layout in ["scarlet", "hybrid", "original"] {
                    for game in [false, true] {
                        if game && what != "menu" && layout != "scarlet" {
                            continue;
                        }
                        known(s, 3, game);
                        let mut cfg = more.clone();
                        cfg["hdmiMenuLayout"] = json!(layout);
                        cfg["quickPins"] = if game { json!(["picture.sharpness", "other.freesync"]) } else { json!([]) };
                        put(s, overall, cfg);
                        let name = format!("menu-{theme}-{layout}{}", if game { "-game" } else { "" });
                        s.show(Quick);
                        cam.settle(s, g);
                        s.show_hdmi(Some(3));
                        cam.shot(s, g, &name);
                        if game && what == "menu" {
                            continue;
                        }
                        s.press(Key::Down);
                        s.press(Key::Down);
                        cam.shot(s, g, &format!("{name}-down"));
                        let pages: &[usize] = if what == "menu" { &[0, 1, 2, 3, 6, 8, 9] } else { &[0] };
                        for p in pages {
                            s.hdmi.page = Some(*p);
                            s.hdmi.at = String::new();
                            s.hdmi.goal = 0.;
                            s.hdmi.lay(&s.data);
                            cam.shot(s, g, &format!("{name}-page{p}"));
                        }
                        if what == "menu" {
                            s.hdmi.page = Some(0);
                            s.hdmi.at = "picture.pictureMode".into();
                            s.hdmi.lay(&s.data);
                            s.press(Key::Ok);
                            cam.shot(s, g, &format!("{name}-list"));
                            s.menus.clear();
                            s.show(Quick);
                            s.show_hdmi(Some(1));
                            cam.shot(s, g, &format!("{name}-away"));
                            s.menus.clear();
                            s.show(Quick);
                            s.show_hdmi(None);
                            cam.shot(s, g, &format!("{name}-none"))
                        }
                    }
                }
            }
        }
        // Questions, the Wi-Fi panel with its keyboards, and the new pages of the settings.
        "panels" => {
            put(s, "aurora", json!({}));
            s.data.insert("wifi".into(), json!({"enabled":true,"connected":true,"answered":true,"ssid":"Living room"}));
            s.data.insert("networks".into(), json!({"networks":[{"ssid":"Living room","bars":3,"secure":true,"on":true,"profile":1,"band":"5 GHz"},{"ssid":"Living room","bars":3,"secure":true,"profile":1,"band":"2.4 GHz"},
                {"ssid":"Guests","bars":2,"secure":true},{"ssid":"Workshop","bars":1,"secure":true,"profile":2},{"ssid":"Cafe","bars":0,"secure":false}]}));
            s.show(Options(Section::Wifi));
            cam.shot(s, g, "wifi");
            s.press(Key::Ok);
            cam.shot(s, g, "wifi-known");
            for (name, purpose, draft) in [("password", json!({"for":"wifi","ssid":"Guests"}), "secret Word"), ("network", json!({"for":"wifi-name"}), "Attic"), ("address", json!({"for":"address"}), "192.168.1.30"), ("profile", json!({"for":"preset","id":"x"}), "Evening")] {
                s.context_menu = None;
                s.menus.clear();
                let mut p = purpose;
                p["draft"] = json!(draft);
                s.type_name(p);
                cam.shot(s, g, &format!("type-{name}"));
                if name == "password" {
                    let row = &mut s.menus.last_mut().unwrap().groups[0];
                    row.at = 41;
                    s.press(Key::Ok);
                    cam.shot(s, g, "type-password-symbols")
                }
            }
            s.data.insert("forgetting".into(), json!({"ssid":"Living room","profile":1}));
            for id in ["copy", "mode", "forget", "pixel"] {
                s.menus.clear();
                s.show(Options(Section::Ask(id)));
                cam.shot(s, g, &format!("ask-{id}"))
            }
            for design in ["split", "sidebar"] {
                put(s, "aurora", json!({"settingsDesign":design,"hdmiTabSize":"large","hdmiTabLookLarge":"glass"}));
                for page in ["quick", "quick-hdmi", "hdmi-tab-looks", "hdmi-menu", "quick-size", "quick-round", "inputs", "input-picker", "picker-order", "logos", "hdmi1", "themes", "layouts"] {
                    s.menus.clear();
                    s.show(Options(Section::Page(page)));
                    cam.shot(s, g, &format!("page-{design}-{page}"))
                }
            }
        }
        "picker" => {
            s.data.insert("inputs".into(), { let mut v = inputs(4); v["inputs"][1]["shown"] = json!("appletv"); v });
            for overall in ["aurora", "glass", "midnight", "black"] {
                for size in ["small", "medium", "large"] {
                    put(s, overall, json!({"inputPickerSize":size,"pickerOff":size != "medium"}));
                    s.show(Inputs);
                    cam.shot(s, g, &format!("picker-{overall}-{size}"));
                    for _ in 0..4 {
                        s.press(Key::Down)
                    }
                    cam.shot(s, g, &format!("picker-{overall}-{size}-end"))
                }
            }
            for layout in ["crimson", "tempest"] {
                put(s, "aurora", json!({"layouts":{"picker":layout}}));
                s.show(Quick);
                s.show(Inputs);
                cam.shot(s, g, &format!("picker-{layout}"))
            }
            // The panels that open from Quick Settings, with the way back.
            put(s, "aurora", json!({}));
            s.data.insert("wifi".into(), json!({"enabled":true,"connected":true,"answered":true,"ssid":"Living room"}));
            s.data.insert("networks".into(), json!({"networks":[{"ssid":"Living room","bars":3,"secure":true,"on":true},{"ssid":"Guests","bars":2,"secure":true}]}));
            for (name, p) in [("wifi", Options(Section::Wifi)), ("sleep", Options(Section::Sleep)), ("picture", Options(Section::Picture)), ("inputs", Inputs), ("volume", Options(Section::Volume))] {
                s.menus.clear();
                s.show(Quick);
                s.show(p);
                cam.shot(s, g, &format!("back-{name}"));
                s.menus.last_mut().unwrap().arrow = true;
                cam.shot(s, g, &format!("back-{name}-lit"))
            }
            // Every logo, large and small, on Home, in Recently opened and to choose from.
            for (n, kinds) in [["ps5", "switch", "switch2", "xbox"], ["pc", "appletv", "streamer", "console"]].iter().enumerate() {
                let mut v = inputs(4);
                for (i, k) in kinds.iter().enumerate() {
                    v["inputs"][i]["shown"] = json!(k);
                    v["inputs"][i]["deviceState"] = json!("on")
                }
                s.data.insert("inputs".into(), v);
                s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi1","com.webos.app.hdmi2","com.webos.app.hdmi3","com.webos.app.hdmi4"]}));
                for look in ["", "crimson", "tempest"] {
                    put(s, "aurora", json!({"homeInputs":{"com.webos.app.hdmi4":true},"layouts":{"recents":look},"appleTile":if look.is_empty() { "" } else if look == "crimson" { "white" } else { "glass" }}));
                    cam.shot(s, g, &format!("logos-{n}-home"));
                    s.show(Recent);
                    cam.shot(s, g, &format!("logos-{n}-recents-{look}"))
                }
            }
            put(s, "aurora", json!({}));
            for key in ["logo.hdmi3", "symbol.hdmi3", "port.hdmi3", "pcLogo"] {
                s.show(Launcher);
                s.show(Options(Section::Pick(key)));
                cam.shot(s, g, &format!("choose-{}", key.replace('.', "-")));
                s.menus.clear()
            }
        }
        _ => {
            let (overall, squares) = if what == "black" { ("black", json!({})) } else { ("aurora", json!({"home":true,"quick":true,"picker":true,"recents":true,"tv":true,"anime":true,"pc":true,"settings":true})) };
            for home in ["", "crimson", "tempest", "stillwater", "icons"] {
                put(s, overall, json!({"squares":squares,"layouts":{"home":home}}));
                cam.shot(s, g, &format!("{what}-home-{home}"))
            }
            for (name, p) in [("quick", Quick), ("picker", Inputs), ("recent", Recent), ("settings", Launcher)] {
                put(s, overall, json!({"squares":squares}));
                s.data.insert("recent".into(), json!({"recent":["app-1","com.webos.app.hdmi1","app-2","com.webos.app.hdmi3"]}));
                s.show(p);
                cam.shot(s, g, &format!("{what}-{name}"))
            }
            for design in ["tiles", "sidebar", "classic"] {
                put(s, overall, json!({"squares":squares,"settingsDesign":design}));
                s.show(Launcher);
                cam.shot(s, g, &format!("{what}-settings-{design}"));
                s.press(Key::Right);
                s.press(Key::Ok);
                cam.shot(s, g, &format!("{what}-settings-{design}-list"))
            }
            for (name, page) in [("tv", Tv), ("anime", Anime), ("pc", Pc), ("apps", Apps)] {
                for layout in ["", "Netflix"] {
                    if matches!(page, Pc | Apps) && !layout.is_empty() {
                        continue;
                    }
                    put(s, overall, json!({"squares":squares,"scarletTvPrefs":{"layout":layout},"scarletAnimePrefs":{"layout":layout},"dynamicHeader":true}));
                    s.go(page);
                    cam.shot(s, g, &format!("{what}-{name}-{layout}"));
                    s.press(Key::Down);
                    s.press(Key::Down);
                    cam.shot(s, g, &format!("{what}-{name}-{layout}-down"))
                }
            }
        }
    }
}
