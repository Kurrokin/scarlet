//! The first picture after power-on (2026-12-23). webOS opens Scarlet about 15 s after power-on (tv/first-app.js), its service answers about 20 s
//! later, and Home was empty until then. Scarlet therefore keeps what the service said last (settings, apps, inputs, wallpaper)
//! and the pictures of its Home in its own folder, and starts with those. The service's answers replace them as they come.
#[cfg(feature = "diagnostics")]
use crate::model::{list, strv};
use crate::{gl::fnv, model::{get, Data}, service::Client};
use serde_json::{json, Value};
use std::{collections::HashSet, io::Write, os::unix::fs::OpenOptionsExt, path::{Path, PathBuf}};

/// The answers Home is made of, in the order they are taken.
pub const KEPT: [&str; 5] = ["settings", "config", "apps", "inputs", "wallpaper"];
const FILE: &str = "home.json";

/// Beside the program: only this copy of Scarlet reads it, and it goes when the app is removed.
pub fn folder() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned)).unwrap_or_default()
}
fn picture_file(path: &str) -> String {
    format!("{:016x}.pic", fnv(0, path.as_bytes()))
}
/// Tells the service that Home was the first picture after the TV started: it then leaves alone what the viewer opened since
/// (openOnPower in tv/aurorad.js). /tmp is empty after every start.
pub fn shown() {
    // Opened later, by the service or its activity, it was not the first picture.
    let up = std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split('.').next()?.parse::<u32>().ok());
    if up.is_none_or(|s| s >= 30) {
        return;
    }
    let _ = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open("/tmp/scarlet-first");
}
/// What was there last time. Nothing after an update that changed the format, or without the file.
pub fn recall(folder: &Path) -> Vec<(String, Value)> {
    let Some(all) = std::fs::read(folder.join(FILE)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return vec![] };
    if all["format"] != 1 {
        return vec![];
    }
    KEPT.iter().filter(|k| all["data"][**k].is_object()).map(|k| ((*k).to_owned(), all["data"][*k].clone())).collect()
}
/// A picture of Home, while the service does not answer yet.
pub fn picture(folder: &Path, path: &str) -> Option<Vec<u8>> {
    std::fs::read(folder.join(picture_file(path))).ok()
}
/// What to keep, as text; None while the service has not said everything.
pub fn page(data: &Data, pictures: &[String]) -> Option<String> {
    let mut kept = json!({});
    for k in KEPT {
        if !get(data, k).is_object() {
            return None;
        }
        kept[k] = get(data, k).clone();
    }
    // Whether something is connected is known again when the service is there, and not before.
    kept["inputs"]["current"] = json!("");
    for v in kept["inputs"]["inputs"].as_array_mut()? {
        if let Some(v) = v.as_object_mut() {
            for k in ["connected", "signalActive", "deviceState"] {
                v.remove(k);
            }
        }
    }
    Some(json!({"format":1,"data":kept,"pictures":pictures}).to_string())
}
/// Writes the page and its pictures, those that changed. Runs beside the display loop.
pub fn keep(folder: &Path, page: &str, pictures: &[String]) -> std::io::Result<()> {
    // One at a time: leaving Home can fall together with the timer.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let names: HashSet<String> = pictures.iter().map(|p| picture_file(p)).collect();
    let mut client = Client::new();
    for path in pictures {
        let file = folder.join(picture_file(path));
        // The wallpaper's address names the picture. An icon can change under the same one, with an update of its app.
        if path.starts_with("/wallpaper.jpg?") && file.exists() {
            continue;
        }
        if let Ok(bytes) = client.fetch(path, None, None) {
            if std::fs::read(&file).ok().as_deref() != Some(&bytes[..]) {
                whole(&file, &bytes)?
            }
        }
    }
    whole(&folder.join(FILE), page.as_bytes())?;
    for old in std::fs::read_dir(folder)?.flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if name.ends_with(".pic") && !names.contains(&name) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    Ok(())
}
/// Complete or not at all, also when the power goes in between.
fn whole(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let next = file.with_extension("new");
    // The settings are in it: only this app and the system read it.
    let mut out = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&next)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(next, file)
}
/// The pictures of Home: its dock, its inputs and the wallpaper. A picture from the internet is not one of them.
pub fn pictures(icons: impl Iterator<Item = String>, wall: &str) -> Vec<String> {
    let mut all: Vec<String> = icons.filter(|p| p.starts_with("/icon?p=")).take(40).collect();
    if wall.starts_with("/wallpaper.jpg?") {
        all.push(wall.to_owned())
    }
    all.sort_unstable();
    all.dedup();
    all
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    let folder = std::env::temp_dir().join(format!("scarlet-first-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    assert!(recall(&folder).is_empty());
    let mut data = Data::new();
    for k in KEPT {
        assert!(page(&data, &[]).is_none(), "nothing half is kept");
        data.insert(k.into(), json!({"k":k}));
    }
    data.insert("inputs".into(), json!({"current":"a","inputs":[{"id":"a","deviceState":"on","connected":true,"shown":"pc"}]}));
    let art = pictures(["/icon?p=b", "https://example.invalid/x", "/icon?p=a", "/icon?p=b", "@youtube"].into_iter().map(String::from), "/wallpaper.jpg?id=1");
    assert_eq!(art, ["/icon?p=a", "/icon?p=b", "/wallpaper.jpg?id=1"]);
    std::fs::write(folder.join(picture_file("/icon?p=a")), "a picture").unwrap();
    std::fs::write(folder.join(picture_file("/icon?p=gone")), "an old one").unwrap();
    keep(&folder, &page(&data, &art).unwrap(), &["/icon?p=a".into()]).unwrap();
    let back = recall(&folder);
    assert_eq!(back.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), KEPT);
    let inputs = &back[3].1;
    assert!(strv(&inputs["current"]).is_empty() && list(&inputs["inputs"])[0] == json!({"id":"a","shown":"pc"}));
    assert_eq!(picture(&folder, "/icon?p=a").unwrap(), b"a picture");
    assert!(picture(&folder, "/icon?p=gone").is_none());
    std::fs::write(folder.join(FILE), "{\"format\":1,").unwrap();
    assert!(recall(&folder).is_empty(), "a damaged file is no file");
    std::fs::remove_dir_all(folder).unwrap();
    println!("Home from the last time: kept whole, without what may have changed OK")
}
