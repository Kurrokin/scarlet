//! A bug, kept at the moment the viewer sees it (the owner, 2026-12-25): the wheel button (OK) held for 4.5 seconds, or "Record a bug" in Quick
//! Settings. A folder of its own holds the picture of the screen, what Scarlet or the web page in front knew of itself, the last buttons and the
//! end of the log. It stays on the TV, readable for this service only, and never goes to GitHub: tools/get-bugs.ps1 brings it to the PC.
use crate::{base::{after, cancel, iso, lock, now, spawn, unix_ms, uptime}, core::{self, core}, devtools::{pages, Page}, keys, log, luna, panel, places::SCARLET, remote, report, saver, settings, store};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::PermissionsExt, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, mpsc, Mutex}, time::Duration};

/// How long the wheel button is held for it.
pub const HOLD: u64 = 4500;
/// So many are kept; the oldest go.
const MOST: usize = 30;
fn dir() -> PathBuf {
    store::base().join("bugs")
}
fn all() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir()).into_iter().flatten().flatten().map(|f| f.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| settings::re!(r"^bug-\d+$").is_match(n))).collect();
    v.sort();
    v
}
/// GET /bugs: how many wait to be fetched, and when the last one was recorded.
pub fn status() -> Value {
    let v = all();
    let last = v.last().and_then(|p| p.file_name()?.to_str()?[4..].parse::<i64>().ok());
    json!({"count":v.len(),"last":last})
}
static BUSY: AtomicBool = AtomicBool::new(false);
struct Free;
impl Drop for Free {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst)
    }
}

/* ---- the wheel button: it stays the TV's own, here it is only timed ---- */
/// Which press is down (0: none), and its timer.
static WHEEL: Mutex<(u64, u64)> = Mutex::new((0, 0));
/// A click of the wheel is the pointer's button (272) while the pointer shows, else ENTER (28).
pub fn is_wheel(code: u32) -> bool {
    matches!(code, 28 | 272)
}
/// `state`: 1 down, 0 up; a held ENTER repeats itself with 2. Any other button ends it as well: a release can be lost.
pub fn wheel(state: u32) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut w = lock(&WHEEL);
    match state {
        1 => {
            cancel(w.1);
            let (mine, began) = (NEXT.fetch_add(1, Ordering::Relaxed), uptime());
            *w = (mine, after(HOLD, move || {
                // The clock of the timers stands still while the TV sleeps: a press from before that is over.
                let slept = uptime() - began > HOLD as f64 / 1000. + 1.5;
                let still = lock(&WHEEL).0 == mine;
                if still && !slept && core::awake() {
                    record("wheel button held")
                }
            }))
        }
        0 => {
            cancel(w.1);
            *w = (0, 0)
        }
        _ => {}
    }
}

/* ---- what Scarlet knows of itself: it is asked with its next button, and answers with POST /bugs ---- */
static ASKED: Mutex<Option<mpsc::Sender<Value>>> = Mutex::new(None);
/// Scarlet's answer. False when nobody asked, or it came too late.
pub fn told(state: &Value) -> bool {
    lock(&ASKED).take().is_some_and(|tx| tx.send(state.clone()).is_ok())
}
fn scarlet(ask: impl FnOnce() -> bool) -> Value {
    let (tx, rx) = mpsc::channel();
    *lock(&ASKED) = Some(tx);
    let v = if ask() { rx.recv_timeout(Duration::from_millis(1000)).unwrap_or_else(|_| json!("Scarlet took the question and did not answer: it hangs, or is very slow")) } else { json!("Scarlet did not ask for its next button: it hangs, or was only just opened") };
    *lock(&ASKED) = None;
    v
}
/// The web page in front, as far as it can be asked: its address without what stands behind it, and its videos.
fn web(front: &str) -> Value {
    const VIDEOS: &str = "JSON.stringify([...document.querySelectorAll('video')].map(v=>({time:v.currentTime,length:v.duration,paused:v.paused,ended:v.ended,seeking:v.seeking,ready:v.readyState,network:v.networkState,error:v.error&&v.error.message||null,width:v.videoWidth,height:v.videoHeight,shown:v.offsetWidth+'x'+v.offsetHeight})))";
    let mine: Vec<Value> = pages().into_iter().filter(|p| {
        let u = p["url"].as_str().unwrap_or("");
        u.contains(front) || front == crate::tube::APP && u.starts_with("https://www.youtube.com/tv") || front == crate::tvguard::APP && !u.starts_with("file:")
    }).take(3).collect();
    mine.iter().map(|p| {
        let address = p["url"].as_str().unwrap_or("").split(['?', '#']).next().unwrap_or("").to_owned();
        let asked = Page::open(p["webSocketDebuggerUrl"].as_str().unwrap_or(""), |_| {}, || {}).and_then(|page| page.run(VIDEOS, 1500));
        let videos = match asked {
            Ok(v) => v.as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null),
            Err(e) => json!(e),
        };
        json!({"page":address,"videos":videos})
    }).collect()
}
/// The whole screen, the video too.
fn picture(file: &Path) -> Result<(), String> {
    // The TV writes it as another user: into a folder that belongs to everybody, and it is taken from there.
    let there = format!("/tmp/scarlet-bug-{}.jpg", crate::base::random(8));
    let r = luna::call_for("luna://com.webos.service.capture/executeOneShot", json!({"path":there,"method":"DISPLAY","width":1920,"height":1080,"format":"JPEG"}), 4000);
    let done = if luna::done(&r) { fs::copy(&there, file).map(drop).map_err(|e| e.to_string()) } else { Err(luna::why(&r)) };
    let _ = fs::remove_file(&there);
    done.map(|()| drop(fs::set_permissions(file, fs::Permissions::from_mode(0o600))))
}
fn tail(file: &str, most: usize) -> String {
    use std::io::{Read, Seek, SeekFrom};
    let read = || -> std::io::Result<Vec<u8>> {
        let mut f = fs::File::open(file)?;
        let from = f.metadata()?.len().saturating_sub(200 << 10);
        f.seek(SeekFrom::Start(from))?;
        let mut b = vec![];
        f.read_to_end(&mut b)?;
        Ok(b)
    };
    let text = read().map_or_else(|e| e.to_string(), |b| String::from_utf8_lossy(&b).into_owned());
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(most)..].join("\n")
}
/// A Wi-Fi password is being typed on Scarlet's keyboard, or was: no picture is taken then, and the arrows that chose its letters are left
/// out for as long as they can stand in the last lines.
static SECRET: Mutex<Option<(bool, f64)>> = Mutex::new(None);
pub fn secret(on: bool) {
    *lock(&SECRET) = Some((on, now()))
}
/// (typing now, the presses can tell what was typed)
fn hidden() -> (bool, bool) {
    // A Scarlet that ended meanwhile never says that it is over.
    lock(&SECRET).map_or((false, false), |(on, at)| (on && now() - at < 600_000., now() - at < 1_800_000.))
}
/// The digits can be a PIN.
fn without_digits(log: &str) -> String {
    settings::re!(r"keyid=\d+, state=(\d) uinput_code=(?:[2-9]|1[01])\b").replace_all(log, "state=$1 uinput_code=<digit>").into_owned()
}
/// The settings without what says who and where the viewer is.
fn plain_settings() -> Value {
    let mut s = settings::answer();
    if let Some(s) = s.as_object_mut() {
        s.retain(|k, _| !matches!(k.as_str(), "weather" | "profiles" | "activeProfile"))
    }
    s
}
/// Records what is there now. One at a time: another press meanwhile belongs to the same bug.
pub fn record(how: &str) {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    let _free = Free;
    let (typing, presses_tell) = hidden();
    if typing {
        return log!("bug: not recorded, a password is being typed");
    }
    let (at, start) = (unix_ms(), now());
    log!("bug: recording ({how})");
    // The TV can need seconds for its answers; what was in front when it began stands here.
    let (front, under, power, pages, scarlet_seen, presses, saver_on) = {
        let c = core();
        (c.front.clone(), c.under.clone(), c.power.clone(), c.places.describe(), c.scarlet_seen, c.presses, c.saver.is_some())
    };
    // Over an app or input Scarlet is its panel, when that is open.
    let own = if panel::active() { scarlet(panel::ask_bug) } else if front == SCARLET { scarlet(|| core::scarlet_press("bug")) } else { Value::Null };
    if own.is_object() {
        // What holding OK opened on the way is just leaving: the picture without it has to be on the screen.
        crate::base::sleep(300)
    }
    // It gets its name when it is whole; what was cut off before goes.
    for old in fs::read_dir(dir()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(".bug-")) {
        let _ = fs::remove_dir_all(old.path());
    }
    let folder = dir().join(format!(".bug-{at}"));
    let made = fs::create_dir_all(&folder).and_then(|()| fs::set_permissions(dir(), fs::Permissions::from_mode(0o700))).and_then(|()| fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)));
    if let Err(e) = made {
        return log!("bug: {}: {e}", folder.display());
    }
    let shot = picture(&folder.join("screen.jpg"));
    let (media, pipes, web) = std::thread::scope(|s| {
        let m = s.spawn(|| luna::call_for(core::MEDIA_URI, json!({}), 3000));
        let p = s.spawn(|| luna::call_for("luna://com.webos.media/getActivePipelines", json!({}), 3000));
        let web = if front == SCARLET { Value::Null } else { web(&front) };
        (m.join().unwrap_or_default(), p.join().unwrap_or_default(), web)
    });
    let m = core::memory();
    let mut state = json!({
        "how":how,"at":iso(at),"uptime":uptime(),"service":env!("CARGO_PKG_VERSION"),"scarlet":crate::apps::scarlet_version(),
        "front":front,"under":under,"power":power,"pages":pages,"screensaver":saver_on,"panel":panel::describe(),
        "scarletAskedAgo":if scarlet_seen < 0. { Value::Null } else { json!((start - scarlet_seen).round()) },"presses":presses,"pointer":crate::buttons::pointer_shows(),
        "playing":saver::plays(),"media":crate::idle::summary(&media, &pipes),"memory":{"available":m.available,"swap":m.swap},
        "load":fs::read_to_string("/proc/loadavg").unwrap_or_default().trim(),"running":core::running(),
        "own":own,"web":web,"settings":plain_settings(),"buttons":remote::status()["buttons"],"picture":shot.as_ref().err(),
    });
    let clean = report::cleaner();
    let write = |name: &str, text: &str| store::save_at(&folder.join(name), text);
    report::clean_value(&mut state, &clean);
    let mut ok = write("service.log", &clean(&tail(report::LOG, 400)));
    ok &= write("buttons.log", &if presses_tell { "left out: a password was typed a short while ago".into() } else { without_digits(&tail(keys::HOOK_LOG, 160)) });
    // Last: where it is, the bug is whole (tools/get-bugs.ps1).
    ok &= write("state.json", &format!("{state:#}\n"));
    ok &= fs::rename(&folder, dir().join(format!("bug-{at}"))).is_ok();
    let v = all();
    for old in &v[..v.len().saturating_sub(MOST)] {
        let _ = fs::remove_dir_all(old);
    }
    log!("bug: {} as bug-{at} after {:.0} ms{}", if ok { "recorded" } else { "only partly recorded" }, now() - start, shot.err().map_or(String::new(), |e| format!(", without a picture ({e})")));
}
/// From Quick Settings: a moment later, when that has left the picture.
pub fn later() -> Value {
    after(900, || record("Quick Settings"));
    json!({"ok":true})
}
/// From a button of the remote.
pub fn at_once() -> Value {
    spawn(|| record("button of the remote"));
    json!({"ok":true})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_short_press_records_nothing() {
        wheel(1);
        let first = *lock(&WHEEL);
        assert!(first.0 != 0 && first.1 != 0);
        wheel(2);
        assert_eq!(*lock(&WHEEL), first, "a held ENTER repeats itself");
        // Its release was lost: the next press is another one.
        wheel(1);
        assert!(lock(&WHEEL).0 > first.0 && lock(&WHEEL).1 != first.1);
        wheel(0);
        assert_eq!(*lock(&WHEEL), (0, 0));
        assert!(is_wheel(272) && is_wheel(28) && !is_wheel(412));
    }
    #[test]
    fn only_who_was_asked_answers() {
        assert!(!told(&json!({"page":"home"})));
        let (tx, rx) = mpsc::channel();
        *lock(&ASKED) = Some(tx);
        assert!(told(&json!({"page":"home"})) && rx.recv().unwrap()["page"] == "home" && !told(&json!({})));
    }
    #[test]
    fn the_end_of_a_file() {
        let file = std::env::temp_dir().join("scarletd-test-tail.txt");
        fs::write(&file, "a\nb\nc\n").unwrap();
        assert_eq!((tail(file.to_str().unwrap(), 2).as_str(), tail("/nowhere/x", 2).is_empty()), ("b\nc", false));
        let _ = fs::remove_file(&file);
        let line = |code: &str| format!("called: keyid=7, state=1 uinput_code={code}\n");
        assert_eq!(without_digits(&(line("5") + &line("11") + &line("28"))), "called: state=1 uinput_code=<digit>\ncalled: state=1 uinput_code=<digit>\n".to_owned() + &line("28"));
    }
}
