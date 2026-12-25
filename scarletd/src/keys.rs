//! The remote's buttons: what the hook writes for each press, BACK short and held, the blue button held, and every input device for the
//! idle time (parts of tv/aurorad.js).
use crate::{base::{after, cancel, lock, now, sleep, spawn}, core::{self, core, OVERLAY}, home, log, panel, places::{PC_PLAYER, PLAYER}, remote, saver, settings, store, tvguard};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, ffi::CString, io::{Read, Seek, SeekFrom}, os::{fd::{AsRawFd, FromRawFd, OwnedFd}, unix::fs::MetadataExt}, sync::Mutex};

pub const HOOK_LOG: &str = "/tmp/lginput-hook-lginput2.log";
const BACK: u32 = 412;

/// What the buttons are bound to, read again when the file changes.
#[derive(Default, Clone)]
struct Bound {
    stamp: (i64, i64, u64),
    back: bool,
    saver: HashSet<u32>,
    panels: HashSet<u32>,
    /// Buttons whose press waits for the release, and what it does then.
    press: HashMap<u32, String>,
    /// Buttons that do nothing when pressed.
    none: HashSet<u32>,
}
fn bound() -> Bound {
    static KEPT: Mutex<Option<Bound>> = Mutex::new(None);
    let mut kept = lock(&KEPT);
    let Ok(m) = std::fs::metadata(remote::HOOK_FILE) else {
        *kept = None;
        return Bound::default();
    };
    let stamp = (m.mtime(), m.mtime_nsec(), m.len());
    if let Some(k) = kept.as_ref().filter(|k| k.stamp == stamp) {
        return k.clone();
    }
    let all = remote::bindings();
    let with = |names: &[&str]| all.iter().filter(|(_, b)| names.contains(&remote::command(b))).filter_map(|(c, _)| c.parse().ok()).collect();
    let b = Bound {
        stamp,
        back: all.get("412").and_then(|b| b["action"].as_str()).is_some_and(|a| !a.is_empty() && a != "passthrough"),
        saver: with(&["screensaver"]),
        panels: with(&["control-center", "inputs", "recents", "tv-settings"]),
        none: all.iter().filter(|(_, b)| b["action"] == "ignore").filter_map(|(c, _)| c.parse().ok()).collect(),
        press: all.iter().filter(|(_, b)| remote::waits(b)).filter_map(|(c, b)| Some((c.parse().ok()?, remote::command(b).to_owned()))).collect(),
    };
    *kept = Some(b.clone());
    b
}
/// BACK is kept from the TV: this service decides what it does.
pub fn back_taken() -> bool {
    bound().back
}
/// Whether this button ends a screensaver by itself. Its own button does that, and one that opens a panel must not have it closed again.
fn dismisses(code: u32) -> bool {
    if code == BACK {
        return false;
    }
    let Some(app) = core().saver.as_ref().map(|s| s.app.clone()) else { return true };
    let b = bound();
    !b.saver.contains(&code) && !(app == OVERLAY && b.panels.contains(&code))
}
/// One ordinary BACK for whatever is on screen, from an input device of its own that the hook does not see.
pub fn send_back() -> Value {
    crate::buttons::send("BACK")
}
#[derive(Default)]
struct Hold {
    down: bool,
    since: f64,
    timer: u64,
    /// When this hold opened Recently opened, and whether something took the screen away since.
    opened: f64,
    lost: bool,
}
static HOLD: Mutex<Hold> = Mutex::new(Hold { down: false, since: 0., timer: 0, opened: 0., lost: false });
fn back_down() {
    let mut h = lock(&HOLD);
    // A lost release must not block BACK for long.
    if h.down && now() - h.since < 4000. {
        return;
    }
    cancel(h.timer);
    let ms = store::config()["recentsHoldMs"].as_u64().unwrap_or(remote::HOLDS[0].1);
    *h = Hold { down: true, since: now(), ..Hold::default() };
    h.timer = after(ms, || {
        {
            let mut h = lock(&HOLD);
            h.timer = 0;
            if !h.down {
                return;
            }
            h.opened = now()
        }
        log!("BACK held -> recent apps");
        home::recents(true);
    })
}
fn back_up() {
    let (short, again) = {
        let mut h = lock(&HOLD);
        if !h.down {
            return;
        }
        h.down = false;
        cancel(h.timer);
        let r = (h.timer != 0, h.opened > 0. && h.lost);
        (h.timer, h.opened, h.lost) = (0, 0., false);
        r
    };
    if short && back_taken() {
        spawn(short_back)
    }
    if again {
        log!("BACK released after something took the screen away -> recent apps again");
        spawn(|| drop(home::recents(true)))
    }
}
fn short_back() {
    // BACK only ends a screensaver: it must not go on to the app below.
    if core().saver.is_some() {
        saver::stop();
        return;
    }
    if panel::back() {
        return;
    }
    let (front, film) = { let c = core(); (c.front.clone(), c.film.as_ref().is_some_and(|f| f.arrived)) };
    if front == PC_PLAYER && film {
        home::back_from_film()
    } else if front == tvguard::APP {
        tvguard::back()
    } else {
        send_back();
    }
}
/// Something came in front: noted when it was during a hold that opened Recently opened.
pub fn held_through(before: &str, now_front: &str) {
    let mut h = lock(&HOLD);
    if h.down && h.opened > 0. {
        log!("during the BACK hold: {before} -> {now_front} ({:.0} ms after opening recent apps)", now() - h.opened);
        h.lost = true
    }
}
/* ---- every other button: a press, and a long (1 s), very long (1.5 s) or longest one (2 s), of which a button has one. While it is down nothing
   is done yet; a release before that time is a press. ---- */
#[derive(Default)]
struct Held {
    down: bool,
    since: f64,
    timer: u64,
    /// The long press was done: the release is not a press any more.
    done: bool,
    /// A title was open as it went down: the player's press, instead of the viewer's own.
    player: Option<&'static str>,
}
static HELD: Mutex<Option<HashMap<u32, Held>>> = Mutex::new(None);
fn held(code: u32, state: u32) {
    let b = bound();
    // Only where the press waits, or does nothing: anywhere else it has acted already.
    let waits = b.press.contains_key(&code) || b.none.contains(&code);
    let player = if waits && state == 1 { remote::player(code).filter(|_| crate::buttons::title_open()) } else { None };
    let hold = if !waits { None } else if let Some(p) = &player { p.hold.clone() } else { remote::hold(&code.to_string()) };
    let mut all = lock(&HELD);
    let h = all.get_or_insert_default().entry(code).or_default();
    match state {
        1 if !(h.down && now() - h.since < 4000.) => {
            cancel(h.timer);
            *h = Held { down: true, since: now(), player: player.map(|p| p.press), ..Held::default() };
            if let Some((ms, action)) = hold {
                h.timer = after(ms, move || {
                    {
                        let mut all = lock(&HELD);
                        let h = all.get_or_insert_default().entry(code).or_default();
                        h.timer = 0;
                        if !h.down {
                            return;
                        }
                        h.done = true
                    }
                    log!("button {code} held {ms} ms");
                    crate::routes::press(&action);
                })
            }
        }
        0 if h.down => {
            cancel(std::mem::take(&mut h.timer));
            h.down = false;
            if !h.done {
                if let Some(action) = h.player.map(str::to_owned).or_else(|| b.press.get(&code).cloned()) {
                    spawn(move || drop(crate::routes::press(&action)))
                }
            }
        }
        _ => {}
    }
}
/// "... state=1 uinput_code=412 ..."
fn parse(line: &str) -> Option<(u32, u32)> {
    let rest = &line[line.find("state=")? + 6..];
    let (state, rest) = rest.split_once(' ')?;
    let code = rest.trim_start().strip_prefix("uinput_code=")?;
    Some((state.parse().ok()?, code.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?))
}
fn on_line(line: &str) {
    let Some((state, code)) = parse(line) else { return };
    if state == 1 {
        core::activity(dismisses(code), false);
        if !crate::capture::is_wheel(code) {
            crate::capture::wheel(0)
        }
    }
    match code {
        BACK if back_taken() => match state {
            1 => back_down(),
            0 => back_up(),
            _ => {}
        },
        BACK => {}
        code if crate::capture::is_wheel(code) => crate::capture::wheel(state),
        _ => held(code, state),
    }
}
/// Reads the hook's log as it grows. The kernel tells of each new line; once a second it is looked whether the file is another one.
fn read_hook() {
    let watch = unsafe { OwnedFd::from_raw_fd(libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK)) };
    let name = CString::new(HOOK_LOG).unwrap();
    let mut file: Option<(std::fs::File, u64, u64)> = None;
    let mut rest = String::new();
    let mut first = true;
    loop {
        match std::fs::metadata(HOOK_LOG) {
            Err(_) => {
                file = None;
                first = false;
                sleep(100);
                continue;
            }
            Ok(m) => {
                if file.as_ref().is_none_or(|f| f.1 != m.ino()) {
                    if let Ok(f) = std::fs::File::open(HOOK_LOG) {
                        unsafe { libc::inotify_add_watch(watch.as_raw_fd(), name.as_ptr(), libc::IN_MODIFY | libc::IN_ATTRIB | libc::IN_MOVE_SELF | libc::IN_DELETE_SELF) };
                        // What was pressed before this start is over.
                        file = Some((f, m.ino(), if first { m.len() } else { 0 }));
                        rest.clear();
                        first = false
                    }
                }
                if let Some((f, _, at)) = file.as_mut() {
                    if m.len() < *at {
                        *at = 0;
                        rest.clear()
                    }
                    let mut new = vec![];
                    if m.len() > *at && f.seek(SeekFrom::Start(*at)).is_ok() && f.by_ref().take(256 << 10).read_to_end(&mut new).is_ok() {
                        *at += new.len() as u64;
                        rest += &String::from_utf8_lossy(&new);
                        while let Some(i) = rest.find('\n') {
                            let line: String = rest.drain(..=i).collect();
                            on_line(line.trim_end())
                        }
                    }
                }
            }
        }
        let mut p = libc::pollfd { fd: watch.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe {
            if libc::poll(&mut p, 1, 1000) > 0 {
                let mut events = [0u8; 4096];
                while libc::read(watch.as_raw_fd(), events.as_mut_ptr().cast(), events.len()) > 0 {}
            }
        }
    }
}

/* ---- every input device: a press or the pointer holds the screensaver back, also where the hook sees nothing ---- */
/// The Magic Remote says where it points. A move counts once it went a little way: the tremble of a held remote does not.
#[derive(Default)]
struct Spot {
    x: Option<i32>,
    y: Option<i32>,
    at: f64,
}
impl Spot {
    fn moved(&mut self, axis: u16, value: i32, now: f64) -> bool {
        // From a new place twice a second, or the slow drift of a resting hand would add up to a move.
        if now - self.at > 500. {
            *self = Self { at: now, ..Self::default() }
        }
        let was = if axis == 0 { &mut self.x } else { &mut self.y };
        match *was {
            None => {
                *was = Some(value);
                false
            }
            Some(w) if (value - w).abs() < 24 => false,
            _ => {
                (self.x, self.y) = (None, None);
                true
            }
        }
    }
}
struct Device {
    name: String,
    file: std::fs::File,
    spot: Spot,
}
/// Only devices that exist: opening one of LG's empty nodes makes the kernel start dozens of processes.
fn devices() -> Vec<String> {
    let names = |dir: &str| -> Vec<String> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.strip_prefix("event").is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))).collect()
    };
    names("/sys/class/input")
}
fn read_devices() {
    use std::os::unix::fs::OpenOptionsExt;
    let size = std::mem::size_of::<libc::input_event>();
    let mut open: Vec<Device> = vec![];
    let mut scan = f64::MIN;
    loop {
        if now() - scan >= 10_000. {
            scan = now();
            for name in devices() {
                if !open.iter().any(|d| d.name == name) {
                    if let Ok(file) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(format!("/dev/input/{name}")) {
                        open.push(Device { name, file, spot: Spot::default() })
                    }
                }
            }
        }
        let mut polls: Vec<libc::pollfd> = open.iter().map(|d| libc::pollfd { fd: d.file.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
        unsafe { libc::poll(polls.as_mut_ptr(), polls.len() as libc::nfds_t, 10_000) };
        let (mut press, mut pointer, mut wake) = (false, false, false);
        let mut gone = vec![];
        for (i, p) in polls.iter().enumerate().filter(|p| p.1.revents != 0) {
            let d = &mut open[i];
            let mut buf = vec![0u8; size * 64];
            match d.file.read(&mut buf) {
                Ok(n) if n > 0 => {
                    for e in buf[..n].chunks_exact(size) {
                        let e = &e[size - 8..];
                        let (kind, code) = (u16::from_ne_bytes([e[0], e[1]]), u16::from_ne_bytes([e[2], e[3]]));
                        let value = i32::from_ne_bytes([e[4], e[5], e[6], e[7]]);
                        match kind {
                            1 if value == 1 => {
                                press = true;
                                crate::buttons::key_pressed(code);
                                if (103..=108).contains(&code) {
                                    crate::buttons::keys_lead()
                                }
                                wake |= dismisses(u32::from(code))
                            }
                            // The wheel, or a mouse.
                            2 => pointer = true,
                            3 if code < 2 => {
                                if d.spot.moved(code, value, now()) {
                                    pointer = true;
                                    crate::buttons::pointer_moved()
                                }
                            }
                            _ => {}
                        }
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && p.revents & (libc::POLLHUP | libc::POLLERR) == 0 => {}
                _ => gone.push(d.name.clone()),
            }
        }
        open.retain(|d| !gone.contains(&d.name));
        if press {
            core::activity(wake, false)
        } else if pointer {
            core::activity(false, true);
            // A pointer sends a hundred positions a second: a few looks a second are enough.
            sleep(60)
        }
    }
}
/// The Guide button: the menus at 30 %, again 100 %. Scarlet in front changes it itself, so it shows at once.
pub fn ui_light() -> Value {
    if core::front() == crate::places::SCARLET && core::scarlet_press("uiLight") {
        return json!({"ok":true});
    }
    let next = if settings::ui_light() < 100 { 100 } else { 30 };
    light(next);
    json!({"ok":true,"uiLight":next})
}
/// Everything that draws menus gets the new brightness at once.
pub fn light(next: i64) {
    settings::save(&json!({"uiLight":next}));
    log!("menus at {next} %");
    panel::tell(settings::answer());
    let overlay = { let c = core(); if c.overlay { OVERLAY } else if c.under == PLAYER { PLAYER } else { "" } };
    match overlay {
        OVERLAY => drop(home::launch(OVERLAY, json!({"readSettings":true}), 5000)),
        // The web player reads the new value; the picture stays as it is.
        PLAYER => drop(home::launch(PLAYER, json!({"uiLight":true}), 5000)),
        _ => {}
    }
}
pub fn start() {
    spawn(read_hook);
    spawn(read_devices)
}
#[cfg(test)]
#[test]
fn lines_and_moves() {
    assert_eq!(parse("[12] type=1 state=1 uinput_code=412 x=3"), Some((1, 412)));
    assert_eq!(parse("state=0 uinput_code=401"), Some((0, 401)));
    assert_eq!(parse("uinput_code=412"), None);
    let mut s = Spot::default();
    assert!(!s.moved(0, 100, 1000.) && !s.moved(0, 110, 1010.) && s.moved(0, 130, 1020.) && !s.moved(0, 130, 1030.));
    assert!(!s.moved(0, 200, 2000.));
}
