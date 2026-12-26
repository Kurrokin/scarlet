//! Scarlet's service, 64-bit and static (docs/scarlet-architecture.md): settings, apps, inputs, the remote's buttons, the screensaver, Plex and the
//! catalogs. It runs while Scarlet is Home; Aurora keeps its own (tv/aurorad.js).
//!   scarletd run [--boot]    the service on 127.0.0.1:7777
//!   scarletd serve [port]    answers there and does nothing by itself, for comparisons
//!   scarletd compare         asks the running service and this program the same questions and prints every difference
//!   scarletd hosts           puts the ad and telemetry blocker's table in place, once
mod apps;
mod base;
mod bluetooth;
mod boot;
mod buttons;
mod capture;
mod cat_anime;
mod cat_tv;
mod catalog;
mod connect;
mod core;
mod devtools;
mod first;
mod home;
mod http;
mod idle;
mod keys;
mod lan;
mod lists;
mod luna;
mod net;
mod panel;
mod picture;
mod places;
mod plex;
mod privacy;
mod relay;
mod remote;
mod report;
mod routes;
mod saver;
mod services;
mod settings;
mod signal;
mod small;
mod store;
mod text;
mod tube;
mod tvguard;
mod tvset;
mod update;
mod wallpapers;
mod wifi;
use serde_json::Value;
use std::time::Instant;

/// In KB: now ("VmRSS:"), or the most it ever was ("VmHWM:").
fn memory_kb(what: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            l.strip_prefix(what)?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .unwrap_or(0)
}
fn differences(path: &str, theirs: &Value, ours: &Value, out: &mut Vec<String>) {
    match (theirs, ours) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                let none = Value::Null;
                differences(
                    &format!("{path}.{key}"),
                    a.get(key).unwrap_or(&none),
                    b.get(key).unwrap_or(&none),
                    out,
                )
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{path}[{i}]"), a, b, out)
            }
        }
        (a, b) if a != b => {
            let short = |v: &Value| v.to_string().chars().take(90).collect::<String>();
            out.push(format!("{path}: Node {} | scarletd {}", short(a), short(b)))
        }
        _ => {}
    }
}
/// "/path", or "/path {json}" for a question with a body. A picture is told by its size and digest.
fn ask(port: u16, question: &str) -> Value {
    let (path, body) = question.split_once(' ').map_or((question, None), |(p, b)| (p, Some(b.as_bytes().to_vec())));
    let url = net::Url::parse(&format!("http://127.0.0.1:{port}{path}")).unwrap();
    let headers = vec![("Content-Type", "application/json".to_owned())];
    match net::fetch(net::Ask { method: if body.is_some() { "POST" } else { "GET" }, headers, body, ms: 60_000, ..net::Ask::get(url) }) {
        Ok(r) => r.json().unwrap_or_else(|| Value::String(format!("{} {} bytes {}", r.status, r.body.len(), base::sha256(&r.body)))),
        Err(e) => Value::String(e),
    }
}
/// The running service on 7777 and this program on a port of its own.
fn compare(paths: &[String]) -> i32 {
    const PORT: u16 = 7791;
    settings::load();
    base::spawn(|| drop(http::serve(PORT, routes::handle)));
    base::sleep(100);
    let all = ["/settings", "/config", "/apps?home=1", "/dock", "/inputs", "/wallpaper", "/wallpapers", "/picture", "/status", "/pixel-cleaning", "/sleep", "/tv-settings", "/bluetooth", "/volume", "/recent", "/wifi/state",
        "/remote", "/report", "/privacy", "/catalog-list/tv", "/catalog-list/anime", "/catalog-index/tv", "/plex/status", "/plex/sections", "/plex/ondeck", "/plex/search?query=the", "/scarlet/home", "/update"].map(str::to_owned);
    let mut failed = 0;
    for path in if paths.is_empty() { &all[..] } else { paths } {
        let time = |port| {
            let start = Instant::now();
            (ask(port, path), start.elapsed().as_millis())
        };
        let ((theirs, old), (ours, new)) = (time(7777), time(PORT));
        let mut out = vec![];
        differences("", &theirs, &ours, &mut out);
        println!("{path}: {} differences, running {old} ms, this {new} ms, {} characters", out.len(), ours.to_string().len());
        if ours["error"].is_string() || ours.is_string() {
            println!("  this: {}", ours.to_string().chars().take(160).collect::<String>())
        }
        for line in out.iter().take(12) {
            println!("  {line}")
        }
        failed += i32::from(!out.is_empty() || theirs.is_null());
    }
    println!("resident: {} KB, at most {} KB", memory_kb("VmRSS:"), memory_kb("VmHWM:"));
    failed
}
/// Stops what it listens to when the supervisor ends it.
fn end_well() {
    unsafe {
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        // Before any other thread starts: they all leave these signals to this one.
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        base::spawn(move || {
            let mut signal = 0;
            libc::sigwait(&set, &mut signal);
            core::leave(0)
        })
    }
}
fn service(cold: bool) -> i32 {
    end_well();
    settings::load();
    small::own_files::start();
    if !settings::on("scarletHome") {
        core::hand_over("Scarlet is not Home")
    }
    // Everything that answers a button stands before the first request.
    core::start();
    keys::start();
    saver::begin();
    boot::start(cold);
    first::start();
    remote::start();
    update::start();
    base::spawn(|| {
        connect::start();
        services::start();
        privacy::start();
        wallpapers::start();
        plex::start();
        report::start();
        lan::start();
        wifi::start();
        bluetooth::open(settings::unless_off("btOpen"), base::uptime() < 120.);
        give_tv_its_settings()
    });
    // Scarlet that is in front already but does not ask for its keys: crashed or hanging, or only started a moment ago.
    base::after(4000, || if core::front() == places::SCARLET && core::core().scarlet_seen < 0. { home::watch_start(false) });
    log!("listening on 127.0.0.1:7777, up {:.0} s", base::uptime());
    match http::serve(7777, routes::handle) {
        Ok(()) => 0,
        Err(e) => {
            log!("7777: {e}");
            core::leave(1)
        }
    }
}
/// A new TV gets the settings of the Dynamic Default once it has settled. Its picture belongs to Home, so this waits for Home.
fn give_tv_its_settings() {
    if !settings::tv_waits() {
        return;
    }
    base::sleep(60_000);
    while core::front() != places::SCARLET {
        base::sleep(30_000)
    }
    settings::give_tv(|id, v| tvset::write(id, v, &serde_json::Value::Null))
}
fn main() {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    let args: Vec<_> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("run") => service(args.get(2).is_some_and(|a| a == "--boot")),
        Some("version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("compare") => compare(&args[2..]),
        Some("hosts") => {
            let r = privacy::apply_hosts();
            log!("ad & telemetry blocker: {r}");
            i32::from(r["ok"] != true)
        }
        Some("serve") => {
            settings::load();
            match http::serve(args.get(2).and_then(|p| p.parse().ok()).unwrap_or(7790), routes::handle) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("scarletd: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("scarletd run [--boot] | serve [port] | compare [path...] | hosts");
            2
        }
    };
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    #[test]
    fn differences_name_the_exact_field() {
        let mut out = vec![];
        differences("", &json!({"a":[1,{"b":2}],"c":1}), &json!({"a":[1,{"b":3}],"d":1}), &mut out);
        let paths: Vec<_> = out.iter().map(|l| l.split(':').next().unwrap()).collect();
        assert_eq!(paths, [".a[1].b", ".c", ".d"]);
        out.clear();
        differences("", &json!({"a":1,"b":2}), &json!({"b":2,"a":1}), &mut out);
        assert!(out.is_empty());
    }
    fn answer(r: &http::Request, _: &mut std::net::TcpStream) -> http::Answer {
        match r.path.as_str() {
            "/health" => json!({"ok":true,"q":r.param("q"),"body":r.json()}).into(),
            _ => http::refuse(404, "nothing"),
        }
    }
    /// One connection carries several requests; a broken or oversized one ends it without an answer.
    #[test]
    fn the_server_keeps_connections_and_drops_nonsense() {
        const PORT: u16 = 17790;
        std::thread::spawn(|| http::serve(PORT, answer));
        let connect = || {
            (0..100).find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                std::net::TcpStream::connect(("127.0.0.1", PORT)).ok()
            }).unwrap()
        };
        let talk = |text: &str| {
            let mut s = connect();
            s.write_all(text.as_bytes()).unwrap();
            let mut reply = String::new();
            let _ = s.read_to_string(&mut reply);
            reply
        };
        let two = talk("GET /health?q=a%20b+c HTTP/1.1\r\n\r\nGET /nothing HTTP/1.1\r\nConnection: close\r\n\r\n");
        assert!(two.starts_with("HTTP/1.1 200 OK") && two.contains("\"q\":\"a b c\"") && two.contains("HTTP/1.1 404 Not Found"));
        assert!(talk("POST /health HTTP/1.0\r\nContent-Length: 7\r\n\r\n{\"a\":1}").contains("\"body\":{\"a\":1}"));
        assert_eq!(talk("GET / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n"), "");
        assert_eq!(talk("nonsense\r\n\r\n"), "");
        assert_eq!(ask(PORT, "/health")["ok"], true);
    }
    /// A question that waits is answered by another thread, and ends when who asked hangs up.
    #[test]
    fn waiting_ends_with_a_word_or_a_hang_up() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = std::net::TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (server, _) = l.accept().unwrap();
        let (bell, waiter) = http::Bell::pair().unwrap();
        let other = bell.clone();
        std::thread::spawn(move || assert!(other.say(json!(1))));
        assert_eq!(waiter.wait(&server, 3000), (Some(json!(1)), false));
        assert!(!bell.say(json!(2)));
        let (_bell, waiter) = http::Bell::pair().unwrap();
        assert_eq!(waiter.wait(&server, 20), (None, false));
        let (_bell, waiter) = http::Bell::pair().unwrap();
        client.write_all(b"").unwrap();
        drop(client);
        let start = Instant::now();
        assert_eq!(waiter.wait(&server, 5000), (None, true));
        assert!(start.elapsed().as_millis() < 2000 && http::gone(&server));
    }
}
