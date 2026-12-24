//! What is connected to the HDMI inputs, from the TV itself. The service says it too, but after power-on it answers half a minute
//! later than Home is there, and it has to be asked: here the TV answers at once and tells every change by itself.
use crate::ums::{checked, g_main_context_iteration, g_main_context_new, LSCall, LSCallCancel, LSGmainContextAttach, LSMessageGetPayload, LSRegister, Raw};
use serde_json::{json, Map, Value};
use std::{ffi::CStr, ptr, time::Duration};

/// The dot's state of one device as the input service describes it (also in scarletd, /inputs).
pub fn state(device: &Value) -> &'static str {
    let plugged = device["hdmiPlugIn"].as_bool().or(device["connected"].as_bool());
    if plugged == Some(false) {
        return "unplugged";
    }
    if device["hdmiSignalExist"] == true {
        return "on";
    }
    let cec = device["subList"].as_array().and_then(|l| {
        l.iter().find(|i| i["id"] == "SIMPLINK" && i["cecPower"].as_str().is_some_and(|p| !p.is_empty()))
    });
    match cec.and_then(|c| c["cecPower"].as_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "on" => return "on",
        "off" | "standby" => return "off",
        _ => {}
    }
    // A live port can lose video when a PC blanks its display.
    if device["activate"] == true {
        "idle"
    } else if device["hdmiSignalExist"] == false {
        "no-signal"
    } else {
        "unknown"
    }
}
/// The answer in the words of /inputs, by input. None: it is no list.
pub fn read(answer: &Value) -> Option<Value> {
    if answer["returnValue"] == false {
        return None;
    }
    let ports: Map<String, Value> = answer["devices"].as_array()?.iter().filter_map(|d| {
        let id = d["appId"].as_str().filter(|id| crate::model::PORTS.contains(id))?;
        Some((id.to_owned(), json!({"connected":d["connected"].as_bool(),"signalActive":d["hdmiSignalExist"].as_bool(),
            "deviceState":state(d),"label":d["label"].as_str().unwrap_or("")})))
    }).collect();
    Some(Value::Object(ports))
}
const STATES: [&str; 3] = ["connected", "signalActive", "deviceState"];
/// An answer of the service meets what the TV said by itself. The TV's word counts where it is `newer`, and where the service got
/// nothing from the TV. Otherwise the answer counts from here on: a change the TV keeps to itself must not hide it for good.
pub fn settle(inputs: &mut Value, ports: &mut Value, newer: bool) {
    for v in inputs["inputs"].as_array_mut().into_iter().flatten() {
        let Some(live) = v["id"].as_str().and_then(|id| ports.get_mut(id)) else { continue };
        let (from, to) = if newer || v["connected"].is_null() { (live, v) } else { (v, live) };
        for key in STATES {
            to[key] = from[key].clone()
        }
    }
}
/// Puts what the TV says into the list of inputs. Whether something changed.
pub fn merge(inputs: &mut Value, ports: &Value) -> bool {
    let mut changed = false;
    for v in inputs["inputs"].as_array_mut().into_iter().flatten() {
        let Some(live) = v["id"].as_str().and_then(|id| ports.get(id)).cloned() else { continue };
        for key in STATES {
            if v[key] != live[key] {
                v[key] = live[key].clone();
                changed = true
            }
        }
    }
    changed
}
struct Listener {
    say: Box<dyn Fn(Value)>,
    failed: bool,
    /// Told last: the same again wakes nobody. Behind another app nobody takes the answers either, and they would pile up.
    last: Value,
}
// Called while this thread iterates its own context, so nothing else touches the listener at that time.
extern "C" fn told(_: Raw, msg: Raw, user: Raw) -> bool {
    let to = unsafe { &mut *user.cast::<Listener>() };
    let text = unsafe { LSMessageGetPayload(msg) };
    let answer = if text.is_null() { None } else { serde_json::from_slice(unsafe { CStr::from_ptr(text) }.to_bytes()).ok() };
    match answer.as_ref().and_then(read) {
        Some(ports) if ports == to.last => {}
        Some(ports) => {
            to.last = ports.clone();
            (to.say)(ports)
        }
        None => to.failed = true,
    }
    true
}
/// Asks once and listens from then on, on a thread that sleeps in between.
pub fn listen(say: impl Fn(Value) + Send + 'static) {
    let _ = std::thread::Builder::new().name("ports".into()).spawn(move || unsafe {
        let context = g_main_context_new();
        let mut bus: Raw = ptr::null_mut();
        if context.is_null() || !checked(|e| LSRegister(ptr::null(), &mut bus, e)) || bus.is_null() || !checked(|e| LSGmainContextAttach(bus, context, e)) {
            return;
        }
        let to = Box::into_raw(Box::new(Listener { say: Box::new(say), failed: false, last: Value::Null }));
        // Right after power-on the input service may not be there yet, and it can start again later.
        let mut pause = 300;
        loop {
            (*to).failed = false;
            let mut token = 0;
            let uri = c"luna://com.webos.service.eim/getAllInputStatus";
            let asked = checked(|e| LSCall(bus, uri.as_ptr(), c"{\"subscribe\":true}".as_ptr(), told, to.cast(), &mut token, e));
            let since = std::time::Instant::now();
            while asked && !(*to).failed {
                g_main_context_iteration(context, 1);
            }
            if asked {
                checked(|e| LSCallCancel(bus, token, e));
            }
            pause = if since.elapsed() > Duration::from_secs(30) { 300 } else { (pause * 2).min(5_000) };
            std::thread::sleep(Duration::from_millis(pause))
        }
    });
}
/// `scarlet --ports`: what the TV answers to this very program, without a window. Nothing within five seconds is a failure.
pub fn print() -> i32 {
    let (tx, rx) = std::sync::mpsc::channel();
    let start = std::time::Instant::now();
    listen(move |v| { let _ = tx.send(v); });
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(v) => {
            println!("{} ms {v}", start.elapsed().as_millis());
            0
        }
        Err(_) => 1,
    }
}
#[cfg(feature = "diagnostics")]
pub fn check() {
    let device = |more: Value| {
        let mut d = json!({"appId":"com.webos.app.hdmi1","label":"PC","connected":true,"hdmiPlugIn":true,"hdmiSignalExist":false,"activate":false});
        d.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        d
    };
    let cec = |p: &str| json!({"subList":[{"id":"URCU"},{"id":"SIMPLINK","cecPower":p}]});
    for (more, expected) in [
        (json!({"hdmiPlugIn":false}), "unplugged"),
        (json!({"hdmiSignalExist":true}), "on"),
        (cec("On"), "on"),
        (cec("Standby"), "off"),
        (cec("Off"), "off"),
        (json!({"activate":true}), "idle"),
        (json!({}), "no-signal"),
        (json!({"hdmiSignalExist":null}), "unknown"),
    ] {
        assert_eq!(state(&device(more)), expected);
    }
    assert!(read(&json!({"returnValue":false,"errorText":"Service does not exist"})).is_none() && read(&json!({})).is_none());
    let ports = read(&json!({"returnValue":true,"devices":[device(json!({"hdmiSignalExist":true})),{"appId":"other"}]})).unwrap();
    // Home as it was kept, without states: they come from the TV, everything else stays.
    let mut kept = json!({"inputs":[{"id":"com.webos.app.hdmi1","shown":"pc"},{"id":"com.webos.app.hdmi2"}]});
    assert!(merge(&mut kept, &ports) && !merge(&mut kept, &ports));
    assert_eq!(kept["inputs"][0], json!({"id":"com.webos.app.hdmi1","shown":"pc","connected":true,"signalActive":true,"deviceState":"on"}));
    assert_eq!(kept["inputs"][1], json!({"id":"com.webos.app.hdmi2"}));
    // Against an answer of the service: the newer one counts, and the TV's where the service heard nothing.
    let answer = |state: &str, connected: Value| json!({"inputs":[{"id":"com.webos.app.hdmi1","shown":"pc","connected":connected,"signalActive":false,"deviceState":state}]});
    for (mut v, newer, expected) in [(answer("off", json!(true)), true, "on"), (answer("off", json!(true)), false, "off"), (answer("unknown", Value::Null), false, "on")] {
        let mut live = ports.clone();
        settle(&mut v, &mut live, newer);
        assert_eq!((&v["inputs"][0]["deviceState"], &live["com.webos.app.hdmi1"]["deviceState"]), (&json!(expected), &json!(expected)));
        assert_eq!(v["inputs"][0]["shown"], "pc")
    }
    println!("HDMI states from the TV itself OK");
}
