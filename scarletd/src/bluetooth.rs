//! Bluetooth devices for Quick Settings (tv/bluetooth.js): the ones this TV knows and the ones nearby. The TV has two managers: btaudiosrc for
//! headphones and speakers, bthidmanager for keyboards, mice and gamepads. The Magic Remote is in neither and is never touched.
use crate::{base::{after, cancel, lock, now, sleep, spawn}, log, luna::{self, Listening}, settings::re, store::{self, list}};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, sync::Mutex};

const AUDIO: &str = "luna://com.webos.service.btaudiosrc/";
const INPUT: &str = "luna://com.webos.service.bthidmanager/";
const ADAPTER: &str = "luna://com.webos.service.bluetooth2/adapter/";
const SEARCH: u64 = 25_000;
const CONNECT: u64 = 25_000;
#[derive(Clone, Debug)]
struct Device {
    address: String,
    name: String,
    audio: bool,
    known: bool,
    connected: bool,
}
fn clean(v: &Value) -> String {
    v.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(60).collect()
}
fn is_mac(a: &str) -> bool {
    re!("(?i)^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$").is_match(a)
}
/// Should the remote ever be in a list, it is left alone all the same.
fn is_remote(name: &str) -> bool {
    re!(r"(?i)^LGE?[ -]?(?:MR|M-)|\bAN-?MR\d|magic remote").is_match(name)
}
fn wireless(output: &str) -> bool {
    output.starts_with("bt_") || output.starts_with("tv_speaker_bluetooth") || output.starts_with("tv_speaker_bt")
}
struct Known {
    devices: Vec<Device>,
    /// Whether that half of the list is an answer: a silent TV says nothing about who is connected.
    audio: bool,
    input: bool,
    on: Option<bool>,
    visible: bool,
}
impl Known {
    fn answered(&self, audio: bool) -> bool {
        if audio { self.audio } else { self.input }
    }
}
fn known() -> Known {
    let ask = |uri: String| luna::call_for(&uri, json!({}), 4000);
    let (a, i, d) = std::thread::scope(|s| {
        let a = s.spawn(move || ask(format!("{AUDIO}getPairedDevices")));
        let i = s.spawn(move || ask(format!("{INPUT}getPairedDeviceLists")));
        let d = ask(format!("{ADAPTER}getStatus"));
        (a.join().unwrap_or_default(), i.join().unwrap_or_default(), d)
    });
    sort_out(&a, &i, &d)
}
fn sort_out(a: &Value, i: &Value, d: &Value) -> Known {
    let mut devices = vec![];
    for x in list(&a["devices"]) {
        let address = x["address"].as_str().unwrap_or("");
        if is_mac(address) {
            devices.push(Device { address: address.into(), name: clean(&x["name"]), audio: true, known: true, connected: x["state"] == "connected" })
        }
    }
    for x in list(&i["deviceLists"]) {
        let (address, name) = (x["deviceAddr"].as_str().unwrap_or(""), clean(&x["deviceName"]));
        if x["isPaired"] == true && is_mac(address) && !is_remote(&name) {
            devices.push(Device { address: address.into(), name, audio: false, known: true, connected: x["isConnected"] == true })
        }
    }
    let adapters = d["adapters"].as_array();
    Known {
        devices,
        audio: a["returnValue"] != false,
        input: i["returnValue"] != false,
        on: adapters.map(|a| a.iter().any(|a| a["powered"] == true)),
        visible: adapters.is_some_and(|a| a.iter().any(|a| a["discoverable"] == true)),
    }
}
/// While new connections are off: who may stay, and when each other one was sent away last.
struct Closed {
    turn: u64,
    allowed: HashMap<bool, HashSet<String>>,
    tried: HashMap<String, (u32, f64)>,
    wanted: String,
    until: f64,
    /// When the next look is due that one of them waits for.
    due: f64,
    _ears: Vec<Listening>,
}
struct State {
    turn: u64,
    found: Vec<Device>,
    search: Option<(u64, Vec<Listening>)>,
    /// The device that is being connected (true) or disconnected.
    job: Option<(String, bool)>,
    failed: String,
    heard: f64,
    closed: Option<Closed>,
    coming: bool,
}
static STATE: Mutex<State> = Mutex::new(State { turn: 0, found: vec![], search: None, job: None, failed: String::new(), heard: f64::MIN, closed: None, coming: false });
const BEFORE: &str = "bluetooth-before.json";
fn recall() -> String {
    store::json(BEFORE)["output"].as_str().unwrap_or("").to_owned()
}
/// Where the sound was without a headphone, kept on disk.
fn remember(output: &str) {
    if !output.is_empty() && !wireless(output) && output != recall() {
        store::save(BEFORE, &json!({"output":output}));
    }
}
fn output() -> String {
    luna::settings(json!({"category":"sound","keys":["soundOutput"]}))["soundOutput"].as_str().unwrap_or("").to_owned()
}
pub fn status() -> Result<Value, String> {
    let k = known();
    if !k.audio && !k.input {
        return Err("The TV did not answer about Bluetooth".into());
    }
    let mut s = lock(&STATE);
    let mut all = k.devices;
    for d in &s.found {
        if !all.iter().any(|a| a.address.eq_ignore_ascii_case(&d.address)) {
            all.push(d.clone())
        }
    }
    for d in &mut all {
        if d.name.is_empty() {
            d.name = "Unnamed device".into()
        }
    }
    all.sort_by_cached_key(|d| (if d.connected { 0 } else if d.known { 1 } else { 2 }, d.name.to_lowercase()));
    let devices: Vec<Value> = all.iter().map(|d| {
        let mut v = json!({"address":d.address,"name":d.name,"kind":if d.audio { "audio" } else { "input" },"known":d.known,"connected":d.connected});
        if let Some((_, on)) = s.job.as_ref().filter(|j| j.0 == d.address) {
            v["busy"] = json!(if *on { "connecting" } else { "disconnecting" })
        }
        if s.failed == d.address {
            v["failed"] = json!(true)
        }
        v
    }).collect();
    // The TV can connect a known speaker by itself: where the sound was before is noted while the list is open.
    if s.job.is_none() && now() - s.heard > 60_000. {
        s.heard = now();
        spawn(|| remember(&output()))
    }
    Ok(json!({"on":k.on,"open":s.closed.is_none(),"searching":s.search.is_some(),"devices":devices}))
}
fn stop_search() {
    let Some(old) = lock(&STATE).search.take() else { return };
    cancel(old.0);
    drop(old);
    spawn(|| drop(luna::call_for(&format!("{INPUT}cancelDiscovery"), json!({}), 3000)))
}
fn seen(address: &Value, name: &Value, audio: bool) {
    let (address, name) = (address.as_str().unwrap_or(""), clean(name));
    let mut s = lock(&STATE);
    if is_mac(address) && !name.is_empty() && !is_remote(&name) && s.found.len() < 40 {
        s.found.retain(|d| d.address != address);
        s.found.push(Device { address: address.into(), name, audio, known: false, connected: false })
    }
}
fn start_search() {
    let mut s = lock(&STATE);
    if s.search.is_some() {
        return;
    }
    s.found.clear();
    s.failed.clear();
    // The search of each manager ends when nobody listens any more.
    let ears = vec![
        luna::listen(format!("{AUDIO}startDiscovery"), json!({"subscribe":true}), |m| if m["device"].is_object() { seen(&m["device"]["address"], &m["device"]["name"], true) }, || {}),
        luna::listen(format!("{INPUT}subscribeDiscovery"), json!({"subscribe":true}), |m| seen(&m["address"], if m["name"].is_string() { &m["name"] } else { &m["deviceName"] }, false), || {}),
    ];
    s.search = Some((after(SEARCH, stop_search), ears));
    spawn(|| drop(luna::call(&format!("{INPUT}requestDiscovery"), json!({}))))
}
const OFF: &str = "New Bluetooth connections are off";
pub fn search(on: bool) -> Result<Value, String> {
    if on && lock(&STATE).closed.is_some() {
        return Err(OFF.into());
    }
    if on { start_search() } else { stop_search() }
    status()
}
/// The sound follows a speaker that came or went. The TV can move it by itself meanwhile: what counts is where it was before.
fn route_sound(connected: bool, was: &str) {
    let at = output();
    if at.is_empty() {
        return;
    }
    let mut to = String::new();
    if connected {
        remember(was);
        if !wireless(&at) {
            to = "bt_soundbar".into()
        }
    } else if wireless(was) {
        let k = known();
        // Another speaker keeps the sound.
        if k.audio && !k.devices.iter().any(|d| d.audio && d.connected) {
            to = Some(recall()).filter(|r| !r.is_empty()).unwrap_or_else(|| "tv_speaker".into())
        }
    }
    if !to.is_empty() && to != at {
        luna::call_for("luna://com.webos.service.apiadapter/audio/changeSoundOutput", json!({"output":to}), 4000);
    }
}
/// The TV answers before the connection is there: its own list says when it is.
fn change(d: &Device, connect: bool) -> bool {
    let (uri, body, ms) = match (d.audio, connect) {
        (true, _) => (format!("{AUDIO}{}", if connect { "connect" } else { "disconnect" }), json!({"address":d.address}), CONNECT),
        (_, true) => (format!("{INPUT}requestConnect"), json!({"name":d.name,"address":d.address}), CONNECT),
        _ => (format!("{INPUT}requestDisconnect"), json!({"deviceAddr":d.address}), 10_000),
    };
    spawn(move || drop(luna::call_for(&uri, body, ms)));
    let end = now() + if connect { CONNECT as f64 } else { 10_000. };
    while now() < end {
        sleep(800);
        let k = known();
        if k.answered(d.audio) && k.devices.iter().any(|x| x.address == d.address && x.connected) == connect {
            return true;
        }
    }
    false
}
pub fn toggle(address: &str) -> Result<Value, String> {
    if !is_mac(address) {
        return Err("Not a Bluetooth address".into());
    }
    {
        let mut s = lock(&STATE);
        if s.job.is_some() {
            return Err("One device at a time".into());
        }
        s.job = Some((address.into(), true))
    }
    let begin = || -> Result<Device, String> {
        let k = known();
        let mut s = lock(&STATE);
        let d = k.devices.into_iter().chain(s.found.clone()).find(|d| d.address == address).ok_or("That device is no longer there. Search again")?;
        if s.closed.is_some() && !d.connected {
            return Err(OFF.into());
        }
        s.job = Some((address.into(), !d.connected));
        s.failed.clear();
        Ok(d)
    };
    let d = match begin() {
        Ok(d) => d,
        Err(e) => {
            lock(&STATE).job = None;
            return Err(e);
        }
    };
    let connect = !d.connected;
    if connect {
        // A connection and a search disturb each other.
        stop_search()
    }
    spawn(move || {
        let was = if d.audio { output() } else { String::new() };
        let ok = change(&d, connect);
        if !ok {
            lock(&STATE).failed = d.address.clone()
        } else if d.audio {
            route_sound(connect, &was)
        }
        log!("Bluetooth: {} {} {}", if connect { "connect" } else { "disconnect" }, if d.audio { "audio" } else { "input" }, if ok { "done" } else { "did not happen" });
        lock(&STATE).job = None
    });
    status()
}
fn show(on: bool) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    luna::call_for(&format!("{ADAPTER}setState"), json!({"discoverable":on}), 4000);
}
/* The switch of Quick Settings: off lets nothing new in, and is not Bluetooth off. The remote is a Bluetooth device on the same adapter:
   without power the TV would lose it. So off means: no search, the TV cannot be found, and a headphone or gamepad that comes by itself is
   disconnected again. What is connected when it is switched off stays until it leaves. */
fn guard(turn: u64) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let still = || lock(&STATE).closed.as_ref().is_some_and(|c| c.turn == turn);
    if !still() {
        return;
    }
    let k = known();
    if k.visible && still() {
        show(false)
    }
    // Where the sound goes back to when a headphone has to leave.
    if k.audio && !k.devices.iter().any(|d| d.audio && d.connected) {
        remember(&output())
    }
    let mut next = f64::MAX;
    for audio in [true, false] {
        if !k.answered(audio) {
            continue;
        }
        let here: Vec<&Device> = k.devices.iter().filter(|d| d.audio == audio && d.connected).collect();
        for d in &here {
            {
                let mut s = lock(&STATE);
                let Some(c) = s.closed.as_mut().filter(|c| c.turn == turn) else { return };
                let allowed = c.allowed.entry(audio).or_insert_with(|| here.iter().map(|d| d.address.clone()).collect());
                allowed.retain(|a| here.iter().any(|d| d.address == *a));
                if allowed.contains(&d.address) {
                    continue;
                }
                // Chosen in the list just before the switch went off: that one was wanted.
                if c.wanted == d.address && now() < c.until {
                    allowed.insert(d.address.clone());
                    continue;
                }
                // Nobody knows what it is: it could be the remote.
                if !audio && d.name.is_empty() {
                    continue;
                }
                let (times, at) = c.tried.get(&d.address).copied().unwrap_or((0, f64::MIN));
                if now() < at {
                    next = next.min(at);
                    continue;
                }
                // Five times at once; one that keeps coming back waits 10 s, 20 s and so on, at most a minute.
                let times = if now() - at > 300_000. { 1 } else { times + 1 };
                let rest = if times <= 5 { 1000. } else { (5000. * f64::from(1 << (times - 5).min(10))).min(60_000.) };
                c.tried.insert(d.address.clone(), (times, now() + rest));
            }
            log!("Bluetooth: new connections are off, {} disconnected", if audio { "audio" } else { "input" });
            let was = if audio { output() } else { String::new() };
            // Only sound that went to the headphone comes back: what the viewer chose meanwhile stays.
            if change(d, false) && audio && (wireless(&was) || wireless(&output())) {
                route_sound(false, "bt_")
            }
        }
        if here.is_empty() {
            if let Some(c) = lock(&STATE).closed.as_mut().filter(|c| c.turn == turn) {
                c.allowed.insert(audio, HashSet::new());
            }
        }
    }
    if next < f64::MAX {
        let mut s = lock(&STATE);
        // One look is enough: an earlier one finds this device too.
        if let Some(c) = s.closed.as_mut().filter(|c| c.turn == turn && !(c.due > now() && c.due <= next)) {
            c.due = next;
            after((next - now()).max(0.) as u64, move || guard(turn));
        }
    }
}
/// The three listeners tell of one change together: one look for all of them.
fn later(turn: u64) {
    let mut s = lock(&STATE);
    if s.closed.as_ref().is_some_and(|c| c.turn == turn) && !std::mem::replace(&mut s.coming, true) {
        after(300, move || {
            lock(&STATE).coming = false;
            guard(turn)
        });
    }
}
fn hear(turn: u64, uri: String) -> Listening {
    // A listener that ends, because its service started again, comes back after 5 s.
    let again = uri.clone();
    luna::listen(uri, json!({"subscribe":true}), move |_| later(turn), move || {
        after(5000, move || {
            if lock(&STATE).closed.as_ref().is_some_and(|c| c.turn == turn) {
                let ear = hear(turn, again);
                if let Some(c) = lock(&STATE).closed.as_mut().filter(|c| c.turn == turn) {
                    c._ears.push(ear)
                }
                later(turn)
            }
        });
    })
}
/// `starting`: the TV was just switched on, so what is connected came by itself.
pub fn open(on: bool, starting: bool) {
    if on {
        let was = lock(&STATE).closed.take();
        if was.is_some() {
            drop(was);
            spawn(|| show(true))
        }
        return;
    }
    if lock(&STATE).closed.is_some() {
        return;
    }
    stop_search();
    let turn = {
        let mut s = lock(&STATE);
        s.turn += 1;
        s.found.clear();
        s.failed.clear();
        let turn = s.turn;
        let ears = [format!("{AUDIO}getPairedDevices"), format!("{INPUT}subscribeDevicesStatus"), format!("{ADAPTER}getStatus")].map(|u| hear(turn, u)).into();
        let wanted = s.job.as_ref().filter(|j| j.1).map_or(String::new(), |j| j.0.clone());
        let allowed = if starting { HashMap::from([(true, HashSet::new()), (false, HashSet::new())]) } else { HashMap::new() };
        s.closed = Some(Closed { turn, allowed, tried: HashMap::new(), wanted, until: now() + CONNECT as f64, due: 0., _ears: ears });
        turn
    };
    spawn(move || while lock(&STATE).closed.as_ref().is_some_and(|c| c.turn == turn) {
        guard(turn);
        sleep(60_000)
    })
}
#[cfg(test)]
#[test]
fn the_remote_is_never_in_the_list() {
    let k = sort_out(&json!({"returnValue":true,"devices":[{"address":"aa:bb:cc:dd:ee:01","name":"Buds\u{1}","state":"connected"},{"address":"x"}]}),
        &json!({"returnValue":true,"deviceLists":[{"deviceAddr":"aa:bb:cc:dd:ee:02","deviceName":"LGE MR24","isPaired":true,"isConnected":true},{"deviceAddr":"aa:bb:cc:dd:ee:03","deviceName":"Pad","isPaired":true}]}),
        &json!({"adapters":[{"powered":true,"discoverable":false}]}));
    let names: Vec<_> = k.devices.iter().map(|d| (d.name.as_str(), d.connected)).collect();
    assert_eq!(names, [("Buds", true), ("Pad", false)]);
    assert_eq!((k.on, k.visible, k.audio), (Some(true), false, true));
    assert!(!sort_out(&json!({"returnValue":false}), &json!({"returnValue":true}), &json!({})).audio);
    assert!(is_remote("AN-MR600") && is_remote("LG Magic Remote") && !is_remote("LG Tone") && wireless("bt_soundbar") && !wireless("external_arc"));
}
