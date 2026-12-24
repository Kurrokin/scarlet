//! The hosted TV player (tv/tvplayer-guard.js): the provider's own page as an app. While it is in front, tv/tvplayer-page.js runs in it: it
//! stops false ends after a seek, asks "Leave this episode?" on BACK and says where the viewer is.
use crate::{base::{lock, now, sleep, spawn, unix_ms}, core::{self, core, OVERLAY}, devtools::{pages, Page}, home, http::refuse, lists, log, luna, places::{PLAYER, SCARLET}, relay, settings::re};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::{Arc, Mutex, Weak}};

pub const APP: &str = "com.aurora.tvplayer";
const SOURCE: &str = include_str!("../../tv/tvplayer-page.js");
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    path: String,
    key: String,
    season: Option<i64>,
    n: i64,
    time: f64,
    duration: f64,
    at: i64,
}
/// "/tv/100001?s=6&e=5" or "/movie/42".
fn parse(path: &str) -> Option<Spot> {
    let m = re!(r"^/(tv|movie)/([1-9]\d{0,9})(?:\?s=(\d{1,4})&e=([1-9]\d{0,5}))?$").captures(path)?;
    if (&m[1] == "tv") != m.get(3).is_some() {
        return None;
    }
    let num = |i: usize| m.get(i).and_then(|x| x.as_str().parse().ok());
    Some(Spot { path: path.into(), key: format!("{}-{}", &m[1], &m[2]), season: num(3), n: num(4).unwrap_or(1), time: 0., duration: 0., at: unix_ms() })
}
struct State {
    turn: u64,
    looking: bool,
    page: Option<Arc<Page>>,
    spot: Option<Spot>,
    kept: Option<Spot>,
}
static STATE: Mutex<State> = Mutex::new(State { turn: 0, looking: false, page: None, spot: None, kept: None });
fn note(d: &Value) {
    let Some(mut new) = d["path"].as_str().and_then(parse) else { return };
    let mut s = lock(&STATE);
    let old = s.spot.as_ref().filter(|o| o.path == new.path);
    let known = |v: &Value, old: f64, low: bool| v.as_f64().filter(|n| if low { *n >= 0. } else { *n > 0. }).map_or(old, f64::round);
    new.time = known(&d["time"], old.map_or(0., |o| o.time), true);
    new.duration = known(&d["duration"], old.map_or(0., |o| o.duration), false);
    s.spot = Some(new)
}
/// Where the episode was left, for Continue watching. Each word of the page is written once.
pub fn keep_position() {
    let Some(p) = ({ let s = lock(&STATE); s.spot.clone().filter(|p| s.kept.as_ref() != Some(p)) }) else { return };
    if lists::hosted(&p.key, p.season, p.n, p.time, p.duration) {
        lock(&STATE).kept = Some(p)
    }
}
/// Back to the title page: Scarlet comes in front first, then the player is closed.
fn leave(why: &str) {
    static ONE: Mutex<()> = Mutex::new(());
    let Ok(_one) = ONE.try_lock() else { return };
    log!("TV player: {why} -> Scarlet's title page");
    // Before Scarlet comes back and reads its list.
    keep_position();
    let r = home::launch(SCARLET, json!({}), 5000);
    if !luna::done(&r) {
        log!("Scarlet did not open from the TV player: {}", luna::why(&r))
    }
    stop();
    core::close(APP, why);
}
fn told(d: &Value) {
    let word = d["type"].as_str().unwrap_or("");
    match word {
        "rescue" => {
            let n = |k: &str| d[k].as_f64().map_or("?".into(), |v| format!("{v:.0}"));
            log!("TV player: false end stopped, reload at {} of {} s (from {}, {})", n("at"), n("duration"), n("from"), n("count"))
        }
        "route" | "progress" | "leave" => {
            note(d);
            if word == "leave" {
                spawn(|| leave("back to episodes"))
            }
        }
        _ => {}
    }
}
fn attach(turn: u64) -> Result<bool, String> {
    let ours = |u: &str| u.starts_with("https://watched.cx/") || u.starts_with("https://www.watched.cx/");
    let Some(at) = pages().into_iter().find(|p| p["url"].as_str().is_some_and(ours)) else { return Ok(false) };
    let script = SOURCE.replace("'__AURORA_RELAY__'", &json!(relay::base()).to_string());
    let (me, id): (Arc<Mutex<Weak<Page>>>, _) = (Arc::default(), at["id"].clone());
    let mine = Arc::clone(&me);
    // Words count only from the page's own document, never from the frames in it, which get the function too.
    let contexts: Mutex<HashSet<i64>> = Mutex::default();
    let page = Page::open(at["webSocketDebuggerUrl"].as_str().unwrap(), move |m| {
        let p = &m["params"];
        let mut own = lock(&contexts);
        match m["method"].as_str().unwrap_or("") {
            "Runtime.executionContextCreated" if p["context"]["auxData"]["isDefault"] == true && p["context"]["auxData"]["frameId"] == id => drop(own.insert(p["context"]["id"].as_i64().unwrap_or(-1))),
            "Runtime.executionContextDestroyed" => drop(own.remove(&p["executionContextId"].as_i64().unwrap_or(-1))),
            "Runtime.executionContextsCleared" => own.clear(),
            "Runtime.bindingCalled" if p["name"] == "auroraTvPlayer" && own.contains(&p["executionContextId"].as_i64().unwrap_or(-1)) => {
                if let Some(d) = p["payload"].as_str().filter(|t| t.len() <= 4000).and_then(|t| serde_json::from_str(t).ok()) {
                    told(&d)
                }
            }
            _ => {}
        }
    }, move || {
        let ended = {
            let mut s = lock(&STATE);
            let same = s.page.as_ref().is_some_and(|x| std::ptr::eq(Arc::as_ptr(x), lock(&mine).as_ptr()));
            if same { s.page.take() } else { None }
        };
        if ended.is_some() {
            log!("TV player guard: page closed");
            sleep(1000);
            if core::front() == APP {
                start()
            }
        }
    })?;
    *lock(&me) = Arc::downgrade(&page);
    page.send("Runtime.enable", json!({}), 4000)?;
    page.send("Runtime.addBinding", json!({"name":"auroraTvPlayer"}), 4000)?;
    if let Err(e) = page.send("Page.addScriptToEvaluateOnNewDocument", json!({"source":script}), 4000) {
        log!("TV player guard: no script for new pages: {e}")
    }
    // A page that has the script already gets this start's relay address: the old one's token is no longer accepted.
    let r = page.run(&format!("{script}\n;if (window.__auroraTv && window.__auroraTv.setRelay) window.__auroraTv.setRelay({});typeof window.__auroraTv", json!(relay::base())), 4000)?;
    if r != "object" {
        return Err("page script refused".into());
    }
    let mut s = lock(&STATE);
    if s.turn != turn {
        return Ok(false);
    }
    if !page.alive() {
        return Err("the page was closed".into());
    }
    s.page = Some(page);
    log!("TV player guard: attached");
    Ok(true)
}
pub fn start() {
    let turn = {
        let mut s = lock(&STATE);
        if s.page.is_some() || s.looking {
            return;
        }
        s.turn += 1;
        s.looking = true;
        s.turn
    };
    spawn(move || {
        let until = now() + 40_000.;
        let ok = loop {
            if lock(&STATE).turn != turn {
                return;
            }
            let r = attach(turn);
            if let Err(e) = &r {
                log!("TV player guard: {e}")
            }
            if r == Ok(true) {
                break true;
            }
            if now() > until {
                break false;
            }
            sleep(if r.is_ok() { 500 } else { 1000 })
        };
        let mut s = lock(&STATE);
        if s.turn == turn {
            s.looking = false;
            if !ok {
                log!("TV player guard: no player page to attach to")
            }
        }
    })
}
pub fn stop() {
    let old = {
        let mut s = lock(&STATE);
        s.turn += 1;
        s.looking = false;
        s.page.take()
    };
    drop(old)
}
/// A short BACK: the page's question when the script is there, else straight back to the title page.
pub fn back() {
    let page = lock(&STATE).page.clone();
    let answer = page.and_then(|p| p.run("window.__auroraTv ? window.__auroraTv.back() : \"none\"", 1500).map_err(|e| log!("TV player guard: BACK not delivered: {e}")).ok());
    match answer.as_ref().and_then(Value::as_str) {
        Some("dialog" | "stay") => {}
        Some("leave") => leave("back to episodes"),
        _ => leave("BACK"),
    }
}
/// A coloured button, in the page. Answers whether its bar shows now.
pub fn key(name: &str) -> Result<Value, String> {
    let page = lock(&STATE).page.clone().ok_or("the player's page is not reached yet")?;
    page.run(&format!("window.__auroraTv && window.__auroraTv.key ? window.__auroraTv.key({}) : null", json!(name)), 3000)
}
/// A title from Scarlet's web player.
pub fn open(params: &Value) -> (u16, Value) {
    let path = params["path"].as_str().unwrap_or("");
    let no = |status, why: &str| match refuse(status, why) {
        crate::http::Answer::Json(s, v) => (s, v),
        _ => (status, Value::Null),
    };
    if parse(path).is_none() {
        return no(400, "Invalid title");
    }
    let from = core::read_front().unwrap_or_default();
    if !core::is_home(&from) && from != PLAYER {
        return no(409, "Catalog is no longer active");
    }
    // A hosted page that sleeps cannot take a new title: only that window is closed.
    if core::runs(APP) {
        stop();
        core::close(APP, "new TV title");
        sleep(500);
        if core::read_front().as_deref() != Some(&from) {
            return no(409, "Catalog is no longer active");
        }
    }
    note(&json!({"path":path,"time":0}));
    (200, home::launch(APP, json!({"path":path}), 5000))
}
/// Something else came in front of it, or it came itself. Called for every change.
pub fn front(before_under: &str, id: &str) {
    if id == APP {
        start()
    } else if before_under == APP && id != OVERLAY {
        spawn(keep_position)
    }
}
/// The TV goes off.
pub fn going_off() {
    if core().under == APP {
        spawn(keep_position)
    }
}
#[cfg(test)]
#[test]
fn paths() {
    let p = parse("/tv/100001?s=6&e=5").unwrap();
    assert_eq!((p.key.as_str(), p.season, p.n), ("tv-100001", Some(6), 5));
    assert_eq!(parse("/movie/42").unwrap().season, None);
    assert!(parse("/movie/42?s=1&e=1").is_none() && parse("/tv/1").is_none() && parse("/tv/0?s=1&e=1").is_none());
}
