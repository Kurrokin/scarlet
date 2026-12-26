//! Scarlet's panel over other apps and inputs (tv/scarlet-panel.js): one process stays running out of sight and waits here for the next
//! button. Each opening is a session of its own, so ending an earlier one cannot dismiss a new one.
use crate::{base::{after, cancel, lock, now, spawn, unix_ms}, core, http::{Answer, Bell, Request}, log, luna, saver, settings, store};
use serde_json::{json, Value};
use std::{net::TcpStream, os::unix::process::CommandExt, process::{Command, Stdio}, sync::{mpsc, Mutex}, time::Duration};

const ACK: u64 = 3200;
const HEARTBEAT: u64 = 12_000;
const FAREWELL: u64 = 4500;
/// The panel takes its window away for the last time after 0.9 s (scarlet/src/surface.rs).
const LOOK: u64 = 1600;
struct Session {
    id: String,
    origin: String,
    key: String,
    version: u64,
    done: Option<mpsc::Sender<bool>>,
    claimed: bool,
    ready: bool,
    started: bool,
    backs: u32,
    /// When it last asked for the next button.
    asked: f64,
    pending: Option<Bell>,
    glass: bool,
    news: Option<Value>,
    timer: u64,
}
struct Panel {
    current: Option<Session>,
    serial: u64,
    leaving: u64,
    idle: Option<Bell>,
    idle_seen: f64,
    starting: f64,
    process: Option<u32>,
    misses: u32,
    prepare: u64,
    /// The look whether its window is really gone.
    look: u64,
}
static PANEL: Mutex<Panel> = Mutex::new(Panel { current: None, serial: 0, leaving: 0, idle: None, idle_seen: f64::MIN, starting: f64::MIN, process: None, misses: 0, prepare: 0, look: 0 });
fn folder() -> std::path::PathBuf {
    store::base().join("panel")
}
/// After two misses in a row the old overlay opens until the service starts again, so the remote's keys always answer.
pub fn usable() -> bool {
    lock(&PANEL).misses < 2 && folder().join("scarlet-panel").exists()
}
/// Which process waits for the buttons, 0 for none: what it remembers goes with it.
pub fn process() -> u32 {
    lock(&PANEL).process.unwrap_or(0)
}
/// For a recorded bug.
pub fn describe() -> Value {
    let p = lock(&PANEL);
    json!({"process":p.process,"misses":p.misses,"waits":p.idle.is_some(),"open":p.current.as_ref().map(|s| json!({"key":s.key,"over":s.origin,"ready":s.ready,"claimed":s.claimed,"askedAgo":(now() - s.asked).round()}))})
}
/// It did not come twice in a row and was given up: it is tried again.
pub fn again() {
    lock(&PANEL).misses = 0
}
/// Asks the open panel what it shows, for a bug. False when it does not ask for its next button.
pub fn ask_bug() -> bool {
    for _ in 0..12 {
        {
            let mut p = lock(&PANEL);
            let Some(s) = p.current.as_mut() else { return false };
            if s.pending.take().is_some_and(|b| b.say(json!({"key":"bug"}))) {
                s.asked = now();
                return true;
            }
        }
        crate::base::sleep(50)
    }
    false
}
pub fn active() -> bool {
    lock(&PANEL).current.is_some()
}
impl Panel {
    /// The waiting process asks again at least every 7 s; between two questions it is still there.
    fn alive(&self) -> bool {
        self.idle.is_some() || now() - self.idle_seen < 1500.
    }
    fn event(&self) -> Value {
        let Some(s) = &self.current else { return json!({"key":"exit"}) };
        json!({"key":s.key,"session":s.id,"version":s.version,"glass":s.glass,"front":s.origin,"data":core::panel_data()})
    }
    fn finish(&mut self, ready: bool) {
        let Some(mut s) = self.current.take() else { return };
        cancel(s.timer);
        // Told to go, the panel asks for the next button within 2 s. A hung one would stay over everything, Home included.
        // One that waits for the next button already has left the screen.
        if s.claimed && self.idle.is_none() {
            cancel(self.leaving);
            self.leaving = after(FAREWELL, || end("native panel did not leave the screen"))
        }
        if s.claimed {
            cancel(self.look);
            self.look = after(LOOK, || {
                spawn(left_behind);
            })
        }
        if let Some(p) = s.pending.take() {
            p.say(json!({"key":"exit"}));
        }
        if let Some(d) = s.done.take() {
            let _ = d.send(ready);
        }
    }
    fn is(&self, id: &str) -> bool {
        self.current.as_ref().is_some_and(|s| s.id == id)
    }
}
/// Whether the TV still counts the panel's window among those on the screen.
fn stands(r: &Value) -> bool {
    store::list(&r["foregroundAppInfo"]).iter().any(|a| a["appId"] == "com.aurora.scarlet.panel")
}
/// A closed panel whose window stayed is unseen and takes every button of the remote, over Home as well (2026-12-26). The TV is asked once after
/// each closing; twice when it says so, as its answer may be of a moment ago.
fn left_behind() {
    let serial = lock(&PANEL).serial;
    for look in 0..2 {
        if active() || !stands(&luna::call_for("luna://com.webos.applicationManager/getForegroundAppInfo", json!({"extraInfo":true}), 2500)) {
            return;
        }
        if look == 0 {
            crate::base::sleep(300)
        }
    }
    let mut p = lock(&PANEL);
    if p.current.is_none() && p.serial == serial {
        kill(&mut p, "its window stayed over everything");
        drop(p);
        prepare_later()
    }
}
/// Ends the process.
pub fn end(why: &str) {
    kill(&mut lock(&PANEL), why)
}
fn kill(p: &mut Panel, why: &str) {
    if let Some(pid) = p.process.take() {
        log!("closed the native panel ({why})");
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
        gone(p)
    }
}
/// The process ended: nobody will answer this session any more.
fn gone(p: &mut Panel) {
    cancel(p.leaving);
    p.idle_seen = f64::MIN;
    p.starting = f64::MIN;
    if let Some(s) = p.current.as_ref().filter(|s| s.started) {
        let ready = s.ready || core::front() != s.origin;
        p.finish(ready);
        cancel(p.leaving)
    }
}
/// The user webOS gives its own native apps: input, audio, video and the compositor's socket. The panel gives up root first.
fn user() -> u32 {
    use std::os::unix::fs::MetadataExt;
    ["com.aurora.scarlet.panel", "com.aurora.scarlet"].iter().filter_map(|id| std::fs::metadata(format!("/var/palm/jail/{id}")).ok()).map(|m| m.uid()).find(|u| *u > 1000).unwrap_or(65534)
}
fn start_process(p: &mut Panel) -> bool {
    if p.process.is_some() {
        return true;
    }
    let dir = folder();
    let mut command = Command::new(dir.join("scarlet-panel"));
    command.current_dir(&dir).env_clear().envs([
        ("APPID", "com.aurora.scarlet.panel".to_owned()), ("HOME", dir.display().to_string()), ("LANG", "C".into()), ("PATH", "/usr/bin:/bin".into()),
        ("XDG_RUNTIME_DIR", "/tmp/xdg".into()), ("SDL_VIDEODRIVER", "wayland".into()), ("SDL_HINT_WEBOS_REGISTER_APP", "false".into()),
        ("LD_LIBRARY_PATH", "/mnt/bsppart/bsp/lib:/mnt/bsppart/bsp/usr/lib:/usr/lib".into()), ("SCARLET_USER", format!("{} 5000 15,19,29,44,505,509,511,777", user())),
    ]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    // The panel asks to end with its parent (surface.rs): base::child says why that needs a thread of its own.
    let since = now();
    p.process = crate::base::child(command, move |pid, status| {
        let mut p = lock(&PANEL);
        if p.process == Some(pid) {
            p.process = None;
            log!("native panel ended: {status}");
            gone(&mut p);
            // The next button finds one that waits, also when nothing else comes in front meanwhile.
            drop(p);
            if now() - since > 10_000. {
                prepare_later()
            }
        }
    });
    p.process.is_some()
}
/// Starts the process ahead of the first button. It draws nothing until it is told to.
fn prepare() {
    let mut p = lock(&PANEL);
    if p.current.is_some() || p.alive() || now() - p.starting < 4000. {
        return;
    }
    p.starting = now();
    start_process(&mut p);
}
/// Something else came in front: a process that ended for lack of memory is started again.
pub fn prepare_later() {
    let mut p = lock(&PANEL);
    cancel(p.prepare);
    if p.process.is_none() && p.misses < 2 {
        p.prepare = after(1800, || {
            let m = core::memory();
            if core::awake() && m.available >= 260 && m.swap >= 64 && usable() {
                prepare()
            }
        })
    }
}
/// The TV goes off, Home or the screensaver comes: nothing of the panel may stay.
pub fn stop() {
    lock(&PANEL).finish(true)
}
/// A picture of this input is there for the glass: the waiting process loads it before the next button.
/// `fresh`: just taken. An older one is only for a panel that has none of its own.
pub fn tell_ahead(id: &str, fresh: bool) {
    if let Some(b) = lock(&PANEL).idle.take() {
        b.say(json!({"key":"ahead","front":id,"fresh":fresh}));
    }
}
/// An app was installed or removed: the waiting process reads the list before the next button.
pub fn refresh() {
    if let Some(b) = lock(&PANEL).idle.take() {
        b.say(json!({"key":"refresh"}));
    }
}
/// Another app came in front.
pub fn change(front: &str) {
    let mut p = lock(&PANEL);
    if p.current.as_ref().is_some_and(|s| !front.is_empty() && front != "com.aurora.scarlet.panel" && front != s.origin) {
        p.finish(true)
    }
}
/// BACK belongs to the open panel, before the player under it.
pub fn back() -> bool {
    let mut p = lock(&PANEL);
    let Some(s) = p.current.as_mut() else { return false };
    if !s.ready {
        p.finish(true)
    } else if s.pending.is_none() && now() - s.asked > 1500. {
        // It has not asked for a while: hidden while something opens, or stuck. BACK does not wait for it, it goes to what is on the screen.
        p.finish(true);
        return false
    } else if s.pending.take().is_some_and(|b| b.say(json!({"key":"back"}))) {
        s.asked = now()
    } else {
        // Nobody waits, or that wait ended at this moment: the next question gets it.
        s.backs = (s.backs + 1).min(8)
    }
    true
}
/// Settings changed by a button of the remote reach the open panel at once.
pub fn tell(settings: Value) {
    let mut p = lock(&PANEL);
    let Some(s) = p.current.as_mut() else { return };
    s.asked = now();
    if !s.pending.take().is_some_and(|b| b.say(json!({"key":"settings","settings":settings.clone()}))) {
        s.news = Some(settings)
    }
}
/// The same button again closes, another one changes the page. False when no panel is open.
fn toggle(key: &str) -> bool {
    let mut p = lock(&PANEL);
    let Some(s) = p.current.as_mut() else { return false };
    if s.key == key {
        p.finish(true);
        return true;
    }
    s.asked = now();
    s.backs = 0;
    s.key = key.into();
    s.version += 1;
    if let Some(b) = s.pending.take() {
        let e = p.event();
        b.say(e);
    }
    true
}
/// Opens the panel over what is in front. False when it did not come up although the same app is still there.
fn open(key: &str) -> bool {
    let origin = core::front();
    if origin.is_empty() {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    let id = {
        let mut p = lock(&PANEL);
        p.finish(true);
        p.serial += 1;
        let id = format!("{}-{}", unix_ms(), p.serial);
        p.current = Some(Session { id: id.clone(), origin: origin.clone(), key: key.into(), version: 1, done: Some(tx), claimed: false, ready: false, started: false,
            backs: 0, asked: now(), pending: None, glass: false, news: None, timer: 0 });
        id
    };
    let glass = settings::screen_glass() && saver::panel_glass(key);
    {
        let mut p = lock(&PANEL);
        if p.is(&id) {
            if core::front() != origin {
                p.finish(true)
            } else {
                let alive = p.alive();
                let mine = id.clone();
                let timer = after(ACK, move || {
                    let mut p = lock(&PANEL);
                    if p.is(&mine) {
                        let same = core::front() == p.current.as_ref().unwrap().origin;
                        p.finish(!same);
                        drop(p);
                        end("native panel did not acknowledge")
                    }
                });
                let s = p.current.as_mut().unwrap();
                s.glass = glass;
                s.started = true;
                s.timer = timer;
                if alive {
                    // Its next question, or the one that is open now, gets this session.
                    if let Some(b) = p.idle.take() {
                        let e = p.event();
                        p.current.as_mut().unwrap().claimed = b.say(e)
                    }
                } else {
                    p.starting = now();
                    if !start_process(&mut p) {
                        let elsewhere = core::front() != origin;
                        p.finish(elsewhere)
                    }
                }
            }
        }
    }
    rx.recv_timeout(Duration::from_millis(ACK + 3000)).unwrap_or(false)
}
/// A button of the remote. Whether the panel took it; None: it should have and did not come.
pub fn route(key: &str) -> Option<bool> {
    if !usable() {
        return Some(false);
    }
    if toggle(key) {
        return Some(true);
    }
    if core::no_panel_here() {
        return Some(false);
    }
    let pressed = now();
    let ok = open(key);
    if !ok {
        let mut p = lock(&PANEL);
        p.misses += 1;
        log!("native panel did not open: {key}{}", if p.misses > 1 { " - using the web overlay from now on" } else { "" });
        return None;
    }
    log!("native panel {key} on screen after {:.0}ms", now() - pressed);
    Some(true)
}
pub fn retire(session: &str) -> bool {
    let mut p = lock(&PANEL);
    let mine = p.current.as_ref().is_some_and(|s| s.id == session && s.claimed);
    if mine {
        p.finish(true)
    }
    mine
}
/// GET /scarlet/panel: the panel's question for its next event. It waits up to 7 s.
pub fn poll(r: &Request, stream: &TcpStream) -> Answer {
    if !usable() {
        return json!({"key":"exit"}).into();
    }
    let session = r.param("session");
    let version: u64 = r.param("version").parse().unwrap_or(0);
    let resident = r.param("resident") == "1";
    let mut p = lock(&PANEL);
    if resident && session.is_empty() {
        cancel(p.leaving);
        if !p.current.as_ref().is_some_and(|s| s.started && !s.claimed) {
            let Some((bell, waiter)) = Bell::pair() else { return json!({"key":"wait"}).into() };
            if let Some(old) = p.idle.replace(bell.clone()) {
                old.say(json!({"key":"exit"}));
            }
            drop(p);
            let (word, left) = waiter.wait(stream, 7000);
            let mut p = lock(&PANEL);
            if p.idle.as_ref().is_some_and(|b| b.same(&bell)) {
                p.idle = None
            }
            p.idle_seen = if left { f64::MIN } else { now() };
            return word.unwrap_or_else(|| json!({"key":"wait"})).into();
        }
    }
    let fits = p.current.as_ref().is_some_and(|s| s.started && if session.is_empty() { !s.claimed } else { session == s.id && s.claimed });
    if !fits {
        return json!({"key":"exit"}).into();
    }
    if session.is_empty() {
        p.current.as_mut().unwrap().claimed = true;
        return p.event().into();
    }
    let mine = session.to_owned();
    // A hung window cannot receive the word to go: its process is ended.
    let beat = after(HEARTBEAT, move || {
        let mut p = lock(&PANEL);
        if p.is(&mine) {
            p.finish(true);
            drop(p);
            end("native panel stopped polling")
        }
    });
    let s = p.current.as_mut().unwrap();
    cancel(std::mem::replace(&mut s.timer, beat));
    s.asked = now();
    let first = !std::mem::replace(&mut s.ready, true);
    if let Some(d) = s.done.take() {
        let _ = d.send(true);
    }
    if let Some(old) = s.pending.take() {
        old.say(json!({"key":"exit"}));
    }
    let now_event = if version != s.version {
        None
    } else if let Some(n) = s.news.take() {
        Some(json!({"key":"settings","settings":n}))
    } else if s.backs > 0 {
        s.backs -= 1;
        Some(json!({"key":"back"}))
    } else {
        Some(Value::Null)
    };
    if first {
        p.misses = 0
    }
    match now_event {
        None => return p.event().into(),
        Some(v) if !v.is_null() => return v.into(),
        _ => {}
    }
    let Some((bell, waiter)) = Bell::pair() else { return json!({"key":"wait"}).into() };
    p.current.as_mut().unwrap().pending = Some(bell.clone());
    drop(p);
    let (word, left) = waiter.wait(stream, 7000);
    if word.is_none() {
        let mut p = lock(&PANEL);
        if p.current.as_ref().and_then(|s| s.pending.as_ref()).is_some_and(|b| b.same(&bell)) {
            p.current.as_mut().unwrap().pending = None;
            p.current.as_mut().unwrap().asked = now();
            if left {
                p.finish(true)
            }
        }
    }
    word.unwrap_or_else(|| json!({"key":"wait"})).into()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_that_stayed_is_seen() {
        let app = |id: &str| json!({"appId":id,"windowType":"_WEBOS_WINDOW_TYPE_OVERLAY"});
        assert!(stands(&json!({"foregroundAppInfo":[app("com.aurora.scarlet"),app("com.aurora.scarlet.panel")]})));
        for r in [json!({"foregroundAppInfo":[app("com.aurora.scarlet")]}), json!({"returnValue":false}), Value::Null] {
            assert!(!stands(&r), "{r}")
        }
    }
    /// A panel that was told to go and waits for the next button already has left the screen: nothing ends it later.
    #[test]
    fn a_panel_that_waits_again_is_left_alone() {
        let open = |idle: Option<Bell>| {
            let mut p = lock(&PANEL);
            p.leaving = 0;
            p.idle = idle;
            p.current = Some(Session { id: "7-1".into(), origin: "com.webos.app.hdmi3".into(), key: "quick".into(), version: 1, done: None, claimed: true, ready: true, started: true, backs: 0, asked: now(), pending: None, glass: false, news: None, timer: 0 });
        };
        let (bell, _waits) = Bell::pair().unwrap();
        open(Some(bell));
        assert!(retire("7-1") && lock(&PANEL).leaving == 0);
        open(None);
        assert!(retire("7-1"));
        let mut p = lock(&PANEL);
        assert!(p.leaving != 0, "one that says nothing would stay over everything");
        cancel(std::mem::take(&mut p.leaving))
    }
}
