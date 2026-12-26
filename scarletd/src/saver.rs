//! The screensaver, the wait for it, and the picture under a panel's glass (parts of tv/aurorad.js).
use crate::{base::{after, cancel, lock, now, random, sleep, spawn, unix_ms}, core::{self, core, Saver, LG_SAVER, MEDIA_URI, OVERLAY, POWER_URI}, home, http::{refuse, Answer}, idle::{self, is_input}, log, luna, panel, picture, places::{PC_PLAYER, PLAYER, SCARLET}, settings, store};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Mutex};

fn speed() -> String {
    Some(settings::text("fwSpeed")).filter(|s| !s.is_empty()).unwrap_or_else(|| "slow".into())
}
fn yes() -> Value {
    json!({"returnValue":true})
}
pub fn start(automatic: bool) -> Value {
    let (before, user) = {
        let mut c = core();
        if c.saver.is_some() || c.saver_starting {
            return yes();
        }
        c.saver_starting = true;
        (c.front.clone(), c.user)
    };
    // The panel is a window of its own and has to be told.
    panel::stop();
    crate::signal::stop("screensaver");
    let token = random(8);
    let app = if before == SCARLET { SCARLET } else { OVERLAY };
    core().saver = Some(Saver { app: app.into(), token: token.clone(), since: now(), confirmed: false, guard: automatic.then(|| (before.clone(), user)) });
    let mine = |c: &core::Core| c.saver.as_ref().is_some_and(|s| s.token == token);
    let taken = before == SCARLET && core::scarlet_key("fireworks", json!({"token":token,"speed":speed()}));
    let r = if taken {
        yes()
    } else {
        if app == SCARLET {
            if let Some(s) = core().saver.as_mut() {
                s.app = OVERLAY.into()
            }
        }
        let r = home::launch(OVERLAY, json!({"fireworks":true,"fwToken":token,"fwAuto":automatic,"fwSpeed":speed()}), 5000);
        let mut c = core();
        if mine(&c) {
            if !luna::done(&r) {
                c.saver = None
            } else if automatic && (c.user != user || c.front != before && c.front != OVERLAY) {
                drop(c);
                stop();
            }
        }
        r
    };
    core().saver_starting = false;
    r
}
/// A button the hook keeps for itself never reaches the window that shows the fireworks: the service ends them.
pub fn stop() -> Value {
    let Some(s) = core().saver.take() else { return json!({"ok":true,"wasShowing":false}) };
    core::restart_idle();
    if s.app == SCARLET {
        core::scarlet_key("stopFireworks", Value::Null);
        return json!({"ok":true});
    }
    // It lies over the app in front, which stays the one in front: closed whatever that is.
    luna::call("luna://com.webos.applicationManager/closeByAppId", json!({"id":s.app}))
}
pub fn toggle() -> Value {
    if core::front() == LG_SAVER {
        core::restart_idle();
        return luna::call("luna://com.webos.applicationManager/closeByAppId", json!({"id":LG_SAVER}));
    }
    if core().saver.is_some() { stop() } else { start(false) }
}
/// POST /screensaver: the window says when its fireworks begin and end.
pub fn report(b: &Value) -> Value {
    let mut c = core();
    let token = b["token"].as_str().unwrap_or("");
    let showing = b["showing"] == true;
    let app = if b["native"] == true && c.saver.as_ref().is_some_and(|s| s.app == SCARLET) { SCARLET } else if b["overlay"] == true { OVERLAY } else { SCARLET };
    if showing && c.saver.is_none() && app == SCARLET && c.front == SCARLET && settings::re!(r"^local-[\da-z-]+$").is_match(token) {
        c.saver = Some(Saver { app: SCARLET.into(), token: token.into(), since: now(), confirmed: false, guard: None })
    }
    let mut accepted = false;
    if let Some(s) = c.saver.clone().filter(|s| s.app == app && s.token == token) {
        let there = (app != SCARLET || c.front == SCARLET && !c.overlay)
            && s.guard.as_ref().is_none_or(|(before, user)| c.user == *user && c.under == *before && (c.front == *before || c.front == s.app));
        accepted = showing && there;
        if accepted {
            c.saver.as_mut().unwrap().confirmed = true
        } else {
            c.saver = None;
            drop(c);
            core::restart_idle();
            c = core()
        }
    }
    json!({"ok":true,"showing":c.saver.is_some(),"accepted":accepted})
}

/* ------------------------------------------------------------ the wait */
#[derive(Default)]
struct Wait {
    runs: bool,
    played: Option<f64>,
}
static WAIT: Mutex<Wait> = Mutex::new(Wait { runs: false, played: None });
pub fn played_ago() -> f64 {
    lock(&WAIT).played.map_or(f64::MAX, |p| now() - p)
}
/// The TV said that something plays, and has not said yet that it ended.
pub fn running() -> bool {
    lock(&WAIT).runs
}
/// The app that said last that its title is paused.
static PAUSED: Mutex<String> = Mutex::new(String::new());
/// The app in front has a title open, playing or paused.
pub fn title_open(front: &str) -> bool {
    plays() || !front.is_empty() && *lock(&PAUSED) == front
}
/// The same without the moments after the end: for keys that must not reach the app's own pages.
pub fn title_now(front: &str) -> bool {
    running() || !front.is_empty() && *lock(&PAUSED) == front
}
pub fn plays() -> bool {
    lock(&WAIT).runs || played_ago() < 8000.
}
/// When something stops playing the wait begins then. True when it did just now.
fn note(report: &Value) -> bool {
    if report["foregroundAppInfo"].is_array() {
        let front = core::front();
        let paused = idle::paused(report, &front);
        *lock(&PAUSED) = if paused { front } else { String::new() }
    }
    let mut w = lock(&WAIT);
    if idle::playing(report) {
        *w = Wait { runs: true, played: Some(now()) };
        return false;
    }
    if !w.runs || report["returnValue"] == false || !report["foregroundAppInfo"].is_array() {
        return false;
    }
    *w = Wait { runs: false, played: Some(now()) };
    drop(w);
    core::restart_idle();
    true
}
fn may(c: &core::Core, app: &str) -> bool {
    !app.is_empty() && app != OVERLAY && app != LG_SAVER && !is_input(app) && !store::strings(&store::config()["idleIgnoreApps"]).any(|i| i == app)
        && app != c.saver_failed && !c.saver_starting && c.saver.is_none() && !c.power.eq_ignore_ascii_case("screen off") && !picture::switching()
        && settings::idle_seconds() > 0.
}
fn due(app: &str) -> bool {
    let c = core();
    may(&c, app) && now() - c.last_input >= settings::idle_seconds() * 1000.
}
fn ask(uri: &'static str) -> impl Fn() -> Value {
    move || luna::call_for(uri, json!({}), 3000)
}
/// Why it did not start although nobody pressed a key: once for each app in five minutes.
fn not_now(app: &str, why: &str, report: &Value, pipes: &Value) {
    static LOGGED: Mutex<Option<HashMap<String, f64>>> = Mutex::new(None);
    let mut l = lock(&LOGGED);
    let l = l.get_or_insert_default();
    if l.get(app).is_none_or(|t| now() - t >= 300_000.) {
        l.insert(app.into(), now());
        log!("no screensaver in {app} ({why}): {}", idle::summary(report, pipes))
    }
}
struct Watch {
    empty: idle::Empty,
    loaded: idle::Loaded,
    paused_at: f64,
}
impl Watch {
    /// A paused title gets the screensaver after its own, shorter wait. True when something was done.
    fn paused(&mut self, app: &str) -> bool {
        let wait = settings::paused_seconds();
        {
            let c = core();
            if !may(&c, app) || now() - c.last_press.max(c.last_pointer) < wait * 1000. {
                return false;
            }
        }
        if now() - self.paused_at < 4000. && !due(app) {
            return false;
        }
        self.paused_at = now();
        // The pointer does not count here: a remote held in the hand moves all the time.
        let presses = core().presses;
        let (power, report) = std::thread::scope(|s| {
            let p = s.spawn(ask(POWER_URI));
            let m = ask(MEDIA_URI)();
            (p.join().unwrap_or_default(), m)
        });
        let same = || { let c = core(); c.presses == presses && c.front == app };
        if !same() || note(&report) {
            return true;
        }
        if idle::playing(&report) {
            core::restart_idle();
            return true;
        }
        let quiet_for = now() - core().last_press.max(lock(&WAIT).played.unwrap_or(f64::MIN));
        let stuck = self.loaded.stuck(&report, app, now()) && quiet_for >= settings::idle_seconds() * 1000.;
        if !luna::done(&power) || power["state"] != "Active" || !(stuck || idle::paused(&report, app)) {
            return false;
        }
        if core::read_front().as_deref() != Some(app) || !same() || core().saver.is_some() {
            return true;
        }
        log!("{}{wait}s in {app} -> screensaver", if stuck { "nothing plays, " } else { "paused " });
        start(true);
        true
    }
    fn look(&mut self) {
        if now() - core().front_seen >= 10_000. {
            core::read_front();
        }
        let hung = core().saver.clone().filter(|s| !s.confirmed && now() - s.since >= 5000.);
        if let Some(s) = hung {
            if let Some((before, _)) = s.guard {
                core().saver_failed = before
            }
            log!("screensaver window did not confirm its launch; closing it");
            stop();
            return;
        }
        let app = core::front();
        if self.paused(&app) || !due(&app) {
            return;
        }
        let moves = core().moves;
        let still = || { let c = core(); c.moves == moves && c.front == app } && due(&app);
        if core::read_front().as_deref() != Some(&app) || !still() {
            return;
        }
        let (power, report, pipes) = std::thread::scope(|s| {
            let p = s.spawn(ask(POWER_URI));
            let q = s.spawn(ask("luna://com.webos.media/getActivePipelines"));
            let m = ask(MEDIA_URI)();
            (p.join().unwrap_or_default(), m, q.join().unwrap_or_default())
        });
        note(&report);
        if !idle::quiet(&report, &pipes, &app) {
            not_now(&app, "media reported busy", &report, &pipes);
            core::restart_idle();
            return;
        }
        if !luna::done(&power) || power["state"] != "Active" {
            return;
        }
        if !core::is_home(&app) && !idle::told(&report, &pipes, &app) && !self.empty.confirm(&report, &pipes, &app, moves, now()) {
            if !store::list(&report["foregroundAppInfo"]).is_empty() || idle::pipelines(&pipes).unwrap_or(&[]).iter().any(|i| i["currentAppId"] == app.as_str()) {
                not_now(&app, "no media state yet", &report, &pipes)
            }
            return;
        }
        if still() && core::read_front().as_deref() == Some(&app) && still() {
            log!("idle {}s in {app} -> screensaver", settings::idle_seconds());
            start(true);
        }
    }
}
/// LG's own screensaver came up over ours: off, and the value it had is kept.
fn lg_saver() {
    let was = luna::settings(json!({"category":"general","keys":["screenSaverEnabled"]}))["screenSaverEnabled"].clone();
    if !was.is_string() {
        return;
    }
    let kept = store::remembered("lgScreensaverWas");
    let back = store::config()["lgScreensaver"] == true;
    let want = if back { kept.clone() } else { json!("off") };
    if want.is_null() || was == want {
        return;
    }
    if !back && kept.is_null() {
        store::remember("lgScreensaverWas", was.clone())
    }
    let r = luna::call("luna://com.webos.settingsservice/setSystemSettings", json!({"category":"general","settings":{"screenSaverEnabled":want}}));
    log!("LG screensaver {was} -> {want}{}", if r["returnValue"] == false { " refused" } else { "" });
    if back && r["returnValue"] != false {
        store::remember("lgScreensaverWas", Value::Null)
    }
}
pub fn begin() {
    luna::subscribe(MEDIA_URI, json!({}), || {}, |m| {
        note(&m);
    });
    spawn(|| {
        let mut w = Watch { empty: idle::Empty::default(), loaded: idle::Loaded::default(), paused_at: f64::MIN };
        loop {
            sleep(2000);
            w.look()
        }
    });
    spawn(|| {
        sleep(8000);
        loop {
            lg_saver();
            sleep(30 * 60_000)
        }
    })
}

/* ------------------------------------------------------------ the picture under the glass */
const SHOT: &str = "/tmp/aurora-glass-shot.jpg";
/// When the last capture was good, and the lock of the one that runs.
static SHOT_AT: Mutex<i64> = Mutex::new(0);
static CAPTURE: Mutex<()> = Mutex::new(());
fn capture(method: &str) -> bool {
    let Ok(_one) = CAPTURE.try_lock() else {
        drop(lock(&CAPTURE));
        return *lock(&SHOT_AT) > 0;
    };
    *lock(&SHOT_AT) = 0;
    let t = now();
    let take = || luna::call_for("luna://com.webos.service.capture/executeOneShot", json!({"path":SHOT,"method":method,"width":480,"height":270,"format":"JPEG"}), 900);
    let mut r = take();
    if luna::why(&r).contains("BUSY") {
        // Somebody else had the picture at this moment.
        sleep(250);
        r = take()
    }
    let ok = luna::done(&r);
    // None: the panel hears it at once and takes Home's wallpaper for its glass.
    *lock(&SHOT_AT) = if ok { unix_ms() } else { -1 };
    log!("glass capture {method} {:.0}ms {}", now() - t, if ok { "ok".into() } else { format!("failed: {}", luna::why(&r)) });
    ok
}
/* Over an input or a playing title only the video is taken: the panel is not in that picture, so it opens at once and the picture comes
   in under its glass. Over an app's own pages the picture of its graphics comes first. */
pub fn panel_glass(key: &str) -> bool {
    let front = core::front();
    if is_input(&front) || [PC_PLAYER, PLAYER].contains(&front.as_str()) || played_ago() < 8000. {
        // Taking it costs the TV its frames for 0.2 s. A panel that has been over this input before starts with the picture it remembers, so
        // the new one waits until the panel stands (measured 2026-12-25 over HDMI 3).
        let known = (front, crate::panel::process());
        let later = known.1 != 0 && std::mem::replace(&mut *lock(&SEEN), known.clone()) == known;
        *lock(&SHOT_AT) = 0;
        let (held, was) = crate::signal::hold();
        spawn(move || {
            if later {
                sleep(420)
            } else if was {
                sleep(150)
            }
            capture("VIDEO");
            drop(held)
        });
        return true;
    }
    // That takes a quarter of a second: Recently opened, which a held BACK opens, does not wait for it.
    key != "recents" && capture("GRAPHIC")
}
/// The picture of an input that was taken ahead.
fn ahead(id: &str) -> String {
    format!("/tmp/aurora-glass-{}.jpg", id.trim_start_matches("com.webos.app."))
}
/// An input came in front. The TV needs 0.17 s for a picture of it however small that is, so the glass of the first panel would come late. One
/// is taken three seconds after the input came, once, and the waiting panel gets it (the owner, 2026-12-25).
pub fn take_ahead(id: &str) {
    static WAIT: Mutex<u64> = Mutex::new(0);
    let mut wait = lock(&WAIT);
    cancel(*wait);
    let id = id.to_owned();
    *wait = after(3000, move || {
        spawn(move || {
            if core::front() != id || !settings::screen_glass() || crate::panel::active() || !core::awake() {
                return;
            }
            // A picture costs the video 0.2 s: coming back to an input within six hours uses the one there is.
            let file = ahead(&id);
            let there = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() < 6 * 3600);
            if !there {
                // Another input may have come in front while it was taken: it would be filed under the wrong one. And a device that still
                // wakes up gives a black one, which the panel does not use.
                let new = ahead(&id) + ".new";
                let (_held, was) = crate::signal::hold();
                if was {
                    sleep(150)
                }
                if !capture("VIDEO") || core::front() != id || black(std::path::Path::new(SHOT)) || std::fs::copy(SHOT, &new).and_then(|_| std::fs::rename(&new, &file)).is_err() {
                    return;
                }
            }
            *lock(&SEEN) = (id.clone(), crate::panel::process());
            crate::panel::tell_ahead(&id, !there)
        })
    })
}
/// Nearly black, as the panel measures it (scarlet/src/decode.rs); or no picture at all.
fn black(file: &std::path::Path) -> bool {
    let Some(p) = std::fs::read(file).ok().and_then(|b| image::load_from_memory(&b).ok()).map(|p| p.into_rgb8()) else { return true };
    p.as_raw().iter().map(|v| u64::from(*v)).sum::<u64>() < u64::from(p.width()) * u64::from(p.height()) * 6
}
#[cfg(test)]
#[test]
fn a_black_picture_is_none() {
    let file = std::env::temp_dir().join("scarletd-test-black.jpg");
    for (light, is) in [(0, true), (1, true), (40, false)] {
        image::RgbImage::from_pixel(48, 27, image::Rgb([light; 3])).save(&file).unwrap();
        assert_eq!(black(&file), is, "{light}")
    }
    let _ = std::fs::remove_file(&file);
    assert!(black(&file))
}
/// Over which input, and for which process of the panel, there is a picture that can stand in.
static SEEN: Mutex<(String, u32)> = Mutex::new((String::new(), 0));
/// GET /glass-shot.jpg, which waits for a capture that still runs; or the picture taken ahead of an input (`panel=ahead-<id>`).
pub fn shot(which: &str) -> Answer {
    if !settings::screen_glass() {
        return refuse(404, "Screen glass off");
    }
    if let Some(id) = which.strip_prefix("ahead-") {
        let file = ahead(id);
        return if is_input(id) && std::path::Path::new(&file).exists() { Answer::File(file.into(), false) } else { refuse(404, "no picture") };
    }
    let t = now();
    // One that is still to begin counts too.
    while (*lock(&SHOT_AT) == 0 || CAPTURE.try_lock().is_err()) && now() - t < 2600. {
        sleep(8)
    }
    if unix_ms() - *lock(&SHOT_AT) < 8000 { Answer::File(SHOT.into(), false) } else { refuse(404, "no picture") }
}
