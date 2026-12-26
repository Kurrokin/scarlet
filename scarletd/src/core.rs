//! What is in front, whether the TV is on, and everything that follows from a change of either (the middle of tv/aurorad.js).
//! The state stands behind one lock. It is never held while the TV is asked something, and never while the panel's lock is taken.
use crate::{base::{after, lock, now, spawn}, boot, connect, home, http::Bell, idle::is_input, log, luna, panel, picture, places::{self, Places, PC_PLAYER, PLAYER, SCARLET}, saver, settings, small, store::{self, list}, tube, tvguard, wallpapers, wifi};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Mutex, MutexGuard};

/// The old overlay: it still draws the screensaver over other apps, and is the way out when the panel does not come.
pub const OVERLAY: &str = "com.aurora.cc";
pub const LAUNCHER: &str = "com.aurora.launcher";
pub const LG_HOME: &str = "com.webos.app.home";
pub const LG_SAVER: &str = "com.webos.app.screensaver";
pub const FRONT_URI: &str = "luna://com.webos.applicationManager/getForegroundAppInfo";
pub const POWER_URI: &str = "luna://com.webos.service.tvpower/power/getPowerState";
pub const MEDIA_URI: &str = "luna://com.webos.media/getForegroundAppInfo";

pub struct Keys {
    pub bell: Bell,
    pub home_only: bool,
    pub saver: bool,
    pub recents: bool,
}
#[derive(Clone)]
pub struct Saver {
    pub app: String,
    pub token: String,
    pub since: f64,
    pub confirmed: bool,
    /// Started by itself: what was in front, and the count of button presses then.
    pub guard: Option<(String, u64)>,
}
#[derive(Clone)]
pub struct Film {
    pub expires: f64,
    pub arrived: bool,
}
#[derive(Default)]
pub struct Core {
    /// The window in front, the overlay too; `under` is what lies below that.
    pub front: String,
    pub under: String,
    pub front_seen: f64,
    pub fronts: u64,
    pub power: String,
    pub conn: Value,
    pub net: String,
    pub address: String,
    pub recent: Vec<String>,
    pub places: Places,

    pub last_input: f64,
    pub last_press: f64,
    pub last_pointer: f64,
    pub presses: u64,
    pub moves: u64,
    pub user: u64,

    pub saver: Option<Saver>,
    pub saver_starting: bool,
    pub saver_failed: String,
    pub overlay: bool,

    pub keys: Option<Keys>,
    pub answered: f64,
    pub late: Vec<(u64, String, mpsc::Sender<bool>)>,
    pub scarlet_seen: f64,
    /// Scarlet's own player is open.
    pub video: bool,
    pub home_due: f64,
    pub page_due: Option<(String, f64)>,
    pub trial: Option<(f64, u64, bool)>,
    pub misses: u32,

    pub film: Option<Film>,
    pub guard: Option<(f64, u64, u32)>,
    pub empty_turn: u64,
    /// watched.cx was opened in the browser; whether it came in front since.
    pub trip: Option<bool>,
    pub off: bool,
}
static CORE: Mutex<Option<Core>> = Mutex::new(None);
pub struct Held(MutexGuard<'static, Option<Core>>);
impl std::ops::Deref for Held {
    type Target = Core;
    fn deref(&self) -> &Core {
        self.0.as_ref().unwrap()
    }
}
impl std::ops::DerefMut for Held {
    fn deref_mut(&mut self) -> &mut Core {
        self.0.as_mut().unwrap()
    }
}
pub fn core() -> Held {
    let mut c = lock(&CORE);
    c.get_or_insert_with(|| Core { front_seen: f64::MIN, last_pointer: f64::MIN, answered: f64::MIN, scarlet_seen: -1., home_due: f64::MIN, ..Core::default() });
    Held(c)
}
pub fn front() -> String {
    core().front.clone()
}
pub fn connection() -> Value {
    core().conn.clone()
}
pub fn address() -> String {
    core().address.clone()
}
pub fn awake() -> bool {
    core().power == "Active"
}
fn is_dark(power: &str) -> bool {
    power.eq_ignore_ascii_case("screen off")
}
pub fn dark() -> bool {
    is_dark(&core().power)
}
/// On, dark, or in LG's screen saver: the network has to work.
pub fn up() -> bool {
    let c = core();
    c.power == "Active" || is_dark(&c.power) || c.power.eq_ignore_ascii_case("screen saver")
}
/// After a systemd reload LG's lsm-ready.service stops and starts the web engine. Without the viewer's wish that waits until Scarlet or an
/// input is in front: any other app can be a web app, and would end with it.
pub fn web_free() -> bool {
    let here = { let c = core(); c.front == SCARLET || is_input(&c.front) };
    here && !web_waits()
}
/// A web app is open, in front or paused behind: a systemd reload would end it. Without an answer one may be.
pub fn web_waits() -> bool {
    let r = luna::call_for("luna://com.webos.applicationManager/running", json!({}), 3000);
    !r["running"].is_array() || is_open(list(&r["running"]))
}
fn is_open(running: &[Value]) -> bool {
    running.iter().any(|a| a["appType"] == "web" && ![OVERLAY, LAUNCHER, LG_HOME].iter().any(|own| a["id"] == *own))
}
#[cfg(test)]
#[test]
fn a_paused_web_app_waits() {
    let app = |id: &str, kind: &str| json!({"id":id,"appType":kind});
    assert!(!is_open(&[app("netflix", "native_mvpd"), app("com.webos.app.hdmi3", "native"), app(OVERLAY, "web")]) && !is_open(&[]));
    assert!(is_open(&[app(SCARLET, "native"), app(tube::APP, "web")]));
}
pub fn is_home(id: &str) -> bool {
    id == SCARLET || id == LAUNCHER
}
/// Where the panel is not wanted: Scarlet has its own, and nothing lies over a screensaver.
pub fn no_panel_here() -> bool {
    let c = core();
    c.front.is_empty() || is_home(&c.front) || c.saver.is_some() || c.overlay || c.front == OVERLAY || c.front == "com.aurora.scarlet.panel"
}
pub struct Memory {
    pub available: i64,
    pub swap: i64,
}
impl Memory {
    fn short(&self) -> bool {
        self.available >= 0 && (self.available < 150 || self.available < 250 && (0..64).contains(&self.swap))
    }
    fn critical(&self) -> bool {
        self.available >= 0 && (self.available < 90 || self.available < 180 && (0..32).contains(&self.swap))
    }
}
/// In MB, -1 when it cannot be read.
pub fn memory() -> Memory {
    let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let get = |name: &str| t.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<i64>().ok()).map_or(-1, |k| k / 1024);
    Memory { available: get("MemAvailable:"), swap: get("SwapFree:") }
}
/// None: the TV did not answer.
pub fn running() -> Option<Vec<String>> {
    let r = luna::call_for("luna://com.webos.applicationManager/running", json!({}), 3000);
    let all: Vec<String> = list(&r["running"]).iter().filter_map(|a| a["id"].as_str()).map(str::to_owned).collect();
    (!all.is_empty()).then_some(all)
}
pub fn runs(id: &str) -> bool {
    running().is_some_and(|r| r.iter().any(|a| a == id))
}
pub fn close(id: &str, why: &str) -> bool {
    let r = luna::call_for("luna://com.webos.applicationManager/closeByAppId", json!({"id":id}), 4000);
    let ok = r["returnValue"] != false;
    log!("closed {id} ({why}): {}", if ok { "ok".into() } else { format!("refused {}", luna::why(&r)) });
    ok
}
/// Asks what is in front now. None: the TV did not answer.
pub fn read_front() -> Option<String> {
    let before = core().fronts;
    let r = luna::call_for(FRONT_URI, json!({}), 3000);
    let id = r["appId"].as_str().filter(|_| luna::done(&r))?;
    if core().fronts == before {
        front_is(id)
    }
    Some(front())
}

/* ------------------------------------------------------------ the viewer did something */
/// `key`: a button that ends the screensaver. `pointer`: only the pointer moved, which is no choice of the viewer's.
pub fn activity(key: bool, pointer: bool) {
    let mut c = core();
    let t = now();
    c.last_input = t;
    c.moves += 1;
    if pointer {
        c.last_pointer = t;
        return;
    }
    c.last_press = t;
    c.presses += 1;
    c.user += 1;
    if !key {
        return;
    }
    c.saver_failed.clear();
    if c.saver.as_ref().is_some_and(|s| (s.app == c.front || s.app == OVERLAY) && t - s.since >= 350.) {
        drop(c);
        spawn(|| drop(saver::stop()))
    }
}
/// The wait for the screensaver begins again.
pub fn restart_idle() {
    let mut c = core();
    c.last_input = now();
    c.last_press = c.last_input;
    c.presses += 1;
    c.moves += 1
}

/* ------------------------------------------------------------ in front */
const NOT_RECENT: [&str; 4] = ["org.webosbrew.inputhook", "com.aurora.tvplayer", OVERLAY, LG_HOME];
impl Core {
    pub fn note_recent(&mut self, app: &str) {
        let id = self.places.recent_id(app);
        if id.is_empty() || self.recent.first() == Some(&id) || is_home(&id) || id == PLAYER || NOT_RECENT.contains(&id.as_str()) || id.contains("screensaver") {
            return;
        }
        self.recent.retain(|r| *r != id);
        self.recent.insert(0, id);
        self.recent.truncate(10);
        self.keep_recent()
    }
    fn keep_recent(&self) {
        let all = json!(self.recent);
        spawn(move || store::remember("recent", all))
    }
    pub fn forget_recent(&mut self, ids: &[String]) {
        self.recent.retain(|r| !ids.contains(r));
        self.keep_recent()
    }
}
/// The TV says what is in front.
pub fn front_is(id: &str) {
    panel::change(id);
    if id != "com.aurora.scarlet.panel" && id != front() {
        crate::signal::front(id)
    }
    let mut c = core();
    c.front_seen = now();
    if id == "com.aurora.scarlet.panel" || id == c.front {
        return;
    }
    let before = std::mem::replace(&mut c.front, id.into());
    let overlay = id == OVERLAY;
    let named = |s: &str| if s.is_empty() { "-".to_owned() } else { s.to_owned() };
    log!("front: {} -> {}", named(&before), named(id));
    const SPORTS: [&str; 3] = ["com.webos.app.sportsteamsettings", "com.webos.app.sportsalarm", "com.webos.tas.sportsalarm"];
    if SPORTS.contains(&id) && store::config()["blockLgSports"] != false && crate::services::held("sportsalarm") {
        let id = id.to_owned();
        spawn(move || {
            close(&id, "LG Sports is blocked");
        })
    }
    // Scarlet's submenu that was left: Recently opened, and where Home goes back to.
    if before == SCARLET && !overlay && !c.places.menu(SCARLET).is_empty() {
        c.note_recent(SCARLET)
    }
    c.places.on_front(&before, id, overlay);
    if before == PC_PLAYER && id == SCARLET {
        home::tidy_player()
    }
    // Once the TV has settled on Home's own picture.
    if id == SCARLET && (before.is_empty() || is_input(&before)) {
        after(2500, || if front() == SCARLET && store::remembered("momentPictureOff") != true { small::steady::keep() });
    }
    if !overlay {
        crate::picture::follow_eco()
    }
    if id == tube::APP { tube::start() } else if !overlay { tube::stop() }
    home::trip_front(&mut c, &before, id);
    tvguard::front(&c.under, id);
    home::player_left(&mut c, &before, id);
    home::watch_empty(&mut c, &before);
    let t = now();
    if !id.is_empty() && !overlay {
        if let Some(f) = c.film.as_mut() {
            if id == PC_PLAYER && t <= f.expires { f.arrived = true } else if id != PC_PLAYER || !f.arrived { c.film = None }
        }
    }
    c.fronts += 1;
    c.last_input = t;
    c.last_press = t;
    c.presses += 1;
    c.moves += 1;
    if overlay {
        return;
    }
    let under = std::mem::replace(&mut c.under, id.into());
    if !id.is_empty() && id != c.saver_failed {
        c.saver_failed.clear()
    }
    // Another app came while the overlay shows the screensaver: it would stay black over it.
    if let Some(s) = &c.saver {
        if s.app == OVERLAY && before != OVERLAY && id != under {
            spawn(|| drop(saver::stop()))
        } else if before == OVERLAY || id != under {
            c.saver = None
        }
    }
    crate::keys::held_through(&under, id);
    if id == LG_SAVER && store::config()["lgScreensaver"] != true {
        log!("closing LG screensaver over {}", named(&under));
        spawn(|| drop(luna::call("luna://com.webos.applicationManager/closeByAppId", json!({"id":LG_SAVER}))));
        return;
    }
    if id != under {
        c.note_recent(id)
    }
    let user = c.user;
    if is_input(id) {
        if let Some(g) = c.guard.as_mut().filter(|g| t < g.0 && g.1 == user && g.2 > 0) {
            g.2 -= 1;
            log!("an input took the screen right after power-on ({id}): Home again");
            spawn(|| drop(home::open(false)))
        }
    }
    drop(c);
    panel::prepare_later();
    if id != SCARLET {
        crate::apps::catch_up()
    }
    if is_input(id) {
        saver::take_ahead(id)
    }
}

/* ------------------------------------------------------------ Scarlet's questions for its next button */
fn deliver(c: &mut Core, key: &str, more: Value) -> bool {
    let fits = c.keys.as_ref().is_some_and(|k| !(key == "recents" && !k.recents) && !(matches!(key, "fireworks" | "stopFireworks") && !k.saver) && !(k.home_only && !key.is_empty() && key != "home"));
    if !fits {
        return false;
    }
    let k = c.keys.take().unwrap();
    let mut v = json!({ "key": key });
    if let Some(m) = more.as_object() {
        v.as_object_mut().unwrap().extend(m.clone())
    }
    // The wallpaper on screen rides along: Home follows a change without asking for it.
    v["wallpaper"] = wallpapers::current()["id"].clone();
    c.answered = now();
    k.bell.say(v)
}
pub fn scarlet_key(key: &str, more: Value) -> bool {
    let mut c = core();
    c.front == SCARLET && !c.overlay && deliver(&mut c, key, more)
}
/// Also to a question that is open although another app is in front.
pub fn deliver_any(key: &str, more: Value) -> bool {
    deliver(&mut core(), key, more)
}
/// A button for Scarlet. It asks for the next one after each answer: a press in between waits for that question.
pub fn scarlet_press(key: &str) -> bool {
    if scarlet_key(key, Value::Null) {
        return true;
    }
    static NEXT: Mutex<u64> = Mutex::new(0);
    let (rx, id) = {
        let mut c = core();
        if c.front != SCARLET || c.overlay || c.keys.is_some() || now() - c.answered > 1000. {
            return false;
        }
        let mut n = lock(&NEXT);
        *n += 1;
        let (tx, rx) = mpsc::channel();
        c.late.push((*n, key.into(), tx));
        (rx, *n)
    };
    rx.recv_timeout(std::time::Duration::from_millis(600)).unwrap_or_else(|_| {
        core().late.retain(|l| l.0 != id);
        // It may have been taken at this very moment.
        rx.try_recv().unwrap_or(false)
    })
}
/// GET /scarlet/keys: answers with the next button, or with none after 9 s.
pub fn wait_keys(r: &crate::http::Request, stream: &std::net::TcpStream) -> crate::http::Answer {
    let (page, saver) = (r.param("page"), r.param("saver"));
    let Some((bell, waiter)) = Bell::pair() else { return json!({"key":""}).into() };
    {
        let mut c = core();
        c.scarlet_seen = now();
        c.misses = 0;
        c.video = r.param("video") == "1";
        if !page.is_empty() {
            c.places.on_page(page)
        }
        if c.keys.is_some() {
            deliver(&mut c, "", Value::Null);
        }
        c.keys = Some(Keys { bell: bell.clone(), home_only: r.param("home") == "1", saver: !saver.is_empty(), recents: r.param("recents") == "1" });
        // Home brought a waiting Scarlet forward: it still shows the page it was left on. One that only just started is on Home already.
        let home = r.param("start") != "1" && now() - c.home_due < 4000.;
        c.home_due = f64::MIN;
        let due = c.page_due.take().filter(|d| now() - d.1 < 8000.);
        if let Some((page, _)) = due {
            deliver(&mut c, "page", json!({"page":page}));
        } else if home {
            deliver(&mut c, "home", Value::Null);
        } else if !saver.is_empty() && saver != "ready" && !c.saver.as_ref().is_some_and(|s| s.app == SCARLET && s.token == saver) {
            // A stop can come between two questions: never leave a black picture.
            deliver(&mut c, "stopFireworks", Value::Null);
        } else if !c.late.is_empty() {
            let (_, key, done) = c.late.remove(0);
            let took = c.front == SCARLET && !c.overlay && deliver(&mut c, &key, Value::Null);
            let _ = done.send(took);
        }
    }
    let (word, _) = waiter.wait(stream, 9000);
    let word = word.unwrap_or_else(|| {
        let mut c = core();
        if c.keys.as_ref().is_some_and(|k| k.bell.same(&bell)) {
            c.keys = None
        }
        c.answered = now();
        json!({"key":"","wallpaper":wallpapers::current()["id"]})
    });
    word.into()
}
/// Scarlet went out of sight, and says which of its pages that was: its last question can be 9 s old.
pub fn scarlet_left(page: &str) {
    let mut c = core();
    c.places.on_page(page);
    if c.front.is_empty() || c.front == SCARLET {
        return;
    }
    let front = c.front.clone();
    let overlay = front == OVERLAY;
    // In the list below what came in front of it.
    if !c.places.menu(SCARLET).is_empty() && !overlay {
        c.note_recent(SCARLET);
        c.note_recent(&front)
    }
    c.places.on_front(SCARLET, &front, overlay)
}

/* ------------------------------------------------------------ settings, sleep, the panel's first picture */
/// What a change of the settings brings with it.
pub fn settings_changed(change: &Value) {
    let change = change.clone();
    spawn(move || {
        if ["youtubeThumbs", "youtubeThumbsAll", "uiLight"].iter().any(|k| !change[*k].is_null()) {
            tube::update()
        }
        if change["btOpen"].is_boolean() {
            crate::bluetooth::open(settings::unless_off("btOpen"), false)
        }
        if change["mediaColours"].is_boolean() {
            crate::remote::refit()
        }
        if change["startOnLauncher"].is_boolean() {
            boot::arm()
        }
        if change["scarletHome"] == false {
            hand_over("Aurora is Home")
        }
    })
}
/// Aurora is Home again: its own service takes over. The supervisor (init.d/aurora) knows the number.
pub fn hand_over(why: &str) {
    log!("{why}: Aurora's service takes over");
    crate::base::sleep(300);
    leave(75)
}
pub fn leave(code: i32) -> ! {
    luna::quiet();
    panel::end("the service ends");
    std::process::exit(code)
}
/// What is known without asking the TV, so the panel's first picture is right.
pub fn panel_data() -> Value {
    let recent = core().recent.clone();
    let mut d = json!({"settings":settings::answer(),"features":connect::cached(),"pixel":small::pixel::status(),"bugs":crate::capture::status(),"recent":{"recent":places::shown(&recent)}});
    if let Some(s) = wifi::status(false) {
        d["status"] = s
    }
    if let Some(i) = crate::apps::known_inputs() {
        d["inputs"] = i
    }
    if let Some(s) = crate::signal::known() {
        d["signal"] = s
    }
    d
}
/// When the TV turns off, and the two timers for that.
static SLEEP: Mutex<(i64, u64, u64)> = Mutex::new((0, 0, 0));
pub fn sleep_info() -> Value {
    let at = lock(&SLEEP).0;
    let left = at - crate::base::unix_ms();
    json!({"minutesLeft":if at == 0 { 0 } else { ((left + 59_999) / 60_000).max(1) }})
}
pub fn set_sleep(minutes: f64) -> Value {
    {
        let mut s = lock(&SLEEP);
        crate::base::cancel(s.1);
        crate::base::cancel(s.2);
        *s = (0, 0, 0);
        if minutes > 0. {
            let ms = (minutes.min(1440.) * 60_000.) as u64;
            s.0 = crate::base::unix_ms() + ms as i64;
            if ms > 60_000 {
                s.1 = after(ms - 60_000, || picture::toast("Sleep timer: TV turns off in 1 minute", true))
            }
            s.2 = after(ms, || {
                lock(&SLEEP).0 = 0;
                log!("sleep timer expired");
                power_off("offTimer");
            });
            log!("sleep timer set: {minutes} min")
        }
    }
    sleep_info()
}
pub fn power_off(reason: &str) -> bool {
    if std::mem::replace(&mut core().off, true) {
        return true;
    }
    let mut r = Value::Null;
    for uri in ["com.webos.service.tvpower/power2/shutDown", "com.webos.service.tvpower/power/shutDown", "com.webos.service.power2/shutdown", "com.webos.service.power/shutdown"] {
        r = luna::call_for(&format!("luna://{uri}"), json!({"reason":reason}), 4500);
        if luna::done(&r) {
            break;
        }
    }
    if !luna::done(&r) {
        log!("TV power-off was refused: {}", luna::why(&r))
    }
    core().off = false;
    luna::done(&r)
}

/* ------------------------------------------------------------ memory */
const HEAVY: [&str; 9] = ["com.webos.app.browser", PC_PLAYER, "netflix", "amazon", "com.disney.disneyplus-prod", "com.apple.appletv", "youtube.leanback.v4", "airplay", PLAYER];
pub const BROWSER: &str = HEAVY[0];
pub fn heavy(id: &str) -> bool {
    HEAVY.contains(&id)
}
pub fn heavy_ones() -> &'static [&'static str] {
    &HEAVY
}
/* This TV restarts as a whole when it runs out of memory. When it runs short, heavy apps that are not in front are closed. Last resort,
   only for the browser in front: it is closed and Home opens with a note; no other app in front is ever closed. */
fn make_room(m: &Memory) {
    let Some(all) = running().filter(|_| memory().short()) else { return };
    let Some(front) = Some(front()).filter(|f| !f.is_empty()).or_else(read_front).filter(|f| !f.is_empty()) else { return };
    let has = |id: &str| all.iter().any(|a| a == id);
    let idle_overlay = || { let c = core(); !c.overlay && c.front != OVERLAY && c.saver.as_ref().is_none_or(|s| s.app != OVERLAY) };
    if has(OVERLAY) && idle_overlay() {
        close(OVERLAY, "release the hidden overlay under memory pressure");
        if !memory().short() {
            return;
        }
    }
    if !panel::active() {
        panel::end("memory short");
        if !memory().short() {
            return;
        }
    }
    for id in HEAVY.iter().filter(|id| has(id) && **id != front) {
        let now = { let c = core(); (c.front.clone(), c.under.clone()) };
        if now.0.is_empty() {
            return;
        }
        if now.0 == *id || now.1 == *id {
            continue;
        }
        close(id, &format!("memory short: {} MB available, {} MB swap free", m.available, m.swap));
        if !memory().short() {
            return;
        }
    }
    if front != BROWSER || !has(BROWSER) || !memory().critical() || read_front().as_deref() != Some(BROWSER) || !memory().critical() {
        return;
    }
    if close(BROWSER, "the TV was about to run out of memory") && matches!(self::front().as_str(), "" | BROWSER) {
        home::open(false);
        picture::toast("The web browser was closed: the TV was about to run out of memory.", true)
    }
}
fn watch_memory() {
    let (mut logged, mut acted) = (f64::MIN, f64::MIN);
    loop {
        let m = memory();
        if m.short() {
            if now() - logged >= 600_000. {
                logged = now();
                log!("memory low: {} MB available, {} MB swap free, in front: {}", m.available, m.swap, front())
            }
            if m.critical() || now() - acted >= 20_000. {
                acted = now();
                make_room(&m)
            }
        }
        let close = front() == BROWSER || (0..300).contains(&m.available);
        crate::base::sleep(if close { 500 } else { 2000 })
    }
}

/* ------------------------------------------------------------ start */
pub static LIVE_TV_BLOCKED: AtomicBool = AtomicBool::new(false);
pub fn start() {
    {
        let kept = store::remembered("recent");
        let mut c = core();
        for id in store::strings(&kept) {
            let id = c.places.recent_id(id);
            if !NOT_RECENT.contains(&id.as_str()) && !c.recent.contains(&id) {
                c.recent.push(id)
            }
        }
    }
    luna::subscribe(FRONT_URI, json!({}), || {}, |m| {
        if let Some(id) = m["appId"].as_str().filter(|_| m["returnValue"] != false) {
            front_is(id)
        }
    });
    // An overlay can be on screen while the TV still names the input under it.
    luna::subscribe("luna://com.webos.applicationManager/getAppLifeStatus", json!({}), || {}, |m| {
        if m["appId"] != OVERLAY {
            return;
        }
        let s = m["status"].as_str().unwrap_or("").to_lowercase();
        if s == "foreground" {
            core().overlay = true
        } else if matches!(s.as_str(), "background" | "preloaded") || ["stop", "clos", "killed"].iter().any(|w| s.starts_with(w)) {
            core().overlay = false
        }
    });
    luna::subscribe("luna://com.webos.service.connectionmanager/getStatus", json!({}), || {}, |m| {
        if m["returnValue"] == false || !m["wifi"].is_object() {
            return;
        }
        let (wifi, wired) = (&m["wifi"], &m["wired"]);
        let ip = |v: &Value| if v["state"] == "connected" { v["ipAddress"].as_str().unwrap_or("").to_owned() } else { String::new() };
        let word = |v: &Value| v["state"].as_str().unwrap_or("?").to_owned();
        let channel = wifi["connectedChannel"].as_i64().filter(|c| *c > 0).map_or(String::new(), |c| format!(" ch {c}"));
        let net = format!("wifi {} {}{channel}, wired {}, internet {}", word(wifi), ip(wifi), word(wired), match m["isInternetConnectionAvailable"].as_bool() { Some(true) => "yes", Some(false) => "no", None => "?" });
        let address = Some(ip(wired)).filter(|a| !a.is_empty()).unwrap_or_else(|| ip(wifi));
        let mut c = core();
        c.address = address;
        c.conn = m;
        if c.net != net {
            log!("network: {net}");
            c.net = net
        }
    });
    crate::apps::watch_inputs();
    crate::signal::watch();
    spawn(|| {
        crate::base::sleep(2000);
        watch_memory()
    });
    if store::config()["blockLiveTv"] != false {
        spawn(|| {
            crate::base::sleep(2000);
            loop {
                if !LIVE_TV_BLOCKED.load(Ordering::Relaxed) && awake() {
                    let ok = boot::block_live_tv();
                    if ok {
                        log!("Live TV blocked by SAM");
                        LIVE_TV_BLOCKED.store(true, Ordering::Relaxed);
                        crate::privacy::tuner(true)
                    }
                }
                crate::base::sleep(30_000)
            }
        })
    } else {
        spawn(|| {
            boot::release_live_tv();
            crate::privacy::tuner(false)
        })
    }
}
