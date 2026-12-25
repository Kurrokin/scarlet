//! "Send a report" (tv/report.js): the last lines of the log without names, addresses and secrets, as an issue on GitHub when the owner put
//! a token here, else kept on the TV. A crash of the TV's system makes one by itself.
use crate::{base::{after, iso, run, unix_ms, uptime}, core, log, net::{self, Ask, Url}, settings::re, small, store};
use regex_lite::Regex;
use serde_json::{json, Value};
use std::{fs, os::unix::fs::MetadataExt, path::PathBuf};

const REPO: &str = "Kurrokin/scarlet";
pub const LOG: &str = "/tmp/aurorad.log";
const FAULT: &str = "/var/spool/klog-formatter/previous_fault_kernel_logs.tar.gz";
fn dir() -> PathBuf {
    store::base().join("reports")
}
fn hide_ipv6(t: &str) -> String {
    let fits = |c: char| c.is_ascii_hexdigit() || matches!(c, ':' | '.');
    let (mut out, mut word) = (String::new(), String::new());
    let flush = |out: &mut String, word: &mut String| {
        let bare = word.trim_end_matches([':', '.']);
        // Also with its port behind it.
        let cut = [bare, bare.rsplit_once(':').map_or("", |b| b.0)].into_iter().find(|w| w.matches(':').count() >= 2 && w.parse::<std::net::Ipv6Addr>().is_ok());
        match cut {
            Some(w) => *out += &format!("<ip>{}", &word[w.len()..]),
            None => *out += word,
        }
        word.clear()
    };
    for c in t.chars() {
        if fits(c) {
            word.push(c)
        } else {
            flush(&mut out, &mut word);
            out.push(c)
        }
    }
    flush(&mut out, &mut word);
    out
}
/// Every text in quotes with a space in it: in a report on GitHub it can be a title.
fn hide_titles(t: &str) -> String {
    re!(r#""[^"\n:,{}\[\]]*\s[^"\n:,{}\[\]]*""#).replace_all(t, "\"<text>\"").into_owned()
}
/// Takes out what says who and where the viewer is. `names`: this TV's network and Plex server, found in any line.
fn clean(t: &str, names: &[String]) -> String {
    let mut t = t.to_owned();
    for n in names.iter().map(|n| n.trim()).filter(|n| n.chars().count() >= 2) {
        if let Ok(r) = Regex::new(&format!("(?i)(^|[^A-Za-z0-9_]){}($|[^A-Za-z0-9_])", regex_lite::escape(n))) {
            // Twice: two names side by side share the sign between them.
            for _ in 0..2 {
                t = r.replace_all(&t, "${1}<name>${2}").into_owned()
            }
        }
    }
    t = hide_ipv6(&t);
    for (r, with) in [
        (re!(r"(?i)\bconnected to [^\n]+"), "connected to <name>"),
        (re!(r#"(?i)\b(e?ssid["']?\s*[:=]\s*)(?:"[^"\n]*"|'[^'\n]*'|[^,;}\n]+)"#), "$1<name>"),
        // Aurora's service writes into the same log.
        (re!(r"\bserver .*\((home network|Plex relay|internet)\)"), "server <name> ($1)"),
        (re!(r"(?i)\b[\w.-]+\.plex\.direct\b"), "<plex address>"),
        (re!(r"\b(?:\d{1,3}\.){3}\d{1,3}\b"), "<ip>"),
        (re!(r"(?i)\b[0-9a-f]{2}(?:[:-][0-9a-f]{2}){5}\b"), "<mac>"),
        (re!(r#"(?i)https?://watched\.cx/[^\s|)"']*"#), "watched.cx/<page>"),
        (re!(r#"/library/metadata/\d+[^\s"')]*"#), "/library/metadata/<item>"),
        (re!(r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|[A-Za-z0-9_-]{32,})\b"), "<secret>"),
    ] {
        t = r.replace_all(&t, with).into_owned()
    }
    t
}
/// Only fixed words about the crash, never the raw stack.
fn describe(t: &str) -> String {
    let panic = t.lines().rfind(|l| l.contains("Kernel panic")).unwrap_or("").to_lowercase();
    let mut out: Vec<&str> = vec![];
    if panic.contains("out of memory") {
        out.push("System memory exhausted before restart.")
    }
    if panic.contains("alignment exception") && t.contains("cfg80211_remain_on_channel_expired") && t.contains("p2pDevFsmRunEventTimeout") && t.contains("[wlan_mt7668_usb]") {
        out.push("Wi-Fi Direct channel expiry on the wlan_mt7668_usb driver stack.")
    }
    let marks = ["Kernel panic", "Out of memory", "oom-killer", "Free swap", "OOM notifier", "Unable to handle", "BUG:", "watchdog"];
    let lines: Vec<&str> = t.lines().filter(|l| marks.iter().any(|m| l.contains(m))).collect();
    out.extend(&lines[lines.len().saturating_sub(40)..]);
    out.join("\n").trim().to_owned()
}
fn token() -> Option<String> {
    let t = store::text("github-report-token").trim().to_owned();
    re!(r"^[\w-]{20,255}$").is_match(&t).then_some(t)
}
fn pending() -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(dir()).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| re!(r"^report-\d+\.md$").is_match(n))).collect();
    all.sort();
    all
}
fn state() -> Value {
    store::json("reports/state.json")
}
fn keep_state(k: &str, v: Value) {
    let _ = fs::create_dir_all(dir());
    let mut s = Value::Object(store::object("reports/state.json"));
    s[k] = v;
    store::save("reports/state.json", &s);
}
pub fn status() -> Value {
    json!({"available":true,"direct":token().is_some(),"pending":pending().len(),"last":state()["last"]})
}
/// The same in every text of a value, which stays what it is.
pub fn clean_value(v: &mut Value, clean: &impl Fn(&str) -> String) {
    match v {
        Value::String(s) => *s = clean(s),
        Value::Array(a) => a.iter_mut().for_each(|v| clean_value(v, clean)),
        Value::Object(o) => o.values_mut().for_each(|v| clean_value(v, clean)),
        _ => {}
    }
}
/// Takes out what says who and where this viewer is. Titles stay: for what does not leave this TV.
pub fn cleaner() -> impl Fn(&str) -> String {
    let c = core::connection();
    let names: Vec<String> = [c["wifi"]["ssid"].as_str(), store::remembered("wifiJoined").as_str(), store::json("plex.json")["server"]["name"].as_str()].into_iter().flatten().map(str::to_owned).collect();
    move |t| clean(t, &names)
}
fn build(kind: &str, note: &str) -> String {
    let plain = cleaner();
    let scrub = |t: &str| hide_titles(&plain(t));
    let m = core::memory();
    let front = core::front();
    let mut l = vec![format!("**Kind:** {kind}"), format!("**Service:** {}", env!("CARGO_PKG_VERSION")), format!("**When:** {}", small::stamp()), format!("**TV uptime:** {:.0} min", uptime() / 60.),
        format!("**In front:** {}", if front.is_empty() { "?" } else { &front }), format!("**Memory:** {} MB available, {} MB swap free", m.available, m.swap)];
    if kind == "kernel-fault" {
        l.push("\nThe app, uptime and free memory above were read after the restart.".into())
    }
    if !note.is_empty() {
        l.push(format!("\n**From the owner:** {}", scrub(note).chars().take(500).collect::<String>()))
    }
    if let Ok(meta) = fs::metadata(FAULT) {
        let text = describe(&run("sh", &["-c", &format!("tar -xzOf {FAULT} 2>/dev/null | grep -E 'Kernel panic|Out of memory|oom-killer|Free swap|OOM notifier|Unable to handle|BUG:|watchdog|cfg80211_remain_on_channel_expired|p2pDevFsmRunEventTimeout' | tail -100")], 15_000).out);
        if !text.is_empty() {
            l.push(format!("\n### Last kernel fault ({}, `{FAULT}`)\n```\n{}\n```", iso(meta.mtime() * 1000), scrub(&text)))
        }
    }
    let log = fs::read(LOG).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|_| "(no log)".into());
    let lines: Vec<&str> = log.lines().collect();
    l.push(format!("\n### Service log (last 150 lines, cleaned)\n```\n{}\n```", scrub(&lines[lines.len().saturating_sub(150)..].join("\n"))));
    l.join("\n")
}
pub fn send(note: &str, kind: &str) -> Value {
    let kind = if kind == "kernel-fault" { kind } else { "report" };
    let title = format!("{} from the TV, service {}, {} UTC", if kind == "report" { "Report" } else { "Kernel fault" }, env!("CARGO_PKG_VERSION"), small::stamp()[..16].replace('T', " "));
    let body = build(kind, note);
    let with = |mut v: Value| {
        v.as_object_mut().unwrap().extend(status().as_object().unwrap().clone());
        v
    };
    if let Some(t) = token() {
        let url = Url::parse(&format!("https://api.github.com/repos/{REPO}/issues")).unwrap();
        let headers = vec![("Authorization", format!("Bearer {t}")), ("Accept", "application/vnd.github+json".into()), ("User-Agent", "Aurora-tv-report".into()), ("Content-Type", "application/json".into()), ("X-GitHub-Api-Version", "2022-11-28".into())];
        let r = net::fetch(Ask { method: "POST", headers, body: Some(json!({"title":title,"body":body,"labels":["crash-report"]}).to_string().into_bytes()), ..Ask::get(url) });
        match r {
            Ok(r) if r.status == 201 => {
                let v = r.json().unwrap_or_default();
                let (url, number) = (v["html_url"].as_str().unwrap_or(""), v["number"].as_i64().unwrap_or(0));
                keep_state("last", json!({"at":unix_ms(),"issue":url,"number":number}));
                log!("report sent to GitHub: {url}");
                return with(json!({"sent":true,"url":url,"number":number}));
            }
            r => log!("report: GitHub did not take it ({}); kept on the TV", r.map_or_else(|e| e, |r| r.status.to_string())),
        }
    }
    let _ = fs::create_dir_all(dir());
    let name = format!("report-{}.md", unix_ms());
    store::save_at(&dir().join(&name), &format!("# {title}\n\n{body}\n"));
    let all = pending();
    for old in &all[..all.len().saturating_sub(20)] {
        let _ = fs::remove_file(old);
    }
    keep_state("last", json!({"at":unix_ms(),"kept":name}));
    log!("report kept on the TV: {name}");
    with(json!({"sent":false,"kept":name}))
}
/// A crash newer than the last one reported becomes a report, once the network is up.
pub fn start() {
    after(90_000, || {
        let Ok(m) = fs::metadata(FAULT) else { return };
        let at = m.mtime() as f64 * 1000. + (m.mtime_nsec() / 1000) as f64 / 1000.;
        if state()["fault"].as_f64().is_some_and(|f| f + 1. >= at) {
            return;
        }
        log!("kernel fault log from {} found: making a report", iso(at as i64));
        send("", "kernel-fault");
        keep_state("fault", json!(at))
    });
}
#[cfg(test)]
#[test]
fn nothing_personal_stays() {
    // In a recorded bug titles stay, and it stays readable by a program.
    let mut v = json!({"action":"Say(\"Midnight has no glass.\")","at":["10.0.0.4 in \"Home Net\""],"n":1});
    clean_value(&mut v, &|t| clean(t, &["Home Net".into()]));
    assert_eq!(v, json!({"action":"Say(\"Midnight has no glass.\")","at":["<ip> in \"<name>\""],"n":1}));
    let t = hide_titles(&clean("Wi-Fi Home Net here fe80::1:32400 at 10.0.0.4 aa:bb:cc:dd:ee:ff ssid: \"My Net\", \"A Title\" x.plex.direct 0123456789abcdef0123456789abcdef connected to Foo\n12:30:01 at", &["Home Net".into()]));
    assert_eq!(t, "Wi-Fi <name> here <ip>:32400 at <ip> <mac> ssid: <name>, \"<text>\" <plex address> <secret> connected to <name>\n12:30:01 at");
    assert_eq!(describe("a\nKernel panic: Out of memory\nother"), "System memory exhausted before restart.\nKernel panic: Out of memory");
}
