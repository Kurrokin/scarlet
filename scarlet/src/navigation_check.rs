//! Isolated interaction checks. Excluded from the packaged application.
use super::*;
/// Expectations that were not met. A check goes on after one, so a single run on the TV shows them all; `verdict` ends the run.
static MISSED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn missed(file: &str, line: u32, text: String) {
    MISSED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    println!("NOT MET {file}:{line}: {}", text.chars().take(700).collect::<String>())
}
pub fn verdict() {
    let n = MISSED.load(std::sync::atomic::Ordering::Relaxed);
    if n > 0 {
        println!("{n} expectations were not met");
        std::process::exit(1)
    }
}
macro_rules! assert {
    ($ok:expr $(,)?) => { if !$ok { missed(file!(), line!(), stringify!($ok).into()) } };
    ($ok:expr, $($more:tt)+) => { if !$ok { missed(file!(), line!(), format!("{}: {}", stringify!($ok), format!($($more)+))) } };
}
macro_rules! assert_eq {
    ($a:expr, $b:expr $(,)?) => { match (&$a, &$b) { (a, b) => if *a != *b { missed(file!(), line!(), format!("is {a:?}, not {b:?}")) } } };
    ($a:expr, $b:expr, $($more:tt)+) => { match (&$a, &$b) { (a, b) => if *a != *b { missed(file!(), line!(), format!("is {a:?}, not {b:?}: {}", format!($($more)+))) } } };
}
macro_rules! assert_ne {
    ($a:expr, $b:expr $(,)?) => { match (&$a, &$b) { (a, b) => if *a == *b { missed(file!(), line!(), format!("is {a:?} still")) } } };
    ($a:expr, $b:expr, $($more:tt)+) => { match (&$a, &$b) { (a, b) => if *a == *b { missed(file!(), line!(), format!("is {a:?} still: {}", format!($($more)+))) } } };
}
#[path = "hdmi_check.rs"]
mod hdmi_check;
#[path = "chaos.rs"]
mod chaos;
pub fn cause_bugs(g: &mut Gpu, seconds: u64, seed: u64) {
    chaos::run(g, seconds, seed)
}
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
/// What is new in how pages follow each other (2026-12-23): nothing that opens over a page leaves it, PC, TV and Anime keep their
/// place, and every HDMI input can be shown or hidden.
fn check_places(g: &mut Gpu, base: &Data) {
    let (svc, jobs, replies) = Service::isolated();
    let mut s = Shell::with_data(svc, base.clone());
    s.intro = intro::Intro::Done;
    let frames = |s: &mut Shell, g: &mut Gpu| {
        for m in &mut s.menus {
            m.opened -= Duration::from_secs(1)
        }
        for _ in 0..90 {
            s.frame(g, 0.05);
            g.flush()
        }
        while jobs.try_recv().is_ok() {}
        s.wait.clear()
    };
    let reply = |s: &mut Shell, g: &mut Gpu, key: &str, v: Value| {
        replies.send(Reply::Data(key.into(), Ok(v))).unwrap();
        s.update(g).unwrap()
    };
    let episodes: Vec<_> = (1..=23).map(|n| json!({"n":n,"t":"Episode"})).collect();
    let films: Vec<_> = (1..=36).map(|key| json!({"key":key,"type":"movie","title":format!("Movie {key}"),"offset":0,"duration":100})).collect();
    s.data.insert("recent".into(), json!({"recent":["app-1","app-2"]}));
    for looks in [json!({}), json!({"home":"crimson","quick":"crimson","picker":"crimson","recents":"crimson"}), json!({"home":"tempest","quick":"tempest","picker":"tempest","recents":"tempest"})] {
        s.data.insert("settings".into(), json!({"layouts":looks}));
        // Each page somewhere in the middle of something.
        type Way = fn(&mut Shell, &[Value], &[Value]);
        let ways: [(&str, Way); 7] = [
            ("tv shelf", |s, _, _| {
                s.go(Tv);
                (s.at, s.rows[2].at) = (2, 3)
            }),
            ("tv title page", |s, episodes, _| {
                s.go(Tv);
                s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"Title"}));
                s.data.insert("detail".into(), json!({"result":{"episodes":episodes}}));
                s.show(Episodes);
                s.press(Key::Down);
                s.press(Key::Down)
            }),
            ("anime", |s, _, _| s.go(Anime)),
            ("pc", |s, _, films| {
                s.go(Pc);
                s.data.insert("pc-sections".into(), json!([{"key":"1","title":"Films"}]));
                s.data.insert("pc-library".into(), json!("1"));
                s.data.insert("pc-items".into(), json!(films));
                s.rebuild();
                (s.at, s.rows[3].at) = (3, 2)
            }),
            ("apps", |s, _, _| s.go(Apps)),
            ("launcher settings", |s, _, _| {
                s.go(Home);
                s.show(Launcher);
                s.press(Key::Ok);
                s.press(Key::Down);
                s.open_page("tabs");
                s.press(Key::Down)
            }),
            ("tv settings", |s, _, _| {
                s.go(Home);
                s.show(Television);
                s.press(Key::Ok)
            }),
        ];
        for (name, way) in ways {
            s.places.clear();
            s.go(Home);
            way(&mut s, &episodes, &films);
            frames(&mut s, g);
            type Now = (Page, usize, Vec<usize>, Vec<(Panel, usize, usize, bool, usize)>);
            let now = |s: &Shell| -> Now {
                let menus = s.menus.iter().map(|m| (m.kind, m.group, m.current().at, m.side, m.sub.len())).collect();
                (s.page, s.at, s.rows.iter().map(|r| r.at).collect(), menus)
            };
            let before = now(&s);
            for (panel, open) in [(Quick, Key::Quick), (Inputs, Key::Inputs), (Recent, Key::Ok)] {
                for close in [Key::Back, open] {
                    // Held BACK opens Recently opened.
                    if panel == Recent {
                        s.show(Recent)
                    } else {
                        s.press(open)
                    }
                    frames(&mut s, g);
                    assert_eq!((s.page, s.menus.last().unwrap().kind), (before.0, panel), "{name}");
                    assert_eq!(s.menus.len(), before.3.len() + 1, "{name}: what was open stays under {panel:?}");
                    if panel == Recent && !matches!(close, Key::Back) {
                        // The app it opens comes in front; the page waits.
                        s.press(close);
                        reply(&mut s, g, "launch", json!({"returnValue":true}));
                    } else {
                        s.press(close)
                    }
                    frames(&mut s, g);
                    assert_eq!(now(&s), before, "{name} after {panel:?}");
                }
            }
            // One over another: the first one is there again.
            s.press(Key::Quick);
            frames(&mut s, g);
            s.press(Key::Inputs);
            frames(&mut s, g);
            s.press(Key::Back);
            frames(&mut s, g);
            assert_eq!(s.menus.last().unwrap().kind, Quick, "{name}");
            s.press(Key::Back);
            // The next key while it still leaves belongs to the page.
            s.press(Key::Quick);
            frames(&mut s, g);
            s.press(Key::Back);
            frames(&mut s, g);
            assert_eq!(now(&s), before, "{name}")
        }
        // A submenu keeps its place while the viewer is somewhere else, its title page too.
        let settings = s.data["settings"].clone();
        for keep in [true, false] {
            s.data.insert("settings".into(), settings.clone());
            s.data.get_mut("settings").unwrap()["keepPlaces"] = json!(keep);
            s.places.clear();
            s.go(Home);
            s.go(Tv);
            (s.at, s.rows[2].at) = (2, 3);
            s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"Title"}));
            s.data.insert("detail".into(), json!({"result":{"episodes":episodes}}));
            s.show(Episodes);
            s.press(Key::Down);
            s.press(Key::Down);
            frames(&mut s, g);
            let at = s.menus[0].current().at;
            assert!(at > 0);
            s.go(Home);
            frames(&mut s, g);
            assert!(s.menus.is_empty() && s.page == Home);
            s.go(Anime);
            frames(&mut s, g);
            assert!(s.menus.is_empty(), "one page's place is not another's");
            s.go(Tv);
            frames(&mut s, g);
            if keep {
                assert_eq!((s.menus.len(), s.menus[0].current().at, s.at, s.rows[2].at), (1, at, 2, 3));
                assert_eq!(get(&s.data, "selection")["initialId"], "tv-5");
                // Back leaves the title for its shelf, then the page for Home; then it starts afresh.
                s.press(Key::Back);
                frames(&mut s, g);
                assert_eq!((s.menus.len(), s.page, s.at), (0, Tv, 2));
            } else {
                assert!(s.menus.is_empty() && s.rows[2].at == 0)
            }
            // From Recently opened, or a panel over another app.
            s.go(Home);
            s.open_place("anime");
            assert_eq!(s.page, Anime);
            s.open_place("home");
            assert_eq!(s.page, Home);
            frames(&mut s, g)
        }
    }
    // Left while a season or the details were still on their way, with another title opened in between.
    s.data.insert("settings".into(), json!({}));
    s.places.clear();
    s.go(Home);
    s.go(Tv);
    s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"One"}));
    s.data.remove("detail");
    s.data.insert("pending-season".into(), json!(2));
    s.show(Episodes);
    s.go(Home);
    s.go(Anime);
    s.data.insert("selection".into(), json!({"catalog":"anime","initialId":"other","title":"Two"}));
    s.data.insert("detail".into(), json!({"result":{"episodes":episodes}}));
    s.show(Episodes);
    s.go(Home);
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    s.go(Tv);
    assert_eq!(get(&s.data, "selection")["initialId"], "tv-5");
    assert!(!s.data.contains_key("detail") && !s.data.contains_key("pending-season"));
    let asked: Vec<_> = jobs.try_iter().filter(|j| j.key.starts_with("detail-")).collect();
    assert_eq!((asked.len(), &asked[0].body.as_ref().unwrap()["id"]), (1, &json!("tv-5")), "its own details are asked for");
    // PC comes back as it was left, and asks for its library again: it may be there now.
    s.data.insert("settings".into(), json!({}));
    s.go(Home);
    s.go(Pc);
    let first = jobs.try_iter().find(|j| j.url == "/plex/sections").unwrap();
    replies.send(Reply::Data(first.key, Err("Offline".into()))).unwrap();
    s.update(g).unwrap();
    s.go(Home);
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    s.go(Pc);
    assert_eq!(jobs.try_iter().filter(|j| j.url == "/plex/sections").count(), 1);
    s.go(Tv);
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    // A tab that opens an app leaves the page under it as it is.
    s.data.insert("settings".into(), json!({"animeTab":"app"}));
    let open = s.menus.len();
    s.go(Anime);
    assert_eq!((s.page, s.menus.len()), (Tv, open));
    assert_eq!(jobs.try_recv().unwrap().body.unwrap()["id"], "io.github.kurrokin.reanime");
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    // Wi-Fi that could not be read says so.
    s.show(Options(Section::Wifi));
    replies.send(Reply::Data("wifi".into(), Err("Offline".into()))).unwrap();
    s.update(g).unwrap();
    assert_eq!(s.menus.last().unwrap().current().items[0].action, ReadWifi);
    while jobs.try_recv().is_ok() {}
    s.wait.clear();
    // HDMI 4 is ready and hidden; every input has its own switches.
    let list = json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1},{"id":"com.webos.app.hdmi2","port":2,"hidden":true},
        {"id":"com.webos.app.hdmi3","port":3},{"id":"com.webos.app.hdmi4","port":4,"hidden":true}]});
    for layout in ["", "crimson", "tempest"] {
        s.places.clear();
        s.data.insert("settings".into(), json!({"layouts":{"home":layout}}));
        s.data.insert("inputs".into(), list.clone());
        s.go(Home);
        let ports = |s: &Shell| s.rows.iter().flat_map(|r| &r.items).filter(|t| matches!(&t.action, Launch(id) if id.starts_with("com.webos.app.hdmi"))).count();
        assert_eq!(ports(&s), 3);
        s.show(Launcher);
        while jobs.try_recv().is_ok() {}
        s.wait.clear();
        let group = s.menus[0].groups.iter().position(|r| r.key == "inputs").unwrap();
        (s.menus[0].group, s.menus[0].side) = (group, false);
        let notes: Vec<_> = s.menus[0].current().items.iter().take(4).map(|t| t.note.clone()).collect();
        assert_eq!(notes, ["Everywhere", "Home and Quick Settings", "Everywhere", "Quick Settings only"]);
        s.open_page("hdmi4");
        s.press(Key::Ok);
        let on = jobs.try_recv().unwrap().body.unwrap();
        assert_eq!(on["homeInputs"], json!({"com.webos.app.hdmi4":true}));
        let stored = get(&s.data, "settings").clone();
        reply(&mut s, g, "settings", stored);
        // Its tab in Quick Settings, then the picker.
        s.press(Key::Down);
        s.press(Key::Ok);
        assert_eq!(jobs.try_recv().unwrap().body.unwrap(), json!({"id":"com.webos.app.hdmi4","tab":false}));
        s.wait.clear();
        s.press(Key::Down);
        s.press(Key::Ok);
        assert_eq!(jobs.try_recv().unwrap().body.unwrap(), json!({"id":"com.webos.app.hdmi4","hidden":false}));
        let mut shown = list.clone();
        shown["inputs"][3]["hidden"] = json!(false);
        reply(&mut s, g, "inputs", shown);
        s.press(Key::Back);
        assert_eq!(s.menus[0].current().items[3].note, "Everywhere");
        s.go(Home);
        assert_eq!(ports(&s), 4);
        for _ in 0..3 {
            s.frame(g, 0.05);
            g.flush()
        }
        s.data.get_mut("settings").unwrap()["homeInputs"] = json!({"com.webos.app.hdmi1":false,"com.webos.app.hdmi2":false,"com.webos.app.hdmi3":false});
        s.rebuild();
        assert_eq!(ports(&s), 0);
        s.frame(g, 0.05);
        g.flush();
        s.press(Key::Up);
        s.press(Key::Down)
    }
    // Their order in the settings is their order on screen.
    s.data.insert("settings".into(), json!({"headerHidden":["walls"],"settingsRows":{"tabs":["tab.anime","tab.plex"],"inputs":["hdmi3","hdmi1"]}}));
    s.go(Home);
    let names: Vec<_> = s.rows[0].items.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(names, ["Home", "Anime", "PC", "TV", "Apps", "Quick Settings"]);
    let ports: Vec<_> = s.rows[1].items.iter().map(|t| t.note.as_str()).collect();
    assert_eq!(ports, ["HDMI 3", "HDMI 1", "HDMI 2"]);
    println!("Panels leave the page alone, PC, TV and Anime keep their place, four HDMI inputs shown and hidden OK");
}
type Bench = (Shell, std::sync::mpsc::Receiver<crate::service::Job>, std::sync::mpsc::Sender<Reply>);
/// A Shell of its own for one check, with a few apps, inputs and titles.
fn bench(settings: Value) -> Bench {
    let mut data = Data::new();
    let titles: Vec<_> = (1..14).map(|id| json!({"key":format!("tv-{id}"),"title":{"english":format!("Title {id}")}})).collect();
    data.insert("settings".into(), settings);
    data.insert("tv".into(), json!({"result":{"trending":titles,"rows":[{"title":"Line 1","items":titles},{"title":"Line 2","items":titles}]}}));
    data.insert("apps".into(), json!({"apps":[{"id":"app-1","title":"One"},{"id":"app-2","title":"Two"}],"dock":["app-1"]}));
    data.insert("inputs".into(), json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"connected":true},{"id":"com.webos.app.hdmi2","port":2,"connected":true}]}));
    let (svc, jobs, replies) = Service::isolated();
    let mut s = Shell::with_data(svc, data);
    s.intro = intro::Intro::Done;
    (s, jobs, replies)
}
fn quiet((s, jobs, _): &mut Bench) {
    while jobs.try_recv().is_ok() {}
    s.wait.clear()
}
fn answer((s, _, replies): &mut Bench, g: &mut Gpu, key: &str, v: Result<Value, String>) {
    replies.send(Reply::Data(key.into(), v)).unwrap();
    s.update(g).unwrap();
}
const REFUSED: &str = "Service unavailable (409/0)";
/// OK counts also while the same thing is being read; the answer to that read is older and does not.
fn check_writes(g: &mut Gpu) {
    let mut b = bench(json!({}));
    b.0.data.insert("recent".into(), json!({"recent":["app-1","app-2"]}));
    b.0.show(Recent);
    assert_eq!(b.1.try_recv().unwrap().url, "/recent");
    b.0.press(Key::Up);
    b.0.press(Key::Ok);
    let close = b.1.try_recv().unwrap();
    assert_eq!((close.url.as_str(), &close.body.unwrap()["id"]), ("/recent/close", &json!("app-1")));
    answer(&mut b, g, "recent", Ok(json!({"recent":["app-1","app-2"]})));
    assert!(b.0.wait.contains("recent"), "the change is still under way");
    answer(&mut b, g, "recent", Ok(json!({"ok":true,"recent":["app-2"]})));
    assert_eq!(b.0.menus[0].current().items.len(), 1);
    // Not everything closed: the list shows what is left and says so.
    b.0.recent_lane = 2;
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_recv().unwrap().url, "/recent/close-all");
    answer(&mut b, g, "recent", Ok(json!({"ok":false,"failed":1,"recent":["app-2"]})));
    assert_eq!(b.0.notice.as_ref().unwrap().0, "Some apps could not close");
    b.0.go(Home);
    b.0.show(ManageInputs);
    assert!(b.1.try_recv().unwrap().body.is_none());
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"id":"com.webos.app.hdmi1","hidden":true}));
    // My list: a press before it is there says so; a change that was refused reads the list and the next press works.
    b.0.go(Tv);
    quiet(&mut b);
    b.0.act(Featured(1));
    assert!(b.0.notice.take().is_some_and(|n| n.0.contains("not ready")));
    assert_eq!(b.1.try_recv().unwrap().url, "/catalog-list/tv");
    answer(&mut b, g, "list-tv", Ok(json!({"ready":true,"revision":3,"items":[]})));
    b.0.act(Featured(1));
    assert_eq!(b.1.try_recv().unwrap().body.unwrap()["revision"], 3);
    answer(&mut b, g, "list-tv", Err(REFUSED.into()));
    assert!(b.1.try_recv().unwrap().body.is_none());
    answer(&mut b, g, "list-tv", Ok(json!({"ready":true,"revision":8,"items":[]})));
    b.0.act(Featured(1));
    assert_eq!(b.1.try_recv().unwrap().body.unwrap()["revision"], 8);
    answer(&mut b, g, "list-tv", Err("Service unavailable (0/7)".into()));
    assert!(b.1.try_recv().is_err(), "no answer at all is not asked again by itself");
    // A refused picture setting leaves the values on screen and asks for the real ones.
    b.0.go(Home);
    b.0.data.insert("picture".into(), json!({"backlight":50,"modes":["eco"],"pictureMode":"eco"}));
    b.0.show(Quick);
    quiet(&mut b);
    b.0.submit_picture(json!({"backlight":55}));
    assert!(b.1.try_recv().unwrap().body.is_some());
    answer(&mut b, g, "picture", Err(REFUSED.into()));
    assert_eq!(get(&b.0.data, "picture")["pictureMode"], "eco");
    assert_eq!(b.0.drawer.buttons.iter().find(|b| b.id == "brightness").unwrap().note, "55");
    assert!(b.1.try_recv().unwrap().body.is_none());
    answer(&mut b, g, "picture", Err(REFUSED.into()));
    assert!(b.1.try_recv().is_err() && b.0.data.contains_key("picture"));
    println!("Changes during a read, My list and picture settings refused OK");
}
/// What Aurora has and Scarlet lacked (docs/parity-2026-12-23.md), and Home before the service answers.
fn check_parity(g: &mut Gpu) {
    // The lists of a catalog in Blue Crimson: rows as wide as the page, their buttons last, under the titles that end the list.
    for (page, across, section) in [(Tv, 8, "Movies"), (Anime, 7, "Discover")] {
        let mut b = bench(json!({"layouts":{"tv":"crimson","anime":"crimson"}}));
        b.0.go(page);
        let field = if page == Tv { "key" } else { "anime_id" };
        let found: Vec<_> = (0..across * 2 + 1).map(|i| json!({(field):format!("t{i}"),"title":{"english":format!("Title {i}")}})).collect();
        b.0.data.insert("browse".into(), json!({"section":section,"summary":"","offset":0,"pages":[],"filters":{},"result":{"results":found,"total":99}}));
        b.0.rows = rows(&b.0.data, page);
        assert_eq!(b.0.rows.iter().map(|r| (r.key, r.items.len())).collect::<Vec<_>>()[1..4], [("list", across), ("list", across), ("list", 1)]);
        assert_eq!(b.0.rows[4].key, "tools");
        b.0.at = 1;
        b.0.press(Key::Right);
        for at in 2..=4 {
            b.0.press(Key::Down);
            assert_eq!(b.0.at, at);
            for _ in 0..90 {
                b.0.frame(g, 1. / 60.);
            }
            let (q, _) = b.0.hits.iter().find(|(_, f)| *f == Focus::Body(at, b.0.rows[at].at)).expect("the focus is on the page");
            assert!(q[1] >= 104. && q[1] + q[3] <= 1080., "{section} row {at} at {q:?}");
        }
        // Without titles and while it loads.
        for result in [json!({"results":[],"total":0}), Value::Null] {
            b.0.data.get_mut("browse").unwrap()["result"] = result;
            b.0.rows = rows(&b.0.data, page);
            b.0.at = b.0.rows.len() - 1;
            b.0.frame(g, 1. / 60.);
        }
        g.flush()
    }
    // A held OK on a title.
    let mut b = bench(json!({}));
    b.0.go(Tv);
    b.0.data.insert("list-tv".into(), json!({"ready":true,"revision":4,"items":[],"recent":[{"key":"tv-2","n":3,"season":1}]}));
    b.0.at = b.0.rows.iter().position(|r| r.title == "Line 1").unwrap();
    let at = b.0.at;
    b.0.rows[at].at = 1;
    quiet(&mut b);
    let names = |b: &Bench| b.0.context_menu.as_ref().unwrap().items.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
    assert!(b.0.home_target().is_some());
    b.0.hold_action();
    assert_eq!(names(&b), ["Go to title", "Add to My list", "Remove from Continue watching/Recently watched"]);
    b.0.press(Key::Down);
    b.0.press(Key::Ok);
    let added = b.1.try_recv().unwrap().body.unwrap();
    assert_eq!((&added["add"], &added["item"]["key"], &added["revision"]), (&json!(true), &json!("tv-2"), &json!(4)));
    quiet(&mut b);
    b.0.writes.clear();
    b.0.hold_action();
    b.0.press(Key::Up);
    b.0.press(Key::Ok);
    let gone = b.1.try_recv().unwrap().body.unwrap();
    assert_eq!((&gone["removeRecent"], &gone["n"]), (&json!("tv-2"), &json!(3)));
    assert!(b.0.menus.is_empty() && b.0.page == Tv, "the page stays");
    // Quick Settings: a held OK adds what is not there, on every tile and button.
    let mut b = bench(json!({"ccGridShown":["wifi"],"ccShown":["eco"],"ccPixelButtonsManaged":true,"ccFeatureButtonsManaged":true,"ccDimButtonManaged":true}));
    b.0.show(Quick);
    for id in ["wifi", "eco", "brightness"] {
        b.0.drawer.at = b.0.drawer.buttons.iter().position(|b| b.id == id).unwrap();
        b.0.hold_action();
        let i = names(&b).iter().position(|n| n == "Add to Quick Settings…").expect(id);
        b.0.context_menu.as_mut().unwrap().at = i;
    }
    b.0.press(Key::Ok);
    let shown: Vec<_> = b.0.menus.last().unwrap().current().items.iter().map(|t| t.title.clone()).collect();
    assert!(shown.contains(&"Bluetooth".into()) && !shown.contains(&"Wi-Fi".into()) && !shown.contains(&"Eco".into()));
    assert_eq!(shown.last().unwrap(), "An app");
    let at = shown.iter().position(|n| n == "Bluetooth").unwrap();
    b.0.menus.last_mut().unwrap().groups[0].at = at;
    quiet(&mut b);
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_recv().unwrap().body.unwrap()["ccGridShown"], json!(["wifi", "airplayBig", "chromecastBig", "miracastBig", "discoveryBig", "bluetooth"]));
    // Wi-Fi: a switch, with the focus beside it on the list.
    let mut b = bench(json!({}));
    b.0.show(Options(Section::Wifi));
    answer(&mut b, g, "wifi", Ok(json!({"enabled":true,"connected":true,"ssid":"Home"})));
    let row = b.0.menus[0].current();
    assert!(row.items[0].toggle && row.items[0].checked && row.at == 1);
    b.0.frame(g, 1. / 60.);
    quiet(&mut b);
    b.0.press(Key::Up);
    b.0.press(Key::Ok);
    let off = b.1.try_recv().unwrap();
    assert_eq!((off.url.as_str(), off.body.unwrap()), ("/wifi/power", json!({"on":false})));
    b.0.frame(g, 1. / 60.);
    let knob = b.0.menus[0].current().zoom[0];
    assert!(knob > 0. && knob < 100., "the switch slides, also when the networks go: {knob}");
    // A setting goes back to its default; one that has it is moved at once.
    let mut b = bench(json!({"glassClear":"50"}));
    b.0.show(Launcher);
    let m = &mut b.0.menus[0];
    m.group = m.groups.iter().position(|r| r.key == "glass").unwrap();
    m.side = false;
    m.groups[m.group].at = m.current().items.iter().position(|t| t.id == "glassClear").unwrap();
    b.0.hold_action();
    assert_eq!(names(&b), ["Move", "Back to the default"]);
    quiet(&mut b);
    b.0.press(Key::Down);
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"glassClear":"10"}));
    let m = &mut b.0.menus[0];
    m.groups[m.group].at = m.current().items.iter().position(|t| t.id == "screenGlass").unwrap();
    b.0.hold_action();
    assert!(b.0.menus[0].reordering && b.0.context_menu.is_none());
    // A list beside a settings page shows all its rows when they fit.
    for key in ["clockWeather", "glassClear", "overallTheme", "privacy"] {
        let mut b = bench(json!({"settingsDesign":"split"}));
        b.0.data.insert("privacy".into(), json!({"adblock":{"mode":"ads","names":1},"acr":{"on":false},"services":[{"id":"a","title":"A","present":true},{"id":"b","title":"B","present":true}]}));
        b.0.show(Launcher);
        b.0.frame(g, 1. / 60.);
        b.0.show(Options(if key == "privacy" { Section::Privacy("services") } else { Section::Pick(key) }));
        for _ in 0..60 {
            b.0.frame(g, 1. / 60.);
        }
        let m = b.0.menus.last().unwrap();
        let n = m.current().items.len();
        let tall: Vec<f32> = b.0.hits.iter().filter(|(_, f)| matches!(f, Focus::Option(0, _))).map(|(q, _)| q[3]).collect();
        assert!(tall.len() == n && tall.iter().all(|h| (h - 60.).abs() < 0.6) && m.scroll == 0., "{key}: {n} rows, {tall:?}");
    }
    // PC without its libraries: why, and linking Plex by its code.
    let mut b = bench(json!({}));
    b.0.go(Pc);
    let key = |b: &Bench, kind: &str| b.0.wait.iter().find(|k| k.starts_with(kind)).expect(kind).clone();
    let says = |b: &Bench| (strv(&get(&b.0.data, "pc-note")["text"]).to_owned(), b.0.rows[1].items[0].title.clone());
    let k = key(&b, "pc-sections-");
    answer(&mut b, g, &k, Err("no reachable Plex server".into()));
    assert_eq!(says(&b).1, "Try again");
    // On the way to another tab: the focus stays there.
    b.0.at = 0;
    b.0.rows[0].at = 3;
    let k = key(&b, "pc-status-");
    answer(&mut b, g, &k, Ok(json!({"linked":false,"linking":null})));
    assert_eq!((says(&b).1.as_str(), b.0.at, b.0.rows[0].at), ("Link Plex", 0, 3));
    b.0.at = 1;
    b.0.frame(g, 1. / 60.);
    b.0.press(Key::Ok);
    let k = key(&b, "pc-link-");
    answer(&mut b, g, &k, Ok(json!({"code":"AB12"})));
    assert_eq!(says(&b), ("Enter AB12 at plex.tv/link.".into(), "Cancel".into()));
    for (state, text) in [(json!({"linked":false,"linking":{"code":"AB12"}}), "Enter AB12"), (json!({"linked":false,"linking":null}), "The Plex code expired.")] {
        b.0.pc.poll = Some(Instant::now());
        b.0.update(g).unwrap();
        let k = key(&b, "pc-status-");
        answer(&mut b, g, &k, Ok(state));
        assert!(says(&b).0.starts_with(text))
    }
    b.0.press(Key::Ok);
    let k = key(&b, "pc-link-");
    answer(&mut b, g, &k, Ok(json!({"code":"CD34"})));
    b.0.pc.poll = Some(Instant::now());
    b.0.update(g).unwrap();
    let k = key(&b, "pc-status-");
    answer(&mut b, g, &k, Ok(json!({"linked":true})));
    assert!(!b.0.data.contains_key("pc-note"));
    let k = key(&b, "pc-sections-");
    answer(&mut b, g, &k, Ok(json!({"sections":[{"key":"1","title":"Films"}]})));
    assert_eq!(b.0.rows[1].items[0].title, "Films");
    // Before the service answers: Home from the last time, no complaints, and what was chosen opens afterwards.
    let (svc, jobs, replies) = Service::isolated();
    let mut b = (Shell::with_data(svc, Data::new()), jobs, replies);
    b.0.recall(["settings", "config", "apps", "inputs", "wallpaper"].map(|k| (k.to_owned(), match k {
        "apps" => json!({"apps":[{"id":"app-1","title":"One"}],"dock":["app-1"]}),
        "wallpaper" => json!({"id":"w","url":"/wallpaper.jpg?id=w"}),
        _ => json!({}),
    })).into());
    b.0.resume();
    assert!(b.0.rows.iter().any(|r| r.items.iter().any(|t| t.title == "One")) && b.0.wall.ends_with("id=w"));
    quiet(&mut b);
    for k in ["settings", "wallpaper", "home"] {
        answer(&mut b, g, k, Err("Service unavailable (0/7)".into()))
    }
    assert!(b.0.notice.is_none() && b.0.reconnect.is_some());
    // The TV's own apps open at once, through webOS. What it does not open waits for the service, as Aurora's pages do.
    b.0.act(Launch("app-1".into()));
    let own = b.1.try_recv().unwrap();
    assert!(own.url == crate::service::DIRECT && own.body.unwrap() == json!({"id":"app-1","params":{}}));
    answer(&mut b, g, "launch", Ok(json!({"returnValue":true})));
    assert!(b.0.first_launch.is_none() && b.0.notice.is_none(), "opened: not a second time");
    for id in ["menu:tv", "com.aurora.pcplayer"] {
        b.0.send(id, json!({}));
        assert!(b.1.try_recv().is_err() && b.0.first_launch.is_some(), "{id} waits")
    }
    b.0.act(Launch("app-1".into()));
    assert!(b.1.try_iter().all(|j| j.url == crate::service::DIRECT));
    answer(&mut b, g, "launch", Err("The TV did not open it".into()));
    assert!(b.0.first_launch.is_some() && b.0.notice.as_ref().unwrap().0.starts_with("Opens in"));
    // The service is there while webOS is still at it: asked once more only when webOS fails, and then for the last one chosen.
    b.0.act(Launch("app-0".into()));
    assert_eq!(b.1.try_iter().filter(|j| j.url == crate::service::DIRECT).count(), 1);
    answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
    assert!(b.1.try_iter().all(|j| j.url != "/launch") && b.0.first_launch.is_some());
    b.0.act(Launch("app-1".into()));
    assert!(b.1.try_iter().all(|j| j.url != "/launch"));
    answer(&mut b, g, "left", Err("Service unavailable (0/7)".into()));
    assert!(!b.0.notice.as_ref().unwrap().0.starts_with("Service"));
    answer(&mut b, g, "launch", Err("The TV did not open it".into()));
    let sent: Vec<_> = b.1.try_iter().filter(|j| j.url == "/launch").collect();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body.as_ref().unwrap()["id"], "app-1");
    // Not hours later: another app came in front, or BACK. Settings wait for the service too.
    for leave in [true, false] {
        b.0.answered = false;
        b.0.reconnect = Some(Instant::now() + Duration::from_secs(9));
        b.0.act(Launch("app-1".into()));
        assert!(b.0.first_launch.is_some());
        b.0.act(Save("uiLight", json!(30)));
        if leave {
            b.0.suspend();
            assert_eq!(b.0.wait_ms(500), 500);
        } else {
            b.0.press(Key::Back)
        }
        quiet(&mut b);
        b.0.reconnect = Some(Instant::now() + Duration::from_secs(9));
        answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
        assert!(b.1.try_iter().all(|j| j.url != "/launch" && j.body.is_none()))
    }
    // The service's own answers are all that is kept for the next start.
    b.0.data.clear();
    for k in crate::first::KEPT {
        assert!(crate::first::page(&b.0.data, &[]).is_none());
        answer(&mut b, g, k, Ok(json!({"url":"/wallpaper.jpg?id=x","inputs":[]})))
    }
    assert!(crate::first::page(&b.0.data, &[]).is_some() && b.0.keep_at.is_some());
    println!("Blue Crimson lists, held titles, adding to Quick Settings, the Wi-Fi switch, defaults and Home before the service OK");
}
/// What an open panel asks for and when, and which answers build it again.
fn check_polling(g: &mut Gpu) {
    let mut b = bench(json!({}));
    for (panel, url) in [(Inputs, "/inputs"), (Options(Section::Bluetooth), "/bluetooth")] {
        b.0.go(Home);
        b.0.show(panel);
        b.0.show(Quick);
        quiet(&mut b);
        b.0.inputs_poll = Some(Instant::now());
        b.0.update(g).unwrap();
        assert!(b.1.try_recv().is_err(), "under Quick Settings it rests");
        b.0.back();
        b.0.inputs_poll = b.0.inputs_poll.map(|_| Instant::now());
        b.0.update(g).unwrap();
        assert_eq!(b.1.try_recv().unwrap().url, url);
        quiet(&mut b)
    }
    b.0.go(Home);
    b.0.tv_due = Some(Instant::now() - Duration::from_secs(1));
    assert!(b.0.wait_ms(250) <= 1);
    b.0.wait.insert("tvset-write".into());
    assert_eq!(b.0.wait_ms(250), 250, "the answer rings, not the time");
    b.0.tv_due = None;
    quiet(&mut b);
    // Play before the details are there, and after they did not come.
    b.0.go(Tv);
    b.0.act(Detail(json!({"catalog":"tv","initialId":"tv-3","title":"Title 3"})));
    quiet(&mut b);
    let serial = b.0.serial;
    b.0.wait.insert(format!("detail-{serial}"));
    answer(&mut b, g, &format!("detail-{serial}"), Err("No site available".into()));
    assert_eq!(b.0.notice.take().unwrap().0, "No site available");
    b.0.press(Key::Ok);
    let again = b.1.try_recv().unwrap();
    assert_eq!(again.body.unwrap()["id"], "tv-3");
    let episodes: Vec<_> = (1..30).map(|n| json!({"n":n,"t":"Episode","play":true})).collect();
    answer(&mut b, g, &again.key, Ok(json!({"result":{"title":{"season":1},"episodes":episodes}})));
    assert_eq!(b.1.try_recv().unwrap().body.unwrap()["params"]["episode"], 1, "and it plays");
    // A season is built again for its details, not for the volume.
    b.0.menus[0].groups[0].items[3].title = "Mark".into();
    for key in ["volume", "status", "inputs", "apps"] {
        let v = b.0.data.get(key).cloned().unwrap_or_else(|| json!({}));
        answer(&mut b, g, key, Ok(v));
        assert_eq!(b.0.menus[0].groups[0].items[3].title, "Mark", "{key}")
    }
    let v = get(&b.0.data, "settings").clone();
    answer(&mut b, g, "settings", Ok(v));
    assert_ne!(b.0.menus[0].groups[0].items[3].title, "Mark");
    println!("Polls under another panel, Play after a failure, answers only where they belong OK");
}
/// Out of sight nothing is sent and no answer read: a bar moved just before does not wait for the viewer, and nothing turns round.
fn check_unseen() {
    let mut b = bench(json!({}));
    b.0.data.insert("volume".into(), json!({"volume":20}));
    for under_way in [false, true] {
        let next = if under_way { 41 } else { 37 };
        b.0.set_volume(next);
        b.0.volume_due = Some(Instant::now() - Duration::from_secs(1));
        b.0.suspend();
        assert_eq!(b.0.wait_ms(500), 500, "it rests while hidden");
        assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"volume":next}));
    }
    let range = |id: &str| json!({"id":id,"title":id,"kind":"range","min":0,"max":100,"step":1,"value":50,"label":"50"});
    b.0.data.insert("tvset".into(), json!({"pages":[{"id":"picture","items":[range("picture.contrast"), range("picture.brightness")]}]}));
    for (id, value) in [("picture.contrast", 60.), ("picture.brightness", 70.)] {
        b.0.data.insert("tv-item".into(), json!(id));
        b.0.slide_tv(value);
        b.0.tv_due = Some(Instant::now() - Duration::from_secs(1));
        b.0.suspend();
        assert_eq!(b.0.wait_ms(500), 500);
        assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"id":id,"value":value as i64}))
    }
    assert!(b.1.try_recv().is_err() && b.0.tv_waiting.is_empty());
    println!("A bar moved just before another app came in front is sent, and the hidden loop rests OK");
}
/// A list of TV or Anime that is left while it loads: asked for again on coming back, and its late answer goes nowhere else.
fn check_lists_left(g: &mut Gpu) {
    let mut b = bench(json!({}));
    let found = |field: &str, name: &str| json!({"result":{"results":[{field:format!("tv-{name}"),"title":{"english":name}}],"total":1}});
    let kind = |j: &crate::service::Job| strv(&j.body.as_ref().unwrap()["kind"]).to_owned();
    let titles = |b: &Bench| b.0.rows.iter().skip(1).map(|r| r.items[0].title.clone()).collect::<Vec<_>>();
    b.0.go(Anime);
    quiet(&mut b);
    b.0.act(Browse("Discover"));
    let own = b.1.try_recv().unwrap();
    answer(&mut b, g, &own.key, Ok(found("anime_id", "Own")));
    assert_eq!(titles(&b)[0], "Own");
    for other in [Home, Anime] {
        b.0.go(Tv);
        quiet(&mut b);
        b.0.act(Browse("Movies"));
        let left = b.1.try_recv().unwrap();
        assert_eq!(kind(&left), "movies");
        b.0.go(other);
        answer(&mut b, g, &left.key, Ok(found("key", "Film")));
        if other == Anime {
            assert_eq!(titles(&b)[0], "Own", "a film is not in the list of Anime")
        }
        b.0.go(Tv);
        let again = b.1.try_iter().find(|j| j.key.starts_with("browse-")).expect("asked for again");
        assert_eq!((kind(&again).as_str(), &get(&b.0.data, "browse")["section"]), ("movies", &json!("Movies")));
        answer(&mut b, g, &again.key, Ok(found("key", "Film")));
        assert_eq!((titles(&b)[0].as_str(), b.0.at), ("Film", 1));
        // Its own tab again goes to the first row, and Back to the first page.
        b.0.act(Browse("Movies"));
        assert!(b.1.try_recv().is_err());
        b.0.press(Key::Back);
        assert!(!b.0.data.contains_key("browse") && b.0.page == Tv);
        b.0.go(Home)
    }
    // One that still waited for the list before it.
    b.0.go(Tv);
    quiet(&mut b);
    b.0.act(Browse("Movies"));
    let busy = b.1.try_recv().unwrap();
    b.0.act(Browse("Shows"));
    b.0.go(Home);
    b.0.go(Tv);
    assert!(!b.1.try_iter().any(|j| j.key.starts_with("browse-")), "one list at a time");
    answer(&mut b, g, &busy.key, Err("Service unavailable (0/42)".into()));
    let next = b.1.try_recv().unwrap();
    assert_eq!(kind(&next), "shows");
    answer(&mut b, g, &next.key, Ok(found("key", "Show")));
    assert_eq!(titles(&b)[0], "Show");
    println!("Lists of TV and Anime left while they load are asked for again OK");
}
/// Pages and panels opened before the service is there wait without a word, and are read as soon as it answers.
fn check_early(g: &mut Gpu) {
    let (svc, jobs, replies) = Service::isolated();
    let mut b = (Shell::with_data(svc, Data::new()), jobs, replies);
    b.0.intro = intro::Intro::Done;
    b.0.recall(["settings", "config", "apps", "inputs", "wallpaper"].map(|k| (k.to_owned(), if k == "settings" { json!({"scarlet":true}) } else { json!({}) })).into());
    b.0.resume();
    let refuse = |b: &mut Bench, g: &mut Gpu| {
        let asked: Vec<_> = b.1.try_iter().collect();
        for j in &asked {
            answer(b, g, &j.key, Err("Service unavailable (0/7)".into()))
        }
        asked.into_iter().map(|j| j.url).collect::<Vec<_>>()
    };
    refuse(&mut b, g);
    b.0.go(Tv);
    b.0.frame(g, 1. / 60.);
    b.0.show(Quick);
    let asked = refuse(&mut b, g);
    for url in ["/catalog-list/tv", "/catalog/tv", "/picture", "/volume", "/sleep", "/status"] {
        assert!(asked.iter().any(|u| u == url), "{url} is asked for")
    }
    assert!(b.0.notice.is_none(), "{:?}", b.0.notice.as_ref().map(|n| &n.0));
    b.0.show(Options(Section::Bluetooth));
    refuse(&mut b, g);
    assert!(b.0.notice.is_none());
    b.0.back();
    b.0.show(Options(Section::Wifi));
    refuse(&mut b, g);
    b.0.back();
    // A change says why nothing happens, and is not made later or shown as done.
    b.0.act(Command("screen-off"));
    refuse(&mut b, g);
    assert_eq!(b.0.notice.take().unwrap().0, STARTING);
    b.0.place(Ok(json!({"results":[{"name":"Oslo","latitude":59.9,"longitude":10.7}]})));
    assert_eq!(b.0.notice.take().unwrap().0, STARTING);
    b.0.switch_profile("p1");
    assert_eq!(b.0.notice.as_ref().unwrap().0, STARTING);
    // Said again a moment later it stands as it is, without a second fade.
    b.0.notice.as_mut().unwrap().1 -= Duration::from_secs(1);
    b.0.say(STARTING);
    assert!(b.0.notice.take().unwrap().1 <= Instant::now() + Duration::from_millis(2760));
    // The lists wait like the first page: one row, and no word of missing titles.
    b.0.menus.clear();
    for section in ["Shows", "My list", "Movies"] {
        b.0.browse(section);
        refuse(&mut b, g);
        b.0.frame(g, 1. / 60.);
        assert_eq!(b.0.rows.len(), 1, "{section}");
        assert!(b.0.notice.is_none() && get(&b.0.data, "browse")["failed"] != true, "{section}");
    }
    b.0.show(Options(Section::Feed("news")));
    refuse(&mut b, g);
    assert!(!b.0.data.contains_key("news"));
    for p in [Options(Section::Wifi), Quick] {
        b.0.show(p);
        refuse(&mut b, g);
    }
    b.0.reconnect = Some(Instant::now() + Duration::from_secs(9));
    answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
    let jobs: Vec<_> = b.1.try_iter().collect();
    let film = jobs.iter().find(|j| j.key.starts_with("browse-")).map(|j| j.key.clone()).expect("Movies is asked for");
    let asked: Vec<_> = jobs.into_iter().map(|j| j.url).collect();
    for url in ["/catalog-list/tv", "/catalog-index/tv", "/catalog/tv", "/catalog/anime", "/picture", "/volume", "/sleep", "/status", "/wifi/state", "/bluetooth"] {
        assert_eq!(asked.iter().filter(|u| *u == url).count(), 1, "{url} is asked for once more: {asked:?}")
    }
    assert!(!asked.iter().any(|u| u.starts_with("/cmd/")));
    let shelf = json!([{"key":"tv-1","title":{"english":"Title"},"n":2,"time":60,"durationSec":120}]);
    answer(&mut b, g, &film, Ok(json!({"result":{"results":shelf,"total":1}})));
    assert!(b.0.rows.len() > 1 && b.0.rows.iter().all(|r| r.title != "No titles available"));
    // My list with a service that fails has its way to try again.
    b.0.browse("My list");
    assert_eq!(b.0.rows.len(), 1);
    answer(&mut b, g, "list-tv", Err("Service unavailable (503)".into()));
    assert!(b.0.rows[1].items.iter().any(|t| t.title == "Try again") && b.0.notice.take().is_some());
    b.0.browse("Refresh");
    b.0.data.remove("browse");
    b.0.load();
    answer(&mut b, g, "tv", Ok(json!({"result":{"trending":shelf,"rows":[{"title":"Line","items":shelf}]}})));
    answer(&mut b, g, "list-tv", Ok(json!({"ready":true,"revision":1,"items":[],"recent":shelf})));
    assert!(b.0.rows.iter().any(|r| r.title == "Continue watching"));
    // Afterwards an error is an error again.
    answer(&mut b, g, "volume", Err("Service unavailable (0/7)".into()));
    assert!(b.0.notice.take().unwrap().0.starts_with("Service unavailable"));
    // The page's titles can answer before Home does: a list opened in between is asked for with it. And the PC page's note goes.
    let (svc, jobs, replies) = Service::isolated();
    let mut b = (Shell::with_data(svc, Data::new()), jobs, replies);
    b.0.intro = intro::Intro::Done;
    b.0.recall(["settings", "config", "apps", "inputs", "wallpaper"].map(|k| (k.to_owned(), if k == "settings" { json!({"scarlet":true}) } else { json!({}) })).into());
    b.0.resume();
    refuse(&mut b, g);
    b.0.go(Pc);
    refuse(&mut b, g);
    let note = |b: &Bench| strv(&get(&b.0.data, "pc-note")["text"]).to_owned();
    assert!(note(&b).starts_with("The TV is still starting"), "{}", note(&b));
    b.0.go(Tv);
    answer(&mut b, g, "tv", Ok(json!({"result":{"trending":shelf,"rows":[]}})));
    refuse(&mut b, g);
    b.0.browse("Movies");
    assert!(!b.1.try_iter().any(|j| j.key.starts_with("browse-")));
    b.0.reconnect = Some(Instant::now() + Duration::from_secs(9));
    answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
    assert_eq!(b.1.try_iter().filter(|j| j.key.starts_with("browse-")).count(), 1);
    b.0.go(Pc);
    assert!(note(&b).is_empty(), "{}", note(&b));
    // Nobody pressed a key when the service answers: a focus on its way to another tab stays there, on the page's own tab it goes down.
    for (page, away) in [(Tv, true), (Tv, false), (Pc, true)] {
        let (svc, jobs, replies) = Service::isolated();
        let mut b = (Shell::with_data(svc, Data::new()), jobs, replies);
        b.0.intro = intro::Intro::Done;
        b.0.recall(["settings", "config", "apps", "inputs", "wallpaper"].map(|k| (k.to_owned(), if k == "settings" { json!({"scarlet":true}) } else { json!({}) })).into());
        b.0.resume();
        refuse(&mut b, g);
        b.0.go(page);
        refuse(&mut b, g);
        if page == Tv {
            b.0.browse("Movies");
            assert_eq!(b.0.at, 0)
        } else {
            // Its button says why, keeps the note and asks for nothing.
            b.0.act(Retry);
            assert!(b.0.notice.take().unwrap().0 == STARTING && !note(&b).is_empty() && b.1.try_recv().is_err());
            b.0.at = 0
        }
        if away {
            b.0.press(Key::Right)
        }
        let tab = b.0.rows[0].selected().unwrap().title.clone();
        b.0.reconnect = Some(Instant::now() + Duration::from_secs(9));
        answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
        assert_eq!((b.0.at, &b.0.rows[0].selected().unwrap().title), (0, &tab), "{page:?} {away}");
        let key = b.1.try_iter().find(|j| j.key.starts_with(if page == Tv { "browse-" } else { "pc-sections-" })).unwrap().key;
        answer(&mut b, g, &key, Ok(if page == Tv { json!({"result":{"results":shelf,"total":1}}) } else { json!({"sections":[{"key":"1","title":"Films","type":"movie"}]}) }));
        assert_eq!(b.0.at, usize::from(!away), "{page:?} {away}");
        assert_eq!(b.0.rows[0].selected().unwrap().title, tab)
    }
    println!("Pages and panels opened before the service wait quietly and are read when it is there OK");
}
/// Stillwater and Icon inputs (owner, 2026-12-24): every input and app is reached by the keys and by the pointer, on one plate or above it.
fn check_still(g: &mut Gpu) {
    for layout in ["stillwater", "icons"] {
        let mut b = bench(json!({"layouts":{"home":layout}}));
        b.0.data.get_mut("apps").unwrap()["dock"] = json!(["app-1", "app-2"]);
        b.0.go(Home);
        let settle = |b: &mut Bench, g: &mut Gpu| for _ in 0..40 { b.0.frame(g, 1. / 60.); };
        settle(&mut b, g);
        let (ports, apps) = (b.0.rows[1].items.len(), b.0.rows[2].items.len());
        assert!(ports > 1 && apps > 1 && b.0.rows.len() == 3);
        // With the focus on the apps every input is closed, and the dock stands where it stands in the other layouts.
        let mut usual = bench(json!({}));
        usual.0.data.get_mut("apps").unwrap()["dock"] = json!(["app-1", "app-2"]);
        usual.0.go(Home);
        settle(&mut usual, g);
        let of = |b: &Bench, row: usize| -> Vec<Rect> { b.0.hits.iter().filter(|h| matches!(h.1, Focus::Body(r, _) if r == row)).map(|h| h.0).collect() };
        let small = if layout == "icons" { 56. } else { 72. };
        assert!(of(&b, 1).iter().all(|q| q[2] == small), "all closed");
        assert_eq!(of(&b, 2), of(&usual, 2), "{layout}: the usual dock");
        b.0.at = 1;
        b.0.rows[1].at = 0;
        settle(&mut b, g);
        // Only the one in focus is open, and nothing lies on anything else.
        let all = of(&b, 1);
        assert!(all.len() == ports && all[0][2] >= 160. && all[1..].iter().all(|q| q[2] == small) && all.windows(2).all(|w| w[0][0] + w[0][2] < w[1][0]), "{all:?}");
        // While another one opens, the first keeps its left end and the last its right one, and no app moves.
        let (ends, dock) = (|q: &[Rect]| (q[0][0], q[q.len() - 1][0] + q[q.len() - 1][2]), of(&b, 2));
        for _ in 1..ports {
            b.0.press(Key::Right);
            for _ in 0..20 {
                b.0.frame(g, 1. / 60.);
                let now = of(&b, 1);
                assert!((ends(&now).0 - ends(&all).0).abs() < 1.5 && (ends(&now).1 - ends(&all).1).abs() < 1.5 && of(&b, 2) == dock, "{now:?}")
            }
        }
        assert_eq!((b.0.at, b.0.rows[1].at), (1, ports - 1));
        b.0.press(Key::Right);
        if layout == "stillwater" {
            // One row for the keys, and the way up leads to the header from everywhere.
            assert_eq!((b.0.at, b.0.rows[2].at), (2, 0));
            settle(&mut b, g);
            // The inputs closed again, the apps stand still.
            assert!(of(&b, 1).iter().all(|q| q[2] == small) && of(&b, 2)[1] == dock[1]);
            b.0.press(Key::Left);
            assert_eq!((b.0.at, b.0.rows[1].at), (1, ports - 1));
            b.0.press(Key::Up);
            assert_eq!(b.0.at, 0);
            b.0.press(Key::Down);
            assert_eq!(b.0.at, 1);
            b.0.press(Key::Right);
            b.0.press(Key::Up);
            assert_eq!(b.0.at, 0);
            b.0.press(Key::Down);
            assert_eq!(b.0.at, 2);
            b.0.press(Key::Down);
            assert_eq!(b.0.page, Apps);
            b.0.go(Home);
            // The same input opens as before.
            assert_eq!(b.0.rows[1].at, ports - 1);
            // The Input button goes to the inputs and back, without a panel.
            for (from, to) in [(0, 1), (1, 2), (2, 1)] {
                b.0.at = from;
                b.0.press(Key::Inputs);
                assert!(b.0.at == to && b.0.menus.is_empty())
            }
            // An input that only the picker has: the second press opens it, the third closes it.
            let two = b.0.data["inputs"].clone();
            b.0.data.get_mut("inputs").unwrap()["inputs"].as_array_mut().unwrap().push(json!({"id":"com.webos.app.hdmi4","port":4,"connected":true}));
            b.0.press(Key::Inputs);
            assert!(b.0.at == 1 && b.0.menus.iter().any(|m| m.kind == Inputs && m.groups[0].items.iter().any(|t| t.action == Launch("com.webos.app.hdmi4".into()))));
            b.0.press(Key::Inputs);
            settle(&mut b, g);
            assert!(b.0.at == 1 && b.0.menus.is_empty());
            b.0.data.insert("inputs".into(), two);
        } else {
            assert_eq!((b.0.at, b.0.rows[1].at), (1, ports - 1));
            b.0.press(Key::Down);
            assert_eq!(b.0.at, 2);
            b.0.press(Key::Up);
            assert_eq!((b.0.at, b.0.rows[1].at), (1, ports - 1));
            b.0.press(Key::Inputs);
            assert!(b.0.menus.iter().any(|m| m.kind == Inputs));
            b.0.press(Key::Inputs);
            settle(&mut b, g);
            assert!(b.0.menus.is_empty())
        }
        // The last app can be seen whole, with an input open too.
        b.0.at = 2;
        b.0.rows[2].at = apps - 1;
        settle(&mut b, g);
        let last = b.0.hits.iter().find(|h| h.1 == Focus::Body(2, apps - 1)).unwrap().0;
        assert!(last[0] >= 0. && last[0] + last[2] <= 1920. && last[1] + last[3] <= 1060., "{last:?}")
    }
    // Without inputs the plate holds the apps alone.
    let mut b = bench(json!({"layouts":{"home":"stillwater"}}));
    b.0.data.insert("inputs".into(), json!({"inputs":[]}));
    b.0.go(Home);
    b.0.frame(g, 1. / 60.);
    assert_eq!(b.0.rows.len(), 2);
    b.0.at = 1;
    b.0.press(Key::Up);
    assert_eq!(b.0.at, 0);
    println!("Stillwater and Icon inputs OK");
}
/// The dynamic header (owner, 2026-12-23): Home and the button at the edge stay where they are on every page, the words, the tools and
/// the clock change, and every one of them can be reached, on either side.
fn check_dynamic(g: &mut Gpu) {
    let settle = |b: &mut Bench, g: &mut Gpu| {
        for _ in 0..40 {
            b.0.frame(g, 1. / 60.);
        }
    };
    let sections = json!({"sections":[{"key":"3","title":"Torrents"},{"key":"4","title":"Torrent TV"},{"key":"1","title":"Movies"}]});
    let films = |n: u32| json!({"total":n,"items":(0..n).map(|i| json!({"key":(500 + i).to_string(),"type":"movie","title":format!("Film {i}")})).collect::<Vec<_>>()});
    for (side, merged) in [("right", false), ("left", false), ("right", true), ("left", true)] {
        for home in ["", "crimson", "tempest"] {
            let name = format!("{home} {side} {merged}");
            let mut b = bench(json!({"dynamicHeader":true,"barSide":side,"clockMerged":merged,"layouts":{"home":home,"pc":"crimson","tv":"crimson"},"hiddenLauncherApps":["app-2"]}));
            b.0.data.insert("anime".into(), b.0.data["tv"].clone());
            b.0.update_clock(true);
            b.0.go(Home);
            settle(&mut b, g);
            let at = |b: &Bench, j: usize| b.0.hits.iter().find(|h| h.1 == Focus::Body(0, j)).map(|h| h.0).unwrap();
            let middle = |q: Rect| (q[0] + q[2] / 2., q[1] + q[3] / 2.);
            let quick = b.0.rows[0].items.len() - 1;
            let (word, button) = (at(&b, 0), at(&b, quick));
            for page in [Tv, Anime, Pc] {
                b.0.go(page);
                if page == Pc {
                    let key = b.0.pc.pending.clone();
                    answer(&mut b, g, &key, Ok(sections.clone()));
                    let key = b.0.pc.pending.clone();
                    answer(&mut b, g, &key, Ok(films(30)))
                }
                // Half way there nothing breaks, and at the end Home and the button are where they were.
                settle(&mut b, g);
                let row = &b.0.rows[0];
                let last = header_end(row) - 1;
                assert!(matches!(row.items[0].action, Go(Home)) && row.items[1].title == "Home" && row.items[1].checked, "{name} {page:?}");
                assert_eq!(row.items[last - 2..=last].iter().map(|t| t.glyph).collect::<Vec<_>>(), ["media-search", "media-refresh", "media-settings"]);
                assert_eq!((at(&b, 1), middle(at(&b, last))), (word, middle(button)), "{name} {page:?}");
                // Nothing lies on anything else, and all of it is on the screen.
                let hits: Vec<_> = (0..=last).map(|j| at(&b, j)).collect();
                for (i, a) in hits.iter().enumerate() {
                    assert!(a[0] >= 0. && a[0] + a[2] <= 1920.);
                    assert!(hits.iter().skip(i + 1).all(|c| a[0] + a[2] <= c[0] + 0.5 || c[0] + c[2] <= a[0] + 0.5), "{name} {page:?} {i}: {hits:?}")
                }
                // Right goes through them as they stand on the screen.
                b.0.at = 0;
                b.0.rows[0].at = (0..=last).min_by(|a, c| hits[*a][0].total_cmp(&hits[*c][0])).unwrap();
                for _ in 0..last {
                    let x = hits[b.0.rows[0].at][0];
                    b.0.press(Key::Right);
                    assert!(hits[b.0.rows[0].at][0] > x, "{name} {page:?}")
                }
                // The arrow leads to the launcher.
                b.0.rows[0].at = 0;
                b.0.press(Key::Ok);
                assert_eq!(b.0.page, Home);
                settle(&mut b, g);
                assert_eq!((at(&b, 0), at(&b, quick)), (word, button))
            }
            b.0.go(Apps);
            settle(&mut b, g);
            let n = b.0.rows[0].items.len();
            assert!(matches!(b.0.rows[0].items[n - 2].action, HiddenApps) && at(&b, n - 1) == button);
            assert!((at(&b, n - 2)[0] - button[0]).abs() > 50. && b.0.rows[1..].iter().flat_map(|r| &r.items).all(|t| !matches!(t.action, HiddenApps)));
            b.0.at = 0;
            b.0.rows[0].at = n - 2;
            b.0.press(Key::Ok);
            assert_eq!(b.0.context_menu.as_ref().unwrap().items.len(), 1)
        }
    }
    // Turning round half way: the same way back, without a jump.
    let mut b = bench(json!({"dynamicHeader":true}));
    b.0.go(Home);
    settle(&mut b, g);
    for frames in [4, 8, 12] {
        b.0.go(Tv);
        for _ in 0..frames {
            b.0.frame(g, 1. / 60.);
        }
        let before = b.0.bar.words();
        b.0.go(Home);
        b.0.frame(g, 0.);
        let after = b.0.bar.words();
        assert_eq!(before.len(), after.len());
        for (a, c) in before.iter().zip(&after) {
            assert!(a.0 == c.0 && a.1.iter().zip(&c.1).all(|(x, y)| (x - y).abs() < 0.02), "{frames}: {a:?} {c:?}")
        }
        settle(&mut b, g)
    }
    // The page itself comes in by the clock.
    std::thread::sleep(Duration::from_millis(250));
    b.0.frame(g, 1. / 60.);
    assert!(!b.0.frame(g, 1. / 60.), "at rest");
    // Switched on over the PC page, with a header of three buttons: its rows change at once.
    let mut b = bench(json!({"dynamicHeader":false,"headerHidden":["tv","anime","apps","walls"]}));
    b.0.go(Pc);
    settle(&mut b, g);
    for on in [true, false, true] {
        b.0.act(Save("dynamicHeader", json!(on)));
        assert_eq!(matches!(b.0.rows[0].items[0].action, Go(Home)) && b.0.rows[0].items[0].glyph == "media-back", on);
        settle(&mut b, g)
    }
    // Prime Video has chips under the header: with the button at the left all of them are reached, and so are the words.
    let mut b = bench(json!({"dynamicHeader":true,"barSide":"left","scarletTvPrefs":{"layout":"Prime Video"}}));
    b.0.go(Tv);
    settle(&mut b, g);
    let (tabs, all) = (header_end(&b.0.rows[0]), b.0.rows[0].items.len());
    assert!(all > tabs);
    b.0.at = 0;
    b.0.rows[0].at = tabs - 1;
    let mut seen = HashSet::new();
    for _ in 0..tabs {
        seen.insert(b.0.rows[0].at);
        b.0.press(Key::Right)
    }
    assert_eq!(seen.len(), tabs, "from the settings through every word");
    b.0.rows[0].at = tabs;
    for j in tabs..all {
        assert_eq!(b.0.rows[0].at, j);
        b.0.press(Key::Right)
    }
    println!("The dynamic header: Home and the button never move, every word and tool can be reached, on both sides OK")
}
/// Header mode: Glass header or Blend, for the launcher and each page by itself, and from each page's own settings.
fn check_header_mode(g: &mut Gpu) {
    let mut b = bench(json!({"dynamicHeader":true,"themes":{"anime":"midnight","tv":"midnight"},"layouts":{"tv":"crimson"}}));
    b.0.data.insert("anime".into(), b.0.data["tv"].clone());
    crate::model::dress(&mut b.0.data);
    let mode = |b: &Bench, p| crate::model::header_mode(&b.0.data, p);
    assert_eq!([Home, Pc, Tv, Anime].map(|p| mode(&b, p)), ["glass", "glass", "glass", "blend"], "as each had it before");
    for (page, sub, id) in [(Pc, "pc-tab", "header.pc"), (Tv, "tv-look", "header.tv"), (Anime, "anime-look", "header.anime"), (Home, "header", "header.home")] {
        let at = [Home, Pc, Tv, Anime].iter().position(|p| *p == page).unwrap();
        let row = crate::settings::sub(&b.0.data, sub);
        assert!(row.items.iter().any(|t| t.action == Choice(id)), "{sub}");
        b.0.go(page);
        for v in ["blend", "glass", "blend"] {
            let before = [Home, Pc, Tv, Anime].map(|p| mode(&b, p));
            quiet(&mut b);
            b.0.store(id, v);
            assert_eq!(b.1.try_iter().find(|j| j.url == "/settings").unwrap().body.unwrap()["headerModes"][&id[7..]], v);
            for (i, p) in [Home, Pc, Tv, Anime].into_iter().enumerate() {
                assert_eq!(mode(&b, p), if i == at { v } else { before[i] }, "only its own")
            }
            for _ in 0..30 {
                b.0.frame(g, 1. / 60.);
            }
            assert_eq!(b.0.bar.on_glass(), v == "glass")
        }
    }
    // Without the dynamic header they rest and say why.
    let b = bench(json!({"dynamicHeader":false}));
    assert!(crate::settings::sub(&b.0.data, "header").items[1..5].iter().all(|t| t.dim && matches!(t.action, Say(_))));
    // A mode chosen before rests too where the launcher still has this header.
    let mut b = bench(json!({"dynamicHeader":false,"clockMerged":true,"headerModes":{"home":"blend"}}));
    for page in [Home, Apps] {
        b.0.go(page);
        for _ in 0..30 {
            b.0.frame(g, 1. / 60.);
        }
        assert!(b.0.bar.on_glass())
    }
    println!("Header mode: Glass header and Blend, each page by itself OK")
}
/// The clock's parts in Quick Settings and Home's large clock can each be switched off, in every design.
fn check_clock_parts(g: &mut Gpu) {
    for quick in ["glass", "crimson", "tempest"] {
        for off in 0..8 {
            for city in ["", "Asia/Tokyo"] {
                let has = |bit: i32| off & bit == 0;
                let mut b = bench(json!({"layouts":{"quick":quick,"home":"tempest"},"ccTime":has(1),"ccDate":has(2),"clockDate":has(4),"ccClockZone":city}));
                b.0.update_clock(true);
                b.0.go(Home);
                b.0.frame(g, 1. / 60.);
                b.0.show(Quick);
                quiet(&mut b);
                b.0.frame(g, 1. / 60.);
                let c = &b.0.clock;
                assert_eq!([!c.quick_time.is_empty(), !c.quick_date.is_empty(), !c.date.is_empty(), !c.quick.is_empty()], [has(1), has(2), has(4), !city.is_empty()]);
                assert!(!c.time.is_empty(), "Home keeps the time");
                assert_eq!(b.0.clock_taken(), quick != "glass" && has(1), "one clock stays");
                // The first row of tiles stays clear of what stands above it.
                let first = b.0.drawer.buttons.iter().filter(|b| b.group == "grid").map(|b| b.q[1]).fold(f32::MAX, f32::min);
                let lines = f32::from(u8::from(has(2))) + f32::from(u8::from(!city.is_empty()));
                if quick == "crimson" {
                    assert!(first >= if has(1) && lines == 2. { 136. } else { 112. })
                }
            }
        }
    }
    // Over another application too, with the switch and not a minute later.
    let mut b = bench(json!({"layouts":{"quick":"crimson"},"ccClockZone":"Asia/Tokyo"}));
    b.0.open_panel();
    b.0.keep_panel(true);
    answer(&mut b, g, "panel-idle", Ok(json!({"key":"quick","session":"12-3","version":1,"glass":false})));
    assert!(!b.0.clock.quick_time.is_empty());
    b.0.act(Save("ccTime", json!(false)));
    assert!(b.0.clock.quick_time.is_empty());
    let cfg = b.0.data["settings"].clone();
    answer(&mut b, g, "settings", Ok(cfg));
    assert!(b.0.clock.quick_time.is_empty());
    let row = |cfg, id| crate::settings::sub(&bench(cfg).0.data, id).items;
    assert!(row(json!({}), "clock").iter().any(|t| t.dim), "no large clock, no date to switch");
    assert!(row(json!({"layouts":{"home":"crimson"}}), "clock").iter().all(|t| !t.dim));
    assert!(row(json!({"layouts":{"home":"crimson"},"clockMerged":true}), "clock").iter().any(|t| t.dim));
    assert_eq!(row(json!({}), "clock-quick").len(), 4);
    println!("Quick Settings without time, date, temperature or city, and Home's date OK")
}
/// "Square corners" of Quick Settings and of the picker: chosen, saved, drawn, and nothing after them is square too.
fn check_square(g: &mut Gpu) {
    let mut b = bench(json!({}));
    b.0.go(Home);
    quiet(&mut b);
    b.0.store("layouts.quick", "square");
    let sent = b.1.try_iter().find(|j| j.url == "/settings").unwrap().body.unwrap();
    assert_eq!(sent["squares"]["quick"], true);
    assert_eq!(crate::settings::current(&b.0.data, "layouts.quick"), "square");
    b.0.show(Quick);
    assert!(b.0.drawer.square && !b.0.drawer.deck && !b.0.drawer.card);
    b.0.frame(g, 1. / 60.);
    assert!(!g.square);
    b.0.data.get_mut("settings").unwrap()["squares"]["picker"] = json!(true);
    b.0.menus.clear();
    b.0.show(Inputs);
    b.0.frame(g, 1. / 60.);
    assert!(!g.square);
    b.0.store("layouts.quick", "");
    assert_eq!(crate::settings::current(&b.0.data, "layouts.quick"), "");
    println!("Square corners of Quick Settings and the picker OK")
}
/// What the last check of 0.4.2 found: BACK out of a search, a search and a refresh while the PC is off, where the focus goes.
fn check_pc_ways(g: &mut Gpu) {
    let open = || {
        let mut b = bench(json!({"dynamicHeader":true}));
        b.0.go(Pc);
        b
    };
    let sections = || json!({"sections":[{"key":"3","title":"Torrents"},{"key":"4","title":"Torrent TV"}]});
    let next = |b: &mut Bench, g: &mut Gpu, v: Result<Value, String>| {
        let key = b.0.pc.pending.clone();
        assert!(!key.is_empty());
        answer(b, g, &key, v)
    };
    // The libraries come while the viewer is on a button: it keeps the focus.
    let mut b = open();
    let tool = b.0.rows[0].items.iter().position(|t| t.title == "Settings").unwrap();
    (b.0.at, b.0.rows[0].at) = (0, tool);
    next(&mut b, g, Ok(sections()));
    assert_eq!((b.0.at, b.0.rows[0].selected().unwrap().title.as_str()), (0, "Settings"));
    // BACK on what was found: the first library, and only then Home.
    b.0.search_pc("blue".into());
    next(&mut b, g, Ok(json!({"total":1,"items":[{"type":"movie","key":"1","title":"Blue"}]})));
    b.0.press(Key::Back);
    assert!(b.0.page == Pc && b.0.pc.query.is_empty());
    assert!(b.0.pc.pending.starts_with("pc-items-"));
    b.0.press(Key::Back);
    assert!(b.0.page == Home);
    // The PC is off: the note's button has the focus, a search says why it finds nothing.
    let mut b = open();
    next(&mut b, g, Err("Service unavailable (502/0)".into()));
    assert!(b.0.data.contains_key("pc-note") && b.0.at == 1);
    b.0.notice = None;
    b.0.search_pc("blue".into());
    assert!(b.0.notice.is_some() && b.0.data.contains_key("pc-note"));
    // A refresh that fails is not tried four times more.
    let mut b = open();
    next(&mut b, g, Ok(sections()));
    next(&mut b, g, Ok(json!({"total":1,"items":[{"type":"movie","key":"1","title":"Blue"}]})));
    b.0.pc_action(PcSync);
    assert!(b.0.pc.again.is_some());
    answer(&mut b, g, "sync", Err("Service unavailable (502/0)".into()));
    assert!(b.0.pc.again.is_none());
    // Out of Blue Crimson into the Dynamic Default: its layouts are not asked away again.
    let mut b = bench(json!({"overallTheme":"crimson","layouts":{"tv":"crimson","pc":"crimson"}}));
    b.0.store("overallTheme", "dynamic");
    assert!(!b.0.menus.iter().any(|m| m.kind == Options(Section::Ask("skin-off"))));
    println!("PC: BACK out of a search, the PC switched off, and the focus OK")
}
/// The PC page with the dynamic header: libraries as words, a search in all of them, and a look for new files.
fn check_pc_tools(g: &mut Gpu) {
    let mut b = bench(json!({"dynamicHeader":true}));
    let films = |from: u32, n: u32| json!({"total":n,"items":(from..from + n).map(|i| json!({"key":i.to_string(),"type":"movie","title":format!("Film {i}")})).collect::<Vec<_>>()});
    b.0.go(Pc);
    let next = |b: &mut Bench, g: &mut Gpu, v: Value| {
        let key = b.0.pc.pending.clone();
        assert!(!key.is_empty());
        answer(b, g, &key, Ok(v))
    };
    next(&mut b, g, json!({"sections":[{"key":"3","title":"Torrents"},{"key":"4","title":"Torrent TV"}]}));
    next(&mut b, g, films(500, 12));
    let words = |b: &Bench| b.0.rows[0].items.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
    assert_eq!(words(&b), ["Back to Home", "Home", "Torrent TV", "Search", "Check the PC for new files", "Settings"]);
    assert!(b.0.at == 1 && matches!(b.0.rows[1].items[0].action, PcTitle(..)), "the titles have the focus, and no row of libraries stands above them");
    // Up to the words, and another library.
    b.0.press(Key::Up);
    assert_eq!(b.0.at, 0);
    b.0.rows[0].at = 2;
    quiet(&mut b);
    b.0.pc.pending.clear();
    b.0.press(Key::Ok);
    assert!(b.1.try_recv().unwrap().url.starts_with("/plex/items?section=4"));
    assert_eq!((b.0.at, b.0.rows[0].at, b.0.rows.len()), (0, 2, 1));
    next(&mut b, g, films(600, 3));
    assert_eq!((b.0.at, b.0.rows[0].at), (1, 2));
    // Search: typed on Scarlet's keyboard, asked of every library, shown instead of one.
    b.0.at = 0;
    b.0.rows[0].at = 3;
    b.0.press(Key::Ok);
    assert!(b.0.menus.last().is_some_and(|m| m.kind == Keyboard));
    b.0.data.insert("name-draft".into(), json!("blue river"));
    quiet(&mut b);
    b.0.typed();
    assert_eq!(b.1.try_iter().last().unwrap().url, "/plex/search?query=blue%20river");
    next(&mut b, g, json!({"total":1,"items":[{"type":"torrentShow","key":"blueriver:","title":"Blue River","section":"3"}]}));
    assert!(b.0.pc.query == "blue river" && b.0.rows[1].items.len() == 1 && !b.0.rows[0].items.iter().any(|t| t.checked));
    b.0.at = 1;
    b.0.rows[1].at = 0;
    quiet(&mut b);
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_iter().last().unwrap().url, "/plex/episodes?section=3&group=blueriver%3A", "in the library it lies in");
    b.0.press(Key::Back);
    // Refresh: the PC looks, and the titles are read again while the page stays as it is.
    b.0.rows[0].at = 1;
    b.0.at = 0;
    b.0.pc.cancel();
    b.0.press(Key::Ok);
    next(&mut b, g, films(500, 12));
    b.0.at = 0;
    b.0.rows[0].at = 4;
    quiet(&mut b);
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_iter().map(|j| j.url).collect::<Vec<_>>(), ["/plex/refresh"]);
    assert_eq!(b.0.rows.len(), 3, "nothing goes away meanwhile");
    b.0.pc_soon();
    b.0.update(g).unwrap();
    let asked = b.1.try_iter().map(|j| j.url).collect::<Vec<_>>();
    assert!(asked.iter().any(|u| u.starts_with("/plex/items?section=3&start=0") && u.ends_with("&fresh=1")), "{asked:?}");
    next(&mut b, g, films(499, 13));
    assert!(b.0.rows[1].items[0].title == "Film 499" && b.0.at == 0 && b.0.rows[0].at == 4);
    // New files come first: the focus stays on its title.
    b.0.at = 1;
    b.0.rows[1].at = 3;
    let on = b.0.rows[1].items[3].title.clone();
    b.0.pc_soon();
    b.0.update(g).unwrap();
    next(&mut b, g, films(498, 14));
    assert_eq!((b.0.rows[1].selected().unwrap().title.clone(), b.0.rows[1].at), (on, 4));
    b.0.at = 0;
    // Its settings open over it, for the PC page alone; none of them leaves Scarlet but the last.
    b.0.rows[0].at = 5;
    b.0.press(Key::Ok);
    assert_eq!(b.0.menus.last().unwrap().kind, Launcher);
    assert_eq!(b.0.menus[0].groups.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["Look", "Files & player"]);
    let page = crate::settings::sub(&b.0.data, "pc-tab");
    assert_eq!(page.items.iter().filter(|t| matches!(t.action, PcSettings)).count(), 1);
    assert!(!page.items.iter().any(|t| matches!(t.action, Sub("layouts" | "themes"))));
    assert_eq!(page.items.iter().take(3).map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Layout", "Theme", "Header mode"]);
    for (key, title) in [("layouts.pc", "PC layout"), ("themes.pc", "PC theme")] {
        assert_eq!(crate::customize::options(&b.0.data, Section::Pick(key)).title, title)
    }
    // Known ahead: the header has all its words from the first picture on, and the titles take the focus when they come.
    let mut b = bench(json!({"dynamicHeader":true}));
    b.0.go(Home);
    quiet(&mut b);
    answer(&mut b, g, "home", Ok(json!({"scarlet":true})));
    assert!(b.1.try_iter().any(|j| j.url == "/plex/sections"));
    let sections = json!({"sections":[{"key":"3","title":"Torrents"},{"key":"4","title":"Torrent TV"}]});
    answer(&mut b, g, "libraries", Ok(sections.clone()));
    b.0.go(Pc);
    assert_eq!(words(&b)[..3], ["Back to Home", "Home", "Torrent TV"]);
    assert!(b.0.at == 0 && b.0.rows[0].at == 1 && b.0.rows[0].items[1].checked);
    next(&mut b, g, sections);
    next(&mut b, g, films(500, 12));
    assert_eq!((b.0.at, b.0.rows[1].items.len()), (1, 8));
    // The PC was off when its page was opened, and is on by now: the libraries come on Home, and the page opens without its note.
    let mut b = bench(json!({"dynamicHeader":true,"keepPlaces":true}));
    b.0.go(Pc);
    let key = b.0.pc.pending.clone();
    answer(&mut b, g, &key, Err("Service unavailable (502/0)".into()));
    b.0.go(Home);
    b.0.notice = None;
    b.0.pc_ahead();
    answer(&mut b, g, "libraries", Err("Service unavailable (502/0)".into()));
    assert!(b.0.notice.is_none(), "nobody asked for it on Home");
    b.0.pc_ahead();
    answer(&mut b, g, "libraries", Ok(json!({"sections":[{"key":"3","title":"Torrents"}]})));
    b.0.go(Pc);
    b.0.frame(g, 1. / 60.);
    assert!(!b.0.data.contains_key("pc-note"));
    println!("PC: libraries in the header, search in all of them, new files and its own settings OK")
}
/// The Dynamic Default: one choice under themes, one under all layouts; ReAnime and ReWatched are in no list of apps.
fn check_default_look() {
    let mut b = bench(json!({"overallTheme":"dynamic","hiddenLauncherApps":["io.github.kurrokin.reanime","io.github.kurrokin.rewatched"]}));
    assert_eq!(crate::model::theme(get(&b.0.data, "settings")), "aurora");
    assert!(crate::settings::choices("overallTheme", &Value::Null).contains(&("dynamic", "Dynamic Default")));
    assert!(!crate::settings::choices("themes.tv", &Value::Null).iter().any(|c| c.0 == "dynamic"));
    quiet(&mut b);
    b.0.store("layouts.all", "dynamic");
    assert_eq!(crate::settings::current(&b.0.data, "layouts.all"), "dynamic");
    b.0.data.insert("apps".into(), json!({"apps":[{"id":"io.github.kurrokin.reanime","title":"ReAnime"},{"id":"io.github.kurrokin.rewatched","title":"ReWatched"},{"id":"app-1","title":"One"}],"dock":["io.github.kurrokin.reanime","app-1"]}));
    for page in [Home, Apps] {
        b.0.go(page);
        assert!(b.0.rows.iter().flat_map(|r| &r.items).all(|t| !t.title.starts_with("Re") && !matches!(t.action, HiddenApps)), "{page:?}")
    }
    for s in [Section::Hidden, Section::AddApp] {
        b.0.show(Options(s));
        assert!(b.0.menus.last().unwrap().groups.iter().flat_map(|r| &r.items).all(|t| !t.title.starts_with("Re")));
        b.0.menus.clear()
    }
    println!("Dynamic Default, and two apps that no list shows OK")
}
/// The wallpaper icon beside the power button (owner, 2026-12-23): OK holds it, ◀ ▶ change the wallpaper, OK again opens the gallery, unless
/// the wallpaper was changed.
fn check_wall_icon(g: &mut Gpu) {
    for layout in ["", "tempest", "crimson"] {
        let mut b = bench(json!({"layouts":{"quick":layout}}));
        b.0.go(Home);
        b.0.show(Quick);
        let icon = b.0.drawer.buttons.iter().position(|b| b.id == "wallTop").unwrap();
        let q = |id: &str| b.0.drawer.buttons.iter().find(|b| b.id == id).unwrap().q;
        let ([x, y, w, _], [px, py, pw, _]) = (q("wallTop"), q("screenOff"));
        assert!(y == py && w == pw && (x + w - px).abs().min((px + pw - x).abs()) <= 12., "{layout}: next to the power button");
        b.0.drawer.at = icon;
        quiet(&mut b);
        let sent = |b: &Bench| b.1.try_iter().filter(|j| j.url == "/wallpaper").map(|j| j.body.unwrap()).collect::<Vec<_>>();
        let quick = |b: &Bench| b.0.menus.last().is_some_and(|m| m.kind == Quick);
        // The deck has it in its bottom corner. Not pressed yet: the arrows move the focus.
        let away = if layout == "tempest" { Key::Up } else { Key::Down };
        b.0.press(away);
        assert!(b.0.drawer.at != icon && sent(&b).is_empty());
        b.0.drawer.at = icon;
        b.0.press(Key::Ok);
        assert!(b.0.drawer.adjusting);
        for (key, dir) in [(Key::Right, 1), (Key::Left, -1)] {
            b.0.press(key);
            assert_eq!((b.0.drawer.at, sent(&b)), (icon, vec![json!({"direction":dir})]));
            answer(&mut b, g, "wallpaper", Ok(json!({"id":"w","url":"/wallpaper.jpg?id=w"})));
            assert!(b.0.drawer.adjusting && b.0.drawer.at == icon)
        }
        // Changed: OK keeps it, and Back only lets go.
        b.0.press(Key::Ok);
        assert!(!b.0.drawer.adjusting && quick(&b));
        b.0.press(Key::Ok);
        b.0.press(Key::Back);
        assert!(!b.0.drawer.adjusting && quick(&b));
        b.0.press(Key::Ok);
        b.0.press(away);
        assert!(!b.0.drawer.adjusting && b.0.drawer.at != icon);
        // Pressed twice without a change: the gallery.
        b.0.drawer.at = icon;
        b.0.press(Key::Ok);
        b.0.press(Key::Ok);
        assert!(b.0.page == Walls && !b.0.drawer.adjusting, "{layout}")
    }
    println!("The wallpaper icon beside the power button in all three designs OK")
}
/// TV's tabs stand at the left edge, search and the rest at the right one, on the first page and in lists; Anime's stay.
fn check_tabs(g: &mut Gpu) {
    for layouts in [json!({}), json!({"tv":"crimson","anime":"crimson"})] {
        let mut b = bench(json!({"overallTheme":"glass","theme":"glass","layouts":layouts}));
        b.0.data.insert("anime".into(), json!({"result":{"trending":[],"rows":[]}}));
        for (page, list) in [(Tv, false), (Tv, true), (Anime, false)] {
            // Some of Anime's other designs have their tabs at the left anyway.
            if page == Anime && !crate::model::crimson(get(&b.0.data, "settings"), "anime") {
                continue;
            }
            b.0.go(page);
            quiet(&mut b);
            if list {
                b.0.data.insert("provider".into(), json!({"key":"netflix","name":"A service with a long name"}));
                b.0.browse("Provider");
                quiet(&mut b)
            }
            b.0.at = 0;
            b.0.frame(g, 1. / 60.);
            let n = b.0.rows[0].items.iter().position(|t| matches!(t.action, Channel(_))).unwrap_or(b.0.rows[0].items.len());
            let place = |j: usize| b.0.hits.iter().find(|h| h.1 == Focus::Body(0, j)).unwrap().0;
            let (first, tabs, tools, last) = (place(0), place(n - 4), place(n - 3), place(n - 1));
            assert!(tabs[0] + tabs[2] < tools[0] && last[0] + last[2] <= 1824., "{page:?} {list}");
            assert_eq!(first[0] < 110., page == Tv, "{page:?} {list} {first:?}");
            if page == Tv {
                assert!(tools[0] > 1660.)
            }
        }
    }
    println!("TV's tabs at the left, search at the right, Anime as before OK");
}
/// AirPlay and the like as tiles with a page of their own, the ••• button, and the question before LG's settings.
fn check_cast(g: &mut Gpu) {
    fn row(b: &Bench) -> &Row {
        b.0.menus.last().unwrap().current()
    }
    let state = |on: bool| json!({"airplay":{"available":true,"enabled":on},"chromecast":{"available":true,"enabled":on},"miracast":{"available":false},"discovery":{"available":true,"enabled":on},"voice":{"available":true,"enabled":on},"webos":{"available":true,"enabled":on}});
    // A viewer who chose their tiles before these came gets them once; taking one away keeps it away.
    let old = json!({"ccGridShown":["wifi"],"ccFeatureButtonsManaged":true,"ccPixelButtonsManaged":true,"ccDimButtonManaged":true});
    assert_eq!(crate::customize::shown(&old, true), ["wifi", "airplayBig", "chromecastBig", "miracastBig", "discoveryBig"].map(|v| json!(v)));
    let mut new = old.clone();
    for (k, v) in crate::customize::visibility(&old, true, "airplayBig").as_object().unwrap() {
        new[k] = v.clone()
    }
    assert_eq!(crate::customize::shown(&new, true), ["wifi", "chromecastBig", "miracastBig", "discoveryBig"].map(|v| json!(v)));
    for layouts in [json!({}), json!({"quick":"crimson"}), json!({"quick":"tempest"})] {
        let mut cfg = new.clone();
        cfg["layouts"] = layouts;
        cfg["ccGridShown"] = json!(["wifi", "airplayBig", "discoveryBig", "voiceBig"]);
        let mut b = bench(cfg);
        b.0.data.insert("features".into(), state(false));
        b.0.show(Quick);
        b.0.frame(g, 1. / 60.);
        quiet(&mut b);
        let press = |b: &mut Bench, id: &str| {
            b.0.drawer.at = b.0.drawer.buttons.iter().position(|v| v.id == id).unwrap();
            b.0.press(Key::Ok)
        };
        // The voice service has no page: OK is its switch. One that is still under way keeps the next from being lost.
        press(&mut b, "voiceBig");
        assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"id":"voice","enabled":true}));
        for on in [true, false, true] {
            b.0.act(Connection("discovery".into(), on))
        }
        assert!(b.1.try_recv().is_err() && b.0.drawer.buttons.iter().any(|v| v.id == "discoveryBig" && v.on));
        answer(&mut b, g, "features", Ok(state(false)));
        assert_eq!(get(&b.0.data, "features")["discovery"]["enabled"], true, "drawn as wished");
        assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"id":"discovery","enabled":true}));
        answer(&mut b, g, "features", Ok(state(false)));
        assert!(b.1.try_recv().is_err());
        // Devices switched on behind another switch: looked for once the TV has done it, not before.
        b.0.act(Connection("voice".into(), true));
        b.0.show(Options(Section::Cast("discovery")));
        b.0.act(Connection("discovery".into(), true));
        b.1.try_iter().for_each(drop);
        answer(&mut b, g, "features", Ok(state(false)));
        assert!(!b.1.try_iter().any(|j| j.url.starts_with("/connections")));
        answer(&mut b, g, "features", Ok(state(true)));
        assert!(b.1.try_iter().any(|j| j.url == "/connections?id=discovery"));
        b.0.back();
        b.0.data.insert("features".into(), state(false));
        b.0.drawer.rebuild(&b.0.data);
        quiet(&mut b);
        press(&mut b, "airplayBig");
        b.0.frame(g, 1. / 60.);
        assert_eq!(b.0.menus.last().unwrap().kind, Options(Section::Cast("airplay")));
        assert!(!b.1.try_iter().any(|j| j.url.starts_with("/connections")), "nothing to read while it is off");
        assert!(row(&b).items[0].toggle && !row(&b).items[0].checked && row(&b).at == 1);
        b.0.wait.clear();
        b.0.press(Key::Ok);
        assert_eq!(b.1.try_recv().unwrap().body.unwrap(), json!({"id":"airplay","enabled":true}));
        answer(&mut b, g, "features", Ok(state(true)));
        assert_eq!(b.1.try_recv().unwrap().url, "/connections?id=airplay");
        answer(&mut b, g, "connection-airplay", Ok(json!({"id":"airplay","name":"My TV"})));
        b.0.frame(g, 1. / 60.);
        assert!(crate::shell::system::cast_help(&b.0.data, "airplay").contains("“My TV”") && row(&b).items[0].checked);
        assert_eq!(row(&b).items.last().unwrap().action, Launch("airplay".into()));
        b.0.press(Key::Back);
        assert_eq!(b.0.menus.last().unwrap().kind, Quick);
        quiet(&mut b);
        press(&mut b, "discoveryBig");
        assert!(b.1.try_iter().any(|j| j.url == "/connections?id=discovery"));
        assert!(row(&b).items[1].title.starts_with("Looking"));
        // The answer of a page that was left changes nothing here.
        answer(&mut b, g, "connection-airplay", Err("Service unavailable (0/28)".into()));
        assert!(row(&b).items[1].title.starts_with("Looking"));
        answer(&mut b, g, "connection-discovery", Ok(json!({"id":"discovery","devices":[{"name":"Router","kind":"Router"},{"name":"NAS","kind":"Media server"}]})));
        assert_eq!(row(&b).items.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Devices", "Router", "NAS", "LG Home Hub"]);
        b.0.press(Key::Back);
        b.0.press(Key::Back);
    }
    // The ••• button: TV settings, pressed again away. What they do not have asks before LG's own, unless that is switched off.
    let mut b = bench(json!({}));
    b.0.show_television();
    b.0.frame(g, 1. / 60.);
    assert_eq!(b.0.menus.last().unwrap().kind, Television);
    quiet(&mut b);
    let lg = Options(Section::Ask("lg"));
    // A switch the TV did not take goes back, and its state is read again.
    b.0.data.insert("features".into(), state(false));
    b.0.act(Connection("airplay".into(), true));
    b.1.try_recv().unwrap();
    answer(&mut b, g, "features", Err("Service unavailable (500)".into()));
    assert_eq!(b.1.try_recv().map(|j| (j.url, j.body.is_none())).unwrap(), ("/connection-features".into(), true));
    assert!(b.0.notice.take().unwrap().0.contains("did not switch"));
    quiet(&mut b);
    answer(&mut b, g, "tvset", Err("Service unavailable (503)".into()));
    assert_eq!(b.0.menus.last().unwrap().kind, lg);
    b.0.press(Key::Ok);
    b.0.frame(g, 1. / 60.);
    assert_eq!((b.0.menus.last().unwrap().kind, b.1.try_recv().is_err()), (Television, true), "Cancel has the focus");
    // Not again at once.
    answer(&mut b, g, "tvset", Err("Service unavailable (503)".into()));
    assert_eq!(b.0.menus.last().unwrap().kind, Television);
    // Chosen by the viewer: Open has the focus.
    b.0.act(LgScreen("com.webos.app.soundsettings".into(), json!({}), ""));
    b.0.press(Key::Ok);
    let opened = b.1.try_recv().unwrap();
    assert_eq!((opened.url.as_str(), &opened.body.unwrap()["id"]), ("/launch", &json!("com.webos.app.soundsettings")));
    quiet(&mut b);
    b.0.data.insert("settings".into(), json!({"askLgSettings":false}));
    b.0.act(LgScreen("com.palm.app.settings".into(), json!({}), ""));
    assert_eq!(b.1.try_recv().unwrap().url, "/launch");
    quiet(&mut b);
    answer(&mut b, g, "tvset", Err("Service unavailable (503)".into()));
    assert_eq!(b.0.menus.last().unwrap().kind, Television);
    b.0.show_television();
    for _ in 0..40 {
        b.0.frame(g, 1. / 60.);
    }
    assert!(b.0.menus.is_empty());
    println!("AirPlay, Chromecast and devices as tiles with their pages, the ••• button and the question before LG's settings OK");
}
/// The settings with the pointer and the number keys beside the arrows, the order of rows, and Privacy as it is now.
fn check_settings_ways(g: &mut Gpu) {
    let place = |b: &Bench, f: Focus| b.0.hits.iter().find(|h| h.1 == f).map(|([x, y, w, h], _)| (x + w / 2., y + h / 2.)).unwrap();
    let group = |b: &Bench, key: &str| b.0.menus[0].groups.iter().position(|r| r.key == key).unwrap();
    let reads = |b: &Bench| b.1.try_iter().filter(|j| j.url == "/privacy" && j.body.is_none()).count();
    let status = |mode: &str| json!({"adblock":{"mode":mode},"acr":{"on":false}});
    for look in [json!({"settingsDesign":"sidebar"}), json!({"layouts":{"settings":"crimson"}})] {
        let mut cfg = look;
        cfg["settingsRows"] = json!({"launcher":["themes","privacy"]});
        let mut b = bench(cfg);
        b.0.data.insert("walls".into(), json!({"rotation":{"enabled":true,"minutes":60,"category":"all"}}));
        b.0.show(Launcher);
        quiet(&mut b);
        // A choice of the rotation closes its own list and nothing else.
        let home = group(&b, "home");
        (b.0.menus[0].group, b.0.menus[0].side) = (home, false);
        b.0.open_page("rotation");
        for (key, down, up) in [("rotate.minutes", 1, Key::Up), ("rotate.category", 2, Key::Down)] {
            b.0.menus[0].page_mut().at = down;
            b.0.press(Key::Ok);
            assert_eq!(b.0.menus.last().unwrap().kind, Options(Section::Pick(key)));
            b.0.press(up);
            b.0.press(Key::Ok);
            assert!(!b.0.closing && b.0.menus.len() == 1 && b.0.menus[0].current().key == "rotation", "{key}");
            assert_eq!(b.1.try_recv().unwrap().url, "/wallpapers");
            let walls = get(&b.0.data, "walls").clone();
            answer(&mut b, g, "walls", Ok(walls))
        }
        // Another category under the pointer shows its own page; the same one leaves the open page alone.
        let inputs = group(&b, "inputs");
        for way in 0..2 {
            (b.0.menus[0].group, b.0.menus[0].side) = (inputs, false);
            b.0.menus[0].sub.clear();
            b.0.open_page("hdmi1");
            b.0.frame(g, 1. / 60.);
            let (x, y) = place(&b, Focus::Category(inputs));
            assert!(b.0.pointer(x, y, false) && b.0.menus[0].sub.len() == 1);
            if way == 0 {
                let (x, y) = place(&b, Focus::Category(home));
                b.0.pointer(x, y, false);
                // The press that opens the one under the pointer.
                b.0.take_hover();
            } else {
                b.0.press(Key::Up)
            }
            let m = &b.0.menus[0];
            assert!(m.group != inputs && m.current().key == m.groups[m.group].key, "{} under {}", m.current().key, m.groups[m.group].key)
        }
        // A row that is being moved stays with its page when the pointer crosses the categories.
        (b.0.menus[0].group, b.0.menus[0].side) = (home, false);
        b.0.menus[0].page_mut().at = 0;
        let keys = |b: &Bench| b.0.menus[0].groups.iter().map(|r| r.key).collect::<Vec<_>>();
        let before = keys(&b);
        b.0.act(MoveRow);
        b.0.press(Key::Down);
        b.0.frame(g, 1. / 60.);
        let (x, y) = place(&b, Focus::Category(inputs));
        assert!(!b.0.pointer(x, y, false) && !b.0.pointer(x, y, true));
        assert!(b.0.menus[0].reordering && !b.0.menus[0].side && keys(&b) == before);
        quiet(&mut b);
        b.0.press(Key::Ok);
        let moved = b.1.try_recv().unwrap().body.unwrap();
        assert_eq!(moved["settingsRows"]["home"][1], "header");
        assert_eq!(moved["settingsRows"]["launcher"], json!(["themes", "privacy"]));
        // Privacy is read however its category is reached, and once more each time it is entered; the last values stay meanwhile.
        for way in 0..3 {
            b.0.go(Home);
            b.0.data.remove("privacy");
            b.0.show(Launcher);
            quiet(&mut b);
            b.0.frame(g, 1. / 60.);
            let at = group(&b, "privacy");
            match way {
                0 => b.0.press(Key::Down),
                1 => b.0.press(Key::Digit(2)),
                _ => {
                    let (x, y) = place(&b, Focus::Category(at));
                    b.0.pointer(x, y, false);
                    b.0.take_hover();
                }
            }
            assert_eq!((b.0.menus[0].group, reads(&b)), (at, 1), "way {way}");
            answer(&mut b, g, "privacy", Ok(status("ads")));
            b.0.press(Key::Up);
            b.0.press(Key::Down);
            assert_eq!(reads(&b), 0, "only passing by");
            b.0.frame(g, 1. / 60.);
            if way == 2 {
                let (x, y) = place(&b, Focus::Option(at, 0));
                b.0.pointer(x, y, false);
            } else {
                b.0.press(Key::Ok)
            }
            assert!(!b.0.menus[0].side && reads(&b) == 1 && b.0.menus[0].current().items[0].checked);
            answer(&mut b, g, "privacy", Ok(status("off")));
            assert!(!b.0.menus[0].current().items[0].checked);
            b.0.press(Key::Down);
            assert_eq!(reads(&b), 0);
            b.0.press(Key::Ok);
            quiet(&mut b)
        }
    }
    // The TV's Power page and the launcher's have an order each.
    let mut b = bench(json!({"settingsRows":{"power":["off"]}}));
    b.0.data.insert("tvset".into(), json!({"pages":[{"id":"general","items":[{"id":"option.standByLight","title":"Light","kind":"switch","value":true}]}]}));
    b.0.show(Television);
    let power = group(&b, "power");
    (b.0.menus[0].group, b.0.menus[0].side) = (power, false);
    let ids = |b: &Bench| b.0.menus[0].current().items.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(&b)[..2], ["option.standByLight", "screenOff"]);
    b.0.act(MoveRow);
    b.0.press(Key::Down);
    quiet(&mut b);
    b.0.press(Key::Ok);
    let rows = b.1.try_recv().unwrap().body.unwrap()["settingsRows"].clone();
    assert_eq!((&rows["power"], &rows["standby"][1]), (&json!(["off"]), &json!("option.standByLight")));
    assert_eq!(ids(&b)[..2], ["screenOff", "option.standByLight"], "the move stays");
    // The default look names what it changes, and nothing else that was saved with the theme comes with it.
    let mut b = bench(json!({"mylookBase":"glass","glassTint":"blue","themes":{"home":"midnight"}}));
    b.0.show(Options(Section::Ask("appearance")));
    b.0.press(Key::Right);
    b.0.press(Key::Ok);
    let look = b.1.try_recv().unwrap().body.unwrap();
    let usual = &crate::settings::dynamic_default()["look"];
    assert_eq!(look["overallTheme"], "dynamic");
    assert_eq!((&look["themes"], &look["layouts"], &look["glassTint"]), (&usual["themes"], &usual["layouts"], &usual["glassTint"]));
    assert!(look["scarletTvPrefs"].is_null() && look["picturePresets"].is_null());
    // Quick Settings goes from the card to the deck and back without a trace of the one before.
    let mut b = bench(json!({"layouts":{"quick":"crimson"}}));
    b.0.show(Quick);
    for (layout, card, deck) in [("crimson", true, false), ("tempest", false, true), ("", false, false)] {
        b.0.put_settings(json!({"layouts":{"quick":layout}}));
        b.0.refresh_drawer();
        assert_eq!((b.0.drawer.card, b.0.drawer.deck), (card, deck), "{layout}");
        b.0.frame(g, 1. / 60.);
    }
    // Over another app: PC, TV and Anime in Recently opened are no reason to read all apps again, a new app is.
    let mut b = bench(json!({}));
    b.0.open_panel();
    for (recent, apps) in [(json!(["menu:tv", "menu:plex", "app-1", "com.webos.app.hdmi1"]), 0), (json!(["menu:tv", "app-9"]), 1)] {
        b.0.data.insert("recent".into(), json!({"recent":recent}));
        quiet(&mut b);
        b.0.read_for(Recent);
        assert_eq!(b.1.try_iter().filter(|j| j.key == "apps").count(), apps)
    }
    println!("Settings by pointer and number keys, moved rows, Privacy as it is now, the default look OK");
}
/// TV and Anime after hours, their header in Blue Crimson, and the PC's libraries.
fn check_catalogs(g: &mut Gpu) {
    let mut b = bench(json!({"keepPlaces":true}));
    for kept in [true, false] {
        b.0.data.get_mut("settings").unwrap()["keepPlaces"] = json!(kept);
        b.0.go(Home);
        b.0.go(Tv);
        quiet(&mut b);
        let old = SystemTime::now() - STALE - Duration::from_secs(60);
        b.0.catalog_at.insert("tv".into(), old);
        (b.0.at, b.0.rows[2].at) = (2, 4);
        b.0.go(Home);
        quiet(&mut b);
        b.0.go(Tv);
        let read = b.1.try_iter().find(|j| j.url == "/catalog/tv").expect("read again");
        assert_eq!(read.body.unwrap()["kind"], "home");
        assert!(b.0.rows.len() > 3, "the titles stay meanwhile");
        (b.0.at, b.0.rows[2].at) = (2, 4);
        // No answer: nothing is lost and nothing said. A new list: the focus stays on its title.
        answer(&mut b, g, &read.key, Err("No site available".into()));
        assert!(b.0.rows.len() > 3 && b.0.notice.is_none());
        let mut fresh = get(&b.0.data, "tv").clone();
        let new = json!({"key":"tv-99","title":{"english":"New"}});
        fresh["result"]["rows"][0]["items"].as_array_mut().unwrap().insert(0, new);
        b.0.renew_catalog();
        let read = b.1.try_recv().unwrap();
        answer(&mut b, g, &read.key, Ok(fresh));
        assert_eq!(b.0.at, 2);
        assert!(matches!(&b.0.rows[2].selected().unwrap().action, Detail(d) if d["initialId"] == "tv-5" || d["initialId"] == "tv-4"));
        b.0.go(Home);
        quiet(&mut b);
        b.0.go(Tv);
        assert!(!b.1.try_iter().any(|j| j.url == "/catalog/tv"), "fresh now")
    }
    for raw in ["Gallery", "Prime Video"] {
        let mut b = bench(json!({"layouts":{"tv":"crimson","anime":"crimson"},"scarletTvPrefs":{"layout":raw},"scarletAnimePrefs":{"layout":raw}}));
        for page in [Tv, Anime] {
            b.0.go(page);
            assert!(!b.0.rows[0].items.iter().any(|t| matches!(t.action, Channel(_))), "chips of {raw}")
        }
    }
    // The PC's stage never shows a title of another library, and a long list is as long after coming back.
    let mut b = bench(json!({"keepPlaces":false,"layouts":{"pc":"crimson"}}));
    let films = |from: usize, n: usize| -> Vec<Value> { (from..from + n).map(|k| json!({"key":k,"type":"movie","title":format!("Film {k}")})).collect() };
    let sections = json!({"sections":[{"title":"Films","key":"1"},{"title":"Shows","key":"2"}]});
    b.0.go(Pc);
    let read = b.1.try_recv().unwrap();
    answer(&mut b, g, &read.key, Ok(sections.clone()));
    let read = b.1.try_recv().unwrap();
    answer(&mut b, g, &read.key, Ok(json!({"items":films(1, 48),"total":300})));
    b.0.frame(g, 0.016);
    assert_eq!(b.0.pc.stage.as_ref().unwrap().title, "Film 1");
    b.0.act(Library("2".into()));
    let read = b.1.try_recv().unwrap();
    b.0.frame(g, 0.016);
    answer(&mut b, g, &read.key, Ok(json!({"items":films(500, 48),"total":300})));
    b.0.frame(g, 0.016);
    assert_eq!(b.0.pc.stage.as_ref().unwrap().title, "Film 500");
    b.0.data.insert("pc-items".into(), json!(films(500, 260)));
    b.0.go(Home);
    quiet(&mut b);
    b.0.go(Pc);
    let read = b.1.try_recv().unwrap();
    answer(&mut b, g, &read.key, Ok(sections));
    for (start, size) in [(0, 120), (120, 120), (240, 48)] {
        let read = b.1.try_recv().unwrap();
        assert!(read.url.ends_with(&format!("section=2&start={start}&size={size}")), "{}", read.url);
        assert_eq!(list(get(&b.0.data, "pc-items")).len(), 260, "the old list stays until all is there");
        answer(&mut b, g, &read.key, Ok(json!({"items":films(500 + start, size),"total":300})));
    }
    assert_eq!(list(get(&b.0.data, "pc-items")).len(), 288);
    assert!(b.1.try_recv().is_err() && get(&b.0.data, "pc-more") == true);
    b.0.at = 2;
    b.0.press(Key::Ok);
    let play = b.1.try_recv().unwrap();
    assert!(play.url.starts_with("/plex/native"));
    answer(&mut b, g, &play.key, Err("Service unavailable (502/0)".into()));
    assert!(b.0.notice.as_ref().unwrap().0.starts_with("Could not open this title"));
    println!("Catalogs after hours, Blue Crimson's header, PC libraries and long lists OK");
}
pub fn check_frames(g: &mut Gpu, mut data: Data) {
    // PC, TV and Anime have no arrow to begin with, and Home pressed on their own Home leads back; the older checks were made with it.
    assert!(!crate::model::arrow_on(&json!({})) && crate::model::arrow_on(&json!({"headerArrow":true})));
    let mut b = bench(json!({"dynamicHeader":true}));
    for page in [Tv, Anime] {
        b.0.go(page);
        assert!(!crate::model::arrow(&b.0.rows[0]), "{page:?}");
        b.0.act(Go(page));
        assert_eq!(b.0.page, Home, "Home on the submenu's Home leads back");
    }
    crate::model::WITH_ARROW.store(true, std::sync::atomic::Ordering::Relaxed);
    // SCARLET_CHECK=presses: only OK as a click.
    if std::env::var("SCARLET_CHECK").is_ok_and(|v| v == "presses") {
        return check_presses(g);
    }
    // SCARLET_CHECK=light: the light under the pointer, a recorded bug and the remote's page.
    if std::env::var("SCARLET_CHECK").is_ok_and(|v| v == "light") {
        return check_light_and_bugs(g);
    }
    // SCARLET_CHECK=submenus: only the settings of PC, TV and Anime.
    if std::env::var("SCARLET_CHECK").is_ok_and(|v| v == "submenus") {
        super::panel::check_glass(g, &data);
        check_port_places(g);
        check_pointer_and_seasons(g);
        return check_submenu_settings(g);
    }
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
    panel::check(g, &data);
    check_layers(g, &data);
    crate::settings::check();
    crate::marks::check();
    signal::check();
    check_places(g, &data);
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
        assert_eq!(s.rows[1].items[0].glyph, "playstation");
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
    s.at = 0;
    s.rows[0].at = s.rows[0].items.len() - 2;
    assert!(matches!(s.rows[0].selected().unwrap().action, HiddenApps));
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
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Page("rotation")));
    s.press(Key::Ok);
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap()["rotation"]["enabled"],
        true
    );
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Pick("rotate.minutes")));
    s.press(Key::Up);
    s.press(Key::Up);
    s.press(Key::Ok);
    assert!(!s.closing && s.menus.len() == 1, "only the list of choices closes");
    frame(&mut s, g);
    assert_eq!(s.menus[0].kind, Options(Section::Page("rotation")));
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
        ("aurora", "small", 364.),
        ("aurora", "medium", 436.),
        ("aurora", "large", 528.),
        ("glass", "small", 364.),
        ("glass", "medium", 436.),
        ("glass", "large", 528.),
    ] {
        s.data.insert(
            "settings".into(),
            json!({"inputPickerTheme":theme,"inputPickerSize":size}),
        );
        frame(&mut s, g);
        assert_eq!(s.hits.len(), 3);
        assert_eq!(s.hits[1].0[2], width, "{theme} {size}");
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
    assert_eq!(s.menus.last().unwrap().current().items[0].glyph, "windows");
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
    s.data.insert("settings".into(),json!({"ccOrder":{"round":["input","volume"],"grid":["wifi","pictureCycle"]},"ccGridWidths":{"wifi":"full"},"ccApps":["app-3"],"picturePresets":[{"id":"night","name":"Night","mode":"cinema","backlight":35},{"id":"day","name":"Day","mode":"cinema","backlight":70}]}));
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
    assert_eq!(s.drawer.buttons[3].id, "wifi");
    assert_eq!(s.drawer.buttons[3].q[2], 394.);
    assert_eq!(s.drawer.buttons[3].note, "Test");
    assert_eq!(s.drawer.buttons[4].note, "Night");
    s.press(Key::Right);
    assert_eq!(s.drawer.buttons[s.drawer.at].id, "volume");
    hold(&mut s);
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(s.drawer.moving);
    s.press(Key::Left);
    s.press(Key::Ok);
    let save = jobs.try_recv().unwrap();
    assert_eq!(save.url, "/settings");
    assert_eq!(save.body.unwrap()["ccOrder"]["round"][0], "volume");
    let settings = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", settings);
    s.drawer.at = 4;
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
    // What a page asks for when it opens, answered with nothing new.
    let quiet = |s: &mut Shell| {
        while jobs.try_recv().is_ok() {}
        s.wait.clear()
    };
    for design in ["classic", "tiles", "split", "sidebar", "columns"] {
        let mut cfg = json!({"settingsDesign":design,"settingsRows":{"launcher":["media","themes"],"television":["network"]},"animeTab":"app","mylookBase":"glass"});
        if design == "columns" {
            cfg["layouts"] = json!({"settings":"crimson"})
        }
        s.data.insert("settings".into(), cfg);
        s.show(Launcher);
        frame(&mut s, g);
        let root = s.menus.last().unwrap();
        assert_eq!(root.groups.len(), 13);
        assert_eq!((root.groups[0].key, root.groups[1].key, root.groups[12].key), ("media", "themes", "power"));
        assert_eq!(root.current().items[1].note, "ReAnime app");
        let hold = |s: &mut Shell| {
            s.begin_ok(false);
            s.held.as_mut().unwrap().start -= HOLD;
            s.finish_ok(None);
            assert!(s.menus.last().unwrap().reordering)
        };
        let right = if design == "tiles" { Key::Right } else { Key::Down };
        // A held category moves; Back puts it back.
        hold(&mut s);
        s.press(Key::Down);
        frame(&mut s, g);
        s.press(Key::Back);
        assert_eq!(s.menus.last().unwrap().group, 0);
        s.press(Key::Ok);
        frame(&mut s, g);
        s.press(right);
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
        assert_eq!(s.menus.last().unwrap().kind, Launcher);
        assert_eq!(s.menus.last().unwrap().current().items[1].note, "Built in");
        // A held setting moves within its page, and the order is kept.
        hold(&mut s);
        s.press(right);
        s.press(Key::Ok);
        let moved = jobs.try_recv().unwrap().body.unwrap();
        assert_eq!(moved["settingsRows"]["media"][2], "animeTab");
        assert_eq!(moved["settingsRows"]["launcher"][0], "media", "the other orders stay");
        let next = get(&s.data, "settings").clone();
        reply(&mut s, g, "settings", next);
        assert_eq!(s.menus.last().unwrap().current().items[2].id, "animeTab");
        // Every page behind a row opens on the same screen, one way in and one way back.
        for panel in [Launcher, Television] {
            s.go(Home);
            s.show(panel);
            quiet(&mut s);
            for group in 0..s.menus[0].groups.len() {
                s.menus[0].group = group;
                s.menus[0].side = false;
                let mut open: Vec<Vec<&'static str>> = vec![vec![]];
                while let Some(path) = open.pop() {
                    s.menus[0].sub.clear();
                    for id in &path {
                        s.open_page(id)
                    }
                    frame(&mut s, g);
                    assert!(!s.hits.is_empty(), "{design} {panel:?} {group} {path:?} {} rows", s.menus[0].current().items.len());
                    let next: Vec<_> = s.menus[0].current().items.iter().filter_map(|t| if let Sub(id) = t.action { Some(id) } else { None }).collect();
                    for id in next {
                        let mut deeper = path.clone();
                        deeper.push(id);
                        assert!(deeper.len() < 4, "{deeper:?}");
                        open.push(deeper)
                    }
                    if !path.is_empty() {
                        // A number key counts on the page on screen, not on the one it was opened from.
                        let under = s.menus[0].groups[group].at;
                        s.press(Key::Digit(2));
                        assert_eq!(s.menus[0].groups[group].at, under);
                        assert!(s.menus[0].current().items.len() < 2 || s.menus[0].current().at == 1);
                        s.press(Key::Back);
                        assert_eq!(s.menus[0].sub.len(), path.len() - 1);
                        assert!(!s.menus[0].side)
                    }
                }
                quiet(&mut s)
            }
        }
        s.go(Home);
        s.show(Launcher);
        quiet(&mut s);
        s.show(Television);
        assert_eq!(jobs.try_recv().unwrap().url, "/tv-settings");
        reply(&mut s, g, "tvset", json!({"pages":[],"changed":0}));
        quiet(&mut s);
        frame(&mut s, g);
        assert_eq!(s.menus.last().unwrap().groups.len(), 12);
        assert_eq!(s.menus.last().unwrap().current().key, "network");
        s.press(Key::Ok);
        frame(&mut s, g);
        s.press(Key::Back);
        s.press(Key::Back);
        assert_eq!(s.menus.last().unwrap().kind, Launcher);
        s.go(Home);
    }
    // Every part in every theme and layout it has, drawn in turn, and the keys of the parts that lie differently.
    let before = get(&s.data, "settings").clone();
    let mut looks = vec![];
    for (part, _) in crate::model::PARTS {
        for key in ["themes", "layouts"] {
            let id: &'static str = Box::leak(format!("{key}.{part}").into_boxed_str());
            for (v, _) in crate::settings::choices(id, &json!({"mylookBase":"glass"})) {
                looks.push(json!({(key):{(part):v},"mylookBase":"glass"}))
            }
        }
    }
    for overall in ["glass", "midnight", "crimson", "mylook"] {
        looks.push(json!({"overallTheme":overall,"mylookBase":"midnight","layouts":{"home":"tempest","quick":"tempest","picker":"tempest","recents":"tempest"}}))
    }
    s.data.insert("recent".into(), json!({"recent":["app-1","menu:tv"]}));
    for look in looks {
        s.data.insert("settings".into(), look.clone());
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
        quiet(&mut s);
        for panel in [Quick, Inputs, Recent] {
            s.go(Home);
            s.show(panel);
            quiet(&mut s);
            for _ in 0..3 {
                frame(&mut s, g)
            }
            assert!(!s.hits.is_empty(), "{look}");
            s.press(Key::Back);
            assert!(s.closing || s.menus.is_empty(), "{look}")
        }
    }
    for layout in ["tempest", "crimson"] {
        for shown in [json!({}), json!({"ccGridWidths":{"wifi":"full","sleep":"full"},"ccApps":["app-0","app-1","app-2"],"ccClockZone":"Asia/Tokyo","profilesOff":true})] {
            s.go(Home);
            let mut cfg = shown;
            cfg["layouts"] = json!({"quick":layout,"picker":layout,"recents":layout,"settings":"crimson"});
            s.data.insert("settings".into(), cfg);
            s.show(Quick);
            quiet(&mut s);
            frame(&mut s, g);
            let [left, top, width, height] = s.drawer.place();
            if layout == "tempest" {
                assert!(s.drawer.deck && !s.drawer.card && left == 96. && top > 500.)
            } else {
                assert!(s.drawer.card && !s.drawer.deck && left + width == 1892. && top + height <= 1052.)
            }
            for b in &s.drawer.buttons {
                let [x, y, w, h] = b.q;
                assert!(x >= 0. && x + w <= width && y >= 0. && y + h <= s.drawer.height, "{} leaves {layout}", b.id);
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
            assert_eq!(seen.len(), s.drawer.buttons.len(), "a button of {layout} cannot be reached")
        }
        s.go(Home);
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi1","com.webos.app.hdmi2","app-3"]}));
        s.show(Recent);
        quiet(&mut s);
        frame(&mut s, g);
        let place = |s: &Shell| (s.menus[0].groups[0].at, s.recent_lane);
        if layout == "tempest" {
            // A list: Down goes on, Right to its close button.
            s.press(Key::Down);
            s.press(Key::Right);
            assert_eq!(place(&s), (1, 1));
            s.press(Key::Up);
            assert_eq!(place(&s), (0, 0));
        } else {
            // Tiles: Right goes on, Up to the close button and then to Close all, Down back to the tile.
            s.press(Key::Right);
            s.press(Key::Up);
            assert_eq!(place(&s), (1, 1));
            s.press(Key::Down);
            assert_eq!(place(&s), (1, 0));
            s.press(Key::Up);
        }
        s.press(Key::Up);
        assert_eq!(s.recent_lane, 2);
        frame(&mut s, g);
        s.press(Key::Down);
        assert_eq!(s.recent_lane, 0);
        frame(&mut s, g);
        // One closes: the others come together.
        s.press(Key::Right);
        let at = s.menus[0].groups[0].at;
        s.recent_lane = 1;
        s.press(Key::Ok);
        assert_eq!(jobs.try_recv().unwrap().url, "/recent/close");
        let left: Vec<_> = crate::model::list(&get(&s.data, "recent")["recent"]).iter().enumerate().filter(|(i, _)| *i != at).map(|(_, v)| v.clone()).collect();
        reply(&mut s, g, "recent", json!({"recent":left}));
        frame(&mut s, g);
        assert!(s.menus[0].shift.1 > 0.);
        for _ in 0..60 {
            frame(&mut s, g)
        }
        assert_eq!(s.menus[0].shift.1, 0.);
        s.go(Home);
        s.show(Inputs);
        quiet(&mut s);
        frame(&mut s, g);
        let n = s.menus[0].groups[0].items.len();
        let at = |s: &Shell| s.menus[0].groups[0].at;
        s.menus[0].groups[0].at = 0;
        s.press(Key::Right);
        assert_eq!(at(&s), if layout == "tempest" { 1.min(n - 1) } else { 1.min(n - 2) });
        s.press(Key::Left);
        assert_eq!(at(&s), 0);
        if layout == "crimson" && n > 2 {
            s.press(Key::Right);
            s.press(Key::Up);
            assert_eq!(at(&s), n - 1, "Manage inputs");
            frame(&mut s, g);
            s.press(Key::Down);
            assert_eq!(at(&s), 1, "back to the tile it came from");
        }
        frame(&mut s, g);
    }
    s.go(Home);
    s.show(Launcher);
    quiet(&mut s);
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
    quiet(&mut s);
    s.rebuild();
    // Home's glass is the same at rest and under the last frame of a full screen that leaves.
    for layout in ["tempest", "crimson"] {
        s.data.insert("settings".into(), json!({"overallTheme":"crimson","layouts":{"home":layout}}));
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
        quiet(&mut s)
    }
    s.data.insert("settings".into(), json!({"layouts":{"quick":"crimson"}}));
    // Bluetooth: the list, a search, and OK on a name.
    s.go(Home);
    s.show(Options(Section::Bluetooth));
    assert_eq!(jobs.try_recv().unwrap().url, "/bluetooth");
    frame(&mut s, g);
    let device = |state: &str, on: bool| json!({"on":true,"searching":false,"devices":[{"address":"aa:bb:cc:dd:ee:01","name":"Buds","kind":"audio","known":true,"connected":on,"busy":state}]});
    reply(&mut s, g, "bluetooth", device("", false));
    frame(&mut s, g);
    let row = &s.menus[0].groups[0];
    assert_eq!((row.at, row.items[1].title.as_str(), row.items[1].note.as_str()), (1, "Buds", "Not connected"));
    assert!(row.items[0].toggle && row.items[0].checked);
    s.press(Key::Ok);
    let job = jobs.try_recv().unwrap();
    assert_eq!((job.url.as_str(), job.body), ("/bluetooth", Some(json!({"address":"aa:bb:cc:dd:ee:01"}))));
    reply(&mut s, g, "bluetooth", device("connecting", false));
    assert_eq!(s.menus[0].groups[0].items[1].note, "Connecting…");
    // The switch: nothing new comes in, and what is connected can still be let go. It is a setting, never the TV's Bluetooth.
    reply(&mut s, g, "bluetooth", device("", true));
    s.press(Key::Up);
    s.press(Key::Ok);
    let job = jobs.try_iter().find(|j| j.url == "/settings").unwrap();
    assert_eq!(job.body.unwrap(), json!({"btOpen":false}));
    let titles = |s: &Shell| s.menus[0].groups[0].items.iter().map(|t| t.title.clone()).collect::<Vec<_>>();
    assert_eq!(titles(&s), ["Bluetooth", "Buds", "Let new devices in"]);
    reply(&mut s, g, "bluetooth", device("", false));
    assert_eq!(titles(&s), ["Bluetooth", "Let new devices in"]);
    let kept = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", kept);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(jobs.try_iter().find(|j| j.url == "/settings").unwrap().body.unwrap(), json!({"btOpen":true}));
    let kept = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", kept);
    s.press(Key::Back);
    println!("Bluetooth list, connecting and Back OK");
    println!("Every part in every theme and layout, the card, the deck, tiles, lists and columns OK");
    println!("Both settings menus and all their pages in five designs, moved categories and rows OK");
    for (p, app) in [
        (Tv, "io.github.kurrokin.rewatched"),
        (Anime, "io.github.kurrokin.reanime"),
    ] {
        let key = format!("{}Tab", p.kind());
        s.data.get_mut("settings").unwrap()[&key] = json!("app");
        s.go(p);
        assert_eq!(jobs.try_recv().unwrap().body.unwrap()["id"], app);
        reply(&mut s, g, "launch", json!({"returnValue":true}));
        // Built in: Scarlet draws it, nothing is opened.
        s.data.get_mut("settings").unwrap()[&key] = json!("integrated");
        s.go(p);
        assert_eq!(s.page, p);
        assert!(jobs.try_recv().is_err());
        s.go(Home);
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
        s.data.insert("settings".into(),json!({"keepPlaces":false,"pcTheme":theme,"plexLibs":{"order":["b"],"names":{"b":"Films"}}}));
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
            json!({"next":0,"items":[{"key":"10","title":"One"},{"key":"11","title":"Two"}]}),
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
    for path in ["missing-a", "missing-b"] {
        replies.send(Reply::Image(path.into(), None)).unwrap();
    }
    for expected in [true, true, false] {
        s.update(g).unwrap();
        assert_eq!(s.drain_replies, expected);
    }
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
    assert!(jobs.try_recv().is_err(), "its own tab again goes to the first row");
    assert_eq!((s.at, s.rows[1].at, s.scroll_goal), (1, 0, 0.));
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
        Section::Page("tabs"),
        Section::Page("quick-tiles"),
        Section::Page("quick-cast"),
        Section::Page("tv-page"),
        Section::Page("quick-apps"),
        Section::Hidden,
        Section::Pick("clockZone"),
        Section::Pick("ccClockZone"),
        Section::Profiles,
    ] {
        s.show(Options(page));
        frame(&mut s, g);
        assert!(!s.hits.is_empty());
        s.press(Key::Back);
    }
    s.show(Options(Section::Page("tabs")));
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(confirm(&mut s, g)["headerHidden"], json!(["tv"]));
    assert!(!s.rows[0].items.iter().any(|t| t.title == "TV"));
    s.press(Key::Back);
    s.show(Options(Section::Page("quick-tiles")));
    s.press(Key::Down);
    s.press(Key::Ok);
    let patch = confirm(&mut s, g);
    assert_eq!(patch["ccGridShown"], json!(["pixelCleaningBig", "airplayBig", "chromecastBig", "miracastBig", "discoveryBig"]));
    for id in ["input", "uiDim", "pixelCleaning", "voice"] {
        assert!(crate::model::list(&patch["ccShown"])
            .iter()
            .any(|v| v == id));
    }
    s.press(Key::Back);
    s.show(Options(Section::Page("quick-apps")));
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
    // The profile editor: popup, keyboard, picture dialog and question.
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
    // Scarlet has its own name and version, whichever version the TV service has.
    assert!(include_str!("../appinfo.json").contains(&format!("\"version\": \"{}\"", env!("CARGO_PKG_VERSION"))));
    let mut d = Data::new();
    d.insert("update".into(), json!({"current":"2.7.2"}));
    let system = crate::settings::pages(&d, Launcher).into_iter().find(|r| r.key == "system").unwrap();
    let row = |id: &str| system.items.iter().find(|t| t.id == id).unwrap();
    assert!(row("update").note.starts_with(env!("CARGO_PKG_VERSION")) && row("update").about.contains("TV service 2.7.2"), "{}", row("update").about);
    assert_eq!(row("startOnLauncher").title, "Start on Scarlet at power-on");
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
    assert!(main.items[0].checked && main.items[0].about.starts_with("120 "));
    assert_eq!(main.items[3].note, "1 of 1 on");
    assert_eq!(main.items[6].note, "1 of 1 on");
    s.act(Show(Options(Section::Privacy("promotions"))));
    assert!(jobs.try_recv().is_err(), "a sub page uses the status it just got");
    s.press(Key::Ok);
    assert!(!s.menus.last().unwrap().current().items[0].checked);
    let change = jobs.try_recv().unwrap();
    assert_eq!(change.url, "/privacy");
    assert_eq!(
        change.body.unwrap(),
        json!({"action":"lgSetting","id":"homePromotion","on":false})
    );
    s.press(Key::Ok);
    assert!(jobs.try_recv().is_err(), "a second change waits for the first");
    assert!(s.menus.last().unwrap().current().items[0].checked, "and is drawn at once");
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
        "The TV service did not answer"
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
    s.act(Save("clockWeather", json!("both")));
    s.act(Save("clockZone", json!("UTC")));
    s.act(Save("ccClockZone", json!("Asia/Kolkata")));
    s.act(Save("clockZone", json!("Europe/Berlin")));
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap(),
        json!({"clockWeather":"both"})
    );
    assert!(jobs.try_recv().is_err());
    reply(&mut s, g, "settings", json!({"clockWeather":"both"}));
    assert_eq!(
        jobs.try_recv().unwrap().body.unwrap(),
        json!({"ccClockZone":"Asia/Kolkata","clockZone":"Europe/Berlin"})
    );
    let cfg = get(&s.data, "settings").clone();
    reply(&mut s, g, "settings", cfg);
    assert!(s.clock.home.starts_with("Berlin "));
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
    assert_eq!(s.clock.quick_temp, "-2°");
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
    // The question that closes every app first; the pointer asks the same one.
    let off = Options(Section::Ask("off"));
    assert_eq!(s.menus.last().unwrap().kind, off);
    frame(&mut s, g);
    s.press(Key::Ok);
    assert!(jobs.try_recv().is_err());
    for _ in 0..30 {
        frame(&mut s, g)
    }
    let ([x, y, w, h], _) = *s.hits.iter().find(|h| h.1 == Focus::Option(0, 2)).unwrap();
    assert!(s.pointer(x + w / 2., y + h / 2., true));
    s.finish_ok(Some(true));
    assert_eq!(s.menus.last().unwrap().kind, off);
    s.press(Key::Right);
    s.press(Key::Ok);
    // The service ends the sleep timer with it.
    assert_eq!(jobs.try_recv().unwrap().url, "/power-off");
    reply(&mut s, g, "cmd", json!({"ok":true}));
    s.press(Key::Left);
    s.press(Key::Ok);
    let sleep = jobs.try_recv().unwrap();
    assert_eq!(sleep.url, "/sleep");
    assert!((1..=1440).contains(&sleep.body.unwrap()["minutes"].as_i64().unwrap()));
    reply(&mut s, g, "sleep-set", json!({"minutesLeft":5}));
    s.show(Options(Section::Page("saver")));
    frame(&mut s, g);
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Ok);
    assert_eq!(s.menus.last().unwrap().kind, Options(Section::Pick("fwSpeed")));
    s.press(Key::Up);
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
    s.data.insert(
        "settings".into(),
        json!({"keepPlaces":false,"overallTheme":"midnight","scarletTvPrefs":{"layout":"Gallery","showLive":false}}),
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
    s.store("layouts.tv", "Spotlight");
    let mut saved = json!({});
    while jobs.try_recv().is_ok_and(|j| {
        for (k, v) in j.body.unwrap().as_object().unwrap() {
            saved[k] = v.clone()
        }
        true
    }) {
        let stored = get(&s.data, "settings").clone();
        reply(&mut s, g, "settings", stored)
    }
    assert_eq!(saved["scarletTvPrefs"]["layout"], "Spotlight");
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
        // The subtitle size was changed with a coloured button.
        if job.key == "settings" {
            continue;
        }
        assert!(matches!(
            job.key.as_str(),
            "recent"
                | "inputs"
                | "status"
                | "features"
                | "bugs"
                | "bluetooth"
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
    println!("Native player HUD, seek bar sleep, coloured buttons, cancellation, progress and hosted fallback OK");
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
    s.show(Options(Section::Page("anime-list")));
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
    Service::check_lanes();
    player::check_position(g);
    check_writes(g);
    check_polling(g);
    check_catalogs(g);
    check_parity(g);
    check_early(g);
    check_cast(g);
    check_tabs(g);
    hdmi_check::all(g);
    check_wall_icon(g);
    check_dynamic(g);
    check_still(g);
    check_hero(g);
    check_first_minute(g);
    check_last_list(g);
    super::panel::check_glass(g, &s.data);
    check_submenu_settings(g);
    check_light_and_bugs(g);
    check_pointer_and_seasons(g);
    check_port_places(g);
    check_presses(g);
    check_series(g);
    check_header_mode(g);
    check_clock_parts(g);
    check_square(g);
    check_pc_ways(g);
    check_pc_tools(g);
    check_default_look();
    check_lists_left(g);
    check_settings_ways(g);
    check_unseen();
    let mut b = bench(json!({}));
    banners::check(&mut b.0, g);
}
/// Over the categories the pointer only marks one, a press opens it; "Free" opens as it passes. Seasons come as a list from a held season
/// button and from the season above the episodes. Under the pointer a shelf moves only as far as it must.
fn check_pointer_and_seasons(g: &mut Gpu) {
    for (free, tv) in [(false, false), (false, true), (true, false)] {
        let mut b = bench(json!({"settingsDesign":"sidebar","pointerNav":if free { "free" } else { "" }}));
        b.0.show(if tv { Television } else { Launcher });
        let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..30 { b.0.frame(g, 1. / 60.); g.flush() };
        draw(&mut b, g);
        let place = |b: &Bench, f: Focus| b.0.hits.iter().find(|h| h.1 == f).map(|(q, _)| (q[0] + q[2] / 2., q[1] + q[3] / 2.)).unwrap();
        let (x, y) = place(&b, Focus::Category(3));
        b.0.pointer(x, y, false);
        let m = &b.0.menus[0];
        assert_eq!((m.group, m.hover, m.side), if free { (3, None, true) } else { (0, Some(3), true) });
        if free {
            continue;
        }
        draw(&mut b, g);
        b.0.pointer(x, y, true);
        b.0.finish_ok(Some(true));
        assert_eq!((b.0.menus[0].group, b.0.menus[0].hover), (3, None), "a press opens it");
        // Marked, and then on to a setting of the open page: the mark is gone.
        let (x, y) = place(&b, Focus::Category(6));
        b.0.pointer(x, y, false);
        draw(&mut b, g);
        let (x, y) = place(&b, Focus::Option(3, 0));
        b.0.pointer(x, y, false);
        assert_eq!((b.0.menus[0].hover, b.0.menus[0].side, b.0.menus[0].group), (None, false, 3));
        // The arrows go on from the marked one.
        let (x, y) = place(&b, Focus::Category(5));
        b.0.pointer(x, y, false);
        b.0.press(Key::Down);
        assert_eq!(b.0.menus[0].group, 6);
    }
    // TV: the list of seasons.
    let mut b = bench(json!({}));
    b.0.go(Tv);
    b.0.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"Northbound","format":"Series"}));
    let detail = |n: u32| json!({"result":{"title":{"season":n,"format":"Series"},"seasons":[{"n":0},{"n":1},{"n":2},{"n":3}],"episodes":(1..9).map(|i| json!({"n":i,"t":"Episode","play":true})).collect::<Vec<_>>()}});
    b.0.data.insert("detail".into(), detail(1));
    b.0.show(Episodes);
    let at = b.0.menus[0].groups[0].items.iter().position(|t| matches!(t.action, Adjust("season"))).unwrap();
    b.0.menus[0].groups[0].at = at;
    b.0.begin_ok(false);
    assert!(b.0.held.is_some(), "a press waits whether it is held");
    b.0.cancel_press();
    b.0.hold_action();
    assert_eq!(b.0.menus.last().unwrap().kind, Options(Section::Seasons));
    let names: Vec<_> = b.0.menus[1].groups[0].items.iter().map(|t| t.title.clone()).collect();
    assert_eq!(names, ["Specials", "Season 1", "Season 2", "Season 3"]);
    quiet(&mut b);
    b.0.menus[1].groups[0].at = 3;
    b.0.press(Key::Ok);
    assert_eq!((b.0.menus.len(), get(&b.0.data, "pending-season").clone()), (1, json!(3)));
    assert!(b.1.try_iter().any(|j| j.body.is_some_and(|q| q["season"] == 3)));
    // Above the episodes the season itself can be pressed.
    b.0.data.remove("pending-season");
    b.0.data.insert("detail".into(), detail(2));
    b.0.rebuild();
    let data = b.0.data.clone();
    b.0.menus[0].refresh(&data);
    b.0.menus[0].groups[0].at = at + 2;
    for _ in 0..60 {
        b.0.frame(g, 1. / 60.);
        g.flush()
    }
    if let Some((q, _)) = b.0.hits.iter().find(|h| h.1 == Focus::Season).copied() {
        b.0.pointer(q[0] + 9., q[1] + 9., true);
        assert_eq!(b.0.menus.last().unwrap().kind, Options(Section::Seasons))
    } else {
        panic!("the season above the episodes cannot be pressed")
    }
    // Anime: the title before and the one after.
    let mut b = bench(json!({}));
    b.0.go(Anime);
    b.0.data.insert("selection".into(), json!({"catalog":"anime","initialId":"b","title":"B","format":"TV"}));
    let rel = |id: &str, kind: &str| json!({"anime_id":id,"relation_type":kind,"format":"TV","season_year":2020,"title":{"english":id.to_uppercase()}});
    b.0.data.insert("detail".into(), json!({"result":{"anime":{"title":{"english":"B"},"relations":[rel("c", "SEQUEL"), rel("x", "SPIN_OFF"), rel("a", "PREQUEL")]},"episodes":[{"n":1,"play":true}]}}));
    let row = crate::customize::options(&b.0.data, Section::Seasons);
    assert_eq!(row.items.iter().map(|t| (t.title.as_str(), t.checked)).collect::<Vec<_>>(), [("A", false), ("B", true), ("C", false)]);
    // A shelf under the pointer.
    GENTLE.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut r = Row::new("x", (0..20).map(|_| Tile::new("t", Say("".into()))).collect());
    r.target = 1000.;
    assert_eq!(aim(&r, true, 0., 1400., 200., 1778.), 1000., "a title that shows whole moves nothing");
    assert_eq!(aim(&r, true, 0., 2700., 200., 1778.), 1182., "one at the edge comes in");
    assert_eq!(aim(&r, true, 0., 900., 200., 1778.), 840.);
    GENTLE.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_eq!(aim(&r, true, 77., 900., 200., 1778.), 77.);
    assert_eq!(aim(&r, false, 77., 1400., 200., 1778.), 1000., "the shelves the pointer has left stay");
}
/// The inputs of Icon inputs in each place: whole on the screen, over nothing else, every one within reach of the arrows and out again; and they
/// leave with Home. Stillwater has them at either end. A press on the last column of the settings goes into its list.
fn check_port_places(g: &mut Gpu) {
    let apps = json!({"apps":(0..9).map(|i| json!({"id":format!("app-{i}"),"title":format!("App {i}")})).collect::<Vec<_>>(),"dock":["app-0","app-1","app-2","app-3","app-4","app-5"]});
    let inputs = json!({"inputs":(1..5).map(|i| json!({"id":format!("com.webos.app.hdmi{i}"),"port":i,"connected":true,"title":"Streamer"})).collect::<Vec<_>>()});
    for place in ["", "dock-left", "dock-right", "clock-under", "clock-beside", "button-under", "button-beside"] {
        for (merged, side, dynamic) in [(false, "right", true), (true, "right", true), (false, "left", true), (true, "left", true), (false, "right", false)] {
            for way in ["", "small", "open"] {
                let name = format!("{place} merged {merged} {side} dynamic {dynamic} {way}");
                let mut b = bench(json!({"dynamicHeader":dynamic,"clockMerged":merged,"barSide":side,"hdmiPlace":place,"hdmiButtons":way,"homeInputs":{"com.webos.app.hdmi1":true,"com.webos.app.hdmi2":true,"com.webos.app.hdmi3":true,"com.webos.app.hdmi4":true},"layouts":{"home":"icons"}}));
                b.0.data.insert("apps".into(), apps.clone());
                b.0.data.insert("inputs".into(), inputs.clone());
                b.0.rebuild();
                b.0.page_at -= Duration::from_secs(1);
                let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..50 { b.0.frame(g, 1. / 60.); g.flush() };
                draw(&mut b, g);
                let n = b.0.rows[1].items.len();
                assert_eq!((b.0.rows.len(), n), (3, 4), "{name}");
                // From the dock and from the header to every input, and back to both.
                let mut seen = std::collections::HashSet::new();
                let mut open = vec![(2usize, 0usize)];
                let keys = [Key::Up, Key::Down, Key::Left, Key::Right];
                while let Some((row, at)) = open.pop() {
                    if !seen.insert((row, at)) {
                        continue;
                    }
                    for k in keys {
                        b.0.at = row;
                        b.0.rows[row].at = at;
                        b.0.press(k);
                        if b.0.page != Home {
                            b.0.go(Home);
                            b.0.page_at -= Duration::from_secs(1);
                            b.0.ports_out = None;
                            continue;
                        }
                        open.push((b.0.at, b.0.rows[b.0.at].at))
                    }
                }
                for (row, r) in b.0.rows.iter().enumerate() {
                    for at in 0..r.items.len() {
                        assert!(seen.contains(&(row, at)), "{name}: row {row} item {at} is out of reach")
                    }
                }
                // Each under focus: on the screen, and over no word, button or app.
                for at in 0..n {
                    b.0.at = 1;
                    b.0.rows[1].at = at;
                    draw(&mut b, g);
                    let of = |row: usize| b.0.hits.iter().filter(move |h| matches!(h.1, Focus::Body(i, _) if i == row)).map(|h| h.0).collect::<Vec<Rect>>();
                    let (ports, others) = (of(1), [of(0), of(2)].concat());
                    assert_eq!(ports.len(), n);
                    for (i, p) in ports.iter().enumerate() {
                        assert!(p[0] >= 20. && p[1] >= 20. && p[0] + p[2] <= 1900. && p[1] + p[3] <= 1060., "{name}: {p:?}");
                        for q in others.iter().chain(&ports[i + 1..]) {
                            assert!(p[0] + p[2] <= q[0] + 0.5 || q[0] + q[2] <= p[0] + 0.5 || p[1] + p[3] <= q[1] + 0.5 || q[1] + q[3] <= p[1] + 0.5, "{name}: {p:?} over {q:?}")
                        }
                    }
                }
                if way.is_empty() {
                    // Into a submenu: still there for a moment, then gone.
                    b.0.go(Tv);
                    assert!(b.0.ports_out.is_some());
                    b.0.frame(g, 1. / 60.);
                    assert!(b.0.ports_out.is_some());
                    b.0.ports_out.as_mut().unwrap().1 -= Duration::from_secs(1);
                    b.0.frame(g, 1. / 60.);
                    assert!(b.0.ports_out.is_none())
                }
            }
        }
    }
    // Stillwater: the inputs at the right end follow the apps, at the left end they come before.
    for right in [false, true] {
        let mut b = bench(json!({"dynamicHeader":true,"hdmiSide":if right { "right" } else { "" },"homeInputs":{"com.webos.app.hdmi4":true},"layouts":{"home":"stillwater"}}));
        b.0.data.insert("apps".into(), apps.clone());
        b.0.data.insert("inputs".into(), inputs.clone());
        b.0.rebuild();
        b.0.page_at -= Duration::from_secs(1);
        let (out, back) = if right { (Key::Right, Key::Left) } else { (Key::Left, Key::Right) };
        b.0.at = 2;
        b.0.rows[2].at = if right { b.0.rows[2].items.len() - 1 } else { 0 };
        let app = b.0.rows[2].at;
        b.0.press(out);
        assert_eq!((b.0.at, b.0.rows[1].at), (1, if right { 0 } else { 3 }));
        for _ in 0..50 { b.0.frame(g, 1. / 60.); g.flush() }
        let x = |row: usize| b.0.hits.iter().filter(|h| matches!(h.1, Focus::Body(i, _) if i == row)).map(|h| h.0[0]).fold(f32::MAX, f32::min);
        assert_eq!(x(1) > x(2), right);
        assert!(b.0.hits.iter().all(|h| h.0[0] >= 0. && h.0[0] + h.0[2] <= 1921.));
        b.0.press(back);
        assert_eq!((b.0.at, b.0.rows[2].at), (2, app));
    }
    // An input is lit only while the pointer is over the inputs; keys bring the light back, and OK opens nothing that is not lit.
    for (home, place) in [("", ""), ("stillwater", ""), ("crimson", ""), ("tempest", ""), ("icons", ""), ("icons", "dock-left"), ("icons", "clock-beside"), ("icons", "button-under")] {
        let mut b = bench(json!({"layouts":{"home":home},"hdmiPlace":place}));
        b.0.go(Home);
        let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..50 { b.0.frame(g, 1. / 60.); g.flush() };
        draw(&mut b, g);
        let row = b.0.rows.iter().position(|r| r.title == "Inputs").unwrap();
        let ports = |b: &Bench| b.0.hits.iter().filter(|h| matches!(h.1, Focus::Body(i, _) if i == row)).map(|h| h.0).collect::<Vec<Rect>>();
        let mid = |q: Rect| (q[0] + q[2] / 2., q[1] + q[3] / 2.);
        let zoom = |b: &Bench| b.0.rows[row].zoom.iter().fold(0f32, |a, z| a.max(*z));
        let at = mid(ports(&b)[0]);
        assert!(b.0.pointer(at.0, at.1, false) && !b.0.ports_dark(), "{home} {place}");
        draw(&mut b, g);
        let lit = zoom(&b);
        // Between two of them it stays; away from them it goes, and nothing keeps moving.
        let (p, q) = (ports(&b)[0], ports(&b)[1]);
        let gap = ((p[0] + p[2] / 2. + q[0] + q[2] / 2.) / 2., (p[1] + p[3] / 2. + q[1] + q[3] / 2.) / 2.);
        b.0.pointer(gap.0, gap.1, false);
        assert!(!b.0.ports_dark(), "{home} {place}: gap");
        b.0.pointer(at.0, at.1, false);
        assert!(b.0.pointer(1000., 420., false) && b.0.ports_dark(), "{home} {place}");
        assert!(!b.0.pointer(1002., 424., false), "once");
        draw(&mut b, g);
        assert!(zoom(&b) < 1. && (lit > 90. || zoom(&b) == lit), "{home} {place}: {lit} {}", zoom(&b));
        while b.1.try_recv().is_ok() {}
        b.0.begin_ok(false);
        b.0.finish_ok(Some(true));
        assert!(!b.0.ports_dark() && b.0.at == row && !b.1.try_iter().any(|j| j.url.contains("launch")), "{home} {place}: only lit");
        // The keys' own focus does not go with the pointer.
        b.0.pointer(1000., 420., false);
        assert!(!b.0.ports_dark());
        let at = mid(ports(&b)[0]);
        b.0.pointer(at.0, at.1, false);
        b.0.pointer(1000., 420., false);
        assert!(b.0.ports_dark());
        b.0.press(Key::Down);
        assert!(!b.0.ports_dark(), "{home} {place}: the arrows lead again")
    }
    // Glass under the settings can be chosen without glass over HDMI: it is also the one over PC, TV and Anime.
    let mut b = bench(json!({"screenGlass":"0"}));
    b.0.show(Launcher);
    let free = b.0.menus[0].groups.iter().flat_map(|r| &r.items).find(|t| t.action == Choice("settingsGlass")).map(|t| t.dim);
    assert_eq!(free, Some(false));
    // The last column: into the list, on the choice that was pressed; and the settings over a submenu have that page's glass.
    let mut b = bench(json!({"overallTheme":"glass","layouts":{"settings":"crimson"}}));
    b.0.go(Tv);
    b.0.show(Launcher);
    let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..40 { b.0.frame(g, 1. / 60.); g.flush() };
    draw(&mut b, g);
    assert!(b.0.page_glass, "over TV: glass of the page");
    b.0.menus[0].side = false;
    b.0.menus[0].page_mut().at = 0;
    draw(&mut b, g);
    let line = b.0.hits.iter().find(|h| h.1 == Focus::Detail(2)).expect("the choices can be pressed").0;
    assert!(!b.0.pointer(line[0] + 5., line[1] + 5., false) && b.0.menus.len() == 1, "passing over it does nothing");
    assert!(b.0.pointer(line[0] + 5., line[1] + 5., true));
    assert_eq!((b.0.menus.len(), b.0.menus[1].kind, b.0.menus[1].groups[0].at), (2, Options(Section::Pick("overallTheme")), 2));
    b.0.menus.clear();
    draw(&mut b, g);
    assert!(!b.0.page_glass);
    for (v, page, own) in [("menus", Tv, false), ("everywhere", Tv, false), ("apps", Tv, false), ("hdmi", Tv, true), ("", Home, false)] {
        b.0.data.get_mut("settings").unwrap()["settingsGlass"] = json!(v);
        b.0.go(page);
        b.0.show(Launcher);
        draw(&mut b, g);
        assert_eq!(b.0.page_glass, own, "{v} on {page:?}");
        b.0.menus.clear();
        draw(&mut b, g);
    }
    // Another wallpaper does not change the shade of the glass over a page.
    b.0.data.get_mut("settings").unwrap()["settingsGlass"] = json!("");
    b.0.go(Tv);
    b.0.show(Launcher);
    draw(&mut b, g);
    let shade = (g.shade, g.tint);
    g.picture = 0.95;
    draw(&mut b, g);
    assert_eq!((g.shade, g.tint), shade);
    b.0.menus.clear();
    draw(&mut b, g);
    // Over a title page it is the title page, also when it had come in completely; another glass, theme or the way back to Quick
    // Settings bring the wallpaper back at once.
    b.0.data.get_mut("settings").unwrap()["settingsGlass"] = json!("");
    b.0.go(Tv);
    b.0.show(Episodes);
    draw(&mut b, g);
    b.0.show(Launcher);
    b.0.frame(g, 1. / 60.);
    assert!(b.0.page_glass, "over a title page");
    assert!(g.glass_light() > 0.004, "the title page is in it, not black: {}", g.glass_light());
    draw(&mut b, g);
    for (key, value, own) in [("settingsGlass", "everywhere", false), ("settingsGlass", "", true), ("overallTheme", "midnight", false), ("overallTheme", "glass", true)] {
        b.0.data.get_mut("settings").unwrap()[key] = json!(value);
        crate::model::dress(&mut b.0.data);
        draw(&mut b, g);
        assert_eq!(b.0.page_glass, own, "{key} {value}");
        assert!(!own || g.glass_light() > 0.004, "{key} {value}: black")
    }
    b.0.menus.clear();
    draw(&mut b, g);
    b.0.show(Quick);
    draw(&mut b, g);
    b.0.show(Launcher);
    draw(&mut b, g);
    assert!(b.0.page_glass);
    b.0.press(Key::Back);
    std::thread::sleep(Duration::from_millis(480));
    draw(&mut b, g);
    assert_eq!((b.0.menus.last().map(|m| m.kind), b.0.page_glass), (Some(Quick), false));
    b.0.menus.clear();
    draw(&mut b, g);
}
/// A press of OK is never lost without a sign, whether the TV sends it as a key or as a click (the owner, 2026-12-25): what is lit opens.
fn check_presses(g: &mut Gpu) {
    let empty = (1000., 420.);
    for home in ["", "icons", "stillwater", "crimson", "tempest"] {
        let mut b = bench(json!({"layouts":{"home":home}}));
        let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..50 { b.0.frame(g, 1. / 60.); g.flush() };
        let fresh = |b: &mut Bench, g: &mut Gpu| {
            b.0.go(Home);
            b.0.writes.clear();
            b.0.pointer_rest = None;
            b.0.notice = None;
            draw(b, g);
            quiet(b)
        };
        let opened = |b: &Bench| b.1.try_iter().filter(|j| j.url == "/launch").map(|j| strv(&j.body.unwrap()["id"]).to_owned()).collect::<Vec<_>>();
        let ok = |b: &mut Bench, (x, y): (f32, f32)| {
            assert!(b.0.click(x, y));
            b.0.finish_ok(Some(true));
            opened(b)
        };
        fresh(&mut b, g);
        let row = b.0.rows.iter().position(|r| r.title == "Inputs").unwrap();
        let input = b.0.hits.iter().find(|h| h.1 == Focus::Body(row, 0)).map(|([x, y, w, h], _)| (x + w / 2., y + h / 2.)).unwrap();
        // After an arrow the remote trembles, and OK comes as a click: with the pointer over nothing, and over an input.
        for at in [empty, input] {
            fresh(&mut b, g);
            b.0.keys_lead();
            assert!(!b.0.pointer_awake(at.0, at.1, false) && !b.0.pointer_awake(at.0 + 9., at.1, false));
            assert_eq!(ok(&mut b, (at.0 + 9., at.1)), ["app-1"], "{home} {at:?}: what is lit, not what lies under the pointer")
        }
        // It moved away over nothing: the same. Home, pressed on the remote, comes by way of the service.
        fresh(&mut b, g);
        b.0.pointer(empty.0, empty.1, false);
        assert_eq!(ok(&mut b, empty), ["app-1"], "{home}: over nothing");
        fresh(&mut b, g);
        b.0.service_key("home");
        draw(&mut b, g);
        b.0.pointer_awake(input.0, input.1, false);
        assert_eq!(ok(&mut b, input), ["app-1"], "{home}: after Home");
        // The hand that presses moves the pointer before it lets go, also over an input: still what was lit (the owner, 2026-12-25).
        for rest in [true, false] {
            fresh(&mut b, g);
            if rest {
                b.0.keys_lead()
            }
            assert!(b.0.click(empty.0, empty.1));
            for step in 1..=6 {
                let k = step as f32 / 6.;
                let (x, y) = (empty.0 + (input.0 - empty.0) * k, empty.1 + (input.1 - empty.1) * k);
                if b.0.pointer_awake(x, y, false) {
                    b.0.pointer(x, y, false);
                }
            }
            b.0.finish_ok(Some(true));
            assert_eq!(opened(&b), ["app-1"], "{home}: the press was lost while the hand moved (resting: {rest})")
        }
        // Where OK acts at once, as in a list, the light stays on its row too, while the hand moves and after it let go.
        fresh(&mut b, g);
        b.0.show(Options(Section::Page("tabs")));
        draw(&mut b, g);
        b.0.keys_lead();
        let at = |b: &Bench| b.0.menus.last().unwrap().current().at;
        let (was, (x, y)) = (at(&b), b.0.hits.iter().find(|h| h.1 == Focus::Option(0, 2)).map(|([x, y, w, h], _)| (x + w / 2., y + h / 2.)).unwrap());
        assert!(was != 2 && b.0.click(empty.0, empty.1) && !b.0.pointer_awake(x, y, false));
        b.0.finish_ok(Some(true));
        assert!(!b.0.pointer_awake(x, y, false) && !b.0.pointer_awake(x + 9., y, false) && at(&b) == was, "{home}: the light left its row");
        assert!(b.0.pointer_awake(x + 40., y, false), "{home}: a real move counts again");
        // A release that never comes does not take the pointer away.
        b.0.ok_down = Some(Instant::now() - Duration::from_secs(3));
        assert!(b.0.pointer_awake(x, y, false));
        b.0.ok_down = None;
        // On an input itself a small slip does not lose the press either; far away it is given up.
        for (slip, want) in [(40., vec!["com.webos.app.hdmi1"]), (400., vec![])] {
            fresh(&mut b, g);
            b.0.pointer(input.0, input.1, false);
            assert!(b.0.click(input.0, input.1));
            if b.0.pointer_awake(input.0, input.1 - slip, false) {
                b.0.pointer(input.0, input.1 - slip, false);
            }
            b.0.finish_ok(Some(true));
            assert_eq!(opened(&b), want, "{home}: slipped by {slip}")
        }
        // Really moved to an input: that one.
        fresh(&mut b, g);
        b.0.keys_lead();
        b.0.pointer_awake(empty.0, empty.1, false);
        assert!(b.0.pointer_awake(input.0, input.1, false));
        b.0.pointer(input.0, input.1, false);
        assert_eq!(ok(&mut b, input), ["com.webos.app.hdmi1"], "{home}");
        // Once more while the TV is still at it: not a second time, and it says why.
        b.0.notice = None;
        assert!(ok(&mut b, input).is_empty() && b.0.notice.is_some(), "{home}: lost without a word");
        // An input that went dark is lit first, and goes dark again with the pointer.
        fresh(&mut b, g);
        b.0.pointer(input.0, input.1, false);
        b.0.pointer(empty.0, empty.1, false);
        assert!(b.0.ports_dark());
        assert!(ok(&mut b, empty).is_empty() && !b.0.ports_dark(), "{home}: lit first");
        b.0.pointer(empty.0, empty.1 + 40., false);
        assert!(b.0.ports_dark(), "{home}: and dark again");
        b.0.press(Key::Full);
        assert!(b.0.context_menu.is_none() && !b.0.ports_dark(), "{home}: Blue shows it first");
        // The wheel goes on from the input under the pointer; its light leaves with the pointer too. From dark inputs it goes to the apps.
        fresh(&mut b, g);
        b.0.pointer(input.0, input.1, false);
        assert!(b.0.wheel(0, -1) && (b.0.at, b.0.rows[row].at) == (row, 1), "{home}");
        b.0.pointer(empty.0, empty.1, false);
        assert!(b.0.ports_dark(), "{home}: after the wheel");
        std::thread::sleep(Duration::from_millis(90));
        assert!(b.0.wheel(0, -1) && b.0.at == b.0.rows.len() - 1);
        // Over a panel the pointer is not over the inputs.
        fresh(&mut b, g);
        b.0.pointer(input.0, input.1, false);
        b.0.show(Quick);
        draw(&mut b, g);
        b.0.pointer(300., 300., false);
        b.0.press(Key::Back);
        assert!(b.0.closing && b.0.ports_dark(), "{home}: none is lit as Quick Settings leave");
        b.0.menus.clear();
        b.0.closing = false;
        if home == "stillwater" {
            fresh(&mut b, g);
            b.0.pointer(input.0, input.1, false);
            b.0.pointer(empty.0, empty.1, false);
            for at in [row, row + 1, row] {
                b.0.press(Key::Inputs);
                assert!(b.0.at == at && !b.0.ports_dark(), "the Input button lights them")
            }
        }
        // The fireworks were asked for and are not there yet: the press counts. On the dark screen it only brings the page back.
        fresh(&mut b, g);
        let token = "0123456789abcdef";
        b.0.start_saver(&json!({"token":token,"speed":"off"}));
        assert!(!b.0.wake() && b.0.sky.is_none(), "{home}: nothing was dark");
        b.0.start_saver(&json!({"token":token,"speed":"off"}));
        answer(&mut b, g, &format!("saver-{token}"), Ok(json!({"accepted":true})));
        assert!(b.0.wake());
        quiet(&mut b);
        assert_eq!(ok(&mut b, input), ["app-1"], "{home}: the pointer was put away")
    }
    // Over the lit item itself the unseen pointer does not decide either: OK on a bar does not set it, and a lit category opens its page.
    let mut b = bench(json!({}));
    let draw = |b: &mut Bench, g: &mut Gpu| for _ in 0..50 { b.0.frame(g, 1. / 60.); g.flush() };
    b.0.data.insert("volume".into(), json!({"volume":20,"muted":false}));
    b.0.show(Options(Section::Volume));
    draw(&mut b, g);
    let bar = b.0.hits.iter().find(|h| matches!(h.1, Focus::Option(..))).map(|([x, y, w, h], _)| (x + w * 0.9, y + h / 2.)).unwrap();
    b.0.keys_lead();
    b.0.pointer_awake(bar.0, bar.1, false);
    b.0.click(bar.0, bar.1);
    b.0.finish_ok(Some(true));
    assert_eq!(get(&b.0.data, "volume")["volume"], 20, "the pointer does not set a bar it does not lead");
    b.0.menus.clear();
    println!("OK as a key and as a click: what is lit opens, or it says why OK")
}
/// The settings of PC, TV and Anime: pages of their own from the gear of each, in Dynamic Default or the layout chosen for them.
fn check_submenu_settings(g: &mut Gpu) {
    let mut b = bench(json!({"dynamicHeader":true,"settingsDesign":"tiles"}));
    let own = [("plex", "PC settings", 2), ("tv", "TV tab settings", 4), ("anime", "Anime settings", 6)];
    for (kind, name, pages) in own {
        b.0.act(Submenu(kind));
        assert_eq!((b.0.menus.len(), b.0.menus[0].kind, b.0.menus[0].groups.len()), (1, Launcher, pages), "{kind}");
        assert_eq!((crate::settings::name(&b.0.data, Launcher), crate::settings::design(&b.0.data, Launcher)), (name, "columns"), "not as Launcher settings");
        for r in &b.0.menus[0].groups {
            assert!(!r.items.is_empty() || r.key == "anime-hidden", "{}", r.key)
        }
        // Every setting of every page opens or changes something, and BACK leads out again.
        for page in 0..pages {
            let n = b.0.menus[0].groups[page].items.len();
            for at in 0..n {
                b.0.menus.clear();
                b.0.act(Submenu(kind));
                let last = b.0.menus.len() - 1;
                b.0.menus[last].group = page;
                b.0.menus[last].side = false;
                b.0.menus[last].groups[page].at = at;
                let (t, before) = (b.0.menus[last].groups[page].items[at].clone(), get(&b.0.data, "settings").clone());
                let opens = matches!(t.action, Choice(_) | Sub(_) | TvOpen(_));
                quiet(&mut b);
                b.0.press(Key::Ok);
                b.0.update(g).unwrap();
                let did = b.0.menus.len() != last + 1 || !b.0.menus[last].sub.is_empty() || *get(&b.0.data, "settings") != before || b.1.try_iter().next().is_some();
                assert!(did || t.dim || matches!(t.action, Say(_) | Refresh(_)), "{kind} {} does nothing", t.title);
                assert!(!opens || b.0.menus.len() > last + 1 || b.0.menus.get(last).is_some_and(|m| !m.sub.is_empty()) || t.dim, "{kind} {} opens nothing", t.title);
                for _ in 0..6 {
                    if !b.0.menus.is_empty() && !b.0.closing {
                        b.0.press(Key::Back)
                    }
                }
                assert!(b.0.menus.is_empty() || b.0.closing, "BACK from {kind} {}", t.title);
                b.0.closing = false;
                b.0.data.insert("settings".into(), before);
                b.0.act(Submenu(kind));
                assert_eq!(b.0.menus.len(), 1);
            }
        }
        b.0.menus.clear();
    }
    // Every category moves, also down into the last place and those whose rows have a fixed order.
    b.0.act(Submenu("anime"));
    for (from, key) in [(1, Key::Up), (4, Key::Down)] {
        let m = &mut b.0.menus[0];
        (m.side, m.group) = (true, from);
        let held = m.groups[from].key;
        b.0.setting_menu();
        assert!(b.0.menus[0].reordering, "{held}");
        b.0.press(key);
        b.0.press(Key::Ok);
        let to = if from == 1 { 0 } else { 5 };
        assert_eq!(b.0.menus[0].groups[to].key, held);
        assert!(get(&b.0.data, "settings")["settingsRows"]["anime-pages"].is_array(), "kept apart from the list at the side");
    }
    b.0.menus.clear();
    // TV settings keep their own look after a submenu's settings, and Launcher settings asked for from those take their place.
    b.0.act(Submenu("anime"));
    b.0.show(Television);
    assert_eq!(crate::settings::design(&b.0.data, Television), "tiles");
    b.0.menus.clear();
    b.0.act(Submenu("anime"));
    b.0.show(Launcher);
    assert_eq!((b.0.menus.len(), b.0.menus[0].groups.len(), crate::settings::name(&b.0.data, Launcher)), (1, 13, "Launcher settings"));
    b.0.menus.clear();
    // Launcher settings are what they were, also right after a submenu's.
    b.0.act(Submenu("tv"));
    b.0.menus.clear();
    b.0.show(Launcher);
    assert_eq!((crate::settings::name(&b.0.data, Launcher), crate::settings::design(&b.0.data, Launcher), b.0.menus[0].groups.len()), ("Launcher settings", "tiles", 13));
    b.0.menus.clear();
    for (v, design) in [("split", "split"), ("tiles", "tiles"), ("sidebar", "sidebar"), ("classic", "classic"), ("launcher", "tiles")] {
        b.0.data.insert("settings".into(), json!({"settingsDesign":"tiles","submenuSettings":v}));
        b.0.act(Submenu("anime"));
        assert_eq!((b.0.menus[0].kind, crate::settings::design(&b.0.data, Launcher)), (Launcher, design));
        b.0.menus.clear();
    }
    b.0.data.insert("settings".into(), json!({"submenuSettings":"list"}));
    b.0.act(Submenu("anime"));
    assert_eq!(b.0.menus[0].kind, Options(Section::Page("anime-tab")), "the list at the side, as it was");
    b.0.menus.clear();
}
/// The owner's last list: the rows of the Anime page, hidden titles, the header without its arrow, PC's title pages, the remote's holds,
/// the bar for YouTube's thumbnails.
fn check_last_list(g: &mut Gpu) {
    let show = |i: usize| json!({"anime_id":format!("a-{i}"),"title":{"english":format!("Show {i}")}});
    let some = |from: usize| (from..from + 6).map(show).collect::<Vec<_>>();
    let page = json!({"result":{"trending":some(1),"latest_aired":some(10),"new_on_site":some(20),"upcoming":some(30)}});
    let titles = |b: &Bench| b.0.rows[1..].iter().map(|r| r.title.clone()).collect::<Vec<_>>();
    let mut b = bench(json!({"dynamicHeader":true,"scarletAnimePrefs":{"layout":"Cinema"},"animeShelves":{"releases":{"by":"off"},"trending":{"by":"genre","of":["Action","Drama"]},"new_on_site":{"by":"off"}}}));
    b.0.data.insert("list-anime".into(), json!({"ready":true,"items":[],"recent":[],"releases":some(40)}));
    b.0.go(Anime);
    let asked: Vec<_> = b.1.try_iter().filter(|j| j.url == "/catalog/anime").map(|j| (j.key, j.body.unwrap())).collect();
    assert!(asked.iter().any(|(k, q)| k == "shelf-trending" && q["kind"] == "shelf" && q["by"] == "genre" && q["of"] == json!(["Action", "Drama"]) && q["headers"] == false), "{asked:?}");
    answer(&mut b, g, "anime", Ok(page.clone()));
    assert_eq!(titles(&b)[1..], ["Latest episodes", "Coming soon"], "the row by genre is not there yet");
    // The answer to an older choice does not count, and the right one is asked for.
    answer(&mut b, g, "shelf-trending", Ok(json!({"result":{"by":"studio","of":["MAPPA"],"items":some(60)}})));
    assert_eq!(titles(&b)[1..], ["Latest episodes", "Coming soon"]);
    assert!(b.1.try_iter().any(|j| j.key == "shelf-trending"));
    answer(&mut b, g, "shelf-trending", Ok(json!({"result":{"by":"genre","of":["Action","Drama"],"items":some(50)}})));
    assert_eq!(titles(&b)[1..], ["Latest episodes", "Action · Drama", "Coming soon"]);
    // Hidden by a long press, everywhere; the settings show it again.
    let hold = |b: &mut Bench, row: &str| {
        b.0.at = b.0.rows.iter().position(|r| r.title == row).unwrap();
        b.0.rows[b.0.at].at = 0;
        b.0.context();
        let menu = b.0.context_menu.take().unwrap();
        menu.items.into_iter().find(|t| matches!(t.action, HideAnime(..))).unwrap()
    };
    let hide = hold(&mut b, "Latest episodes");
    assert_eq!(hide.title, "Hide this anime");
    b.0.act(hide.action);
    assert!(b.0.rows.iter().find(|r| r.title == "Latest episodes").unwrap().items.len() == 5);
    assert_eq!(get(&b.0.data, "settings")["animeHidden"], json!([{"id":"a-10","title":"Show 10"}]));
    let row = crate::settings::sub(&b.0.data, "anime-hidden");
    assert_eq!(row.items[0].title, "Show 10");
    b.0.act(row.items[0].action.clone());
    assert!(b.0.rows.iter().find(|r| r.title == "Latest episodes").unwrap().items.len() == 6);
    // Five genres at most; the last one switched off is the row as it was.
    for name in ["Comedy", "Horror", "Music", "Mecha"] {
        let t = crate::settings::sub(&b.0.data, "genres-trending").items.into_iter().find(|t| t.title == name).unwrap();
        assert_eq!(t.dim, name == "Mecha");
        b.0.act(t.action)
    }
    assert_eq!(list(&get(&b.0.data, "settings")["animeShelves"]["trending"]["of"]).len(), 5);
    b.0.act(Shelf("trending", Value::Null));
    assert_eq!(titles(&b)[1..], ["Latest episodes", "Trending now", "Coming soon"]);
    // Refresh looks for header pictures again.
    quiet(&mut b);
    b.0.act(Retry);
    assert!(b.1.try_iter().any(|j| j.key == "anime" && j.body.is_some_and(|q| q["headers"] == true)));
    // Without the arrow the page's own Home leads back.
    for (arrow, first) in [(true, "Back to Home"), (false, "Home")] {
        let mut b = bench(json!({"dynamicHeader":true,"headerArrow":arrow}));
        b.0.go(Tv);
        frame_of(&mut b, g);
        assert_eq!(b.0.rows[0].items[0].title, first);
        let own = b.0.rows[0].items.iter().position(|t| t.title == "Home").unwrap();
        assert!(b.0.rows[0].items[own].checked);
        b.0.at = 0;
        b.0.rows[0].at = own;
        b.0.press(Key::Ok);
        assert_eq!(b.0.page == Home, !arrow);
        b.0.go(Tv);
        b.0.browse("Movies");
        b.0.act(Go(Tv));
        assert_eq!(b.0.page, Tv, "from a list it is the page's Home first");
        b.0.go(Pc);
        b.0.data.insert("pc-sections".into(), json!([{"key":"1","title":"A"},{"key":"2","title":"B"}]));
        b.0.data.insert("pc-library".into(), json!("1"));
        b.0.data.insert("pc-items".into(), json!([]));
        b.0.rebuild();
        frame_of(&mut b, g);
        b.0.act(Library("1".into()));
        assert_eq!(b.0.page == Home, !arrow)
    }
    // PC: a series as a title page. Play stands for the first episode not watched; what follows it plays after it.
    let mut b = bench(json!({"dynamicHeader":true,"pcEpisodes":"list"}));
    b.0.go(Pc);
    quiet(&mut b);
    b.0.pc.pending.clear();
    let items = |done: u64| (1..5).map(|n| json!({"key":n.to_string(),"season":1,"episode":n,"title":format!("E{n}"),"watched":n <= done,"offset":if n == done + 1 { 600_000 } else { 0 },"duration":1_200_000})).collect::<Vec<_>>();
    b.0.act(PcSeries("show/7".into(), "Series".into()));
    assert_eq!(b.0.menus.last().unwrap().kind, Episodes);
    frame_of(&mut b, g);
    let key = b.0.pc.pending.clone();
    answer(&mut b, g, &key, Ok(json!({"items":items(1),"next":1})));
    let r = b.0.menus[0].current();
    assert_eq!((r.items.len(), r.items[0].about.as_str(), episode_start(r), r.at), (5, "Resume S1 E2", 1, 0));
    assert_eq!((r.items[1].note.as_str(), r.items[2].note.as_str(), r.items[3].note.as_str()), ("Watched", "10 min left", "20 min"));
    frame_of(&mut b, g);
    b.0.press(Key::Ok);
    assert_eq!((b.0.pc.chosen.as_str(), &b.0.pc.next[..]), ("2", &["3".to_owned(), "4".to_owned()][..]));
    let key = b.0.pc.pending.clone();
    answer(&mut b, g, &key, Ok(json!({"plex":{"ratingKey":"2"},"aurora":{}})));
    let play = b.1.try_iter().find(|j| j.key == "launch").unwrap().body.unwrap();
    assert_eq!(play["params"]["aurora"]["next"], json!(["3", "4"]));
    // Back from the film: read again under the page, which stays where it is.
    b.0.press(Key::Down);
    b.0.press(Key::Down);
    let at = b.0.menus[0].current().at;
    b.0.resume();
    let key = b.0.pc.pending.clone();
    assert!(key.starts_with("pc-renew-"));
    answer(&mut b, g, &key, Ok(json!({"items":items(2),"next":2})));
    assert_eq!((b.0.menus[0].current().at, b.0.menus[0].current().items[0].about.as_str()), (at, "Resume S1 E3"));
    b.0.press(Key::Back);
    assert!(b.0.closing && b.0.page == Pc);
    // "Title page" stands before the series' poster, the other ways to show episodes before the library's art.
    for (view, large) in [("page", "/plex/img?src=p&w=720&h=1080"), ("thumbs", "/plex/img?src=frame&w=1280&h=720")] {
        let mut b = bench(json!({"dynamicHeader":true,"pcEpisodes":view}));
        b.0.data.insert("pc-sections".into(), json!([{"key":"1","title":"A"}]));
        b.0.data.insert("pc-library".into(), json!("1"));
        b.0.data.insert("pc-items".into(), json!([{"key":"7","type":"show","title":"Series","poster":"/plex/img?src=p&w=300&h=450","art":"/plex/img?src=frame&w=1280&h=720"}]));
        b.0.go(Pc);
        let at = b.0.rows.iter().position(|r| r.items.iter().any(|t| matches!(t.action, PcSeries(..)))).unwrap();
        b.0.at = at;
        b.0.rows[at].at = b.0.rows[at].items.iter().position(|t| matches!(t.action, PcSeries(..))).unwrap();
        b.0.pc.pending.clear();
        b.0.act(b.0.rows[at].selected().unwrap().action.clone());
        let picture = |b: &Bench| b.0.menus.last().unwrap().words.as_ref().map(|w| (w.banner.clone(), w.poster));
        frame_of(&mut b, g);
        assert_eq!(picture(&b), Some((large.to_owned(), view == "page")), "before the episodes are in");
        let key = b.0.pc.pending.clone();
        answer(&mut b, g, &key, Ok(json!({"items":[{"key":"1","season":1,"episode":1,"title":"E1","art":"/plex/img?src=frame&w=1280&h=720","still":"/plex/img?src=s&w=480&h=270"}],"next":0})));
        frame_of(&mut b, g);
        assert_eq!(picture(&b), Some((large.to_owned(), view == "page")), "and after")
    }
    // Recently opened: the PlayStation has its own blue tile, unless the owner gave it a picture.
    for logo in ["", "/icon?p=own"] {
        let mut b = bench(json!({}));
        b.0.data.insert("inputs".into(), json!({"logos":{"ps5":logo},"inputs":[{"id":"com.webos.app.hdmi1","port":1,"shown":"ps5","connected":true},{"id":"com.webos.app.hdmi3","port":3,"shown":"pc","connected":true}]}));
        b.0.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi1","com.webos.app.hdmi3"]}));
        b.0.show(Recent);
        let r = b.0.menus.last().unwrap().current();
        // Every input has the logo of its device; a picture of the owner's own is drawn instead.
        assert_eq!((r.items[0].logo, r.items[1].logo, r.items[0].icon.is_empty()), ("playstation", "windows", logo.is_empty()))
    }
    // YouTube's thumbnails: a bar of ten, sent when the hand rests.
    let mut b = bench(json!({"youtubeThumbs":"2"}));
    b.0.show(Launcher);
    quiet(&mut b);
    b.0.act(TvOpen("youtubeThumbs".into()));
    assert_eq!(b.0.menus.last().unwrap().kind, Options(Section::TvBar));
    for _ in 0..3 {
        b.0.press(Key::Right)
    }
    frame_of(&mut b, g);
    b.0.press(Key::Ok);
    let saved = b.1.try_iter().find(|j| j.url == "/settings").unwrap().body.unwrap();
    assert_eq!(saved, json!({"youtubeThumbs":"5"}));
    assert_eq!([2, 9, 10].map(crate::settings::thumb_name), ["Very small · 60%", "Normal · 100%", "Large · 125%"]);
    // A button of the remote: what a press does, or a hold.
    let mut b = bench(json!({}));
    b.0.show(Launcher);
    b.0.show(Options(Section::Remote));
    quiet(&mut b);
    let blue = json!({"code":"401","button":"Blue","action":"tv","choices":["tv","eco"],"presetAction":"tv","hold":{"very":"eco"},"presetHold":{},"holds":["eco","game"]});
    answer(&mut b, g, "remote", Ok(json!({"available":true,"on":0,"total":1,"actions":{"eco":"Eco","game":"Game","tv":"TV"},"buttons":[blue]})));
    let row = &mut b.0.menus.last_mut().unwrap().groups[0];
    row.at = row.items.iter().position(|t| t.title == "Blue").unwrap();
    b.0.press(Key::Ok);
    b.0.press(Key::Down);
    b.0.press(Key::Ok);
    let titles: Vec<_> = b.0.menus.last().unwrap().current().items.iter().map(|t| t.title.clone()).collect();
    assert_eq!(titles, ["Nothing", "Eco", "Game"]);
    b.0.press(Key::Down);
    b.0.press(Key::Ok);
    let sent = b.1.try_iter().find(|j| j.url == "/remote").unwrap().body.unwrap();
    assert_eq!(sent, json!({"code":"401","hold":"long","action":"eco"}));
    println!("Anime rows and hidden titles, header without arrow, PC title pages, YouTube bar, holds of the remote OK");
}
/// "Light only under the pointer": what the pointer leaves goes dark, opens nothing, and is lit again by an arrow, by OK or by the pointer. What
/// Scarlet says for a recorded bug. The coloured buttons on the remote's page, and the rows that do nothing now.
fn check_light_and_bugs(g: &mut Gpu) {
    let spot = |b: &Bench, f: Focus| b.0.hits.iter().rev().find(|h| h.1 == f).map(|(q, _)| (q[0] + q[2] / 2., q[1] + q[3] / 2.)).unwrap();
    for on in [false, true] {
        for kind in [Launcher, Quick] {
            let mut b = bench(json!({"pointerLeaves":on,"settingsDesign":"split"}));
            b.0.show(kind);
            b.0.closing = false;
            if kind == Launcher {
                b.0.menus[0].side = false
            }
            for _ in 0..40 {
                frame_of(&mut b, g)
            }
            quiet(&mut b);
            let item = if kind == Quick { Focus::Control(4) } else { Focus::Option(0, 2) };
            let (x, y) = spot(&b, item);
            b.0.pointer_rest = None;
            assert!(b.0.pointer(x, y, false) && !b.0.unlit);
            // Off everything: the corner of the screen.
            let off = (5., 1075.);
            assert_eq!((b.0.pointer(off.0, off.1, false), b.0.unlit), (on, on), "{kind:?}");
            frame_of(&mut b, g);
            assert_eq!(g.unlit, on);
            assert!(kind != Quick || b.0.drawer.dark == on, "the drawer's kept picture is drawn again");
            if !on {
                continue;
            }
            // Again there: nothing new to draw.
            assert!(!b.0.pointer(off.0, off.1 - 1., false));
            // OK only lights it.
            let open = b.0.menus.len();
            b.0.begin_ok(false);
            assert!(!b.0.unlit && b.0.held.is_none() && b.0.menus.len() == open && b.1.try_iter().next().is_none(), "{kind:?}: OK opened what was dark");
            b.0.pointer(off.0, off.1, false);
            assert!(b.0.unlit);
            b.0.press(Key::Up);
            assert!(!b.0.unlit, "an arrow brings the light back");
            b.0.pointer(off.0, off.1, false);
            assert!(b.0.pointer(x, y, false) && !b.0.unlit, "and so does the pointer");
        }
    }
    // A bug: what was open, in words, and the menu that holding OK opened is gone from the picture.
    let mut b = bench(json!({}));
    b.0.show(Launcher);
    b.0.menus[0].side = false;
    b.0.note_frame(Instant::now(), 7., 40.);
    b.0.context_menu = Some(controls::Context::new("Held", [0., 0., 10., 10.], vec![controls::choice("Move", "move", ClosePanel)]));
    b.0.hold_did = Some((Instant::now() - Duration::from_millis(3950), 1));
    quiet(&mut b);
    assert!(b.0.service_key("bug") && b.0.context_menu.is_none());
    let said = b.1.try_iter().find(|j| j.url == "/bugs").unwrap().body.unwrap();
    assert_eq!((&said["page"], &said["menus"][0]["kind"], &said["heldMenu"], &said["frames"]["late"][0]["gap"]), (&json!("home"), &json!("Launcher"), &json!("Held"), &json!(40.)));
    assert_eq!(list(&said["trail"]).last().unwrap()[1], "bug on home, Launcher, \"Overall theme\"");
    // One that was opened on purpose stays, and is in the picture.
    b.0.context_menu = Some(controls::Context::new("Mine", [0., 0., 10., 10.], vec![controls::choice("Move", "move", ClosePanel)]));
    b.0.tell_bug();
    assert!(b.0.context_menu.is_some());
    // A category that holding OK picked up is put down again.
    b.0.context_menu = None;
    b.0.menus[0].reordering = true;
    b.0.hold_did = Some((Instant::now() - Duration::from_millis(3950), 1));
    b.0.tell_bug();
    assert!(!b.0.menus[0].reordering && b.0.menus.len() == 1 && !b.0.closing);
    assert_eq!(crate::settings::sub(&bench(json!({"settingsRows":{"system":["remote","update"]}})).0.data, "system").items[0].id, "remotePage");
    // The service hears at once that a video opened, and that it closed.
    let mut b = bench(json!({}));
    TELL_VIDEO.store(true, std::sync::atomic::Ordering::Relaxed);
    b.0.player = player::sample();
    quiet(&mut b);
    b.0.update(g).unwrap();
    assert!(b.1.try_iter().any(|j| j.url == "/scarlet/video?on=1"));
    quiet(&mut b);
    b.0.player = Default::default();
    b.0.update(g).unwrap();
    assert!(b.1.try_iter().any(|j| j.url == "/scarlet/video?on=0"));
    TELL_VIDEO.store(false, std::sync::atomic::Ordering::Relaxed);
    // Quick Settings: each leaves first, then asks for its own.
    for (id, url) in [("bug", "/cmd/bug-later"), ("relaunch", "/cmd/restart-launcher")] {
        let mut b = bench(json!({"ccShown":[id],"ccFeatureButtonsManaged":true,"ccPixelButtonsManaged":true,"ccDimButtonManaged":true}));
        b.0.show(Quick);
        b.0.drawer.at = b.0.drawer.buttons.iter().position(|k| k.id == id).unwrap();
        quiet(&mut b);
        b.0.press(Key::Ok);
        assert!(b.0.closing && b.1.try_iter().any(|j| j.url == url), "{id}")
    }
    // The coloured buttons: not shown as mapped while the players have them, unless the viewer gave them a shortcut.
    let red = |action: &str| json!({"code":"398","button":"Red","action":action,"does":action,"choices":["tv","eco"],"hold":{},"presetHold":{},"holds":["eco"]});
    for (cfg, action, says) in [(json!({}), "player-bar", "Nothing"), (json!({"coloursShow":"own"}), "player-bar", "Its own: the pointer"), (json!({}), "eco", "eco"), (json!({"mediaColours":false}), "player-bar", "player-bar")] {
        let mut b = bench(cfg.clone());
        b.0.data.insert("remote".into(), json!({"available":true,"on":0,"total":1,"actions":{"eco":"Eco"},"buttons":[red(action)]}));
        let id = list(&crate::settings::spec()["remote"]).iter().position(|k| k["code"] == "398").unwrap();
        assert_eq!(super::remote::ways(&b.0.data, id).items[0].about, says, "{cfg} {action}");
        b.0.show(Launcher);
        b.0.show(Options(Section::Remote));
        frame_of(&mut b, g)
    }
    // Their switch on that page, reached with the arrows.
    let mut b = bench(json!({}));
    b.0.show(Launcher);
    b.0.show(Options(Section::Remote));
    b.0.data.insert("remote".into(), json!({"available":true,"on":0,"total":1,"buttons":[red("eco")]}));
    quiet(&mut b);
    // From the middle of the remote; in the column at the right it goes no further.
    for _ in 0..6 {
        b.0.press(Key::Right)
    }
    let at = |b: &Bench| b.0.menus.last().unwrap().current().selected().unwrap().title.clone();
    b.0.press(Key::Up);
    b.0.press(Key::Up);
    assert_eq!(at(&b), "Colours control the video");
    b.0.press(Key::Ok);
    assert_eq!(b.1.try_iter().find(|j| j.url == "/settings").unwrap().body.unwrap(), json!({"mediaColours":false}));
    b.0.press(Key::Up);
    b.0.press(Key::Up);
    b.0.press(Key::Left);
    assert_ne!(at(&b), "Colours control the video", "back to the remote itself");
    // Greyed where they do nothing, with the reason and with what they would do.
    let gone = |cfg: Value, page: &'static str, id: &str| {
        let b = bench(cfg);
        let t = crate::settings::sub(&b.0.data, page).items.into_iter().find(|t| t.id == id).unwrap();
        assert_eq!(t.dim, !t.does.is_empty(), "{id}");
        t.dim
    };
    for (cfg, page, id) in [(json!({"tvTab":"app"}), "media", "tv-tab"), (json!({"animeTab":"app"}), "layouts", "layouts.anime"), (json!({"dnd":true}), "messages", "notifications"), (json!({"idleSeconds":0}), "saver", "pausedIdleSeconds"),
        (json!({}), "media", "youtubeThumbsAll"), (json!({"mediaColours":false}), "remote-page", "coloursShow"), (json!({"settingsDesign":"split","submenuSettings":"tiles"}), "remote-page", "pointerNav"), (json!({"overallTheme":"midnight"}), "glass", "glassTint"),
        (json!({"scarletTvPrefs":{"autoplay":false}}), "tv-play", "nativeVideo"), (json!({"scarletTvPrefs":{"layout":"Gallery"}}), "tv-look", "hero")] {
        assert!(gone(cfg.clone(), page, id), "{id} does nothing with {cfg}")
    }
    for (cfg, page, id) in [(json!({}), "media", "tv-tab"), (json!({}), "messages", "notifications"), (json!({}), "saver", "pausedIdleSeconds"), (json!({"youtubeThumbs":"6"}), "media", "youtubeThumbsAll"), (json!({}), "remote-page", "coloursShow"), (json!({"settingsDesign":"split"}), "remote-page", "pointerNav"), (json!({"overallTheme":"midnight","themes":{"tv":"glass"}}), "glass", "glassTint"), (json!({}), "tv-look", "hero"), (json!({"scarletTvPrefs":{"auto":false}}), "tv-play", "nextSeason")] {
        assert!(!gone(cfg.clone(), page, id), "{id} works with {cfg}")
    }
    println!("Light under the pointer, recorded bugs, coloured buttons on the remote's page, greyed settings OK");
}
fn frame_of(b: &mut Bench, g: &mut Gpu) {
    b.0.frame(g, 1. / 60.);
}
/// Quick Settings as a new installation has them fit the screen whole in every look, also with a second city; with more, a row is whole
/// or a hint. An input that is off has a red dot. The buttons of the remote work while the service is not there yet.
fn check_first_minute(g: &mut Gpu) {
    for look in [json!({}), json!({"layouts":{"quick":"crimson"}}), json!({"layouts":{"quick":"square"}}), json!({"layouts":{"quick":"tempest"}}), json!({"ccClockZone":"Asia/Tokyo"}), json!({"profilesOff":true})] {
        let mut b = bench(look.clone());
        b.0.go(Home);
        b.0.show(Quick);
        b.0.frame(g, 1. / 60.);
        let d = &b.0.drawer;
        let least = if look["layouts"]["quick"] == "tempest" { 0.99 } else { 0.95 };
        assert!(d.height <= d.most && d.height * d.scale <= 1024.5 && d.scale >= least && d.buttons.iter().all(|k| k.q[1] + k.q[3] <= d.height - 40. && d.cut(k.q[1], k.q[3], d.most - 1.) == 1.), "{look}: {} of {} at {}", d.height, d.most, d.scale);
        for (i, a) in d.buttons.iter().enumerate() {
            for c in &d.buttons[i + 1..] {
                assert!(a.q[0] + a.q[2] <= c.q[0] || c.q[0] + c.q[2] <= a.q[0] || a.q[1] + a.q[3] <= c.q[1] || c.q[1] + c.q[3] <= a.q[1], "{look}: {} on {}", a.id, c.id)
            }
        }
    }
    let mut b = bench(json!({"ccApps":["app-1","app-2","a","b","c","d","e","f"]}));
    b.0.show(Quick);
    let d = &b.0.drawer;
    assert!(d.height > 1024. && d.cut(500., 58., 979.) == 1. && d.cut(950., 58., 979.) < 0.25);
    let mut b = bench(json!({}));
    b.0.data.insert("inputs".into(), json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"connected":true,"deviceState":"off"},{"id":"com.webos.app.hdmi2","port":2,"connected":true,"deviceState":"on"},{"id":"com.webos.app.hdmi3","port":3,"connected":true,"deviceState":"unknown"}]}));
    b.0.go(Home);
    // On, off and not known yet, for each choice of the viewer.
    use crate::model::{GREEN, GREY, RED};
    for (off, mark, want) in [("red", "dot", [RED, GREEN, GREY]), ("grey", "dot", [GREY, GREEN, RED]), ("red", "button", [RED, GREEN, GREY]), ("grey", "button", [GREY, GREEN, RED])] {
        for home in ["", "crimson", "tempest", "stillwater", "icons"] {
            b.0.data.insert("settings".into(), json!({"hdmiOff":off,"hdmiMark":mark,"layouts":{"home":home}}));
            b.0.rebuild();
            let row = &b.0.rows[1];
            let seen: Vec<_> = row.items.iter().map(|t| if mark == "dot" { t.dot.filter(|_| t.face.is_none()) } else { t.face.filter(|_| t.dot.is_none()) }.unwrap()).collect();
            assert!(seen == want && row.items.iter().map(|t| t.waits).collect::<Vec<_>>() == [false, false, true]);
            for at in [1, 2] {
                b.0.at = at;
                b.0.frame(g, 1. / 60.);
            }
        }
    }
    for (word, open) in [("control-center", Quick), ("inputs", Inputs), ("recents", Recent), ("tv-settings", Television)] {
        let mut b = bench(json!({}));
        b.0.go(Home);
        quiet(&mut b);
        b.0.reconnect = Some(Instant::now() + Duration::from_secs(600));
        assert!(b.0.starting());
        b.2.send(Reply::Button(word.into())).unwrap();
        b.0.update(g).unwrap();
        assert_eq!(b.0.menus.last().unwrap().kind, open);
        b.0.frame(g, 1. / 60.);
        if open == Television {
            answer(&mut b, g, "tvset", Err("Offline".into()));
            assert!(get(&b.0.data, "tvset").is_null() && b.0.menus.len() == 1, "it goes on waiting");
            quiet(&mut b);
            answer(&mut b, g, "home", Ok(json!({"id":"x"})));
            assert!(b.0.answered && b.1.try_iter().any(|j| j.url == "/tv-settings"), "asked again when the service is there")
        }
        b.0.press(Key::Back);
        b.2.send(Reply::Button("launcher".into())).unwrap();
        b.2.send(Reply::Button("nonsense".into())).unwrap();
        b.0.update(g).unwrap();
        assert_eq!(b.0.page, Home)
    }
    println!("The first minute: whole Quick Settings, red dots, the remote's buttons OK")
}
/// The large title of TV and Anime: it goes on by itself after so many seconds, or it is the title watched last.
fn check_hero(g: &mut Gpu) {
    let turn = |b: &mut Bench, g: &mut Gpu, after: u64| {
        b.0.featured_at = Instant::now() - Duration::from_secs(after);
        b.0.update(g).unwrap();
        b.0.rows[1].items[0].title.clone()
    };
    for (prefs, short, long) in [(json!({"layout":"Watched"}), 2, 4), (json!({"layout":"Cinema","heroEvery":"5 seconds"}), 4, 6), (json!({"layout":"Cinema","heroEvery":"1 second"}), 0, 2)] {
        let mut b = bench(json!({"scarletTvPrefs":prefs}));
        b.0.go(Tv);
        quiet(&mut b);
        for at in [1, 0] {
            b.0.at = at;
            let now = b.0.rows[1].items[0].title.clone();
            assert_eq!(turn(&mut b, g, short), now);
            let next = turn(&mut b, g, long);
            assert_ne!(next, now, "{prefs}");
            assert!(b.0.hero.turn.as_ref().is_some_and(|t| t.1.title == now));
            b.0.frame(g, 1. / 60.);
            assert_ne!(turn(&mut b, g, long), next)
        }
        // On My list and Details it waits: they act on the title that stands there.
        (b.0.at, b.0.rows[1].at) = (1, 1);
        let now = b.0.rows[1].items[0].title.clone();
        assert_eq!(turn(&mut b, g, 60), now);
        // OK in the moment it changed means the title before; a moment later the one that stands there.
        for (wait, before) in [(0, true), (400, false)] {
            (b.0.at, b.0.rows[1].at) = (1, 0);
            let was = b.0.rows[1].items[0].title.clone();
            let new = turn(&mut b, g, 60);
            std::thread::sleep(Duration::from_millis(wait));
            b.0.press(Key::Ok);
            assert_eq!(strv(&get(&b.0.data, "selection")["title"]), if before { was } else { new });
            b.0.press(Key::Back);
            quiet(&mut b)
        }
    }
    // The title watched last stands alone, and its text is asked for once.
    for (p, layout, recent, reply) in [
        (Tv, "Watched", json!([{"key":"tv-90","title":{"english":"Mine"},"season":2,"n":3,"format":"Series","banner":"https://a/b.jpg"}]), json!({"title":{"key":"tv-90","description":"What it is about.","logo":"https://a/l.png"}})),
        (Tv, "Cinema", json!([{"key":"tv-90","title":{"english":"Mine"},"season":2,"n":3,"format":"Series"}]), json!({"title":{"key":"tv-90","description":"What it is about."}})),
        (Anime, "Cinema", json!([{"anime_id":"mine-1","title":{"english":"Mine"},"n":3}]), json!({"anime":{"anime_id":"mine-1","description":"What it is about."}})),
    ] {
        let (k, prefs) = (p.kind(), if p == Tv { "scarletTvPrefs" } else { "scarletAnimePrefs" });
        let mut b = bench(json!({prefs:{"layout":layout,"hero":"Last watched"}}));
        let titles = b.0.data["tv"].clone();
        b.0.data.insert("anime".into(), if p == Anime { json!({"result":{"trending":[{"anime_id":"a-1","title":{"english":"Other"}}],"rows":[]}}) } else { titles });
        b.0.go(p);
        assert_eq!(b.0.rows[1].title, "Featured", "nothing was watched yet");
        b.0.data.insert(format!("list-{k}"), json!({"ready":true,"revision":1,"items":[],"recent":recent}));
        b.0.rebuild();
        quiet(&mut b);
        let row = &b.0.rows[1];
        assert!(row.title == crate::model::LAST_WATCHED && row.items.len() == 3 && row.items[0].title == "Mine" && row.items[0].note.contains('3'), "{}", row.items[0].note);
        assert_eq!(turn(&mut b, g, 60), "Mine");
        let key = format!("hero-{k}");
        let asked: Vec<_> = b.1.try_iter().filter(|j| j.key == key).collect();
        assert!(asked.len() == 1 && asked[0].body.as_ref().unwrap()["kind"] == "detail");
        answer(&mut b, g, &key, Ok(json!({"result":reply.clone()})));
        let Detail(item) = &b.0.rows[1].items[0].action else { panic!() };
        assert_eq!(item["description"], "What it is about.");
        b.0.update(g).unwrap();
        assert!(!b.1.try_iter().any(|j| j.key == key));
        let mut bare = reply.clone();
        bare[if p == Tv { "title" } else { "anime" }]["description"] = Value::Null;
        for (had, again) in [(bare, false), (Value::Null, true)] {
            b.0.data.insert(key.clone(), if had.is_null() { Value::Null } else { had[if p == Tv { "title" } else { "anime" }].clone() });
            b.0.rebuild();
            b.0.hero_asked.1 -= Duration::from_secs(61);
            b.0.wait.clear();
            b.0.update(g).unwrap();
            assert_eq!(b.1.try_iter().any(|j| j.key == key), again, "{k} {layout}")
        }
        b.0.at = 1;
        for _ in 0..4 {
            b.0.frame(g, 1. / 60.);
            b.0.press(Key::Right)
        }
        assert!(b.0.at == 1 && b.0.rows[1].at == 2)
    }
    println!("The large title: 1 to 5 seconds, or the last one watched OK")
}
/// The PC page plays films in the player app and shows everything else itself.
fn check_series(g: &mut Gpu) {
    let mut b = bench(json!({}));
    assert!(crate::model::header(get(&b.0.data, "settings")).items.iter().any(|t| t.title == "PC" && t.action == Go(Pc)));
    assert!(!crate::settings::sub(&b.0.data, "pc-tab").items.iter().any(|t| matches!(t.action, Launch(_))));
    b.0.go(Pc);
    let next = |b: &mut Bench, g: &mut Gpu, v: Value| {
        let j = b.1.try_iter().filter(|j| j.url.starts_with("/plex/")).last().unwrap();
        answer(b, g, &j.key, Ok(v));
        j.url
    };
    next(&mut b, g, json!({"sections":[{"title":"Shows","key":"4"}]}));
    next(&mut b, g, json!({"items":[{"key":"70","type":"show","title":"Series"},{"key":"71","type":"movie","title":"Film"}],"total":2}));
    let (i, j) = b.0.rows.iter().enumerate().find_map(|(i, r)| Some((i, r.items.iter().position(|t| t.title == "Series")?))).unwrap();
    (b.0.at, b.0.rows[i].at) = (i, j);
    b.0.press(Key::Ok);
    let episodes: Vec<_> = (1..5).map(|n| json!({"key":format!("{}", 80 + n),"season":1,"episode":n,"title":format!("Part {n}"),"watched":n < 3,"offset":if n == 3 { 60_000 } else { 0 },"duration":600_000})).collect();
    assert_eq!(next(&mut b, g, json!({"items":episodes,"next":2})), "/plex/episodes?show=70");
    let page = b.0.menus.last().unwrap().current();
    assert_eq!((page.at, page.items[0].note.as_str(), page.items[2].note.as_str()), (2, "Watched", "9 min left"));
    b.0.frame(g, 1. / 60.);
    b.0.press(Key::Ok);
    assert!(b.1.try_iter().any(|j| j.url == "/plex/native?key=83"));
    assert_eq!([json!(15), json!(30), json!(50), json!(100), Value::Null].map(|v| crate::model::ui_light(&json!({"uiLight":v}))), [15, 30, 30, 100, 100]);
    println!("PC: a series opens in Scarlet OK")
}
