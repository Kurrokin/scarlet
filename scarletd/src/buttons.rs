//! What the coloured buttons do in the players (the owner, 2026-12-24): the playback bar with the pointer, subtitles, their list and size,
//! the playback settings and the soundtrack. Scarlet's own player gets the button, the pages of the web player, of the hosted TV player and
//! of YouTube are asked in their own window, the PC player gets keys of its own. In any other app red is the
//! pointer only, and the other three are the app's own coloured buttons.
use crate::{base::{lock, now, sleep}, core::{self, core}, devtools::{pages, Page}, log, luna, places::{PC_PLAYER, PLAYER, SCARLET}, tube, tvguard};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex};

/// One key for whatever is on screen, from an input device of its own that the hook does not see.
pub fn send(key: &str) -> Value {
    let r = luna::call_for("luna://com.webos.service.networkinput/sendSpecialKey", json!({"key":key}), 2000);
    if r["returnValue"] == false {
        log!("could not send {key}: {}", luna::why(&r))
    }
    r
}
/// A key the TV has no name for.
fn send_code(code: i64) {
    let r = luna::call_for("luna://com.webos.service.networkinput/sendKeyCodes", json!({"keyCode1":code}), 2000);
    if r["returnValue"] == false {
        log!("could not send key {code}: {}", luna::why(&r))
    }
}
/// What the pointer did last: moved (it shows), or was put away, and when.
static POINTER: Mutex<(bool, f64)> = Mutex::new((false, 0.));
/// The TV takes a resting pointer away by itself.
const RESTS: f64 = 5000.;
pub fn pointer_moved() {
    *lock(&POINTER) = (true, now())
}
/// Whether the pointer is on the screen, as far as this service knows.
pub fn pointer_shows() -> bool {
    let (on, at) = *lock(&POINTER);
    on && now() - at < RESTS
}
/// An arrow key: the TV hides the pointer.
pub fn keys_lead() {
    lock(&POINTER).0 = false
}
fn pointer(on: bool) {
    *lock(&POINTER) = (on, now());
    send(if on { "LGE_CURSOR_SHOW" } else { "LGE_CURSOR_HIDE" });
}
/// A page answers what it did: true and false for a bar that shows now or not, null when it has nothing of the kind.
fn web(name: &str) -> Result<Value, String> {
    let page = pages().into_iter().find(|p| p["url"].as_str().is_some_and(|u| u.starts_with("file:///") && u.split(['?', '#']).next().is_some_and(|u| u.ends_with("/com.aurora.scarlet.player/index.html")))).ok_or("the player's page was not found")?;
    let page = Page::open(page["webSocketDebuggerUrl"].as_str().unwrap_or(""), |_| {}, || {})?;
    page.run(&format!("scarletPlayer.key({})", json!(name)), 3000)
}
/// The PC player has a key for each: the four colours, and two the remote does not have (KEY_SUBTITLE and KEY_AUDIO of Linux, by number).
fn pc_key(name: &str) -> &'static str {
    match name {
        "bar" => "RED",
        "subs" => "GREEN",
        "list" => "YELLOW",
        "settings" => "BLUE",
        "size" => "370",
        "audio" => "392",
        // It plays the file itself: there is nothing better.
        _ => "",
    }
}
/// Netflix, Prime Video, Apple TV and Disney+ let nobody into their players. While one of them has a title open, the buttons walk to the same
/// things with the keys of the remote, as a hand would (each way found on the TV, 2026-12-26: none of them knows the keys for subtitles or sound).
const STREAMING: [&str; 6] = [NETFLIX, PRIME, APPLE, "com.disney.disneyplus-prod", "com.hbo.hbomax", "hulu"];
const NETFLIX: &str = "netflix";
const PRIME: &str = "amazon";
const APPLE: &str = "com.apple.appletv";
fn stream_keys(app: &str, name: &str) -> &'static [&'static str] {
    let sound = match name {
        "bar" => return &["UP"],
        "subs" | "list" | "size" => false,
        "settings" | "audio" => true,
        // They choose the best the line can carry themselves.
        _ => return &[],
    };
    match (app, sound) {
        // One row under the bar holds the soundtracks and the subtitles.
        (NETFLIX, _) => &["DOWN", "DOWN", "DOWN"],
        // The row of icons over the time line.
        (APPLE, false) => &["UP", "UP", "ENTER"],
        (APPLE, true) => &["UP", "UP", "RIGHT", "ENTER"],
        // The row under the time line: sound is its last icon and subtitles the one before. A series has one more in front, so from the end.
        (PRIME, false) => &["DOWN", "DOWN", "RIGHT", "RIGHT", "RIGHT", "RIGHT", "RIGHT", "LEFT", "ENTER"],
        (PRIME, true) => &["DOWN", "DOWN", "RIGHT", "RIGHT", "RIGHT", "RIGHT", "RIGHT", "ENTER"],
        (_, false) => &["370"],
        (_, true) => &["392"],
    }
}
/// When the viewer pressed a key that was not a coloured button.
static KEY: Mutex<f64> = Mutex::new(0.);
/// The key a walk has sent, and until when it can arrive: on the TV's input it looks like one of the remote.
static OURS: Mutex<(&[u16], f64)> = Mutex::new((&[], 0.));
/// The list a button opened: in which app, and when.
static LIST: Mutex<(String, f64)> = Mutex::new((String::new(), 0.));
/// One walk at a time: what is pressed meanwhile is not kept for later.
static WALKS: AtomicBool = AtomicBool::new(false);
fn codes(key: &str) -> &'static [u16] {
    match key {
        "UP" => &[103],
        "DOWN" => &[108],
        "LEFT" => &[105],
        "RIGHT" => &[106],
        "ENTER" => &[28],
        "BACK" => &[158, 412],
        _ => &[],
    }
}
pub fn key_pressed(code: u16) {
    // Each sent key once: the same one again is the viewer's.
    let ours = {
        let mut o = lock(&OURS);
        let ours = now() < o.1 && o.0.contains(&code);
        if ours {
            o.0 = &[]
        }
        ours
    };
    if ours || (398..=401).contains(&code) {
        return;
    }
    // It closed our list, or only a choice in it: the next walk begins from the start then.
    if matches!(code, 158 | 412) {
        lock(&LIST).0.clear()
    }
    *lock(&KEY) = now()
}
/// One key of a walk. False, and the walk ends, when the viewer pressed something, the title is gone or the key was not sent.
fn step(app: &str, key: &str, seen: f64) -> bool {
    if *lock(&KEY) != seen || core::front() != app || !crate::saver::title_now(app) {
        return false;
    }
    *lock(&OURS) = (codes(key), now() + 4500.);
    let sent = send(key)["returnValue"] != false;
    lock(&OURS).1 = now() + 200.;
    sleep(200);
    sent
}
#[derive(Debug, PartialEq)]
enum Way {
    /// The list a button opened is still there: close it, and no more.
    Close,
    /// So many times UP and BACK first, then the walk.
    Walk(usize),
}
/// UP before every BACK: a bar that was away shows then, and BACK puts it away instead of leaving the film. So whatever was open, the walk
/// begins at the bare picture. `list`: when a button opened one here; `key`: the viewer's last.
fn way(app: &str, list: Option<f64>, key: f64, now: f64) -> Way {
    match app {
        // It has the choices in its bar, where one DOWN more changes nothing.
        NETFLIX => Way::Walk(0),
        _ if list.is_some_and(|at| key <= at || now - key < 30_000.) => Way::Close,
        // A choice in the list, the list, the bar: with one of them left the walk would go on to other titles, and start one.
        PRIME => Way::Walk(3),
        _ => Way::Walk(1),
    }
}
fn stream(app: &str, name: &str) {
    let keys = stream_keys(app, name);
    if name == "bar" || app != NETFLIX && keys.last() != Some(&"ENTER") {
        return keys.iter().for_each(|k| key_or_code(k));
    }
    let key = *lock(&KEY);
    let go = |keys: &[&str]| keys.iter().all(|k| step(app, k, key));
    let list = {
        let mut l = lock(&LIST);
        let at = (l.0 == app).then_some(l.1);
        l.0.clear();
        at
    };
    match way(app, list, key, now()) {
        Way::Close => {
            go(&["UP", "BACK"]);
        }
        Way::Walk(first) => {
            for _ in 0..first {
                if !go(&["UP", "BACK"]) {
                    return;
                }
                sleep(300)
            }
            if go(keys) {
                *lock(&LIST) = (app.into(), now())
            }
        }
    }
}
fn key_or_code(key: &str) {
    if let Ok(code) = key.parse::<i64>() {
        send_code(code)
    } else if !key.is_empty() {
        send(key);
    }
}
/// The coloured button an app without any of this gets.
fn colour(name: &str) -> Option<&'static str> {
    Some(match name {
        "subs" => "GREEN",
        "list" => "YELLOW",
        "settings" => "BLUE",
        _ => return None,
    })
}
/// A title is open in front: the coloured buttons are the player's then, whatever else they are mapped to (setting mediaColours).
pub fn title_open() -> bool {
    let (front, overlay, video, film) = { let c = core(); (c.front.clone(), c.overlay, c.video, c.film.as_ref().is_some_and(|f| f.arrived)) };
    if overlay || crate::idle::is_input(&front) || crate::panel::active() {
        return false;
    }
    match front.as_str() {
        // Both only ever show a title. The PC player has pages of its own as well.
        PLAYER | tvguard::APP => true,
        PC_PLAYER => film || crate::saver::title_open(PC_PLAYER),
        // It says with each question whether its own player is open; what the TV hears of it comes sooner.
        SCARLET => video || crate::saver::running(),
        _ => crate::saver::title_open(&front),
    }
}
/// One button at a time: a second press waits until the page has answered the first.
static ONE: Mutex<()> = Mutex::new(());
pub fn player(name: &str) -> Value {
    if WALKS.load(Relaxed) {
        return json!({"ok":false});
    }
    let _one = lock(&ONE);
    let (front, overlay) = { let c = core(); (c.front.clone(), c.overlay) };
    if overlay || front.is_empty() {
        return json!({"ok":false});
    }
    // An open panel has the keys: its own coloured buttons, never the app behind it.
    if crate::panel::active() {
        if let Some(key) = colour(name) {
            send(key);
        }
        return json!({"ok":true});
    }
    let shown = match front.as_str() {
        SCARLET => return json!({"ok":core::scarlet_press(&format!("player-{name}"))}),
        PLAYER => web(name),
        tube::APP => tube::key(name),
        tvguard::APP => tvguard::key(name),
        PC_PLAYER => {
            key_or_code(pc_key(name));
            Ok(Value::Null)
        }
        app if STREAMING.contains(&app) && crate::saver::title_open(app) => {
            let (on, at) = *lock(&POINTER);
            // Red once more: the pointer goes, the bar follows by itself.
            if name != "bar" || !(on && now() - at < RESTS) {
                WALKS.store(true, Relaxed);
                stream(app, name);
                WALKS.store(false, Relaxed)
            }
            Ok(Value::Null)
        }
        _ => {
            if let Some(key) = colour(name) {
                send(key);
            }
            Ok(Value::Null)
        }
    };
    match shown {
        Ok(v) => {
            if name == "bar" {
                let (on, at) = *lock(&POINTER);
                pointer(v.as_bool().unwrap_or(!(on && now() - at < RESTS)))
            }
            json!({"ok":true,"shown":v})
        }
        Err(e) => {
            log!("button {name}: {e}");
            json!({"ok":false})
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_button_never_chooses_something_in_a_streaming_app() {
        for (app, first) in [(PRIME, 3), (APPLE, 1)] {
            assert_eq!(way(app, None, 59_000., 60_000.), Way::Walk(first));
            // Our list: once more closes it, also with the viewer in it. Not much later; BACK makes it forgotten.
            assert_eq!(way(app, Some(50_000.), 49_000., 60_000.), Way::Close);
            assert_eq!(way(app, Some(50_000.), 55_000., 60_000.), Way::Close);
            assert_eq!(way(app, Some(20_000.), 29_000., 60_000.), Way::Walk(first));
        }
        assert_eq!(way(NETFLIX, Some(50_000.), 49_000., 60_000.), Way::Walk(0));
        assert!(["bar", "subs", "list", "size", "settings", "audio"].iter().all(|n| STREAMING.iter().all(|a| !stream_keys(a, n).is_empty())));
        assert!(!stream_keys(NETFLIX, "subs").contains(&"ENTER") && stream_keys(PRIME, "best").is_empty());
        // Every key of a walk is known when it comes back, or the walk would stop itself.
        assert!([PRIME, APPLE, NETFLIX].iter().all(|a| ["subs", "audio"].iter().all(|n| stream_keys(a, n).iter().all(|k| !codes(k).is_empty()))));
    }
    #[test]
    fn a_sent_key_counts_once_as_ours() {
        *lock(&OURS) = (codes("DOWN"), now() + 60_000.);
        *lock(&KEY) = -1.;
        key_pressed(108);
        assert_eq!(*lock(&KEY), -1.);
        key_pressed(399);
        assert_eq!(*lock(&KEY), -1.);
        key_pressed(108);
        assert!(*lock(&KEY) >= 0.);
    }
}
