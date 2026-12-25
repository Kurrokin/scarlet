//! YouTube's thumbnail size and darker menus (tv/youtube.js): while it is in front, tv/youtube-page.js runs in its page.
use crate::{base::{lock, sleep, spawn}, core, devtools::{pages, Page}, log, settings};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, Weak};

pub const APP: &str = "youtube.leanback.v4";
const SOURCE: &str = include_str!("../../tv/youtube-page.js");
struct Session {
    page: Arc<Page>,
    /// The script for a page YouTube loads again.
    script: String,
    sent: Value,
}
struct State {
    turn: u64,
    session: Option<Session>,
}
static STATE: Mutex<State> = Mutex::new(State { turn: 0, session: None });
fn want() -> Value {
    json!({"size":Some(settings::text("youtubeThumbs")).filter(|s| !s.is_empty()).unwrap_or_else(|| "9".into()),"light":settings::ui_light() as f64 / 100.,"all":settings::on("youtubeThumbsAll")})
}
fn apply(want: &Value) -> String {
    format!("window.__scarletYouTube && window.__scarletYouTube.set({want})")
}
fn boot(page: &Page, old: &str, want: &Value) -> Result<String, String> {
    if !old.is_empty() {
        page.send("Page.removeScriptToEvaluateOnNewDocument", json!({"identifier":old}), 4000)?;
    }
    let r = page.send("Page.addScriptToEvaluateOnNewDocument", json!({"source":format!("{SOURCE}\n;{}", apply(want))}), 4000)?;
    Ok(r["identifier"].as_str().unwrap_or("").into())
}
fn ours(url: &str) -> bool {
    url.strip_prefix("https://www.youtube.com/tv").is_some_and(|r| r.is_empty() || r.starts_with(['?', '#', '/']))
}
fn attach(turn: u64) -> Result<bool, String> {
    let Some(address) = pages().into_iter().find(|p| p["url"].as_str().is_some_and(ours)) else { return Ok(false) };
    let me: Arc<Mutex<Weak<Page>>> = Arc::default();
    let mine = Arc::clone(&me);
    let page = Page::open(address["webSocketDebuggerUrl"].as_str().unwrap(), |m| {
        // The size changed inside YouTube, in its app's extended settings.
        if m["method"] != "Runtime.bindingCalled" || m["params"]["name"] != "scarletYouTubeSaved" {
            return;
        }
        let said: Value = m["params"]["payload"].as_str().filter(|p| p.len() <= 200).and_then(|p| serde_json::from_str(p).ok()).unwrap_or_default();
        if said["size"].as_str().and_then(|s| s.parse::<u8>().ok()).is_some_and(|n| (1..=10).contains(&n)) && said["size"] != want()["size"] {
            // Not on the thread that reads the page's answers.
            spawn(move || settings::save(&json!({"youtubeThumbs":said["size"]})))
        }
    }, move || {
        let ended = {
            let mut s = lock(&STATE);
            let same = s.session.as_ref().is_some_and(|x| std::ptr::eq(Arc::as_ptr(&x.page), lock(&mine).as_ptr()));
            if same { s.session.take() } else { None }
        };
        // Loaded again, or the connection dropped, while YouTube is still in front.
        if ended.is_some() && core::front() == APP {
            sleep(1000);
            if core::front() == APP {
                start()
            }
        }
    })?;
    *lock(&me) = Arc::downgrade(&page);
    let wish = want();
    page.send("Page.enable", json!({}), 4000)?;
    page.send("Runtime.addBinding", json!({"name":"scarletYouTubeSaved"}), 4000)?;
    let script = boot(&page, "", &wish)?;
    if page.run(&format!("{SOURCE}\n;{};typeof window.__scarletYouTube", apply(&wish)), 4000)? != "object" {
        return Err("page script refused".into());
    }
    {
        let mut s = lock(&STATE);
        if s.turn != turn {
            return Ok(false);
        }
        if !page.alive() {
            return Err("the page was closed".into());
        }
        s.session = Some(Session { page, script, sent: wish })
    }
    // Changed while the page was answering.
    update();
    Ok(true)
}
/// YouTube came in front.
pub fn start() {
    let turn = {
        let mut s = lock(&STATE);
        if s.session.is_some() {
            drop(s);
            return spawn(update);
        }
        s.turn += 1;
        s.turn
    };
    spawn(move || {
        let (mut looked, mut failed) = (0, 0);
        while lock(&STATE).turn == turn && core::front() == APP {
            match attach(turn) {
                Ok(true) => return,
                Ok(false) => {
                    looked += 1;
                    // Often at first: the page must have its size before its first rows are drawn.
                    if looked >= 180 {
                        return;
                    }
                    sleep(if looked < 150 { 60 } else { 500 })
                }
                Err(e) => {
                    failed += 1;
                    if failed >= 6 {
                        return log!("YouTube options: {e}");
                    }
                    sleep(1500)
                }
            }
        }
    })
}
/// A coloured button, in YouTube's page. Answers whether the bar shows now.
pub fn key(name: &str) -> Result<Value, String> {
    let page = lock(&STATE).session.as_ref().map(|s| Arc::clone(&s.page)).ok_or("YouTube's page is not reached yet")?;
    page.run(&format!("window.__scarletYouTube && window.__scarletYouTube.key({})", json!(name)), 3000)
}
/// A setting changed. A change made in the page itself changes nothing here.
pub fn update() {
    // One after the other: two quick changes would both take the same old script away.
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let (page, script, wish) = {
        let s = lock(&STATE);
        let Some(x) = s.session.as_ref() else {
            drop(s);
            return behind();
        };
        let wish = want();
        if x.sent == wish {
            return;
        }
        (Arc::clone(&x.page), x.script.clone(), wish)
    };
    match page.run(&apply(&wish), 4000).and_then(|_| boot(&page, &script, &wish)) {
        Ok(new) => {
            if let Some(x) = lock(&STATE).session.as_mut().filter(|x| Arc::ptr_eq(&x.page, &page)) {
                // Only now: a page that did not answer gets it with the next change.
                (x.script, x.sent) = (new, wish)
            }
        }
        Err(e) => log!("YouTube options: {e}"),
    }
}
/// YouTube waits behind something else: it gets the change now, so that it does not turn from the old size to the new one when it comes back.
fn behind() {
    if !core::runs(APP) {
        return;
    }
    let Some(address) = pages().into_iter().find(|p| p["url"].as_str().is_some_and(ours)) else { return };
    if let Ok(page) = Page::open(address["webSocketDebuggerUrl"].as_str().unwrap(), |_| {}, || {}) {
        let _ = page.run(&apply(&want()), 3000);
    }
}
pub fn stop() {
    let old = {
        let mut s = lock(&STATE);
        s.turn += 1;
        s.session.take()
    };
    drop(old)
}
