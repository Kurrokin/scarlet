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
    std::process::Command::new("node")
        .args([&format!("{folder}/privacy.js"), "status"])
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or(Value::Null)
}
fn compare(folder: &str) -> i32 {
    let mut failed = 0;
    for path in ["/settings", "/privacy"] {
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
