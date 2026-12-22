//! Scarlet's backend in Rust, 64-bit and static (docs/scarlet-architecture.md, step 2). It grows until it answers everything
//! aurorad does and then replaces it; until then it runs only for comparison and changes nothing on the TV.
//!   scarletd serve [port]    answer on 127.0.0.1 (7790)
//!   scarletd get <path>      print one answer
//!   scarletd compare <tv/>   answer the same questions as the Node modules in that folder and print every difference
mod http;
mod luna;
mod privacy;
mod services;
mod store;
use http::Request;
use serde_json::{json, Map, Value};
use std::time::Instant;

/// The launcher's settings with the defaults aurorad fills in (settingsResponse).
fn settings() -> Value {
    let mut s = store::object("settings.json");
    for retired in ["tvLaunchMode", "tvAppId", "streamingTheme"] {
        s.remove(retired);
    }
    let tab = |s: &Map<String, Value>, key: &str| {
        s.get(key)
            .filter(|v| {
                v.as_str()
                    .is_some_and(|v| !v.is_empty() && !(key == "tvTab" && v == "watched"))
            })
            .cloned()
            .unwrap_or(json!("integrated"))
    };
    let (tv, anime) = (tab(&s, "tvTab"), tab(&s, "animeTab"));
    let live = store::json("config.json")["blockLiveTv"] != false;
    s.insert("scarlet".into(), json!(true));
    s.insert("tvTab".into(), tv);
    s.insert("animeTab".into(), anime);
    s.insert("blockLiveTv".into(), json!(live));
    let mylook = store::json("mylook-theme.json");
    let base = &mylook["appearance"]["overallTheme"];
    let wall = mylook["wallpaper"]["id"].as_str().unwrap_or("");
    let dated = wall
        .strip_suffix("-mylook")
        .is_some_and(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()));
    if matches!(base.as_str(), Some("aurora" | "glass" | "midnight")) && dated {
        s.insert("mylookBase".into(), base.clone());
    }
    Value::Object(s)
}
fn handle(r: &Request) -> (u16, Value) {
    if r.method != "GET" || !r.body.is_null() {
        // Nothing is changed from here yet: writes stay with aurorad.
        return (405, json!({"error":"read only"}));
    }
    match r.path.split('?').next().unwrap_or("") {
        "/privacy" => (200, privacy::status()),
        "/settings" => (200, settings()),
        "/services" => (200, services::status()),
        "/health" => (
            200,
            json!({"ok":true,"version":env!("CARGO_PKG_VERSION"),"residentKb":resident()}),
        ),
        _ => (404, json!({"error":"not here yet"})),
    }
}
fn resident() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            l.strip_prefix("VmRSS:")?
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
/// Settings come from the running aurorad; privacy from the checkout's own module, never from an installed older one:
/// up to 2.6.10 asking it started LG's screen-recognition client.
fn theirs(path: &str, folder: &str) -> Value {
    if path == "/settings" {
        return http::get(7777, path).unwrap_or(Value::Null);
    }
    let node = |args: &[&str]| std::process::Command::new("node").args(args).output();
    if path == "/services" {
        let list = "console.log(JSON.stringify(require(process.argv[1])({}).list()))";
        return node(&["-e", list, &format!("{folder}/services.js")])
            .ok()
            .and_then(|o| serde_json::from_slice(&o.stdout).ok())
            .unwrap_or(Value::Null);
    }
    node(&[&format!("{folder}/privacy.js"), "status"])
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or(Value::Null)
}
fn compare(folder: &str) -> i32 {
    let mut failed = 0;
    for path in ["/settings", "/privacy", "/services"] {
        let start = Instant::now();
        let theirs = theirs(path, folder);
        let node = start.elapsed().as_millis();
        let start = Instant::now();
        let ours = handle(&Request::get(path)).1;
        let rust = start.elapsed().as_millis();
        let mut out = vec![];
        differences("", &theirs, &ours, &mut out);
        println!(
            "{path}: {} differences, Node {node} ms, scarletd {rust} ms",
            out.len()
        );
        for line in out.iter().take(20) {
            println!("  {line}")
        }
        failed += i32::from(!out.is_empty() || theirs.is_null());
    }
    println!("scarletd resident: {} KB", resident());
    failed
}
fn main() {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_IGN) };
    let args: Vec<_> = std::env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("compare") => compare(args.get(2).map_or("tv", String::as_str)),
        Some("get") => {
            let path = args.get(2).map_or("/health", String::as_str);
            println!("{}", handle(&Request::get(path)).1);
            0
        }
        Some("serve") => {
            let port = args.get(2).and_then(|p| p.parse().ok()).unwrap_or(7790);
            match http::serve(port, handle) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("scarletd: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("scarletd serve [port] | get <path> | compare <tv/>");
            2
        }
    };
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[test]
    fn writes_and_unknown_paths_are_refused() {
        let ask = |method: &str, path: &str, body: Value| {
            handle(&Request {
                method: method.into(),
                path: path.into(),
                body,
            })
            .0
        };
        assert_eq!(ask("POST", "/settings", json!({"a":1})), 405);
        assert_eq!(ask("GET", "/settings", json!({"a":1})), 405);
        assert_eq!(ask("GET", "/nothing", Value::Null), 404);
        assert_eq!(ask("GET", "/health?x=1", Value::Null), 200);
    }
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
    /// One connection carries several requests; a broken or oversized one ends it without an answer.
    #[test]
    fn the_server_keeps_connections_and_drops_nonsense() {
        const PORT: u16 = 17790;
        std::thread::spawn(|| http::serve(PORT, handle));
        let connect = || {
            (0..100)
                .find_map(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                    std::net::TcpStream::connect(("127.0.0.1", PORT)).ok()
                })
                .unwrap()
        };
        let talk = |text: &str| {
            let mut s = connect();
            s.write_all(text.as_bytes()).unwrap();
            let mut reply = String::new();
            let _ = s.read_to_string(&mut reply);
            reply
        };
        let two = talk("GET /health HTTP/1.1\r\n\r\nGET /nothing HTTP/1.1\r\nConnection: close\r\n\r\n");
        assert!(two.starts_with("HTTP/1.1 200 OK") && two.contains("HTTP/1.1 404 Not Found"));
        assert!(talk("POST /settings HTTP/1.0\r\nContent-Length: 2\r\n\r\n{}").contains("405"));
        assert_eq!(talk("GET / HTTP/1.1\r\nContent-Length: 99999999\r\n\r\n"), "");
        assert_eq!(talk("nonsense\r\n\r\n"), "");
        assert_eq!(http::get(PORT, "/health").unwrap()["ok"], true);
    }
}
