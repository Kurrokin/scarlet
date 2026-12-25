//! The remote's buttons right after power-on. Their hook (lginputhook) puts itself into the TV's input program, and Homebrew starts it
//! about 40 s after power-on: until then Settings and ••• opened LG's own panels, although Scarlet is there after 10 s. Scarlet asks for
//! it as soon as the input program runs, and takes the buttons itself while its service is not there yet: tv/tvctl.sh writes them down.
use crate::ums::{checked, g_main_context_iteration, g_main_context_new, LSCall, LSGmainContextAttach, LSMessageGetPayload, LSRegister, Raw};
use std::{ffi::CStr, fs, io::Write, os::unix::fs::MetadataExt, path::Path, ptr, time::Duration};

const BUTTONS: &str = "/tmp/aurora-key";
/// "asked 1": the hook was asked for, and neither Scarlet lived another 40 s nor did its service take the note away after a minute (boot.rs). The next start leaves it to Homebrew ("missed 1"), whose own
/// safety stop would not notice a TV that restarts so early. After the second time it is never asked for again, until Scarlet is installed
/// anew: a TV that restarts because of it must not do so at every other start.
const TRIED: &str = "hook-tried";
const MOST: u32 = 2;

/// From what the last start left: what is written down now, and whether the hook may be asked for.
fn next(kept: Option<&str>) -> (Option<String>, bool) {
    let Some(kept) = kept else { return (Some("asked 1".into()), true) };
    let (word, n) = kept.trim().split_once(' ').unwrap_or(("asked", "1"));
    let n: u32 = n.parse().unwrap_or(MOST);
    match word {
        "missed" if n >= MOST => (None, false),
        "missed" => (Some(format!("asked {}", n + 1)), true),
        _ => (Some(format!("missed {n}")), false),
    }
}
/// On the disk before anything else happens: a TV that restarts in the next second must still find it.
fn keep(file: &Path, text: &str) -> std::io::Result<()> {
    let mut f = fs::File::create(file)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    fs::File::open(file.parent().unwrap_or(Path::new("/")))?.sync_all()
}

fn uptime() -> f32 {
    fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split(' ').next()?.parse().ok()).unwrap_or(f32::MAX)
}
/// How long the TV's input program has been running, in seconds. The hook looks for it once, when it is loaded.
fn input_runs(proc: &Path, up: f32) -> Option<f32> {
    fs::read_dir(proc).ok()?.flatten().find_map(|p| {
        p.file_name().to_str()?.parse::<u32>().ok()?;
        if fs::read_to_string(p.path().join("comm")).ok()?.trim() != "lginput2" {
            return None;
        }
        let stat = fs::read_to_string(p.path().join("stat")).ok()?;
        // Behind the name in brackets; in hundredths of a second since the TV started.
        let began: f32 = stat.rsplit_once(')')?.1.split_whitespace().nth(19)?.parse().ok()?;
        Some(up - began / 100.)
    })
}
extern "C" fn told(_: Raw, msg: Raw, user: Raw) -> bool {
    let text = unsafe { LSMessageGetPayload(msg) };
    if !text.is_null() {
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy().replace(' ', "");
        unsafe { *user.cast::<Option<bool>>() = Some(text.contains("\"returnValue\":true")) }
    }
    true
}
/// One connection for all tries.
fn connect() -> Option<(Raw, Raw)> {
    unsafe {
        let context = g_main_context_new();
        let mut bus: Raw = ptr::null_mut();
        (!context.is_null() && checked(|e| LSRegister(ptr::null(), &mut bus, e)) && !bus.is_null() && checked(|e| LSGmainContextAttach(bus, context, e))).then_some((bus, context))
    }
}
/// Loads the hook's service; that alone puts the hook in.
fn load_hook((bus, context): (Raw, Raw)) -> bool {
    unsafe {
        // Never freed: an answer that comes late still has a place to go.
        let said: *mut Option<bool> = Box::into_raw(Box::new(None));
        let mut token = 0;
        if !checked(|e| LSCall(bus, c"luna://org.webosbrew.inputhook.service/start".as_ptr(), c"{}".as_ptr(), told, said.cast(), &mut token, e)) {
            return false;
        }
        for _ in 0..200 {
            g_main_context_iteration(context, 0);
            if let Some(ok) = *said {
                return ok;
            }
            std::thread::sleep(Duration::from_millis(50))
        }
        false
    }
}
/// "control-center 17.42": the button, and when it was pressed.
fn button(text: &str, up: f32, last: f32) -> Option<(&str, f32)> {
    let (word, at) = text.trim().split_once(' ')?;
    let at: f32 = at.parse().ok()?;
    (at > last && (0. ..3.).contains(&(up - at))).then_some((word, at))
}
fn hook() {
    let tried = crate::first::folder().join(TRIED);
    let kept = match fs::read_to_string(&tried) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return,
    };
    let (note, may) = next(kept.as_deref());
    let note = note.unwrap_or_default();
    if !may {
        if !note.is_empty() {
            let _ = keep(&tried, &note);
        }
        return;
    }
    // Three seconds: it has loaded all it needs then. From 28 s on Homebrew does it.
    while input_runs(Path::new("/proc"), uptime()).is_none_or(|s| s < 3.) {
        if uptime() > 28. {
            return;
        }
        std::thread::sleep(Duration::from_millis(250))
    }
    // Without a way to remember it, it is not done.
    if keep(&tried, &note).is_err() {
        return;
    }
    let mut line = None;
    loop {
        line = line.or_else(connect);
        if line.is_some_and(load_hook) || uptime() >= 28. {
            break;
        }
        std::thread::sleep(Duration::from_millis(700))
    }
    std::thread::sleep(Duration::from_secs(40));
    let _ = fs::remove_file(&tried);
}
pub fn start(say: impl Fn(String) + Send + 'static) {
    // tv/tvctl.sh writes the buttons down for 60 s, also for a Scarlet that was started again meanwhile.
    if uptime() > 60. {
        return;
    }
    if uptime() < 30. {
        let _ = std::thread::Builder::new().name("hook".into()).spawn(hook);
    }
    let _ = std::thread::Builder::new().name("buttons".into()).spawn(move || {
        let mut last = 0.;
        // The service takes them long before.
        while uptime() < 90. {
            std::thread::sleep(Duration::from_millis(80));
            // Written by root alone: no app can press buttons here.
            if !fs::symlink_metadata(BUTTONS).is_ok_and(|m| m.uid() == 0 && m.is_file() && m.len() < 64) {
                continue;
            }
            let text = fs::read_to_string(BUTTONS).unwrap_or_default();
            if let Some((word, at)) = button(&text, uptime(), last) {
                last = at;
                say(word.into())
            }
        }
    });
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    assert_eq!(button("control-center 17.42\n", 17.6, 0.), Some(("control-center", 17.42)));
    assert!(button("control-center 17.42", 17.7, 17.42).is_none(), "once");
    assert!(button("control-center 17.42", 21., 0.).is_none() && button("control-center", 1., 0.).is_none() && button("", 1., 0.).is_none());
    // Asked for, and the TV restarted: once more after a start without it, then never again.
    let mut kept: Option<String> = None;
    let mut asked = vec![];
    for _ in 0..6 {
        let (note, may) = next(kept.as_deref());
        asked.push(may);
        kept = note.or(kept)
    }
    assert_eq!((asked, kept.as_deref()), (vec![true, false, true, false, false, false], Some("missed 2")));
    assert_eq!((next(Some("")), next(Some("missed x"))), ((Some("missed 1".into()), false), (None, false)));
    let file = std::env::temp_dir().join("scarlet-check-tried");
    assert!(keep(&file, "asked 1").is_ok() && fs::read_to_string(&file).unwrap() == "asked 1");
    let _ = fs::remove_file(&file);
    assert!(keep(Path::new("/nowhere/x"), "").is_err());
    // The TV's own input program, read as Scarlet reads it.
    let up = uptime();
    assert!(input_runs(Path::new("/proc"), up).is_some_and(|s| s > 3. && s < up), "lginput2 not found");
    assert!(input_runs(Path::new("/nowhere"), up).is_none());
    println!("The remote's buttons right after power-on OK")
}
