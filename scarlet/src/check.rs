//! Headless test target. No SDL startup, webOS launch or settings writes.
use crate::{
    decode,
    model::*,
    pipeline::Pipeline,
    service::{Reply, Service},
};
use serde_json::json;
use std::time::Duration;

pub fn check() {
    crate::ums::check();
    crate::ports::check();
    crate::early::check();
    // Real C4 network input key-up, including uninitialized SDL padding.
    let mut event = [0; 16];
    event[..7].copy_from_slice(&[769, 4093, 1, 0, -1966080, 79, 1073741903]);
    assert!(matches!(super::key(&event), Some(super::Key::Right)));
    for (sc, expected) in [
        (40, super::Key::Ok),
        (482, super::Key::Back),
        (487, super::Key::Green),
    ] {
        event[3] = 1;
        event[5] = sc;
        event[6] = 0;
        assert_eq!(
            std::mem::discriminant(&super::key(&event).unwrap()),
            std::mem::discriminant(&expected)
        );
    }
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let font = fontdue::Font::from_bytes(
        include_bytes!("../assets/DMSans.ttf") as &[u8],
        Default::default(),
    )
    .unwrap();
    assert!(!font.rasterize('S', 28.).1.is_empty());

    let names = crate::icons::ICONS;
    let image = decode::decode(include_bytes!("../assets/icons.png"), 512, 1024).unwrap();
    assert_eq!(
        (image.w as usize, image.h as usize),
        (512, names.len().div_ceil(8) * 64)
    );
    assert!(names.windows(2).all(|p| p[0] < p[1]));
    for (i, name) in names.iter().enumerate() {
        let base = (i / 8) * 64 * 512 + (i % 8) * 64;
        assert!(
            (0..64).any(|y| (0..64).any(|x| image.rgba[(base + y * 512 + x) * 4 + 3] > 0)),
            "empty icon {name}"
        );
    }
    let mut grid = Data::new();
    let apps: Vec<_> = (0..13)
        .map(|id| json!({"id":format!("app-{id}")}))
        .collect();
    grid.insert("apps".into(), json!({"apps":apps}));
    grid.get_mut("apps").unwrap()["apps"][12]["store"] = json!(true);
    grid.insert("walls".into(), json!({"list":apps}));
    for (theme, columns) in [("classic", 8), ("glass", 6)] {
        grid.insert("settings".into(), json!({"theme":theme}));
        let a = rows(&grid, Page::Apps);
        assert_eq!(a[1].items.len(), columns);
        assert_eq!(a[1].items[0].title, "app-12");
        assert_eq!(a.last().unwrap().items.len(), 13 % columns);
        assert_eq!(rows(&grid, Page::Walls)[1].items.len(), 4);
    }
    grid.insert(
        "apps".into(),
        json!({"apps":[
            {"id":"org.webosbrew.inputhook"},{"id":"com.aurora.pcplayer"},
            {"id":"com.webos.app.livetv"},{"id":"com.aurora.scarlet"},
            {"id":"a","title":"YouTube Ad-Free"},{"id":"b","title":"SmartTube Next"},
            {"id":"c","title":"SmartTuber"},{"id":"youtube.leanback.v4"}
        ]}),
    );
    let a = rows(&grid, Page::Apps);
    assert_eq!(a[1].items.len(), 4);
    for index in [0, 1, 3] {
        assert_eq!(a[1].items[index].icon, "@youtube");
    }
    assert_eq!(a[1].items[0].title, "YouTube Ad-Free");
    assert!(a[1].items[2].icon.is_empty());
    assert_eq!(hex_color("#f03"), hex_color("#ff0033"));
    assert_eq!(hex_color("#ff000000").unwrap()[3], 0.);
    assert!(hex_color("#12").is_none());
    println!("{} original icons, Classic and Glass grids OK", names.len());
    let faces = decode::avatar_images();
    for data in faces.values() {
        assert!(decode::decode(data, 64, 64).is_some())
    }
    println!(
        "{} color profile pictures from the system font",
        faces.len()
    );
    let mut pipe = Pipeline::new();
    let wide = pipe.wide();
    for (&face, bytes) in &faces {
        let expected = decode::decode(bytes, 64, 64).unwrap();
        assert_eq!(pipe.avatar(face).unwrap().rgba, expected.rgba);
    }
    assert_eq!(pipe.wide(), wide);
    assert!(pipe.avatar('x').is_none());
    assert!(pipe.load(&[], 1, 1).is_none());
    let icon = include_bytes!("../../app/icon.png");
    let pic = pipe.load(icon, 40, 40).unwrap();
    let small = decode::decode(icon, 40, 40).unwrap();
    assert_eq!(pic.rgba, small.rgba);
    assert!(pipe.load(icon, 4096, 4096).is_none());
    assert!(pipe.load(b"invalid image", 40, 40).is_none());
    println!(
        "Decoder and bundled font OK. AArch64 worker active = {}",
        pipe.wide()
    );
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode(&[100; 16 * 12 * 3], 16, 12, image::ColorType::Rgb8)
        .unwrap();
    for bytes in [
        jpeg.as_slice(),
        include_bytes!("../../app/youtube.webp").as_slice(),
    ] {
        let expected = decode::decode(bytes, 80, 64).unwrap();
        assert_eq!(pipe.load(bytes, 80, 64).unwrap().rgba, expected.rgba);
    }
    assert_eq!(pipe.wide(), wide);
    if wide {
        let mut other = Pipeline::new();
        let mut large = jpeg.clone();
        large.resize(4 * 1024 * 1024, 0);
        let expected = decode::decode(&large, 80, 64).unwrap();
        other.interrupt_transfer();
        let start = std::time::Instant::now();
        assert_eq!(other.load(&large, 80, 64).unwrap().rgba, expected.rgba);
        assert!(!other.wide());
        assert_eq!(other.load(icon, 40, 40).unwrap().rgba, small.rgba);
        println!(
            "Interrupted 4 MiB transfer, fallback and next request OK in {:?}",
            start.elapsed()
        );
    }
    pipe.interrupt_worker();
    assert_eq!(pipe.load(icon, 40, 40).unwrap().rgba, small.rgba);
    assert!(!pipe.wide());
    println!("JPEG, WebP, avatars and worker-loss fallback OK");
    Service::check_artwork();
    crate::faces::check();
    crate::first::check();
    let svc = Service::start();
    assert!(svc.request("settings", "/settings", None));
    let Reply::Data(_, Ok(d)) = svc.rx.recv_timeout(Duration::from_secs(8)).unwrap() else {
        panic!("settings GET failed")
    };
    assert!(d.is_object());
    assert!(svc.image("@youtube", 100, 80));
    let Reply::Image(_, Some(pixels)) = svc.rx.recv_timeout(Duration::from_secs(6)).unwrap() else {
        panic!("worker failed")
    };
    assert!(pixels.w <= 100 && pixels.h <= 80);
    println!("Read-only webOS bridge and WebP pipeline OK");
    let mut data = Data::new();
    data.insert(
        "settings".into(),
        json!({"hiddenLauncherApps":["y"],"headerHidden":["tv"]}),
    );
    data.insert(
        "apps".into(),
        json!({"apps":[{"id":"x"},{"id":"y"}],"dock":["y","x"]}),
    );
    let home = rows(&data, Page::Home);
    assert_eq!(home.last().unwrap().items.len(), 2); // Hide from Apps preserves the dock.
    assert!(matches!(
        rows(&data, Page::Apps)[0].items.iter().rev().nth(1).unwrap().action,
        Action::HiddenApps
    ));
    assert!(!home[0].items.iter().any(|t| t.title == "TV"));
    data.insert(
        "tv".into(),
        json!({"result":{"trending":[{"key":"tv-22","title":{"english":"A"}}]}}),
    );
    let catalog = rows(&data, Page::Tv);
    let Action::Detail(item) = catalog[1].selected().unwrap().action.clone() else {
        panic!("missing detail link")
    };
    data.insert("selection".into(), item);
    data.insert(
        "detail".into(),
        json!({"result":{"title":{"season":2},"episodes":[{"n":3,"t":"Title"}]}}),
    );
    let options = panels(&data, Panel::Episodes);
    let Action::Open(route) = &options[0].items[episode_start(&options[0])].action else {
        panic!("missing play link")
    };
    assert_eq!(
        route,
        &json!({"catalog":"tv","initialId":"tv-22","season":2,"episode":3})
    );
    assert!(panels(&data, Panel::Television).len() >= 6);
    assert!(panels(&data, Panel::Launcher).len() >= 5);
    println!("Launcher navigation, settings, catalog and playback routes OK");
    if std::env::var_os("SCARLET_PBUFFER").is_some() {
        unsafe { crate::offscreen::check(data) }
    }
    crate::shell::verdict();
}
