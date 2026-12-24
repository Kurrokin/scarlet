//! SSH and the network (tv/ssh.js, tv/plex-route.js): the Homebrew SSH server is started again when it does not answer, the way to the router
//! and to the computers that use SSH is kept warm, and the Wi-Fi is joined again when it is cut although it says it is connected.
use crate::{base::{lock, now, run, sleep, spawn, unix_ms}, core, idle::is_input, log, plex, saver, store, wifi};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::Read, net::{Ipv4Addr, TcpStream}, path::Path, sync::{atomic::{AtomicBool, Ordering}, Mutex}, time::{Duration, Instant}};

const MARKER: &str = "/var/luna/preferences/webosbrew_sshd_enabled";
const DROPBEAR: &str = "/media/developer/apps/usr/palm/services/org.webosbrew.hbchannel.service/bin/dropbear";
const HOST_KEY: &str = "/var/lib/webosbrew/sshd/dropbear_ed25519_host_key";
/// The rows of /proc/net/tcp: local address, other address, state, inode.
fn sockets(text: &str) -> impl Iterator<Item = (&str, &str, &str, &str)> {
    text.lines().skip(1).filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        Some((*f.get(1)?, *f.get(2)?, *f.get(3)?, *f.get(9)?))
    })
}
fn answers(host: &str) -> bool {
    let Ok(mut s) = TcpStream::connect_timeout(&(host.parse::<std::net::IpAddr>().unwrap(), 22).into(), Duration::from_millis(1800)) else { return false };
    let end = Instant::now() + Duration::from_millis(1800);
    let (mut text, mut b) = (vec![], [0; 256]);
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|l| !l.is_zero()) {
        let _ = s.set_read_timeout(Some(left));
        match s.read(&mut b) {
            Ok(n) if n > 0 && text.len() < 2048 => text.extend_from_slice(&b[..n]),
            _ => return false,
        }
        if text.windows(8).any(|w| w == b"SSH-2.0-") {
            return true;
        }
    }
    false
}
fn check_ssh() {
    static FAILED: Mutex<u32> = Mutex::new(0);
    let Ok(mut failed) = FAILED.try_lock() else { return };
    let there = |f: &str| Path::new(f).exists();
    if !there(MARKER) || !there(DROPBEAR) || !there(HOST_KEY) {
        return;
    }
    let tables: Vec<String> = ["/proc/net/tcp", "/proc/net/tcp6"].iter().filter_map(|f| fs::read_to_string(f).ok()).collect();
    if tables.is_empty() {
        return;
    }
    let ears: Vec<String> = tables.iter().flat_map(|t| sockets(t)).filter(|s| s.2 == "0A" && s.0.ends_with(":0016")).map(|s| format!("socket:[{}]", s.3)).collect();
    if !ears.is_empty() {
        if answers("127.0.0.1") || answers("::1") {
            *failed = 0;
            return;
        }
        *failed += 1;
        if *failed < 3 {
            return;
        }
        // Only the server that owns the socket is ended; the sessions of people who are connected stay.
        let mut owners = vec![];
        for p in fs::read_dir("/proc").into_iter().flatten().flatten() {
            let Some(pid) = p.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            let exe = fs::read_link(p.path().join("exe")).map(|e| e.to_string_lossy().trim_end_matches(" (deleted)").to_owned());
            if exe.as_deref().ok() == Some(DROPBEAR) && fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten().any(|f| fs::read_link(f.path()).is_ok_and(|l| ears.iter().any(|e| l == Path::new(e)))) {
                owners.push(pid)
            }
        }
        let [owner] = owners[..] else { return log!("SSH listener did not answer; owner is not the configured Homebrew parent") };
        unsafe { libc::kill(owner, libc::SIGTERM) };
        log!("Restarting unresponsive Homebrew SSH listener after three failed banner checks")
    }
    if there(MARKER) {
        let r = run(DROPBEAR, &["-r", HOST_KEY], 5000);
        *failed = 0;
        if r.ok { log!("Restored the configured Homebrew SSH listener") } else { log!("Homebrew SSH recovery: {}", r.err.trim()) }
    }
}
fn address(hex: &str) -> Option<Ipv4Addr> {
    // Little-endian on the TV.
    (hex.len() == 8).then(|| u32::from_str_radix(hex, 16).ok()).flatten().map(|n| n.to_le_bytes().into())
}
/// The way out: the network device and the router.
fn route(text: &str) -> Option<(String, Ipv4Addr)> {
    text.lines().skip(1).find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        let ip = address(f.get(2)?)?;
        (*f.get(1)? == "00000000" && !ip.is_unspecified()).then(|| (f[0].to_owned(), ip))
    })
}
/// The computers at home that are connected over SSH.
fn peers(text: &str, own: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (local, other, state, _) in sockets(text) {
        if let Some(ip) = address(other.split(':').next().unwrap_or("")).filter(|ip| local.ends_with(":0016") && state == "01" && ip.is_private()).map(|ip| ip.to_string()) {
            if ip != own && !out.contains(&ip) {
                out.push(ip)
            }
        }
    }
    out
}
#[derive(Default)]
struct Lan {
    said: String,
    peers: Option<HashMap<String, i64>>,
    misses: u32,
    tries: u32,
    tried: f64,
    joined: bool,
    /// Rounds without an answer, for computers that answered since the start.
    heard: HashMap<String, u32>,
}
const FILE: &str = "lan-peers.json";
fn learn(l: &mut Lan, own: &str) -> Vec<String> {
    let known = l.peers.get_or_insert_with(|| store::object(FILE).into_iter().filter_map(|(k, v)| Some((k.parse::<Ipv4Addr>().ok()?.to_string(), v.as_i64()?))).collect());
    let t = unix_ms();
    let before: Vec<String> = known.keys().cloned().collect();
    for ip in peers(&fs::read_to_string("/proc/net/tcp").unwrap_or_default(), own) {
        known.insert(ip, t);
    }
    // For a week, four at most.
    known.retain(|_, at| t - *at < 7 * 86_400_000);
    let mut order: Vec<(String, i64)> = known.iter().map(|(k, v)| (k.clone(), *v)).collect();
    order.sort_by_key(|o| -o.1);
    order.truncate(4);
    known.retain(|k, _| order.iter().any(|o| o.0 == *k));
    if known.len() != before.len() || before.iter().any(|b| !known.contains_key(b)) {
        store::save(FILE, &Value::Object(known.iter().map(|(k, v)| (k.clone(), json!(v))).collect()));
        log!("LAN: SSH computers: {}", known.len())
    }
    known.keys().cloned().collect()
}
const ARPING: &str = "/usr/bin/arping";
/* The TV's Wi-Fi can be connected, get an answer from the router, and still reach nobody on the wired side. Pings do not repair that; joining
   again does. When a computer that answered is gone for two rounds: nobody at all answers a request to everyone: the way is cut, join again
   at once. The router answers it: the computer may only be off, join again once while nothing plays. */
fn repair(l: &mut Lan, device: &str, router: Ipv4Addr, answers: bool, lost: &[String]) {
    if !device.starts_with("wl") {
        return;
    }
    let someone = l.heard.values().any(|n| *n == 0);
    let cut = !run(ARPING, &["-b", "-c", "3", "-w", "3", "-I", device, &router.to_string()], 4000).ok;
    // A router that only ignores pings.
    if !answers && (someone || !cut) {
        return;
    }
    // While something plays: one short try when the way is cut. Off and on waits for the end.
    let plays = !is_input(&core::front()) && saver::plays();
    if plays && (!cut || l.tries > 0) || l.tries > 0 && now() - l.tried < if l.tries < 3 { 120_000. } else { 1_800_000. } {
        return;
    }
    l.tried = now();
    l.tries += 1;
    l.joined = true;
    let switch = cut && l.tries > 1;
    log!("LAN: {} -> joining the Wi-Fi again ({})", if answers { format!("{} computers cannot be reached{}", lost.len(), if cut { ", nor anyone else on the network" } else { "" }) } else { "the router is silent".into() },
        if switch { "off and on" } else { "same access point" });
    if !wifi::busy() {
        if switch {
            wifi::off_and_on()
        } else if !run("/usr/sbin/wpa_cli", &["-i", device, "reattach"], 4000).out.lines().any(|l| l.starts_with("OK")) {
            log!("LAN: could not join again")
        }
    }
    // A computer that is only switched off is not missed a second time.
    if !cut {
        for ip in lost {
            l.heard.remove(ip);
        }
    }
    l.misses = 0
}
fn tick(l: &mut Lan) {
    let own = core::address();
    if own.parse::<Ipv4Addr>().is_err() {
        return;
    }
    let Some((device, router)) = route(&fs::read_to_string("/proc/net/route").unwrap_or_default()) else { return };
    let arping = Path::new(ARPING).exists();
    let hears = |ip: &str| run(ARPING, &["-c", "1", "-w", "1", "-I", &device, ip], 4000).ok;
    if arping {
        run(ARPING, &["-U", "-c", "1", "-w", "1", "-I", &device, &own], 4000);
    }
    let ping = |ip: &str, wait: &str| run("ping", &["-c", "1", "-W", wait, "-I", &device, ip], 4000).ok;
    let ok = ping(&router.to_string(), "2");
    let said = format!("router {}", if ok { "answers" } else { "does not answer" });
    if said != l.said {
        log!("LAN: {said}");
        l.said = said
    }
    l.misses = if ok { 0 } else { l.misses + 1 };
    let mut lost = vec![];
    for ip in learn(l, &own) {
        if !arping {
            ping(&ip, "1");
        } else if hears(&ip) {
            if l.joined && l.heard.get(&ip) != Some(&0) {
                (l.joined, l.tries) = (false, 0);
                log!("LAN: a computer answers again")
            }
            l.heard.insert(ip, 0);
        } else if let Some(n) = l.heard.get_mut(&ip) {
            *n += 1;
            if *n >= 2 {
                lost.push(ip)
            }
        }
    }
    if arping && (!lost.is_empty() || l.misses >= 3) {
        repair(l, &device, router, ok, &lost)
    }
}
/// The TV woke up: SSH is looked at now and not in 15 s.
pub fn wake() {
    spawn(|| if core::up() { check_ssh() })
}
pub fn start() {
    spawn(|| {
        let mut lan = Lan { tried: f64::MIN, ..Lan::default() };
        loop {
            sleep(15_000);
            if core::up() {
                check_ssh();
                wifi::check();
                tick(&mut lan)
            }
        }
    });
    if store::base().join("plex-lan-route").exists() {
        spawn(|| loop {
            check_route();
            sleep(30_000)
        })
    }
}

/* ---- the Plex server's own way through the router, where the owner asked for it (plex-lan-route) ---- */
#[derive(Default)]
struct Way {
    followed: String,
    silent: u32,
}
/// The value after a word: "default via 10.0.0.1 dev wlan0".
fn word<'a>(line: &'a str, name: &str) -> &'a str {
    let mut w = line.split_whitespace();
    w.by_ref().find(|x| *x == name).and_then(|_| w.next()).unwrap_or("")
}
/* The route is only for the times the TV cannot reach the server directly: beside a working direct way it sends the TV's answers over the
   router, those of an SSH session too. When the server answers ARP, our own route goes; after two checks without an answer it comes back. */
fn follow(way: &mut Way, ip: &dyn Fn(&[&str]) -> Option<String>, moved: &str, direct: &dyn Fn(&str, &str) -> bool) -> bool {
    let config = store::text("plex-lan-route");
    let mut c = config.split_whitespace();
    let (Some(host), Some(gateway), None) = (c.next(), c.next(), c.next()) else { return false };
    let four = |t: &str| t.parse::<Ipv4Addr>().ok().map(|i| i.octets());
    let (Some(_), Some(g)) = (four(host), four(gateway)) else { return false };
    let to = if four(moved).is_some_and(|m| m[..3] == g[..3] && m != g) { moved } else { host };
    let before = if way.followed.is_empty() { host.to_owned() } else { way.followed.clone() };
    if to != before {
        log!("Plex server has another address now: the route follows it");
        ip(&["-4", "route", "del", &format!("{before}/32"), "via", gateway, "proto", "static"]);
        way.silent = 0
    }
    way.followed = to.into();
    let Some(defaults) = ip(&["-4", "route", "show", "default"]) else { return false };
    let Some(device) = defaults.lines().find(|l| l.starts_with("default") && word(l, "via") == gateway).map(|l| word(l, "dev")).filter(|d| !d.is_empty()) else { return false };
    let target = format!("{to}/32");
    let Some(now) = ip(&["-4", "route", "show", &target]) else { return false };
    let now: Vec<&str> = now.lines().filter(|l| !l.trim().is_empty()).collect();
    let ours = |l: &&&str| word(l, "via") == gateway && word(l, "proto") == "static";
    if direct(to, device) {
        way.silent = 0;
        if now.iter().find(ours).is_none() || ip(&["-4", "route", "del", &target, "via", gateway, "proto", "static"]).is_none() {
            return false;
        }
        log!("Plex LAN route removed: the server answers directly on {device}");
        return true;
    }
    way.silent += 1;
    if now.iter().any(|l| word(l, "via") == gateway && word(l, "dev") == device) {
        return false;
    }
    if if now.is_empty() { way.silent < 2 } else { now.len() != 1 || now.iter().find(ours).is_none() } {
        return false;
    }
    let how = if now.is_empty() { "add" } else { "replace" };
    if ip(&["-4", "route", how, &target, "via", gateway, "dev", device, "proto", "static"]).is_none() {
        return false;
    }
    log!("Plex LAN route refreshed via {device}");
    true
}
/// True when the way changed.
pub fn check_route() -> bool {
    static WAY: Mutex<Option<Way>> = Mutex::new(None);
    static AWAY: AtomicBool = AtomicBool::new(false);
    if AWAY.load(Ordering::Relaxed) || !store::base().join("plex-lan-route").exists() {
        return false;
    }
    let mut way = lock(&WAY);
    let ip = |args: &[&str]| { let r = run("ip", args, 2500); r.ok.then_some(r.out) };
    follow(way.get_or_insert_default(), &ip, &plex::lan_address(), &|host, device| run(ARPING, &["-f", "-c", "2", "-w", "2", "-I", device, host], 4000).ok)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables() {
        let r = "Iface\tDestination\tGateway\tFlags\nwlan0\t0000000A\t00000000\t0001\nwlan0\t00000000\t8A00000A\t0003\n";
        assert_eq!(route(r), Some(("wlan0".into(), "10.0.0.138".parse().unwrap())));
        let t = "  sl  local rem st\n 0: 0600000A:0016 0500000A:D431 01 0 0 0 0 0 77\n 1: 0600000A:0016 08080808:1 01 0 0 0 0 0 78\n 2: 00000000:0016 00000000:0000 0A 0 0 0 0 0 79\n 3: 0600000A:0050 0700000A:1 01 0 0 0 0 0 80\n";
        assert_eq!(peers(t, "10.0.0.6"), ["10.0.0.5"]);
        assert_eq!(sockets(t).filter(|s| s.2 == "0A").map(|s| s.3).collect::<Vec<_>>(), ["79"]);
    }
}
