//! Full-size pictures and frame times of the main screens, drawn into a private buffer with made-up titles and artwork.
//! Diagnostics only: `SCARLET_SHOTS=<folder> ./scarlet-check`. Nothing appears on the TV and its screen is never read.
use super::*;
use crate::decode::Pixels;

extern "C" {
    fn glReadPixels(x: i32, y: i32, w: i32, h: i32, format: u32, kind: u32, p: *mut u8);
    fn glFinish();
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
    g.upload(key.into(), Pixels { w, h, rgba }, wall).unwrap()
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
        s.present(g, 1. / 60., true);
        let draw = start.elapsed().as_secs_f32() * 1000.;
        g.flush();
        let cpu = start.elapsed().as_secs_f32() * 1000.;
        unsafe { glFinish() };
        println!(
            "frame first {name}: {:.1} ms (cpu {cpu:.1}, before the last batch {draw:.1}); {} letters in {:.1} ms, atlas restarts {}",
            start.elapsed().as_secs_f32() * 1000.,
            g.drawn.0,
            g.drawn.1,
            g.restarts
        )
    }
    fn shot(&self, s: &mut Shell, g: &mut Gpu, name: &str) {
        self.first(s, g, name);
        self.settle(s, g);
        let mut rgba = vec![0u8; 1920 * 1080 * 4];
        unsafe { glReadPixels(0, 0, 1920, 1080, 0x1908, 0x1401, rgba.as_mut_ptr()) };
        std::fs::write(format!("{}/{name}.rgba", self.dir), rgba).unwrap()
    }
    /// Time to draw a frame completely, GPU included, while keys arrive every eighth frame.
    fn time(&self, s: &mut Shell, g: &mut Gpu, name: &str, keys: &[Key]) {
        let mut ms = vec![];
        for i in 0..160 {
            if i % 8 == 0 {
                s.press(keys[i / 8 % keys.len()])
            }
            let start = Instant::now();
            s.frame(g, 1. / 60.);
            g.flush();
            let cpu = start.elapsed().as_secs_f32() * 1000.;
            unsafe { glFinish() };
            ms.push((start.elapsed().as_secs_f32() * 1000., cpu))
        }
        ms.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mean = ms.iter().map(|v| v.0).sum::<f32>() / ms.len() as f32;
        let cpu = ms.iter().map(|v| v.1).sum::<f32>() / ms.len() as f32;
        println!(
            "frame {name}: mean {mean:.1} ms (cpu {cpu:.1}), 95 % {:.1}, slowest {:.1}",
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
pub fn shots(g: &mut Gpu, dir: String) {
    let cam = Camera { dir };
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
            "tvTab":"integrated","animeTab":"integrated","activeProfile":"a","clockTemp":true,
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
        for i in 0..4 {
            art(g, &format!("https://art/b{i}#hero"), 1280, 720, i, false);
            art(g, &format!("https://art/b{i}#wash"), 64, 36, i, false);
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
        if matches!(layout, "Watched" | "Netflix") {
            s.press(Key::Down);
            s.press(Key::Down);
            s.press(Key::Right);
            cam.shot(&mut s, g, &format!("{name}-shelf"));
        }
    }
    let episodes: Vec<_> = (1..=23)
        .map(|n| json!({"n":n,"t":format!("Chapter {n}"),"date":"2026-03-14"}))
        .collect();
    let people: Vec<_> = ["Ida Berg", "Tom Vale", "Mira Quist", "Jon Aas", "Lea Holm", "Per Lund", "Ana Reis"]
        .iter()
        .map(|n| json!({"name":n,"role":"Lead"}))
        .collect();
    let detail = json!({"result":{"title":{"season":1,"genres":["Drama","Mystery"],"runtime":48,"average_score":84,"status":"Returning","cast":["Ida Berg","Tom Vale"],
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
    }
    s.data.insert("settings".into(), settings("midnight", "midnight", json!({})));
    s.go(Home);
    s.show(Quick);
    s.press(Key::Down);
    cam.shot(&mut s, g, "quick-midnight");
    s.go(Home);
    s.show(Inputs);
    cam.shot(&mut s, g, "inputs-midnight");
    // Frame times at full size, with the GPU's work included.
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
    s.show(Episodes);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Title page", &[Key::Down, Key::Down, Key::Right, Key::Up]);
    s.go(Anime);
    cam.settle(&mut s, g);
    cam.time(&mut s, g, "Anime Cinema", &[Key::Down, Key::Right, Key::Right, Key::Down, Key::Up]);
}
