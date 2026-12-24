//! The dot of an HDMI input, for Scarlet (ports.rs) and its service (scarletd, /inputs).
use serde_json::Value;

/// The dot's state of one device as the input service describes it.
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
