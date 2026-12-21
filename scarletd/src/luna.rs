//! Luna calls through `luna-send`: the TV's luna-service2 library is 32-bit only, this program is 64-bit.
use serde_json::{json, Value};
use std::{
    io::Read,
    process::{Command, Stdio},
    sync::mpsc,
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
    text.iter()
        .position(|b| *b == b'{')
        .and_then(|i| serde_json::from_slice(&text[i..]).ok())
        .unwrap_or_else(|| refused("no answer"))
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
