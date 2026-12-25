//! Opening apps, Home, Recently opened, and the way back from the PC player (parts of tv/aurorad.js).
use crate::{base::{after, cancel, lock, now, sleep, spawn, unix_ms}, core::{self, core, Core, Film, LAUNCHER, OVERLAY, POWER_URI}, idle::is_input, keys, log, luna, panel, picture, places::{self, PC_PLAYER, PLAYER, SCARLET}, saver, settings, store::{self, list}, tvguard};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex};

pub fn no(why: &str) -> Value {
    json!({"returnValue":false,"errorText":why})
}
/* webOS can hand a running app its previous launch parameters again when the next launch has none. The overlay and the PC player act on
   each launch once: it carries its time. A launch of the PC player without a title says so, or it would start the last film again. */
pub fn launch(id: &str, params: Value, ms: u64) -> Value {
    if id == "com.webos.app.livetv" && store::config()["blockLiveTv"] != false {
        return no("Live TV is blocked");
    }
    let mut p = if params.is_object() { params } else { json!({}) };
    if id == PC_PLAYER && p["plex"].is_null() {
        p["aurora"]["resume"] = json!(true)
    }
    if matches!(id, OVERLAY | PC_PLAYER | LAUNCHER) {
        static LAST: Mutex<i64> = Mutex::new(0);
        let mut last = lock(&LAST);
        let t = unix_ms();
        *last = if *last > t + 1000 { t } else { t.max(*last + 1) };
        p["_t"] = json!(*last);
        if id == OVERLAY && (p["inputs"] == true || p["controlCenter"] == true) {
            p["screenGlass"] = json!(Some(settings::text("screenGlass")).filter(|s| !s.is_empty()).unwrap_or_else(|| "30".into()))
        }
    }
    luna::call_for("luna://com.webos.applicationManager/launch", json!({"id":id,"params":p}), ms)
}

/* ------------------------------------------------------------ Home */
/// `pressed`: the viewer pressed Home. Whatever else opens it (power-on, an empty screen) means Home itself.
pub fn open(pressed: bool) -> Value {
    if core::scarlet_press("home") {
        return json!({"returnValue":true});
    }
    // "Home goes back to where you were": the submenu, or the title that waits in its player.
    if pressed && settings::on("homeReturns") {
        let running = core::running().unwrap_or_default();
        let back = { let c = core(); c.places.back(&c.front, &running, settings::unless_off("keepPlaces")) };
        if !back.is_empty() {
            let r = if back == PC_PLAYER { resume_film() } else { launch(&back, if back == PLAYER { json!({"resume":true}) } else { json!({}) }, 1800) };
            if luna::done(&r) {
                core().places.forget();
                if back == SCARLET {
                    watch_start(false)
                }
                return r;
            }
        }
    }
    // A new Scarlet is going in at this moment: Home waits for it instead of opening what stands in for it.
    for _ in 0..100 {
        if !coming() {
            break;
        }
        sleep(200)
    }
    // A question still open from before it was left takes the answer now: Home is then its first picture.
    if !core::deliver_any("home", Value::Null) {
        core().home_due = now()
    }
    let r = launch(SCARLET, json!({}), 1800);
    if luna::done(&r) {
        watch_start(false);
        return r;
    }
    spare(1800)
}
/// What stands in for a Scarlet that does not open: Aurora, or LG's Home on a TV where Aurora is gone (first.rs).
fn spare(ms: u64) -> Value {
    let id = if crate::apps::there(LAUNCHER) { LAUNCHER } else { core::LG_HOME };
    launch(id, json!({"home":true}), ms)
}
/// The Home button. A second press while the first is on its way waits for that.
pub fn pressed() -> Value {
    static ONE: Mutex<Option<Value>> = Mutex::new(None);
    let Ok(mut one) = ONE.try_lock() else { return lock(&ONE).clone().unwrap_or_default() };
    panel::stop();
    core::activity(true, false);
    let t = now();
    look_for_film();
    picture::screen_on();
    let r = open(true);
    log!("Home request {} {:.0}ms", if luna::done(&r) { "accepted" } else { "failed" }, now() - t);
    *one = Some(r.clone());
    r
}
static RESTARTING: AtomicBool = AtomicBool::new(false);
struct Restarted;
impl Drop for Restarted {
    fn drop(&mut self) {
        RESTARTING.store(false, Ordering::SeqCst)
    }
}
/// Scarlet is on its way, a new one or the same again: the empty screen meanwhile is no reason to open something else.
fn coming() -> bool {
    RESTARTING.load(Ordering::SeqCst) || crate::apps::INSTALLING.load(Ordering::SeqCst)
}
/// "Restart Scarlet" (Quick Settings, Launcher settings, or a button of the remote): the app and the panel over other apps end and start again.
/// The input or app in front stays there; then only the next Home is a fresh one. A Scarlet that hangs is ended by force.
pub fn restart() -> Value {
    if crate::apps::INSTALLING.load(Ordering::SeqCst) || RESTARTING.swap(true, Ordering::SeqCst) {
        return json!({"ok":false});
    }
    let done = Restarted;
    spawn(move || {
        let _done = done;
        // The panel itself can be what was pressed: it leaves the picture first.
        panel::stop();
        sleep(250);
        let here = { let c = core(); c.front == SCARLET || c.front.is_empty() };
        log!("Scarlet starts again{}", if here { "" } else { ", behind what is in front" });
        panel::end("Scarlet starts again");
        core::close(SCARLET, "it starts again");
        for n in 0..30 {
            if !core::runs(SCARLET) {
                break;
            }
            if n == 15 {
                end_scarlet()
            }
            sleep(200)
        }
        if here {
            // It begins on Home, whatever page the old one showed.
            core().places.on_page("home");
            let since = now();
            if luna::done(&launch(SCARLET, json!({}), 5000)) {
                watch_start(false);
                // Its first question is the proof: the front can still be the old one.
                for _ in 0..40 {
                    if core().scarlet_seen > since {
                        break;
                    }
                    sleep(200)
                }
            } else {
                spare(1800);
            }
        }
        // Also one that was given up after it did not come twice.
        panel::again();
        panel::prepare_later()
    });
    json!({"ok":true})
}
/// webOS asked it to close and it did not.
fn end_scarlet() {
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        if std::fs::read_link(entry.path().join("exe")).is_ok_and(|p| p.ends_with("usr/palm/applications/com.aurora.scarlet/scarlet")) && unsafe { libc::kill(pid, libc::SIGKILL) } == 0 {
            log!("Scarlet did not close: ended")
        }
    }
}
/* Scarlet proves that it runs by asking for its keys. When it has not asked 15 s after it was opened, it crashed or hangs: Aurora opens
   instead. Right after the switch, or the second time in a row, Aurora also becomes Home again. */
pub fn watch_start(chosen: bool) {
    let since = {
        let mut c = core();
        let user = c.user;
        // Home pressed again on a screen that stays black is still the same start.
        if c.trial.is_some_and(|t| c.scarlet_seen < t.0) {
            let t = c.trial.as_mut().unwrap();
            (t.1, t.2) = (user, t.2 || chosen);
            return;
        }
        let since = now();
        c.trial = Some((since, user, chosen));
        since
    };
    after(15_000, move || {
        let (front, chosen) = {
            let mut c = core();
            let Some((_, user, chosen)) = c.trial.filter(|t| t.0 == since) else { return };
            c.trial = None;
            // Without a press the viewer did not choose what is there: webOS can show the input under an app that ended.
            let elsewhere = !c.front.is_empty() && !core::is_home(&c.front) && c.user != user;
            if c.scarlet_seen >= since || c.off || c.power != "Active" || elsewhere {
                return;
            }
            (c.front.clone(), chosen)
        };
        // Behind another app Scarlet does not ask: it runs, and the viewer opened that app. No answer ends nothing.
        if !front.is_empty() && !core::is_home(&front) && core::running().is_none_or(|r| r.iter().any(|a| a == SCARLET)) {
            return;
        }
        let undo = chosen || { let mut c = core(); c.misses += 1; c.misses >= 2 };
        // Without Aurora there is nothing to go back to: Scarlet stays Home and is tried again.
        let undo = undo && crate::apps::there(LAUNCHER);
        log!("Scarlet did not start: the other Home {}", if undo { "is Home again" } else { "opens this time" });
        let user = core().user;
        core::close(SCARLET, "it did not start");
        // Closing can take seconds: the viewer may have opened something else by now.
        let elsewhere = { let c = core(); c.user != user && !c.front.is_empty() && !core::is_home(&c.front) };
        if !elsewhere && core::front() != LAUNCHER {
            spare(1800);
        }
        if !elsewhere {
            picture::toast(if undo { "Scarlet did not start. Aurora is Home again" } else { "Scarlet did not start. Press Home to try again" }, true)
        }
        if undo {
            settings::save(&json!({"scarletHome":false}))
        }
    });
}
/// A submenu chosen in Recently opened over another app.
fn open_page(page: &str) -> Value {
    if !places::PAGES.contains(&page) {
        return no("Unknown page");
    }
    if core().under == tvguard::APP {
        tvguard::keep_position()
    }
    look_for_film();
    if !core::deliver_any("page", json!({"page":page})) {
        core().page_due = Some((page.into(), now()))
    }
    launch(SCARLET, json!({}), 5000)
}
/// POST /launch.
pub fn chosen(b: &Value) -> (u16, Value) {
    let Some(id) = b["id"].as_str().filter(|i| !i.is_empty()) else { return (400, json!({"error":"expected {id}"})) };
    core::activity(true, false);
    look_for_film();
    let params = &b["params"];
    // PC in Recently opened: back into the film that waits.
    if id == "menu:plex" && film_waits() {
        return (200, resume_film());
    }
    if let Some(page) = id.strip_prefix("menu:") {
        return (200, open_page(page));
    }
    let r = match id {
        tvguard::APP => return tvguard::open(params),
        PLAYER => {
            let Some(kind) = params["catalog"].as_str().filter(|k| matches!(*k, "tv" | "anime")) else { return (400, json!({"error":"Invalid title"})) };
            core().places.on_play(kind);
            launch(id, params.clone(), 5000)
        }
        // The web player ends by itself too: never over what the viewer opened meanwhile.
        SCARLET if b["leaving"] == true => {
            let front = core::read_front().unwrap_or_else(core::front);
            if !front.is_empty() && ![PLAYER, SCARLET, OVERLAY].contains(&front.as_str()) {
                no("The player is no longer in front")
            } else {
                launch(id, params.clone(), 5000)
            }
        }
        PC_PLAYER if b["returnToPc"] == true => film(params),
        // Its settings, which only it has.
        PC_PLAYER if params["aurora"]["settings"] == true => {
            OPEN.store(false, Ordering::SeqCst);
            let mine = keep_player();
            core().film = None;
            let r = launch(id, params.clone(), 5000);
            if luna::done(&r) {
                spawn(move || watch_settings(mine))
            }
            r
        }
        // The app is there to play: back into the film that waits in it, else Scarlet's own PC page opens.
        PC_PLAYER if core::runs(PC_PLAYER) => resume_film(),
        PC_PLAYER => open_page("plex"),
        core::BROWSER if params["target"].as_str().is_some_and(|t| t.starts_with("https://watched.cx/")) => trip(params),
        // LG's AirPlay page opens through its service only.
        "airplay" => luna::call("luna://airplay.service/showAirplayPage", json!({})),
        _ => launch(id, params.clone(), 5000),
    };
    (200, r)
}

/* watched.cx in LG's browser once held 950 MB, and this TV restarts as a whole when it runs out. So the page starts in a fresh browser, after
   the heavy apps in the background are closed, and the browser goes once the viewer is back. */
fn trip(params: &Value) -> Value {
    let running = core::running().unwrap_or_default();
    let front = core::front();
    for id in core::heavy_ones().iter().filter(|id| **id != front && running.iter().any(|r| r == *id)) {
        core::close(id, if *id == core::BROWSER { "a fresh page for watched.cx" } else { "room for the browser on watched.cx" });
    }
    if front != core::BROWSER && running.iter().any(|r| r == core::BROWSER) {
        sleep(700)
    }
    core().trip = Some(false);
    let m = core::memory();
    log!("watched.cx in the browser | {} MB available, {} MB swap free", m.available, m.swap);
    launch(core::BROWSER, json!({"target":params["target"]}), 5000)
}
pub fn trip_front(c: &mut Core, before: &str, id: &str) {
    if c.trip.is_none() {
        return;
    }
    if id == core::BROWSER {
        c.trip = Some(true)
    } else if c.trip == Some(true) && before == core::BROWSER && id != OVERLAY {
        c.trip = None;
        after(3000, || if core::front() != core::BROWSER {
            core::close(core::BROWSER, "back from watched.cx");
        });
    }
}

/* ------------------------------------------------------------ the PC player */
static TIDY: AtomicU64 = AtomicU64::new(0);
/// It was left for one of Scarlet's pages without a film in it: it is closed, which gives its memory back. A paused film stays.
pub fn tidy_player() {
    let free = |id: u64| TIDY.load(Ordering::SeqCst) == id && { let c = core(); c.front == SCARLET && c.film.is_none() };
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mine = NEXT.fetch_add(1, Ordering::SeqCst);
    TIDY.store(mine, Ordering::SeqCst);
    after(2500, move || {
        if film_waits() {
            return log!("PC player: kept, a film is open in it");
        }
        if free(mine) && film_open() == Some(false) && core::runs(PC_PLAYER) && free(mine) {
            core::close(PC_PLAYER, "no film in it");
        }
    });
}
/// A film was open as the viewer left the player. It gives its video back 0.3 s after another app is in front, and opens it
/// again where it was when it returns: afterwards the TV knows of none.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The film that was started last, by its key in Plex.
static LAST: Mutex<String> = Mutex::new(String::new());
fn film_waits() -> bool {
    OPEN.load(Ordering::SeqCst) && core::runs(PC_PLAYER)
}
fn look_for_film() {
    let (here, film) = { let c = core(); (c.front == PC_PLAYER, c.film.as_ref().is_some_and(|f| f.arrived)) };
    if !here {
        return;
    }
    let asked = now();
    spawn(move || match film_open() {
        // The video is given back by then: this "no" says nothing. What was known before counts.
        Some(false) if now() - asked > 300. && core::front() != PC_PLAYER => if film { OPEN.store(true, Ordering::SeqCst) },
        // Without an answer it counts as open: a film is never closed by mistake.
        open => OPEN.store(open != Some(false), Ordering::SeqCst),
    })
}
/// Counts up with everything that opens the player: a watch over what was open in it before ends.
static WATCH: AtomicU64 = AtomicU64::new(0);
fn keep_player() -> u64 {
    TIDY.store(0, Ordering::SeqCst);
    WATCH.fetch_add(1, Ordering::SeqCst) + 1
}
/// Scarlet with its PC page, whichever page it was left on.
fn to_pc_page() -> Value {
    if !core::deliver_any("page", json!({"page":"plex"})) {
        core().page_due = Some(("plex".into(), now()))
    }
    launch(SCARLET, json!({}), 5000)
}
/// Back into the film that waits in the player. An older player does not go back to Scarlet by itself once it was opened like this, and would
/// show its own Home after the film: the PC page opens instead, also when no film is in it.
fn resume_film() -> Value {
    let mine = keep_player();
    // The player keeps its way home: it quits after the film, as after one that was just started.
    {
        let mut c = core();
        // Already in front: no change of the front will say that it arrived.
        let arrived = c.front == PC_PLAYER;
        c.film = Some(Film { expires: now() + 20_000., arrived })
    }
    let r = launch(PC_PLAYER, json!({}), 5000);
    if luna::done(&r) {
        spawn(move || watch_film(mine))
    } else if core::front() != PC_PLAYER {
        core().film = None
    }
    r
}
fn watch_film(mine: u64) {
    let (begin, mut there, mut patience, mut none, mut asked) = (now(), false, 5000., None, f64::MIN);
    loop {
        sleep(500);
        let front = core::front();
        if WATCH.load(Ordering::SeqCst) != mine {
            return;
        }
        if front == OVERLAY || front.is_empty() {
            // The screensaver or Recently opened lies over it: the player gives its video back, and opens it again afterwards.
            (patience, none) = (5000., None);
            continue;
        }
        if front != PC_PLAYER {
            if there || now() - begin > 6000. {
                return;
            }
            continue;
        }
        there = true;
        // While it plays the TV tells by itself when that ends (saver.rs): asked only now and then, not twice a second for a whole film.
        if saver::running() && now() - asked < 5000. {
            continue;
        }
        asked = now();
        match film_open() {
            // The next episode follows behind a moment of black.
            Some(true) => (patience, none) = (2500., None),
            Some(false) if now() - *none.get_or_insert_with(now) >= patience => return leave_player(true),
            _ => {}
        }
    }
}
/// What the player shows, from the line it writes each second: "loop=61 route=home overlay=settings fps=0 …". A film with nothing over it
/// has "overlay=none".
#[derive(Debug, PartialEq)]
enum Shows {
    Page,
    Home,
    Film,
    /// Choosing a profile, signing in: the viewer is busy there.
    Other,
}
fn shows(log: &str) -> Option<Shows> {
    let line = log.lines().rev().find(|l| l.starts_with("loop=") && l.contains(" fps="))?;
    let has = |word: &str| line.contains(word);
    Some(if has(" overlay=") && !has(" overlay=none ") {
        Shows::Page
    } else if has(" route=home ") {
        Shows::Home
    } else if has(" route=player ") {
        Shows::Film
    } else {
        Shows::Other
    })
}
fn player_log() -> String {
    use std::io::{Read, Seek, SeekFrom};
    let mut text = vec![];
    if let Ok(mut f) = std::fs::File::open("/tmp/com.aurora.pcplayer/plxnative-events.log") {
        let _ = f.seek(SeekFrom::End(-4096)).or_else(|_| f.seek(SeekFrom::Start(0)));
        let _ = f.take(4096).read_to_end(&mut text);
    }
    String::from_utf8_lossy(&text).into_owned()
}
/// The player's settings, opened from Scarlet: BACK out of them would lead to the player's own Home. The PC page comes instead, or the film
/// that waited under them.
fn watch_settings(mine: u64) {
    let (begin, mut open) = (now(), false);
    loop {
        sleep(250);
        let front = core::front();
        if WATCH.load(Ordering::SeqCst) != mine || !open && now() - begin > 20_000. {
            return;
        }
        if front != PC_PLAYER {
            if open && front != OVERLAY && !front.is_empty() {
                return;
            }
            continue;
        }
        match shows(&player_log()) {
            Some(Shows::Page) => open = true,
            Some(Shows::Home) if open => return leave_player(true),
            Some(Shows::Film) if open => return watch_film(mine),
            _ => {}
        }
    }
}
const NOT_NOW: &str = "PC title launch is unavailable";
/// Opens a film. It always starts in a fresh player: one that still runs keeps what was open in it, and the film would wait behind that.
fn film(params: &Value) -> Value {
    let key = &params["plex"]["ratingKey"];
    let key = key.as_str().map_or_else(|| key.to_string(), str::to_owned);
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) || core::read_front().is_none_or(|f| !core::is_home(&f)) {
        return no(NOT_NOW);
    }
    // The film that waits in the player goes on where it was left. With episodes after it the player may have gone on to another one.
    let alone = list(&params["aurora"]["next"]).is_empty();
    let same = alone && *lock(&LAST) == key;
    if same && params["plex"]["action"] != "open" && film_waits() {
        return resume_film();
    }
    *lock(&LAST) = if alone { key } else { String::new() };
    OPEN.store(false, Ordering::SeqCst);
    keep_player();
    let expires = now() + 20_000.;
    core().film = Some(Film { expires, arrived: false });
    let mine = || core().film.as_ref().is_some_and(|f| f.expires == expires);
    if core::runs(PC_PLAYER) {
        core::close(PC_PLAYER, "a new film");
        for _ in 0..12 {
            if !core::runs(PC_PLAYER) {
                break;
            }
            sleep(150)
        }
        if !mine() || core::read_front().is_some_and(|f| !core::is_home(&f)) {
            if mine() {
                core().film = None
            }
            return no(NOT_NOW);
        }
    }
    let r = launch(PC_PLAYER, params.clone(), 5000);
    if !luna::done(&r) && mine() {
        core().film = None
    }
    r
}
/// Whether a film is open in the PC player: playing, paused or loading. None: the TV did not answer.
fn film_open() -> Option<bool> {
    let ask = |m: &str| luna::call_for(&format!("luna://com.webos.media/{m}"), json!({}), 1500);
    let (media, pipes) = std::thread::scope(|s| {
        let p = s.spawn(|| ask("getActivePipelines"));
        (ask("getForegroundAppInfo"), p.join().unwrap_or_default())
    });
    let pipes = if pipes.is_array() { Some(&pipes) } else { Some(&pipes["pipelines"]).filter(|p| p.is_array()) };
    if pipes.is_none() && !media["foregroundAppInfo"].is_array() {
        return None;
    }
    let shown = list(&media["foregroundAppInfo"]).iter().any(|i| {
        let s = ["playState", "playbackState", "mediaState", "state"].iter().find_map(|k| i[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("").to_lowercase();
        i["appId"].as_str().is_none_or(|a| a.is_empty() || a == PC_PLAYER) && matches!(s.strip_prefix("playstate_").unwrap_or(&s),
            "play" | "playing" | "pause" | "paused" | "pauses" | "buffering" | "seeking" | "loading" | "loaded" | "preroll" | "starting")
    });
    Some(shown || list(pipes.unwrap_or(&Value::Null)).iter().any(|i| i["currentAppId"] == PC_PLAYER && i["type"] != "avconnector"
        && list(&i["resource"]).iter().any(|r| r["resource"].as_str().is_some_and(|r| ["VDEC", "ADEC", "MSVC"].iter().any(|k| r.to_uppercase().starts_with(k))))))
}
/// A short BACK in the PC player: a film gets it itself ("Stop watching?"), on the player's own screens it leads back to the PC page.
pub fn back_from_film() {
    let open = film_open();
    if open != Some(false) {
        let r = keys::send_back();
        log!("PC player: BACK passed to the film ({}){}", if open.is_some() { "open" } else { "state unknown" }, if r["returnValue"] == false { ", not sent" } else { "" });
        watch_stop();
        return;
    }
    core().film = None;
    if core::read_front().as_deref() != Some(PC_PLAYER) {
        return;
    }
    if !luna::done(&launch(SCARLET, json!({}), 5000)) && core::front() == PC_PLAYER {
        keys::send_back();
    }
}
/* "Stop watching?" ends the film. The player quits by itself then; one that stays without a film for 12 s is brought back here (Next closes
   one film and opens the next behind a black picture). "Keep watching" keeps the film open: nothing happens for 30 s. */
fn watch_stop() {
    static UNTIL: Mutex<f64> = Mutex::new(0.);
    let running = std::mem::replace(&mut *lock(&UNTIL), now() + 30_000.) > now();
    if running {
        return;
    }
    spawn(|| {
        sleep(600);
        let mut closed = None;
        while now() < *lock(&UNTIL) && core::front() == PC_PLAYER {
            if film_open() == Some(false) {
                let since = *closed.get_or_insert_with(now);
                let patience = if core().film.as_ref().is_some_and(|f| f.arrived) { 12_500. } else { 900. };
                if now() - since >= patience {
                    leave_player(false);
                    break;
                }
            } else {
                closed = None
            }
            sleep(400)
        }
        *lock(&UNTIL) = 0.
    })
}
/// `page`: Scarlet may stand on another page than PC.
fn leave_player(page: bool) {
    core().film = None;
    OPEN.store(false, Ordering::SeqCst);
    if core::read_front().as_deref() != Some(PC_PLAYER) {
        return;
    }
    log!("PC player: film stopped -> the PC page");
    if page && !core::deliver_any("page", json!({"page":"plex"})) {
        core().page_due = Some(("plex".into(), now()))
    }
    let r = launch(SCARLET, json!({}), 5000);
    if !luna::done(&r) {
        return log!("PC player: Scarlet did not open: {}", luna::why(&r));
    }
    // Not when another film was chosen meanwhile: its player is a new one.
    let free = || { let c = core(); c.front != PC_PLAYER && c.film.is_none() };
    after(2500, move || if free() && film_open() != Some(true) && free() {
        core::close(PC_PLAYER, "after the film");
    });
}
/// The player quit after its film and something else than Home is there: the PC page opens, unless a key was pressed meanwhile.
pub fn player_left(c: &mut Core, before: &str, id: &str) {
    if before != PC_PLAYER || !c.film.as_ref().is_some_and(|f| f.arrived) || id.is_empty() || id == OVERLAY || core::is_home(id) {
        return;
    }
    let (shown, user) = (id.to_owned(), c.user);
    spawn(move || {
        sleep(700);
        // It can take seconds to quit after it left the screen. One that still runs then was sent away by the viewer.
        for _ in 0..10 {
            let same = || { let c = core(); c.front == shown && c.user == user };
            if !same() {
                return;
            }
            if core::running().is_some_and(|r| !r.iter().any(|a| a == PC_PLAYER)) {
                if same() {
                    core().film = None;
                    log!("PC player quit after its film: {shown} in front -> the PC page");
                    to_pc_page();
                }
                return;
            }
            sleep(500)
        }
    })
}
/* Nothing in front: when an app quits and webOS puts nothing in its place, the TV shows a black screen. After 1.2 s Home opens, after a
   film at once. A TV that turns off is left alone. */
pub fn watch_empty(c: &mut Core, before: &str) {
    static TIMER: AtomicU64 = AtomicU64::new(0);
    c.empty_turn += 1;
    let turn = c.empty_turn;
    cancel(TIMER.load(Ordering::SeqCst));
    if !c.front.is_empty() || before.is_empty() || c.power != "Active" {
        return;
    }
    let after_film = before == PC_PLAYER && c.film.as_ref().is_some_and(|f| f.arrived);
    let before = before.to_owned();
    TIMER.store(after(if after_film { 40 } else { 1200 }, move || {
        let still = || { let c = core(); c.empty_turn == turn && c.front.is_empty() && c.power == "Active" && !c.off };
        let since = now();
        // A player that ended by itself: nobody else opens anything. One that still runs was left for something that may be on its way.
        while after_film && now() - since < 1150. {
            if !still() {
                return;
            }
            if core::running().is_some_and(|r| !r.iter().any(|a| a == PC_PLAYER)) {
                break;
            }
            sleep(150)
        }
        if !still() {
            return;
        }
        let power = luna::call_for(POWER_URI, json!({}), 3000);
        if core::read_front().as_deref() != Some("") || power["state"] != "Active" || !power["processing"].is_null() || !still() {
            return;
        }
        log!("nothing in front after {before} -> {}", if after_film { "the PC page" } else { "Home" });
        if after_film {
            core().film = None
        }
        // A new Scarlet goes in: it opens itself once it is there.
        let fresh = coming();
        while coming() {
            sleep(200)
        }
        if !still() {
            return;
        }
        // Never in a loop when Scarlet itself has just ended.
        let r = if before == SCARLET && !fresh { spare(5000) } else if after_film { to_pc_page() } else if before == PLAYER || before == tvguard::APP { launch(SCARLET, json!({}), 5000) } else { open(false) };
        if !luna::done(&r) {
            log!("nothing opened over the empty screen: {}", luna::why(&r))
        }
    }), Ordering::SeqCst)
}

/* ------------------------------------------------------------ the panels' buttons */
fn overlay(params: Value) -> Value {
    launch(OVERLAY, params, 5000)
}
/// Scarlet's own panel, the waiting one over another app, or the old overlay when that does not come. None: that one is not wanted.
fn opened(key: &str) -> Option<bool> {
    if core::scarlet_press(key) { Some(true) } else { panel::route(key) }
}
fn yes() -> Value {
    json!({"returnValue":true})
}
pub fn recents(hold: bool) -> Value {
    if opened("recents") == Some(true) {
        return yes();
    }
    let (recent, under) = { let c = core(); (places::shown(&c.recent), c.under.clone()) };
    overlay(json!({"recents":true,"recent":recent,"hold":hold,"returnTo":under}))
}
pub fn inputs() -> Value {
    if opened("inputs") == Some(true) { yes() } else { overlay(json!({"inputs":true})) }
}
pub fn quick() -> Value {
    if opened("quick") == Some(true) { yes() } else { overlay(json!({"controlCenter":true})) }
}
pub fn tv_settings() -> Value {
    if settings::unless_off("nativeTvSettings") && opened("tvsettings") == Some(true) { yes() } else { launch("com.palm.app.settings", json!({}), 5000) }
}
pub fn dashboard() -> Value {
    if picture::game_on() {
        // The TV's own Settings key, without the hook seeing it.
        let r = luna::call_for("luna://com.webos.service.networkinput/sendSpecialKey", json!({"key":"MENU"}), 2000);
        if luna::done(&r) {
            return r;
        }
    }
    launch("com.webos.app.gameoptimizer", json!({}), 5000)
}
/// "Turn off the TV": every open app is closed first, so nothing is left running in standby.
pub fn turn_off() {
    let apps = crate::apps::list_apps().unwrap_or_default();
    for id in core::running().unwrap_or_default() {
        let app = list(&apps).iter().any(|a| a["id"] == id.as_str());
        if (app || core::heavy(&id)) && !core::is_home(&id) && id != OVERLAY && !is_input(&id) {
            core::close(&id, "turning the TV off");
        }
    }
    let all = core().recent.clone();
    core().forget_recent(&all);
    // A timer that goes on would turn the TV off once more after it is on again.
    if core::power_off("remoteKey") {
        core::set_sleep(0.);
    }
}
#[cfg(test)]
#[test]
fn what_the_player_shows() {
    let line = |t: &str| format!("coldopen screen=settings ms=24\n{t}\n[5881] key type=0x301 raw=01\n");
    assert_eq!(shows(&line("loop=61 route=home overlay=settings fps=0 carried=0")), Some(Shows::Page));
    assert_eq!(shows(&line("loop=61 route=home overlay=settings fps=0 carried=0\nloop=62 route=home fps=37 carried=0")), Some(Shows::Home));
    assert_eq!(shows(&line("loop=60 route=player overlay=none pos=12/3400 fps=24 carried=0")), Some(Shows::Film));
    assert_eq!(shows(&line("loop=60 route=profiles fps=3 carried=0")), Some(Shows::Other));
    // Cut in the middle: the line before counts.
    assert_eq!(shows("loop=61 route=home overlay=settings fps=0 carried=0\nloop=6"), Some(Shows::Page));
    assert_eq!(shows(""), None);
}
