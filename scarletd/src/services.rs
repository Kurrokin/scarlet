//! LG background services: which exist, run or are held down, and holding them down (tv/services.js).
use crate::{base::{lock, run}, log, store::{json, list, strings, tables}};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::Path, sync::Mutex};

fn any(files: &[String]) -> bool {
    files.iter().any(|f| Path::new(f).exists())
}
fn exists(item: &Value) -> bool {
    if let Some(unit) = item["unit"].as_str() {
        if any(&["/bin/systemctl".into(), "/usr/bin/systemctl".into()])
            && any(&["/etc", "/lib", "/usr/lib"].map(|d| format!("{d}/systemd/system/{unit}")))
        {
            return true;
        }
    }
    if let Some(job) = item["upstart"].as_str() {
        if any(&["/sbin/initctl".into(), "/usr/sbin/initctl".into()])
            && any(&[format!("/etc/init/{job}.conf")])
        {
            return true;
        }
    }
    item["stub"].as_str().is_some_and(|f| Path::new(f).exists())
}
fn running() -> HashSet<&'static str> {
    processes().into_iter().map(|p| p.1).collect()
}
/// The processes of the services by number and id: by program, or for a JavaScript service by the folder it was started with.
fn processes() -> Vec<(i32, &'static str)> {
    let catalog = list(&tables()["services"]);
    let mut found = vec![];
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let dir = entry.path();
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        let Ok(exe) = fs::read_link(dir.join("exe")) else {
            continue;
        };
        let Some(name) = exe.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let host = matches!(name, "node" | "run-js-service");
        for item in catalog {
            let on = match (item["bin"].as_str(), item["cmd"].as_str()) {
                (Some(bin), _) => bin == name,
                (_, Some(cmd)) if host => fs::read(dir.join("cmdline")).is_ok_and(|line| {
                    line.split(|b| *b == 0).any(|arg| {
                        arg.strip_prefix(cmd.as_bytes())
                            .is_some_and(|rest| rest.is_empty() || rest[0] == b'/')
                    })
                }),
                _ => false,
            };
            if on {
                found.extend(item["id"].as_str().map(|id| (pid, id)));
            }
        }
    }
    found
}
pub fn status() -> Value {
    let held = json("services-disabled.json");
    let running = running();
    list(&tables()["services"])
        .iter()
        .map(|c| {
            let id = c["id"].as_str().unwrap_or_default();
            json!({"id":id,"title":c["title"],"desc":c["desc"],"recommended":c["recommended"],"present":exists(c),
                "running":running.contains(id),"disabled":strings(&held).any(|h| h == id)})
        })
        .collect()
}

/* ---- held down: a mask in memory, or an empty program over the service's own. Both are gone after a restart of the TV. ---- */
const HELD: &str = "services-disabled.json";
const MASKS: &str = "/run/systemd/transient";
fn held_list() -> Vec<String> {
    strings(&json(HELD)).map(str::to_owned).collect()
}
pub fn held(id: &str) -> bool {
    held_list().iter().any(|h| h == id)
}
fn item(id: &str) -> Option<&'static Value> {
    list(&tables()["services"]).iter().find(|i| i["id"] == id)
}
fn name(i: &Value) -> &str {
    i["id"].as_str().unwrap_or("?")
}
fn stubbed(program: &str) -> bool {
    let at = program.replace(' ', "\\040");
    fs::read_to_string("/proc/self/mountinfo").is_ok_and(|t| t.lines().any(|l| l.split(' ').nth(4) == Some(&at)))
}
fn masked(i: &Value) -> bool {
    match (i["stub"].as_str(), i["unit"].as_str()) {
        (Some(p), _) => stubbed(p),
        (_, Some(u)) => fs::symlink_metadata(Path::new(MASKS).join(u)).is_ok(),
        _ => false,
    }
}
fn stub(i: &Value, program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if stubbed(program) {
        return true;
    }
    let (kind, text, mode) = if i["stubKind"] == "js" {
        ("js", "// Aurora: held down. Unmount this file to restore the original service.\nprocess.exit(0);\n", 0o644)
    } else {
        ("sh", "#!/bin/sh\n# Aurora: held down. Unmount this file to restore the original program.\nexit 0\n", 0o755)
    };
    let file = crate::store::base().join("stubs").join(format!("held-down.{kind}"));
    if fs::read_to_string(&file).ok().as_deref() != Some(text) {
        let _ = fs::create_dir_all(file.parent().unwrap());
        if fs::write(&file, text).and_then(|()| fs::set_permissions(&file, fs::Permissions::from_mode(mode))).is_err() {
            return false;
        }
    }
    let r = run("/bin/mount", &["--bind", &file.to_string_lossy(), program], 8000);
    if !r.ok {
        log!("could not hold down {}: {}", name(i), r.err.trim())
    }
    r.ok
}
/// The processes of these services, looked up right before each signal: a number can belong to another program a moment later.
fn end(items: &[&Value], signal: i32) -> bool {
    let mut any = false;
    for (pid, id) in processes() {
        if items.iter().any(|i| name(i) == id) {
            any |= unsafe { libc::kill(pid, signal) } == 0;
            if signal == libc::SIGKILL {
                log!("{id} did not stop, killed")
            }
        }
    }
    any
}
/// Masks into force: one reload and one stop for all the new ones. Never without need: after each reload LG's lsm-ready.service stops
/// and starts the web engine, and YouTube, or any other web app, ends in the middle of a video (2026-12-25). LG starts its uploader
/// again after every standby although it is masked; then only its process is ended.
/// `may` false: a web app is open. A new mask is in place then and the service is stopped; systemd reads the mask with a later reload.
fn enforce(new: &[&str], old: &[&str], may: bool, mut ctl: impl FnMut(&[&str]) -> String) {
    if !may {
        if !new.is_empty() {
            ctl(&[&["stop"], new].concat());
        }
        return;
    }
    let mut units = new.to_vec();
    if !old.is_empty() {
        // A mask from before that systemd has not read yet: the service was cut off between the two.
        let told = ctl(&[&["show", "--no-pager", "--property=Id,LoadState"], old].concat());
        units.extend(old.iter().filter(|u| {
            told.split("\n\n").any(|b| b.lines().any(|l| l.strip_prefix("Id=") == Some(**u)) && b.lines().any(|l| l == "LoadState=loaded"))
        }))
    }
    if !units.is_empty() {
        ctl(&["daemon-reload"]);
        units.insert(0, "stop");
        ctl(&units);
    }
}
/// `may`: a reload is allowed now.
fn hold_down(items: Vec<&'static Value>, may: bool) -> Vec<&'static Value> {
    let (mut new, mut old, mut held) = (vec![], vec![], vec![]);
    for i in items {
        if let Some(p) = i["stub"].as_str() {
            if stub(i, p) {
                held.push(i)
            }
            continue;
        }
        if let Some(u) = i["unit"].as_str() {
            let mask = Path::new(MASKS).join(u);
            let _ = fs::create_dir_all(MASKS);
            if fs::symlink_metadata(&mask).is_ok() {
                old.push(u)
            } else if std::os::unix::fs::symlink("/dev/null", &mask).is_ok() {
                new.push(u)
            } else {
                log!("could not mask {}", name(i));
                continue;
            }
        }
        held.push(i)
    }
    enforce(&new, &old, may, |a| run("systemctl", a, 12_000).out);
    for job in held.iter().filter_map(|i| i["upstart"].as_str()) {
        run("/sbin/initctl", &["stop", job], 8000);
    }
    if !held.is_empty() && end(&held, libc::SIGTERM) {
        crate::base::sleep(3000);
        end(&held, libc::SIGKILL);
    }
    held
}
fn release(i: &Value) -> bool {
    if let Some(p) = i["stub"].as_str() {
        for n in 0..5 {
            if !stubbed(p) {
                return true;
            }
            let args: &[&str] = if n < 4 { &[p] } else { &["-l", p] };
            run("/bin/umount", args, 8000);
        }
        return !stubbed(p);
    }
    if let Some(u) = i["unit"].as_str() {
        let mask = Path::new(MASKS).join(u);
        if fs::symlink_metadata(&mask).is_ok() && fs::remove_file(&mask).is_err() {
            return false;
        }
        // systemd never read a mask that was made while a web app was open: nothing to take back.
        if !run("systemctl", &["show", "--no-pager", "--property=LoadState", u], 4500).out.contains("LoadState=loaded") {
            run("systemctl", &["daemon-reload"], 12_000);
        }
    }
    true
}
static ONE: Mutex<()> = Mutex::new(());
const UNSAVED: &str = "changed now, but could not save the choice for the next boot";
pub fn set(id: &str, on: bool) -> Value {
    let _one = lock(&ONE);
    let no = |title: &Value, why: &str| json!({"ok":false,"id":id,"title":title,"error":why});
    let Some(i) = item(id) else { return no(&json!(id), "unknown service") };
    if !exists(i) {
        return no(&i["title"], "this TV does not have it");
    }
    let mut off = held_list();
    off.retain(|h| h != id);
    let done = if on { release(i) } else {
        off.push(id.into());
        hold_down(vec![i], !crate::core::web_waits()).len() == 1
    };
    if !done {
        return no(&i["title"], "could not change it");
    }
    if !crate::store::save(HELD, &json!(off)) {
        return no(&i["title"], UNSAVED);
    }
    log!("{id} {}", if on { "allowed to run" } else { "held down" });
    json!({"ok":true,"id":id,"title":i["title"],"disabled":!on})
}
pub fn recommended() -> Vec<Value> {
    let _one = lock(&ONE);
    let items: Vec<&Value> = list(&tables()["services"]).iter().filter(|i| i["recommended"] == true && exists(i)).collect();
    let held: Vec<&str> = hold_down(items.clone(), !crate::core::web_waits()).into_iter().map(name).collect();
    let mut off = held_list();
    off.retain(|h| !held.contains(&h.as_str()));
    off.extend(held.iter().map(|h| (*h).to_owned()));
    let saved = held.is_empty() || crate::store::save(HELD, &json!(off));
    items.iter().map(|i| {
        let id = name(i);
        if !held.contains(&id) {
            json!({"ok":false,"id":id,"title":i["title"],"error":"could not change it"})
        } else if saved {
            json!({"ok":true,"id":id,"title":i["title"],"disabled":true})
        } else {
            json!({"ok":false,"id":id,"title":i["title"],"error":UNSAVED})
        }
    }).collect()
}
/// At the start and every few minutes: what is in the list is held down again.
fn apply() -> Vec<&'static str> {
    let _one = lock(&ONE);
    let running = running();
    let may = crate::core::web_free();
    // One that needs a new mask waits for the next look when a web app may be in front.
    let todo = held_list().iter().filter_map(|id| item(id)).filter(|i| exists(i) && if masked(i) { running.contains(name(i)) } else { may || i["stub"].is_string() || !i["unit"].is_string() }).collect();
    hold_down(todo, may).into_iter().map(name).collect()
}
/// LG Sports is held down from the beginning. Each is added once: letting it run again later is respected.
fn seed() {
    const MARK: &str = "services-defaults.json";
    if crate::store::config()["blockLgSports"] == false {
        return;
    }
    let done = json(MARK);
    let new: Vec<&str> = ["sportsalarm", "sportsalert"].into_iter().filter(|id| item(id).is_some() && !strings(&done).any(|d| d == *id)).collect();
    if new.is_empty() {
        return;
    }
    let mut off = held_list();
    for id in &new {
        if !off.iter().any(|h| h == id) {
            off.push((*id).into())
        }
    }
    if crate::store::save(HELD, &json!(off)) {
        crate::store::save(MARK, &json!(strings(&done).chain(new.iter().copied()).collect::<Vec<_>>()));
        log!("held down by default: {}", new.join(", "))
    }
}
pub fn start() {
    crate::base::spawn(|| {
        seed();
        // Which app is in front is known a moment after the start; new masks wait for that.
        for _ in 0..20 {
            if crate::core::web_free() {
                break;
            }
            crate::base::sleep(1000)
        }
        let held = apply();
        if !held.is_empty() {
            log!("held down at start: {}", held.join(", "))
        }
        loop {
            crate::base::sleep(5 * 60_000);
            apply();
        }
    })
}
#[cfg(test)]
#[test]
fn no_reload_without_a_new_mask() {
    let look = |new: &[&str], old: &[&str], may: bool, answer: &str| {
        let mut calls = vec![];
        enforce(new, old, may, |a| {
            calls.push(a.join(" "));
            answer.into()
        });
        calls
    };
    let told = |new: &[&str], old: &[&str], answer: &str| look(new, old, true, answer);
    let ask = "show --no-pager --property=Id,LoadState";
    let (a, b) = ("uploadd.service", "rdxd.service");
    let masked = "Id=uploadd.service\nLoadState=masked\n\nId=rdxd.service\nLoadState=masked\n";
    // After a standby LG's uploader runs again: no reload, which would end YouTube.
    assert_eq!(told(&[], &[a, b], masked), [format!("{ask} {a} {b}")]);
    // systemctl did not answer in time: no reload either.
    assert_eq!(told(&[], &[a], ""), [format!("{ask} {a}")]);
    assert_eq!(told(&[a, b], &[], ""), ["daemon-reload".to_owned(), format!("stop {a} {b}")]);
    // Masked, but systemd has not read it yet.
    let half = "LoadState=loaded\nId=uploadd.service\n\nId=rdxd.service\nLoadState=masked\n";
    assert_eq!(told(&[], &[a, b], half), [format!("{ask} {a} {b}"), "daemon-reload".into(), format!("stop {a}")]);
    // The same while a web app may be in front: it waits.
    assert!(look(&[], &[a, b], false, half).is_empty());
    // Switched off by the viewer while YouTube waits: stopped at once, and no reload.
    assert_eq!(look(&[a], &[b], false, ""), [format!("stop {a}")]);
    assert!(told(&[], &[], "").is_empty());
}
