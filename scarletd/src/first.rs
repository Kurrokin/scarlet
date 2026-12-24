//! The first time Scarlet comes to a TV (the owner, 2026-12-24), from wherever it was installed: the YouTube app that is made for it comes
//! with it, in place of any other YouTube, and Aurora goes when it was there. An Aurora without Scarlet is a TV without Scarlet.
//! Whoever installs Scarlet writes the note (apps::install_scarlet, tv/aurorad.js) when it was not there before; the work is done here once
//! Scarlet really stands on the screen, so that a Scarlet that does not start takes nothing away.
use crate::{apps, base::{lock, now, sleep, spawn, unix_ms}, core::{self, core, LAUNCHER}, log, luna, places::SCARLET, store::{self, list}};
use serde_json::{json, Value};
use std::sync::Mutex;

const NOTE: &str = "kits/first.json";
const YOUTUBE: &str = "youtube.leanback.v4";
/// The package in extras/youtube. Nothing is taken away for one that is not whole.
const DIGEST: &str = "9c4f1dd0b04fd712adb6a9a1c5838da49b1003cd96de8354c10467b52d73259d";
const DEVELOPER: &str = "/media/developer/apps/usr/palm/applications/";
/// Scarlet was not on this TV until now.
pub fn note() {
    store::save(NOTE, &json!({"at":unix_ms(),"tries":0}));
    log!("Scarlet is new on this TV");
}
fn word(a: &Value, k: &str) -> String {
    a[k].as_str().unwrap_or("").to_lowercase()
}
/// YouTube itself, LG's or anybody's. Its sisters (Kids, Music, TV) are other apps and stay.
fn is_youtube(a: &Value) -> bool {
    let (id, title) = (word(a, "id"), word(a, "title"));
    let name = |t: &str| t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    let (ids, words) = (name(&id), name(&title));
    let has = |w: &str| ids.iter().any(|x| x == w) || words.iter().any(|x| x == w);
    if ["kids", "music", "ytv", "unplugged", "studio"].iter().any(|w| has(w)) || title.trim() == "youtube tv" {
        return false;
    }
    id == YOUTUBE || ["youtube", "smarttube", "smarttubenext"].iter().any(|w| has(w))
}
/// The version of the package that came with Scarlet.
fn package() -> Option<(std::path::PathBuf, String)> {
    let mut all: Vec<_> = std::fs::read_dir(store::base().join("kits")).ok()?.flatten().filter_map(|f| {
        let version = f.file_name().to_str()?.strip_prefix("youtube.leanback.v4_")?.strip_suffix("_all.ipk")?.to_owned();
        Some((f.path(), version))
    }).collect();
    all.sort();
    let newest = all.pop()?;
    if std::fs::read(&newest.0).is_ok_and(|b| crate::base::sha256(&b) == DIGEST) {
        return Some(newest);
    }
    log!("first install: the YouTube package is not whole, YouTube stays as it is");
    None
}
/// Exactly the app of the package: the same ID and version, installed as ours would be.
fn is_ours(a: &Value, version: &str) -> bool {
    a["id"] == YOUTUBE && a["version"] == version && a["folderPath"] == format!("{DEVELOPER}{YOUTUBE}") && word(a, "vendor") == "webosbrew.org"
}
fn installed() -> Option<Vec<Value>> {
    let r = luna::call_for("luna://com.webos.applicationManager/listApps", json!({}), 8000);
    r["apps"].is_array().then(|| list(&r["apps"]).to_vec())
}
/// Takes an app away and waits until it is gone. The owner asked for it (TASKS.md 37): on a first install, LG's YouTube and Aurora too.
fn remove(a: &Value) -> bool {
    let id = a["id"].as_str().unwrap_or("");
    let how = if a["folderPath"].as_str().is_some_and(|p| p.starts_with(DEVELOPER)) { "dev/remove" } else { "remove" };
    if !luna::done(&luna::call_for(&format!("luna://com.webos.appInstallService/{how}"), json!({"id":id}), 10_000)) {
        log!("first install: {id} cannot be removed");
        return false;
    }
    let end = now() + 25_000.;
    while now() < end {
        sleep(700);
        if installed().is_some_and(|all| !all.iter().any(|x| x["id"] == id && x["folderPath"] == a["folderPath"])) {
            apps::forget();
            log!("first install: {id} removed");
            return true;
        }
    }
    log!("first install: the TV did not confirm that {id} is gone");
    false
}
/// Everything that is to do. True when nothing is left.
fn work() -> bool {
    let Some(all) = installed() else { return false };
    let mut done = true;
    if let Some((file, version)) = package() {
        let ours = all.iter().any(|a| is_ours(a, &version));
        for a in all.iter().filter(|a| is_youtube(a) && !is_ours(a, &version)) {
            if core::front() == a["id"].as_str().unwrap_or("") {
                return false;
            }
            // One that is part of the TV cannot go: ours is still tried.
            if a["removable"] == true && a["systemApp"] != true {
                done &= remove(a)
            }
        }
        // Also when an old one would not go: that is tried again.
        if !ours {
            match apps::install(YOUTUBE, &file) {
                Ok(()) => log!("first install: YouTube {version} installed"),
                Err(e) => {
                    log!("first install: YouTube: {e}");
                    done = false
                }
            }
        }
    }
    if let Some(aurora) = all.iter().find(|a| a["id"] == LAUNCHER) {
        if core::front() == LAUNCHER {
            return false;
        }
        core::close(LAUNCHER, "Scarlet takes its place");
        done &= remove(aurora)
    }
    done
}
/// Looks for the note: at the start of the service, and after Scarlet was installed.
pub fn start() {
    static BUSY: Mutex<bool> = Mutex::new(false);
    if store::json(NOTE)["at"].is_null() || std::mem::replace(&mut *lock(&BUSY), true) {
        return;
    }
    spawn(|| {
        // Scarlet has asked for its buttons for a while: it stands.
        let mut good = 0;
        for _ in 0..600 {
            sleep(1000);
            good = if core::front() == SCARLET && now() - core().scarlet_seen < 12_000. { good + 1 } else { 0 };
            if good >= 15 {
                break;
            }
        }
        if good >= 15 {
            let tries = store::json(NOTE)["tries"].as_i64().unwrap_or(0) + 1;
            // What does not work five times is left as it is.
            if work() || tries >= 5 {
                let _ = std::fs::remove_file(store::base().join(NOTE));
            } else {
                store::save(NOTE, &json!({"at":unix_ms(),"tries":tries}));
            }
        }
        *lock(&BUSY) = false
    })
}
#[cfg(test)]
#[test]
fn which_apps_are_youtube() {
    let app = |id: &str, title: &str| json!({"id":id,"title":title});
    for (id, title) in [("youtube.leanback.v4", "YouTube"), ("youtube.leanback.v4", "YouTube AdFree"), ("org.example.ytaf", "YouTube Ad-Free"), ("com.example.smarttube", "SmartTube")] {
        assert!(is_youtube(&app(id, title)), "{title}")
    }
    for (id, title) in [("youtube.leanback.kids.v4", "YouTube Kids"), ("youtube.leanback.ytv.v1", "YouTube TV"), ("youtube.leanback.music.v4", "YouTube Music"), ("netflix", "Netflix"), ("com.aurora.scarlet", "Scarlet"), (LAUNCHER, "Aurora")] {
        assert!(!is_youtube(&app(id, title)), "{title}")
    }
    let ours = json!({"id":YOUTUBE,"version":"0.5.3","vendor":"webosbrew.org","folderPath":format!("{DEVELOPER}{YOUTUBE}")});
    let with = |k: &str, v: &str| { let mut a = ours.clone(); a[k] = json!(v); a };
    assert!(is_ours(&ours, "0.5.3"));
    for other in [with("version", "0.5.2"), with("folderPath", "/media/cryptofs/apps/usr/palm/applications/youtube.leanback.v4"), with("vendor", "Google"), with("id", "x")] {
        assert!(!is_ours(&other, "0.5.3"))
    }
}
