//! Luna calls through `luna-send`: the TV's luna-service2 library is 32-bit only, this program is 64-bit.
use serde_json::{json, Value};
use crate::base::{lock, sleep, spawn};
use std::{
    io::{BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::{atomic::{AtomicU32, Ordering}, mpsc, Arc, Mutex},
    time::Duration,
};

pub fn call(uri: &str, params: Value) -> Value {
    call_for(uri, params, 5000)
}
pub fn call_for(uri: &str, params: Value, ms: u64) -> Value {
    let refused = |text: &str| json!({"returnValue":false,"errorText":text});
    let Ok(mut child) = Command::new("luna-send")
        .args(["-n", "1", "-w", &ms.to_string(), uri, &params.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return refused("luna-send unavailable");
    };
    let mut out = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut out).take(8 << 20).read_to_end(&mut text);
        let _ = tx.send(text);
    });
    // luna-send ends by itself at its own timeout; two more seconds only cover a hung process.
    let text = rx
        .recv_timeout(Duration::from_millis(ms + 2000))
        .unwrap_or_else(|_| {
            let _ = child.kill();
            vec![]
        });
    let _ = child.wait();
    parse(&text).unwrap_or_else(|| refused("no answer"))
}
/// What luna-send printed. Most answers are a table; the media pipelines come as a bare list.
fn parse(text: &[u8]) -> Option<Value> {
    let i = text.iter().position(|b| matches!(b, b'{' | b'['))?;
    serde_json::from_slice(&text[i..]).ok()
}
#[cfg(test)]
#[test]
fn tables_and_lists() {
    assert_eq!(parse(b"\n{\"a\":[1]}\n"), Some(json!({"a":[1]})));
    assert_eq!(parse(b"[]\n"), Some(json!([])));
    assert_eq!(parse(b" [{\"a\":1},{\"b\":2}]"), Some(json!([{"a":1},{"b":2}])));
    assert_eq!(parse(b"nothing"), None);
}
/// `settings` of a settings-service answer, or null.
pub fn settings(query: Value) -> Value {
    let mut r = call(
        "luna://com.webos.settingsservice/getSystemSettings",
        query,
    );
    if r["returnValue"] == false {
        return Value::Null;
    }
    r["settings"].take()
}
/// Whether the TV did it.
pub fn done(r: &Value) -> bool {
    r["returnValue"] == true
}
/// Asked again and again: a refusal with the reason in the log.
pub fn why(r: &Value) -> String {
    r["errorText"].as_str().unwrap_or("?").chars().take(200).collect()
}
struct Heard(Child);
impl Drop for Heard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// The subscriptions that run, to end them with the service.
static HEARD: Mutex<Vec<u32>> = Mutex::new(vec![]);
/// Every answer of a subscription, until it ends or `word` says false.
fn hear(uri: &str, params: &Value, stop: Option<Arc<AtomicU32>>, mut word: impl FnMut(Value)) {
    let child = Command::new("luna-send").args(["-i", uri, &params.to_string()]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let Ok(child) = child else { return crate::log!("subscription: {uri} luna-send unavailable") };
    let pid = child.id();
    lock(&HEARD).push(pid);
    let mut child = Heard(child);
    if let Some(s) = &stop {
        // 1: ended before it began.
        if s.compare_exchange(0, pid, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            lock(&HEARD).retain(|p| *p != pid);
            return;
        }
    }
    let mut lines = BufReader::new(child.0.stdout.take().unwrap());
    let mut line = vec![];
    while lines.by_ref().take(4 << 20).read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
        if let Some(v) = parse(&line) {
            word(v)
        }
        line.clear()
    }
    // Under the lock no other thread ends a program that took over this number.
    lock(&HEARD).retain(|p| *p != pid);
}
/// Listens for good. `start` runs before each try: what was known may be old after a break.
pub fn subscribe(uri: &'static str, params: Value, start: impl Fn() + Send + 'static, word: impl Fn(Value) + Send + 'static) {
    let mut params = params;
    params["subscribe"] = json!(true);
    spawn(move || loop {
        start();
        hear(uri, &params, None, &word);
        sleep(3000)
    })
}
/// One subscription with an end. luna-send inherits that SIGTERM is blocked here (main.rs): only SIGKILL ends it.
pub struct Listening(Arc<AtomicU32>);
impl Drop for Listening {
    fn drop(&mut self) {
        let pid = self.0.swap(1, Ordering::SeqCst);
        if pid > 1 {
            let heard = lock(&HEARD);
            if heard.contains(&pid) {
                unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            }
        }
    }
}
pub fn listen(uri: String, params: Value, word: impl Fn(Value) + Send + 'static, end: impl FnOnce() + Send + 'static) -> Listening {
    let stop = Arc::new(AtomicU32::new(0));
    let mine = Arc::clone(&stop);
    spawn(move || {
        hear(&uri, &params, Some(mine), word);
        end()
    });
    Listening(stop)
}
/// The service ends: nothing it started goes on listening.
pub fn quiet() {
    for pid in lock(&HEARD).drain(..) {
        unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    }
}
