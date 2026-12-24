//! The catalogs of TV and Anime: which reader answers, what is sent along for the players, and the hosted player's own menu
//! (tv/catalog-worker.js, tv/anime-wheel.js and the route in tv/aurorad.js).
use crate::{base::lock, cat_anime, cat_tv, core, devtools::{pages, Page}, lists, net::{self, Ask, Url}, places::PLAYER, relay, settings::re, store::{self, list}};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::{atomic::{AtomicUsize, Ordering}, Mutex}};

/// A value of the question as text: pages send numbers and texts alike.
pub fn word(q: &Value, k: &str) -> String {
    match &q[k] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
/// The text of one page of these sites and who answered, after at most `hops` other addresses of the same site.
pub fn page(host: &str, path: &str, hosts: &[&str], agent: &str, ms: u64, hops: u8) -> Result<(String, String), String> {
    let mut url = Url::parse(&format!("https://{host}{path}")).ok_or("Bad address")?;
    for _ in 0..=hops {
        if !url.https || url.login || url.port != 443 || !hosts.contains(&url.host.as_str()) {
            return Err("Unknown site".into());
        }
        let r = net::fetch(Ask { ms, limit: 6_000_000, headers: vec![("User-Agent", agent.into()), ("Accept", "text/html,application/json".into()), ("Cache-Control", "no-cache".into()), ("Pragma", "no-cache".into())], ..Ask::get(url.clone()) })?;
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) {
            url = r.headers.iter().find(|h| h.0 == "location").and_then(|h| url.join(&h.1)).ok_or("Bad redirect")?;
            continue;
        }
        return if r.status == 200 { Ok((url.host, r.text())) } else { Err(format!("HTTP {}", r.status)) };
    }
    Err("Too many redirects".into())
}
/// The hosts to ask, the one the viewer chose first.
pub fn hosts(q: &Value, all: &[&'static str]) -> Vec<&'static str> {
    let first = all.iter().find(|h| q["host"] == **h);
    first.into_iter().chain(all.iter().filter(|h| Some(*h) != first)).copied().collect()
}
fn read(kind: &str, q: &Value) -> Result<Value, String> {
    static BUSY: AtomicUsize = AtomicUsize::new(0);
    struct Mine;
    impl Drop for Mine {
        fn drop(&mut self) {
            BUSY.fetch_sub(1, Ordering::SeqCst);
        }
    }
    let busy = BUSY.fetch_add(1, Ordering::SeqCst) >= 8;
    let _mine = Mine;
    if busy {
        return Err("Catalog busy".into());
    }
    if kind == "tv" { cat_tv::read(q) } else { cat_anime::read(q) }
}
/// POST /catalog/tv and /catalog/anime.
pub fn answer(kind: &str, q: &Value) -> Value {
    let what = q["kind"].as_str().unwrap_or("");
    let r = if what == "wheel" && kind == "anime" { wheel(q) } else { read(kind, q) };
    let mut r = match r {
        Ok(r) => r,
        Err(e) => return json!({ "error": e }),
    };
    if kind == "tv" && matches!(what, "home" | "shows" | "movies" | "provider" | "anime") {
        lists::remember_page(&r)
    }
    if what == "play" && r["sources"].is_array() {
        for t in r["tracks"].as_array_mut().into_iter().flatten() {
            t["caption"] = json!(t["url"].as_str().and_then(relay::caption_address))
        }
        for s in r["sources"].as_array_mut().into_iter().flatten() {
            let Some(url) = s["url"].as_str().filter(|u| u.starts_with("https://")) else { continue };
            // A list of pieces plays as it is; one whole file goes through the relay.
            let file = match s["kind"].as_str().unwrap_or("") {
                "" => !re!(r"(?i)\.(m3u8|mpd)(\?|#|$)").is_match(url),
                k => k == "mp4",
            };
            if file {
                s["relay"] = json!(relay::address(url))
            }
        }
    }
    json!({ "result": r })
}
/// Whether the viewer has a catalog's player in front.
fn in_front() -> bool {
    core::front() == PLAYER
}
/// The menu inside the hosted anime player: read, and one choice made. The function runs in the player's own frame.
fn wheel(q: &Value) -> Result<Value, String> {
    const SOURCE: &str = include_str!("../../tv/anime-wheel.js");
    let away = || Ok(json!({"unavailable":true}));
    let path = q["path"].as_str().unwrap_or("");
    let (group, index) = (q["group"].as_i64().unwrap_or(-9), q["index"].as_i64().unwrap_or(-9));
    if !in_front() || !re!("(?i)^/e/[a-z0-9]{1,96}$").is_match(path) || !(-2..=31).contains(&group) || !(-1..160).contains(&index) {
        return Err("Invalid player request".into());
    }
    let expected = list(&q["expected"]);
    if group >= 0 && (expected.len() != 2 || !expected.iter().all(|s| s.as_str().is_some_and(|s| s.chars().count() <= 120))) {
        return Err("Invalid setting".into());
    }
    let controls = SOURCE.find("async function controls").and_then(|a| SOURCE[a..].find("\n}\n").map(|b| &SOURCE[a..a + b + 2])).expect("anime-wheel.js");
    let Some(page) = pages().into_iter().find(|p| p["url"].as_str().is_some_and(|u| u.starts_with("file:///") && u.split(['?', '#']).next().is_some_and(|u| u.ends_with("/com.aurora.scarlet.player/index.html")))) else { return away() };
    let frames: std::sync::Arc<Mutex<HashMap<String, i64>>> = Default::default();
    let seen = std::sync::Arc::clone(&frames);
    let Ok(page) = Page::open(page["webSocketDebuggerUrl"].as_str().unwrap(), move |m| {
        let c = &m["params"]["context"];
        if m["method"] == "Runtime.executionContextCreated" && c["auxData"]["isDefault"] == true && c["origin"] == "https://flixcloud.cc" {
            lock(&seen).insert(c["auxData"]["frameId"].as_str().unwrap_or("").into(), c["id"].as_i64().unwrap_or(0));
        }
    }, || {}) else { return away() };
    if page.send("Runtime.enable", json!({}), 4000).is_err() {
        return away();
    }
    let Ok(tree) = page.send("Page.getFrameTree", json!({}), 4000) else { return away() };
    let frame = list(&tree["frameTree"]["childFrames"]).iter().filter(|f| f["frame"]["url"] == "about:srcdoc" || f["frame"]["url"] == "about:blank").flat_map(|f| list(&f["childFrames"]))
        .find(|f| f["frame"]["url"].as_str().and_then(|u| u.split('?').next()) == Some(&format!("https://flixcloud.cc{path}")));
    let Some(context) = frame.and_then(|f| lock(&frames).get(f["frame"]["id"].as_str()?).copied()).filter(|_| in_front()) else { return away() };
    let args = json!([path, group, index, if group >= 0 { q["expected"].clone() } else { Value::Null }]);
    let r = page.send("Runtime.evaluate", json!({"expression":format!("({controls})(...{args})"),"contextId":context,"awaitPromise":true,"returnByValue":true}), 4500)?;
    let menu = &r["result"]["value"];
    match menu.as_array().map(Vec::len) {
        Some(0) => away(),
        Some(1..=32) => Ok(json!({ "menu": menu })),
        _ => Err("Settings not available".into()),
    }
}
/// GET and POST /catalog-list/tv and /catalog-list/anime.
pub fn library(kind: &'static str, body: Option<&Value>, short: bool) -> (u16, Value) {
    match lists::update(kind, body) {
        Err(e) => (409, json!({ "error": e })),
        Ok(s) if short => (200, json!({"revision":s["revision"],"ready":s["ready"],"edits":s["edits"],"shelvesReady":s["recent"].is_array()})),
        Ok(mut s) => {
            if kind == "anime" {
                cat_anime::headers(&mut s, false, 0)
            }
            (200, s)
        }
    }
}
/// The search's titles, and titles a page adds.
pub fn add_titles(b: &Value) -> bool {
    let ok = b.as_array().is_some_and(|a| a.len() <= 100);
    if ok {
        lists::remember(store::list(b).iter(), true)
    }
    ok
}
/// Text between two marks.
pub fn between<'a>(t: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let t = &t[t.find(from)? + from.len()..];
    Some(&t[..t.find(to)?])
}
#[cfg(test)]
#[test]
fn the_players_menu_is_found() {
    const SOURCE: &str = include_str!("../../tv/anime-wheel.js");
    let a = SOURCE.find("async function controls").unwrap();
    let end = a + SOURCE[a..].find("\n}\n").unwrap();
    assert!(SOURCE[a..end].ends_with("return menu;"));
    assert_eq!(hosts(&json!({"host":"b"}), &["a", "b", "c"]), ["b", "a", "c"]);
    assert_eq!(between("x<b>y</b>", "<b>", "</b>"), Some("y"));
}
