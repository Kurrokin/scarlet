//! Isolated interaction checks. Excluded from the packaged application.
use super::*;
/// A layer over another one leaves nothing of an old frame on screen (the back buffer is not cleared).
fn check_layers(g: &mut Gpu, data: &Data) {
    for stack in [
        &[Recent, Quick][..],
        &[Launcher, Options(Section::Remote)],
        &[Launcher, Quick],
    ] {
        let (svc, _jobs, _replies) = Service::isolated();
        let mut s = Shell::with_data(svc, data.clone());
        s.intro = intro::Intro::Done;
        for &panel in stack {
            s.show(panel);
        }
        s.slide = 100.;
        for m in &mut s.menus {
            m.opened -= Duration::from_secs(1)
        }
        g.begin();
        g.rect([0., 0., 1920., 1080.], 0., [1., 0., 1., 1.]);
        g.flush();
        s.frame(g, 1. / 60.);
        g.flush();
        let [r, green, b, _] = crate::offscreen::private_pixel(2, 54);
        assert!(!(r > 200 && green < 60 && b > 200), "an old frame shows through");
    }
    println!("Layers over Recents and settings repaint the whole screen OK");
}
pub fn check_frames(g: &mut Gpu, mut data: Data) {
    let (svc, jobs, replies) = Service::isolated();
    let cards: Vec<_> = (1..14)
        .map(|id| json!({"key":format!("tv-{id}"),"title":{"english":"Card"}}))
        .collect();
    let lanes: Vec<_> = (1..5)
        .map(|i| json!({"title":format!("Line {i}"),"items":cards}))
        .collect();
    data.insert(
        "tv".into(),
        json!({"result":{"trending":cards,"rows":lanes}}),
    );
    data.insert(
        "anime".into(),
        json!({"result":{"trending":[{"anime_id":"title-one","title":{"english":"Title"}}]}}),
    );
    data.insert("settings".into(), json!({}));
    data.insert("update".into(), json!({"current":"2.6.10"}));
    data.insert("media".into(), json!({"configured":true,"region":"NO"}));
    let apps: Vec<_> = (0..14)
        .map(|i| json!({"id":format!("app-{i}"),"title":format!("Card {i}")}))
        .collect();
    let dock: Vec<_> = apps.iter().map(|a| a["id"].clone()).collect();
    data.insert("apps".into(), json!({"apps":apps,"dock":dock}));
    data.insert(
        "inputs".into(),
        json!({"inputs":[
            {"id":"com.webos.app.hdmi1","port":1,"shown":"ps5","connected":true},
            {"id":"com.webos.app.hdmi2","port":2,"shown":"pc","signalActive":false},
            {"id":"com.webos.app.hdmi3","port":3,"shown":"streamer"},
            {"id":"com.webos.app.hdmi4","port":4}
        ]}),
    );
    for p in [Apps, Walls, Tv, Anime] {
        assert_eq!(
            page_params(p)[if p.catalog() { "catalog" } else { "view" }],
            p.kind()
        );
    }
    panel::check(g, &data);
    check_layers(g, &data);
    let mut s = Shell::with_data(svc, data);
    intro::check(&mut s, g);
    let frame = |s: &mut Shell, g: &mut Gpu| {
        s.frame(g, 1. / 60.);
        g.flush();
    };
    for (theme, tint) in [("classic", "none"), ("glass", "classic"), ("glass", "blue")] {
        s.data.insert(
            "settings".into(),
            json!({"theme":theme,"glassTint":tint,"glassClear":"30","glassTintStrength":"strong"}),
        );
        s.go(Home);
        assert_eq!(s.rows[1].items.len(), 3);
        assert_eq!(s.rows[1].items[0].glyph, "ps5");
        assert!(s.rows[1].items[1].dot.is_some());
        s.begin_ok(false);
        assert!(s.held.is_some());
        assert!(!s.finish_ok(Some(true)));
        assert!(!s.finish_ok(None));
        s.press(Key::Right);
        assert!(!s.finish_ok(Some(false)));
        s.press(Key::Left);
        frame(&mut s, g);
        assert_eq!(g.liquid, theme == "glass");
        let alpha = match tint {
            "none" => 0.46 * 0.7,
            "classic" => 0.40 * 0.7,
            _ => 0.30 * 0.7,
        };
        assert!((g.shade - alpha).abs() < 1e-5);
        s.press(Key::Up);
        assert_eq!((s.at, s.rows[1].at), (1, 0));
        s.press(Key::Down);
        for _ in 0..13 {
            s.press(Key::Right);
        }
        for _ in 0..20 {
            frame(&mut s, g);
        }
        assert!(s.rows[2].scroll > 0.);
        s.press(Key::Up);
        assert_eq!((s.at, s.rows[1].at), (1, 2));
    }
    println!("Offscreen theme composition, HDMI alignment and dock navigation OK");
    // Every interaction below runs against the isolated command queue, never the TV service.
    s.go(Home);
    let dock = s.rows.len() - 1;
    s.rows[dock].at = 0;
    frame(&mut s, g);
    let hold = |s: &mut Shell| {
        s.begin_ok(false);
        s.held.as_mut().unwrap().start -= HOLD;
        assert!(s.finish_ok(None));
        assert!(s.context_menu.is_some());
        assert!(!s.finish_ok(Some(false)));
    };
    let reply = |s: &mut Shell, g: &mut Gpu, key: &str, v: Value| {
        replies.send(Reply::Data(key.into(), Ok(v))).unwrap();
        s.update(g).unwrap();
    };
    hold(&mut s);
    frame(&mut s, g);
    assert_eq!(s.hits.len(), 5);
    s.press(Key::Down);
    let anchor = s.context_menu.as_ref().unwrap().anchor;
    s.rebuild();
    let menu = s.context_menu.as_ref().unwrap();
    assert_eq!(menu.anchor, anchor);
    assert_eq!(menu.items[menu.at].action, MoveDock);
    s.press(Key::Ok);
    assert!(s.moving_dock);
    s.press(Key::Right);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.url, "/dock");
    let body = job.body.unwrap();
    assert_eq!(body["dock"][1], "app-0");
    reply(&mut s, g, "dock", json!({"ok":true}));
    frame(&mut s, g);
    s.press(Key::Up);
    hold(&mut s);
    s.press(Key::Down);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.url, "/inputs");
    assert_eq!(job.body.unwrap()["kind"], "ps5");
    let inputs = get(&s.data, "inputs").clone();
    reply(&mut s, g, "inputs", inputs);
    s.act(PickApps);
    frame(&mut s, g);
    assert!(s.rows[1].items[0].checked);
    s.press(Key::Ok);
    s.press(Key::Right);
    s.press(Key::Ok);
    assert!(!s.rows[1].items[0].checked && !s.rows[1].items[1].checked);
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["dock"]
            .as_array()
            .unwrap()
            .len(),
        13
    );
    reply(&mut s, g, "dock", json!({"ok":true}));
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["dock"]
            .as_array()
            .unwrap()
            .len(),
        12
    );
    reply(&mut s, g, "dock", json!({"ok":true}));
    s.press(Key::Back);
    s.go(Apps);
    hold(&mut s);
    s.press(Key::Up);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.url, "/settings");
    assert_eq!(job.body.unwrap()["hiddenLauncherApps"][0], "app-0");
    reply(
        &mut s,
        g,
        "settings",
        json!({"hiddenLauncherApps":["app-0"]}),
    );
    assert!(matches!(
        s.rows.last().unwrap().items.last().unwrap().action,
        HiddenApps
    ));
    s.at = s.rows.len() - 1;
    s.rows[s.at].at = s.rows[s.at].items.len() - 1;
    s.press(Key::Ok);
    s.press(Key::Ok);
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["hiddenLauncherApps"],
        json!([])
    );
    reply(&mut s, g, "settings", json!({}));
    s.data.insert("walls".into(),json!({"current":"a","list":[{"title":"A","category":"city","id":"a"},{"title":"B","category":"nature","id":"b","favorite":true}]}));
    s.go(Walls);
    frame(&mut s, g);
    s.press(Key::Right);
    s.press(Key::Ok);
    s.press(Key::Down);
    frame(&mut s, g);
    assert_eq!(s.rows[1].items.len(), 1);
    assert!(s.rows[1].items[0].favorite);
    hold(&mut s);
    frame(&mut s, g);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.url, "/wallpapers");
    assert_eq!(
        job.body.unwrap(),
        json!({"action":"favorite","id":"b","favorite":false})
    );
    reply(
        &mut s,
        g,
        "walls",
        json!({"current":"a","list":[{"title":"A","id":"a"}]}),
    );
    frame(&mut s, g);
    assert!(s.wall_control.is_some());
    assert!(jobs.try_recv().is_err());
    s.go(Home);
    let walls = json!({"current":"a","list":[{"title":"A","id":"a"}],"rotation":{"enabled":false,"minutes":30,"category":"all","random":false}});
    s.data.insert("walls".into(), walls.clone());
    s.go(Walls);
    s.wall_control = Some(7);
    s.press(Key::Ok);
    frame(&mut s, g);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Rotation));
    s.press(Key::Ok);
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["rotation"]["enabled"],
        true
    );
    s.press(Key::Down);
    s.press(Key::Ok);
    s.press(Key::Down);
    s.press(Key::Ok);
    reply(&mut s, g, "walls", walls.clone());
    let edit = jobs.try_recv().unwrap().body.unwrap();
    assert_eq!(edit["rotation"]["minutes"], 5);
    assert_eq!(edit["rotation"]["enabled"], true);
    let mut updated = walls;
    updated["rotation"] = edit["rotation"].clone();
    reply(&mut s, g, "walls", updated);
    assert_eq!(s.menus.last().unwrap().current().items[1].note, "5 minutes");
    s.go(Home);
    println!("Isolated dock edits, HDMI choices, hidden apps, gallery filters, rotation and favorites OK");
    s.experimental_menus = false;
    s.show(Inputs);
    assert_eq!(jobs.try_recv().unwrap().url, "/inputs");
    let list = json!({"inputs":[
        {"id":"com.webos.app.hdmi1","port":1,"connected":false},
        {"id":"com.webos.app.hdmi2","port":2,"deviceState":"off"},
        {"id":"com.webos.app.hdmi3","port":3,"shown":"pc","deviceState":"on"},
        {"id":"com.webos.app.hdmi4","port":4,"hidden":true,"deviceState":"on"}
    ]});
    reply(&mut s, g, "inputs", list.clone());
    for (theme, size, width) in [
        ("regular", "medium", 465.),
        ("glass", "small", 430.),
        ("glass", "medium", 510.),
        ("glass", "large", 650.),
    ] {
        s.data.insert(
            "settings".into(),
            json!({"inputPickerTheme":theme,"inputPickerSize":size}),
        );
        frame(&mut s, g);
        assert_eq!(s.hits.len(), 3);
        assert_eq!(s.hits[1].0[2], width - 50.);
    }
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(jobs.try_recv().unwrap().url, "/inputs");
    reply(&mut s, g, "inputs", list.clone());
    frame(&mut s, g);
    assert_eq!(s.hits.len(), 5);
    s.press(Key::Ok);
    let change = jobs.try_recv().unwrap();
    assert_eq!(
        change.body.unwrap(),
        json!({"id":"com.webos.app.hdmi1","hidden":true})
    );
    reply(&mut s, g, "inputs", list);
    s.press(Key::Back);
    s.press(Key::Inputs);
    assert!(s.closing);
    s.go(Home);
    s.press(Key::Back);
    assert_eq!(jobs.try_recv().unwrap().url, "/recent");
    reply(
        &mut s,
        g,
        "recent",
        json!({"recent":["com.webos.app.hdmi3","app-1","app-2","app-3","app-4","app-5","app-6","app-7"]}),
    );
    frame(&mut s, g);
    assert_eq!(s.menus.last().unwrap().current().items.len(), 7);
    assert_eq!(s.menus.last().unwrap().current().items[0].glyph, "pc");
    for _ in 0..6 {
        s.press(Key::Right)
    }
    frame(&mut s, g);
    assert!(s.menus.last().unwrap().scroll > 0.);
    s.press(Key::Up);
    s.press(Key::Ok);
    let close = jobs.try_recv().unwrap();
    assert_eq!(close.url, "/recent/close");
    assert_eq!(close.body.unwrap()["id"], "app-6");
    reply(&mut s, g, "recent", json!({"recent":["app-1"]}));
    s.press(Key::Up);
    s.press(Key::Ok);
    assert_eq!(jobs.try_recv().unwrap().url, "/recent/close-all");
    reply(&mut s, g, "recent", json!({"recent":[]}));
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(s.closing);
    s.go(Home);
    println!("Isolated picker sizes, HDMI availability, management, recents and close actions OK");
    s.page_at -= Duration::from_secs(1); // the page has finished coming in
    s.data.insert("settings".into(),json!({"ccOrder":{"round":["input","picture"],"grid":["wifi","pictureCycle"]},"ccGridWidths":{"wifi":"full"},"ccApps":["app-3"],"picturePresets":[{"id":"night","name":"Night","mode":"cinema","backlight":35},{"id":"day","name":"Day","mode":"cinema","backlight":70}]}));
    frame(&mut s, g);
    let closed = crate::offscreen::drawer_pixels();
    s.press(Key::Quick);
    let pending = jobs.try_iter().collect::<Vec<_>>();
    assert!(pending.iter().all(|j| j.body.is_none()));
    for job in pending {
        let value = match job.key.as_str() {
            "picture" => {
                json!({"modes":["cinema"],"pictureMode":"cinema","presetId":"night","backlight":35})
            }
            "status" => json!({"wifi":{"on":true,"ssid":"Test"}}),
            _ => json!({}),
        };
        reply(&mut s, g, &job.key, value);
    }
    frame(&mut s, g);
    assert!(g.drawer_valid && !s.drawer.dirty);
    s.slide = 100.;
    frame(&mut s, g);
    let open = crate::offscreen::drawer_pixels();
    assert!(
        open.as_chunks::<4>()
            .0
            .iter()
            .zip(closed.as_chunks::<4>().0.iter())
            .filter(|(a, b)| a[..3] != b[..3])
            .count()
            > 300
    );
    frame(&mut s, g);
    assert!(
        open == crate::offscreen::drawer_pixels(),
        "cached drawer pixels changed"
    );

    // Dim menus draws every colour at 30 %, the cached drawer once and not twice.
    s.data.get_mut("settings").unwrap()["uiLight"] = json!(30);
    frame(&mut s, g);
    for (a, b) in open.as_chunks::<4>().0.iter().zip(crate::offscreen::drawer_pixels().as_chunks::<4>().0) {
        assert!((0..3).all(|i| (3 * a[i] as i32 - 10 * b[i] as i32).abs() <= 30), "{a:?} {b:?}");
    }
    s.data.get_mut("settings").unwrap()["uiLight"] = json!(100);
    frame(&mut s, g);
    assert_eq!(s.drawer.buttons[s.drawer.at].id, "input");
    assert_eq!(s.drawer.buttons[2].id, "wifi");
    assert_eq!(s.drawer.buttons[2].q[2], 394.);
    assert_eq!(s.drawer.buttons[2].note, "Test");
    assert_eq!(s.drawer.buttons[3].note, "Night");
    s.press(Key::Right);
    assert_eq!(s.drawer.buttons[s.drawer.at].id, "picture");
    hold(&mut s);
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(s.drawer.moving);
    s.press(Key::Left);
    s.press(Key::Ok);
    let save = jobs.try_recv().unwrap();
    assert_eq!(save.url, "/settings");
    assert_eq!(save.body.unwrap()["ccOrder"]["round"][0], "picture");
    let settings = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", settings);
    s.drawer.at = 3;
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Picture));
    assert_eq!(jobs.try_recv().unwrap().url, "/picture");
    let picture = get(&s.data, "picture").clone();
    reply(&mut s, g, "picture", picture);
    frame(&mut s, g);
    hold(&mut s);
    frame(&mut s, g);
    assert_eq!(s.context_menu.as_ref().unwrap().items[0].title, "Rename");
    s.press(Key::Back);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Quick);
    let mode = jobs.try_recv().unwrap();
    assert_eq!(mode.url, "/picture");
    assert_eq!(
        mode.body.unwrap(),
        json!({"pictureMode":"cinema","presetId":"day","backlight":70})
    );
    s.drawer.at = s
        .drawer
        .buttons
        .iter()
        .position(|b| b.id == "brightness")
        .unwrap();
    s.press(Key::Right);
    s.press(Key::Right);
    reply(&mut s, g, "picture", json!({"backlight":70}));
    let latest = jobs.try_recv().unwrap();
    assert_eq!(latest.body.unwrap()["backlight"], 80);
    reply(&mut s, g, "picture", json!({"backlight":80}));
    frame(&mut s, g);
    s.press(Key::Quick);
    assert!(s.closing);
    frame(&mut s, g);
    if let Some(([x, y, w, h], _)) = s.hits.last().copied() {
        assert!(!s.pointer(x + w * 0.5, y + h * 0.5, true));
        assert!(s.closing);
        assert!(jobs.try_recv().is_err())
    }
    s.press(Key::Quick);
    assert!(!s.closing);
    for job in jobs.try_iter().collect::<Vec<_>>() {
        reply(&mut s, g, &job.key, json!({}))
    }
    for _ in 0..8 {
        frame(&mut s, g);
    }
    assert!(jobs.try_recv().is_err());
    s.go(Home);
    // A closed panel gives the focus mark back without waiting for a key.
    s.at = s.rows.len() - 1;
    s.show(Quick);
    for _ in 0..24 {
        frame(&mut s, g);
    }
    s.press(Key::Back);
    let mut frames = 0;
    while s.frame(g, 1. / 60.) && frames < 120 {
        frames += 1
    }
    let row = &s.rows[s.at];
    assert!(s.menus.is_empty() && row.zoom[row.at] > 0.);
    for job in jobs.try_iter().collect::<Vec<_>>() {
        reply(&mut s, g, &job.key, json!({}))
    }
    s.go(Home);
    println!("Native drawer cache, custom buttons, layout editing, picture presets, rapid changes and reversal OK");
    for design in ["classic", "tiles", "split", "sidebar"] {
        s.data.insert("settings".into(),json!({"settingsDesign":design,"settingsOrder":["streaming","appearance"],"tvSettingsOrder":["network"],"animeTab":"app"}));
        s.show(Launcher);
        frame(&mut s, g);
        let root = s.menus.last().unwrap();
        assert_eq!(root.groups.len(), 13);
        assert_eq!(root.current().key, "streaming");
        assert_eq!(root.current().items[1].note, "ReAnime app");
        s.begin_ok(false);
        s.held.as_mut().unwrap().start -= HOLD;
        s.finish_ok(None);
        s.press(Key::Down);
        frame(&mut s, g);
        assert!(s.menus.last().unwrap().reordering);
        s.press(Key::Back);
        assert_eq!(s.menus.last().unwrap().group, 0);
        s.press(Key::Ok);
        frame(&mut s, g);
        s.press(if design == "tiles" {
            Key::Right
        } else {
            Key::Down
        });
        s.press(Key::Ok);
        frame(&mut s, g);
        assert_eq!(s.menus.last().unwrap().kind, Options(Section::Pick("animeTab")));
        assert_eq!(s.menus.last().unwrap().current().at, 1, "starts on the current choice");
        s.press(Key::Up);
        s.press(Key::Ok);
        let save = jobs.try_recv().unwrap();
        assert_eq!(save.url, "/settings");
        assert_eq!(save.body.unwrap(), json!({"animeTab":"integrated"}));
        let mut next = get(&s.data, "settings").clone();
        next["animeTab"] = json!("integrated");
        reply(&mut s, g, "settings", next);
        assert_eq!(
            s.menus.last().unwrap().current().items[1].note,
            "Integrated · ReAnime"
        );
        s.show(Television);
        assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
        reply(&mut s, g, "tvset", json!({"pages":[],"changed":0}));
        frame(&mut s, g);
        assert_eq!(s.menus.last().unwrap().groups.len(), 11);
        assert_eq!(s.menus.last().unwrap().current().key, "network");
        s.press(Key::Ok);
        frame(&mut s, g);
        s.press(Key::Back);
        s.press(Key::Back);
        assert_eq!(s.menus.last().unwrap().kind, Launcher);
        s.go(Home);
    }
    // Blue Crimson: every part drawn in turn, and the keys of the parts that lie differently.
    let before = get(&s.data, "settings").clone();
    for (part, _) in CRIMSON {
        s.data.insert("settings".into(), json!({"crimson":{(part):true}}));
        for page in [Home, Tv, Anime, Pc] {
            s.page = page;
            s.rebuild();
            s.at = 0;
            frame(&mut s, g);
            for k in [Key::Down, Key::Right, Key::Down, Key::Left, Key::Up, Key::Up] {
                s.press(k);
                frame(&mut s, g)
            }
        }
        while jobs.try_recv().is_ok() {}
        s.wait.clear()
    }
    s.go(Home);
    s.data.insert("settings".into(), json!({"crimson":{"quick":true,"picker":true,"recents":true,"settings":true}}));
    s.show(Quick);
    frame(&mut s, g);
    assert!(s.drawer.deck && s.drawer.place()[0] == 96. && s.drawer.place()[1] > 500.);
    for b in &s.drawer.buttons {
        let [x, y, w, h] = b.q;
        assert!(x >= 0. && x + w <= 1728. && y >= 0. && y + h <= s.drawer.height, "{} leaves the deck", b.id);
        for other in &s.drawer.buttons {
            let [l, t, a, c] = other.q;
            assert!(b.id == other.id || x + w <= l || l + a <= x || y + h <= t || t + c <= y, "{} lies on {}", b.id, other.id)
        }
    }
    // Every button can be reached with the arrows.
    let mut seen = HashSet::from([s.drawer.at]);
    let mut open = vec![s.drawer.at];
    while let Some(at) = open.pop() {
        for k in [Key::Left, Key::Right, Key::Up, Key::Down] {
            s.drawer.at = at;
            let next = s.drawer.neighbor(k);
            if seen.insert(next) {
                open.push(next)
            }
        }
    }
    assert_eq!(seen.len(), s.drawer.buttons.len(), "a button of the deck cannot be reached");
    s.go(Home);
    s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi1","com.webos.app.hdmi2"]}));
    s.show(Recent);
    frame(&mut s, g);
    s.press(Key::Down);
    s.press(Key::Right);
    assert_eq!((s.menus[0].groups[0].at, s.recent_lane), (1, 1));
    s.press(Key::Up);
    assert_eq!((s.menus[0].groups[0].at, s.recent_lane), (0, 0));
    s.press(Key::Up);
    assert_eq!(s.recent_lane, 2);
    s.press(Key::Down);
    assert_eq!(s.recent_lane, 0);
    frame(&mut s, g);
    s.go(Home);
    s.show(Inputs);
    frame(&mut s, g);
    let n = s.menus[0].groups[0].items.len();
    s.menus[0].groups[0].at = 0;
    s.press(Key::Right);
    assert_eq!(s.menus[0].groups[0].at, 1.min(n - 1));
    s.press(Key::Left);
    assert_eq!(s.menus[0].groups[0].at, 0);
    s.go(Home);
    s.show(Launcher);
    frame(&mut s, g);
    s.press(Key::Right);
    assert!(!s.menus[0].side);
    for _ in 0..12 {
        s.press(Key::Down);
        frame(&mut s, g)
    }
    s.press(Key::Left);
    assert!(s.menus[0].side);
    s.go(Home);
    s.data.insert("settings".into(), before);
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    s.rebuild();
    // Home's glass is the same at rest and under the last frame of a full screen that leaves.
    s.data.insert("settings".into(), json!({"crimson":{"theme":true,"home":true}}));
    s.go(Home);
    for _ in 0..40 {
        s.frame(g, 0.05);
        g.flush()
    }
    // A place on the dock's glass, between two tiles and the edge of the screen.
    let dock = || (0..8).map(|n| crate::offscreen::private_pixel(2 + n, 6)).collect::<Vec<_>>();
    let rest = dock();
    s.show(Launcher);
    for _ in 0..40 {
        s.frame(g, 0.05);
        g.flush()
    }
    s.press(Key::Back);
    s.slide = 0.6;
    s.frame(g, 0.);
    g.flush();
    assert!(!s.menus.is_empty());
    for (a, b) in rest.iter().zip(dock()) {
        assert!((0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= 4), "{a:?} {b:?}")
    }
    s.frame(g, 1.);
    g.flush();
    s.data.insert("settings".into(), json!({"crimson":{"quick":true}}));
    // Bluetooth: the list, a search, and OK on a name.
    s.go(Home);
    s.show(Options(Section::Bluetooth));
    assert_eq!(jobs.try_recv().unwrap().url, "/bluetooth");
    frame(&mut s, g);
    let device = |state: &str, on: bool| json!({"on":true,"searching":false,"devices":[{"address":"aa:bb:cc:dd:ee:01","name":"Buds","kind":"audio","known":true,"connected":on,"busy":state}]});
    reply(&mut s, g, "bluetooth", device("", false));
    frame(&mut s, g);
    let row = &s.menus[0].groups[0];
    assert_eq!((row.items[0].title.as_str(), row.items[0].note.as_str()), ("Buds", "Not connected"));
    s.press(Key::Up);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!((job.url.as_str(), job.body), ("/bluetooth", Some(json!({"address":"aa:bb:cc:dd:ee:01"}))));
    reply(&mut s, g, "bluetooth", device("connecting", false));
    assert_eq!(s.menus[0].groups[0].items[0].note, "Connecting…");
    s.press(Key::Back);
    println!("Bluetooth list, connecting and Back OK");
    println!("Blue Crimson: every part alone, the deck, the cards, the list and the columns OK");
    println!("Both settings menus, four layouts, order cancellation and Anime choice OK");
    for (p, app) in [
        (Tv, "io.github.kurrokin.rewatched"),
        (Anime, "io.github.kurrokin.reanime"),
    ] {
        let key = format!("{}Tab", p.kind());
        s.data.get_mut("settings").unwrap()[&key] = json!("app");
        s.go(p);
        assert_eq!(jobs.try_recv().unwrap().body.unwrap()["id"], app);
        reply(&mut s, g, "launch", json!({"returnValue":true}));
        s.data.get_mut("settings").unwrap()[&key] = json!("integrated");
        s.go(p);
        assert_eq!(
            jobs.try_recv().unwrap().body.unwrap()["params"]["catalog"],
            p.kind()
        );
        reply(&mut s, g, "launch", json!({"returnValue":true}));
    }
    let saved_settings = get(&s.data, "settings").clone();
    let pc_items:Vec<_>=(1..=36).map(|key|json!({"key":key,"type":"movie","title":format!("Movie {key}"),"offset":key,"duration":100})).collect();
    for (theme, columns) in [
        ("cinema", 6),
        ("showcase", 7),
        ("native", 10),
        ("classic", 8),
        ("aurora", 8),
        ("fusion", 8),
    ] {
        s.data.insert("settings".into(),json!({"pcAppearance":"previous","pcTheme":theme,"plexLibs":{"order":["b"],"names":{"b":"Films"}}}));
        s.go(Home);
        let action = s.rows[0]
            .items
            .iter()
            .find(|t| t.title == "PC")
            .unwrap()
            .action
            .clone();
        s.act(action);
        let query = jobs.try_recv().unwrap();
        assert_eq!(query.url, "/plex/sections");
        reply(
            &mut s,
            g,
            &query.key,
            json!({"sections":[{"title":"TV","key":"a"},{"title":"Library","key":"b"}]}),
        );
        assert_eq!(s.rows[1].items[0].title, "Films");
        let list = jobs.try_recv().unwrap();
        assert!(list.url.contains("section=b&start=0&size=48"));
        reply(&mut s, g, &list.key, json!({"items":pc_items,"total":39}));
        assert_eq!(s.rows[2].items.len(), columns);
        s.press(if theme == "cinema" {
            Key::Right
        } else {
            Key::Down
        });
        assert_eq!(s.at, 2);
        frame(&mut s, g);
        s.press(Key::Ok);
        let stale = jobs.try_recv().unwrap();
        assert!(stale.url.starts_with("/plex/native?key=1"));
        s.press(Key::Right);
        s.press(Key::Left);
        reply(&mut s, g, &stale.key, json!({"plex":{"ratingKey":"1"}}));
        s.press(Key::Right);
        assert!(jobs.try_recv().is_err());
        s.press(Key::Ok);
        let pc_link = jobs.try_recv().unwrap();
        reply(
            &mut s,
            g,
            &pc_link.key,
            json!({"plex":{"ratingKey":"2"},"aurora":{"returnOnStop":true}}),
        );
        let launch = jobs.try_recv().unwrap().body.unwrap();
        assert_eq!(launch["id"], "com.aurora.pcplayer");
        assert_eq!(launch["returnToPc"], true);
        reply(&mut s, g, "launch", json!({"returnValue":true}));
        for _ in 0..10 {
            s.press(Key::Down)
        }
        frame(&mut s, g);
        assert!(s.pc.scroll > 0.);
        s.act(MorePc);
        let more = jobs.try_recv().unwrap();
        assert!(more.url.contains("start=36"));
        reply(
            &mut s,
            g,
            &more.key,
            json!({"items":[{"type":"torrentShow","key":"group/1","title":"Show"}],"total":37}),
        );
        s.act(PcSeries("group/1".into(), "Show".into()));
        let canceled = jobs.try_recv().unwrap();
        s.suspend();
        reply(&mut s, g, &canceled.key, json!({"items":[]}));
        assert!(s.menus.is_empty());
        s.act(PcSeries("group/1".into(), "Show".into()));
        let series = jobs.try_recv().unwrap();
        assert!(series.url.ends_with("group=group%2F1"));
        reply(
            &mut s,
            g,
            &series.key,
            json!({"next":1,"items":[{"key":"10","title":"One"},{"key":"11","title":"Two"}]}),
        );
        frame(&mut s, g);
        s.press(Key::Ok);
        let ep = jobs.try_recv().unwrap();
        reply(
            &mut s,
            g,
            &ep.key,
            json!({"plex":{"ratingKey":"10"},"aurora":{"returnOnStop":true}}),
        );
        assert_eq!(
            jobs.try_recv().unwrap().body.unwrap()["params"]["aurora"]["next"],
            json!(["11"])
        );
        reply(&mut s, g, "launch", json!({"returnValue":true}));
        s.press(Key::Back);
        for _ in 0..30 {
            if !s.closing {
                break;
            }
            frame(&mut s, g);
        }
        assert!(s.menus.is_empty());
        s.press(Key::Back);
        assert_eq!(s.page, Home);
    }
    s.data.insert("settings".into(), saved_settings);
    println!("All six PC layouts, saved ordering, scroll, playback cancellation, pagination and episode queue OK");
    for (page, setting) in [(Tv, "scarletTvGrid"), (Anime, "scarletAnimeGrid")] {
        s.data.get_mut("settings").unwrap()[setting] = json!(true);
        s.go(page);
        assert_eq!(s.page, page);
        assert!(jobs.try_recv().is_err());
        s.go(Home);
        s.data.get_mut("settings").unwrap()[setting] = json!(false);
    }
    for path in ["missing-a", "missing-b"] {
        replies.send(Reply::Image(path.into(), None)).unwrap();
    }
    for expected in [true, true, false] {
        s.update(g).unwrap();
        assert_eq!(s.drain_replies, expected);
    }
    s.experimental_menus = true;
    for panel in [Quick, Inputs, Launcher, Television, Recent, Episodes] {
        s.menus = vec![Menu::new(&s.data, panel)];
        s.refresh_drawer();
        s.slide = 65.;
        frame(&mut s, g);
        s.press(Key::Down);
        frame(&mut s, g);
    }
    s.go(Apps);
    frame(&mut s, g);
    s.go(Anime);
    frame(&mut s, g);
    assert_eq!(s.rows[0].items[2].title, "Discover");
    s.press(Key::Green);
    assert!(!s.pointer_awake(111., 55., false));
    assert!(s.pointer_awake(111., 55., true));
    s.press(Key::Up);
    s.press(Key::Right);
    s.press(Key::Ok);
    let discovery = jobs.try_recv().unwrap();
    assert_eq!(discovery.body.unwrap()["kind"], "search");
    s.press(Key::Right);
    s.press(Key::Ok);
    for _ in 0..6 {
        s.act(Browse("Discover"));
        s.act(Browse("Schedule"));
    }
    assert!(jobs.try_recv().is_err());
    reply(
        &mut s,
        g,
        &discovery.key,
        json!({"result":{"results":cards}}),
    );
    assert_eq!(s.rows.len(), 1);
    let schedule = jobs.try_recv().unwrap();
    assert_eq!(schedule.body.unwrap()["kind"], "schedule");
    assert!(jobs.try_recv().is_err());
    reply(
        &mut s,
        g,
        &schedule.key,
        json!({"result":{"items":[{"anime_id":"id-a","title":{"english":"A"},"slot":"Today"}]}}),
    );
    frame(&mut s, g);
    assert_eq!(s.rows[1].items[0].note, "Today");
    s.press(Key::Back);
    s.act(Browse("Discover"));
    let first = jobs.try_recv().unwrap();
    reply(
        &mut s,
        g,
        &first.key,
        json!({"result":{"results":cards,"total":38}}),
    );
    assert_eq!(s.rows[1].items.len(), 7);
    s.press(Key::Right);
    s.rebuild();
    assert_eq!(s.rows[1].at, 1);
    s.press(Key::Down);
    assert_eq!(s.rows[2].at, 1);
    s.show(Options(Section::Filters));
    assert_eq!(s.menus.last().unwrap().current().items.len(), 8);
    s.press(Key::Ok);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().current().items[0].note, "Action");
    s.act(ApplyFilters(false));
    let filtered = jobs.try_recv().unwrap();
    let body = filtered.body.unwrap();
    assert_eq!(body["genre"], "Action");
    assert_eq!(body["offset"], 0);
    reply(
        &mut s,
        g,
        &filtered.key,
        json!({"result":{"results":cards,"total":38}}),
    );
    s.act(Browse("Next"));
    let next = jobs.try_recv().unwrap();
    let next_query = next.body.unwrap();
    assert_eq!(next_query["genre"], "Action");
    assert_eq!(next_query["offset"], 13);
    reply(
        &mut s,
        g,
        &next.key,
        json!({"result":{"results":cards,"total":38}}),
    );
    s.act(Browse("Discover"));
    let route = jobs.try_recv().unwrap();
    assert_eq!(
        route.body.unwrap()["params"],
        json!({"catalog":"anime","section":"Discover","returnToScarlet":true})
    );
    reply(&mut s, g, "launch", json!({"returnValue":true}));
    s.go(Tv);
    assert_eq!(s.rows[0].items[2].title, "Movies");
    for name in ["Movies", "Shows"] {
        s.act(Browse(name));
        let query = jobs.try_recv().unwrap();
        let body = query.body.unwrap();
        assert!(body.get("genre").is_none());
        assert_eq!(body["kind"], name.to_lowercase());
        reply(&mut s, g, &query.key, json!({"result":{"results":cards}}));
        frame(&mut s, g);
        assert_eq!(s.rows[2].items.len(), 6);
        s.press(Key::Back);
        assert_eq!(s.page, Tv);
    }
    if s.rows[1].key == "featured" {
        s.press(Key::Down);
    }
    let first_shelf = s.at;
    for _ in 0..8 {
        s.press(Key::Right)
    }
    frame(&mut s, g);
    assert!(s.rows[first_shelf].scroll > 0.);
    s.press(Key::Down);
    s.press(Key::Down);
    frame(&mut s, g);
    assert!(s.vertical > 0.);
    s.press(Key::Up);
    s.press(Key::Up);
    s.press(Key::Left);
    assert_eq!(s.rows[first_shelf].at, 7);
    s.press(Key::Back);
    assert_eq!(s.page, Home);
    frame(&mut s, g);
    assert!(s.wait.is_empty());
    println!("Offscreen Home, Apps, menus and two-axis scrolling OK");
    s.data.insert("settings".into(),json!({"ccShown":["input"],"ccGridShown":["wifi"],"activeProfile":"a",
        "profiles":{"list":[{"id":"a","name":"A"},{"id":"b","name":"B","theme":"classic","dock":["app-3","deleted"]}]}}));
    let confirm = |s: &mut Shell, g: &mut Gpu| {
        let save = jobs.try_recv().unwrap();
        assert_eq!(save.url, "/settings");
        let stored = get(&s.data, "settings").clone();
        reply(s, g, "settings", stored);
        save.body.unwrap()
    };
    s.show(Launcher);
    for page in [
        Section::Tabs,
        Section::Grid,
        Section::Buttons,
        Section::Hidden,
        Section::Zones("clockZone"),
        Section::Zones("ccClockZone"),
        Section::Profiles,
    ] {
        s.show(Options(page));
        frame(&mut s, g);
        assert!(!s.hits.is_empty());
        s.press(Key::Back);
    }
    s.show(Options(Section::Tabs));
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(confirm(&mut s, g)["headerHidden"], json!(["tv"]));
    assert!(!s.rows[0].items.iter().any(|t| t.title == "TV"));
    s.press(Key::Back);
    s.show(Options(Section::Grid));
    s.press(Key::Down);
    s.press(Key::Ok);
    let patch = confirm(&mut s, g);
    assert_eq!(patch["ccGridShown"], json!(["pixelCleaningBig"]));
    for id in ["input", "uiDim", "pixelCleaning", "miracast"] {
        assert!(crate::model::list(&patch["ccShown"])
            .iter()
            .any(|v| v == id));
    }
    s.press(Key::Back);
    s.show(Options(Section::Buttons));
    let n = s.menus.last().unwrap().current().items.len();
    for _ in 1..n {
        s.press(Key::Down)
    }
    frame(&mut s, g);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::AddApp));
    s.press(Key::Ok);
    assert_eq!(confirm(&mut s, g)["ccApps"], json!(["app-0"]));
    s.press(Key::Up);
    s.press(Key::Ok);
    assert_eq!(confirm(&mut s, g)["ccApps"], json!([]));
    s.press(Key::Back);
    s.show(Options(Section::Profiles));
    s.press(Key::Right);
    s.begin_ok(false);
    s.held.as_mut().unwrap().start -= HOLD;
    assert!(s.finish_ok(None));
    // Native profile editor: Aurora's popup, keyboard, picture dialog and question. No hand-off to Aurora.
    assert!(jobs.try_recv().is_err(), "the profile editor is native");
    let person = s.context_menu.as_ref().unwrap();
    assert_eq!(person.title, "B");
    assert_eq!(person.items[0].title, "Change name");
    assert_eq!(person.items[2].title, "Delete profile", "B is not the active profile");
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(s.context_menu.is_none());
    assert_eq!(s.menus.last().unwrap().kind, Keyboard);
    assert_eq!(s.menus.last().unwrap().current().title, "Profile name");
    assert_eq!(s.menus.last().unwrap().current().items[39].title, "Done");
    assert_eq!(get(&s.data, "name-draft"), "B");
    let type_keys = |s: &mut Shell, keys: &[usize]| {
        for &key in keys {
            s.menus.last_mut().unwrap().groups[0].at = key;
            s.press(Key::Ok);
        }
    };
    // Scarlet has its own name and version; the panel over HDMI is Aurora's while Aurora is Home.
    assert!(include_str!("../appinfo.json").contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION"))));
    let version = |d: &Data| {
        let rows = crate::settings::pages(d, Launcher);
        let row = rows.into_iter().find(|r| r.key == "system").unwrap();
        (row.items[0].title.clone(), row.items.last().map(|t| (t.title.clone(), t.note.clone())).unwrap())
    };
    let mut d = Data::new();
    d.insert("update".into(), json!({"current":"2.7.2"}));
    d.insert("settings".into(), json!({"scarletHome":true}));
    assert_eq!(version(&d), ("Start on Scarlet at power-on".into(), ("Scarlet version".into(), env!("CARGO_PKG_VERSION").into())));
    d.insert("as-panel".into(), json!(true));
    assert_eq!(version(&d).1 .0, "Scarlet version");
    d.insert("settings".into(), json!({"scarletHome":false}));
    assert_eq!(version(&d), ("Start on Aurora at power-on".into(), ("Aurora version".into(), "2.7.2".into())));
    assert!(crate::settings::meta("Scarlet version")[0] == "Updates" && crate::settings::meta("Start on Scarlet at power-on")[1].starts_with("Scarlet"));
    type_keys(&mut s, &[38, 39]);
    assert_eq!(s.notice.as_ref().unwrap().0, "Type a name first");
    type_keys(&mut s, &[25, 4, 1, 17, 0, 36, 1, 4, 4]);
    assert_eq!(get(&s.data, "name-draft"), "Zebra Bee", "the field shows what is saved");
    type_keys(&mut s, &[0; 12]);
    assert_eq!(strv(get(&s.data, "name-draft")).len(), 16);
    // Caps: capitals stay on, and Up from the first row reaches the key.
    type_keys(&mut s, &[38, 9]);
    s.press(Key::Up);
    s.press(Key::Up);
    s.press(Key::Right);
    assert_eq!(s.menus.last().unwrap().current().at, 40);
    s.press(Key::Ok);
    s.press(Key::Down);
    assert_eq!(s.menus.last().unwrap().current().at, 9);
    frame(&mut s, g);
    // A reply that rebuilds the menus leaves Caps on.
    let data = std::mem::take(&mut s.data);
    s.menus.last_mut().unwrap().refresh(&data);
    s.data = data;
    type_keys(&mut s, &[19, 21, 40, 0]);
    assert_eq!(get(&s.data, "name-draft"), "JTVa");
    frame(&mut s, g);
    type_keys(&mut s, &[38, 25, 4, 1, 17, 0, 36, 1, 4, 4]);
    type_keys(&mut s, &[0; 12]);
    type_keys(&mut s, &[37; 7]);
    assert!(get(&s.data, "query").is_null(), "the search text is untouched");
    type_keys(&mut s, &[39]);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Profiles));
    let renamed = confirm(&mut s, g);
    assert_eq!(renamed["profiles"]["list"][1]["name"], "Zebra Bee");
    assert_eq!(renamed["profiles"]["list"][1]["dock"], json!(["app-3", "deleted"]));
    s.show(Options(Section::PersonPicture(1)));
    assert_eq!(s.menus.last().unwrap().current().items.len(), 15);
    frame(&mut s, g);
    assert_eq!(s.hits.len(), 16, "only the dialog can be pressed");
    let at = |s: &Shell| s.menus.last().unwrap().current().at;
    for (key, want) in [
        (Key::Left, 0),
        (Key::Right, 1),
        (Key::Right, 2),
        (Key::Down, 10),
        (Key::Up, 2),
        (Key::Down, 10),
        (Key::Left, 9),
        (Key::Left, 9),
        (Key::Up, 1),
        (Key::Right, 2),
        (Key::Right, 3),
    ] {
        s.press(key);
        assert_eq!(at(&s), want);
    }
    s.menus.last_mut().unwrap().groups[0].at = 8;
    s.press(Key::Right);
    assert_eq!(at(&s), 8, "the end of the first row");
    s.menus.last_mut().unwrap().groups[0].at = 3;
    s.press(Key::Ok);
    assert_eq!(confirm(&mut s, g)["profiles"]["list"][1]["face"], "🐼");
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Profiles), "a pick closes the dialog");
    frame(&mut s, g);
    assert!(s.leaving.is_some());
    s.show(Options(Section::PersonDelete(1)));
    assert_eq!(at(&s), 0, "Cancel first");
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Profiles));
    s.act(DeleteProfile("a".into()));
    assert!(jobs.try_recv().is_err(), "the active profile is never deleted");
    s.act(Type(json!({"for":"profile"})));
    assert_eq!(s.menus.last().unwrap().current().title, "New profile name");
    s.back();
    // A search keyboard afterwards is a search keyboard.
    s.show(Keyboard);
    assert_eq!(s.menus.last().unwrap().current().title, "Search");
    s.act(Type(json!({"for":"weather"})));
    assert_eq!(s.menus.iter().filter(|m| m.kind == Keyboard).count(), 1);
    type_keys(&mut s, &[14, 18, 11, 14, 36, 0, 39]);
    let place = jobs.try_recv().unwrap();
    assert_eq!(place.key, "place");
    assert!(place.url.ends_with("&name=Oslo%20A"));
    reply(
        &mut s,
        g,
        "place",
        json!({"results":[{"name":"Oslo","latitude":59.912731,"longitude":10.74609,"country":"Norway"}]}),
    );
    assert_eq!(
        confirm(&mut s, g)["weather"],
        json!({"city":"Oslo","lat":59.9127,"lon":10.7461})
    );
    while jobs.try_recv().is_ok() {}
    s.wait.remove("weather");
    s.data.get_mut("settings").unwrap().as_object_mut().unwrap().remove("weather");
    s.weather = Default::default();
    s.show(Options(Section::Ask("restart")));
    s.press(Key::Right);
    s.press(Key::Ok);
    assert_eq!(jobs.try_recv().unwrap().url, "/reboot");
    reply(&mut s, g, "cmd", json!({"ok":true}));
    s.act(Save("scarletHome", json!(false)));
    let swap = jobs.try_recv().unwrap();
    assert_eq!((swap.url.as_str(), swap.body.unwrap()), ("/scarlet/home", json!({"on":false})));
    s.act(Save("scarletHome", json!(false)));
    assert!(jobs.try_recv().is_err(), "one switch at a time");
    let kept = get(&s.data, "settings").clone();
    reply(&mut s, g, "scarlet-home", json!({"ok":true,"settings":kept}));
    assert!(!s.data.contains_key("home-switching"));
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Profiles));
    s.menus.last_mut().unwrap().groups[0].at = 1;
    let dock = get(&s.data, "apps")["dock"].clone();
    s.press(Key::Ok);
    let change = confirm(&mut s, g);
    assert_eq!(change["theme"], "classic");
    assert_eq!(change["profiles"]["list"][0]["dock"], dock);
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["dock"],
        json!(["app-3"])
    );
    reply(&mut s, g, "dock", json!({"ok":true}));
    s.go(Home);
    println!(
        "Header tabs, Quick Settings visibility, app shortcuts and per-profile dock and theme OK"
    );
    // Native privacy (Glasshouse): status on opening, an instant change confirmed by the TV, one change at a time,
    // sub pages without another status read, and a failed read that offers Retry.
    while jobs.try_recv().is_ok() {}
    s.show(Options(Section::Privacy("main")));
    assert_eq!(jobs.try_recv().unwrap().url, "/privacy");
    assert_eq!(s.menus.last().unwrap().current().items[0].title, "Loading…");
    reply(
        &mut s,
        g,
        "privacy",
        json!({"adblock":{"mode":"ads","names":120},"acr":{"on":false},"limitTracking":true,
            "lgSettings":[{"id":"homePromotion","section":"promotions","title":"Sponsored tiles on Home","on":true}],
            "consent":{"rows":[]},"services":[{"id":"sportsalarm","title":"LG Sports alerts","present":true,"disabled":false}],
            "removable":[],"lgChannelsBlocked":false}),
    );
    let main = s.menus.last().unwrap().current();
    assert_eq!(main.items[0].note, "On · 120 servers");
    assert_eq!(main.items[3].note, "1 of 1 showing");
    assert_eq!(main.items[6].note, "0 of 1 held down");
    s.act(Show(Options(Section::Privacy("promotions"))));
    assert!(jobs.try_recv().is_err(), "a sub page uses the status it just got");
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().current().items[0].note, "Hidden");
    let change = jobs.try_recv().unwrap();
    assert_eq!(change.url, "/privacy");
    assert_eq!(
        change.body.unwrap(),
        json!({"action":"lgSetting","id":"homePromotion","on":false})
    );
    s.press(Key::Ok);
    assert!(jobs.try_recv().is_err(), "a second change waits for the first");
    assert_eq!(s.menus.last().unwrap().current().items[0].note, "Showing", "and is drawn at once");
    reply(&mut s, g, "privacy-act", json!({"ok":true}));
    assert_eq!(jobs.try_recv().unwrap().body.unwrap()["on"], true);
    reply(&mut s, g, "privacy-act", json!({"ok":true}));
    assert_eq!(jobs.try_recv().unwrap().url, "/privacy");
    replies
        .send(Reply::Data("privacy".into(), Err("Service unavailable (0/28)".into())))
        .unwrap();
    s.update(g).unwrap();
    assert_eq!(
        s.menus.last().unwrap().current().items[0].title,
        "Sponsored tiles on Home",
        "a failed read keeps the loaded page"
    );
    s.data.remove("privacy");
    s.privacy_status();
    assert_eq!(jobs.try_recv().unwrap().url, "/privacy");
    replies
        .send(Reply::Data("privacy".into(), Err("Service unavailable (0/7)".into())))
        .unwrap();
    s.update(g).unwrap();
    assert_eq!(
        s.menus.last().unwrap().current().items[0].title,
        "Privacy needs the Aurora backend"
    );
    s.press(Key::Ok);
    assert_eq!(jobs.try_recv().unwrap().url, "/privacy");
    reply(&mut s, g, "privacy", json!({"adblock":{"mode":"off"},"acr":{"on":false}}));
    assert_eq!(s.menus.last().unwrap().current().items[0].title, "This TV has none of these settings");
    frame(&mut s, g);
    s.go(Home);
    assert!(s.wait.is_empty());
    println!("Native privacy pages, instant changes and Retry OK");
    clock::check();
    assert_eq!(
        crate::settings::choices("ccClockZone", &Value::Null).len(),
        22
    );
    s.act(Save("clockTemp", json!(true)));
    s.act(Save("clockZone", json!("UTC")));
    s.act(Save("ccClockZone", json!("Asia/Kolkata")));
    s.act(Save("clockZone", json!("Europe/Berlin")));
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap(),
        json!({"clockTemp":true})
    );
    assert!(jobs.try_recv().is_err());
    reply(&mut s, g, "settings", json!({"clockTemp":true}));
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap(),
        json!({"ccClockZone":"Asia/Kolkata","clockZone":"Europe/Berlin"})
    );
    let cfg = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", cfg);
    assert!(s.clock.home.starts_with("BER "));
    assert!(s.clock.quick.starts_with("Delhi "));
    reply(&mut s, g, "config", json!({"weather":{"lat":1,"lon":2}}));
    assert_eq!(jobs.try_recv().unwrap().key, "weather");
    reply(&mut s, g, "config", json!({"weather":{"lat":3,"lon":4}}));
    reply(
        &mut s,
        g,
        "weather",
        json!({"current":{"temperature_2m":12.5}}),
    );
    assert!(s.clock.temp.is_empty());
    assert!(jobs
        .try_recv()
        .unwrap()
        .url
        .contains("latitude=3&longitude=4"));
    reply(
        &mut s,
        g,
        "weather",
        json!({"current":{"temperature_2m":-2.5,"weather_code":61,"is_day":0}}),
    );
    assert_eq!(s.clock.icon, "rain");
    assert_eq!(s.clock.temp, "-2°");
    assert_eq!(s.clock.quick_temp, "-2°C");
    frame(&mut s, g);
    assert!(jobs.try_recv().is_err() && s.wait.is_empty());
    println!("Sequential settings, dual clocks, seasonal offsets and weather refresh OK");
    s.show(Launcher);
    s.show(Options(Section::Volume));
    assert_eq!(jobs.try_recv().unwrap().url, "/volume");
    reply(&mut s, g, "volume", json!({"volume":35}));
    for key in [Key::Right, Key::Right, Key::Left] {
        s.press(key)
    }
    frame(&mut s, g);
    assert!(jobs.try_recv().is_err());
    s.volume_due = Some(Instant::now());
    s.update(g).unwrap();
    assert_eq!(jobs.try_recv().unwrap().body.unwrap(), json!({"volume":37}));
    reply(&mut s, g, "volume", json!({"volume":37}));
    s.press(Key::Back);
    s.show(Options(Section::Sleep));
    assert_eq!(jobs.try_recv().unwrap().url, "/sleep");
    s.wheel.hour = 0;
    s.press(Key::Up);
    assert_eq!(s.wheel.hour, 23);
    reply(&mut s, g, "sleep", json!({"minutesLeft":10}));
    assert_eq!(s.wheel.hour, 23);
    s.press(Key::Right);
    s.wheel.minute = 55;
    s.press(Key::Down);
    assert_eq!(s.wheel.minute, 0);
    frame(&mut s, g);
    s.press(Key::Right);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Power));
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(jobs.try_recv().is_err());
    s.press(Key::Left);
    s.press(Key::Ok);
    let sleep = jobs.try_recv().unwrap();
    assert_eq!(sleep.url, "/sleep");
    assert!((1..=1440).contains(&sleep.body.unwrap()["minutes"].as_i64().unwrap()));
    reply(&mut s, g, "sleep-set", json!({"minutesLeft":5}));
    s.show(Options(Section::Saver));
    frame(&mut s, g);
    s.press(Key::Down);
    s.press(Key::Ok);
    s.press(Key::Back);
    assert_eq!(confirm(&mut s, g)["fwSpeed"], "calm");
    assert!(jobs.try_recv().is_err());
    s.go(Home);
    println!(
        "Coalesced volume, sleep wheel, power confirmation cancellation and speed selection OK"
    );
    for name in ["off", "calm", "slow", "normal", "lively"] {
        let token = "1234567890abcdef";
        s.start_saver(&json!({"token":token,"speed":name}));
        let job = jobs.try_recv().unwrap();
        assert_eq!(job.url, "/screensaver");
        assert!(!s.sleeping());
        reply(&mut s, g, &job.key, json!({"accepted":true}));
        assert!(s.sleeping());
        // The page goes dark first, then the fireworks have the screen.
        assert!(s.frame(g, 1. / 60.));
        s.sky.as_mut().unwrap().since = Some(Instant::now() - Duration::from_secs(1));
        assert_eq!(s.frame(g, 1. / 60.), name != "off");
        if name == "off" {
            assert!(crate::offscreen::drawer_pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[..3] == [0, 0, 0]))
        }
        if name == "normal" {
            for _ in 0..24 {
                s.frame(g, 0.034);
            }
        }
        assert!(s.stop_saver());
        assert!(!s.sleeping());
        assert_eq!(jobs.try_recv().unwrap().body.unwrap()["showing"], false);
        reply(&mut s, g, "saver-stop", json!({"ok":true}));
    }
    s.start_saver(&json!({"token":"1234567890abcdef"}));
    let stale = jobs.try_recv().unwrap();
    assert!(s.stop_saver());
    jobs.try_recv().unwrap();
    reply(&mut s, g, &stale.key, json!({"accepted":true}));
    assert!(!s.sleeping());
    s.go(Home);
    s.show(Launcher);
    s.show(Options(Section::Remote));
    let read = jobs.try_recv().unwrap();
    assert_eq!(read.url, "/remote");
    assert!(read.body.is_none());
    let state = json!({"available":true,"on":0,"total":1,"buttons":[{"code":"773","button":"Home","action":"tv","choices":["tv","home"],"presetAction":"home"}]});
    reply(&mut s, g, "remote", state.clone());
    frame(&mut s, g);
    assert_eq!(
        s.menus.last().unwrap().current().selected().unwrap().title,
        "Home"
    );
    assert!(s.hits.len() > 30);
    s.press(Key::Ok);
    s.press(Key::Down);
    s.press(Key::Ok);
    let change = jobs.try_recv().unwrap();
    assert_eq!(change.body.unwrap(), json!({"code":"773","action":"home"}));
    reply(&mut s, g, "remote", state);
    s.press(Key::Right);
    s.press(Key::Back);
    assert_eq!(s.menus.last().unwrap().kind, Launcher);
    assert!(jobs.try_recv().is_err());
    println!("Native greeting and isolated Magic Remote button mapping OK");
    println!("Five private screensaver modes and delayed start cancellation OK");
    s.experimental_menus = true;
    s.data.insert(
        "settings".into(),
        json!({"overallTheme":"midnight","scarletTvPrefs":{"layout":"Gallery","showLive":false}}),
    );
    let shows: Vec<_> = (1..=25)
        .map(|i| json!({"key":format!("tv-{i}"),"title":{"english":"Show"}}))
        .collect();
    s.data
        .insert("tv".into(), json!({"result":{"trending":shows}}));
    s.go(Tv);
    s.at = 4;
    s.rows[4].at = 3;
    s.rebuild();
    assert_eq!((s.at, s.rows[4].at), (4, 3));
    frame(&mut s, g);
    assert!(g.midnight && s.scroll_goal > 700.);
    assert!(!s.rows[0].items.iter().any(|t| t.title == "Live TV"));
    let episodes: Vec<_> = (1..=23).map(|n| json!({"n":n,"t":"Episode"})).collect();
    s.data.insert(
        "selection".into(),
        json!({"catalog":"tv","initialId":"tv-25","title":"Show"}),
    );
    s.data.insert(
        "detail".into(),
        json!({"result":{"episodes":episodes,"title":{"season":2},"seasons":[{"n":1},{"n":2}]}}),
    );
    for (layout, cols) in [
        ("Classic", 2),
        ("List", 1),
        ("Grid", 6),
        ("Thumbnails", 4),
        ("Watched", 6),
        ("Title page", 6),
    ] {
        s.data.get_mut("settings").unwrap()["scarletTvPrefs"]["episodeLayout"] = json!(layout);
        s.menus = vec![Menu::new(&s.data, Episodes)];
        s.slide = 100.;
        s.closing = false;
        let start = episode_start(s.menus[0].current());
        // Buttons left and right, then the first episode, then a row further.
        assert!(matches!(s.menus[0].current().items[0].action, PlayTitle(_)));
        s.press(Key::Right);
        assert_eq!(s.menus[0].current().at, 1);
        for _ in 0..9 {
            s.press(Key::Right)
        }
        assert_eq!(s.menus[0].current().at, start - 1);
        s.press(Key::Down);
        assert_eq!(s.menus[0].current().at, start);
        s.press(Key::Down);
        assert_eq!(s.menus[0].current().at, start + cols);
        s.press(Key::Up);
        s.press(Key::Left);
        assert_eq!(s.menus[0].current().at, start);
        frame(&mut s, g);
        s.press(Key::Up);
        assert_eq!(s.menus[0].current().at, 0, "back to Play");
        // The catalog's tabs sit above the buttons.
        s.press(Key::Up);
        assert!(s.menus[0].side && s.rows[0].at == 1, "the current tab");
        s.press(Key::Right);
        assert_eq!(s.rows[0].at, 2);
        frame(&mut s, g);
        s.press(Key::Down);
        assert!(!s.menus[0].side && s.rows[0].at == 1);
        assert_eq!(s.menus[0].current().at, 0);
    }
    s.data.insert(
        "list-tv".into(),
        json!({"ready":true,"revision":5,"items":[],"ratings":{},"watchedTitles":{}}),
    );
    s.menus = vec![Menu::new(&s.data, Episodes)];
    s.menus[0].groups[0].at = episode_start(s.menus[0].current());
    s.begin_ok(false);
    s.held.as_mut().unwrap().start -= HOLD;
    assert!(s.finish_ok(None));
    assert_eq!(
        s.menus.last().unwrap().kind,
        Options(Section::Rate(Some(1)))
    );
    s.press(Key::Ok);
    let mark = jobs.try_recv().unwrap().body.unwrap();
    assert_eq!(mark["mark"]["id"], "tv-25:s2e1");
    assert_eq!(mark["mark"]["value"], 10);
    reply(
        &mut s,
        g,
        "list-tv",
        json!({"ready":true,"revision":6,"items":[],"ratings":{"tv-25:s2e1":10}}),
    );
    assert!(s.menus[0]
        .current()
        .selected()
        .unwrap()
        .note
        .contains("10/10"));
    s.data.remove("list-tv");
    s.change("season", 1);
    let first = jobs.try_recv().unwrap();
    for _ in 0..5 {
        s.change("season", 1)
    }
    s.act(Open(json!({"initialId":"tv-25","episode":1})));
    assert!(jobs.try_recv().is_err());
    reply(
        &mut s,
        g,
        &first.key,
        json!({"result":{"title":{"season":1}}}),
    );
    let last = jobs.try_recv().unwrap();
    assert_eq!(last.body.unwrap()["season"], 2);
    reply(&mut s, g, &last.key, json!({"error":"Offline"}));
    assert!(!s.data.contains_key("pending-season"));
    assert_eq!(get(&s.data, "detail")["result"]["title"]["season"], 2);
    println!("Rapid season navigation, blocked stale playback and failure recovery OK");
    println!("Midnight, Gallery focus, long OK episode rating and six episode layouts OK");
    s.go(Home);
    s.go(Tv);
    s.show(Keyboard);
    frame(&mut s, g);
    assert_eq!(s.hits.len(), 41);
    for k in [Key::Right, Key::Down, Key::Left, Key::Up, Key::Ok] {
        s.press(k)
    }
    assert_eq!(get(&s.data, "query"), "a");
    s.menus[0].groups[0].at = 38;
    s.press(Key::Ok);
    assert_eq!(get(&s.data, "query"), "");
    s.menus[0].groups[0].at = 18;
    s.press(Key::Ok);
    s.menus[0].groups[0].at = 39;
    s.press(Key::Ok);
    assert_eq!(get(&s.data, "browse")["result"]["total"], 25);
    assert_eq!(s.at, 1);
    s.press(Key::Back);
    s.show(Options(Section::Catalog(Tv)));
    s.press(Key::Right);
    assert_eq!(
        confirm(&mut s, g)["scarletTvPrefs"]["native"]["layout"],
        "Spotlight"
    );
    s.press(Key::Back);
    s.act(Browse("Library"));
    assert_eq!(jobs.try_recv().unwrap().url, "/catalog-list/tv");
    let tv = json!({"key":"tv-25","title":{"english":"Show"}});
    reply(
        &mut s,
        g,
        "list-tv",
        json!({"revision":1,"ready":true,"items":[tv]}),
    );
    assert_eq!(s.rows[1].items[0].title, "Show");
    s.at = 1;
    s.press(Key::Ok);
    let detail = jobs.try_recv().unwrap();
    reply(
        &mut s,
        g,
        &detail.key,
        json!({"result":{"episodes":episodes}}),
    );
    s.press(Key::Right);
    assert_eq!(
        s.menus[0].current().selected().unwrap().title,
        "Remove from My list"
    );
    s.press(Key::Ok);
    let write = jobs.try_recv().unwrap().body.unwrap();
    assert_eq!(write["revision"], 1);
    assert_eq!(write["add"], false);
    reply(
        &mut s,
        g,
        "list-tv",
        json!({"revision":2,"ready":true,"items":[]}),
    );
    assert_eq!(s.rows.len(), 2);
    s.go(Anime);
    s.show(Keyboard);
    s.press(Key::Ok);
    s.menus[0].groups[0].at = 39;
    s.press(Key::Ok);
    let query = jobs.try_recv().unwrap();
    assert_eq!(query.url, "/catalog/anime");
    assert_eq!(query.body.unwrap()["q"], "a");
    reply(
        &mut s,
        g,
        &query.key,
        json!({"result":{"results":[{"anime_id":"title-one","title":{"english":"A"}}]}}),
    );
    assert_eq!(s.at, 1);
    println!("Native catalog keyboard, TV search, Anime query, preferences and list edits OK");
    let series = json!({"key":"tv-99","title":{"english":"Series"},"format":"Series"});
    let film = json!({"key":"movie-31","title":{"english":"Film"},"format":"Movie"});
    s.data.insert("tv".into(),json!({"result":{"providers":[{"name":"Test service","key":"test"}],"trending":[series],"rows":[{"title":"Shows of the week","items":[series]},{"title":"Movies","items":[film]}]}}));
    for layout in [
        "Gallery",
        "Apple TV",
        "Prime Video",
        "Netflix",
        "Cinema",
        "Spotlight",
        "Watched",
    ] {
        s.data.get_mut("settings").unwrap()["scarletTvPrefs"] =
            json!({"layout":layout,"showAnime":true});
        s.go(Tv);
        frame(&mut s, g);
        match layout {
            "Gallery" => {
                s.press(Key::Up);
                s.press(Key::Right);
                s.press(Key::Right);
                s.press(Key::Ok);
                assert_eq!(s.rows[1].items[0].title, "Film");
                s.press(Key::Down);
                assert_eq!(s.at, 1)
            }
            "Apple TV" => {
                s.press(Key::Left);
                assert_eq!(s.at, 0);
                s.press(Key::Right);
                assert_eq!(s.at, 1)
            }
            "Prime Video" => {
                s.press(Key::Up);
                s.press(Key::Right);
                s.press(Key::Ok);
                let j = jobs.try_recv().unwrap();
                assert_eq!(j.body.unwrap()["kind"], "shows");
                reply(&mut s, g, &j.key, json!({"result":{"results":[series]}}));
            }
            "Netflix" => {
                assert_eq!(s.rows[1].key, "hero");
                assert_eq!(s.rows[2].items[0].title, "Film")
            }
            _ => assert!(s.rows.len() > 1),
        }
        frame(&mut s, g)
    }
    assert_eq!(s.rows[1].key, "featured");
    assert_eq!(s.rows[2].key, "services");
    s.data.get_mut("tv").unwrap()["result"]["trending"] = json!([series, film]);
    s.rebuild();
    s.featured_at -= Duration::from_secs(11);
    s.update(g).unwrap();
    assert_eq!(s.rows[1].items[0].title, "Film");
    s.act(Featured(3));
    s.featured_at -= Duration::from_secs(11);
    s.update(g).unwrap();
    assert_eq!(s.rows[1].items[0].title, "Film");
    s.act(Featured(4));
    assert_eq!(s.rows[1].items[0].title, "Series");
    s.press(Key::Ok);
    let stopped = jobs.try_recv().unwrap();
    assert_eq!(stopped.body.unwrap()["id"], "tv-99");
    s.press(Key::Back);
    reply(
        &mut s,
        g,
        &stopped.key,
        json!({"result":{"title":series,"episodes":[{"n":1}]}}),
    );
    assert!(jobs.try_recv().is_err());
    s.go(Tv);
    s.press(Key::Down);
    frame(&mut s, g);
    assert_eq!(s.at, 2);
    s.press(Key::Ok);
    let j = jobs.try_recv().unwrap();
    let q = j.body.unwrap();
    assert_eq!(q["kind"], "provider");
    assert_eq!(q["provider"], "test");
    reply(&mut s, g, &j.key, json!({"result":{"results":[film]}}));
    s.act(Browse("Anime"));
    let j = jobs.try_recv().unwrap();
    reply(
        &mut s,
        g,
        &j.key,
        json!({"result":{"rows":[{"items":[series]}]}}),
    );
    assert_eq!(s.rows[1].items[0].title, "Series");
    println!("Seven TV catalog layouts, category switching, providers and mapped Anime OK");
    let recent = json!({"key":"tv-44","title":{"english":"Saved show"},"season":2,"n":7,"time":120,"durationSec":240});
    s.data.insert(
        "list-tv".into(),
        json!({"ready":true,"revision":3,"items":[],"recent":[recent],"releases":[film]}),
    );
    s.go(Tv);
    s.press(Key::Down);
    s.press(Key::Down);
    assert_eq!(s.rows[s.at].title, "Continue watching");
    assert_eq!(s.rows[s.at].items[0].progress, 0.5);
    frame(&mut s, g);
    s.press(Key::Ok);
    let j = jobs.try_recv().unwrap();
    assert_eq!(j.body.unwrap()["season"], 2);
    reply(&mut s, g, &j.key, json!({"result":{"episodes":episodes}}));
    s.press(Key::Right);
    s.press(Key::Right);
    s.press(Key::Ok);
    assert!(s.menus[0]
        .current()
        .items
        .iter()
        .any(|item| matches!(&item.action,PlayTitle(r) if r["episode"]==7)));
    let remove = jobs.try_recv().unwrap().body.unwrap();
    assert_eq!(remove["removeRecent"], "tv-44");
    assert_eq!(remove["time"], 120);
    reply(
        &mut s,
        g,
        "list-tv",
        json!({"ready":true,"revision":4,"items":[],"recent":[]}),
    );
    assert_eq!(s.menus[0].current().at, 0);
    assert!(!s.rows.iter().any(|r| r.title == "Continue watching"));
    assert_eq!(
        search::local_results(&s.data, &json!({"q":"film"}), 0)["total"],
        1
    );
    s.go(Tv);
    let stored = json!({"key":"tv-901","title":{"english":"Restored Drama"},"format":"Series","season":3,"genres":["Drama"]});
    s.data.insert(
        "filter-draft".into(),
        json!({"q":"restored","format":"Series","genre":"Drama"}),
    );
    s.browse("Search");
    reply(&mut s, g, "saved-index", json!({"items":[stored]}));
    assert_eq!(get(&s.data, "browse")["result"]["total"], 1);
    assert!(s
        .rows
        .last()
        .unwrap()
        .items
        .iter()
        .any(|t| t.action == Surprise));
    assert_eq!(search::pick(&s.rows, 37), Some((1, 0)));
    assert_eq!(search::pick(&s.rows[..1], 17), None);
    s.show(Keyboard);
    s.menus.last_mut().unwrap().groups[0].at = 39;
    s.data.insert("query".into(), json!("restored"));
    s.press(Key::Ok);
    assert_eq!(get(&s.data, "browse")["filters"]["genre"], "Drama");
    s.act(ClearBrowse);
    assert_eq!(get(&s.data, "browse")["filters"], json!({}));
    assert!(!s.data.contains_key("query"));
    assert_eq!(
        search::local_results(&s.data, &json!({"q":"restored","format":"Movie"}), 0)["total"],
        0
    );
    s.wait.insert("list-tv".into());
    s.browse("Schedule");
    assert!(jobs.try_recv().is_err());
    reply(
        &mut s,
        g,
        "list-tv",
        json!({"items":[stored,film],"recent":[stored]}),
    );
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.body.unwrap()["season"], 3);
    reply(
        &mut s,
        g,
        &job.key,
        json!({"result":{"title":stored,"episodes":[{"n":1,"date":"2026-02-01"},{"n":2,"date":"2026-02-08"},{"n":3}]}}),
    );
    let dates = &get(&s.data, "browse")["result"]["items"];
    assert_eq!(dates.as_array().unwrap().len(), 2);
    assert_eq!(dates[0]["slot"], "2026-02-08 · S3 E2");
    frame(&mut s, g);
    s.rows[1].at = 1;
    s.at = 1;
    s.rebuild();
    assert_eq!(s.rows[1].at, 1);
    s.rows[1].at = 0;
    s.data.get_mut("list-tv").unwrap()["recent"][0]["season"] = json!(1);
    s.data.get_mut("settings").unwrap()["scarletTvPrefs"]["episodeLayout"] = json!("Watched");
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!(job.body.unwrap()["season"], 3);
    reply(
        &mut s,
        g,
        &job.key,
        json!({"result":{"title":stored,"episodes":episodes}}),
    );
    assert!(s.menus[0]
        .current()
        .items
        .iter()
        .any(|t| matches!(&t.action,PlayTitle(r) if r["episode"]==2)));
    s.data.get_mut("settings").unwrap()["scarletTvPrefs"]["nativeVideo"] = json!(true);
    s.data.get_mut("list-tv").unwrap()["ready"] = json!(true);
    let route = json!({"catalog":"tv","initialId":"tv-901","episode":2,"season":3});
    s.act(PlayTitle(route.clone()));
    let cancelled = jobs.try_recv().unwrap();
    assert_eq!(cancelled.body.unwrap()["kind"], "play");
    s.press(Key::Back);
    s.act(PlayTitle(route.clone()));
    let current = jobs.try_recv().unwrap();
    reply(&mut s, g, &cancelled.key, json!({"result":{"sources":[]}}));
    assert!(jobs.try_recv().is_err());
    player::check_controls(&mut s, g);
    let progress = loop {
        let job = jobs.try_recv().unwrap();
        if job.key == "list-tv" {
            break job;
        }
        // The new stream after a broken one (check_controls).
        if matches!(job.key.as_str(), "stream-901" | "sequel-901") {
            assert_eq!(job.url, "/catalog/tv");
            continue;
        }
        assert!(matches!(
            job.key.as_str(),
            "recent"
                | "inputs"
                | "status"
                | "features"
                | "pixel"
                | "volume"
                | "picture"
                | "sleep"
                | "remote"
        ));
        reply(&mut s, g, &job.key, json!({}));
    };
    assert_eq!(progress.body.unwrap()["progress"]["time"], 93.);
    reply(
        &mut s,
        g,
        &progress.key,
        json!({"items":[stored],"ready":true,"revision":2,"recent":[]}),
    );
    reply(&mut s, g, &current.key, json!({"result":{"sources":[]}}));
    assert!(jobs.try_recv().is_err());
    s.act(PlayTitle(route));
    let job = jobs.try_recv().unwrap();
    reply(&mut s, g, &job.key, json!({"result":{"sources":[]}}));
    let fallback = jobs.try_recv().unwrap();
    assert_eq!(fallback.url, "/launch");
    assert_eq!(fallback.body.unwrap()["params"]["episode"], 2);
    reply(&mut s, g, "launch", json!({"returnValue":true}));
    println!("Native player HUD, seek bar sleep, Green hold, cancellation, progress and hosted fallback OK");
    s.press(Key::Green);
    assert!(!s.pointer_awake(50., 50., false));
    s.menus.clear();
    s.browse("Refresh");
    let job = jobs.try_recv().unwrap();
    s.go(Tv);
    reply(&mut s, g, &job.key, json!({"result":{}}));
    assert!(!s.data.contains_key("browse"));
    assert!(jobs.try_recv().is_err());
    println!("Saved TV index, format filtering, schedule ordering and cancellation OK");
    println!("Native progress, safe history removal and indexed title search OK");
    s.go(Anime);
    s.show(Options(Section::Catalog(Anime)));
    for name in ["news", "community"] {
        s.show(Options(Section::Feed(name)));
        let read = jobs.try_recv().unwrap();
        assert_eq!(read.body.unwrap()["kind"], name);
        reply(
            &mut s,
            g,
            &read.key,
            json!({"result":{"items":[{"title":"News","content":"<b>Text</b>"}]}}),
        );
        s.press(Key::Ok);
        assert_eq!(s.menus.last().unwrap().kind, Article);
        assert_eq!(s.menus.last().unwrap().current().items[0].title, "Text");
        frame(&mut s, g);
        s.press(Key::Back);
        s.press(Key::Back);
    }
    s.go(Anime);
    s.data.insert(
        "selection".into(),
        json!({"catalog":"anime","initialId":"show","title":"Title page"}),
    );
    s.data
        .insert("detail".into(), json!({"result":{"episodes":episodes}}));
    s.show(Episodes);
    s.slide = 100.;
    frame(&mut s, g);
    assert!(s.hits.iter().any(|(q, _)| q[1] >= 919.));
    let first = episode_start(s.menus[0].current());
    let start = s.menus[0].current().at;
    // 1 then 2 is episode 12; a page down and up again ends where it began.
    s.press(Key::Digit(1));
    s.press(Key::Digit(2));
    assert!(matches!(&s.menus[0].current().selected().unwrap().action, Open(r) if r["episode"] == 12));
    s.menus[0].groups[0].at = start;
    for _ in 0..4 {
        s.press(Key::Down)
    }
    for _ in 0..24 {
        frame(&mut s, g)
    }
    assert!(s.episode_scroll > 700.);
    assert!(s
        .hits
        .iter()
        .any(|(_, f)| matches!(f, Focus::Option(0, j) if *j==first+18)));
    s.data.get_mut("detail").unwrap()["result"]["anime"] = json!({"people":[{"name":"Test actor","role":"Lead"}],"relations":[{"anime_id":"next","title":{"english":"Next title"}}]});
    s.menus[0].refresh(&s.data);
    s.press(Key::Down);
    assert_eq!(s.menus[0].group, 1);
    s.press(Key::Down);
    assert_eq!(s.menus[0].group, 2);
    for _ in 0..24 {
        frame(&mut s, g)
    }
    assert!(s.hits.iter().any(|(_, f)| matches!(f, Focus::Option(2, 0))));
    s.press(Key::Ok);
    let related = jobs.try_recv().unwrap();
    assert_eq!(related.body.unwrap()["id"], "next");
    s.press(Key::Back);
    assert_eq!(s.menus[0].group, 2);
    reply(
        &mut s,
        g,
        &related.key,
        json!({"result":{"anime":{"anime_id":"next"}}}),
    );
    assert_eq!(get(&s.data, "selection")["initialId"], "show");
    assert_eq!(
        synopsis("  One<br>Two &amp; <i>three</i> "),
        "One Two & three"
    );
    println!("Native article, title page, cast and related title return OK");
    tv_settings::check(g);
    let (svc, _jobs, _replies) = Service::isolated();
    magic::check(&mut Shell::with_data(svc, Data::new()), g);
}
