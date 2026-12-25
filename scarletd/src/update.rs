//! Scarlet updates itself from the releases of its own repository on GitHub (the owner, 2026-12-25; before that tv/updater.js did it for
//! Aurora). A release holds one archive with everything a deploy brings, and a small file that says its version, size and SHA-256. Nothing is
//! installed that does not match it, that comes from another address, or that is not newer. The archive goes the way of a deploy:
//! apply-update.sh, then install.sh, which keeps what is on the screen.
use crate::{apps, base::{self, lock, sleep, spawn}, core, home, log, net::{self, Url}, places::SCARLET, store};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{Read, Write}, os::unix::process::CommandExt, process::{Command, Stdio}, sync::Mutex};

const RELEASES: &str = "https://api.github.com/repos/Kurrokin/scarlet/releases/latest";
const FILES: &str = "https://github.com/Kurrokin/scarlet/releases/download/";
const STATE: &str = "update-state.json";
const LIMIT: u64 = 180 << 20;
const DAY: u64 = 24 * 3600 * 1000;

pub fn version() -> String {
    store::json("release.json")["version"].as_str().unwrap_or(env!("CARGO_PKG_VERSION")).to_owned()
}
fn parts(v: &str) -> Option<[u32; 3]> {
    let mut n = v.split('.').map(|p| p.parse().ok().filter(|_| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())));
    let all = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(all)
}
fn newer(there: &str, here: &str) -> bool {
    matches!((parts(there), parts(here)), (Some(a), Some(b)) if a > b)
}
fn note(v: Value) {
    store::save(STATE, &v);
}
pub fn status() -> Value {
    let mut v = json!({"configured":true,"current":version()});
    let known = store::object(STATE);
    // What was found once is old news when this service is that version already.
    let latest = known.get("latest").and_then(Value::as_str).unwrap_or("").to_owned();
    v.as_object_mut().unwrap().extend(known);
    v["available"] = json!(newer(&latest, &version()));
    v
}
struct Release {
    version: String,
    url: String,
    size: u64,
    sha256: String,
}
fn ask(url: &str, ms: u64) -> Result<net::Reply, String> {
    let url = Url::parse(url).filter(|u| u.https).ok_or("Bad address")?;
    let headers = vec![("User-Agent", "Scarlet-updater".to_owned()), ("Accept", "application/octet-stream, application/vnd.github+json".to_owned())];
    let r = net::open(net::Ask { headers, ms, public: true, hops: 4, ..net::Ask::get(url) })?;
    match r.status {
        200 => Ok(r),
        404 => Err("There is no release on GitHub yet".into()),
        403 | 429 => Err("GitHub asks to wait. Try again in an hour".into()),
        n => Err(format!("GitHub answered {n}")),
    }
}
/// What a release says about itself, when all of it fits together.
fn read(release: &Value, about: &Value) -> Option<Release> {
    let version = about["version"].as_str().filter(|v| parts(v).is_some())?;
    let file = about["file"].as_str().filter(|f| *f == format!("aurora-update-{version}.tar.gz"))?;
    let size = about["size"].as_u64().filter(|n| (1..=LIMIT).contains(n))?;
    let sha256 = about["sha256"].as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let there = store::list(&release["assets"]).iter().any(|a| a["name"] == file && a["size"] == size);
    (release["tag_name"] == format!("v{version}") && release["draft"] != true && release["prerelease"] != true && there)
        .then(|| Release { version: version.into(), url: format!("{FILES}v{version}/{file}"), size, sha256: sha256.to_ascii_lowercase() })
}
fn latest() -> Result<Release, String> {
    let json = |url: &str| -> Result<Value, String> { serde_json::from_slice(&ask(url, 20_000)?.bytes(2 << 20)?).map_err(|_| "GitHub gave an answer that cannot be read".to_owned()) };
    let release = json(RELEASES)?;
    let tag = release["tag_name"].as_str().filter(|t| t.strip_prefix('v').is_some_and(|v| parts(v).is_some())).ok_or("The release has no version")?;
    read(&release, &json(&format!("{FILES}{tag}/aurora-update.json"))?).ok_or_else(|| "The release does not fit together".to_owned())
}
static ONE: Mutex<()> = Mutex::new(());
/// Looks for a newer version. Nothing is installed.
pub fn check() -> Value {
    let Ok(_one) = ONE.try_lock() else { return status() };
    let at = base::unix_ms();
    note(match latest() {
        Ok(r) => json!({"phase":"ready","latest":r.version,"at":at}),
        Err(e) => {
            log!("update: {e}");
            json!({"phase":"error","error":e,"latest":store::json(STATE)["latest"],"at":at})
        }
    });
    status()
}
/// Loads the newest version and puts it in. The answer comes at once; how far it is stands in the state.
pub fn install() -> Value {
    if ONE.try_lock().is_ok() {
        note(json!({"phase":"downloading","latest":store::json(STATE)["latest"],"at":base::unix_ms()}));
        spawn(|| {
            let _one = lock(&ONE);
            if let Err(e) = fetch_and_apply() {
                log!("update: {e}");
                note(json!({"phase":"error","error":e,"latest":store::json(STATE)["latest"],"at":base::unix_ms()}))
            }
        })
    }
    status()
}
/// Only files and folders of a deploy, nothing linked and nothing that climbs out of its folder.
fn sound(names: &str, listing: &str) -> bool {
    let names: Vec<_> = names.lines().filter(|l| !l.is_empty()).collect();
    !names.is_empty()
        && names.iter().all(|n| ["app", "tv", "dist"].iter().any(|d| n.strip_prefix(d).is_some_and(|r| r.is_empty() || r.starts_with('/'))) && !n.split('/').any(|p| p == "..") && !n.contains('\\'))
        && listing.lines().filter(|l| !l.is_empty()).all(|l| l.starts_with(['-', 'd']))
}
fn fetch_and_apply() -> Result<(), String> {
    let r = latest()?;
    if !newer(&r.version, &version()) {
        note(json!({"phase":"ready","latest":r.version,"at":base::unix_ms()}));
        return Ok(());
    }
    log!("update: loading {}", r.version);
    let archive = store::base().join("update-verified.tar.gz");
    let gone = |e: String| {
        let _ = std::fs::remove_file(&archive);
        e
    };
    let mut from = ask(&r.url, 30_000)?;
    from.no_deadline();
    let mut to = std::fs::File::create(&archive).map_err(|e| e.to_string())?;
    let (mut hash, mut size, mut piece) = (Sha256::new(), 0u64, vec![0u8; 64 << 10]);
    loop {
        let n = from.read(&mut piece).map_err(|_| gone("The connection broke while loading. Try again".into()))?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > r.size {
            return Err(gone("The file is larger than the release says".into()));
        }
        hash.update(&piece[..n]);
        to.write_all(&piece[..n]).map_err(|_| gone("The TV has no room for the update".into()))?
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != r.size || digest != r.sha256 {
        return Err(gone("The file is not the one of the release. Nothing was installed".into()));
    }
    drop(to);
    let path = archive.to_string_lossy().into_owned();
    let (names, listing) = (base::run("tar", &["-tzf", &path], 120_000), base::run("tar", &["-tvzf", &path], 120_000));
    if !names.ok || !listing.ok || !sound(&names.out, &listing.out) {
        return Err(gone("The archive holds something that does not belong there".into()));
    }
    note(json!({"phase":"installing","latest":r.version,"home":core::front() == SCARLET,"at":base::unix_ms()}));
    log!("update: installing {}", r.version);
    // On its own: this service ends and starts again while it runs.
    let out = std::fs::File::create(store::base().join("update.log")).map_err(|e| e.to_string())?;
    let mut run = Command::new("/bin/sh");
    run.arg(store::base().join("apply-update.sh")).arg(&archive).stdin(Stdio::null()).stderr(out.try_clone().map_err(|e| e.to_string())?).stdout(out);
    unsafe {
        run.pre_exec(|| {
            // This service keeps SIGTERM for one thread, and a child inherits that: the installer could not end its own listeners.
            let mut none: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut none);
            libc::pthread_sigmask(libc::SIG_SETMASK, &none, std::ptr::null_mut());
            libc::setsid();
            Ok(())
        });
    }
    let done = run.spawn().and_then(|mut c| c.wait()).map_err(|e| gone(e.to_string()))?;
    // Still here: nothing replaced this service.
    if done.success() { Ok(()) } else { Err("The update did not go in. What was there goes on running".into()) }
}
/// After a start: an update that just went in is finished, Scarlet's own app included; and once a day it looks for a new one.
pub fn start() {
    let was = store::json(STATE);
    if was["phase"] == "installing" || was["phase"] == "downloading" {
        if was["latest"] == version().as_str() {
            note(json!({"phase":"complete","latest":version(),"at":base::unix_ms()}));
            log!("update: {} is in", version());
            spawn(move || {
                // The installer is still at work on the other apps.
                sleep(20_000);
                // Only over Scarlet itself: the viewer may have gone on to an input meanwhile.
                let home = was["home"] == true && ["", SCARLET].contains(&core::read_front().unwrap_or_else(core::front).as_str()) && !crate::saver::running();
                match apps::install_scarlet(home) {
                    Ok((true, _)) if home => drop(home::launch(SCARLET, json!({}), 5000)),
                    Ok(_) => {}
                    Err(e) => {
                        log!("update: Scarlet's app did not go in: {e}");
                        if home && core::read_front().as_deref() == Some("") {
                            home::launch(SCARLET, json!({}), 5000);
                        }
                    }
                }
            })
        } else {
            note(json!({"phase":"error","error":"The update stopped before it was done. Try again","latest":was["latest"],"at":base::unix_ms()}))
        }
    }
    spawn(|| {
        sleep(10 * 60_000);
        loop {
            if core::awake() && base::unix_ms() - store::json(STATE)["at"].as_i64().unwrap_or(0) > DAY as i64 {
                check();
            }
            sleep(3600_000)
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_newer_version() {
        assert!(newer("3.3.0", "3.2.9") && newer("3.10.0", "3.9.0") && !newer("3.2.0", "3.2.0") && !newer("3.1.9", "3.2.0"));
        for bad in ["", "3", "3.2", "3.2.0.1", "3.2.x", "v3.2.0", "3..0", "+3.2.0", "3.2.-1"] {
            assert!(parts(bad).is_none() && !newer(bad, "1.0.0"), "{bad}")
        }
    }
    #[test]
    fn a_release_has_to_fit_together() {
        let sha = "a".repeat(64);
        let about = json!({"version":"3.3.0","file":"aurora-update-3.3.0.tar.gz","size":5,"sha256":sha});
        let release = json!({"tag_name":"v3.3.0","draft":false,"prerelease":false,"assets":[{"name":"aurora-update-3.3.0.tar.gz","size":5,"browser_download_url":"https://evil.example/x"}]});
        let r = read(&release, &about).unwrap();
        assert_eq!(r.url, "https://github.com/Kurrokin/scarlet/releases/download/v3.3.0/aurora-update-3.3.0.tar.gz", "never the address out of the answer");
        for (key, v) in [("version", json!("3.3.1")), ("file", json!("../x.tar.gz")), ("size", json!(6)), ("size", json!(0)), ("sha256", json!("zz"))] {
            let mut b = about.clone();
            b[key] = v;
            assert!(read(&release, &b).is_none(), "{key}")
        }
        for (key, v) in [("tag_name", json!("v3.2.0")), ("draft", json!(true)), ("prerelease", json!(true)), ("assets", json!([]))] {
            let mut r = release.clone();
            r[key] = v;
            assert!(read(&r, &about).is_none(), "{key}")
        }
    }
    #[test]
    fn an_archive_is_a_deploy_and_nothing_else() {
        let list = "-rw-r--r-- x\ndrwxr-xr-x y";
        assert!(sound("app/\napp/a.js\ntv/b\ndist/panel/scarlet-panel", list));
        for bad in ["", "etc/passwd", "/app/x", "app/../../etc/x", "apple/x", "tv\\x"] {
            assert!(!sound(bad, list), "{bad}")
        }
        assert!(!sound("app/x", "lrwxrwxrwx app/x -> /etc") && !sound("app/x", "hrw-r--r-- app/x"));
    }
}
