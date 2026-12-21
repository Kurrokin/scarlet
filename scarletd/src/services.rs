//! LG background services: which exist, run or are held down (tv/services.js list).
use crate::store::{json, list, strings, tables};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::Path};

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
/// Ids of the services with a process now: by program, or for a JavaScript service by the folder it was started with.
fn running() -> HashSet<&'static str> {
    let catalog = list(&tables()["services"]);
    let mut found = HashSet::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let dir = entry.path();
        if !entry.file_name().as_encoded_bytes()[0].is_ascii_digit() {
            continue;
        }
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
                found.extend(item["id"].as_str());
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
