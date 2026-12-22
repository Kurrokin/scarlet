//! Full-size pictures and frame times of the main screens, drawn into a private buffer with made-up titles and artwork.
//! Diagnostics only: `SCARLET_SHOTS=<folder> ./scarlet-check`. Nothing appears on the TV and its screen is never read.
use super::*;
use crate::decode::Pixels;

extern "C" {
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, p: *mut u8);
    fn glFinish();
    fn glClear(mask: u32);
}
fn art(g: &mut Gpu, key: &str, w: u32, h: u32, seed: u32, wall: bool) {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let hue = |k: u32| ((seed * 67 + k * 83) % 200 + 40) as f32;
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let ring = (((u - 0.62).hypot(v - 0.42) * 9.).sin() * 0.5 + 0.5) * 0.35 + 0.5;
            for k in 0..3 {
                let c = hue(k) * (1. - v * 0.6) + hue(k + 3) * v * 0.5 + 30. * u;
                rgba.push((c * ring).clamp(0., 255.) as u8)
            }
            rgba.push(255)
        }
    }
    let mut p = Pixels { w, h, rgba };
    if key.ends_with("#wash") {
        p.wash()
    }
    g.upload(key.into(), p, wall).unwrap()
}
/// CPU time of this thread in ms; a wait for the graphics driver does not count.
fn worked() -> f32 {
    extern "C" {
        fn clock_gettime(clock: i32, time: *mut [i32; 2]) -> i32;
    }
    let mut t = [0; 2];
    unsafe { clock_gettime(3, &mut t) };
    t[0] as f32 * 1000. + t[1] as f32 / 1e6
}
/// Page reads from storage or swap, times this thread waited, and times another took its place.
fn stalls() -> [i32; 3] {
    extern "C" {
        fn getrusage(who: i32, usage: *mut [i32; 18]) -> i32;
    }
    let mut u = [0; 18];
    unsafe { getrusage(1, &mut u) };
    [u[9], u[16], u[17]]
}
/// The GPU's own counters: time busy and time idle since the TV started (Mali's debug file, read only).
fn gpu() -> [f64; 2] {
    let text = std::fs::read_to_string("/sys/kernel/debug/mali0/dvfs_utilization").unwrap_or_default();
    let mut n = text.split_whitespace().filter_map(|w| w.parse::<f64>().ok());
    [n.next().unwrap_or(0.), n.next().unwrap_or(0.)]
}
/// Per cent of the time since `from` that the GPU was busy.
fn busy(from: [f64; 2]) -> f64 {
    let [b, i] = gpu();
    // The counter starts again from nothing now and then.
    (100. * (b - from[0]) / (b - from[0] + i - from[1]).max(1.)).clamp(0., 100.)
}
/// A new frame starts from nothing, as after a swap on the real screen. Without this the GPU first reads the last picture back
/// from memory, which takes longer than drawing.
fn fresh() {
    unsafe { glClear(0x4500) }
}
struct Camera {
    dir: String,
}
impl Camera {
    fn settle(&self, s: &mut Shell, g: &mut Gpu) {
        for _ in 0..45 {
            s.frame(g, 1. / 60.);
            g.flush();
            unsafe { glFinish() };
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    /// The very first frame of a page, with its letters still to be drawn.
    fn first(&self, s: &mut Shell, g: &mut Gpu, name: &str) {
        unsafe { glFinish() };
        g.drawn = (0, 0.);
        let start = Instant::now();
        let before = worked();
        let held = stalls();
        g.dry = true;
        s.frame(g, 0.);
        g.flush();
        g.dry = false;
        let dry = start.elapsed().as_secs_f32() * 1000.;
        let now = stalls();
        let [read, waited, pushed] = [now[0] - held[0], now[1] - held[1], now[2] - held[2]];
        s.frame(g, 1. / 60.);
        g.flush();
        let cpu = worked() - before;
        let sent = start.elapsed().as_secs_f32() * 1000.;
        unsafe { glFinish() };
        println!(
            "frame first {name}: {:.1} ms (cpu {cpu:.1}, letters pass {dry:.1} with {read} page reads, {waited} waits, {pushed} times pushed aside, handed over {sent:.1}); {} letters in {:.1} ms, atlas restarts {}",
            start.elapsed().as_secs_f32() * 1000.,
            g.drawn.0,
            g.drawn.1,
            g.restarts
        )
    }
    fn shot(&self, s: &mut Shell, g: &mut Gpu, name: &str) {
        self.first(s, g, name);
        self.settle(s, g);
        self.write(name)
    }
    /// The picture as it stands.
    fn write(&self, name: &str) {
        let mut rgba = vec![0u8; 1920 * 1080 * 4];
        unsafe { glReadPixels(0, 0, 1920, 1080, 0x1908, 0x1401, rgba.as_mut_ptr()) };
        std::fs::write(format!("{}/{name}.rgba", self.dir), rgba).unwrap()
    }
    /// Time to draw a frame completely, GPU included, while keys arrive every eighth frame.
    fn time(&self, s: &mut Shell, g: &mut Gpu, name: &str, keys: &[Key]) {
        let mut ms = vec![];
        let from = gpu();
        for i in 0..160 {
            if i % 8 == 0 {
                s.press(keys[i / 8 % keys.len()])
            }
            let (start, before) = (Instant::now(), worked());
            fresh();
            s.frame(g, 1. / 60.);
            g.flush();
            let cpu = worked() - before;
            unsafe { glFinish() };
            ms.push((start.elapsed().as_secs_f32() * 1000., cpu));
        }
        let single = busy(from);
        g.areas = Default::default();
        s.frame(g, 1. / 60.);
        g.flush();
        let mut areas: Vec<_> = g.areas.iter().collect();
        areas.sort_by(|a, b| b.1.total_cmp(a.1));
        let areas: Vec<_> = areas
            .iter()
            .filter(|a| *a.1 > 0.03)
            .map(|((mode, round), layers)| format!("{mode}{} {layers:.2}", if *round { "r" } else { "" }))
            .collect();
        // The same page at rest, whole and without each kind of quad.
        self.settle(s, g);
        let mut rest = |skip: Option<u8>| {
            g.skip = skip;
            g.calls = 0;
            let mut took = vec![];
            for _ in 0..24 {
                let start = Instant::now();
                fresh();
                s.frame(g, 1. / 60.);
                g.flush();
                unsafe { glFinish() };
                took.push(start.elapsed().as_secs_f32() * 1000.)
            }
            took.sort_by(f32::total_cmp);
            g.skip = None;
            (took[12], g.calls / 24)
        };
        let (whole, calls) = rest(None);
        let less: Vec<_> = [0, 1, 2, 3, 10, 11, 12, 16]
            .into_iter()
            .map(|m| (m, whole - rest(Some(m)).0))
            .filter(|v| v.1 > 0.3)
            .map(|(m, d)| format!("{m}: {d:.1}"))
            .collect();
        println!("rest {name}: {whole:.1} ms in {calls} calls; without kind {}", less.join(", "));
        println!("layers {name}: {}", areas.join(", "));
        ms.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mean = ms.iter().map(|v| v.0).sum::<f32>() / ms.len() as f32;
        let cpu = ms.iter().map(|v| v.1).sum::<f32>() / ms.len() as f32;
        println!(
            "frame {name}: mean {mean:.1} ms, 95 % {:.1}, slowest {:.1} (cpu {cpu:.1}, GPU busy {single:.0} %)",
            ms[ms.len() * 95 / 100].0,
            ms[ms.len() - 1].0
        )
    }
}
fn title(i: usize, kind: &str) -> Value {
    const NAMES: [&str; 12] = [
        "Harbour Lights",
        "The Long Winter",
        "Signal and Noise",
        "Paper Moons",
        "Northbound",
        "A Quiet Orchard",
        "Glass Mountain",
        "The Cartographer's Daughter",
        "Low Tide",
        "Ember Street",
        "Second Sunrise",
        "Copper Wire",
    ];
    let name = NAMES[i % NAMES.len()];
    json!({"key":format!("tv-{}", i + 1),"anime_id":format!("title-{}", i + 1),"title":{"english":name},"format":kind,
        "season_year":2016 + i % 10,"average_score":68 + i % 27,"dubbed":true,"language":"en","genres":["Drama","Mystery","Sci-Fi"],
        "banner_image":format!("https://art/b{}", i % 6),"cover_image":{"large":format!("https://art/c{}", i % 8)},
        "description":"A lighthouse keeper finds a radio that only receives tomorrow's news, and has one night to decide whom to warn. The town has its own reasons for keeping quiet, and the tide does not wait for anybody."})
}
/// The owner's own Home, for a comparison with Aurora's picture of the same data: a folder with the backend's answers and images.
fn real(g: &mut Gpu, cam: &Camera, dir: &str) {
    let read = |name: &str| std::fs::read(format!("{dir}/{name}")).unwrap();
    let mut data = Data::default();
    for key in ["settings", "apps", "inputs", "config", "wallpaper"] {
        data.insert(key.into(), serde_json::from_slice(&read(&format!("{key}.json"))).unwrap());
    }
    let images: Value = serde_json::from_slice(&read("images.json")).unwrap();
    let load = |g: &mut Gpu| {
        for i in list(&images) {
            let size = |k: &str| i[k].as_u64().unwrap() as u32;
            if let Some(p) = crate::decode::decode(&read(strv(&i["file"])), size("w"), size("h")) {
                g.upload(strv(&i["key"]).into(), p, i["wall"] == true).unwrap()
            }
        }
        let logo = crate::decode::decode(include_bytes!("../../app/youtube.webp"), 590, 332).unwrap();
        g.upload("@youtube".into(), logo, false).unwrap()
    };
    load(g);
    let wall = strv(&data["wallpaper"]["url"]).to_owned();
    let own = data["settings"].clone();
    let (svc, _jobs, _replies) = Service::isolated();
    let mut s = Shell::with_data(svc, data);
    s.intro = intro::Intro::Done;
    (s.wall, s.loaded) = (wall.clone(), wall);
    s.update_clock(true);
    s.rebuild();
    let looks: Value = std::env::var("SCARLET_LOOKS").ok().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(json!({"own":{}}));
    for (name, change) in looks.as_object().unwrap() {
        let mut cfg = own.clone();
        for (k, v) in change.as_object().unwrap() {
            cfg[k] = v.clone()
        }
        s.data.insert("settings".into(), cfg);
        s.go(Home);
        s.rebuild();
        s.at = s.rows.len() - 1;
        s.rows[s.at].at = 0;
        cam.shot(&mut s, g, &format!("real-{name}-home"));
        s.press(Key::Up);
        cam.shot(&mut s, g, &format!("real-{name}-input"));
        s.press(Key::Quick);
        cam.shot(&mut s, g, &format!("real-{name}-quick"));
        s.press(Key::Inputs);
        cam.shot(&mut s, g, &format!("real-{name}-picker"));
        s.go(Home);
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","youtube.leanback.v4","netflix","com.webos.app.hdmi1"]}));
        s.show(Recent);
        s.press(Key::Down);
        cam.shot(&mut s, g, &format!("real-{name}-recents"));
        s.go(Home);
        s.show(Launcher);
        cam.shot(&mut s, g, &format!("real-{name}-settings"));
        s.go(Apps);
        cam.shot(&mut s, g, &format!("real-{name}-apps"));
    }
    g.clear_wall().unwrap();
}
/// Blue Crimson with made-up titles and pictures, in its own theme and in the others.
fn blue_crimson(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let films: Vec<_> = (0..40)
        .map(|i| {
            json!({"key":format!("{}", 100 + i),"type":if i % 3 == 0 {"show"} else {"movie"},"title":title(i, "")["title"]["english"],
            "year":2012 + i % 14,"poster":format!("https://art/c{}", i % 8),"offset":if i == 1 {900} else {0},"duration":2400})
        })
        .collect();
    let all = json!({"theme":true,"home":true,"quick":true,"picker":true,"recents":true,"tv":true,"anime":true,"pc":true,"settings":true});
    let mut plain = all.clone();
    plain["theme"] = json!(false);
    for (name, overall, parts) in [("bc", "aurora", all), ("aurora", "aurora", plain.clone()), ("midnight", "midnight", plain)] {
        s.data.insert("settings".into(), settings("glass", overall, json!({"crimson":parts})));
        s.go(Home);
        s.at = s.rows.len() - 1;
        s.rows[s.at].at = 5;
        cam.shot(s, g, &format!("{name}-home"));
        for (page, kind) in [(Tv, "tv"), (Anime, "anime")] {
            s.go(Home);
            s.go(page);
            cam.shot(s, g, &format!("{name}-{kind}"));
            s.press(Key::Down);
            s.press(Key::Down);
            s.press(Key::Right);
            s.press(Key::Right);
            s.press(Key::Right);
            cam.shot(s, g, &format!("{name}-{kind}-shelf"));
        }
        if s.page == Anime {
            for _ in 0..6 {
                s.press(Key::Down)
            }
            cam.shot(s, g, &format!("{name}-anime-last"))
        }
        s.go(Home);
        s.data.insert("pc-sections".into(), json!([{"key":"1","title":"Films"},{"key":"2","title":"Series"},{"key":"3","title":"Documentaries"}]));
        s.go(Pc);
        s.data.insert("pc-library".into(), json!("1"));
        s.data.insert("pc-items".into(), json!(films));
        s.data.insert("pc-more".into(), json!(true));
        s.rebuild();
        s.at = 3;
        s.rows[3].at = 2;
        cam.shot(s, g, &format!("{name}-pc"));
        (s.at, s.rows[2].at) = (2, 0);
        cam.shot(s, g, &format!("{name}-pc-first"));
        s.go(Home);
        let usual = s.data["inputs"].clone();
        s.data.get_mut("inputs").unwrap()["current"] = json!("com.webos.app.hdmi2");
        s.show(Inputs);
        cam.shot(s, g, &format!("{name}-picker"));
        s.press(Key::Left);
        cam.shot(s, g, &format!("{name}-picker-current"));
        s.data.insert("inputs".into(), json!({"inputs":[]}));
        s.go(Home);
        s.show(Inputs);
        cam.shot(s, g, &format!("{name}-picker-none"));
        s.data.insert("inputs".into(), usual);
        s.go(Home);
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-0","app-1","com.webos.app.hdmi1"]}));
        s.show(Recent);
        cam.shot(s, g, &format!("{name}-recents"));
        if name == "bc" {
            s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-1","com.webos.app.hdmi1"]}));
            s.menus[0].refresh(&s.data);
            for i in 0..3 {
                s.frame(g, 0.03);
                g.flush();
                cam.write(&format!("bc-recents-closing-{i}"))
            }
            s.go(Home);
            s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-0","app-1","app-2","app-3","app-4","com.webos.app.hdmi1"]}));
            s.show(Recent);
            cam.shot(s, g, "bc-recents-7");
            s.go(Home);
            s.data.insert("tvset".into(), json!({"changed":0,"pages":[{"id":"picture","items":[{"id":"picture.backlight","title":"OLED brightness","about":"How bright the whole screen is.","kind":"range","min":0,"max":100,"step":1,"value":60,"label":"60"},{"id":"picture.tint","title":"Tint","about":"Between red and green.","kind":"range","min":-50,"max":50,"step":1,"value":10,"label":"10"}]}]}));
            s.show(Television);
            s.press(Key::Ok);
            s.press(Key::Down);
            cam.shot(s, g, "bc-tv-settings");
            s.press(Key::Ok);
            cam.shot(s, g, "bc-tv-bar");
            s.data.remove("tvset");
        }
        s.go(Home);
        s.show(Launcher);
        s.press(Key::Ok);
        for _ in 0..5 {
            s.press(Key::Down)
        }
        cam.shot(s, g, &format!("{name}-settings"));
        s.press(Key::Ok);
        cam.shot(s, g, &format!("{name}-settings-pick"));
        s.go(Home);
        s.show(Quick);
        cam.shot(s, g, &format!("{name}-quick"));
        cam.time(s, g, &format!("{name} Quick"), &[Key::Right, Key::Right, Key::Up]);
        s.go(Home);
        s.at = s.rows.len() - 1;
        cam.time(s, g, &format!("{name} Home"), &[Key::Right, Key::Right, Key::Left]);
        for (page, keys) in [(Tv, [Key::Down, Key::Down, Key::Right, Key::Right]), (Anime, [Key::Down, Key::Right, Key::Right, Key::Down]), (Pc, [Key::Down, Key::Right, Key::Down, Key::Down])] {
            s.go(Home);
            s.go(page);
            cam.settle(s, g);
            cam.time(s, g, &format!("{name} {}", page.kind()), &keys)
        }
    }
}
pub fn shots(g: &mut Gpu, dir: String) {
    let cam = Camera { dir };
    if let Ok(dir) = std::env::var("SCARLET_REAL") {
        return real(g, &cam, &dir);
    }
    let (svc, _jobs, _replies) = Service::isolated();
    let mut data = Data::default();
    let apps: Vec<_> = [
        "Netflix", "YouTube", "Plex", "Jellyfin", "Prime Video", "Disney+", "Spotify", "Browser", "Twitch", "Apple TV",
        "Homebrew", "Settings", "Gallery", "Music",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| json!({"id":format!("app-{i}"),"title":t}))
    .collect();
    let dock: Vec<_> = apps.iter().take(9).map(|a| a["id"].clone()).collect();
    data.insert("apps".into(), json!({"apps":apps,"dock":dock}));
    data.insert(
        "inputs".into(),
        json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"shown":"ps5","connected":true,"signalActive":true},
            {"id":"com.webos.app.hdmi2","port":2,"shown":"pc","connected":true},{"id":"com.webos.app.hdmi3","port":3,"shown":"streamer","connected":true},
            {"id":"com.webos.app.hdmi4","port":4}]}),
    );
    data.insert("update".into(), json!({"current":"2.6.10"}));
    data.insert("media".into(), json!({"configured":true,"region":"NO"}));
    data.insert("status".into(), json!({"wifi":{"on":true,"ssid":"Living room"}}));
    data.insert(
        "picture".into(),
        json!({"modes":["cinema","standard"],"pictureMode":"cinema","backlight":60}),
    );
    data.insert(
        "privacy".into(),
        json!({"adblock":{"mode":"ads","names":214},"acr":{"on":false},"limitTracking":true,
            "lgSettings":[{"id":"homePromotion","section":"promotions","title":"Sponsored tiles on Home","on":false},{"id":"aiNudge","section":"promotions","title":"Smart tips","on":true}],
            "consent":{"available":true,"rows":[{"key":"a","label":"Personalised advertising","settable":true,"enabled":false}]},
            "services":[{"id":"sportsalarm","title":"LG Sports alerts","present":true,"disabled":true},{"id":"uploadd","title":"Telemetry & diagnostics uploader","present":true,"disabled":true}],
            "removable":[{"id":"x","title":"Tips","present":true,"removed":true}],"lgChannelsBlocked":false}),
    );
    let settings = |theme: &str, overall: &str, more: Value| {
        let mut cfg = json!({"theme":theme,"overallTheme":overall,"glassTint":"none","scarletTvGrid":true,"scarletAnimeGrid":true,
            "tvTab":"integrated","animeTab":"integrated","pcAppearance":"previous","activeProfile":"a","clockTemp":true,
            "profiles":{"list":[{"id":"a","name":"Alex","color":"#4a7dff","face":"🦊"},{"id":"b","name":"Robin","color":"#ff8a3d","face":""},{"id":"c","name":"Sam","color":"#2bb7a3","face":"🐼"}]}});
        for (k, v) in more.as_object().unwrap() {
            cfg[k] = v.clone()
        }
        cfg
    };
    let items = |from: usize, n: usize, kind: &str| (from..from + n).map(|i| title(i, kind)).collect::<Vec<_>>();
    let rows = json!([{"title":"Shows of the week","items":items(0, 12, "Series")},{"title":"Movies of the week","items":items(5, 12, "Movie")},
        {"title":"Top rated","items":items(2, 12, "Series")}]);
    let catalog = json!({"result":{"trending":items(0, 6, "Series"),"rows":rows,"latest_aired":items(3, 12, "Series"),
        "new_on_site":items(6, 12, "Movie"),"upcoming":items(1, 12, "Series"),
        "providers":[{"name":"Northflix","key":"n"},{"name":"Primo","key":"p"},{"name":"Criterium","key":"c"},{"name":"Mubi","key":"m"},{"name":"Hulo","key":"h"}]}});
    data.insert("tv".into(), catalog.clone());
    data.insert("anime".into(), catalog);
    let mut recent = title(4, "Series");
    recent["time"] = json!(900);
    recent["durationSec"] = json!(2400);
    recent["n"] = json!(3);
    data.insert(
        "list-tv".into(),
        json!({"ready":true,"revision":1,"items":[],"recent":[recent],"releases":[],"ratings":{},"watchedTitles":{}}),
    );
    data.insert("settings".into(), settings("glass", "aurora", json!({})));
    // Avatars from the TV's own emoji font, as the image worker makes them.
    for (face, png) in crate::decode::avatar_images() {
        if let Some(p) = crate::decode::decode(&png, 64, 64) {
            g.upload(format!("@face:{face}"), p, false).unwrap()
        }
    }
    let mut s = Shell::with_data(svc, data);
    s.intro = intro::Intro::Done;
    let pictures = |g: &mut Gpu| {
        for i in 0..6 {
            art(g, &format!("https://art/b{i}"), 480, 270, i, false);
        }
        for i in 0..8 {
            art(g, &format!("https://art/c{i}"), 276, 405, i + 7, false);
        }
        for i in [0, 1, 3] {
            art(g, &format!("https://art/b{i}#hero"), 1280, 720, i, false);
            art(g, &format!("https://art/b{i}#wash"), 64, 36, i, false);
        }
        // All of them have to stay in the picture cache, or a page is drawn and timed without its art.
        for i in 0..6 {
            assert!(g.cached(&format!("https://art/b{i}")))
        }
        for i in 0..8 {
            assert!(g.cached(&format!("https://art/c{i}")))
        }
        for i in [0, 1, 3] {
            assert!(g.cached(&format!("https://art/b{i}#hero")))
        }
    };
    art(g, "wall", 960, 540, 3, true);
    s.rebuild();
    s.go(Home);
    s.at = s.rows.len() - 1;
    s.rows[s.at].at = 2;
    cam.shot(&mut s, g, "home-glass");
    s.show(Quick);
    cam.shot(&mut s, g, "quick-glass");
    s.show(Options(Section::Profiles));
    s.press(Key::Right);
    cam.shot(&mut s, g, "profiles");
    s.profile_menu("b");
    cam.shot(&mut s, g, "profile-menu");
    s.context_menu = None;
    s.show(Options(Section::PersonPicture(1)));
    cam.shot(&mut s, g, "profile-picture");
    s.back();
    s.show(Options(Section::PersonDelete(1)));
    cam.shot(&mut s, g, "profile-delete");
    s.back();
    s.act(Type(json!({"for":"profile"})));
    cam.shot(&mut s, g, "profile-name");
    s.data.insert("name-draft".into(), json!("TV r"));
    s.menus.last_mut().unwrap().groups[0].at = 1;
    cam.shot(&mut s, g, "profile-name-small");
    s.menus.last_mut().unwrap().groups[0].items[40].note = "On".into();
    s.menus.last_mut().unwrap().groups[0].at = 9;
    cam.shot(&mut s, g, "profile-name-caps");
    s.press(Key::Up);
    cam.shot(&mut s, g, "profile-name-caps-on");
    s.go(Home);
    s.show(Launcher);
    cam.shot(&mut s, g, "settings-list");
    s.press(Key::Ok);
    cam.shot(&mut s, g, "settings-split");
    s.press(Key::Ok);
    cam.shot(&mut s, g, "settings-choice");
    s.go(Home);
    for (look, name) in [("sidebar", "settings-sidebar"), ("tiles", "settings-tiles")] {
        s.data.insert(
            "settings".into(),
            settings("glass", "aurora", json!({"settingsDesign":look})),
        );
        s.show(Launcher);
        s.press(Key::Down);
        s.press(Key::Ok);
        cam.shot(&mut s, g, name);
        s.go(Home);
    }
    s.show(Options(Section::Privacy("main")));
    cam.shot(&mut s, g, "privacy");
    s.act(Show(Options(Section::Privacy("lockdown"))));
    cam.shot(&mut s, g, "privacy-lockdown");
    s.go(Home);
    s.say("Weather: Oslo, Norway");
    cam.shot(&mut s, g, "toast");
    s.notice = None;
    s.go(Apps);
    cam.shot(&mut s, g, "apps");
    s.data.insert(
        "settings".into(),
        settings("glass", "midnight", json!({"theme":"glass"})),
    );
    s.go(Home);
    s.at = 0;
    cam.shot(&mut s, g, "home-midnight");
    s.show(Launcher);
    s.press(Key::Down);
    s.press(Key::Ok);
    cam.shot(&mut s, g, "settings-midnight");
    s.data.insert("settings".into(), settings("classic", "aurora", json!({})));
    s.go(Home);
    s.at = s.rows.len() - 1;
    cam.shot(&mut s, g, "home-classic");
    s.show(Launcher);
    s.press(Key::Ok);
    cam.shot(&mut s, g, "settings-classic-home");
    pictures(g);
    if std::env::var("SCARLET_CRIMSON").is_ok() {
        blue_crimson(&mut s, g, &cam, &settings);
        s.data.insert("settings".into(), settings("glass", "aurora", json!({"glassTint":"orange","glassTintStrength":"medium"})));
        s.go(Home);
        s.show(Quick);
        cam.shot(&mut s, g, "tint-quick-on");
        // Over another app with a bright, blurred picture behind, as Screen glass gives it.
        let (svc, _jobs, _replies) = Service::isolated();
        let mut p = Shell::with_data(svc, s.data.clone());
        let parts = json!({"theme":true,"quick":true,"picker":true,"recents":true});
        p.data.insert("settings".into(), settings("glass", "aurora", json!({"screenGlass":"30","crimson":parts})));
        p.data.get_mut("inputs").unwrap()["current"] = json!("com.webos.app.hdmi2");
        p.open_panel();
        p.keep_panel(true);
        for (i, key) in ["quick", "inputs", "recents"].into_iter().enumerate() {
            p.idle_event(Ok(json!({"key":key,"session":format!("8-{i}"),"version":1})));
            let bright: Vec<u8> = (0..480 * 270).flat_map(|n| { let v = 200 + (n % 480 / 12) as u8; [v, v, 235, 255] }).collect();
            g.upload("wall".into(), crate::decode::Pixels { w: 480, h: 270, rgba: bright }, true).unwrap();
            (p.wall, p.loaded) = ("wall".into(), "wall".into());
            for _ in 0..8 {
                p.frame(g, 1. / 60.);
                g.flush();
                p.panel_swapped();
                std::thread::sleep(Duration::from_millis(16))
            }
            cam.shot(&mut p, g, &format!("hdmi-{key}"));
            p.park(g).unwrap()
        }
        return;
    }
    for (layout, theme, name) in [
        ("Watched", "", "tv-watched"),
        ("Cinema", "", "tv-cinema"),
        ("Netflix", "Midnight", "tv-netflix-midnight"),
        ("Prime Video", "Liquid Glass", "tv-prime-liquid"),
        ("Apple TV", "", "tv-appletv"),
        ("Gallery", "", "tv-gallery"),
        ("Spotlight", "", "tv-spotlight"),
        ("Cinema", "Midnight", "tv-cinema-midnight"),
        ("Gallery", "Midnight", "tv-gallery-midnight"),
        ("Prime Video", "Midnight", "tv-prime-midnight"),
    ] {
        s.data.insert(
            "settings".into(),
            settings("glass", "aurora", json!({"scarletTvPrefs":{"layout":layout,"theme":theme}})),
        );
        s.go(Home);
        s.go(Tv);
        cam.shot(&mut s, g, name);
        if layout == "Watched" {
            s.press(Key::Right);
            cam.shot(&mut s, g, "tv-watched-duo");
            s.press(Key::Left)
        }
        if matches!(layout, "Watched" | "Netflix") {
            s.press(Key::Down);
            s.press(Key::Down);
            s.press(Key::Right);
            cam.shot(&mut s, g, &format!("{name}-shelf"));
        }
    }
    // A Top 10 above posters, and posters above wide cards: the text of the shelf below is whole or off the screen.
    let usual = s.data["tv"].clone();
    let mut ranked = usual.clone();
    let lists = ranked["result"]["rows"].as_array_mut().unwrap();
    let mut top = lists[1].clone();
    top["title"] = json!("Top 10 this week");
    lists.insert(0, top);
    s.data.insert("tv".into(), ranked);
    s.data.insert("settings".into(), settings("glass", "aurora", json!({"scarletTvPrefs":{"layout":"Watched"}})));
    s.go(Home);
    s.go(Tv);
    while s.rows[s.at].key != "ranked" {
        let from = s.at;
        s.press(Key::Down);
        assert!(s.at > from, "no Top 10 shelf")
    }
    cam.shot(&mut s, g, "tv-watched-top10");
    s.press(Key::Down);
    cam.shot(&mut s, g, "tv-watched-posters");
    s.data.insert("tv".into(), usual);
    let episodes: Vec<_> = (1..=23)
        .map(|n| json!({"n":n,"t":format!("Chapter {n}"),"date":"2026-03-14"}))
        .collect();
    let people: Vec<_> = ["Ida Berg", "Tom Vale", "Mira Quist", "Jon Aas", "Lea Holm", "Per Lund", "Ana Reis",
        "Odd Lie", "Eva Moe", "Nils Aune", "Siri Vik", "Kai Foss", "Una Dahl", "Leif Ness"]
        .iter()
        .map(|n| json!({"name":n,"role":"Lead"}))
        .collect();
    let detail = json!({"result":{"title":{"season":1,"genres":["Drama","Mystery"],"released":"2020-03-14","runtime":48,"average_score":84,"status":"Returning","cast":["Ida Berg","Tom Vale"],
        "banner":"https://art/b1","description":title(0, "")["description"],"people":people,"relations":items(2, 9, "Series")},
        "seasons":[{"n":1},{"n":2}],"episodes":episodes}});
    for (layout, name) in [
        ("Watched", "title-page"),
        ("Thumbnails", "title-thumbnails"),
        ("Classic", "title-classic"),
        ("Grid", "title-grid"),
    ] {
        s.data.insert(
            "settings".into(),
            settings("glass", "aurora", json!({"scarletTvPrefs":{"layout":"Watched","episodeLayout":layout}})),
        );
        s.go(Home);
        s.go(Tv);
        s.data.insert(
            "selection".into(),
            json!({"catalog":"tv","initialId":"tv-5","title":"Northbound","format":"Series","year":2020,"banner":"https://art/b1"}),
        );
        s.data.insert("detail".into(), detail.clone());
        s.show(Episodes);
        cam.shot(&mut s, g, name);
        s.press(Key::Down);
        cam.shot(&mut s, g, &format!("{name}-episodes"));
    }
    // The catalog header above a title page, a watched title, and Anime's own hero.
    s.data.insert(
        "settings".into(),
        settings("glass", "aurora", json!({"scarletTvPrefs":{"layout":"Cinema","theme":"Midnight","episodeLayout":"Watched"},"scarletAnimePrefs":{"layout":"Cinema"}})),
    );
    s.data.get_mut("list-tv").unwrap()["watchedTitles"] = json!({"tv-5":1});
    s.go(Home);
    s.go(Tv);
    s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"Northbound","format":"Series","year":2020,"banner":"https://art/b1"}));
    s.data.insert("detail".into(), detail.clone());
    s.show(Episodes);
    s.press(Key::Up);
    s.press(Key::Right);
    cam.shot(&mut s, g, "title-tabs-midnight");
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Down);
    cam.shot(&mut s, g, "title-seen-midnight");
    // An icon under focus, a film, a title too long for one line, and the shelves below the episodes.
    s.data.insert("settings".into(), settings("glass", "aurora", json!({"scarletTvPrefs":{"layout":"Watched","episodeLayout":"Watched"},"scarletAnimePrefs":{"layout":"Cinema"}})));
    let open = |s: &mut Shell, format: &str, name: &str, detail: &Value| {
        s.go(Home);
        s.go(Tv);
        s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":name,"format":format,"year":2020,"banner":"https://art/b1"}));
        s.data.insert("detail".into(), detail.clone());
        s.show(Episodes);
    };
    open(&mut s, "Series", "The Cartographer's Daughter and the Lighthouse at the End of the World", &detail);
    s.press(Key::Right);
    s.press(Key::Right);
    s.press(Key::Right);
    cam.shot(&mut s, g, "title-long-icon");
    for _ in 0..5 {
        s.press(Key::Down)
    }
    cam.shot(&mut s, g, "title-shelves");
    // Eleven faces fit beside each other while the shelf is scrolled.
    for _ in 0..8 {
        s.press(Key::Right)
    }
    cam.shot(&mut s, g, "title-cast");
    let faces = s.hits.iter().filter(|h| matches!(h.1, Focus::Option(1, 11))).count();
    assert_eq!(faces, 1, "the cast shelf leaves out its last visible face");
    let mut film = detail.clone();
    film["result"]["title"]["format"] = json!("Movie");
    film["result"]["title"]["cast"] = json!(["Alexandra Bergström", "Christopher Valentine", "Maria Quistgaard"]);
    film["result"]["seasons"] = json!([]);
    film["result"]["episodes"] = json!([{"n":1,"t":"Northbound"}]);
    open(&mut s, "Movie", "Northbound", &film);
    cam.shot(&mut s, g, "title-movie");
    let mut long = s.data["anime"].clone();
    for list in ["trending", "latest_aired"] {
        long["result"][list][0]["title"]["english"] = json!("The Apothecary Who Was Reborn as a Lighthouse Keeper in Another World")
    }
    let usual = s.data.insert("anime".into(), long).unwrap();
    s.go(Anime);
    s.press(Key::Down);
    cam.shot(&mut s, g, "anime-long");
    s.data.insert("anime".into(), usual);
    s.data.insert("selection".into(), json!({"catalog":"anime","initialId":"title-4","title":"Paper Moons","format":"TV","year":2019,"banner":"https://art/b3"}));
    s.data.insert("detail".into(), json!({"result":{"anime":{"format":"TV","status":"Finished","start_date":{"year":2019,"month":4,"day":6},"season_year":2019,"average_score":71,
        "genres":["Drama","Mystery","Sci-Fi"],"studios":[{"name":"Studio Lantern","is_main":true},{"name":"Harbour Committee","is_main":false}],"subbed":true,"dubbed":true,
        "banner_image":"https://art/b3","description":title(0, "")["description"],"relations":items(2, 9, "Series")},
        "episodes":(1..=12).map(|n| json!({"n":n,"t":format!("Chapter {n}"),"s":true,"d":n < 7})).collect::<Vec<_>>()}}));
    s.show(Episodes);
    cam.shot(&mut s, g, "title-anime");
    s.go(Home);
    s.go(Anime);
    s.press(Key::Down);
    cam.shot(&mut s, g, "anime-cinema");
    // PC with the posters of a Plex library.
    let films: Vec<_> = (0..24)
        .map(|i| json!({"key":format!("{}", 100 + i),"type":if i % 3 == 0 {"show"} else {"movie"},"title":title(i, "")["title"]["english"],
            "year":2012 + i % 14,"poster":format!("https://art/c{}", i % 8),"offset":if i == 1 {900} else {0},"duration":2400}))
        .collect();
    s.data.insert("pc-sections".into(), json!([{"key":"1","title":"Films"},{"key":"2","title":"Series"},{"key":"3","title":"Documentaries"}]));
    for (overall, theme, name) in [
        ("aurora", "cinema", "pc-cinema"),
        ("aurora", "showcase", "pc-showcase"),
        ("midnight", "cinema", "pc-midnight-pill"),
    ] {
        s.data.insert("settings".into(), settings(if overall == "midnight" {"midnight"} else {"glass"}, overall, json!({"pcTheme":theme})));
        s.go(Home);
        s.go(Pc);
        s.data.insert("pc-library".into(), json!("1"));
        s.data.insert("pc-items".into(), json!(films));
        s.data.insert("pc-more".into(), json!(true));
        s.rebuild();
        s.at = usize::from(overall != "midnight");
        cam.shot(&mut s, g, name);
        if name == "pc-cinema" {
            s.press(Key::Right);
            for _ in 0..4 {
                s.press(Key::Down)
            }
            cam.shot(&mut s, g, "pc-cinema-lower")
        }
        if theme == "showcase" {
            s.press(Key::Down);
            s.press(Key::Right);
            cam.shot(&mut s, g, "pc-poster")
        }
    }
    s.data.insert("settings".into(), settings("midnight", "midnight", json!({})));
    s.go(Home);
    s.show(Quick);
    s.press(Key::Down);
    cam.shot(&mut s, g, "quick-midnight");
    s.go(Home);
    s.show(Inputs);
    cam.shot(&mut s, g, "inputs-midnight");
    // Frame times at full size, with the GPU's work included. First nothing at all: what waiting for the GPU alone takes.
    let mut wait = 0.;
    for _ in 0..60 {
        let start = Instant::now();
        g.begin_opaque();
        g.rect([0., 0., 8., 8.], 0., WHITE);
        g.flush();
        unsafe { glFinish() };
        wait += start.elapsed().as_secs_f32() * 1000. / 60.
    }
    println!("frame Nothing: one at a time {wait:.1} ms");
    g.kinds(|name, draw| {
        let mut took = vec![];
        for _ in 0..20 {
            let start = Instant::now();
            fresh();
            draw();
            unsafe { glFinish() };
            took.push(start.elapsed().as_secs_f32() * 1000. / 8.)
        }
        took.sort_by(f32::total_cmp);
        println!("kind {name}: {:.2} ms a layer", took[10])
    });
    // A tile that did not change is not written back to memory, so a page at rest looks cheaper than the same page moving.
    // This difference belongs to the TV's memory and its state (screen off, an input in front), not to the page.
    for moving in [false, true] {
        let mut took = vec![];
        for i in 0..30 {
            let start = Instant::now();
            fresh();
            let c = if moving { i as f32 / 30. } else { 0.5 };
            g.begin_opaque();
            g.rect([0., 0., 1920., 1080.], 0., [c, 1. - c, 0.3, 1.]);
            g.flush();
            unsafe { glFinish() };
            took.push(start.elapsed().as_secs_f32() * 1000.)
        }
        took.sort_by(f32::total_cmp);
        println!("frame one layer, {}: {:.1} ms", if moving { "a new colour each time" } else { "the same" }, took[15])
    }
    // A known amount of work: see-through layers over the whole screen. The difference between two counts is the GPU's real
    // speed right now, which changes with what the TV is showing.
    for layers in [1, 4, 16, 64] {
        let mut took = vec![];
        for _ in 0..30 {
            let start = Instant::now();
            fresh();
            g.begin_opaque();
            for _ in 0..layers {
                g.rect([0., 0., 1920., 1080.], 0., [0.5, 0.4, 0.3, 0.1])
            }
            g.flush();
            unsafe { glFinish() };
            took.push(start.elapsed().as_secs_f32() * 1000.)
        }
        took.sort_by(f32::total_cmp);
        println!("frame {layers} full layers: {:.1} ms (fastest {:.1})", took[15], took[0]);
    }
    // The panels over HDMI, on a clear background: the picture's fourth channel says what shows through.
    let (svc, _panel_jobs, _panel_replies) = Service::isolated();
    let mut p = Shell::with_data(svc, s.data.clone());
    p.data.insert("settings".into(), settings("glass", "aurora", json!({"screenGlass":"0"})));
    p.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi2","app-0","app-1","com.webos.app.hdmi1","com.webos.app.hdmi3"]}));
    p.open_panel();
    p.keep_panel(true);
    for (i, key) in ["quick", "inputs", "recents"].into_iter().enumerate() {
        g.clear_wall().unwrap();
        p.idle_event(Ok(json!({"key":key,"session":format!("9-{i}"),"version":1})));
        for _ in 0..8 {
            p.frame(g, 1. / 60.);
            g.flush();
            p.panel_swapped();
            std::thread::sleep(Duration::from_millis(16))
        }
        cam.shot(&mut p, g, &format!("panel-{key}"));
        if key == "quick" {
            p.data.insert("settings".into(), settings("glass", "aurora", json!({"screenGlass":"0","glassTint":"teal","glassTintStrength":"medium"})));
            g.drawer_valid = false;
            cam.shot(&mut p, g, "panel-quick-teal");
            p.data.insert("settings".into(), settings("glass", "aurora", json!({"screenGlass":"0"})));
            g.drawer_valid = false
        }
        cam.time(&mut p, g, &format!("Panel {key}"), &[Key::Right, Key::Left]);
        p.park(g).unwrap()
    }
    pictures(g);
    s.data.insert("settings".into(), settings("glass", "aurora", json!({})));
    s.go(Home);
    s.at = s.rows.len() - 1;
    cam.time(&mut s, g, "Home dock", &[Key::Right, Key::Right, Key::Left]);
    s.show(Quick);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Quick Settings", &[Key::Down, Key::Down, Key::Up]);
    s.go(Home);
    s.show(Launcher);
    s.press(Key::Ok);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Settings page", &[Key::Down, Key::Down, Key::Up]);
    s.press(Key::Ok);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Panel over settings", &[Key::Down, Key::Up]);
    s.go(Tv);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "TV Watched", &[Key::Down, Key::Right, Key::Right, Key::Down, Key::Up]);
    s.data.insert("selection".into(), json!({"catalog":"tv","initialId":"tv-5","title":"Northbound","format":"Series","year":2020,"banner":"https://art/b1"}));
    s.data.insert("detail".into(), detail.clone());
    s.show(Episodes);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Title page", &[Key::Down, Key::Down, Key::Right, Key::Up]);
    s.go(Anime);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Anime Cinema", &[Key::Down, Key::Right, Key::Right, Key::Down, Key::Up]);
    s.go(Pc);
    s.data.insert("pc-library".into(), json!("1"));
    s.data.insert("pc-items".into(), json!(films));
    s.rebuild();
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "PC", &[Key::Down, Key::Right, Key::Down, Key::Up]);
}
