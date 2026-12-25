//! What the coloured buttons do in the players (the owner, 2026-12-24): the playback bar with the pointer, subtitles, their list and size,
//! the playback settings and the soundtrack. Scarlet's own player gets the button, the pages of the web player, of the hosted TV player and
//! of YouTube are asked in their own window, the PC player gets keys of its own. In any other app red is the
//! pointer only, and the other three are the app's own coloured buttons.
use crate::{base::{lock, now}, core::{self, core}, devtools::{pages, Page}, log, luna, places::{PC_PLAYER, PLAYER, SCARLET}, tube, tvguard};
use serde_json::{json, Value};
use std::sync::Mutex;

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
/// Netflix, Prime Video, Apple TV and Disney+ let nobody into their players. While one of them has a title open, the buttons are the keys that open the
/// same things there: an arrow shows the bar (which goes by itself), the keys for subtitles and for sound open the app's own lists.
const STREAMING: [&str; 6] = ["netflix", "amazon", "com.apple.appletv", "com.disney.disneyplus-prod", "com.hbo.hbomax", "hulu"];
fn stream_key(name: &str) -> &'static str {
    match name {
        "bar" => "UP",
        "subs" | "list" | "size" => "370",
        "settings" | "audio" => "392",
        // They choose the best the line can carry themselves.
        _ => "",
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
                key_or_code(stream_key(name))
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
