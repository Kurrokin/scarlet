//! From power-on to Home (tv/first-app.js, tv/home.js and the end of tv/aurorad.js): webOS opens Scarlet as its first app, the power state is
//! followed, LG's Home and Live TV stay away, and Home comes in front when the TV wakes.
use crate::{base::{after, cancel, lock, now, run, sleep, spawn, unix_ms, uptime}, core::{self, core, FRONT_URI, LG_HOME, POWER_URI}, home, idle::is_input, lan, log, luna, panel, places::SCARLET, privacy::block_params, settings, small, store, tvguard, wallpapers};
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Mutex}};

const SAM: &str = "luna://com.webos.applicationManager/";
const LIVE_TV: &str = "com.webos.app.livetv";
pub static LG_HOME_BLOCKED: AtomicBool = AtomicBool::new(false);
/// The app manager does not know an app that is blocked.
fn blocked(r: &Value) -> bool {
    let t = r["errorText"].as_str().unwrap_or("").to_lowercase();
    r["returnValue"] == false && ["invalid appid", "not exist", "blocked"].iter().any(|w| t.contains(w))
}
fn info(id: &str) -> Value {
    luna::call_for(&format!("{SAM}getAppInfo"), json!({"id":id}), 5000)
}
fn block(id: &str) -> bool {
    let r = luna::call_for(&format!("{SAM}blockSystemApp"), block_params(id), 8000);
    if !luna::done(&r) {
        log!("blockSystemApp refused: {}", luna::why(&r))
    }
    luna::done(&r)
}
/// LG's Home stays away, so the Home button means Scarlet. Only while Scarlet is there to take its place.
fn block_lg_home() {
    if !store::base().join("home-independent").exists() {
        return log!("LG Home: left as it is, this TV was not set up without it");
    }
    if info(SCARLET)["appInfo"]["id"] != SCARLET {
        return log!("LG Home: Scarlet is not installed, nothing blocked");
    }
    let already = blocked(&info(LG_HOME));
    if !already && (!block(LG_HOME) || info(LG_HOME)["appInfo"].is_object()) {
        return log!("LG Home: not blocked");
    }
    LG_HOME_BLOCKED.store(true, Ordering::Relaxed);
    let mut ended = 0;
    for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        let line = fs::read(p.path().join("cmdline")).unwrap_or_default();
        let args: Vec<&[u8]> = line.split(|b| *b == 0).collect();
        let client = args[0].rsplit(|b| *b == b'/').next() == Some(b"flutter-client") && args.windows(2).any(|w| w == [b"-i".as_slice(), LG_HOME.as_bytes()]);
        if (client || args[0] == b"/usr/bin/com.webos.app.home") && unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
            ended += 1
        }
    }
    log!("LG Home: {}{}", if already { "blocked already" } else { "blocked" }, if ended > 0 { ", ended" } else { "" })
}
/// The owner wants Live TV again (blockLiveTv false in config.json): what was blocked from here is given back.
pub fn release_live_tv() {
    let mark = store::base().join("live-tv-blocked-by-aurora");
    if mark.exists() && (info(LIVE_TV)["appInfo"].is_object() || luna::done(&luna::call_for(&format!("{SAM}releaseBlockSystemApp"), json!({"id":LIVE_TV}), 8000))) {
        let _ = fs::remove_file(mark);
        log!("Live TV released")
    }
}
pub fn block_live_tv() -> bool {
    let r = info(LIVE_TV);
    if blocked(&r) {
        return true;
    }
    let front = luna::call_for(FRONT_URI, json!({}), 3000);
    // Never the app the viewer looks at.
    if r["appInfo"]["id"] != LIVE_TV || !luna::done(&front) || matches!(front["appId"].as_str(), None | Some("" | LIVE_TV)) {
        return false;
    }
    store::save_at(&store::base().join("live-tv-blocked-by-aurora"), "1\n");
    block(LIVE_TV) && blocked(&info(LIVE_TV))
}
/// LG's own "start with Home" goes off. What it was is kept (lg-startup-before-aurora.json).
fn no_lg_start() {
    let keys = ["homeAutoLaunch", "checkHomeAutoLaunchValue"];
    let old = luna::settings(json!({"category":"general","keys":["homeAutoLaunch","powerOnScreen","checkHomeAutoLaunchValue"]}));
    if old["homeAutoLaunch"] != "on" {
        return;
    }
    const FILE: &str = "lg-startup-before-aurora.json";
    let mut kept = store::object(FILE);
    for k in keys {
        if !old[k].is_null() && !kept.contains_key(k) {
            kept.insert(k.into(), old[k].clone());
        }
    }
    store::save(FILE, &Value::Object(kept));
    let r = luna::call("luna://com.webos.settingsservice/setSystemSettings", json!({"category":"general","settings":{"homeAutoLaunch":"off"}}));
    log!("boot screen: LG's start with Home off{}", if luna::done(&r) { "" } else { ": refused" })
}

/* ------------------------------------------------------------ the first app
   webOS starts on a chosen input: `selectedInputApp` names an entry of `inputApps` in bootd's configuration, and bootd opens that entry's
   app as its first one. It reads /var/luna/preferences/bootd.json in the place of LG's own file when it is there. So a copy of LG's file
   stands there with one entry more. Nothing of LG's is changed; when the app does not open, bootd goes on as always. */
struct First {
    lg: String,
    ours: String,
    chosen: Box<dyn Fn() -> Option<String> + Send + Sync>,
    choose: Box<dyn Fn(&str) + Send + Sync>,
    kept: Box<dyn Fn() -> String + Send + Sync>,
    keep: Box<dyn Fn(&str) + Send + Sync>,
}
const ENTRY: &str = "SCARLET";
struct Outcome {
    on: bool,
    changed: bool,
    error: &'static str,
}
impl First {
    fn on_tv() -> Self {
        let set = |v: &str| drop(luna::call_for("luna://com.webos.settingsservice/setSystemSettings", json!({"category":"general","settings":{"selectedInputApp":v}}), 4000));
        Self {
            lg: "/etc/palm/bootd.json".into(),
            ours: "/var/luna/preferences/bootd.json".into(),
            chosen: Box::new(|| luna::settings(json!({"category":"general","keys":["selectedInputApp"]}))["selectedInputApp"].as_str().map(str::to_owned)),
            choose: Box::new(set),
            kept: Box::new(|| store::remembered("startInputWas").as_str().unwrap_or("").to_owned()),
            keep: Box::new(|v| store::remember("startInputWas", if v.is_empty() { Value::Null } else { json!(v) })),
        }
    }
    fn there(&self) -> Option<String> {
        fs::read_to_string(&self.ours).ok()
    }
    /// LG's own text with one entry more. None when it is not the file this knows.
    fn wanted(&self) -> Option<String> {
        let mut lg: Value = serde_json::from_str(&fs::read_to_string(&self.lg).ok()?).ok()?;
        if !lg["common"].is_object() || !lg["inputApps"].is_object() || !lg["inputApps"][ENTRY].is_null() {
            return None;
        }
        let mut apps = serde_json::Map::new();
        apps.insert(ENTRY.into(), json!(SCARLET));
        apps.extend(lg["inputApps"].as_object()?.clone());
        lg["inputApps"] = Value::Object(apps);
        let mut out = vec![];
        let mut s = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b"    "));
        serde::Serialize::serialize(&lg, &mut s).ok()?;
        out.push(b'\n');
        String::from_utf8(out).ok()
    }
    fn is_ours(text: &str, now: &str) -> bool {
        // With the entry chosen, a file that cannot be read is nobody else's.
        serde_json::from_str::<Value>(text).map_or(now == ENTRY, |v| v["inputApps"][ENTRY] == SCARLET)
    }
    /// Whole or not at all, also when the power goes in between: bootd reads it at every start.
    fn write(&self, text: &str) -> bool {
        use std::os::unix::fs::OpenOptionsExt;
        let next = format!("{}.new", self.ours);
        let write = || -> std::io::Result<()> {
            let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o644).open(&next)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            fs::rename(&next, &self.ours)?;
            fs::File::open(Path::new(&self.ours).parent().unwrap())?.sync_all()
        };
        write().is_ok()
    }
    fn set(&self, to: &str) -> bool {
        (self.choose)(to);
        (self.chosen)().as_deref() == Some(to)
    }
    fn on(&self) -> Outcome {
        // Refused is never half: what an earlier start left behind goes too.
        let refuse = |error| Outcome { error, ..self.off() };
        let Some(text) = self.wanted() else { return refuse("the TV's start file is not the known one") };
        let there = self.there();
        let Some(now) = (self.chosen)() else {
            return Outcome { on: there.is_some_and(|t| Self::is_ours(&t, "")), changed: false, error: "the TV did not tell its start input" };
        };
        if there.as_ref().is_some_and(|t| !Self::is_ours(t, &now)) {
            return refuse("another start file is in the way");
        }
        let same = there.as_ref() == Some(&text);
        if !same && !self.write(&text) {
            return refuse("the start file could not be written");
        }
        if now != ENTRY {
            // The input the viewer chose in LG's settings comes back when Scarlet is no longer the first app.
            (self.keep)(&now);
            if !self.set(ENTRY) {
                return refuse("the TV did not take the start input");
            }
        }
        Outcome { on: true, changed: !same || now != ENTRY, error: "" }
    }
    /// The setting first, then the file: never a chosen entry without its file.
    fn off(&self) -> Outcome {
        let there = self.there();
        let Some(now) = (self.chosen)() else {
            let on = there.as_ref().is_some_and(|t| Self::is_ours(t, ""));
            return Outcome { on, changed: false, error: if there.is_some() { "the TV did not tell its start input" } else { "" } };
        };
        let was = Some((self.kept)()).filter(|w| !w.is_empty()).unwrap_or_else(|| "off".into());
        if now == ENTRY && !self.set(&was) && !self.set("off") {
            return Outcome { on: true, changed: false, error: "the TV kept the start input" };
        }
        (self.keep)("");
        let mine = there.is_some_and(|t| Self::is_ours(&t, &now));
        if mine {
            let _ = fs::remove_file(&self.ours);
        }
        Outcome { on: false, changed: mine || now == ENTRY, error: "" }
    }
}
fn boot_done() -> bool {
    luna::call_for("luna://com.webos.bootManager/getBootStatus", json!({}), 3000)["signals"]["boot-done"] == true
}
const ACTIVITY: &str = "luna://com.webos.service.activitymanager/";
const NAME: &str = "com.aurora.launcher.boot";
/* What opens Home at the next cold start. The first app does it by itself; where that is refused, an activity of webOS launches Scarlet
   while the boot is not finished. A fired activity is gone: it is made again when the TV has started and each time it goes off. */
pub fn arm() {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    // Made during a boot it would fire at once.
    if !boot_done() {
        return;
    }
    let end = |id: &Value| drop(luna::call_for(&format!("{ACTIVITY}cancel"), json!({"activityId":id}), 3000));
    let mine = store::remembered("bootActivity");
    if mine.is_i64() {
        end(&mine);
        store::remember("bootActivity", Value::Null)
    }
    let all = luna::call_for(&format!("{ACTIVITY}list"), json!({"details":true,"subscribers":false,"current":false,"internal":false}), 4000);
    let old: Vec<&Value> = store::list(&all["activities"]).iter().filter(|a| a["name"] == NAME && a["activityId"].is_i64()).collect();
    for a in &old {
        end(&a["activityId"])
    }
    if !old.is_empty() {
        log!("cold start launch: {} earlier removed", old.len())
    }
    let start = store::config()["launchLauncherOnBoot"] == true && settings::unless_off("startOnLauncher");
    let first = First::on_tv();
    let r = if start { first.on() } else { first.off() };
    if !r.error.is_empty() {
        log!("first app: {}", r.error)
    } else if r.changed {
        log!("first app: {}", if r.on { "Scarlet opens first at a cold start" } else { "as LG has it" })
    }
    if !start || r.on {
        return;
    }
    let made = luna::call_for(&format!("{ACTIVITY}create"), json!({"activity":{"name":NAME,"description":"Open the selected launcher at a cold start","type":{"foreground":true,"persist":true},
        "trigger":{"method":"luna://com.webos.bootManager/getBootStatus","params":{"subscribe":true},"where":{"prop":["signals","boot-done"],"op":"=","val":false}},
        "callback":{"method":format!("{SAM}launch"),"params":{"id":SCARLET,"params":{"home":true,"coldStart":true},"keepAlive":true}}},"start":true,"replace":true}), 4000);
    if luna::done(&made) && made["activityId"].is_i64() {
        store::remember("bootActivity", made["activityId"].clone())
    } else {
        log!("cold start launch not armed: {}", luna::why(&made))
    }
}

/* ------------------------------------------------------------ power */
const OPENED: &str = "/tmp/aurora-opened-on-boot";
/// Scarlet writes it with its first picture. /tmp is empty after every start of the TV.
const FIRST: &str = "/tmp/scarlet-first";
struct Power {
    /// The start of the TV is not over for this service.
    cold: bool,
    /// What was in front when the TV went off.
    before: String,
    heard: bool,
}
static POWER: Mutex<Power> = Mutex::new(Power { cold: false, before: String::new(), heard: false });
static WAKE: AtomicU64 = AtomicU64::new(0);
/// Whether Home replaces what is in front when the TV starts or wakes: an input, Live TV, nothing, or what was there when it went off.
/// An app the power-on itself opened (a button of the remote) stays.
fn takes_over(front: &str, before: &str, always: bool) -> bool {
    if front.is_empty() || front == LG_HOME {
        return true;
    }
    !core::is_home(front) && always && (is_input(front) || front == LIVE_TV || !before.is_empty() && front == before)
}
fn wanted(front: &str) -> bool {
    takes_over(front, &lock(&POWER).before, settings::unless_off("startOnLauncher"))
}
fn later(boot: bool, tries: u32) {
    if tries > 0 && core::awake() {
        WAKE.store(after(900, move || open(boot, tries - 1)), Ordering::SeqCst)
    }
}
fn open(boot: bool, tries: u32) {
    let opened = || boot && Path::new(OPENED).exists();
    if opened() {
        return;
    }
    let power = luna::call_for(POWER_URI, json!({}), 3000);
    let front = core::read_front();
    if !core::awake() {
        return;
    }
    let Some(front) = front.filter(|_| power["state"] == "Active") else { return later(boot, tries) };
    if core::is_home(&front) {
        // The TV opened it, not this service: a Scarlet that hangs is found all the same.
        if boot && front == SCARLET && core().scarlet_seen < 0. {
            home::watch_start(false)
        }
        return;
    }
    // Home was the first picture, before this service: what is in front now was chosen there. Not when Scarlet has ended since.
    if boot && Path::new(FIRST).exists() {
        let running = core::running();
        // With an app in front the list is never empty: the busy TV did not answer.
        if !front.is_empty() && running.is_none() {
            return later(boot, tries);
        }
        if running.is_some_and(|r| r.iter().any(|a| a == SCARLET)) {
            if !front.is_empty() {
                return;
            }
            if tries > 0 {
                return later(boot, tries);
            }
        }
    }
    if !wanted(&front) || opened() {
        return;
    }
    if !luna::done(&home::open(false)) {
        return later(boot, tries);
    }
    if boot {
        let _ = fs::File::create(OPENED);
    }
    let user = {
        let mut c = core();
        c.guard = Some((now() + 6000., c.user, 2));
        c.user
    };
    log!("Scarlet opened on {} over {} | up {:.0} s", if boot { "boot" } else { "wake" }, if front.is_empty() { "an empty screen" } else { &front }, uptime());
    // webOS can accept the launch and still keep the last input in front: looked at again, unless a key was pressed since.
    for left in (0..4).rev() {
        sleep(2000);
        if !core::awake() || core().user != user {
            return;
        }
        let Some(front) = core::read_front() else { return };
        if core::is_home(&front) || core().user != user || !wanted(&front) {
            return;
        }
        log!("Scarlet is not in front after power-on ({front}): opening it again");
        if luna::done(&home::open(false)) {
            core().guard = Some((now() + 6000., user, 2))
        }
        if left == 0 {
            return;
        }
    }
}
fn update(r: &Value) {
    small::pixel::observe(r);
    let Some(state) = r["state"].as_str() else { return };
    let before = {
        let mut c = core();
        if c.power == state {
            return;
        }
        let before = std::mem::replace(&mut c.power, state.to_owned());
        if before == "Active" {
            lock(&POWER).before = c.front.clone()
        }
        before
    };
    if before == "Active" {
        tvguard::going_off()
    }
    panel::prepare_later();
    let shown = if before.is_empty() { "-" } else { &before };
    log!("power: {shown} -> {state}{}", r["processing"].as_str().map_or(String::new(), |p| format!(" ({p})")));
    core::activity(false, false);
    cancel(WAKE.load(Ordering::SeqCst));
    lan::wake();
    if state != "Active" {
        // A panel left open must not lie over the picture after the next power-on.
        panel::stop();
        crate::signal::stop("the TV turns off");
        if before == "Active" {
            spawn(arm)
        }
        return;
    }
    crate::apps::catch_up();
    spawn(|| {
        lan::check_route();
        wallpapers::woke();
    });
    if store::config()["launchLauncherOnBoot"] != true {
        return;
    }
    let cold = std::mem::replace(&mut lock(&POWER).cold, false);
    let off = matches!(before.to_lowercase().as_str(), "active standby" | "standby" | "suspend" | "suspended" | "power off");
    if cold || off {
        WAKE.store(after(200, move || open(cold, 8)), Ordering::SeqCst)
    }
}
/// How long the TV slept since the last look, in seconds: the time since power-on goes on in a suspend, the service's own does not.
fn slept() -> f64 {
    static LAST: Mutex<Option<(f64, f64)>> = Mutex::new(None);
    let up = uptime();
    if up < 0. {
        return 0.;
    }
    let own = now() / 1000.;
    lock(&LAST).replace((up, own)).map_or(0., |l| up - l.0 - (own - l.1))
}
/// Scarlet notes that it asked for the remote's hook right after power-on (scarlet/src/early.rs), in case the TV restarts because of it. A TV
/// that has been up for a minute did not. Scarlet itself may be gone by then: webOS ends it when an input opens so early. A start that was
/// missed stays noted, or the next failure would count as the first one again.
fn hook_went_well(note: &Path) {
    if fs::read_to_string(note).is_ok_and(|t| t.starts_with("asked")) {
        let _ = fs::remove_file(note);
    }
}
pub fn start(cold: bool) {
    after(((60. - uptime()).max(0.) * 1000.) as u64 + 1000, || hook_went_well(Path::new("/media/developer/apps/usr/palm/applications/com.aurora.scarlet/hook-tried")));
    lock(&POWER).cold = cold;
    luna::subscribe(POWER_URI, json!({}), || lock(&POWER).heard = false, |r| {
        if r["state"].is_string() {
            lock(&POWER).heard = true
        }
        let was = core().power.clone();
        update(&r);
        // A suspend that was told of is not found again by the next look.
        if core().power != was {
            slept();
        }
    });
    spawn(|| {
        let (mut asked, mut front, mut user) = (0i64, String::new(), 0);
        loop {
            sleep(5000);
            // A suspend nobody told of: without this the wake after it would go unnoticed.
            if slept() > 20. && core::awake() {
                // Something else in front since a button was pressed: the viewer chose it. That is no wake for Home.
                let chosen = { let c = core(); !c.front.is_empty() && c.front != front && c.user != user };
                update(&json!({"state":if chosen { "Suspend, in use again" } else { "Suspend" }}));
                lock(&POWER).before = front.clone();
                asked = 0
            }
            {
                let c = core();
                front = c.front.clone();
                user = c.user
            }
            // Some firmware leaves out a change: asked every 30 s while the subscription answers. By the clock, not by uptime.
            if lock(&POWER).heard && (unix_ms() - asked).abs() < 29_000 {
                continue;
            }
            asked = unix_ms();
            update(&luna::call_for(POWER_URI, json!({}), 3000))
        }
    });
    after(if cold { 120_000 } else { 5000 }, arm);
    spawn(|| {
        block_lg_home();
        no_lg_start()
    })
}
/// "Restart the TV".
pub fn restart() {
    let r = luna::call_for("luna://com.webos.service.tvpower/power/reboot", json!({"reason":"remoteKey"}), 8000);
    if r["returnValue"] == false {
        log!("tvpower reboot refused: {} - using reboot", luna::why(&r));
        run("/usr/sbin/reboot", &[], 5000);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_start_that_went_well() {
        let file = std::env::temp_dir().join("scarletd-test-hook-tried");
        for (note, stays) in [("asked 1", false), ("asked 2", false), ("missed 1", true), ("missed 2", true)] {
            fs::write(&file, note).unwrap();
            hook_went_well(&file);
            assert_eq!(file.exists(), stays, "{note}")
        }
        let _ = fs::remove_file(&file);
        hook_went_well(&file)
    }
    use std::sync::Arc;
    #[test]
    fn who_gives_way_at_power_on() {
        for (front, before, always, expected) in [("", "", false, true), (LG_HOME, "", false, true), (SCARLET, "", true, false), ("com.webos.app.hdmi1", "", true, true),
            ("com.webos.app.hdmi1", "", false, false), ("netflix", "", true, false), ("netflix", "netflix", true, true)] {
            assert_eq!(takes_over(front, before, always), expected, "{front}");
        }
    }
    #[test]
    fn the_first_app_and_back() {
        let dir = std::env::temp_dir().join(format!("first-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (lg, ours) = (dir.join("lg.json"), dir.join("bootd.json"));
        fs::write(&lg, r#"{"common":{"a":1},"inputApps":{"HDMI_1":"com.webos.app.hdmi1"}}"#).unwrap();
        let setting = Arc::new(Mutex::new(Some("HDMI_1".to_owned())));
        let kept = Arc::new(Mutex::new(String::new()));
        let (a, b, c, d) = (Arc::clone(&setting), Arc::clone(&setting), Arc::clone(&kept), Arc::clone(&kept));
        let f = First { lg: lg.display().to_string(), ours: ours.display().to_string(), chosen: Box::new(move || lock(&a).clone()), choose: Box::new(move |v| *lock(&b) = Some(v.into())),
            kept: Box::new(move || lock(&c).clone()), keep: Box::new(move |v| *lock(&d) = v.into()) };
        let r = f.on();
        assert!(r.on && r.changed && r.error.is_empty());
        let v: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
        assert_eq!(v["inputApps"], json!({"SCARLET":SCARLET,"HDMI_1":"com.webos.app.hdmi1"}));
        assert_eq!((lock(&setting).clone().unwrap().as_str(), lock(&kept).as_str()), (ENTRY, "HDMI_1"));
        assert!(!f.on().changed);
        let r = f.off();
        assert!(!r.on && r.changed && !ours.exists());
        assert_eq!(lock(&setting).clone().unwrap(), "HDMI_1");
        // Somebody else's file is left alone.
        fs::write(&ours, "{}").unwrap();
        assert!(!f.on().on && ours.exists());
        // No answer changes nothing.
        *lock(&setting) = None;
        assert_eq!(f.on().error, "the TV did not tell its start input");
        fs::remove_dir_all(dir).unwrap();
    }
}
