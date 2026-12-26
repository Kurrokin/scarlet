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
    // 99: a bright sky.
    let hue = |k: u32| if seed == 99 { 255. + k as f32 * 20. } else { ((seed * 67 + k * 83) % 200 + 40) as f32 };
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
        // SCARLET_ONLY=sub-: only the pictures whose names start so.
        if std::env::var("SCARLET_ONLY").is_ok_and(|p| !name.starts_with(&p)) {
            return;
        }
        self.first(s, g, name);
        self.settle(s, g);
        self.write(name)
    }
    /// The picture as it stands.
    fn write(&self, name: &str) {
        let mut rgba = vec![0u8; 1920 * 1080 * 4];
        unsafe { glReadPixels(0, 0, 1920, 1080, 0x1908, 0x1401, rgba.as_mut_ptr()) };
        // Over HDMI the fourth channel says what shows through: those stay raw. The others are small enough for the TV's memory.
        if name.starts_with("panel-") {
            return std::fs::write(format!("{}/{name}.rgba", self.dir), rgba).unwrap();
        }
        let rgb: Vec<u8> = rgba.chunks_exact(1920 * 4).rev().flat_map(|row| row.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]])).collect();
        let mut jpeg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode(&rgb, 1920, 1080, image::ColorType::Rgb8).unwrap();
        std::fs::write(format!("{}/{name}.jpg", self.dir), jpeg).unwrap()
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
            if let Some(mut p) = crate::decode::decode(&read(strv(&i["file"])), size("w"), size("h")) {
                if strv(&i["key"]).ends_with("#wash") {
                    p.wash()
                }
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
    // Title pages of PC with the library's own posters.
    if let Ok(pc) = std::fs::read(format!("{dir}/pc.json")) {
        let pc: Value = serde_json::from_slice(&pc).unwrap();
        s.data.insert("pc-sections".into(), json!([{"key":"1","title":"Series"}]));
        for (n, item) in list(&pc).iter().enumerate() {
            s.go(Home);
            s.go(Pc);
            s.data.insert("pc-library".into(), json!("1"));
            s.data.insert("pc-items".into(), json!([item["show"]]));
            s.rebuild();
            s.at = s.rows.iter().position(|r| r.items.iter().any(|t| matches!(t.action, PcSeries(..)))).unwrap();
            s.rows[s.at].at = 0;
            let act = s.rows[s.at].items[0].action.clone();
            s.act(act);
            let k = s.pc.pending.clone();
            s.pc_reply(&k, Ok(item["episodes"].clone()));
            cam.shot(&mut s, g, &format!("real-pc-{n}"));
            if n == 0 {
                s.show(Launcher);
                cam.shot(&mut s, g, "real-pc-settings")
            }
            s.menus.clear()
        }
        return;
    }
    let looks: Value = std::env::var("SCARLET_LOOKS").ok().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or(json!({"own":{}}));
    for (name, change) in looks.as_object().unwrap() {
        let mut cfg = own.clone();
        for (k, v) in change.as_object().unwrap() {
            cfg[k] = v.clone()
        }
        s.places.clear();
        s.data.insert("settings".into(), cfg);
        crate::model::dress(&mut s.data);
        s.go(Home);
        s.rebuild();
        s.at = s.rows.len() - 1;
        s.rows[s.at].at = 0;
        cam.shot(&mut s, g, &format!("real-{name}-home"));
        // The notification banners: the weather with its rain, and a line that needs two.
        s.data.get_mut("settings").unwrap()["notifications"] = json!(true);
        s.weather_banner(&json!({"current":{"temperature_2m":18.6,"weather_code":61},"daily":{"time":["2026-12-23"],"temperature_2m_max":[21.4],"temperature_2m_min":[9.6],"wind_gusts_10m_max":[104.]}}));
        for kind in ["rain", "wind"] {
            s.hold_banner();
            cam.shot(&mut s, g, &format!("real-{name}-banner-{kind}"));
            s.next_banner()
        }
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
        // The catalogs as the service answers them, when they are there.
        for page in [Tv, Anime] {
            let k = page.kind();
            let Ok(answer) = std::fs::read(format!("{dir}/{k}.json")) else { continue };
            s.data.insert(k.into(), serde_json::from_slice(&answer).unwrap());
            if let Some(saved) = std::fs::read(format!("{dir}/list-{k}.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
                s.data.insert(format!("list-{k}"), saved);
            }
            s.go(page);
            s.rebuild();
            cam.shot(&mut s, g, &format!("real-{name}-{k}"));
            for n in 1..4 {
                s.press(Key::Down);
                cam.shot(&mut s, g, &format!("real-{name}-{k}-{n}"))
            }
            if page == Tv {
                // The title page has the same tabs.
                s.press(Key::Ok);
                cam.shot(&mut s, g, &format!("real-{name}-tv-title"));
                s.menus.clear();
                s.slide = 0.
            }
            // A list behind the tabs, its last titles with the buttons, and the same while it loads and without titles.
            let section = if page == Tv { "Movies" } else { "Discover" };
            let Some(found) = std::fs::read(format!("{dir}/{k}-list.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { continue };
            for (n, result) in [("list", found["result"].clone()), ("loading", Value::Null), ("empty", json!({"results":[],"total":0}))] {
                s.data.insert("browse".into(), json!({"section":section,"summary":"Drama  ·  2024","offset":0,"pages":[],"filters":{"genre":"Drama"},"result":result}));
                s.rows = rows(&s.data, page);
                s.at = usize::from(s.rows.len() > 1);
                (s.vertical, s.scroll_goal) = (0., 0.);
                s.press(Key::Right);
                s.press(Key::Right);
                cam.shot(&mut s, g, &format!("real-{name}-{k}-{n}"));
                if n == "list" {
                    s.press(Key::Down);
                    cam.shot(&mut s, g, &format!("real-{name}-{k}-list-2"));
                    for _ in 0..20 {
                        s.press(Key::Down)
                    }
                    cam.shot(&mut s, g, &format!("real-{name}-{k}-list-end"))
                }
            }
            s.data.remove("browse");
        }
    }
    g.clear_wall().unwrap();
}
/// The dynamic header on its way into each page and back, in every layout of Home and with the clock and the button on either side.
fn header_moves(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let films: Vec<_> = (0..40).map(|i| json!({"key":format!("{}", 100 + i),"type":"movie","title":title(i, "")["title"]["english"],"year":2012 + i % 14,"poster":format!("https://art/c{}", i % 8),"duration":2400})).collect();
    s.data.insert("pc-sections".into(), json!([{"key":"3","title":"Torrents"},{"key":"4","title":"Torrent TV"},{"key":"6","title":"Torrent Movies"},{"key":"2","title":"TV Shows"},{"key":"1","title":"Movies"}]));
    s.data.insert("pc-library".into(), json!("3"));
    s.data.insert("pc-items".into(), json!(films));
    let only = std::env::var("SCARLET_BAR").unwrap_or_default();
    for (name, home, more) in [
        ("own", "", json!({})),
        ("merged", "", json!({"clockMerged":true})),
        ("left", "", json!({"barSide":"left"})),
        ("merged-left", "", json!({"clockMerged":true,"barSide":"left"})),
        ("crimson", "crimson", json!({})),
        ("tempest", "tempest", json!({})),
    ] {
        if only.len() > 1 && !only.split(',').any(|n| n == name) {
            continue;
        }
        let mut cfg = json!({"layouts":{"home":home,"tv":"crimson","pc":"crimson"},"themes":{"tv":"midnight","anime":"midnight","pc":"midnight"},"headerHidden":["walls"],
            "dynamicHeader":true,"hiddenLauncherApps":["app-3"],"scarletAnimePrefs":{"layout":"Cinema"}});
        for (k, v) in more.as_object().unwrap() {
            cfg[k] = v.clone()
        }
        s.data.insert("settings".into(), settings("glass", "aurora", cfg));
        crate::model::dress(&mut s.data);
        s.places.clear();
        s.update_clock(true);
        s.go(Home);
        cam.shot(s, g, &format!("bar-{name}-home"));
        s.at = 0;
        s.rows[0].at = s.rows[0].items.len() - 1;
        cam.shot(s, g, &format!("bar-{name}-home-button"));
        for (page, short) in [(Tv, "tv"), (Anime, "anime"), (Pc, "pc")] {
            for (to, way) in [(page, "in"), (Home, "out")] {
                s.go(to);
                if to == Pc {
                    s.rebuild()
                }
                for i in 0..=24 {
                    s.frame(g, 1. / 60.);
                    g.flush();
                    if i % 4 == 0 && (name == "own" || i == 12) {
                        cam.write(&format!("bar-{name}-{short}-{way}-{i:02}"))
                    }
                }
                if to != Home {
                    cam.shot(s, g, &format!("bar-{name}-{short}"));
                    s.at = 0;
                    s.rows[0].at = 0;
                    cam.shot(s, g, &format!("bar-{name}-{short}-arrow"));
                    s.rows[0].at = s.rows[0].items.len() - 2;
                    cam.shot(s, g, &format!("bar-{name}-{short}-tool"))
                }
            }
        }
        if name == "own" {
            // How long each picture of the movement takes, letters and GPU included.
            for on in [false, true] {
                s.data.get_mut("settings").unwrap()["dynamicHeader"] = json!(on);
                crate::model::dress(&mut s.data);
                s.rebuild();
            for (page, short) in [(Tv, "tv"), (Anime, "anime"), (Pc, "pc")] {
                for (to, way) in [(page, "in"), (Home, "out")] {
                    for _ in 0..2 {
                        s.go(to);
                        let (mut ms, mut worst) = (vec![], (0., String::new()));
                        for i in 0..22 {
                            let (start, before, held) = (Instant::now(), worked(), stalls());
                            fresh();
                            s.present(g, 1. / 60., i == 0);
                            g.flush();
                            let sent = start.elapsed().as_secs_f32() * 1000.;
                            unsafe { glFinish() };
                            let took = start.elapsed().as_secs_f32() * 1000.;
                            if i > 0 && took > worst.0 {
                                let now = stalls();
                                worst = (took, format!("picture {i}: handed over {sent:.1}, processor {:.1}, {} page reads, {} waits, {} times pushed aside", worked() - before, now[0] - held[0], now[1] - held[1], now[2] - held[2]))
                            }
                            ms.push(took)
                        }
                        let first = ms.remove(0);
                        ms.sort_by(f32::total_cmp);
                        println!("frame header {on} {short} {way}: first {first:.1}, middle {:.1}, longest {:.1} ms ({})", ms[10], ms[20], worst.1);
                        s.go(if to == Home { page } else { Home });
                        cam.settle(s, g)
                    }
                }
            }
            }
            // Turning round half way.
            s.go(Tv);
            for _ in 0..8 {
                s.frame(g, 1. / 60.);
                g.flush()
            }
            cam.write("bar-own-turn-1");
            s.go(Home);
            for i in 2..=5 {
                s.frame(g, 1. / 60.);
                g.flush();
                cam.write(&format!("bar-own-turn-{i}"))
            }
        }
        if matches!(name, "crimson" | "tempest") {
            // Blend under the large clock, over a bright picture.
            s.data.get_mut("settings").unwrap()["headerModes"] = json!({"home":"blend"});
            crate::model::dress(&mut s.data);
            art(g, "wall", 960, 540, 99, true);
            s.go(Home);
            cam.shot(s, g, &format!("bar-{name}-blend"));
            art(g, "wall", 960, 540, 3, true);
            s.data.get_mut("settings").unwrap().as_object_mut().unwrap().remove("headerModes");
            crate::model::dress(&mut s.data)
        }
        s.go(Apps);
        cam.shot(s, g, &format!("bar-{name}-apps"));
        s.at = 0;
        s.rows[0].at = s.rows[0].items.len() - 2;
        cam.shot(s, g, &format!("bar-{name}-apps-hidden"));
        if name == "own" {
            // Quick Settings with parts of its clock switched off.
            let before = s.data["settings"].clone();
            for quick in ["glass", "crimson", "tempest"] {
                for (name, off) in [("time", json!({"ccTime":false})), ("date", json!({"ccDate":false})), ("all", json!({"ccTime":false,"ccDate":false,"ccTemp":false,"ccClockZone":"","clockDate":false}))] {
                    let mut cfg = before.clone();
                    cfg["layouts"]["home"] = json!(if quick == "tempest" { "tempest" } else { "crimson" });
                    cfg["layouts"]["quick"] = json!(quick);
                    cfg["ccClockZone"] = json!("America/New_York");
                    for (k, v) in off.as_object().unwrap() {
                        cfg[k] = v.clone()
                    }
                    s.data.insert("settings".into(), cfg);
                    crate::model::dress(&mut s.data);
                    s.update_clock(true);
                    s.menus.clear();
                    s.go(Home);
                    s.show(Quick);
                    cam.shot(s, g, &format!("clock-{quick}-{name}"))
                }
            }
            s.show(Options(Section::Page("clock")));
            cam.shot(s, g, "clock-settings");
            s.data.get_mut("settings").unwrap()["ccClockZone"] = json!("America/New_York");
            s.show(Options(Section::Page("clock-quick")));
            cam.shot(s, g, "clock-settings-quick");
            s.menus.clear();
            s.data.insert("settings".into(), before.clone());
            crate::model::dress(&mut s.data);
            s.update_clock(true);
            s.go(Home);
            // The picker over Quick Settings, a list, and cards whose pictures are still on their way.
            s.go(Home);
            s.show(Quick);
            s.show(Inputs);
            cam.shot(s, g, "ten-picker");
            s.menus.clear();
            for (page, name) in [(Tv, "tv"), (Anime, "anime")] {
                s.go(page);
                for row in &mut s.rows {
                    for t in row.items.iter_mut().skip(2) {
                        if !t.icon.is_empty() && t.icon.starts_with("http") {
                            t.icon = "https://example.invalid/none.jpg".into();
                            t.progress = 0.004
                        }
                    }
                }
                cam.shot(s, g, &format!("ten-{name}"))
            }
            s.go(Home);
            // Quick Settings and the picker, round and square.
            for shape in ["", "square"] {
                let mut cfg = before.clone();
                cfg["layouts"]["quick"] = json!(shape);
                cfg["inputPickerTheme"] = json!(if shape.is_empty() { "overall" } else { "regular" });
                s.data.insert("settings".into(), cfg);
                crate::model::dress(&mut s.data);
                s.menus.clear();
                s.go(Home);
                s.show(Quick);
                cam.shot(s, g, &format!("shape-quick{shape}"));
                s.menus.clear();
                s.show(Inputs);
                cam.shot(s, g, &format!("shape-picker{shape}"));
                s.show(ManageInputs);
                cam.shot(s, g, &format!("shape-manage{shape}"));
                s.menus.clear();
                s.show(Quick);
                s.show(Options(Section::Page("clock")));
                cam.shot(s, g, &format!("shape-page{shape}"));
                s.menus.clear();
                s.data.get_mut("settings").unwrap()["themes"] = json!({"quick":"midnight"});
                crate::model::dress(&mut s.data);
                s.show(Quick);
                cam.shot(s, g, &format!("shape-midnight{shape}"))
            }
            s.menus.clear();
            s.data.insert("settings".into(), before.clone());
            crate::model::dress(&mut s.data);
            s.go(Home);
            // The other mode of each.
            s.data.get_mut("settings").unwrap()["headerModes"] = json!({"home":"blend","pc":"blend","tv":"blend","anime":"glass"});
            crate::model::dress(&mut s.data);
            for (page, short) in [(Home, "home"), (Pc, "pc"), (Tv, "tv"), (Anime, "anime"), (Apps, "apps")] {
                s.go(page);
                cam.shot(s, g, &format!("bar-other-{short}"))
            }
            s.go(Home);
            art(g, "wall", 960, 540, 99, true);
            cam.shot(s, g, "bar-other-bright");
            s.at = 0;
            s.rows[0].at = 2;
            cam.shot(s, g, "bar-other-bright-tab");
            art(g, "wall", 960, 540, 3, true);
            s.go(Home);
            s.show(Options(Section::Page("header")));
            cam.shot(s, g, "bar-other-settings");
            s.menus.clear();
            s.data.get_mut("settings").unwrap().as_object_mut().unwrap().remove("headerModes");
            crate::model::dress(&mut s.data);
            s.go(Pc);
            s.show(Options(Section::Pick("layouts.pc")));
            cam.shot(s, g, "clock-pc-pick");
            s.menus.clear();
            s.show(Options(Section::Page("pc-tab")));
            cam.shot(s, g, "clock-pc-tab");
            cam.shot(s, g, "bar-own-pc-settings");
            s.menus.clear()
        }
    }
}
/// Blue Crimson and Tempest with made-up titles and pictures, in their own theme and in the others.
fn blue_crimson(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let films: Vec<_> = (0..40)
        .map(|i| {
            json!({"key":format!("{}", 100 + i),"type":if i % 3 == 0 {"show"} else {"movie"},"title":title(i, "")["title"]["english"],
            "year":2012 + i % 14,"poster":format!("https://art/c{}", i % 8),"offset":if i == 1 {900} else {0},"duration":2400})
        })
        .collect();
    let all = |v: &str| json!({"home":v,"quick":v,"picker":v,"recents":v,"tv":"crimson","anime":"crimson","pc":"crimson","settings":"crimson"});
    let only = std::env::var("SCARLET_CRIMSON").unwrap_or_default();
    for (name, overall, layouts) in [
        ("bc", "crimson", all("crimson")),
        ("scarlet", "aurora", all("crimson")),
        ("liquid", "glass", all("crimson")),
        ("midnight", "midnight", all("crimson")),
        ("tempest", "crimson", all("tempest")),
        ("tempest-scarlet", "aurora", all("tempest")),
    ] {
        if only.len() > 1 && only != name {
            continue;
        }
        let new = layouts["home"] == "crimson";
        if name == "scarlet" {
            // The ordinary Home, without a tint.
            s.data.insert("settings".into(), settings("glass", "aurora", json!({})));
            s.go(Home);
            s.at = s.rows.len() - 1;
            cam.shot(s, g, "ordinary-home");
            s.show(Quick);
            cam.shot(s, g, "ordinary-quick");
            // A second city, and the wallpaper icon held.
            s.data.insert("settings".into(), settings("glass", "aurora", json!({"ccClockZone":"America/New_York"})));
            s.update_clock(true);
            s.go(Home);
            s.show(Quick);
            s.drawer.at = 0;
            cam.shot(s, g, "ordinary-quick-city");
            s.press(Key::Ok);
            cam.shot(s, g, "ordinary-quick-wall");
            s.data.insert("settings".into(), settings("glass", "midnight", json!({})));
            s.drawer.rebuild(&s.data);
            cam.shot(s, g, "ordinary-midnight-wall");
            s.press(Key::Back);
            cam.shot(s, g, "ordinary-midnight-icon");
        }
        s.data.insert("settings".into(), settings("glass", overall, json!({"layouts":layouts,"ccClockZone":"Asia/Tokyo"})));
        s.places.clear();
        s.update_clock(true);
        s.go(Home);
        s.at = s.rows.len() - 1;
        s.rows[s.at].at = 5;
        cam.shot(s, g, &format!("{name}-home"));
        s.press(Key::Up);
        cam.shot(s, g, &format!("{name}-home-input"));
        s.at = 0;
        s.rows[0].at = s.rows[0].items.len() - 1;
        cam.shot(s, g, &format!("{name}-home-quick-button"));
        let usual = s.data["inputs"].clone();
        s.data.get_mut("inputs").unwrap()["current"] = json!("com.webos.app.hdmi2");
        s.show(Inputs);
        cam.shot(s, g, &format!("{name}-picker"));
        s.press(Key::Left);
        cam.shot(s, g, &format!("{name}-picker-other"));
        if new {
            s.press(Key::Up);
            cam.shot(s, g, &format!("{name}-picker-manage"));
        }
        s.data.insert("inputs".into(), json!({"inputs":[]}));
        s.go(Home);
        s.show(Inputs);
        cam.shot(s, g, &format!("{name}-picker-none"));
        s.data.insert("inputs".into(), usual);
        s.go(Home);
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-0","app-1","com.webos.app.hdmi1"]}));
        s.show(Recent);
        cam.shot(s, g, &format!("{name}-recents"));
        s.press(if new { Key::Up } else { Key::Right });
        cam.shot(s, g, &format!("{name}-recents-close"));
        s.go(Home);
        s.show(Quick);
        cam.shot(s, g, &format!("{name}-quick"));
        for (id, short) in [("wifi", "tile"), ("brightness", "bar"), ("profile", "profile"), ("pictureCycle", "moving")] {
            if let Some(at) = s.drawer.buttons.iter().position(|b| b.id == id) {
                s.drawer.at = at;
                s.drawer.moving = short == "moving";
                s.drawer.dirty = true;
                cam.shot(s, g, &format!("{name}-quick-{short}"));
            }
        }
        (s.drawer.moving, s.drawer.adjusting, s.drawer.dirty) = (false, true, true);
        s.drawer.at = s.drawer.buttons.iter().position(|b| b.id == "wallTop").unwrap();
        cam.shot(s, g, &format!("{name}-quick-wall"));
        s.drawer.adjusting = false;
        s.drawer.dirty = true;
        cam.time(s, g, &format!("{name} Quick"), &[Key::Right, Key::Right, Key::Up]);
        s.go(Home);
        s.show(Launcher);
        s.press(Key::Ok);
        s.press(Key::Down);
        cam.shot(s, g, &format!("{name}-settings"));
        s.press(Key::Ok);
        cam.shot(s, g, &format!("{name}-settings-pick"));
        if name == "bc" {
            for (section, short) in [(Section::Sleep, "sleep"), (Section::Profiles, "profiles"), (Section::Privacy("promotions"), "privacy-list")] {
                s.back();
                s.show(Options(section));
                cam.shot(s, g, &format!("bc-settings-{short}"));
            }
        }
        s.go(Home);
        s.at = s.rows.len() - 1;
        cam.time(s, g, &format!("{name} Home"), &[Key::Right, Key::Right, Key::Left]);
        if !new {
            continue;
        }
        for (page, kind) in [(Tv, "tv"), (Anime, "anime")] {
            s.places.clear();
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
        s.go(Home);
        if name != "bc" {
            continue;
        }
        s.go(Apps);
        cam.shot(s, g, "bc-apps");
        s.go(Walls);
        cam.shot(s, g, "bc-walls");
        s.go(Home);
        s.at = s.rows.len() - 1;
        s.rows[s.at].at = 1;
        s.moving_dock = true;
        cam.shot(s, g, "bc-home-moving");
        s.moving_dock = false;
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-0","app-1","app-2","app-3","app-4","app-5","app-6","com.webos.app.hdmi1"]}));
        s.show(Recent);
        cam.shot(s, g, "bc-recents-9");
        for _ in 0..7 {
            s.press(Key::Right)
        }
        cam.shot(s, g, "bc-recents-9-end");
        s.data.insert("recent".into(), json!({"recent":[]}));
        s.menus[0].refresh(&s.data);
        cam.shot(s, g, "bc-recents-none");
        s.go(Home);
        s.data.insert("tvset".into(), json!({"changed":0,"pages":[{"id":"picture","items":[{"id":"picture.backlight","title":"OLED brightness","about":"How bright the whole screen is.","kind":"range","min":0,"max":100,"step":1,"value":60,"label":"60"},{"id":"picture.contrast","title":"Contrast","about":"Between dark and light.","kind":"range","min":0,"max":100,"step":1,"value":85,"label":"85"}]}]}));
        s.show(Television);
        s.press(Key::Ok);
        s.press(Key::Down);
        cam.shot(s, g, "bc-tv-settings");
        s.press(Key::Ok);
        cam.shot(s, g, "bc-tv-bar");
        s.data.remove("tvset");
        s.go(Home);
        for (page, keys) in [(Tv, [Key::Down, Key::Down, Key::Right, Key::Right]), (Anime, [Key::Down, Key::Right, Key::Right, Key::Down]), (Pc, [Key::Down, Key::Right, Key::Down, Key::Down])] {
            s.go(Home);
            s.go(page);
            cam.settle(s, g);
            cam.time(s, g, &format!("{name} {}", page.kind()), &keys)
        }
    }
}
/// Every page of the settings, in the owner's look and in the others.
fn setting_pages(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let i = |id: &str, title: &str, value: Value| {
        let mut v = json!({"id":id,"title":title,"about":"","kind":"choice","value":value,"label":"Standard","choices":[[value,"Standard"],["x","Other"]]});
        if value.is_boolean() {
            (v["kind"], v["label"]) = (json!("switch"), json!("On"))
        } else if value.is_number() {
            (v["kind"], v["min"], v["max"], v["step"], v["label"]) = (json!("range"), json!(0), json!(100), json!(1), json!(value.to_string()))
        }
        v
    };
    // Stand-ins for what the C4 sends (tv/tv-settings.js).
    let tv = json!({"changed":2,"pages":[
        {"id":"picture","items":[i("picture.pictureMode", "Picture mode", json!("cinema")),i("picture.backlight", "OLED brightness", json!(60)),i("picture.contrast", "Contrast", json!(85)),i("picture.brightness", "Black level", json!(50)),i("picture.sharpness", "Sharpness", json!(10)),i("picture.color", "Colour depth", json!(50)),i("picture.tint", "Tint", json!(0)),i("picture.colorTemperature", "White balance", json!(0)),i("picture.colorGamut", "Colour range", json!("auto")),i("picture.dynamicColor", "Dynamic colour", json!("off")),i("picture.gamma", "Gamma", json!("2.2")),i("picture.peakBrightness", "Peak brightness", json!("high")),i("picture.energySaving", "Energy saving", json!("off")),i("picture.eyeComfortMode", "Eye comfort", json!(false))]},
        {"id":"motion","items":[i("picture.superResolution", "Super resolution", json!("low")),i("picture.noiseReduction", "Noise reduction", json!("off")),i("picture.smoothGradation", "Smooth gradation", json!("low")),i("picture.truMotionMode", "TruMotion", json!("off")),i("picture.motionPro", "OLED Motion", json!("off")),i("picture.realCinema", "Real Cinema", json!(true))]},
        {"id":"sound","items":[i("sound.soundOutput", "Sound output", json!("tv")),i("sound.soundMode", "Sound mode", json!("standard")),i("sound.clearVoice", "Clear voice", json!(false)),i("sound.autoVolume", "Volume levelling", json!(true)),i("sound.audioBalance", "Balance", json!(0))]},
        {"id":"other","items":[i("other.uhdDeepColorHDMI1", "Deep Colour HDMI 1", json!(true)),i("other.uhdDeepColorHDMI2", "Deep Colour HDMI 2", json!(true)),i("other.simplinkEnable", "SIMPLINK", json!(true)),i("other.enableALLM", "Automatic low latency", json!(true)),i("other.gameGenre", "Game genre", json!("standard")),i("other.fpsCounter", "Frame counter", json!(false)),i("option.pointerSpeed", "Pointer speed", json!("normal")),i("option.pointerSize", "Pointer size", json!("medium")),i("picture.screenShift", "Screen move", json!(true)),i("option.quickStartMode", "Quick Start+", json!(false)),i("option.standByLight", "Standby light", json!(true)),i("option.menuTransparency", "Transparency", json!(true))]}]});
    s.data.insert("tvset".into(), tv);
    s.data.insert("features".into(), json!({"airplay":{"available":true,"enabled":true},"chromecast":{"available":true,"enabled":true},"miracast":{"available":false},"discovery":{"available":true,"enabled":false},"voice":{"available":true,"enabled":false},"webos":{"available":true,"enabled":true}}));
    s.data.insert("walls".into(), json!({"current":"a","list":[],"rotation":{"enabled":true,"minutes":30,"category":"nature","random":false}}));
    let own = json!({"settingsDesign":"sidebar"});
    let looks = [("own", "glass", own), ("split", "aurora", json!({"settingsDesign":"split"})), ("tiles", "aurora", json!({"settingsDesign":"tiles"})), ("classic", "aurora", json!({"settingsDesign":"classic"})), ("crimson", "crimson", json!({"layouts":{"settings":"crimson"}})), ("side", "crimson", json!({"settingsDesign":"sidebar"}))];
    // In parts, so none takes long: SCARLET_PAGES=own-l, own-t or other.
    let only = std::env::var("SCARLET_PAGES").unwrap_or_default();
    for (look, overall, more) in looks {
        if only == "other" && look == "own" || only.starts_with("own") && look != "own" {
            continue;
        }
        s.data.insert("settings".into(), settings("glass", overall, more));
        for (panel, short) in [(Launcher, "l"), (Television, "t")] {
            if only.starts_with("own") && !only.ends_with(short) {
                continue;
            }
            s.go(Home);
            s.show(panel);
            let all = look == "own";
            for n in 0..s.menus[0].groups.len() {
                if !all && !matches!(n, 0 | 3) {
                    continue;
                }
                let m = &mut s.menus[0];
                (m.group, m.side) = (n, false);
                m.sub.clear();
                m.groups[n].at = 0;
                m.turned -= Duration::from_secs(1);
                let key = m.groups[n].key;
                cam.shot(s, g, &format!("set-{look}-{short}{n:02}-{key}"));
                if n == 0 {
                    s.menus[0].side = true;
                    cam.shot(s, g, &format!("set-{look}-{short}-list"));
                    s.menus[0].side = false;
                    s.press(Key::Down);
                    s.press(Key::Ok);
                    cam.shot(s, g, &format!("set-{look}-{short}-choice"));
                    s.press(Key::Back);
                    cam.settle(s, g);
                    s.menus[0].reordering = true;
                    cam.shot(s, g, &format!("set-{look}-{short}-moving"));
                    s.menus[0].reordering = false;
                    let last = s.menus[0].current().items.len() - 1;
                    s.menus[0].page_mut().at = last;
                    cam.settle(s, g);
                    s.press(Key::Ok);
                    cam.shot(s, g, &format!("set-{look}-{short}-choice-low"));
                    s.press(Key::Back);
                    cam.settle(s, g);
                    if short == "l" {
                        for (section, name) in [(Section::Sleep, "sleep"), (Section::Profiles, "profiles"), (Section::Privacy("services"), "services")] {
                            s.show(Options(section));
                            cam.shot(s, g, &format!("set-{look}-beside-{name}"));
                            s.press(Key::Back);
                            cam.settle(s, g)
                        }
                    }
                    s.menus[0].page_mut().at = 0;
                }
                let subs: Vec<_> = s.menus[0].current().items.iter().filter_map(|t| if let Sub(id) = t.action { Some(id) } else { None }).collect();
                for id in subs.into_iter().take(if all { 9 } else { 1 }) {
                    s.menus[0].sub.clear();
                    s.open_page(id);
                    s.menus[0].turned -= Duration::from_secs(1);
                    cam.shot(s, g, &format!("set-{look}-{short}{n:02}-{key}-{id}"));
                }
                s.menus[0].sub.clear()
            }
        }
        s.go(Home)
    }
}
/// SCARLET_CAST=1: the tiles and pages of AirPlay and the like, and the question before LG's settings.
fn casting(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    for (name, overall, layouts) in [("scarlet", "aurora", json!({})), ("glass", "glass", json!({})), ("midnight", "midnight", json!({})),
        ("crimson", "crimson", json!({"home":"crimson","quick":"crimson","settings":"crimson"})), ("tempest", "crimson", json!({"home":"tempest","quick":"tempest"}))] {
        // The owner's own choice of tiles, from before these came.
        s.data.insert("settings".into(), settings("glass", overall, json!({"layouts":layouts,"ccFeatureButtonsManaged":true,"ccPixelButtonsManaged":true,"ccDimButtonManaged":true,
            "ccShown":["settings","screensaver","wallpaper","eco","aurora","game","plexSync","soundbar","uiDim"],
            "ccGridShown":["pictureCycle","wifi","bluetooth","sleep","dashboard","wallpaperCycle"],
            "ccOrder":{"grid":["wifi","wallpaperCycle","bluetooth","dashboard","sleep","pictureCycle"]}})));
        s.data.insert("features".into(), json!({"airplay":{"available":true,"enabled":true},"chromecast":{"available":true,"enabled":false},"miracast":{"available":true,"enabled":true},"discovery":{"available":true,"enabled":true},"voice":{"available":true},"webos":{"available":true}}));
        s.go(Home);
        s.show(Quick);
        cam.shot(s, g, &format!("cast-{name}-quick"));
        for (id, page) in [("airplay", json!({"id":"airplay","name":"Living Room TV"})), ("chromecast", json!({})), ("miracast", json!({"id":"miracast","connected":"Galaxy S30"})),
            ("discovery", json!({"id":"discovery","devices":[{"name":"Router","kind":"Router"},{"name":"NAS upstairs","kind":"Media server"}]}))] {
            s.show(Options(Section::Cast(id)));
            s.data.insert("connection".into(), page);
            s.redraw_menus();
            cam.shot(s, g, &format!("cast-{name}-{id}"));
            s.back()
        }
        for open in [true, false] {
            s.data.get_mut("settings").unwrap()["btOpen"] = json!(open);
            s.data.insert("bluetooth".into(), json!({"on":true,"searching":false,"devices":[{"address":"aa:bb:cc:dd:ee:01","name":"Headphones","kind":"audio","known":true,"connected":!open},{"address":"aa:bb:cc:dd:ee:02","name":"Game pad","kind":"input","known":true,"connected":false}]}));
            s.show(Options(Section::Bluetooth));
            cam.shot(s, g, &format!("cast-{name}-bluetooth-{}", if open { "on" } else { "off" }));
            s.back()
        }
        s.refresh_drawer();
        cam.shot(s, g, &format!("cast-{name}-quick-bluetooth-off"));
        s.data.remove("bluetooth");
        s.go(Home);
        s.act(LgScreen("com.palm.app.settings".into(), json!({}), ""));
        cam.shot(s, g, &format!("cast-{name}-ask"));
        s.go(Home);
        s.show(Launcher);
        let m = s.menus.last_mut().unwrap();
        m.group = m.groups.iter().position(|r| r.key == "system").unwrap();
        m.side = false;
        s.open_page("tv-page");
        cam.shot(s, g, &format!("cast-{name}-system"));
        s.go(Home)
    }
}
/// SCARLET_EARLY=1: what stands on the pages while the TV's service is still starting.
fn early(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    for (name, overall, layouts) in [("glass", "glass", json!({})), ("scarlet", "aurora", json!({})), ("midnight", "midnight", json!({})),
        ("crimson", "crimson", json!({"home":"crimson","tv":"crimson","anime":"crimson","pc":"crimson"}))] {
        s.data.insert("settings".into(), settings("glass", overall, json!({"layouts":layouts})));
        for k in ["tv", "anime", "list-tv", "list-anime", "tv-index", "plex", "pc-sections", "pc-items", "browse"] {
            s.data.remove(k);
        }
        s.places.clear();
        s.go(Home);
        s.answered = false;
        s.reconnect = Some(Instant::now() + Duration::from_secs(600));
        s.go(Tv);
        cam.shot(s, g, &format!("early-{name}-tv"));
        s.browse("Movies");
        cam.shot(s, g, &format!("early-{name}-movies"));
        s.browse("My list");
        cam.shot(s, g, &format!("early-{name}-list"));
        s.go(Pc);
        let asked = s.pc.pending.clone();
        s.pc_reply(&asked, Err("Service unavailable (0/7)".into()));
        cam.shot(s, g, &format!("early-{name}-pc"));
        s.go(Home);
        s.act(Save("theme", json!("glass")));
        cam.shot(s, g, &format!("early-{name}-toast"));
        s.notice = None
    }
}
/// Home with round inputs and with the plate (still.rs): at rest, each part in focus, on the way, and how long a frame of the movement takes.
fn homes(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let all = s.data["apps"].clone();
    for (layout, short) in [("stillwater", "still"), ("icons", "icons")] {
        for (look, overall, more) in [("scarlet", "aurora", json!({})), ("glass", "glass", json!({"clockMerged":true,"dynamicHeader":true})), ("midnight", "midnight", json!({})), ("crimson", "crimson", json!({"dynamicHeader":true,"barSide":"left"})), ("bright", "aurora", json!({}))] {
            art(g, "wall", 960, 540, if look == "bright" { 99 } else { 3 }, true);
            let mut cfg = more;
            cfg["layouts"] = json!({"home":layout});
            s.data.insert("settings".into(), settings("glass", overall, cfg));
            crate::model::dress(&mut s.data);
            s.places.clear();
            s.update_clock(true);
            s.go(Home);
            let dock = s.rows.len() - 1;
            let mut shot = |s: &mut Shell, at: usize, item: usize, name: &str| {
                s.at = at;
                s.rows[at].at = item;
                cam.shot(s, g, &format!("{short}-{look}-{name}"))
            };
            shot(s, 0, 0, "rest");
            shot(s, 1, 1, "input");
            shot(s, dock, 2, "app");
            if look == "scarlet" {
                shot(s, dock, 8, "last");
                s.moving_dock = true;
                shot(s, dock, 3, "moving");
                s.moving_dock = false
            }
        }
        art(g, "wall", 960, 540, 3, true);
        for (n, name) in [(0, "none"), (2, "two"), (14, "many")] {
            let mut apps = all.clone();
            apps["dock"] = (0..n).map(|i| json!(format!("app-{i}"))).collect();
            s.data.insert("apps".into(), apps);
            s.rebuild();
            let dock = s.rows.len() - 1;
            s.at = dock;
            s.rows[dock].at = s.rows[dock].items.len() - 1;
            cam.shot(s, g, &format!("{short}-{name}"));
            s.at = 1;
            s.rows[1].at = 0;
            cam.shot(s, g, &format!("{short}-{name}-input"))
        }
        s.data.insert("apps".into(), all.clone());
        s.rebuild();
        // The owner's own look: four apps, the clock in the button, glass inputs, one of them off and one with a long name.
        let ports = s.data["inputs"].clone();
        s.data.insert("inputs".into(), json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"shown":"ps5","connected":true,"deviceState":"off"},
            {"id":"com.webos.app.hdmi2","port":2,"shown":"hdmi","label":"Living room receiver","connected":true,"deviceState":"idle"},{"id":"com.webos.app.hdmi3","port":3,"shown":"pc","connected":true,"deviceState":"on"}]}));
        let mut few = all.clone();
        few["dock"] = (0..4).map(|i| json!(format!("app-{i}"))).collect();
        s.data.insert("apps".into(), few);
        s.data.insert("settings".into(), settings("glass", "aurora", json!({"layouts":{"home":layout},"clockMerged":true,"dynamicHeader":true,"hdmiStyle":"glass"})));
        crate::model::dress(&mut s.data);
        s.rebuild();
        s.at = 2;
        s.rows[1].at = 0;
        cam.shot(s, g, &format!("{short}-owner-off"));
        s.at = 1;
        s.rows[1].at = 1;
        cam.shot(s, g, &format!("{short}-owner-long"));
        s.data.insert("inputs".into(), ports);
        s.data.insert("apps".into(), all.clone());
        s.rebuild();
        // From one input to the next, and on to the apps.
        s.at = 1;
        s.rows[1].at = 0;
        cam.settle(s, g);
        for (step, from) in [(Key::Right, "next"), (Key::Up, "header")] {
            s.press(step);
            let mut ms = vec![];
            for i in 0..18 {
                let start = Instant::now();
                fresh();
                s.present(g, 1. / 60., i == 0);
                g.flush();
                unsafe { glFinish() };
                ms.push(start.elapsed().as_secs_f32() * 1000.);
                if i % 3 == 0 {
                    cam.write(&format!("{short}-way-{from}-{i:02}"))
                }
            }
            ms.sort_by(f32::total_cmp);
            println!("frame home {short} {from}: middle {:.1}, longest {:.1} ms", ms[9], ms[17])
        }
    }
}
#[path = "hdmi_shots.rs"]
pub(super) mod hdmi;
/// Quick Settings as a new installation has them, and with more than fits; Home with an input that is off.
fn first_minute(s: &mut Shell, g: &mut Gpu, cam: &Camera) {
    s.data.insert("inputs".into(), json!({"inputs":[{"id":"com.webos.app.hdmi1","port":1,"shown":"ps5","connected":true,"deviceState":"off"},
        {"id":"com.webos.app.hdmi2","port":2,"shown":"streamer","connected":true,"deviceState":"idle"},{"id":"com.webos.app.hdmi3","port":3,"shown":"pc","connected":true,"deviceState":"on"}]}));
    let many = json!(["app-0","app-1","app-2","app-3","app-4","app-5","app-6","app-7"]);
    for (name, cfg) in [("aurora", json!({})), ("square", json!({"layouts":{"quick":"square"}})), ("midnight", json!({"overallTheme":"midnight"})), ("crimson", json!({"layouts":{"quick":"crimson","home":"crimson"}})), ("city", json!({"ccClockZone":"Asia/Tokyo"})), ("many", json!({"ccApps":many})), ("crimson-many", json!({"ccApps":many,"layouts":{"quick":"crimson"}})), ("stillwater", json!({"layouts":{"home":"stillwater"}})), ("icons", json!({"layouts":{"home":"icons"}}))] {
        s.data.insert("settings".into(), cfg);
        crate::model::dress(&mut s.data);
        s.go(Home);
        cam.shot(s, g, &format!("min-home-{name}"));
        s.show(Quick);
        cam.shot(s, g, &format!("min-quick-{name}"));
        s.press(Key::Back);
        cam.settle(s, g)
    }
    // The state of an input: a dot or the whole button, in every Home, and the third one not known yet.
    s.data.get_mut("inputs").unwrap()["inputs"][2]["deviceState"] = json!("unknown");
    for home in ["", "crimson", "tempest", "stillwater", "icons"] {
        for (mark, off) in [("dot", "red"), ("dot", "grey"), ("button", "red"), ("button", "grey")] {
            s.data.insert("settings".into(), json!({"overallTheme":"glass","hdmiStyle":"glass","hdmiMark":mark,"hdmiOff":off,"layouts":{"home":home}}));
            crate::model::dress(&mut s.data);
            s.go(Home);
            cam.shot(s, g, &format!("hdmi-{home}-{mark}-{off}-rest"));
            if off == "red" {
                s.at = 1;
                s.rows[1].at = 1;
                cam.shot(s, g, &format!("hdmi-{home}-{mark}-{off}-focus"))
            }
        }
    }
    for size in ["small", "medium", "large"] {
        for theme in ["aurora", "glass", "midnight"] {
            s.data.insert("settings".into(), json!({"overallTheme":theme,"inputPickerSize":size}));
            crate::model::dress(&mut s.data);
            s.go(Home);
            s.show(Inputs);
            cam.shot(s, g, &format!("picker-{theme}-{size}"));
            s.press(Key::Back);
            cam.settle(s, g)
        }
    }
}
/// What the owner's last list brought (2026-12-24): PC's episode lists, the rows of the Anime page, the header without its arrow, the remote.
fn last_list(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let look = |more: Value| settings("glass", "aurora", more);
    let put = |s: &mut Shell, more: Value| {
        s.data.insert("settings".into(), look(more));
        crate::model::dress(&mut s.data)
    };
    let mut films: Vec<_> = (0..24).map(|i| json!({"key":format!("{}", 100 + i),"type":if i == 0 { "show" } else { "movie" },"title":title(i, "")["title"]["english"],"year":2012 + i % 14,"poster":format!("https://art/c{}", i % 8)})).collect();
    films[0]["poster"] = json!("https://art/p0");
    films[0]["art"] = json!("https://art/b1");
    films[0]["summary"] = title(0, "")["description"].clone();
    s.data.insert("pc-sections".into(), json!([{"key":"1","title":"Series"},{"key":"2","title":"Films"}]));
    s.data.insert("pc-library".into(), json!("1"));
    s.data.insert("pc-items".into(), json!(films));
    let episodes: Vec<_> = (0..23).map(|i| json!({"key":format!("{}", 900 + i),"season":1 + i / 12,"episode":1 + i % 12,"title":if i == 3 { "The Very Long Name of an Episode That Goes On and On".into() } else { format!("Chapter {}", i + 1) },
        "watched":i < 2,"offset":if i == 2 || i == 3 { 1_200_000 } else { 0 },"duration":2_520_000,"still":format!("https://art/b{}", i % 4),"art":"https://art/b1"})).collect();
    for (view, dynamic) in [("side", true), ("page", true), ("thumbs", true), ("classic", true), ("list", true), ("grid", true), ("page", false)] {
        put(s, json!({"dynamicHeader":dynamic,"pcEpisodes":view}));
        s.go(Home);
        s.go(Pc);
        s.data.insert("pc-items".into(), json!(films));
        s.data.insert("pc-library".into(), json!("1"));
        s.rebuild();
        // Without the dynamic header the libraries are a row of their own.
        s.at = s.rows.iter().position(|r| r.items.iter().any(|t| matches!(t.action, PcSeries(..)))).unwrap();
        s.rows[s.at].at = 0;
        s.act(PcSeries("show/100".into(), "Northbound".into()));
        let k = s.pc.pending.clone();
        s.pc_reply(&k, Ok(json!({"items":episodes,"next":2})));
        cam.shot(s, g, &format!("pc-{view}-{dynamic}"));
        if view != "side" {
            s.press(Key::Down);
            s.press(Key::Down);
            cam.shot(s, g, &format!("pc-{view}-{dynamic}-down"))
        }
        s.menus.clear();
    }
    // The PlayStation in Recently opened: Scarlet's own look and the two others.
    for look in ["", "crimson", "tempest"] {
        put(s, json!({"layouts":{"recents":look}}));
        s.go(Home);
        s.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi1","com.webos.app.hdmi3","com.webos.app.hdmi2"]}));
        s.show(Recent);
        cam.shot(s, g, &format!("pc-recents-{look}"));
        s.press(Key::Right);
        cam.shot(s, g, &format!("pc-recents-{look}-next"));
        s.menus.clear()
    }
    // Two rows of the Anime page by genre and by studio, one off; no arrow in the header.
    let some = |n: usize| (n..n + 14).map(|i| title(i, "TV")).collect::<Vec<_>>();
    s.data.insert("shelf-latest_aired".into(), json!({"result":{"by":"genre","of":["Action","Drama"],"items":some(3)}}));
    s.data.insert("shelf-upcoming".into(), json!({"result":{"by":"studio","of":["MAPPA"],"items":some(6)}}));
    let rows = json!({"latest_aired":{"by":"genre","of":["Action","Drama"]},"upcoming":{"by":"studio","of":["MAPPA"]},"new_on_site":{"by":"off"}});
    for layout in ["Cinema", "Gallery"] {
        for arrow in [true, false] {
            put(s, json!({"dynamicHeader":true,"headerArrow":arrow,"animeShelves":rows,"scarletAnimePrefs":{"layout":layout}}));
            s.go(Home);
            s.go(Anime);
            s.press(Key::Down);
            cam.shot(s, g, &format!("anime-rows-{layout}-{arrow}"))
        }
    }
    let five = json!({"latest_aired":{"by":"genre","of":["Slice of Life","Supernatural","Psychological","Mahou Shoujo","Adventure"]},"upcoming":{"by":"studio","of":["Kyoto Animation","Production I.G","TMS Entertainment"]}});
    put(s, json!({"dynamicHeader":true,"animeShelves":five,"scarletAnimePrefs":{"layout":"Gallery"}}));
    s.go(Home);
    s.go(Anime);
    cam.shot(s, g, "anime-five");
    let studios = json!({"by":"studio","of":["Kyoto Animation","Production I.G","TMS Entertainment"]});
    put(s, json!({"dynamicHeader":true,"animeShelves":{"latest_aired":studios,"new_on_site":studios,"upcoming":studios},"scarletAnimePrefs":{"layout":"Gallery"}}));
    s.go(Home);
    s.go(Anime);
    cam.shot(s, g, "anime-studios");
    let genres = ["Slice of Life","Supernatural","Psychological","Mahou Shoujo","Adventure"];
    s.data.insert("shelf-latest_aired".into(), json!({"result":{"by":"genre","of":genres,"items":some(3)}}));
    put(s, json!({"dynamicHeader":true,"animeShelves":{"latest_aired":{"by":"genre","of":genres}},"scarletAnimePrefs":{"layout":"Cinema"}}));
    s.go(Home);
    s.go(Anime);
    s.press(Key::Down);
    cam.shot(s, g, "anime-cinema-five");
    put(s, json!({"animeShelves":rows,"animeHidden":[{"id":"title-4","title":"Paper Moons"},{"id":"title-5","title":"Northbound"}],"scarletAnimePrefs":{"layout":"Cinema"}}));
    s.go(Home);
    s.go(Anime);
    s.press(Key::Down);
    s.press(Key::Down);
    s.context();
    cam.shot(s, g, "anime-hold");
    s.context_menu = None;
    // Icon inputs in each place, with the clock apart and in one with the button; Stillwater at the right.
    for place in ["", "dock-left", "dock-right", "clock-under", "clock-beside", "button-under", "button-beside"] {
        for merged in [false, true] {
            put(s, json!({"dynamicHeader":true,"clockMerged":merged,"hdmiPlace":place,"layouts":{"home":"icons"}}));
            s.go(Home);
            s.at = 1;
            s.rows[1].at = 1;
            let name = if place.is_empty() { "above" } else { place };
            cam.shot(s, g, &format!("pl-{name}-{merged}"))
        }
    }
    put(s, json!({"dynamicHeader":true,"hdmiPlace":"clock-under","hdmiButtons":"small","layouts":{"home":"icons"}}));
    s.go(Home);
    s.at = 1;
    cam.shot(s, g, "pl-small");
    put(s, json!({"dynamicHeader":true,"hdmiSide":"right","layouts":{"home":"stillwater"}}));
    s.go(Home);
    s.at = 1;
    cam.shot(s, g, "pl-water-right");
    put(s, json!({"dynamicHeader":true,"layouts":{"settings":"crimson"}}));
    s.go(Anime);
    s.show(Launcher);
    cam.shot(s, g, "pl-settings-over-anime");
    s.menus.clear();
    // The inputs on Home in each of their ways, under focus and not; then the settings over a bright picture of the screen.
    for home in ["stillwater", "icons"] {
        for v in ["", "small", "open"] {
            put(s, json!({"dynamicHeader":true,"hdmiButtons":v,"layouts":{"home":home}}));
            s.go(Home);
            let name = if v.is_empty() { "dynamic" } else { v };
            s.at = s.rows.len() - 1;
            cam.shot(s, g, &format!("hd-{home}-{name}"));
            s.at = 1;
            cam.shot(s, g, &format!("hd-{home}-{name}-on"))
        }
    }
    {
        let (svc, _jobs, _replies) = Service::isolated();
        let mut p = Shell::with_data(svc, s.data.clone());
        p.data.insert("settings".into(), look(json!({"screenGlass":"30","layouts":{"settings":"crimson"}})));
        p.open_panel();
        p.keep_panel(true);
        let bright: Vec<u8> = (0..480 * 270).flat_map(|n| { let (x, y) = (n % 480, n / 480); let v = if (x / 60 + y / 45) % 2 == 0 { 235 } else { 90 }; [v, (v as usize * (270 - y) / 270) as u8, 160, 255] }).collect();
        for (i, key) in ["quick", "inputs", "recents", "tvsettings"].into_iter().enumerate() {
            p.idle_event(Ok(json!({"key":key,"session":format!("7-{i}"),"version":1,"glass":true,"front":"com.webos.app.hdmi3"})));
            p.update(g).unwrap();
            let px = crate::decode::Pixels { w: 480, h: 270, rgba: bright.clone() };
            g.picture = px.brightness();
            g.upload(p.wall.clone(), px, true).unwrap();
            p.loaded = p.wall.clone();
            cam.shot(&mut p, g, &format!("hd-over-{key}"));
            if key == "tvsettings" {
                p.show(Launcher);
                cam.shot(&mut p, g, "hd-over-launcher")
            }
            p.park(g).unwrap()
        }
        g.clear_wall().unwrap()
    }
    // Every tab of Launcher settings.
    put(s, json!({"dynamicHeader":true,"layouts":{"settings":"crimson","home":"stillwater"}}));
    s.data.insert("update".into(), json!({"current":"3.3.0","latest":"3.4.0","available":true,"phase":"ready"}));
    s.go(Home);
    s.show(Launcher);
    for i in 0..s.menus[0].groups.len() {
        s.menus[0].turn_to(i);
        s.menus[0].side = false;
        let key = s.menus[0].groups[i].key;
        if key == "system" {
            s.menus[0].groups[i].at = s.menus[0].groups[i].items.iter().position(|t| t.id == "update").unwrap_or(0)
        }
        cam.shot(s, g, &format!("ls-{i:02}-{key}"))
    }
    s.menus.clear();
    // The settings of PC, TV and Anime: every page of each, then each layout.
    for kind in ["plex", "tv", "anime"] {
        for design in ["", "split", "tiles", "sidebar", "classic", "list"] {
            put(s, json!({"dynamicHeader":true,"submenuSettings":design,"animeHidden":[{"id":"title-4","title":"Paper Moons"},{"id":"title-5","title":"Northbound"}]}));
            s.go(Home);
            s.act(Submenu(kind));
            let name = if design.is_empty() { "dynamic" } else { design };
            cam.shot(s, g, &format!("sub-{kind}-{name}"));
            if design.is_empty() {
                let pages = s.menus[0].groups.len();
                for i in 0..pages {
                    s.menus[0].group = i;
                    s.menus[0].side = false;
                    s.menus[0].groups[i].at = 0;
                    cam.shot(s, g, &format!("sub-{kind}-page{i}"))
                }
            } else if matches!(design, "split" | "sidebar" | "tiles" | "classic") {
                s.press(Key::Ok);
                cam.shot(s, g, &format!("sub-{kind}-{name}-in"))
            }
            s.menus.clear()
        }
    }
    put(s, json!({"dynamicHeader":true}));
    s.go(Home);
    s.show(Launcher);
    s.menus[0].side = false;
    for id in ["anime-tab", "anime-rows", "row-latest", "genres-latest", "studios-upcoming", "anime-hidden", "pc-tab", "header"] {
        s.open_page(id);
        cam.shot(s, g, &format!("set-{id}"))
    }
    s.menus.clear();
    let many: Vec<_> = (0..12).map(|i| json!({"id":format!("title-{i}"),"title":title(i, "")["title"]["english"]})).collect();
    put(s, json!({"animeHidden":many}));
    s.show(Launcher);
    s.menus[0].side = false;
    s.open_page("anime-hidden");
    cam.shot(s, g, "set-anime-hidden-many");
    s.open_page("row-latest");
    s.press(Key::Down);
    s.press(Key::Ok);
    cam.shot(s, g, "set-genres-list");
    s.menus.clear();
    s.show(Launcher);
    s.menus[0].side = false;
    s.act(TvOpen("youtubeThumbs".into()));
    cam.shot(s, g, "thumbs-9");
    for _ in 0..8 {
        s.press(Key::Left)
    }
    cam.shot(s, g, "thumbs-1");
    s.menus.clear();
    // The remote's page.
    let b = |code: &str, button: &str, action: &str, hold: Value| json!({"code":code,"button":button,"action":action,"does":"Playback settings on / off","on":true,"preset":"The playback settings on or off. Very long press: English or original soundtrack.",
        "presetAction":action,"presetHold":hold,"hold":hold,"choices":["tv","none","player-bar","player-subs","player-list","player-settings"],"holds":["player-size","player-audio","game"]});
    s.data.insert("remote".into(), json!({"available":true,"on":3,"total":19,"buttons":[b("398","Red","player-bar",json!({})),b("399","Green","player-subs",json!({"long":"player-size"})),b("400","Yellow","player-list",json!({})),b("401","Blue","player-settings",json!({"very":"player-audio"}))],
        "actions":{"tv":"The TV's own (LG)","none":"Nothing","player-bar":"Pointer and playback bar on / off","player-subs":"Subtitles on / off","player-list":"Subtitle list on / off","player-settings":"Playback settings on / off","player-size":"Subtitle size: the two smallest","player-audio":"Soundtrack: English / original","game":"Game Optimizer on / off"}}));
    s.show(Options(Section::Remote));
    let row = &mut s.menus.last_mut().unwrap().groups[0];
    let blue = row.items.iter().position(|t| t.title == "Blue").unwrap();
    row.at = blue;
    cam.shot(s, g, "remote-blue");
    s.press(Key::Ok);
    cam.shot(s, g, "remote-ways");
    s.press(Key::Down);
    s.press(Key::Down);
    s.press(Key::Ok);
    cam.shot(s, g, "remote-hold");
    s.menus.clear();
    // The list of subtitles in Scarlet's own player.
    s.player = player::sample();
    s.player_button("list");
    cam.shot(s, g, "player-list");
    s.player_button("settings");
    cam.shot(s, g, "player-settings");
    s.player = Default::default();
}
/// The last round (tasks 44 and 46): what a setting works with in every look of the settings, the remote's page, Quick Settings with its new
/// buttons, and pages whose light went with the pointer.
fn round(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    let b = |code: &str, button: &str, action: &str, does: &str, hold: Value| json!({"code":code,"button":button,"action":action,"does":does,"on":true,"preset":"Opens TV settings over whatever is on screen. Longest press: Scarlet starts again.",
        "presetAction":action,"presetHold":hold,"hold":hold,"choices":["tv","none","eco"],"holds":["player-size","restart-launcher","bug"]});
    s.data.insert("remote".into(), json!({"available":true,"on":4,"total":19,"buttons":[b("398","Red","player-bar","Pointer and playback bar on / off",json!({})),b("399","Green","player-subs","Subtitles on / off",json!({"long":"player-size"})),b("994","AD/SAP (•••)","tv-settings","TV settings",json!({"longest":"restart-launcher"})),b("401","Blue","eco","Eco, again Cinema",json!({"long":"player-best"}))],
        "actions":{"tv":"The TV's own (LG)","none":"Nothing","eco":"Eco, again Cinema","player-size":"Subtitle size: the two smallest","player-best":"Highest quality","restart-launcher":"Restart Scarlet","bug":"Record a bug"}}));
    s.data.insert("bugs".into(), json!({"count":2}));
    for (look, overall, more) in [("crimson", "crimson", json!({"layouts":{"settings":"crimson"}})), ("split", "glass", json!({"settingsDesign":"split"})), ("side", "glass", json!({"settingsDesign":"sidebar"})), ("tiles", "midnight", json!({"settingsDesign":"tiles"})), ("classic", "aurora", json!({"settingsDesign":"classic"}))] {
        s.data.insert("settings".into(), settings("glass", overall, more));
        crate::model::dress(&mut s.data);
        s.go(Home);
        s.menus.clear();
        s.show(Launcher);
        for (page, row) in [("glass", 5), ("system", 4)] {
            let m = &mut s.menus[0];
            m.group = m.groups.iter().position(|r| r.key == page).unwrap();
            m.side = false;
            m.sub.clear();
            m.groups[m.group].at = row;
            m.turned -= Duration::from_secs(1);
            cam.shot(s, g, &format!("round-{look}-{page}"))
        }
        s.act(Sub("remote-page"));
        s.menus[0].page_mut().at = 1;
        s.menus[0].turned -= Duration::from_secs(1);
        cam.shot(s, g, &format!("round-{look}-remote-page"));
        s.act(Sub("hdmi-home"));
        s.menus[0].turned -= Duration::from_secs(1);
        cam.shot(s, g, &format!("round-{look}-greyed"));
        s.unlit = true;
        cam.shot(s, g, &format!("round-{look}-unlit"));
        s.unlit = false;
        if matches!(look, "crimson" | "split") {
            s.menus.truncate(1);
            s.show(Options(Section::Remote));
            for code in ["398", "994", "401", "773"] {
                let at = list(&crate::settings::spec()["remote"]).iter().position(|k| k["code"] == code).unwrap();
                s.menus.last_mut().unwrap().groups[0].at = at;
                cam.shot(s, g, &format!("round-{look}-button-{code}"))
            }
            let last = s.menus.last().unwrap().groups[0].items.len() - 3;
            s.menus.last_mut().unwrap().groups[0].at = last;
            cam.shot(s, g, &format!("round-{look}-button-colours"));
            let at = list(&crate::settings::spec()["remote"]).iter().position(|k| k["code"] == "994").unwrap();
            s.menus.last_mut().unwrap().groups[0].at = at;
            s.press(Key::Ok);
            cam.shot(s, g, &format!("round-{look}-ways"));
            s.press(Key::Back);
            cam.settle(s, g);
            // A button of the TV's own cannot be held yet; one that was changed; and the question about all of them.
            let all = s.data.get_mut("remote").unwrap()["buttons"].as_array_mut().unwrap();
            all.push(json!({"code":"1038","button":"Prime Video","action":"tv","does":"The TV's own (LG)","on":null,"preset":"The TV's own.","presetAction":"tv","hold":{},"presetHold":{},"choices":["tv","eco"],"holds":["eco"]}));
            all.push(json!({"code":"1083","button":"Movies","action":"eco","does":"Eco, again Cinema","on":false,"preset":"Starts or stops the screensaver.","presetAction":"screensaver","hold":{},"presetHold":{},"choices":["tv","eco"],"holds":["eco"]}));
            let at = list(&crate::settings::spec()["remote"]).iter().position(|k| k["code"] == "1038").unwrap();
            s.menus.last_mut().unwrap().groups[0].at = at;
            s.press(Key::Ok);
            cam.shot(s, g, &format!("round-{look}-ways-tv"));
            s.press(Key::Back);
            cam.settle(s, g);
            s.act(Show(Options(Section::Ask("buttons"))));
            cam.shot(s, g, &format!("round-{look}-ask"));
            s.data.get_mut("remote").unwrap()["buttons"].as_array_mut().unwrap().truncate(4);
        }
        s.menus.clear();
    }
    for (look, more) in [("drawer", json!({})), ("deck", json!({"layouts":{"quick":"tempest"}})), ("card", json!({"layouts":{"quick":"crimson"}}))] {
        let mut cfg = more;
        cfg["ccShown"] = json!(["settings","wallpaper","eco","aurora","game","plexSync","uiDim","pixelCleaning","thumbs","airplay","bug","relaunch","pointerLeaves"]);
        for k in ["ccFeatureButtonsManaged", "ccPixelButtonsManaged", "ccDimButtonManaged", "ccCastTilesManaged", "pointerLeaves"] {
            cfg[k] = json!(true)
        }
        cfg["ccGridShown"] = json!(["pictureCycle","wifi","bluetooth","sleep","dashboard"]);
        s.data.insert("settings".into(), settings("glass", "glass", cfg));
        crate::model::dress(&mut s.data);
        s.go(Home);
        s.show(Quick);
        s.drawer.at = s.drawer.buttons.iter().position(|b| b.id == "bug").unwrap();
        s.drawer.reveal();
        cam.shot(s, g, &format!("round-quick-{look}"));
        s.unlit = true;
        cam.shot(s, g, &format!("round-quick-{look}-unlit"));
        s.unlit = false;
        s.menus.clear()
    }
}
/// The large title of TV and Anime: a turn step by step with its frame times, and the title watched last.
fn heroes(s: &mut Shell, g: &mut Gpu, cam: &Camera, settings: &dyn Fn(&str, &str, Value) -> Value) {
    for (page, layout, crimson, name) in [(Tv, "Watched", false, "watched"), (Tv, "Cinema", false, "cinema"), (Tv, "Watched", true, "crimson"), (Anime, "Cinema", false, "anime")] {
        let prefs = if page == Tv { "scarletTvPrefs" } else { "scarletAnimePrefs" };
        let look = |hero: &str| settings("glass", "aurora", json!({prefs:{"layout":layout,"hero":hero},"layouts":if crimson { json!({"tv":"crimson"}) } else { json!({}) }}));
        s.data.insert("settings".into(), look("Featured"));
        crate::model::dress(&mut s.data);
        s.go(Home);
        s.go(page);
        s.at = 1;
        cam.shot(s, g, &format!("hero-{name}-0-before"));
        let old = s.rows[1].items[0].clone();
        s.show_featured(1);
        cam.settle(s, g);
        // Standing still first, to compare.
        let mut rest = vec![];
        for _ in 0..31 {
            let start = Instant::now();
            s.frame(g, 1. / 60.);
            g.flush();
            unsafe { glFinish() };
            rest.push(start.elapsed().as_secs_f32() * 1000.)
        }
        rest.sort_by(f32::total_cmp);
        let mut ms = vec![];
        for step in 0..=30 {
            s.hero.turn = Some((Instant::now() - Duration::from_millis(step * 10), old.clone()));
            let start = Instant::now();
            s.frame(g, 1. / 60.);
            g.flush();
            unsafe { glFinish() };
            ms.push(start.elapsed().as_secs_f32() * 1000.);
            if matches!(step, 5 | 10 | 15 | 20 | 28) {
                cam.write(&format!("hero-{name}-{step:02}"))
            }
        }
        ms.sort_by(f32::total_cmp);
        println!("frame hero {name}: middle {:.1}, longest {:.1} ms; at rest {:.1}, {:.1}", ms[15], ms[30], rest[15], rest[30]);
        s.hero.turn = None;
        let mut seen = get(&s.data, page.kind())["result"]["trending"][3].clone();
        (seen["n"], seen["season"]) = (json!(3), json!(2));
        s.data.insert(format!("list-{}", page.kind()), json!({"ready":true,"revision":1,"items":[],"recent":[seen]}));
        s.data.insert("settings".into(), look("Last watched"));
        crate::model::dress(&mut s.data);
        s.go(Home);
        s.go(page);
        s.at = 1;
        cam.shot(s, g, &format!("hero-{name}-last"))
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
        let mut cfg = json!({"theme":theme,"overallTheme":overall,"glassTint":"none","clockWeather":"both","clockZone":"Asia/Tokyo",
            "weather":{"city":"Oslo","lat":59.9,"lon":10.7},"tvTab":"integrated","animeTab":"integrated","keepPlaces":false,"activeProfile":"a",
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
    s.fine_weather();
    let pictures = |g: &mut Gpu| {
        for i in 0..6 {
            art(g, &format!("https://art/b{i}"), 480, 270, i, false);
        }
        for i in 0..8 {
            art(g, &format!("https://art/c{i}"), 276, 405, i + 7, false);
        }
        art(g, "https://art/p0", 276, 405, 9, false);
        art(g, "https://art/p0#hero", 720, 1080, 9, false);
        art(g, "https://art/p0#wash", 64, 36, 9, false);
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
    pictures(g);
    if std::env::var("SCARLET_PAGES").is_ok() {
        return setting_pages(&mut s, g, &cam, &settings);
    }
    if let Ok(what) = std::env::var("SCARLET_HDMI") {
        return hdmi::shots(&mut s, g, &cam, &settings, &what);
    }
    if std::env::var("SCARLET_ROUND").is_ok() {
        return round(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_BAR").is_ok() {
        return header_moves(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_HOMES").is_ok() {
        return homes(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_LAST").is_ok() {
        pictures(g);
        return last_list(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_MINUTE").is_ok() {
        return first_minute(&mut s, g, &cam);
    }
    if std::env::var("SCARLET_HEROES").is_ok() {
        pictures(g);
        return heroes(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_CAST").is_ok() {
        return casting(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_EARLY").is_ok() {
        return early(&mut s, g, &cam, &settings);
    }
    if std::env::var("SCARLET_CRIMSON").is_ok() {
        blue_crimson(&mut s, g, &cam, &settings);
        s.data.insert("settings".into(), settings("glass", "aurora", json!({"glassTint":"orange","glassTintStrength":"medium"})));
        s.go(Home);
        s.show(Quick);
        cam.shot(&mut s, g, "tint-quick-on");
        // Over another app with a bright, blurred picture behind, as Screen glass gives it.
        let (svc, _jobs, _replies) = Service::isolated();
        let mut p = Shell::with_data(svc, s.data.clone());
        let look = std::env::var("SCARLET_CRIMSON").unwrap_or_default();
        let (overall, layout) = match look.as_str() {
            "liquid" => ("glass", "crimson"),
            "midnight" => ("midnight", "crimson"),
            "scarlet" => ("aurora", "crimson"),
            "tempest" => ("crimson", "tempest"),
            "tempest-scarlet" => ("aurora", ""),
            _ => ("crimson", "crimson"),
        };
        let parts = json!({"quick":layout,"picker":layout,"recents":layout});
        p.data.insert("settings".into(), settings("glass", overall, json!({"screenGlass":"30","layouts":parts})));
        p.data.get_mut("inputs").unwrap()["current"] = json!("com.webos.app.hdmi2");
        p.data.insert("recent".into(), json!({"recent":["com.webos.app.hdmi3","app-0","app-1","com.webos.app.hdmi1"]}));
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
            if key == "inputs" {
                p.show(ManageInputs);
                cam.shot(&mut p, g, "hdmi-manage");
            }
            p.park(g).unwrap()
        }
        return;
    }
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
