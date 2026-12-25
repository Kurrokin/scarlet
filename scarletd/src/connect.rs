//! AirPlay, Chromecast, Miracast, discovery, voice and LG's optional services: each a switch that holds (tv/connectivity.js).
use crate::{base::{after, every, lock, run, spawn, Ran}, core, log, luna, net, settings::re, small::cover, store::{self, list, tables}};
use regex_lite::Regex;
use serde_json::{json, Map, Value};
use std::{collections::{BTreeMap, BTreeSet, HashMap, HashSet}, fs, net::{Ipv4Addr, UdpSocket}, path::Path, sync::Mutex, time::{Duration, Instant}};

const IDS: [&str; 6] = ["airplay", "chromecast", "miracast", "discovery", "voice", "webos"];
fn group(id: &str) -> &'static Regex {
    match id {
        "airplay" => re!(r"(?i)^(?:airplay(?:d|2|-adaptor)?|com\.webos\.service\.airplay(?:2|[.-]adaptor)?)\.(?:service|socket)$"),
        "chromecast" => re!(r"(?i)^(?:chromecast(?:d|-provisioning)?|cast-provisioning|com\.webos\.(?:service\.)?chromecast(?:\.cell|[.-]provisioning)?)\.(?:service|socket)$"),
        "miracast" => re!(r"(?i)^(?:miracast(?:d|-adaptor)?|wfd(?:-adaptor)?|com\.webos\.service\.(?:miracast|wifidisplay|wfd))\.(?:service|socket)$"),
        "discovery" => re!(r"(?i)^(?:netscan(?:d)?|device-discovery|ssdp-discovery-lgtv|com\.webos\.service\.(?:netscan|devicediscovery|networkdevice(?:scan|discovery)))\.(?:service|socket)$"),
        _ => re!(r"(?i)^(?:farfield(?:voice|voiced)?|voice-listener|voiceconductor|voiceinput|wakeword(?:d)?|com\.webos\.service\.(?:farfieldvoice|voicelistener|wakeword))\.(?:service|socket)$"),
    }
}
/* The receivers themselves: LG's bus starts them on demand, so a mask never reached them. While they are off an empty file in memory
   covers the programs. Chromecast runs in a jail that sees them at a second place. */
fn receivers(id: &str) -> &'static [&'static str] {
    match id {
        "airplay" => &["/usr/sbin/airplay"],
        "chromecast" => &["/media/system/apps/usr/palm/services/com.webos.chromecast.cell/com.webos.chromecast.cell",
            "/var/palm/jail/com.webos.chromecast/media/system/apps/usr/palm/services/com.webos.chromecast.cell/com.webos.chromecast.cell",
            "/media/system/apps/usr/palm/services/com.webos.chromecast.core/com.webos.chromecast.core",
            "/var/palm/jail/com.webos.chromecast/media/system/apps/usr/palm/services/com.webos.chromecast.core/com.webos.chromecast.core"],
        _ => &[],
    }
}
const COVER: &str = "/run/aurora-cast.block";
const RUNTIME: &str = "/run/aurora-connectivity";
const MASKS: &str = "/run/systemd/system.control";
const FILE: &str = "connectivity.json";
static STATUS: Mutex<Value> = Mutex::new(Value::Null);
static ONE: Mutex<()> = Mutex::new(());
fn wanted(id: &str) -> bool {
    store::json(FILE)[id].as_bool().unwrap_or(id == "webos")
}
pub fn known(id: &str) -> bool {
    IDS.contains(&id)
}
fn end_programs(files: &[&str]) {
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
        let line = fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let program = String::from_utf8_lossy(line.split(|b| *b == 0).next().unwrap_or_default()).into_owned();
        if files.contains(&program.as_str()) && unsafe { libc::kill(pid, libc::SIGTERM) } == 0 {
            log!("ended {}", program.rsplit('/').next().unwrap_or(""))
        }
    }
}
/// Covers or frees the receivers of a feature. False when one is not as asked for.
fn hold(id: &str, off: bool) -> bool {
    let mut right = true;
    for file in receivers(id) {
        match cover::hold(file, COVER, off) {
            Ok(r) => right &= r,
            Err(e) => {
                log!("{id}: {e}");
                right = false
            }
        }
    }
    // One that runs already keeps its ports open until it ends.
    if off && right && !receivers(id).is_empty() {
        end_programs(receivers(id))
    }
    right
}
fn hold_all() -> HashSet<&'static str> {
    ["airplay", "chromecast"].into_iter().filter(|id| !hold(id, !wanted(id))).collect()
}
fn systemctl(args: &[&str]) -> Option<String> {
    let slow = matches!(args[0], "daemon-reload" | "list-unit-files");
    let Ran { ok, out, err } = run("systemctl", args, if slow { 12_000 } else { 4500 });
    if !ok {
        log!("Feature controls: {} {}", args[0], err.lines().next().unwrap_or("failed"))
    }
    ok.then_some(out)
}
fn table(file: &str) -> Map<String, Value> {
    fs::read(Path::new(RUNTIME).join(file)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn keep(file: &str, v: &Map<String, Value>) {
    let _ = fs::create_dir_all(RUNTIME);
    store::save_at(&Path::new(RUNTIME).join(file), &format!("{:#}", Value::Object(v.clone())));
}
/* The C4's Wi-Fi driver can crash the TV when Wi-Fi Direct changes its channel. With Miracast off, and only where the owner asked for it
   (wifi-direct-guard.json), discovery is paused in the supplicant. Taken back by who made it, because the supplicant does not tell. */
fn direct(pause: bool) {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    let before = table("wifi-direct.json");
    let asked = pause && store::json("wifi-direct-guard.json")["enabled"] == true;
    let was = before.get("socket").and_then(Value::as_str).unwrap_or("").to_owned();
    if !asked && was.is_empty() || !Path::new("/sys/module/wlan_mt7668_usb").exists() {
        return;
    }
    let Ok(m) = fs::metadata("/var/run/wpa_supplicant/p2p0") else { return };
    if !m.file_type().is_socket() {
        return;
    }
    let id = format!("{}:{}", m.ino(), m.ctime() as f64 * 1000. + (m.ctime_nsec() / 1000) as f64 / 1000.);
    // Node wrote the same moment with other digits behind the point.
    let ours = !was.is_empty() && was.split('.').next() == id.split('.').next();
    if if asked { ours && !before.contains_key("pending") } else { !ours } {
        return;
    }
    let p2p = |args: &[&str]| {
        let all: Vec<&str> = ["-i", "p2p0"].iter().chain(args).copied().collect();
        run("/usr/sbin/wpa_cli", &all, 1500).out.trim().to_owned()
    };
    let note = |pending: bool| {
        let mut t = Map::new();
        t.insert("socket".into(), json!(id));
        if pending {
            t.insert("pending".into(), json!(true));
        }
        keep("wifi-direct.json", &t)
    };
    if asked {
        let idle = p2p(&["get", "p2p_disabled"]) == "0" && p2p(&["status"]).lines().any(|l| l == "wpa_state=DISCONNECTED")
            && !fs::read_dir("/sys/class/net").into_iter().flatten().flatten().any(|n| n.file_name().to_string_lossy().starts_with("p2p-"));
        if !idle {
            return;
        }
        note(true)
    }
    let r = p2p(&["p2p_set", "disabled", if asked { "1" } else { "0" }]);
    if r != "OK" {
        if asked && r == "FAIL" {
            keep("wifi-direct.json", &Map::new())
        }
        return log!("Wi-Fi Direct guard: change not confirmed");
    }
    log!("Wi-Fi Direct guard: {}", if asked { "paused discovery" } else { "restored discovery" });
    if asked { note(false) } else { keep("wifi-direct.json", &Map::new()) }
}
fn is_null(file: &Path) -> bool {
    fs::read_link(file).is_ok_and(|t| t == Path::new("/dev/null"))
}
/// `asked`: the viewer switched something. Otherwise a reload waits (core::web_free).
fn apply(asked: bool) -> Value {
    let may = asked || core::web_free();
    let mut wrong = hold_all();
    if wanted("miracast") {
        direct(false)
    }
    let (files, active) = std::thread::scope(|s| {
        let a = s.spawn(|| systemctl(&["list-units", "--type=service,socket", "--state=active,activating", "--no-legend", "--no-pager"]));
        (systemctl(&["list-unit-files", "--type=service,socket", "--no-legend", "--no-pager"]), a.join().ok().flatten())
    });
    let Some(files) = files else {
        // systemctl can be too slow while the TV starts: what is known stays, and it is asked again soon.
        let old = lock(&STATUS).clone();
        let all: Map<String, Value> = IDS.iter().map(|id| {
            let there = old[*id]["available"] == true || receivers(id).iter().any(|f| Path::new(f).exists());
            ((*id).to_owned(), json!({"enabled":wanted(id),"available":there,"applied":false}))
        }).collect();
        static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !ASKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            after(10_000, || {
                ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
                refresh()
            });
        }
        *lock(&STATUS) = Value::Object(all.clone());
        return Value::Object(all);
    };
    let unit_name = |u: &str| re!(r"^[a-zA-Z0-9_.-]+\.(?:service|socket)$").is_match(u);
    let unit_files: HashMap<&str, &str> = files.lines().filter_map(|l| {
        let mut w = l.split_whitespace();
        Some((w.next()?, w.next().unwrap_or("")))
    }).filter(|u| unit_name(u.0)).collect();
    let running: HashSet<&str> = active.as_deref().unwrap_or("").lines().filter_map(|l| l.trim().trim_start_matches('●').split_whitespace().next()).collect();
    let mut owned = table("masks.json");
    let units: BTreeSet<String> = unit_files.keys().map(|u| (*u).to_owned()).chain(owned.keys().filter(|u| unit_name(u)).cloned()).collect();
    let optional: HashSet<&str> = list(&tables()["services"]).iter().filter_map(|s| s["unit"].as_str()).collect();
    let members: Vec<(&str, Vec<&String>)> = IDS.iter().map(|id| (*id, units.iter().filter(|u| if *id == "webos" { optional.contains(u.as_str()) } else { group(id).is_match(u) }).collect())).collect();
    let (mut stop, mut resume) = (BTreeSet::new(), BTreeSet::new());
    static RELOAD: Mutex<bool> = Mutex::new(false);
    let mut reload = lock(&RELOAD);
    let _ = fs::create_dir_all(MASKS);
    for (id, units) in &members {
        for unit in units.iter().map(|u| u.as_str()) {
            let file = Path::new(MASKS).join(unit);
            let masked = unit_files.get(unit).is_some_and(|s| s.starts_with("masked"));
            if !wanted(id) {
                if fs::symlink_metadata(&file).is_err() && !masked {
                    if !may {
                        wrong.insert(id);
                        continue;
                    }
                    // Whose mask it is is written down first, so a cut in between can be repaired.
                    let was = running.contains(unit) || owned.get(unit).is_some_and(|v| *v == true);
                    owned.insert(unit.into(), json!(was));
                    keep("masks.json", &owned);
                    if std::os::unix::fs::symlink("/dev/null", &file).is_err() {
                        wrong.insert(id);
                        continue;
                    }
                    *reload = true
                } else if !is_null(&file) && !masked {
                    wrong.insert(id);
                    continue;
                }
                if active.is_none() || running.contains(unit) {
                    stop.insert(unit.to_owned());
                }
            } else if let Some(ran) = owned.get(unit).cloned() {
                if is_null(&file) {
                    let _ = fs::remove_file(&file);
                    *reload = true
                }
                if ran == true && !is_null(&Path::new("/run/systemd/transient").join(unit)) {
                    resume.insert(unit.to_owned());
                } else {
                    owned.remove(unit);
                    keep("masks.json", &owned)
                }
            } else if *id != "webos" && masked {
                wrong.insert(id);
            }
        }
    }
    let many = |first: &[&str], units: &BTreeSet<String>| {
        let all: Vec<&str> = first.iter().copied().chain(units.iter().map(String::as_str)).collect();
        systemctl(&all)
    };
    // One that was cut off after 12 s is asked for again every two minutes: not under a web app either.
    // Switched off while a web app is open, a feature is only stopped now and systemd reads its mask later. Switched on it needs the
    // reload: the viewer wants it now.
    // One that was off only since then never had its mask read: nothing to take back.
    let masked = || many(&["show", "--no-pager", "--property=LoadState"], &resume).is_none_or(|t| t.contains("LoadState=masked"));
    let read = if asked { *reload && (!core::web_waits() || !resume.is_empty() && masked()) } else { may };
    let reload_failed = *reload && read && systemctl(&["daemon-reload"]).is_none();
    if read && !reload_failed {
        *reload = false
    }
    let stop_failed = !stop.is_empty() && many(&["stop", "--no-block"], &stop).is_none();
    let start_failed = !resume.is_empty() && (reload_failed || many(&["start", "--no-block"], &resume).is_none());
    if !resume.is_empty() && !start_failed {
        for u in &resume {
            owned.remove(u);
        }
        keep("masks.json", &owned)
    }
    let mut states: HashMap<String, BTreeMap<String, String>> = HashMap::new();
    if reload_failed || stop_failed || start_failed {
        let all: BTreeSet<String> = members.iter().flat_map(|m| m.1.iter().map(|u| (*u).clone())).collect();
        let told = if all.is_empty() { None } else { many(&["show", "--no-pager", "--property=Id,LoadState,ActiveState"], &all) }.unwrap_or_default();
        for block in told.split("\n\n") {
            let t: BTreeMap<String, String> = block.lines().filter_map(|l| l.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
            if let Some(id) = t.get("Id") {
                states.insert(id.clone(), t);
            }
        }
    }
    let status: Map<String, Value> = members.iter().map(|(id, units)| {
        let on = wanted(id);
        let fine = |unit: &String| {
            if !(reload_failed || stop_failed && stop.contains(unit) || start_failed && resume.contains(unit)) {
                return true;
            }
            let Some(s) = states.get(unit) else { return false };
            let (load, active) = (s.get("LoadState").map_or("", String::as_str), s.get("ActiveState").map_or("", String::as_str));
            if !on {
                return load == "masked" && matches!(active, "inactive" | "failed");
            }
            !(resume.contains(unit) && !matches!(active, "active" | "activating")) && (load == "loaded" || *id == "webos" && load == "masked")
        };
        ((*id).to_owned(), json!({"enabled":on,"available":!units.is_empty(),"applied":!units.is_empty() && !wrong.contains(id) && units.iter().all(|u| fine(u))}))
    }).collect();
    let status = Value::Object(status);
    *lock(&STATUS) = status.clone();
    if !wanted("miracast") && status["miracast"]["applied"] == true {
        direct(true)
    }
    status
}
fn refresh() {
    let _one = lock(&ONE);
    apply(false);
}
pub fn cached() -> Value {
    lock(&STATUS).clone()
}
pub fn status() -> Value {
    let now = cached();
    if !now.is_null() {
        return now;
    }
    let _one = lock(&ONE);
    let now = cached();
    if now.is_null() { apply(false) } else { now }
}
pub fn set(id: &str, on: bool) -> Value {
    let _one = lock(&ONE);
    let all: Map<String, Value> = IDS.iter().map(|i| ((*i).to_owned(), json!(if *i == id { on } else { wanted(i) }))).collect();
    store::save(FILE, &Value::Object(all));
    let r = apply(true);
    // LG's bus starts a receiver when it is asked something.
    let ask: &[&'static str] = match id {
        "airplay" => &["luna://airplay.service/getStatus"],
        "chromecast" => &["luna://com.webos.service.chromecast.provisioning/getStatus", "luna://com.webos.chromecast.cell/getStatus"],
        _ => &[],
    };
    if on {
        std::thread::scope(|s| for uri in ask {
            s.spawn(move || luna::call_for(uri, json!({}), 3000));
        })
    }
    r
}
pub fn start() {
    spawn(|| {
        // The receivers go at once, before systemctl has answered.
        {
            let _one = lock(&ONE);
            hold_all();
        }
        crate::base::sleep(5000);
        refresh()
    });
    every(120_000, refresh)
}
/// What a phone or PC has to look for, what is connected, and what is on the network.
pub fn page(id: &str) -> Value {
    let short = |v: &Value| v.as_str().unwrap_or("").chars().take(60).collect::<String>();
    if cached()[id]["enabled"] != true {
        return json!({ "id": id });
    }
    match id {
        "airplay" => json!({"id":id,"name":short(&luna::settings(json!({"category":"network","keys":["deviceName"]}))["deviceName"])}),
        "chromecast" => {
            let url = net::Url::parse("http://127.0.0.1:8008/setup/eureka_info?params=name").unwrap();
            let v = net::fetch(net::Ask { ms: 2500, ..net::Ask::get(url) }).ok().and_then(|r| r.json()).unwrap_or_default();
            json!({"id":id,"name":short(&v["name"])})
        }
        "miracast" => {
            let r = luna::call_for("luna://com.webos.service.miracast/getConnectedDeviceInfo", json!({}), 3000);
            let name = [&r["deviceName"], &r["deviceInfo"]["deviceName"], &r["device"]["name"]].into_iter().map(short).find(|n| !n.is_empty());
            json!({"id":id,"connected":name.filter(|_| luna::done(&r)).unwrap_or_default()})
        }
        "discovery" => json!({"id":id,"devices":nearby()}),
        _ => json!({ "id": id }),
    }
}
/* What answers on the network (SSDP): one entry for each address, with the name the device gives itself. A description is read only from
   the device that answered, 64 kB and 1.5 s at most. */
fn nearby() -> Value {
    let own = core::address();
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return json!([]) };
    let ask = || {
        for st in ["ssdp:all", "upnp:rootdevice"] {
            let _ = socket.send_to(format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {st}\r\n\r\n").as_bytes(), "239.255.255.250:1900");
        }
    };
    ask();
    let start = Instant::now();
    let (mut again, mut seen, mut buf) = (true, Vec::<(Ipv4Addr, String, Option<net::Url>)>::new(), [0u8; 4096]);
    while start.elapsed() < Duration::from_millis(2600) {
        if again && start.elapsed() > Duration::from_millis(600) {
            again = false;
            ask()
        }
        let _ = socket.set_read_timeout(Some(Duration::from_millis(100)));
        let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
        let std::net::IpAddr::V4(ip) = from.ip() else { continue };
        if ip.is_loopback() || ip.to_string() == own {
            continue;
        }
        let text = String::from_utf8_lossy(&buf[..n]);
        let field = |name: &str| text.lines().find_map(|l| l.split_once(':').filter(|h| h.0.eq_ignore_ascii_case(name)).map(|h| h.1.trim().to_owned())).unwrap_or_default();
        let place = net::Url::parse(&field("location")).filter(|u| !u.https && u.host == ip.to_string());
        if let Some(s) = seen.iter_mut().find(|s| s.0 == ip) {
            if s.1.len() < 2000 {
                s.1 += &format!(" {}", field("st"))
            }
            s.2 = s.2.take().or(place)
        } else if seen.len() < 64 {
            seen.push((ip, field("st"), place))
        }
    }
    seen.truncate(12);
    let mut devices: Vec<Value> = std::thread::scope(|s| {
        let read: Vec<_> = seen.into_iter().map(|(ip, types, place)| s.spawn(move || {
            let mut text = vec![];
            if let Some(mut r) = place.and_then(|url| net::open(net::Ask { ms: 1500, ..net::Ask::get(url) }).ok()) {
                use std::io::Read;
                let _ = r.by_ref().take(65536).read_to_end(&mut text);
            }
            let text = String::from_utf8_lossy(&text).into_owned();
            let plain = |tag: &str| {
                let at = text.find(&format!("<{tag}>")).map(|i| &text[i + tag.len() + 2..]);
                let raw: String = at.and_then(|t| t.split('<').next()).unwrap_or("").chars().take(80).collect();
                let t = raw.replace("&apos;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&");
                t.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_owned()
            };
            let has = |w: &[&str]| w.iter().any(|w| types.to_lowercase().contains(w));
            let kind = if has(&["mediaserver"]) { "Media server" } else if has(&["internetgateway", "wandevice"]) { "Router" }
                else if has(&["mediarenderer", "dial-multiscreen", ":tv:"]) { "TV or player" } else if has(&["printer"]) { "Printer" } else { "Device" };
            let name = [plain("friendlyName"), plain("modelName")].into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| ip.to_string());
            json!({"address":ip.to_string(),"kind":kind,"name":name})
        })).collect();
        read.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    devices.sort_by_key(|d| d["name"].as_str().unwrap_or("").to_lowercase());
    json!(devices)
}
#[cfg(test)]
#[test]
fn groups_take_only_their_own() {
    assert!(group("airplay").is_match("airplay.service") && group("chromecast").is_match("com.webos.chromecast.cell.service"));
    assert!(group("voice").is_match("farfieldvoice.service") && !group("voice").is_match("voice.service"));
    for id in IDS {
        assert!(!group(id).is_match("wpa_supplicant.service") && !group(id).is_match("sam.service"));
    }
    assert!(known("webos") && !known("toString"));
}
