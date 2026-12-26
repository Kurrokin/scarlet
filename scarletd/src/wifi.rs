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
    json!({ "networks": nearby(&r["foundNetworks"]) })
}
fn band(mhz: i64) -> &'static str {
    if mhz >= 5925 { "6 GHz" } else if mhz > 4000 { "5 GHz" } else { "2.4 GHz" }
}
/// The networks around: the one in use first, then the saved ones, then by strength, twelve at most. One with several access points is one
/// network, at its strongest; one with several bands is one for each band, where the TV can tell them apart (`group`).
fn nearby(found: &Value) -> Vec<Value> {
    let mut all: Vec<Value> = list(found).iter().map(|n| &n["networkInfo"]).filter(|n| n["ssid"].as_str().is_some_and(|s| !s.is_empty())).map(|n| {
        let bands: Vec<&str> = list(&n["bssInfo"]).iter().filter_map(|b| b["frequency"].as_i64()).map(band).collect();
        let one = n["group"].is_string() && bands.first().is_some_and(|b| bands.iter().all(|x| x == b));
        let security = store::strings(&n["availableSecurityTypes"]).find(|t| !matches!(*t, "none" | "wps")).unwrap_or("");
        json!({"ssid":n["ssid"],"bars":n["signalBars"].as_i64().unwrap_or(0),"secure":!security.is_empty(),"security":security,"profile":n["profileId"],
            "band":if one { bands[0] } else { "" },"group":n["group"],"on":n["connectState"] == "ipConfigured"})
    }).collect();
    let several = |ssid: &Value, all: &[Value]| {
        let mut b: Vec<&str> = all.iter().filter(|n| n["ssid"] == *ssid).filter_map(|n| n["band"].as_str()).collect();
        b.sort_unstable();
        b.dedup();
        b.len() > 1 && !b.contains(&"")
    };
    let split: Vec<bool> = all.iter().map(|n| several(&n["ssid"], &all)).collect();
    let mut out: Vec<Value> = vec![];
    for (mut n, split) in all.drain(..).zip(split) {
        if !split {
            (n["band"], n["group"]) = (json!(""), Value::Null)
        }
        match out.iter_mut().find(|o| o["ssid"] == n["ssid"] && o["band"] == n["band"]) {
            Some(o) => {
                if o["profile"].is_null() {
                    o["profile"] = n["profile"].clone()
                }
                if n["on"] == true || o["on"] != true && n["bars"].as_i64() > o["bars"].as_i64() {
                    for k in ["bars", "group", "on"] {
                        o[k] = n[k].clone()
                    }
                }
            }
            None => out.push(n),
        }
    }
    out.sort_by_key(|n| (n["on"] != true, n["profile"].is_null(), -n["bars"].as_i64().unwrap_or(0)));
    out.truncate(12);
    out
}
/// Connects to a network nearby, a saved one (`profile`), or a hidden one. What is typed is handed to the TV and kept and logged nowhere.
pub fn connect(b: &Value) -> Result<Value, String> {
    let ssid = b["ssid"].as_str().filter(|s| (1..=32).contains(&s.len())).ok_or("Which network?")?;
    let key = b["key"].as_str().unwrap_or("");
    let _mine = take().ok_or("Wi-Fi is already switching")?;
    let p = match b["profile"].as_i64() {
        Some(id) if key.is_empty() => json!({"profileId":id}),
        _ => {
            let mut p = json!({"ssid":ssid});
            if b["group"].is_string() {
                p["group"] = b["group"].clone()
            }
            if b["hidden"] == true {
                p["wasCreatedWithJoinOther"] = json!(true)
            }
            if !key.is_empty() {
                if !(8..=64).contains(&key.len()) && b["security"] != "wep" {
                    return Err("A password has 8 characters or more".into());
                }
                let kind = b["security"].as_str().filter(|s| settings::re!("^[a-z0-9-]{1,20}$").is_match(s)).unwrap_or("psk");
                p["security"] = json!({"securityType":kind,"simpleSecurity":{"passKey":key}})
            }
            p
        }
    };
    // The TV answers when it is connected, or has given up.
    let r = luna::call_for("luna://com.webos.service.wifi/connect", p, 45_000);
    let ok = r["returnValue"] != false;
    log!("Wi-Fi: another network was chosen: {}", if ok { "connected" } else { "refused" });
    if ok { Ok(state()) } else { Err("Could not connect. Check the password".into()) }
}
pub fn forget(profile: i64) -> bool {
    luna::done(&luna::call_for("luna://com.webos.service.wifi/deleteprofile", json!({"profileId":profile}), 6000))
}
const SERVERS: [(&str, [&str; 2]); 4] = [("cloudflare", ["1.1.1.1", "1.0.0.1"]), ("quad9", ["9.9.9.9", "149.112.112.112"]), ("adguard", ["94.140.14.14", "94.140.15.15"]), ("google", ["8.8.8.8", "8.8.4.4"])];
/// The connection in use, wired before wireless.
fn link(c: &Value) -> Option<(&'static str, &Value)> {
    ["wired", "wifi"].into_iter().map(|k| (k, &c[k])).find(|(_, l)| l["state"] == "connected")
}
/// The TV's address, how it got it, and its name servers.
pub fn address() -> Value {
    static MAC: Mutex<Value> = Mutex::new(Value::Null);
    let c = connection();
    let Some((kind, l)) = link(&c) else { return json!({"kind":""}) };
    let mut mac = lock(&MAC);
    if mac.is_null() {
        let r = luna::call_for("luna://com.webos.service.connectionmanager/getinfo", json!({}), 3000);
        if luna::done(&r) {
            *mac = json!({"wired":r["wiredInfo"]["macAddress"],"wifi":r["wifiInfo"]["macAddress"]})
        }
    }
    let first = l["dns1"].as_str().unwrap_or("");
    let dns = SERVERS.iter().find(|s| s.1[0] == first).map_or(if l["gateway"] == first { "auto" } else { "own" }, |s| s.0);
    json!({"kind":kind,"ip":l["ipAddress"],"gateway":l["gateway"],"fixed":l["method"] == "manual","dns":dns,"server":first,"mac":mac[kind].as_str().unwrap_or("").to_uppercase(),
        "online":l["onInternet"] == "yes","busy":TRYING.load(Ordering::SeqCst)})
}
/// Four numbers a single device can have.
fn is_address(a: &str) -> bool {
    a.parse::<std::net::Ipv4Addr>().is_ok_and(|a| { let [n, ..] = a.octets(); n != 0 && n != 127 && n < 224 && !a.is_broadcast() })
}
static TRYING: AtomicBool = AtomicBool::new(false);
/// Keeps the address the TV has, takes another one, or leaves it to the router again. A wrong address cuts the TV off, and then nobody could
/// put it right from outside: without a way to the router within 20 s the router gives the address again, by itself.
pub fn set_address(b: &Value) -> Result<Value, String> {
    let c = connection();
    let (_, l) = link(&c).ok_or("The TV is not connected")?;
    let fixed = b["fixed"].as_bool().ok_or("expected {fixed}")?;
    let ssid = l["ssid"].clone();
    let send = move |mut p: Value| {
        if ssid.as_str().is_some_and(|s| !s.is_empty()) {
            p["ssid"] = ssid.clone()
        }
        luna::done(&luna::call_for("luna://com.webos.service.connectionmanager/setipv4", p, 8000))
    };
    if !fixed {
        return if send(json!({"method":"dhcp"})) { Ok(address()) } else { Err("The TV refused it".into()) };
    }
    let text = |v: &Value| v.as_str().unwrap_or("").to_owned();
    let (mask, gateway) = (text(&l["netmask"]), text(&l["gateway"]));
    let ip = b["ip"].as_str().map_or_else(|| text(&l["ipAddress"]), |i| i.trim().to_owned());
    let number = |a: &str| a.parse::<std::net::Ipv4Addr>().map(u32::from).unwrap_or(0);
    // Outside the router's own network nothing would answer; its own number is taken, and so are the first and the last one.
    let (m, i, g) = (number(&mask), number(&ip), number(&gateway));
    if !is_address(&ip) || m == 0 || g == 0 || i & m != g & m || i == g || i & !m == 0 || i & !m == !m {
        return Err(format!("Not an address of this network ({gateway})"));
    }
    if TRYING.swap(true, Ordering::SeqCst) {
        return Err("One moment: the last change is being tried".into());
    }
    let servers: Vec<String> = ["dns1", "dns2"].iter().map(|k| text(&l[*k])).filter(|s| !s.is_empty()).collect();
    let name = l["ssid"].clone();
    if !send(json!({"method":"manual","address":ip,"netmask":mask,"gateway":gateway})) {
        TRYING.store(false, Ordering::SeqCst);
        return Err("The TV refused it".into());
    }
    // A fixed address brings no name servers with it: the ones in use stay.
    if !servers.is_empty() {
        name_servers(&servers, &name);
    }
    log!("the TV keeps a fixed address now");
    spawn(move || {
        let end = now() + 20_000.;
        let mut there = false;
        while !there && now() < end {
            sleep(1500);
            there = run("ping", &["-c", "1", "-W", "2", &gateway], 4000).ok
        }
        if !there {
            log!("no way to the router with the fixed address: the router gives it again");
            send(json!({"method":"dhcp"}));
        }
        TRYING.store(false, Ordering::SeqCst)
    });
    Ok(address())
}
fn name_servers(all: &[String], ssid: &Value) -> bool {
    let mut p = json!({"dns":all});
    if ssid.as_str().is_some_and(|s| !s.is_empty()) {
        p["ssid"] = ssid.clone()
    }
    luna::done(&luna::call_for("luna://com.webos.service.connectionmanager/setdns", p, 8000))
}
pub fn set_dns(name: &str) -> Result<Value, String> {
    let c = connection();
    let (_, l) = link(&c).ok_or("The TV is not connected")?;
    let all: Vec<String> = match SERVERS.iter().find(|s| s.0 == name) {
        Some(s) => s.1.map(str::to_owned).into(),
        None if name == "auto" => vec![l["gateway"].as_str().ok_or("No router")?.to_owned()],
        None => return Err("Not one of the list".into()),
    };
    if name_servers(&all, &l["ssid"]) { Ok(address()) } else { Err("The TV refused it".into()) }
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
fn networks_nearby() {
    let n = |ssid: &str, bars: i64, mhz: i64, group: &str, more: Value| {
        let mut v = json!({"ssid":ssid,"signalBars":bars,"bssInfo":[{"frequency":mhz}],"group":group,"availableSecurityTypes":["psk"]});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({"networkInfo":v})
    };
    let all = nearby(&json!([n("B", 3, 2412, "b1", json!({})), n("A", 1, 2412, "a1", json!({"profileId":7})), n("A", 2, 5180, "a2", json!({"connectState":"ipConfigured"})), n("B", 1, 2437, "b2", json!({})), n("", 3, 2412, "", json!({}))]));
    assert_eq!(all.iter().map(|n| (n["ssid"].as_str().unwrap(), n["band"].as_str().unwrap(), n["bars"].as_i64().unwrap())).collect::<Vec<_>>(), [("A", "5 GHz", 2), ("A", "2.4 GHz", 1), ("B", "", 3)]);
    for bad in ["0.1.1.1", "127.0.0.1", "224.0.0.1", "1.2.3", "300.1.1.1", ""] {
        assert!(!is_address(bad), "{bad}")
    }
    assert!(is_address("192.168.1.20"))
}
#[cfg(test)]
#[test]
fn a_wrong_address_is_never_sent() {
    let sent = std::sync::Arc::new(Mutex::new(vec![]));
    let mine = std::sync::Arc::clone(&sent);
    let _tv = luna::tests::plug(move |uri, p| {
        if uri.ends_with("setipv4") || uri.ends_with("setdns") {
            lock(&mine).push(p.clone())
        }
        json!({"returnValue":true,"wifi":{"state":"connected","ssid":"n","ipAddress":"192.168.1.20","netmask":"255.255.255.0","gateway":"192.168.1.1","dns1":"192.168.1.1","method":"dhcp"}})
    });
    for ip in ["10.0.0.5", "192.168.1.1", "192.168.1.255", "192.168.1.0", "x", "192.168.2.20"] {
        assert!(set_address(&json!({"fixed":true,"ip":ip})).is_err(), "{ip}")
    }
    assert!(set_dns("x").is_err() && lock(&sent).is_empty());
    set_address(&json!({"fixed":false})).unwrap();
    set_dns("quad9").unwrap();
    assert_eq!(*lock(&sent), [json!({"method":"dhcp","ssid":"n"}), json!({"dns":["9.9.9.9","149.112.112.112"],"ssid":"n"})])
}
#[cfg(test)]
#[test]
fn saved_networks() {
    let t = "*AO My Home             wifi_0011aabbccdd_4d79_managed_psk\n*A  Other wifi_0011aabbccdd_00_managed_none\n    Near wifi_0011aabbccdd_11_managed_psk\n*A* x wifi_bad\n";
    assert_eq!(saved(t), [("My Home".to_owned(), "wifi_0011aabbccdd_4d79_managed_psk".to_owned()), ("Other".into(), "wifi_0011aabbccdd_00_managed_none".into())]);
}
