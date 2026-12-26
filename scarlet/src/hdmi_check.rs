//! Checks of the tabs, the menu of an input, the slider of the size, the picker's order and the keyboard for passwords. Diagnostics only.
use super::*;
use crate::shell::hdmi::{What, PAGES};
use crate::shell::shots::hdmi::{inputs, known, page};
use std::collections::BTreeSet;

fn sent(b: &mut Bench) -> Vec<(String, Value)> {
    let all = b.1.try_iter().filter_map(|j| j.body.map(|v| (j.url, v))).collect();
    b.0.wait.clear();
    all
}
fn look(b: &mut Bench, g: &mut Gpu, more: Value) {
    let cfg = b.0.data.get_mut("settings").unwrap();
    for (k, v) in more.as_object().unwrap() {
        cfg[k] = v.clone()
    }
    b.0.menus.clear();
    b.0.closing = false;
    b.0.show(Quick);
    b.0.frame(g, 1. / 60.);
    g.flush()
}
pub(super) fn all(g: &mut Gpu) {
    tabs(g);
    menu(g);
    edit(g);
    steps(g);
    size(g);
    arrow(g);
    picker(g);
    keyboard(g);
    moments(g);
}
/// The menu of an input as the viewer wants it: moved, taken out, added, in all three layouts.
fn edit(g: &mut Gpu) {
    let ids = |b: &Bench, page: bool| -> Vec<String> {
        b.0.hdmi.cells.iter().filter(|c| if page { matches!(c.what, What::Page(_)) } else { matches!(c.what, What::Tile | What::Bar | What::Row) }).map(|c| c.id.clone()).collect()
    };
    for layout in ["original", "hybrid", "scarlet"] {
        let open = |more: Value, game: bool, g: &mut Gpu| {
            let mut b = bench(json!({"hdmiMenuLayout":layout}));
            b.0.data.insert("inputs".into(), inputs(4));
            known(&mut b.0, 3, game);
            look(&mut b, g, more);
            b.0.show_hdmi(Some(3));
            answer(&mut b, g, "hdmi:quick:3", Ok(page("quick", 3, game)));
            quiet(&mut b);
            b
        };
        // Taken up, moved and put down: one order goes out. BACK brings the old one back, and nothing goes out.
        let mut b = open(json!({}), false, g);
        let before = ids(&b, false);
        assert!(before.len() >= 5, "{layout}: {before:?}");
        for keep in [false, true] {
            b.0.hdmi_go("act.screenOff".into());
            b.0.hdmi_hold();
            assert!(b.0.context_menu.take().is_some(), "{layout}: holding OK opens its menu");
            b.0.act(MoveControl);
            assert!(b.0.hdmi_moving() && !b.0.drawer.moving);
            for k in [Key::Right, Key::Down, Key::Left, Key::Up] {
                b.0.press(k);
                if ids(&b, false) != before {
                    break;
                }
            }
            b.0.frame(g, 1. / 60.);
            let moved = ids(&b, false);
            assert!(moved != before && moved.len() == before.len(), "{layout}: {moved:?}");
            assert_eq!(b.0.hdmi.at, "act.screenOff", "the focus goes with it");
            assert!(sent(&mut b).is_empty(), "nothing is saved on the way");
            b.0.press(if keep { Key::Ok } else { Key::Back });
            assert!(!b.0.hdmi_moving() && b.0.menus.last().map(|m| m.kind) == Some(Hdmi));
            let out = sent(&mut b);
            if keep {
                assert_eq!(ids(&b, false), moved);
                assert!(out.len() == 1 && out[0].1["settingsRows"]["hdmi-edit-tiles"].as_array().is_some_and(|v| v.len() == before.len()), "{layout}: {out:?}")
            } else {
                assert!(ids(&b, false) == before && out.is_empty(), "{layout}: {out:?}")
            }
        }
        // While something is being moved: a click elsewhere puts it down and changes nothing else; a game, or leaving, brings the old order back.
        for how in ["click", "game", "leave", "settings"] {
            let mut b = open(json!({"settingsRows":{"home":["a"]}}), false, g);
            let before = ids(&b, false);
            b.0.hdmi_go("act.screenOff".into());
            b.0.act(MoveControl);
            for k in [Key::Right, Key::Down, Key::Left, Key::Up] {
                if ids(&b, false) == before {
                    b.0.press(k)
                }
            }
            let moved = ids(&b, false);
            match how {
                "click" => {
                    b.0.frame(g, 1. / 60.);
                    let i = b.0.hdmi.cells.iter().position(|c| c.id == "picture.backlight").unwrap();
                    let q = b.0.hits.iter().find(|h| h.1 == Focus::Control(i)).unwrap().0;
                    b.0.pointer(q[0] + q[2] * 0.5, q[1] + q[3] * 0.5, true);
                    let out = sent(&mut b);
                    assert!(out.len() == 1 && out[0].1["settingsRows"]["home"] == json!(["a"]), "{layout}: {out:?}");
                    assert_eq!(ids(&b, false), moved)
                }
                "game" => {
                    known(&mut b.0, 3, true);
                    b.0.hdmi_again();
                    assert!(sent(&mut b).is_empty())
                }
                "leave" => {
                    b.0.menus.clear();
                    b.0.update(g).unwrap();
                    assert!(!sent(&mut b).iter().any(|v| v.0 == "/settings"))
                }
                _ => {
                    b.0.data.get_mut("settings").unwrap()["settingsRows"] = json!({"home":["b"]});
                    b.0.hdmi_again();
                    assert_eq!(ids(&b, false), moved, "{layout}: read anew in the middle of it");
                    b.0.press(Key::Ok);
                    assert_eq!(sent(&mut b)[0].1["settingsRows"]["home"], json!(["b"]))
                }
            }
            assert!(b.0.hdmi.moving.is_none(), "{layout}: {how}");
            if matches!(how, "game" | "leave") {
                assert!(get(&b.0.data, "settings")["settingsRows"]["hdmi-edit-tiles"].is_null(), "{layout}: {how}")
            }
        }
        // The open page is taken out: the first that is left opens. The button at the top still leads to one that is not in the menu.
        let mut b = open(json!({}), false, g);
        b.0.hdmi_page(Some(3), true);
        b.0.act(Save("hdmiMenuHidden", json!({"pages":["gaming","network"]})));
        assert_eq!(b.0.hdmi.page, Some(0), "{layout}");
        b.0.hdmi_page(None, false);
        b.0.hdmi_go("corner:network".into());
        if b.0.hdmi.cell().is_some_and(|c| c.id == "corner:network") {
            b.0.press(Key::Ok);
            b.0.hdmi_again();
            assert_eq!(b.0.hdmi.page, Some(2), "{layout}")
        }
        // Taken out here, and still there in a game; the last page that leads back cannot go.
        let hidden = json!({"hdmiMenuHidden":{"tiles":["sound.soundMode","act.sleep"],"pages":["calibration","menu","network"]},"quickPins":["picture.sharpness"]});
        let mut b = open(hidden.clone(), false, g);
        let now = ids(&b, false);
        assert!(!now.iter().any(|i| i == "sound.soundMode" || i == "act.sleep") && now.iter().any(|i| i == "picture.sharpness"), "{layout}: {now:?}");
        assert!(ids(&open(hidden.clone(), true, g), false).iter().any(|i| i == "sound.soundMode"), "{layout}: a game has its own list");
        let first = super::super::hdmi::pages(get(&b.0.data, "settings"));
        assert_eq!(first.len(), PAGES.len() - 2);
        b.0.hdmi.page = Some(first[0]);
        b.0.hdmi.lay(&b.0.data);
        if layout != "scarlet" {
            assert_eq!(ids(&b, true).len(), first.len(), "{layout}")
        }
        // The channel buttons pass what is hidden.
        let mut seen = vec![first[0]];
        for _ in 0..first.len() {
            b.0.hdmi_turn(1);
            seen.push(b.0.hdmi.page.unwrap())
        }
        seen.dedup();
        assert_eq!(seen, first, "{layout}");
        // With nothing left the menu still opens, draws, and lets go.
        let none = json!({"hdmiMenuHidden":{"tiles":["picture.pictureMode","picture.backlight","sound.soundMode","act.screenOff","act.sleep"],"pages":PAGES.iter().map(|p| p.0).collect::<Vec<_>>()}});
        let mut b = open(none, false, g);
        b.0.frame(g, 1. / 60.);
        assert!(ids(&b, false).is_empty() && b.0.hdmi.cell().is_some(), "{layout}");
        for k in [Key::Down, Key::Up, Key::Left, Key::Right, Key::Ok, Key::Back, Key::Back, Key::Back] {
            b.0.press(k);
            b.0.frame(g, 1. / 60.);
        }
        // Six more buttons, all of them on the panel.
        let six = json!({"quickPins":["picture.sharpness","other.freesync","picture.gamma","picture.color","sound.avSync","sound.autoVolume"]});
        for more in [json!({}), json!({"hdmiTvInfo":true}), json!({"quickSize":"5","hdmiTvInfo":true}), json!({"quickSize":"1"})] {
            let mut cfg = six.clone();
            cfg.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            let b = open(cfg.clone(), true, g);
            let end = b.0.hdmi.cells.iter().filter(|c| !c.moves).map(|c| c.q[1] + c.q[3]).fold(0., f32::max);
            // Where the words at the bottom begin.
            let low = b.0.hdmi.height - if layout == "original" { 58. + if cfg["hdmiTvInfo"] == true { 28. } else { 0. } } else { super::super::hdmi::foot(&cfg) };
            assert!(end <= low + 0.5 && b.0.hdmi.height * b.0.hdmi.scale <= 1025., "{layout}: {end} of {low}, {} at {}: {more}", b.0.hdmi.height, b.0.hdmi.scale)
        }
        // Tone mapping is only there with HDR: moving another button without it does not send it to the end.
        let mut b = open(json!({"settingsRows":{"hdmi-edit-game":["other.gameGenre","picture.hdrDynamicToneMapping","other.fpsCounter","other.inputOptimization","act.screenOff"]}}), true, g);
        b.0.data.get_mut("signal").unwrap()["hdr"] = json!("SDR");
        b.0.hdmi_again();
        assert!(!ids(&b, false).iter().any(|i| i == "picture.hdrDynamicToneMapping"));
        let before = ids(&b, false);
        b.0.hdmi_go("act.screenOff".into());
        b.0.act(MoveControl);
        for k in [Key::Up, Key::Left, Key::Right, Key::Down] {
            if ids(&b, false) == before {
                b.0.press(k)
            }
        }
        b.0.press(Key::Ok);
        let order: Vec<String> = sent(&mut b)[0].1["settingsRows"]["hdmi-edit-game"].as_array().unwrap().iter().map(|v| strv(v).to_owned()).collect();
        let at = |id: &str| order.iter().position(|v| v == id).unwrap();
        assert!(at("picture.hdrDynamicToneMapping") < order.len() - 1 && at("picture.hdrDynamicToneMapping") > 0, "{layout}: {order:?}")
    }
    println!("Menu of an input: moved, taken out and added in three layouts OK")
}
/// What the debugger found on 2026-12-26: things that change while a panel is open, or between two times it is.
fn moments(g: &mut Gpu) {
    // The picker: a console above turns off and goes to the end. The focus stays on its input.
    let mut b = bench(json!({"pickerOff":true}));
    b.0.data.insert("inputs".into(), { let mut v = inputs(4); v["inputs"][0]["deviceState"] = json!("on"); v });
    b.0.show(Inputs);
    b.0.menus[0].groups[0].at = 1;
    let chosen = b.0.menus[0].current().items[1].action.clone();
    quiet(&mut b);
    answer(&mut b, g, "inputs", Ok(inputs(4)));
    assert_eq!(b.0.menus[0].current().selected().map(|t| t.action.clone()), Some(chosen));
    // The menu of an input without a tab: its own name and state, and the TV settings button opens it.
    for cfg in [json!({"hdmiTabs":false}), json!({})] {
        let mut b = bench(cfg.clone());
        b.0.data.insert("inputs".into(), { let mut v = inputs(4); v["inputs"][2]["tab"] = json!(false); v });
        known(&mut b.0, 3, false);
        look(&mut b, g, json!({"ccShown":["settings"],"ccPixelButtonsManaged":true,"ccFeatureButtonsManaged":true}));
        b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == "settings").unwrap();
        b.0.press(Key::Ok);
        assert_eq!((b.0.hdmi.port, b.0.hdmi.title.as_str(), b.0.hdmi.state.as_str()), (Some(3), "PC", "HDMI 3 · On"), "{cfg}");
        // "Open its menu" of the one that is open leaves it open.
        b.0.act(PortMenu(3));
        assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Hdmi))
    }
    // The network is changed with OK alone.
    let mut b = bench(json!({}));
    b.0.data.insert("inputs".into(), inputs(4));
    known(&mut b.0, 3, false);
    look(&mut b, g, json!({}));
    b.0.show_hdmi(Some(3));
    b.0.hdmi.page = PAGES.iter().position(|p| p.0 == "network");
    b.0.hdmi.lay(&b.0.data);
    quiet(&mut b);
    for id in ["act.fixed", "act.dns"] {
        b.0.hdmi_go(id.into());
        b.0.press(Key::Right);
        b.0.hdmi_go(id.into());
        b.0.press(Key::Left)
    }
    assert!(sent(&mut b).is_empty());
    // The stand-in for the service has no menu of an input: the full pages open, now and the next time.
    b.0.menus.truncate(1);
    b.0.show_hdmi(Some(3));
    answer(&mut b, g, "hdmi:quick:3", Ok(json!({"pages":[]})));
    assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Television));
    b.0.menus.truncate(1);
    b.0.show_hdmi(Some(1));
    assert!(b.0.menus.iter().all(|m| m.kind != Hdmi) && b.0.menus.last().is_some_and(|m| m.kind == Television));
    // The service is back: its answer to the full pages says so, and the menu opens again.
    b.0.wait.insert("tvset".into());
    answer(&mut b, g, "tvset", Ok(json!({"pages":[],"changed":0,"front":"com.webos.app.hdmi1"})));
    b.0.menus.truncate(1);
    b.0.show_hdmi(Some(1));
    assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Hdmi));
    // An answer of the stand-in that comes after the menu was closed opens nothing.
    b.0.menus.truncate(1);
    answer(&mut b, g, "hdmi:quick:1", Ok(json!({"pages":[]})));
    assert_eq!(b.0.menus.len(), 1);
    // Sideways stays in the row, also with tabs close above.
    for step in ["", "5"] {
        let mut b = bench(json!({"quickSize":step,"ccGridShown":["wifi","bluetooth","sleep","dashboard","airplayBig","chromecastBig","miracastBig","discoveryBig"],"ccFeatureButtonsManaged":true,"ccCastTilesManaged":true,"ccPixelButtonsManaged":true}));
        b.0.data.insert("inputs".into(), inputs(4));
        look(&mut b, g, json!({}));
        let d = &mut b.0.drawer;
        d.at = d.buttons.iter().position(|t| t.id == "wifi").unwrap();
        d.at = d.neighbor(Key::Right);
        assert_eq!(d.buttons[d.at].id, "bluetooth");
        d.at = d.neighbor(Key::Left);
        assert_eq!(d.buttons[d.at].id, "wifi")
    }
    // The pointer on the slider: the first place counts from where the bar was, and moving on does not leave it.
    let mut b = bench(json!({}));
    look(&mut b, g, json!({}));
    b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == "sizeBar").unwrap();
    b.0.press(Key::Ok);
    b.0.frame(g, 1. / 60.);
    let (left, wide) = b.0.drawer.track("sizeBar");
    let y = b.0.hits.iter().find(|h| h.1 == Focus::Control(b.0.drawer.at)).map(|h| h.0[1] + h.0[3] * 0.5).unwrap();
    for (share, want) in [(0.1, "1"), (0.5, "3"), (0.99, "5")] {
        if share == 0.1 { b.0.pointer(left + wide * share, y, true); } else { b.0.pointer(left + wide * share, y, false); }
        assert_eq!(get(&b.0.data, "settings")["quickSize"], want);
        b.0.frame(g, 1. / 60.);
        g.flush()
    }
    b.0.end_drag();
    b.0.pointer(left - 300., y - 200., false);
    assert!(b.0.drawer.sizing && b.0.drawer.buttons[b.0.drawer.at].id == "sizeBar");
    // Core, 2026-12-26: a lit app keeps its size when an answer builds its page anew; a pointer inside one thing draws nothing.
    let mut b = bench(json!({}));
    b.0.go(Apps);
    b.0.at = 1;
    for _ in 0..60 {
        b.0.frame(g, 1. / 60.);
        g.flush()
    }
    let grown = b.0.rows[1].zoom[b.0.rows[1].at];
    let settings = get(&b.0.data, "settings").clone();
    b.0.data.insert("settings".into(), settings);
    b.0.rebuild();
    assert!(grown > 0.9 && b.0.rows[1].zoom.get(b.0.rows[1].at) == Some(&grown), "{grown} then {:?}", b.0.rows[1].zoom);
    b.0.frame(g, 1. / 60.);
    let q = b.0.hits.iter().find(|h| h.1 == Focus::Body(1, 1)).map(|h| h.0).unwrap();
    assert!(b.0.pointer(q[0] + 20., q[1] + 20., false));
    assert!(!b.0.pointer(q[0] + 24., q[1] + 22., false), "nothing new under the pointer");
    // A tile that is being moved is put down by what opens over it.
    b.0.go(Home);
    b.0.at = b.0.rows.len() - 1;
    b.0.moving_dock = true;
    b.0.show(Recent);
    assert!(!b.0.moving_dock);
    println!("Inputs that change under an open panel, menus without a tab, the network with OK, the pointer on the slider OK")
}
/// Any number of tabs fills the width of two tiles, the same from both ends, above everything and on the screen, in every layout, size and look.
fn tabs(g: &mut Gpu) {
    for layout in ["", "crimson", "tempest"] {
        for n in 0..=4 {
            let mut heights = vec![];
            for size in ["", "medium", "large", "full"] {
                let mut b = bench(json!({"layouts":{"quick":layout}}));
                b.0.data.insert("inputs".into(), inputs(n));
                look(&mut b, g, json!({"hdmiTabSize":size}));
                let d = &b.0.drawer;
                let q: Vec<Rect> = d.buttons.iter().filter(|t| t.tab.is_some()).map(|t| t.q).collect();
                assert_eq!(q.len(), n, "{layout} {size}");
                if n == 0 {
                    continue;
                }
                let grid: Vec<Rect> = d.buttons.iter().filter(|t| t.group == "grid").map(|t| t.q).collect();
                let (left, right) = (grid.iter().map(|q| q[0]).fold(f32::MAX, f32::min), grid.iter().map(|q| q[0] + q[2]).fold(0., f32::max));
                if layout != "tempest" {
                    assert!((q[0][0] - left).abs() < 0.6 && (q[n - 1][0] + q[n - 1][2] - right).abs() < 0.6, "{layout} {size} {n}: {q:?} {left} {right}");
                }
                assert!(grid.iter().all(|t| t[1] >= q[0][1] + q[0][3] + 7.), "{layout} {size} {n}: over the tiles");
                assert!(q.iter().all(|t| t[1] == q[0][1] && t[3] == q[0][3]), "one line");
                // The same seen from both ends, to a pixel.
                assert!((0..n).all(|i| (q[i][2] - q[n - 1 - i][2]).abs() <= 1.), "{layout} {size} {n}: {q:?}");
                let [x, y, w, h] = d.on_screen(d.place());
                assert!(x >= 0. && y >= 0. && x + w <= 1920. && y + h <= 1080., "{layout} {size} {n}: {:?}", [x, y, w, h]);
                heights.push(q[0][3])
            }
            assert!(heights.windows(2).all(|h| h[0] < h[1] || h[0] == h[1] && h[0] > 60.), "{layout} {n}: thickness {heights:?}")
        }
    }
    // Every look is drawn, with the focus on it, off it, and with a theme that has plates.
    for theme in ["aurora", "black", "midnight"] {
        for key in ["Slim", "Medium", "Large", "Full", "Dynamic"] {
            for (value, _) in crate::settings::choices(["hdmiTabLookSlim", "hdmiTabLookMedium", "hdmiTabLookLarge", "hdmiTabLookFull", "hdmiTabLookDynamic"].into_iter().find(|k| k.ends_with(key)).unwrap(), &json!({})) {
                let mut b = bench(json!({"overallTheme":theme}));
                b.0.data.insert("inputs".into(), inputs(4));
                let mut cfg = json!({"hdmiTabSize":key.to_lowercase(),"hdmiTabDynamic":key == "Dynamic"});
                cfg[format!("hdmiTabLook{key}")] = json!(value);
                look(&mut b, g, cfg);
                assert_eq!(b.0.drawer.look, crate::marks::TabStyle::of(get(&b.0.data, "settings")), "{key} {value}");
                assert_eq!(value.is_empty(), b.0.drawer.look == crate::marks::TabStyle::Auto, "{key} {value}");
                b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.tab.is_some()).unwrap();
                b.0.drawer.dirty = true;
                b.0.frame(g, 1. / 60.);
                g.flush()
            }
        }
    }
    // A pulled plug takes its tab away; with the last one the tiles move up again.
    let mut b = bench(json!({}));
    b.0.data.insert("inputs".into(), inputs(2));
    look(&mut b, g, json!({}));
    let top = |b: &Bench| b.0.drawer.buttons.iter().find(|t| t.group == "grid").unwrap().q[1];
    let with = top(&b);
    b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.tab.is_some()).unwrap();
    answer(&mut b, g, "inputs", Ok(inputs(0)));
    assert!(top(&b) < with, "the tiles did not move up");
    assert!(b.0.drawer.at < b.0.drawer.buttons.len());
    look(&mut b, g, json!({"hdmiTabs":false}));
    println!("HDMI tabs: none to four, four sizes, three layouts and every look OK")
}
/// Every place of every page is on the screen, in nobody's way and reached with the arrows, and BACK leads out step by step.
fn menu(g: &mut Gpu) {
    let mut pages = 0;
    for layout in ["", "hybrid", "original"] {
        for (port, game) in [(Some(3), false), (Some(3), true), (Some(1), false), (None, false)] {
            for step in ["1", "", "5"] {
                let mut b = bench(json!({"hdmiMenuLayout":layout,"quickSize":step,"quickPins":["picture.sharpness","other.freesync","picture.gamma"],"hdmiTabSize":if step.is_empty() { "full" } else { "" },"hdmiTvInfo":step == "5"}));
                b.0.data.insert("inputs".into(), inputs(4));
                known(&mut b.0, 3, game);
                known(&mut b.0, 1, game);
                look(&mut b, g, json!({}));
                for page in std::iter::once(None).chain((0..PAGES.len()).map(Some)) {
                    b.0.menus.truncate(1);
                    b.0.show_hdmi(port);
                    if let Some(p) = page {
                        b.0.hdmi.page = Some(p);
                        b.0.hdmi.at.clear();
                        b.0.hdmi.lay(&b.0.data);
                    }
                    let what = format!("{layout} {port:?} {game} size {step} page {page:?}");
                    b.0.frame(g, 1. / 60.);
                    g.flush();
                    let s = &mut b.0;
                    assert!(!s.hdmi.cells.is_empty() && s.hdmi.cell().is_some(), "{what}: no focus at {:?}", s.hdmi.at);
                    let [x, y, w, h] = crate::gl::fitted([s.hdmi.scale, s.hdmi.corner()[0], s.hdmi.corner()[1]], s.hdmi.panel);
                    assert!(x >= 0. && y >= 0. && x + w <= 1920.5 && y + h <= 1080.5, "{what}: {:?}", [x, y, w, h]);
                    for (i, a) in s.hdmi.cells.iter().enumerate() {
                        assert!(!a.title.is_empty() || a.tab.is_some() || matches!(a.what, What::Arrow | What::Corner | What::Page(_)), "{what}: {} has no name", a.id);
                        for c in &s.hdmi.cells[i + 1..] {
                            assert_ne!(a.id, c.id, "{what}: twice");
                            let over = a.moves == c.moves && a.q[0] + 1. < c.q[0] + c.q[2] && c.q[0] + 1. < a.q[0] + a.q[2] && a.q[1] + 1. < c.q[1] + c.q[3] && c.q[1] + 1. < a.q[1] + a.q[3];
                            assert!(!over, "{what}: {} {:?} over {} {:?}", a.id, a.q, c.id, c.q)
                        }
                    }
                    // From the place with the focus the arrows reach every other one. A page of the rail opens as it gets the focus.
                    let ids: BTreeSet<String> = s.hdmi.cells.iter().map(|c| c.id.clone()).collect();
                    let mut seen = BTreeSet::from([s.hdmi.at.clone()]);
                    let mut open = vec![s.hdmi.at.clone()];
                    while let Some(id) = open.pop() {
                        for k in [Key::Up, Key::Down, Key::Left, Key::Right] {
                            s.hdmi.at = id.clone();
                            if let Some(to) = s.hdmi.neighbor(k) {
                                if seen.insert(to.clone()) {
                                    open.push(to)
                                }
                            }
                        }
                    }
                    assert_eq!(ids.difference(&seen).collect::<Vec<_>>(), Vec::<&String>::new(), "{what}: out of reach");
                    s.hdmi.lay(&s.data);
                    pages += 1
                }
            }
        }
    }
    // A press on the tab, a page, a list, and back again one by one.
    for layout in ["", "hybrid", "original"] {
        let mut b = bench(json!({"hdmiMenuLayout":layout}));
        b.0.data.insert("inputs".into(), inputs(4));
        known(&mut b.0, 3, false);
        look(&mut b, g, json!({}));
        b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == "port:com.webos.app.hdmi3").unwrap();
        b.0.press(Key::Ok);
        assert_eq!((b.0.menus.last().map(|m| m.kind), b.0.hdmi.port), (Some(Hdmi), Some(3)), "{layout}");
        b.0.hdmi_go(if layout.is_empty() { "page:picture" } else { "corner:pages" }.into());
        b.0.press(Key::Ok);
        assert_eq!(b.0.hdmi.page, Some(0), "{layout}");
        b.0.hdmi_go("picture.pictureMode".into());
        b.0.press(Key::Ok);
        assert_eq!(b.0.hdmi.list.as_deref(), Some("picture.pictureMode"), "{layout}");
        for (page, list, open) in [(Some(0), false, true), (None, false, true), (None, false, false)] {
            b.0.press(Key::Back);
            assert_eq!((b.0.hdmi.page, b.0.hdmi.list.is_some(), b.0.menus.last().is_some_and(|m| m.kind == Hdmi)), (page, list, open), "{layout}");
        }
        assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Quick), "{layout}: the tiles are under it");
        assert!(sent(&mut b).iter().all(|(url, _)| url != "/tv-settings"), "{layout}: looking wrote something")
    }
    println!("Menu of an input: {pages} pages in three layouts, every place reached, BACK step by step OK")
}
/// Values go out when the hand rests, once, with the place they belong to; both styles of the TV settings show the same one.
fn steps(g: &mut Gpu) {
    let mut b = bench(json!({"brightStep":"2"}));
    b.0.data.insert("inputs".into(), inputs(4));
    known(&mut b.0, 3, false);
    look(&mut b, g, json!({}));
    b.0.show_hdmi(Some(3));
    quiet(&mut b);
    b.0.hdmi_go("picture.backlight".into());
    b.0.press(Key::Right);
    assert_eq!(b.0.hdmi.cell().map(|c| c.item["value"].clone()), Some(json!(80)), "from the last time: no step starts there");
    answer(&mut b, g, "hdmi:quick:3", Ok(page("quick", 3, false)));
    quiet(&mut b);
    for _ in 0..3 {
        b.0.press(Key::Right);
    }
    assert_eq!(b.0.hdmi.cell().map(|c| c.item["value"].clone()), Some(json!(86)));
    assert!(sent(&mut b).is_empty(), "nothing goes out while the hand moves");
    std::thread::sleep(Duration::from_millis(170));
    b.0.update(g).unwrap();
    let out = sent(&mut b);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out.first().is_some_and(|(url, v)| url == "/tv-settings" && v["id"] == "picture.backlight" && v["value"] == 86 && v["at"]["place"]["input"] == "hdmi3" && v["at"]["mode"] == "cinema"), "{out:?}");
    // Three modes on: only the last one goes out, when the hand rests.
    b.0.hdmi_go("picture.pictureMode".into());
    for _ in 0..3 {
        b.0.press(Key::Right);
        std::thread::sleep(Duration::from_millis(160));
        b.0.update(g).unwrap();
    }
    assert!(sent(&mut b).is_empty(), "a mode on the way went out");
    std::thread::sleep(Duration::from_millis(420));
    b.0.update(g).unwrap();
    assert_eq!(sent(&mut b).len(), 1);
    // The TV goes over to a game while a value waits: it belonged to the film, and is not written into the game.
    answer(&mut b, g, "hdmi:quick:3", Ok(page("quick", 3, false)));
    quiet(&mut b);
    b.0.hdmi_go("picture.backlight".into());
    b.0.press(Key::Right);
    b.0.wait.insert("tvset-write".into());
    b.0.send_late();
    b.0.press(Key::Right);
    assert!(b.0.tv_waiting.len() == 1 && b.0.tv_late.len() == 1);
    answer(&mut b, g, "hdmi:quick:3", Ok(page("quick", 3, true)));
    assert!(b.0.tv_waiting.is_empty() && b.0.tv_late.is_empty());
    // The same when the service sees it first: everything that waits goes, and the pages are read again.
    quiet(&mut b);
    b.0.hdmi_go("picture.backlight".into());
    b.0.press(Key::Right);
    b.0.wait.insert("tvset-write".into());
    answer(&mut b, g, "tvset-write", Err("The picture changed meanwhile".into()));
    assert!(b.0.tv_late.is_empty() && b.0.tv_due.is_none() && b.0.wait.contains("hdmi:quick:3"));
    // A value that waits while the menu is left goes out with the place it was chosen for.
    answer(&mut b, g, "hdmi:quick:3", Ok(page("quick", 3, false)));
    quiet(&mut b);
    b.0.hdmi_go("picture.backlight".into());
    b.0.press(Key::Right);
    b.0.menus.clear();
    b.0.suspend();
    assert_eq!(sent(&mut b).iter().find(|v| v.0 == "/tv-settings").map(|v| (v.1["at"]["mode"].clone(), v.1["at"]["front"].clone())), Some((json!("cinema"), json!("com.webos.app.hdmi3"))));
    // Reset and copy: for the picture they were asked about, and with their own words.
    for (id, ask, body, reply, words) in [("copy", "act.copy", "copy", json!({"ok":true,"did":"copy","inputs":2}), "Copied to the other inputs"), ("mode", "act.reset", "reset", json!({"ok":true,"did":"reset"}), "This picture mode is as LG made it")] {
        look(&mut b, g, json!({}));
        b.0.show_hdmi(Some(3));
        b.0.hdmi.page = PAGES.iter().position(|p| p.0 == "calibration");
        b.0.hdmi.lay(&b.0.data);
        b.0.hdmi_go(ask.into());
        b.0.press(Key::Ok);
        assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Options(Section::Ask(id))));
        quiet(&mut b);
        b.0.press(Key::Right);
        b.0.press(Key::Ok);
        let out = sent(&mut b);
        assert!(out.iter().any(|v| v.0 == "/tv-settings" && v.1[body] == true && v.1["at"]["mode"] == "cinema" && v.1["at"]["place"]["input"] == "hdmi3"), "{out:?}");
        b.0.wait.insert("tvset-write".into());
        answer(&mut b, g, "tvset-write", Ok(reply));
        assert_eq!(b.0.notice.as_ref().map(|n| n.0.as_str()), Some(words))
    }
    // Quick Settings says what it changed, too, and waits for the brightness of a new mode.
    b.0.data.insert("picture".into(), json!({"front":"com.webos.app.hdmi3","raw":"cinema","backlight":40,"pictureMode":"cinema"}));
    quiet(&mut b);
    b.0.submit_picture(json!({"backlight":45}));
    assert_eq!(sent(&mut b).pop().map(|v| v.1), Some(json!({"backlight":45,"front":"com.webos.app.hdmi3","raw":"cinema"})));
    b.0.submit_picture(json!({"pictureMode":"eco"}));
    look(&mut b, g, json!({}));
    b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == "brightness").unwrap();
    quiet(&mut b);
    b.0.press(Key::Right);
    assert!(sent(&mut b).iter().all(|v| v.0 != "/picture"), "a step from the brightness of the mode before");
    println!("Values of the menu: one write when the hand rests, with its place OK")
}
/// The slider of the size: a press takes the arrows, another one or BACK gives them back.
fn size(g: &mut Gpu) {
    for id in ["sizeBar", "quickSize"] {
        let mut b = bench(json!({"ccGridShown":["pictureCycle","quickSize"],"ccFeatureButtonsManaged":true,"ccPixelButtonsManaged":true,"ccCastTilesManaged":true}));
        look(&mut b, g, json!({}));
        b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == id).unwrap();
        quiet(&mut b);
        b.0.press(Key::Left);
        assert!(sent(&mut b).iter().all(|v| v.1["quickSize"].is_null()), "{id}: moved without a press");
        for (leave, want) in [(Key::Ok, "3"), (Key::Back, "2")] {
            b.0.drawer.at = b.0.drawer.buttons.iter().position(|t| t.id == id).unwrap();
            b.0.press(Key::Ok);
            assert!(b.0.drawer.sizing, "{id}");
            b.0.press(Key::Left);
            b.0.press(Key::Down);
            assert_eq!(b.0.drawer.buttons[b.0.drawer.at].id, id, "the arrows belong to the slider");
            assert_eq!(get(&b.0.data, "settings")["quickSize"], want, "{id}");
            b.0.press(leave);
            assert!(!b.0.drawer.sizing && b.0.menus.last().is_some_and(|m| m.kind == Quick), "{id}: left it, and Quick Settings stays")
        }
    }
    println!("Size of Quick Settings on its slider and its tile OK")
}
/// The arrow at the top left: always, only in the menus of the inputs, or never.
fn arrow(g: &mut Gpu) {
    for (value, panel, menu) in [("", true, true), ("hdmi", false, true), ("off", false, false)] {
        let mut b = bench(json!({"quickArrow":value}));
        b.0.data.insert("inputs".into(), inputs(4));
        known(&mut b.0, 3, false);
        look(&mut b, g, json!({}));
        b.0.show(Options(Section::Wifi));
        b.0.frame(g, 1. / 60.);
        assert_eq!(b.0.hits.iter().any(|h| h.1 == Focus::Arrow), panel, "{value}: panel");
        b.0.menus.truncate(1);
        b.0.show_hdmi(Some(3));
        assert_eq!(b.0.hdmi.cells.iter().any(|c| c.what == What::Arrow), menu, "{value}: menu");
        if menu {
            let id = b.0.hdmi.cells.iter().find(|c| c.what == What::Arrow).unwrap().id.clone();
            b.0.hdmi_go(id);
            b.0.press(Key::Ok);
            assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Quick), "{value}: the arrow leads back")
        }
    }
    println!("Back arrow on, off and only in the menus of the inputs OK")
}
/// The picker has the order of Home until it gets its own (Launcher settings > HDMI inputs > Input picker > Order of the inputs).
fn picker(g: &mut Gpu) {
    let mut b = bench(json!({"pickerOff":true,"settingsRows":{"inputs":["hdmi3","hdmi1"]}}));
    b.0.data.insert("inputs".into(), inputs(4));
    let order = |b: &mut Bench, g: &mut Gpu| {
        b.0.menus.clear();
        b.0.closing = false;
        b.0.show(Inputs);
        b.0.frame(g, 1. / 60.);
        g.flush();
        b.0.menus[0].groups.iter().flat_map(|r| &r.items).filter_map(|t| if let Launch(id) = &t.action { id.strip_prefix("com.webos.app.hdmi").map(str::to_owned) } else { None }).collect::<String>()
    };
    let home = order(&mut b, g);
    b.0.menus.clear();
    b.0.show(Launcher);
    b.0.open_page("picker-order");
    let rows = |b: &Bench| b.0.menus[0].current().items.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(rows(&b), ["hdmi3", "hdmi1", "hdmi2", "hdmi4"]);
    quiet(&mut b);
    for k in [Key::Ok, Key::Down, Key::Down, Key::Ok] {
        b.0.press(k);
    }
    let out = sent(&mut b);
    assert_eq!(out.iter().find(|v| v.0 == "/settings").map(|v| v.1["settingsRows"]["picker-order"].clone()), Some(json!(["hdmi1", "hdmi2", "hdmi3", "hdmi4"])), "{out:?}");
    assert_eq!(get(&b.0.data, "settings")["settingsRows"]["inputs"], json!(["hdmi3", "hdmi1"]), "Home keeps its own");
    let own = order(&mut b, g);
    assert_ne!(home, own);
    assert!(own.find('2') < own.find('3'), "{own}");
    println!("The input picker has an order of its own OK")
}
/// A password is typed as it is on the keys, shown as dots, sent once and kept nowhere.
fn keyboard(g: &mut Gpu) {
    let mut b = bench(json!({}));
    b.0.data.insert("wifi".into(), json!({"enabled":true,"answered":true,"ssid":"One"}));
    b.0.data.insert("networks".into(), json!({"networks":[{"ssid":"Two","bars":2,"secure":true,"security":"psk"},{"ssid":"One","bars":3,"secure":true,"on":true,"profile":4}]}));
    b.0.show(Options(Section::Wifi));
    let at = b.0.menus[0].current().items.iter().position(|t| t.title == "Two").unwrap();
    b.0.menus[0].groups[0].at = at;
    b.0.press(Key::Ok);
    assert_eq!(b.0.menus.last().map(|m| m.kind), Some(Keyboard));
    assert_eq!(sent(&mut b).pop(), Some(("/bugs".to_owned(), json!({"secret":true}))), "no bug is recorded now");
    let tap = |b: &mut Bench, title: &str| {
        let row = &mut b.0.menus.last_mut().unwrap().groups[0];
        let Some(i) = row.items.iter().position(|t| t.title == title) else { panic!("no key {title}") };
        row.at = i;
        b.0.press(Key::Ok);
    };
    quiet(&mut b);
    for k in ["A", "B", "Done"] {
        tap(&mut b, k)
    }
    assert!(sent(&mut b).is_empty() && b.0.menus.last().is_some_and(|m| m.kind == Keyboard), "too short, and still open");
    for k in ["Caps", "C", "Caps", "D", "Space", "Symbols", "%", "\\", "Letters", "7", "Space"] {
        tap(&mut b, k)
    }
    b.0.frame(g, 1. / 60.);
    g.flush();
    tap(&mut b, "Show");
    b.0.frame(g, 1. / 60.);
    g.flush();
    tap(&mut b, "Done");
    let out = sent(&mut b);
    assert_eq!(out.iter().find(|v| v.0 == "/wifi/connect").map(|v| (v.1["ssid"].clone(), v.1["key"].clone())), Some((json!("Two"), json!("abCd %\\7 "))));
    assert!(out.iter().any(|v| v.1 == json!({"secret":false})));
    assert!(!format!("{:?}", b.0.data).contains("abCd"), "the password is still somewhere");
    // BACK out of the middle of one: nothing of it stays, and neither the letters nor the way to them are in what a bug says.
    b.0.menus.truncate(1);
    b.0.trail.clear();
    b.0.type_name(json!({"for":"wifi","ssid":"Attic"}));
    for k in ["Q", "W", "E"] {
        tap(&mut b, k);
        b.0.press(Key::Right)
    }
    let told = b.0.describe();
    assert!(b.0.trail.is_empty() && !told.to_string().contains("Attic") && told["menus"].as_array().unwrap().last().unwrap()["row"].is_null(), "{told}");
    b.0.press(Key::Back);
    b.0.update(g).unwrap();
    assert!(!format!("{:?}", b.0.data).contains("qwe") && !b.0.data.contains_key("keyboard-for"));
    // Out of sight in the middle of one, the same.
    b.0.type_name(json!({"for":"wifi","ssid":"Attic"}));
    tap(&mut b, "Q");
    b.0.suspend();
    assert!(!b.0.data.contains_key("name-draft") && !b.0.menus.iter().any(|m| m.kind == Keyboard));
    // A hidden network can be an open one.
    quiet(&mut b);
    b.0.menus.clear();
    b.0.show(Options(Section::Wifi));
    b.0.data.remove("wifi-joining");
    b.0.type_name(json!({"for":"wifi","ssid":"Attic","hidden":true}));
    tap(&mut b, "Done");
    assert_eq!(sent(&mut b).into_iter().find(|v| v.0 == "/wifi/connect").map(|v| v.1), Some(json!({"ssid":"Attic","hidden":true})));
    b.0.wait.insert("wifi-join".into());
    answer(&mut b, g, "wifi-join", Err("Could not connect. Check the password".into()));
    assert!(!b.0.data.contains_key("wifi-joining"));
    // An address has only numbers and dots, and has to be one.
    quiet(&mut b);
    b.0.type_name(json!({"for":"address","draft":"192.168.1"}));
    b.0.frame(g, 1. / 60.);
    tap(&mut b, "Done");
    assert!(sent(&mut b).is_empty());
    for k in [".", "3", "0", "Done"] {
        tap(&mut b, k)
    }
    assert_eq!(sent(&mut b).pop(), Some(("/wifi/address".to_owned(), json!({"fixed":true,"ip":"192.168.1.30"}))));
    println!("Keyboard for passwords, networks and addresses OK")
}
