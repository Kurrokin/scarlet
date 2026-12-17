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
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let font = fontdue::Font::from_bytes(
        include_bytes!("../assets/DMSans.ttf") as &[u8],
        Default::default(),
    )
    .unwrap();
    assert!(font.rasterize('S', 28.).1.len() > 0);
    let mut pipe = Pipeline::new();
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
    assert_eq!(home.last().unwrap().items.len(), 1);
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
    let Action::Open(route) = &options[0].items[1].action else {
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
        unsafe { crate::offscreen::check(svc, data) }
    }
}
