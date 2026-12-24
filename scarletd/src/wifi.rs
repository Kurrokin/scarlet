//! Wi-Fi: its state, the networks nearby, and switching the radio (parts of tv/aurorad.js).
use crate::{base::{after, lock, now, run, sleep, spawn, unix_ms}, core, log, luna, settings, store::{self, list}};
use serde_json::{json, Value};
use std::sync::{atomic::{AtomicBool, Ordering}, Mutex};

fn radio() -> Value {
    luna::call_for("luna://com.webos.service.wifi/getstatus", json!({}), 3000)
}
fn connection() -> Value {
    luna::call_for("luna://com.webos.service.connectionmanager/getStatus", json!({}), 3000)
}
pub fn state() -> Value {
    let (w, c) = std::thread::scope(|s| {
        let w = s.spawn(radio);
        let c = connection();
        (w.join().unwrap_or_default(), c)
    });
    let wifi = &c["wifi"];
    let connected = wifi["state"] == "connected";
    let answered = connected || w["returnValue"] != false;
    let name: String = if connected { wifi["ssid"].as_str().unwrap_or("").chars().take(64).collect() } else { String::new() };
    json!({"enabled":connected || !(answered && w["status"] == "serviceDisabled"),"connected":connected,"answered":answered,"ssid":name})
}
pub fn networks() -> Value {
    let r = luna::call_for("luna://com.webos.service.wifi/findnetworks", json!({}), 8000);
    let mut out: Vec<Value> = vec![];
    for n in list(&r["foundNetworks"]).iter().map(|n| &n["networkInfo"]) {
        if n["ssid"].as_str().is_some_and(|s| !s.is_empty()) && !out.iter().any(|o| o["ssid"] == n["ssid"]) && out.len() < 6 {
            let secure = store::strings(&n["availableSecurityTypes"]).any(|t| t != "none");
            out.push(json!({"ssid":n["ssid"],"bars":n["signalBars"].as_i64().unwrap_or(0),"secure":secure}))
        }
    }
    json!({ "networks": out })
}
/// What Quick Settings shows. From the running subscription; the radio is asked only when Wi-Fi is not connected.
pub fn status(ask: bool) -> Option<Value> {
    let mut c = core::connection();
    let up = c["wifi"]["state"] == "connected";
    if !ask && !up {
        return None;
    }
    if c.is_null() {
        c = connection()
    }
    let up = c["wifi"]["state"] == "connected";
    let radio = if up { Value::Null } else { radio() };
    let enabled = up || !(radio["returnValue"] != false && radio["status"] == "serviceDisabled");
    Some(json!({"wifi":{"on":up,"ssid":c["wifi"]["ssid"].as_str().unwrap_or(""),"enabled":enabled},"wired":c["wired"]["state"] == "connected",
        "screensaverSeconds":settings::idle_seconds() as i64,"sleep":core::sleep_info(),"weather":settings::weather()}))
}
fn connman(args: &[&str]) -> Option<String> {
    let r = run("connmanctl", args, 8000);
    r.ok.then_some(r.out)
}
fn wait_for(ms: i64, done: impl Fn(&Value) -> bool) -> Value {
    let end = unix_ms() + ms;
    let mut s = state();
    while !done(&s) && unix_ms() < end {
        sleep(1000);
        s = state()
    }
    s
}
/// The saved networks as connman lists them, marked with a star: (name, id).
fn saved(text: &str) -> Vec<(String, String)> {
    text.lines().filter(|l| l.starts_with('*')).filter_map(|l| {
        let (name, id) = l.get(4..)?.trim_end().rsplit_once(' ')?;
        let fits = id.starts_with("wifi_") && id.contains("_managed_") && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        fits.then(|| (name.trim_end().to_owned(), id.to_owned()))
    }).collect()
}
/// Joins the network the TV was on, or the first it knows.
fn join() -> bool {
    let all = saved(&connman(&["services"]).unwrap_or_default());
    let was = store::remembered("wifiJoined");
    let Some((name, id)) = all.iter().find(|n| was == n.0.as_str()).or(all.first()) else { return false };
    connman(&["config", id, "--autoconnect", "yes"]);
    if luna::call_for("luna://com.webos.service.wifi/connect", json!({"ssid":name}), 8000)["returnValue"] == false {
        connman(&["connect", id]);
    }
    true
}
fn switch(on: bool) -> Value {
    let before = state();
    if !on && before["ssid"] != "" {
        store::remember("wifiJoined", before["ssid"].clone())
    }
    if before["enabled"] == on && (!on || before["connected"] == true) {
        return before;
    }
    let right = |s: &Value| s["enabled"] == on;
    let r = luna::call_for("luna://com.webos.service.connectionmanager/setstate", json!({"wifi":if on { "enabled" } else { "disabled" }}), 6000);
    let mut s = wait_for(3000, right);
    if !right(&s) {
        log!("Wi-Fi: the connection manager {}, trying connman", if r["returnValue"] != false { "did not switch" } else { "refused" });
        connman(&[if on { "enable" } else { "disable" }, "wifi"]);
        s = wait_for(4000, right)
    }
    log!("Wi-Fi {}{}", if on { "on" } else { "off" }, if right(&s) { "" } else { ": the radio did not switch" });
    if !on || s["enabled"] != true {
        return s;
    }
    let joined = |s: &Value| s["connected"] == true;
    s = wait_for(15_000, joined);
    if !joined(&s) && join() {
        s = wait_for(12_000, joined)
    }
    log!("Wi-Fi after switching on: {}", if joined(&s) { "connected" } else { "not connected" });
    s
}
static BUSY: AtomicBool = AtomicBool::new(false);
struct Mine;
impl Drop for Mine {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst)
    }
}
fn take() -> Option<Mine> {
    (!BUSY.swap(true, Ordering::SeqCst)).then_some(Mine)
}
pub fn busy() -> bool {
    BUSY.load(Ordering::SeqCst)
}
/// The viewer's switch. None: it is switching already.
pub fn power(on: bool) -> Option<Value> {
    let _mine = take()?;
    if !on {
        mark(false)
    }
    Some(switch(on))
}
/* Off and on for a new connection. Without an address nothing else would switch Wi-Fi on again: the mark stays until the TV says the
   radio is on. A try that failed is repeated after 30 s, then after twice as long each time, at most 10 minutes. */
static NEXT: Mutex<(f64, f64)> = Mutex::new((30., 0.));
fn mark(on: bool) {
    store::remember("wifiRejoin", if on { json!(true) } else { Value::Null })
}
fn back_on() {
    let s = switch(true);
    let mut n = lock(&NEXT);
    if s["enabled"] == true && s["answered"] == true {
        n.0 = 30.;
        drop(n);
        return mark(false);
    }
    log!("Wi-Fi did not come on again, the next try is in {} s", n.0);
    *n = ((n.0 * 2.).min(600.), now() + n.0 * 1000.)
}
pub fn off_and_on() {
    let Some(_mine) = take() else { return };
    if state()["enabled"] != true {
        return;
    }
    mark(true);
    switch(false);
    sleep(1500);
    back_on()
}
fn repair() {
    if let Some(mine) = take() {
        spawn(move || {
            back_on();
            drop(mine)
        })
    }
}
/// Every 15 s: a radio that was off for a new connection must not stay off.
pub fn check() {
    if store::remembered("wifiRejoin") != true || busy() {
        return;
    }
    if core::connection()["wifi"]["state"] == "connected" {
        mark(false)
    } else if now() >= lock(&NEXT).1 {
        repair()
    }
}
pub fn start() {
    if store::remembered("wifiRejoin") == true {
        log!("Wi-Fi was off for a new connection when the service ended");
        after(0, repair);
    }
}
#[cfg(test)]
#[test]
fn saved_networks() {
    let t = "*AO My Home             wifi_0011aabbccdd_4d79_managed_psk\n*A  Other wifi_0011aabbccdd_00_managed_none\n    Near wifi_0011aabbccdd_11_managed_psk\n*A* x wifi_bad\n";
    assert_eq!(saved(t), [("My Home".to_owned(), "wifi_0011aabbccdd_4d79_managed_psk".to_owned()), ("Other".into(), "wifi_0011aabbccdd_00_managed_none".into())]);
}
