//! Who answers what on 127.0.0.1:7777: the addresses Scarlet, its panel, its web player and the remote's buttons use.
use crate::{apps, base::{after, same_secret, spawn}, bluetooth, boot, buttons, capture, catalog, connect, core::{self, core, LAUNCHER, OVERLAY}, home, http::{mime, refuse, Answer, Request}, keys, lists, log, panel, picture, places::SCARLET, plex, privacy, relay, remote, report, saver, settings::{self, re}, small, store, tvset, wallpapers, wifi};
use serde_json::{json, Value};
use std::{net::TcpStream, path::Path, sync::atomic::Ordering};

/// This service is root: requests of ordinary web pages are refused. The launchers are local apps, and tvctl.sh says nothing about itself.
fn from_website(r: &Request) -> bool {
    let origin = r.header("origin").to_ascii_lowercase();
    if origin.starts_with("http:") || origin.starts_with("https:") {
        return !re!(r"^https?://(127\.0\.0\.1|localhost)(:\d+)?$").is_match(&origin);
    }
    let from = r.header("referer").to_ascii_lowercase();
    r.header("sec-fetch-site") == "cross-site" && (from.starts_with("http:") || from.starts_with("https:"))
}
/// Scarlet draws its pages itself: its requests carry none of the headers every web page sends. They count while the viewer sees it.
fn trusted(r: &Request) -> bool {
    let native = r.header("origin").is_empty() && r.header("referer").is_empty() && !r.headers.iter().any(|h| h.0.starts_with("sec-fetch-"));
    if native && (core::front() == SCARLET || panel::active()) {
        return true;
    }
    let key = store::text("app-local-key");
    let key = key.trim();
    key.len() == 64 && r.json()["localKey"].as_str().is_some_and(|k| same_secret(k, key))
}
const DENIED: &str = "Launcher authorization required";
/// A picture of an app. Only pictures, also where a link leads: a link in an app's folder must not hand out a private file.
fn icon(p: &str) -> Answer {
    const ROOTS: [&str; 6] = ["/usr/palm/", "/media/cryptofs/", "/media/developer/", "/mnt/otycabi/", "/mnt/otncabi/", "/media/system/"];
    let path = Path::new(p);
    let plain = path.is_absolute() && !path.components().any(|c| c == std::path::Component::ParentDir);
    if !plain || !ROOTS.iter().any(|r| p.starts_with(r)) || mime(path).is_none() {
        return refuse(403, "forbidden");
    }
    match std::fs::canonicalize(path) {
        Ok(real) if mime(&real).is_some() => Answer::File(real, true),
        _ => refuse(404, "not found"),
    }
}
fn said(r: Result<Value, String>, status: u16) -> Answer {
    r.map_or_else(|e| refuse(status, &e), Answer::from)
}
fn command(name: &str) -> Option<Value> {
    Some(match name {
        "bright-up" => picture::brighter(true),
        "bright-down" => picture::brighter(false),
        "bright-zero" => picture::bright_zero(),
        "screen-off" => picture::screen_off(),
        "eco" => picture::eco(),
        "game" => picture::game(),
        "soundbar" => picture::soundbar(),
        "dashboard" => home::dashboard(),
        "screensaver" => saver::toggle(),
        "screensaver-start" => saver::start(false),
        "launcher" => home::pressed(),
        "recents" => home::recents(false),
        "inputs" => home::inputs(),
        "control-center" => home::quick(),
        "tv-settings" => home::tv_settings(),
        // Presses a page saw itself, in case nothing else did.
        "activity" => {
            core::activity(true, false);
            json!({"ok":true})
        }
        "media-active" => {
            if core::front() == crate::places::PLAYER {
                core::activity(false, false)
            }
            json!({"ok":true})
        }
        "ui-light" => keys::ui_light(),
        "bug" => capture::at_once(),
        "bug-later" => capture::later(),
        "restart-launcher" => home::restart(),
        // Only says that this service is there: the press and its release come from the hook's log.
        "back" => json!({"ok":true,"taken":keys::back_taken()}),
        "wallpaper-next" => wallpapers::pick(&json!({"direction":1})),
        "player-bar" | "player-subs" | "player-list" | "player-size" | "player-settings" | "player-audio" | "player-best" => buttons::player(&name[7..]),
        _ => match crate::remote::OWN.iter().find(|o| o.1 == name) {
            Some(own) => buttons::send(own.2),
            None => return None,
        },
    })
}
/// A button whose press or long press this service saw itself.
pub fn press(name: &str) -> Answer {
    run(name)
}
fn run(name: &str) -> Answer {
    let quiet = matches!(name, "activity" | "back" | "media-active");
    if !quiet {
        log!("cmd {name}");
        // Every button ends the fireworks, also one the hook keeps for itself. The screensaver's own decide for themselves, and Home does too.
        let old = core().saver.as_ref().is_some_and(|s| crate::base::now() - s.since > 800.);
        if old && !name.starts_with("screensaver") && !matches!(name, "recents" | "launcher") {
            saver::stop();
        }
    }
    match command(name) {
        Some(v) => Answer::Json(if name == "launcher" && v["returnValue"] != true { 503 } else { 200 }, v),
        None => refuse(404, "unknown command"),
    }
}
/// The answer to one request. Long questions (the next button, a stream) stay on their own thread.
pub fn handle(r: &Request, stream: &mut TcpStream) -> Answer {
    let path = r.path.as_str();
    // The players' pages come from the internet: they have a token of their own.
    if path.starts_with("/relay/") {
        return relay::handle(r, stream);
    }
    if from_website(r) {
        return refuse(403, "forbidden");
    }
    if r.method == "OPTIONS" {
        return Answer::Empty(204);
    }
    if !matches!(r.method.as_str(), "GET" | "POST") {
        return refuse(405, "Unsupported method");
    }
    let post = r.post();
    let Some(b) = r.body.as_ref().or((!post).then_some(&Value::Null)) else { return refuse(400, "expected JSON") };
    if let Some(name) = path.strip_prefix("/cmd/") {
        // It may become a long press: the button's release decides (keys.rs).
        if r.param("hold") == "1" {
            return json!({"ok":true}).into();
        }
        return run(name);
    }
    if let Some(name) = path.strip_prefix("/plex/") {
        if name == "img" {
            return match plex::image(r.param("src"), r.param("w"), r.param("h")) {
                Ok(f) => Answer::File(f, true),
                Err(e) => refuse(if (400..500).contains(&e.status) { e.status } else { 502 }, &e.why),
            };
        }
        let (status, v) = plex::handle(name, r);
        return Answer::Json(status, v);
    }
    let native = r.header("origin").is_empty();
    if let Some(id) = path.strip_prefix("/scarlet/caption/").filter(|_| native) {
        return relay::caption(id);
    }
    match (path, post) {
        ("/settings", false) => settings::answer().into(),
        ("/settings", true) => match settings::post(b) {
            Ok(()) => settings::answer().into(),
            Err((status, why)) => refuse(status, why),
        },
        ("/config", _) => json!({"weather":settings::weather(),"idleSeconds":settings::idle_seconds() as i64}).into(),
        ("/apps", _) => match (apps::list_apps(), r.param("home") == "1") {
            (Err(e), _) => refuse(500, &e),
            (Ok(all), false) => json!({"apps":all}).into(),
            (Ok(all), true) => json!({"apps":all,"dock":apps::dock().unwrap_or(json!([]))}).into(),
        },
        ("/apps/uninstall", true) => {
            if !trusted(r) {
                return refuse(403, DENIED);
            }
            let Some(id) = b["id"].as_str().filter(|i| re!(r"^[\w.-]{1,180}$").is_match(i)) else { return refuse(400, "Invalid app ID") };
            let (status, v) = apps::uninstall(id);
            Answer::Json(status, v)
        }
        ("/dock", false) => said(apps::dock().map(|d| json!({"dock":d})), 500),
        ("/dock", true) => {
            if !b["dock"].is_array() {
                return refuse(400, "expected {dock:[ids]}");
            }
            apps::set_dock(&b["dock"]);
            json!({"ok":true}).into()
        }
        ("/inputs", false) => apps::inputs().into(),
        ("/inputs", true) => {
            if !b["id"].as_str().is_some_and(apps::is_port) {
                return refuse(400, "expected {id, kind?, hidden?, logo?, symbol?, tab?}");
            }
            apps::set_input(b);
            apps::inputs().into()
        }
        ("/launch", true) => {
            let (status, v) = home::chosen(b);
            Answer::Json(status, v)
        }
        ("/icon", _) => icon(r.param("p")),
        ("/wallpaper", false) => wallpapers::current().into(),
        ("/wallpaper", true) => {
            let some = b["id"].as_str().is_some_and(|i| !i.is_empty()) || b["random"] == true || b["next"] == true || b["direction"] == 1 || b["direction"] == -1;
            if !some {
                return refuse(400, "Expected wallpaper id, direction, or random");
            }
            let v = wallpapers::pick(b);
            Answer::Json(if v["ok"] == true { 200 } else { 404 }, v)
        }
        ("/wallpapers", false) => wallpapers::snapshot().into(),
        ("/wallpapers", true) => said(wallpapers::edit(b), 400),
        ("/wallpaper.jpg", _) => wallpapers::file(r.param("id"), r.param("full") == "1").map_or_else(|| refuse(404, "Wallpaper not found"), |f| Answer::File(f, true)),
        ("/glass-shot.jpg", _) => saver::shot(&r.param("panel")),
        ("/update", false) => {
            crate::update::status().into()
        }
        // Never a page in a frame without an address of its own.
        ("/update", true) if !trusted(r) => refuse(403, DENIED),
        ("/update", true) => match b["action"].as_str() {
            Some("check") => crate::update::check().into(),
            Some("install") => crate::update::install().into(),
            _ => refuse(400, "Unknown update action"),
        },
        ("/picture", false) => picture::read().into(),
        ("/picture", true) => said(picture::post(b), 409),
        // For the old overlay: what is known without asking the TV.
        ("/drawer", false) => {
            let mut d = core::panel_data();
            d.as_object_mut().unwrap().remove("recent");
            d.into()
        }
        ("/status", _) => wifi::status(true).unwrap_or_default().into(),
        ("/pixel-cleaning", false) => small::pixel::status().into(),
        ("/pixel-cleaning", true) => {
            if !trusted(r) {
                return refuse(403, DENIED);
            }
            if b["light"] == true {
                let ok = small::pixel::light();
                return Answer::Json(if ok { 200 } else { 502 }, json!({"ok":ok}));
            }
            let (start, later) = (b["start"] == true, b["schedule"] == true);
            if start == later {
                return refuse(400, "Choose either now or later");
            }
            if !core::awake() && !core().power.is_empty() {
                return refuse(409, "The panel is not active");
            }
            let v = small::pixel::request(later);
            Answer::Json(if v["ok"] == true { 200 } else { 502 }, v)
        }
        ("/sleep", false) => core::sleep_info().into(),
        ("/sleep", true) => {
            if b["powerOff"] == true {
                let ok = core::power_off("remoteKey");
                let mut v = if ok { core::set_sleep(0.) } else { core::sleep_info() };
                v["ok"] = json!(ok);
                return Answer::Json(if ok { 200 } else { 502 }, v);
            }
            b["minutes"].as_f64().map_or_else(|| refuse(400, "expected {minutes}"), |m| core::set_sleep(m).into())
        }
        // The menu of an input: the same settings in another order (tvset.rs).
        ("/tv-settings", false) if r.param("view") == "hdmi" => tvset::menu(r.param("page"), r.param("port").parse().ok().filter(|p| *p < 5).unwrap_or(0), r.param("ids")).map_or_else(|| refuse(404, "No such page"), Answer::from),
        // A whole picture mode at once: from Scarlet alone, not from any app or page on this TV.
        ("/tv-settings", true) if (b["reset"] == true || b["copy"] == true) && !trusted(r) => refuse(403, DENIED),
        ("/tv-settings", true) if b["reset"] == true => said(tvset::reset(&b["at"]), 409),
        ("/tv-settings", true) if b["copy"] == true => said(tvset::copy(&b["at"]), 409),
        ("/tv-settings", false) => {
            let mut v = tvset::read(r.param("page"));
            // The picture between two inputs is changed as well (small.rs): it counts, or Undo would not be offered for it.
            if store::remembered("momentPictureWas").is_string() {
                v["changed"] = json!(v["changed"].as_u64().unwrap_or(0) + 1)
            }
            v.into()
        }
        ("/tv-settings", true) => {
            if b["undo"] != true {
                return said(tvset::write(b["id"].as_str().unwrap_or(""), &b["value"], &b["at"]), 409);
            }
            let was = store::remembered("momentPictureWas");
            let moment = was.as_str().is_some_and(small::steady::restore);
            if moment {
                store::remember("momentPictureWas", Value::Null);
                store::remember("momentPictureOff", json!(true))
            }
            let mut v = tvset::undo();
            if moment {
                v["done"] = json!(v["done"].as_u64().unwrap_or(0) + 1)
            }
            v.into()
        }
        ("/bluetooth", _) => said(if let Some(a) = b["address"].as_str().filter(|a| !a.is_empty()) { bluetooth::toggle(a) } else if let Some(on) = b["search"].as_bool() { bluetooth::search(on) } else { bluetooth::status() }, 409),
        ("/connection-features", false) => connect::status().into(),
        ("/connection-features", true) => match (b["id"].as_str().filter(|i| connect::known(i)), b["enabled"].as_bool()) {
            (Some(id), Some(on)) => connect::set(id, on).into(),
            _ => refuse(400, "Expected a feature and an enabled value"),
        },
        ("/connections", _) => connect::page(r.param("id")).into(),
        ("/recent", _) => apps::recent().into(),
        ("/recent/close", true) => match b["id"].as_str().filter(|i| re!(r"^(?:menu:)?[\w.-]+$").is_match(i)) {
            Some(id) => apps::close_recent(id).into(),
            None => refuse(400, "expected {id}"),
        },
        ("/recent/close-all", true) => said(apps::close_all(), 500),
        ("/volume", false) => picture::volume().into(),
        ("/volume", true) => b["volume"].as_f64().map_or_else(|| refuse(400, "expected {volume}"), |v| picture::set_volume(v).into()),
        ("/wifi", _) => wifi::networks().into(),
        ("/wifi/state", _) => {
            let mut v = wifi::state();
            v["switching"] = json!(wifi::busy());
            v.into()
        }
        ("/wifi/power", true) => {
            if !trusted(r) {
                return refuse(403, DENIED);
            }
            let Some(on) = b["on"].as_bool() else { return refuse(400, "expected {on}") };
            wifi::power(on).map_or_else(|| refuse(409, "Wi-Fi is already switching"), Answer::from)
        }
        ("/wifi/address", false) if !trusted(r) => refuse(403, DENIED),
        ("/wifi/address", false) => wifi::address().into(),
        // The way into the house's network: only for Scarlet itself.
        ("/wifi/connect" | "/wifi/forget" | "/wifi/address" | "/wifi/dns", true) if !trusted(r) => refuse(403, DENIED),
        ("/wifi/connect", true) => said(wifi::connect(b), 409),
        ("/wifi/forget", true) => b["profile"].as_i64().map_or_else(|| refuse(400, "expected {profile}"), |p| json!({"ok":wifi::forget(p)}).into()),
        ("/wifi/address", true) => said(wifi::set_address(b), 409),
        ("/wifi/dns", true) => said(wifi::set_dns(b["name"].as_str().unwrap_or("")), 409),
        ("/screensaver", true) => saver::report(b).into(),
        ("/power-off", true) => {
            log!("turn off requested from the launcher");
            after(1500, home::turn_off);
            json!({"ok":true}).into()
        }
        ("/reboot", true) => {
            log!("restart requested from the launcher");
            after(1500, boot::restart);
            json!({"ok":true}).into()
        }
        ("/remote", false) => remote::status().into(),
        ("/remote", true) => remote::post(b).map_or_else(|| refuse(400, "expected {all}, {code, on} or {code, action}"), |v| said(v, 409)),
        ("/bugs", false) => capture::status().into(),
        // Scarlet says what it shows, for the bug that is being recorded.
        ("/bugs", true) if native && b["secret"].is_boolean() => {
            capture::secret(b["secret"] == true);
            json!({"ok":true}).into()
        }
        ("/bugs", true) if native => json!({"ok":capture::told(b)}).into(),
        ("/report", false) => report::status().into(),
        ("/report", true) => report::send(b["note"].as_str().unwrap_or(""), b["kind"].as_str().unwrap_or("")).into(),
        ("/privacy", false) => privacy::status().into(),
        ("/privacy", true) => {
            log!("privacy {}", b["action"].as_str().unwrap_or("?"));
            privacy::act(b).into()
        }
        ("/catalog/tv" | "/catalog/anime", true) => {
            if !b["kind"].is_string() {
                return refuse(400, "Missing catalog request");
            }
            catalog::answer(&path[9..], b).into()
        }
        ("/catalog-list/tv" | "/catalog-list/anime", _) => {
            let kind = if path.ends_with("tv") { "tv" } else { "anime" };
            let (status, v) = catalog::library(kind, post.then_some(b), r.param("changes") == "1");
            Answer::Json(status, v)
        }
        ("/catalog-index/tv", false) => json!({"items":lists::all_titles()}).into(),
        ("/catalog-index/tv", true) => if catalog::add_titles(b) { json!({"ok":true}).into() } else { refuse(400, "Invalid title batch") },
        ("/signal", false) if native => crate::signal::wait(r, stream),
        ("/tv-info", false) => small::about().into(),
        ("/scarlet/panel", false) if native => panel::poll(r, stream),
        ("/scarlet/panel/close", true) if native => json!({"retired":panel::retire(r.param("session"))}).into(),
        ("/scarlet/keys", false) if native => core::wait_keys(r, stream),
        ("/scarlet/video", false) if native => {
            core().video = r.param("on") == "1";
            json!({"ok":true}).into()
        }
        ("/scarlet/left", false) if native => {
            core::scarlet_left(r.param("page"));
            json!({"ok":true}).into()
        }
        ("/scarlet/playing", false) if native => {
            let active = { let c = core(); c.front == SCARLET && c.saver.is_none() };
            if active {
                core::activity(false, false)
            }
            json!({"active":active}).into()
        }
        ("/scarlet/home", false) => home_status().into(),
        ("/scarlet/home", true) => match b["on"].as_bool() {
            None => refuse(400, "expected { on: true | false }"),
            Some(true) => {
                let (installed, note) = match apps::install_scarlet(false) {
                    Ok(i) => i,
                    Err(e) => return Answer::Json(409, json!({"ok":false,"error":e})),
                };
                let r = home::launch(SCARLET, json!({}), 5000);
                if !crate::luna::done(&r) {
                    return Answer::Json(409, json!({"ok":false,"error":"Scarlet could not be opened","scarletHome":true,"installed":installed,"settings":settings::answer()}));
                }
                home::watch_start(false);
                let mut v = json!({"ok":true,"scarletHome":true,"installed":installed,"opened":true,"settings":settings::answer()});
                if !note.is_empty() {
                    v["note"] = json!(note)
                }
                v.into()
            }
            Some(false) => {
                // Aurora opens first; its own service takes over once the setting is written (core::settings_changed).
                let r = home::launch(LAUNCHER, json!({"home":true}), 5000);
                if !crate::luna::done(&r) {
                    return refuse(409, "Aurora could not be opened: Scarlet stays Home");
                }
                spawn(|| {
                    crate::base::sleep(700);
                    settings::save(&json!({"scarletHome":false}))
                });
                json!({"ok":true,"scarletHome":false,"installed":false,"opened":true,"settings":settings::answer()}).into()
            }
        },
        ("/home", _) => json!({"scarlet":true,"primaryHomeId":SCARLET,"taken":false,"enabled":true,"launcherId":LAUNCHER,"overlay":OVERLAY,"service":"scarletd",
            "stockBlocked":boot::LG_HOME_BLOCKED.load(Ordering::Relaxed),"liveTvBlocked":core::LIVE_TV_BLOCKED.load(Ordering::Relaxed)}).into(),
        ("/health", _) => json!({"ok":true,"version":env!("CARGO_PKG_VERSION"),"residentKb":crate::memory_kb("VmRSS:"),"peakKb":crate::memory_kb("VmHWM:")}).into(),
        _ => refuse(404, "not found"),
    }
}
/// Which Scarlet is on this TV, and whether it is the one this service came with.
fn home_status() -> Value {
    let kit = apps::kit();
    let there = apps::scarlet_there();
    let same = kit.as_ref().is_some_and(|k| k.1 == store::json("kits/installed.json")["sha256"]);
    let name = kit.and_then(|k| k.0.file_name().and_then(|n| n.to_str()).map(str::to_owned)).unwrap_or_default();
    json!({"scarletHome":true,"installed":there,"kit":name,"latest":there && same})
}
#[cfg(test)]
mod tests {
    use super::*;
    fn with(headers: &[(&str, &str)]) -> Request {
        let mut r = Request::get("/settings");
        r.headers = headers.iter().map(|h| (h.0.into(), h.1.into())).collect();
        r
    }
    #[test]
    fn web_pages_are_refused() {
        assert!(from_website(&with(&[("origin", "https://evil.example")])) && from_website(&with(&[("origin", "http://127.0.0.1.evil.example")])));
        assert!(from_website(&with(&[("sec-fetch-site", "cross-site"), ("referer", "https://evil.example/")])));
        for ok in [&[][..], &[("origin", "null")], &[("origin", "file://")], &[("origin", "http://127.0.0.1:7777")]] {
            assert!(!from_website(&with(ok)));
        }
    }
    #[test]
    fn only_pictures_of_apps() {
        for p in ["/etc/passwd", "/usr/palm/../../etc/x.png", "/media/developer/aurora/plex.json", "usr/palm/a.png"] {
            assert!(matches!(icon(p), Answer::Json(403, _)), "{p}");
        }
        assert!(matches!(icon("/usr/palm/none.png"), Answer::Json(404, _)));
    }
}
