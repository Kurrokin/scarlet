//! Small parts of the TV: pixel cleaning, the steady picture between a game input and Home, the DVB tuner, and this service's own files
//! (tv/pixel-cleaning.js, steady-picture.js, broadcast.js, private-files.js).
use crate::{base::{after, iso, lock, run, spawn, unix_ms, uptime}, log, luna, settings::re, store};
use serde_json::{json, Value};
use std::{fs, os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt}, path::Path, sync::Mutex};

pub mod pixel {
    use super::*;
    const FILE: &str = "pixel-cleaning.json";
    static STATE: Mutex<(String, bool)> = Mutex::new((String::new(), false));
    fn time(v: &Value) -> i64 {
        v.as_f64().map(|v| v as i64).filter(|v| *v > 0 && *v <= unix_ms() + 60_000).unwrap_or(0)
    }
    fn record(field: &str) {
        let mut h = store::object(FILE);
        h.insert(field.into(), json!(unix_ms()));
        store::save(FILE, &Value::Object(h));
    }
    pub fn status() -> Value {
        let h = Value::Object(store::object(FILE));
        let mut done = time(&h["finishedAt"]);
        for name in ["completedOffRsCount", "completedJbCount"] {
            let file = Path::new("/mnt/lg/cmn_data/pnwash").join(name);
            if fs::read_to_string(&file).is_ok_and(|t| t.trim().parse::<f64>().is_ok_and(|n| n > 0.)) {
                done = done.max(fs::metadata(&file).map_or(0, |m| time(&json!(m.mtime() * 1000 + m.mtime_nsec() / 1_000_000))))
            }
        }
        let some = |t: i64| if t > 0 { json!(t) } else { Value::Null };
        json!({"activatedAt":some(time(&h["requestedAt"]).max(time(&h["startedAt"]))),"finishedAt":some(done)})
    }
    /// The TV's power state says when a cleaning begins and ends.
    pub fn observe(reply: &Value) {
        let Some(why) = ["PowerOffReason", "powerOffReason", "reason"].iter().find_map(|k| reply[*k].as_str().filter(|w| !w.is_empty())) else { return };
        let field = match why.to_ascii_lowercase().as_str() {
            "pnwashstart" | "compensationstart" | "commerpnwashstart" => "startedAt",
            "pnwashdoneoff" | "pnwashdoneon" | "compensationend" | "commeroffrsdone" => "finishedAt",
            _ => return,
        };
        if std::mem::replace(&mut lock(&STATE).0, why.into()) != why {
            record(field)
        }
    }
    /// The short one, of a few minutes.
    pub fn light() -> bool {
        let ok = luna::done(&luna::call("luna://com.webos.service.oledepl/setPixelRefresherMode", json!({"mode":"light"})));
        if ok {
            record("requestedAt")
        }
        ok
    }
    /// Now, or once at the next power-off.
    pub fn request(later: bool) -> Value {
        let with = |ok: bool| {
            let mut s = status();
            s["ok"] = json!(ok);
            s
        };
        if std::mem::replace(&mut lock(&STATE).1, true) {
            return with(false);
        }
        let r = if later {
            luna::call("luna://com.webos.settingsservice/setSystemSettings", json!({"category":"picture","settings":{"scheduledPixelCleaning":"on"}}))
        } else {
            luna::call("luna://com.webos.service.oledepl/setPixelRefresherMode", json!({"mode":"start_now"}))
        };
        let ok = luna::done(&r);
        if ok && !later {
            record("requestedAt")
        }
        lock(&STATE).1 = false;
        with(ok)
    }
}

/* When an input in game mode closes, the TV shows what comes next as "default input, game signal" for some 0.2 s. That moment has a
   picture mode of its own, Game by LG's default: Home came up in its brightness and fell back. With Home's mode there too nothing is
   left to see. Only that one stored mode changes, never an input's. */
pub mod steady {
    use super::*;
    fn moment() -> Value {
        json!({"input":"default","dynamicRange":"sdrALLM"})
    }
    fn mode(dimension: Value) -> String {
        let s = luna::settings(json!({"category":"picture","keys":["pictureMode"],"dimension":dimension}));
        s["pictureMode"].as_str().unwrap_or("").to_owned()
    }
    fn set(to: &str) -> bool {
        let r = luna::call("luna://com.webos.settingsservice/setSystemSettings", json!({"category":"picture","dimension":moment(),"settings":{"pictureMode":to}}));
        r["returnValue"] != false
    }
    /// Home's picture mode was changed on Home.
    pub fn follow() {
        if store::remembered("momentPictureOff") != true {
            spawn(keep)
        }
    }
    pub fn keep() {
        static ONE: Mutex<()> = Mutex::new(());
        let Ok(_one) = ONE.try_lock() else { return };
        let (home, now) = (mode(json!({"input":"default","dynamicRange":"sdr"})), mode(moment()));
        if home.is_empty() || now.is_empty() || home == now {
            return;
        }
        // What it was before is kept, for "Undo all changes made here".
        store::state(|s| if s.contains_key("momentPictureWas") { false } else { s.insert("momentPictureWas".into(), json!(now)); true });
        let ok = set(&home);
        log!("picture between a game input and Home: {now} -> {home}{}", if ok { "" } else { " refused" })
    }
    pub fn restore(was: &str) -> bool {
        let ok = set(was);
        log!("picture between a game input and Home: back to {was}{}", if ok { "" } else { " refused" });
        ok
    }
}

/// An empty file in memory over a program: LG's bus then has nothing to start. Nothing of the TV's is changed, and a restart takes it away.
pub mod cover {
    use super::*;
    #[derive(PartialEq, Clone, Copy, Debug)]
    pub enum State { Missing, Clear, Blocked, Foreign }
    pub fn state(program: &str, cover: &str) -> State {
        let Ok(at) = fs::symlink_metadata(program) else { return State::Missing };
        if !at.is_file() {
            return State::Missing;
        }
        let mounts = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        if !mounts.lines().any(|l| l.split(' ').nth(4) == Some(program)) {
            return State::Clear;
        }
        let ours = fs::symlink_metadata(cover).is_ok_and(|c| c.is_file() && c.dev() == at.dev() && c.ino() == at.ino());
        if ours && at.uid() == 0 && at.len() == 0 && at.mode() & 0o333 == 0 { State::Blocked } else { State::Foreign }
    }
    /// Covers or frees the program. Whether it is as asked for.
    pub fn hold(program: &str, cover: &str, off: bool) -> Result<bool, String> {
        let before = state(program, cover);
        if before == State::Missing {
            return Ok(true);
        }
        if before == if off { State::Clear } else { State::Blocked } {
            let r = if off {
                if fs::symlink_metadata(cover).is_err() {
                    fs::OpenOptions::new().write(true).create_new(true).mode(0o400).open(cover).map_err(|e| e.to_string())?;
                }
                run("/usr/bin/mount", &["--bind", cover, program], 3000)
            } else {
                run("/usr/bin/umount", &[program], 3000)
            };
            if !r.ok {
                return Err(r.err.lines().next().unwrap_or("?").into());
            }
        }
        Ok(state(program, cover) == if off { State::Blocked } else { State::Clear })
    }
}
/// The old DVB tuner starts on demand even when Live TV is blocked. Only where the owner asked for it (block-legacy-dvb).
pub fn block_tuner(blocked: bool) -> Result<bool, String> {
    const PROGRAM: &str = "/usr/sbin/legacy-broadcast-dvb";
    const COVER: &str = "/run/aurora-legacy-dvb.block";
    let wanted = blocked && store::base().join("block-legacy-dvb").exists();
    if !wanted && !Path::new(COVER).exists() {
        return Ok(false);
    }
    if wanted && cover::state(PROGRAM, COVER) != cover::State::Blocked {
        let profile: Value = fs::read("/tmp/var/run/tvconfig/nyx/tv.nyx.json").ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        if profile["tv.nyx"]["tvBroadcastSystem"] != "DVB" {
            return Err("No DVB profile".into());
        }
    }
    if !cover::hold(PROGRAM, COVER, wanted)? {
        return Err("the DVB program is not as asked for".into());
    }
    Ok(wanted)
}

/* LG's developer mode opens everything under /media/developer to every app at each boot (/etc/init/devmode.conf). The service takes the
   right to write from others again in its own folder, and what is private from view. Links are never followed. */
pub mod own_files {
    use super::*;
    fn private(name: &str, folder: bool) -> bool {
        if folder {
            re!(r"^(?:backups|reports|logs|rollback-.*|\.verify.*)$").is_match(name)
        } else {
            re!(r"^(?:plex\.json|tmdb\.key|github-report-token|app-local-key|settings.*\.json|tv-settings.*\.json|state\.json|watched-library\.json|lan-peers\.json|scarlet-(?:titles|list-|shelves-).*\.json)(?:\.bak|\.tmp|\.damaged)?$").is_match(name)
        }
    }
    fn walk(dir: &Path, top: bool, all: bool, changed: &mut usize) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_dir() && !kind.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let opened = fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(entry.path());
            if let Ok((file, mode)) = opened.and_then(|f| { let m = f.metadata()?.mode() & 0o777; Ok((f, m)) }) {
                let next = mode & if top && private(&name, kind.is_dir()) { 0o700 } else { 0o755 };
                if next != mode && file.set_permissions(fs::Permissions::from_mode(next)).is_ok() {
                    *changed += 1
                }
            }
            // Thousands of pictures, at the busiest moment of a start: they have time.
            if kind.is_dir() && (all || !top || !matches!(name.as_str(), "plex-cache" | "wallpaper")) {
                walk(&entry.path(), false, all, changed)
            }
        }
    }
    pub fn close(folder: &Path, all: bool) -> usize {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = lock(&ONE);
        let mut changed = 0;
        if let Ok(m) = fs::symlink_metadata(folder) {
            if m.mode() & 0o022 != 0 {
                let _ = fs::set_permissions(folder, fs::Permissions::from_mode(m.mode() & 0o755));
            }
        }
        walk(folder, true, all, &mut changed);
        if changed > 0 {
            log!("own files closed to other apps: {changed}")
        }
        changed
    }
    /// LG's script may run after this service: twice more in the first minutes after a boot.
    pub fn start() {
        spawn(|| {
            close(store::base(), false);
        });
        let times: &[u64] = if uptime() < 600. { &[60, 300] } else { &[60] };
        for s in times {
            after(s * 1000, || {
                close(store::base(), true);
            });
        }
    }
    #[cfg(test)]
    #[test]
    fn only_what_is_open_changes() {
        let dir = std::env::temp_dir().join(format!("own-{}", std::process::id()));
        fs::create_dir_all(dir.join("logs")).unwrap();
        fs::create_dir_all(dir.join("plex-cache")).unwrap();
        for f in ["plex.json", "aurorad.js", "plex-cache/a.jpg"] {
            fs::write(dir.join(f), "x").unwrap();
            fs::set_permissions(dir.join(f), fs::Permissions::from_mode(0o777)).unwrap();
        }
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o777)).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", dir.join("settings.json")).unwrap();
        let before = fs::metadata("/etc/passwd").unwrap().mode();
        let mode = |f: &str| fs::metadata(dir.join(f)).unwrap().mode() & 0o777;
        close(&dir, false);
        assert_eq!((mode("plex.json"), mode("aurorad.js"), mode("plex-cache/a.jpg"), mode("")), (0o700, 0o755, 0o777, 0o755));
        close(&dir, true);
        assert_eq!(mode("plex-cache/a.jpg"), 0o755);
        assert_eq!(close(&dir, true), 0);
        assert_eq!(fs::metadata("/etc/passwd").unwrap().mode(), before);
        fs::remove_dir_all(dir).unwrap();
    }
}
/// The TV itself, for the page Info: what does not change while it runs is asked once.
pub fn about() -> Value {
    static KEPT: Mutex<Value> = Mutex::new(Value::Null);
    let mut kept = lock(&KEPT);
    if kept.is_null() {
        let r = luna::call_for("luna://com.webos.service.tv.systemproperty/getSystemInfo", json!({"keys":["modelName","firmwareVersion","sdkVersion"]}), 3000);
        if luna::done(&r) {
            *kept = json!({"model":r["modelName"].as_str().unwrap_or("").split('.').next(),"software":r["firmwareVersion"],"webos":r["sdkVersion"]})
        }
    }
    let mut v = if kept.is_null() { json!({}) } else { kept.clone() };
    drop(kept);
    let hours = luna::call_for("luna://com.webos.service.panelcontroller/getPanelUsageTime", json!({"subscribe":false}), 2000);
    // LG counts in units of ten minutes.
    v["hours"] = hours["panelUsageTime"].as_i64().map_or(Value::Null, |t| json!(t / 6));
    v["address"] = json!(crate::core::address());
    v
}
/// The time as the log writes it, for reports.
pub fn stamp() -> String {
    iso(unix_ms())
}
